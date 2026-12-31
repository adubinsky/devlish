use super::*;
use devlish_audit::{hex, release::check_signing_request, signing_message, Purpose};

fn identity(value: &str) -> Result<CString> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(
            "use 1-128 letters, digits, dots, underscores or hyphens for the service and key ID"
                .into(),
        );
    }
    CString::new(value).map_err(msg)
}

#[cfg(all(target_os = "macos", devlish_keychain))]
fn request_inner(
    service: &str,
    id: &str,
    pin: Option<&[u8; 32]>,
    signing: Option<(&str, &[u8])>,
    enrollment: Option<&str>,
) -> Result<Vec<u8>> {
    use std::ffi::c_char;
    extern "C" {
        fn devlish_release_key(
            service: *const c_char,
            name: *const c_char,
            summary: *const c_char,
            message: *const u8,
            count: usize,
            expected: *const u8,
            output: *mut u8,
        ) -> usize;
    }
    let service = identity(service)?;
    let id = identity(id)?;
    let summary =
        CString::new(enrollment.unwrap_or_else(|| signing.map_or("", |s| s.0))).map_err(msg)?;
    let mut output = [0u8; 64];
    // Swift copies the input synchronously and returns at most 64 public bytes.
    let n = unsafe {
        devlish_release_key(
            service.as_ptr(),
            id.as_ptr(),
            summary.as_ptr(),
            signing.map_or(std::ptr::null(), |s| s.1.as_ptr()),
            signing.map_or(0, |s| s.1.len()),
            pin.map_or(std::ptr::null(), |p| p.as_ptr()),
            output.as_mut_ptr(),
        )
    };
    if n != if signing.is_some() { 64 } else { 32 } {
        return Err("Keychain operation stopped.".into());
    }
    Ok(output[..n].to_vec())
}

#[cfg(not(all(target_os = "macos", devlish_keychain)))]
fn request_inner(
    service: &str,
    id: &str,
    _: Option<&[u8; 32]>,
    _: Option<(&str, &[u8])>,
    _: Option<&str>,
) -> Result<Vec<u8>> {
    identity(service)?;
    identity(id)?;
    Err("Use the macOS publisher build from make macos-publisher.".into())
}

// The checklist builder only attests to the reviewed closure. It never signs a release.
const BUILDER_SERVICE: &str = "io.dealstar.devlish.checklist.builder";
const BUILDER_ID: &str = "checklist-builder-1";
const CLOSURE: &str = "e05dcfb653bfacef91e09cfc5d9a863fe276aef38047b80f7f5cb368b882a2bc";

