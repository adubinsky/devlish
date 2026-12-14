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
fn request(
    service: &str,
    id: &str,
    pin: Option<&[u8; 32]>,
    signing: Option<(&str, &[u8])>,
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
    let summary = CString::new(signing.map_or("", |s| s.0)).map_err(msg)?;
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
fn request(
    service: &str,
    id: &str,
    _: Option<&[u8; 32]>,
    _: Option<(&str, &[u8])>,
) -> Result<Vec<u8>> {
    identity(service)?;
    identity(id)?;
    Err("Use the macOS publisher build from make macos-publisher.".into())
}

pub(crate) fn keychain_command(args: &[String]) -> Result<()> {
    match args {
        [action, service, id] if action == "enroll" => {
            let public = request(service, id, None, None)?;
            println!(
                "{}",
                json!({"id":id,"public_key_hex":hex(&public),"purposes":["release-manifest"],"revoked":false})
            );
            Ok(())
        }
        _ => Err("usage: keychain enroll SERVICE KEY_ID".into()),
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
    let id = &args[5];
    let trust = devlish_audit::read_bounded(Path::new(&args[7]), MAX_METADATA_BYTES)?;
    let requirements = devlish_audit::read_bounded(Path::new(&args[9]), MAX_METADATA_BYTES)?;
    let pin = check_signing_request(manifest, &current_requirements(&requirements)?, &trust, id)?;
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
    write_package(output, source, m, manifest, &envelope)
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
    fn invalid_arguments_never_enter_enrollment() {
        assert!(keychain_command(&["enroll".into(), "service".into()]).is_err());
        assert!(keychain_command(&["sign".into(), "service".into(), "key".into()]).is_err());
    }
}