fn build_statement(dir: &File, kind: &str) -> Result<Value> {
    let req: Requirements =
        serde_json::from_slice(&bytes(dir, "requirements.json", MAX_METADATA_BYTES)?)
            .map_err(msg)?;
    let expected = req
        .build_requirements
        .as_ref()
        .ok_or("missing operator build requirements")?;
    let mapping: Value = serde_json::from_str(include_str!(
        "../../../../docs/skill-contract/check-document-completeness.json"
    ))
    .map_err(msg)?;
    if req.repository != mapping["source"]["repository"]
        || req.commit != mapping["source"]["commit"]
        || req.workflow != mapping["catalog"]["id"]
        || !expected
            .authorized_builder_keys
            .iter()
            .any(|k| k == BUILDER_ID)
        || req.authorized_release_keys.iter().any(|k| k == BUILDER_ID)
    {
        return Err("unexpected builder or checklist identity".into());
    }
    let artifacts = child(dir, "artifacts", libc::O_DIRECTORY)?;
    let digest = |id: &str| bytes(&artifacts, id, MAX_ARTIFACT_BYTES).map(|b| sha256(&b));
    if digest("source-closure")? != CLOSURE {
        return Err("unreviewed source closure".into());
    }
    let ids = match kind {
        "toolchain" => ["runtime", "compiler"],
        "policy" => ["program", "policy"],
        _ => return Err("unknown build kind".into()),
    };
    let mut subjects = Vec::new();
    for id in ids {
        subjects.push(json!({"id":id,"sha256":digest(id)?}));
    }
    let mut inputs = json!({"workflow":format!("checklist-{kind}")});
    for name in [
        "build_definition",
        "dependencies",
        "builder_image",
        "options",
    ] {
        inputs[format!("{name}_sha256")] = json!(sha256(&bytes(
            dir,
            &format!("{kind}-{name}.json"),
            MAX_METADATA_BYTES
        )?));
    }
    let checked: devlish_audit::build::BuildInputs =
        serde_json::from_value(inputs.clone()).map_err(msg)?;
    if &checked
        != if kind == "policy" {
            &expected.policy
        } else {
            &expected.toolchain
        }
    {
        return Err("builder inputs differ from operator pins".into());
    }
    let now = now()?;
    if now < req.revocations_valid_from || now >= req.revocations_valid_until {
        return Err("operator revocation window is not current".into());
    }
    Ok(
        json!({"format":"devlish-build-statement","format_version":1,"repository":req.repository,"commit":req.commit,"release_workflow":req.workflow,"target":req.target,"valid_from":now,"valid_until":req.revocations_valid_until,"kind":kind,"inputs":inputs,"subjects":subjects,"compiler_sha256":if kind=="policy"{Some(digest("compiler")?)}else{None},"source_closure_sha256":CLOSURE}),
    )
}
fn attest(root: &str, kind: &str) -> Result<()> {
    let dir = open_dir(Path::new(root))?;
    let statement = build_statement(&dir, kind)?;
    let raw = serde_json::to_string(&statement).map_err(msg)?;
    let key: [u8; 32] = request(BUILDER_SERVICE, BUILDER_ID, None, None)?
        .try_into()
        .map_err(|_| "bad builder key")?;
    let trust: Value =
        serde_json::from_slice(&bytes(&dir, "builder.json", MAX_METADATA_BYTES)?).map_err(msg)?;
    if trust["id"] != BUILDER_ID
        || trust["public_key_hex"] != hex(&key)
        || trust["purposes"] != json!(["build-statement"])
        || trust["revoked"] != false
    {
        return Err("unapproved builder".into());
    }
    let summary = format!(
        "Check Document Completeness · {kind}\nSource a30aef9 · {}\n{}\n{}\nExpires {}",
        sha256(raw.as_bytes()),
        statement["subjects"][0],
        statement["subjects"][1],
        expiration(statement["valid_until"].as_u64().ok_or("missing expiry")?)?
    );
    let message = signing_message(Purpose::BuildStatement, raw.as_bytes());
    let sig = request(
        BUILDER_SERVICE,
        BUILDER_ID,
        Some(&key),
        Some((&summary, &message)),
    )?;
    println!(
        "{}",
        json!({"format":"devlish-build-bundle","format_version":1,"statement":raw,"signature":{"format":"devlish-detached-signature","format_version":1,"purpose":"build-statement","key_id":BUILDER_ID,"algorithm":"ed25519","signature_hex":hex(&sig)}})
    );
    Ok(())
}

fn publisher_digest() -> Result<String> {
    Ok(sha256(&devlish_audit::read_bounded(
        &std::env::current_exe().map_err(msg)?,
        MAX_ARTIFACT_BYTES,
    )?))
}

fn enroll_routine(service: &str, root: &Path, check: bool) -> Result<()> {
    if service == BUILDER_SERVICE {
        return Err("builder cannot authorize releases".into());
    }
    use devlish_audit::release::RoutineScope;
    private(root)?;
    let dir = open_dir(root)?;
    let current = String::from_utf8(bytes(&dir, "current", 64)?).map_err(msg)?;
    if current.len() != 64 || !current.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid release pointer".into());
    }
    let package = inspect(&root.join("releases").join(&current), root, None, None)?;
    let state: Value =
        serde_json::from_slice(&bytes(&dir, "admission.json", MAX_METADATA_BYTES)?).map_err(msg)?;
    let m = &package.manifest;
    if package.digest != current
        || state["accepted_manifest_sha256"] != current
        || state["minimum_sequence"] != m.sequence
    {
        return Err("routine enrollment requires the currently admitted release".into());
    }
    let scope = RoutineScope {
        authority: package.verified.manifest_signature.signer_key_id.clone(),
        authority_sha256: package
            .verified
            .manifest_signature
            .signer_public_key_sha256
            .clone(),
        baseline: current,
        publisher: publisher_digest()?,
        controls: RoutineScope::controls(m)?,
        after_sequence: m.sequence,
        expires: package.revocations_valid_until,
    };
    let id = scope.key_id()?;
    let summary = format!("{} · {} · {}\n{} · {}\nPolicy {} @ {}\nBaseline {}\nPublisher {}\nUntil {}\nAllow automatic program, source and build evidence updates and renewals. Keep the runtime, tools and access controls fixed.",
            m.workflow,m.environment,m.target,m.repository,m.commit,m.policy_id,m.policy_version,scope.baseline,scope.publisher,expiration(scope.expires)?);
    if summary.len() > 1200
        || summary.lines().count() != 7
        || summary
            .chars()
            .any(|c| !c.is_ascii_graphic() && !matches!(c, ' ' | '·' | '\n'))
    {
        return Err("invalid enrollment display".into());
    }
    identity(service)?;
    if check {
        println!("{summary}\n{id}");
        return Ok(());
    }
    let public = request_inner(service, &id, None, None, Some(&summary))?;
    println!(
        "{}",
        json!({"id":id,"public_key_hex":hex(&public),"purposes":["release-manifest"],"revoked":false,"routine":scope})
    );
    Ok(())
}

fn request(
    service: &str,
    id: &str,
    pin: Option<&[u8; 32]>,
    signing: Option<(&str, &[u8])>,
) -> Result<Vec<u8>> {
    request_inner(service, id, pin, signing, None)
}

pub(crate) fn keychain_command(args: &[String]) -> Result<()> {
    match args {
        [action] if action == "enroll-checklist-builder" => {
            let public = request(BUILDER_SERVICE, BUILDER_ID, None, None)?;
            println!(
                "{}",
                json!({"id":BUILDER_ID,"public_key_hex":hex(&public),"purposes":["build-statement"],"revoked":false})
            );
            Ok(())
        }
        [action, root, kind] if action == "attest-checklist" => attest(root, kind),
        [action, service, id] if action == "enroll" && service != BUILDER_SERVICE && !id.starts_with("routine-v1-") => {
            let public = request(service, id, None, None)?;
            println!(
                "{}",
                json!({"id":id,"public_key_hex":hex(&public),"purposes":["release-manifest"],"revoked":false})
            );
            Ok(())
        }
        [action, service, root] if action == "enroll-routine" => {
            enroll_routine(service, Path::new(root), false)
        }
        [action, service, root, flag] if action == "enroll-routine" && flag == "--check" => {
            enroll_routine(service, Path::new(root), true)
        }
        _ => Err("usage: keychain enroll SERVICE KEY_ID | keychain enroll-routine SERVICE DEPLOYMENT [--check]".into()),
    }
}

fn current_requirements(raw: &[u8]) -> Result<Vec<u8>> {
    // Reject duplicate fields before updating the host evaluation time.
    serde_json::from_slice::<Requirements>(raw).map_err(msg)?;
    let mut value: Value = serde_json::from_slice(raw).map_err(msg)?;
    value["evaluated_at"] = json!(now()?);
    serde_json::to_vec(&value).map_err(msg)
}

fn expiration(seconds: u64) -> Result<String> {
    let time: libc::time_t = seconds.try_into().map_err(msg)?;
    let mut utc = std::mem::MaybeUninit::<libc::tm>::uninit();
    // gmtime_r initializes the supplied struct on success.
    let date = unsafe {
        if libc::gmtime_r(&time, utc.as_mut_ptr()).is_null() {
            return Err("invalid release expiration".into());
        }
        utc.assume_init()
    };
    Ok(format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        i64::from(date.tm_year) + 1900,
        date.tm_mon + 1,
        date.tm_mday,
        date.tm_hour,
        date.tm_min
    ))
}

pub(super) fn package(args: &[String], manifest: &[u8], m: &Manifest, source: &File) -> Result<()> {
    if !matches!(args.len(), 11 | 12)
        || args[6] != "--trust"
        || args[8] != "--requirements"
        || !(args.len() == 11 && args[10] == "--check"
            || args.len() == 12 && args[10] == "--output")
    {
        return Err("usage: pack-application ARTIFACTS --manifest FILE --keychain SERVICE KEY_ID --trust FILE --requirements FILE (--check | --output NEW_DIRECTORY)".into());
    }
    let service = &args[4];
    if service == BUILDER_SERVICE {
        return Err("builder cannot authorize releases".into());
    }
    let trust = devlish_audit::read_bounded(Path::new(&args[7]), MAX_METADATA_BYTES)?;
    let requirements = devlish_audit::read_bounded(Path::new(&args[9]), MAX_METADATA_BYTES)?;
    let current = current_requirements(&requirements)?;
    let selected;
    let id = if args[5] == "@routine" {
        selected = devlish_audit::release::select_routine(
            manifest,
            &current,
            &trust,
            &publisher_digest()?,
        )?;
        &selected
    } else {
        &args[5]
    };
    let pin = check_signing_request(manifest, &current, &trust, id)?;
    if id.starts_with("routine-v1-") {
        let scope = devlish_audit::release::routine_scope(&trust, id)?;
        if publisher_digest()? != scope.publisher {
            return Err("publisher changed; authorize a new routine key on this Mac".into());
        }
    }
    let mut permissions = Vec::new();
    visit_artifacts(m, source, |artifact, data| {
        if artifact.role == Role::Permissions {
            let effects: Value = serde_json::from_slice(data).map_err(msg)?;
            let allowed: Vec<String> =
                serde_json::from_value(effects["allowed_effects"].clone())
                    .map_err(|_| "permissions must list allowed_effects for review")?;
            permissions.push(serde_json::to_string(&allowed).map_err(msg)?);
        }
        Ok(())
    })?;
    let fields = [
        format!(
            "{} · release {} · sequence {}",
            m.workflow, m.release_id, m.sequence
        ),
        format!("{} @ {}", m.repository, m.commit),
        format!("{} · {}", m.environment, m.target),
        format!("Policy {} @ {}", m.policy_id, m.policy_version),
        format!("Allowed effects {}", permissions.join(", ")),
        format!(
            "{} artifacts · expires {}",
            m.artifacts.len(),
            expiration(m.valid_until)?
        ),
        format!("SHA-256 {}", sha256(manifest)),
    ];
    if fields.iter().any(|field| {
        field.len() > 400
            || field.chars().any(char::is_control)
            || field.chars().any(|c| !c.is_ascii() && c != '·')
    }) {
        return Err("release fields must be short and printable for approval".into());
    }
    let summary = fields.join("\n");
    if args[10] == "--check" {
        request(service, id, Some(&pin), None)?;
        println!("Matched publisher key and checked signing inputs.\n{summary}");
        return Ok(());
    }
    let output = Path::new(&args[11]);
    if output.try_exists().map_err(msg)? {
        return Err("choose a new package directory".into());
    }
    let message = signing_message(Purpose::ReleaseManifest, manifest);
    let signature = request(service, id, Some(&pin), Some((&summary, &message)))?;
    let envelope = serde_json::to_vec_pretty(&json!({
        "format":"devlish-detached-signature","format_version":1,"algorithm":"ed25519",
        "key_id":id,"purpose":"release-manifest","signature_hex":hex(&signature)
    }))
    .map_err(msg)?;
    verify_release(
        manifest,
        &envelope,
        &trust,
        &current_requirements(&requirements)?,
        |id| bytes(source, id, MAX_ARTIFACT_BYTES),
    )?;
    write_package(output, source, m, manifest, &envelope)?;
    eprintln!(
        "Release signed by {id}. Sequence {}. Manifest SHA-256 {}.",
        m.sequence,
        sha256(manifest)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_names_and_unrepresentable_expiry() {
        for bad in [
            "",
            "two words",
            "org.example\nSign",
            "key\0suffix",
            &"a".repeat(129),
        ] {
            assert!(identity(bad).is_err());
        }
        assert!(identity("org.example.release-1").is_ok());
        assert_eq!(expiration(0).unwrap(), "1970-01-01 00:00 UTC");
        assert!(expiration(u64::MAX).is_err());
    }

    #[test]
    fn checklist_builder_rejects_wrong_scope_before_key_use() {
        assert!(
            keychain_command(&["enroll".into(), BUILDER_SERVICE.into(), BUILDER_ID.into()])
                .is_err()
        );
        assert!(keychain_command(&[
            "attest-checklist".into(),
            "missing-directory".into(),
            "policy".into()
        ])
        .is_err());
        let map: Value = serde_json::from_str(include_str!(
            "../../../../docs/skill-contract/check-document-completeness.json"
        ))
        .unwrap();
        let closure = json!({"format":"devlish-skill-source-v1",
          "mapping_sha256":sha256(include_bytes!("../../../../docs/skill-contract/check-document-completeness.json")),
          "input_sha256":sha256(include_bytes!("../../../../docs/skill-contract/input.schema.json")),
          "output_sha256":sha256(include_bytes!("../../../../docs/skill-contract/output.schema.json")),
          "files_sha256":map["source"]["files_sha256"],"catalog_sha256":map["catalog"]["file_sha256"]});
        assert_eq!(sha256(&serde_json::to_vec(&closure).unwrap()), CLOSURE);
    }

    #[test]
    fn invalid_arguments_never_enter_enrollment() {
        assert!(keychain_command(&["enroll".into(), "service".into()]).is_err());
        assert!(
            keychain_command(&["enroll".into(), "service".into(), "routine-v1-test".into()])
                .is_err()
        );
        assert!(keychain_command(&["sign".into(), "service".into(), "key".into()]).is_err());
    }
}
