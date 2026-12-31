//! A directory bundle is untrusted. The private deployment and bootstrap are
//! provisioned independently. The signed executable performs session admission.
use devlish_audit::{
    release::{verify_release, Manifest, ReleaseVerification, Requirements, Role},
    sha256, MAX_ARTIFACT_BYTES, MAX_METADATA_BYTES,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, String>;
fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn private(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path).map_err(msg)?;
    if !m.is_dir() || m.mode() & 0o077 != 0 || m.uid() != unsafe { libc::geteuid() } {
        return Err("deployment directories must be private and owned by the operator".into());
    }
    Ok(())
}
fn mkdir(path: &Path) -> Result<()> {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => private(path),
        Err(e) => Err(msg(e)),
    }
}
fn open_dir(path: &Path) -> Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
        .map_err(msg)
}
fn child(dir: &File, name: &str, flags: i32) -> Result<File> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err("invalid bundle entry".into());
    }
    let name = CString::new(name).map_err(msg)?;
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC | flags,
        )
    };
    if fd < 0 {
        return Err(msg(std::io::Error::last_os_error()));
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}
fn bytes(dir: &File, name: &str, max: u64) -> Result<Vec<u8>> {
    let file = child(dir, name, 0)?;
    let m = file.metadata().map_err(msg)?;
    if !m.is_file() || m.len() > max {
        return Err(format!("invalid file size or type: {name}"));
    }
    let mut data = Vec::new();
    file.take(max + 1).read_to_end(&mut data).map_err(msg)?;
    if data.len() as u64 > max {
        return Err("file grew past package limit".into());
    }
    Ok(data)
}
fn entries(path: &Path, expected: &BTreeSet<String>) -> Result<()> {
    let mut count = 0;
    for entry in fs::read_dir(path).map_err(msg)? {
        let name = entry.map_err(msg)?.file_name();
        if !expected.contains(name.to_str().ok_or("invalid filename")?) {
            return Err("unexpected package entry".into());
        }
        count += 1;
    }
    if count != expected.len() {
        return Err("missing package entry".into());
    }
    Ok(())
}
fn save(path: &Path, data: &[u8], mode: u32) -> Result<()> {
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(mode)
        .open(path)
        .map_err(msg)?;
    f.write_all(data).and_then(|_| f.sync_all()).map_err(msg)
}
fn sync_dir(path: &Path) -> Result<()> {
    File::open(path).and_then(|f| f.sync_all()).map_err(msg)
}
fn safe_name(s: &str) -> bool {
    s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == b'-')
}
fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(msg)?
        .as_secs())
}

struct Package {
    revocations_valid_until: u64,
    manifest: Manifest,
    digest: String,
    verified: ReleaseVerification,
}
mod provision;
fn inspect(
    bundle: &Path,
    root: &Path,
    stage: Option<&Path>,
    proposed: Option<&[u8]>,
) -> Result<Package> {
    let dir = open_dir(bundle)?;
    let artifacts = child(&dir, "artifacts", libc::O_DIRECTORY)?;
    let manifest = bytes(&dir, "manifest.json", MAX_METADATA_BYTES)?;
    let signature = bytes(&dir, "signature.json", MAX_METADATA_BYTES)?;
    let operator = open_dir(root)?;
    let trust = bytes(&operator, "trust.json", MAX_METADATA_BYTES)?;
    let raw = match proposed {
        Some(candidate) => candidate.to_vec(),
        None => bytes(&operator, "requirements.json", MAX_METADATA_BYTES)?,
    };
    let req: Requirements = serde_json::from_slice(&raw).map_err(msg)?;
    let host = match (std::env::consts::ARCH, std::env::consts::OS) {
        ("aarch64", "macos") => "aarch64-apple-darwin",
        ("x86_64", "macos") => "x86_64-apple-darwin",
        ("x86_64", "linux") if cfg!(target_env = "gnu") => "x86_64-unknown-linux-gnu",
        _ => return Err("unsupported application target".into()),
    };
    if req.target != host || !safe_name(&req.workflow) {
        return Err("operator deployment target or application name is invalid".into());
    }
    let mut current: Value = serde_json::from_slice(&raw).map_err(msg)?;
    current["evaluated_at"] = json!(now()?);
    let mut size = 0;
    let mut ids = BTreeSet::new();
    let verified = verify_release(
        &manifest,
        &signature,
        &trust,
        &serde_json::to_vec(&current).map_err(msg)?,
        |id| {
            if ids.len() >= 128 {
                return Err("too many artifacts".into());
            }
            let data = bytes(&artifacts, id, MAX_ARTIFACT_BYTES)?;
            size += data.len();
            if size > 256 * 1024 * 1024 {
                return Err("application exceeds 256 MiB".into());
            }
            ids.insert(id.to_owned());
            if let Some(stage) = stage {
                save(
                    &stage.join("artifacts").join(id),
                    &data,
                    if id == "runtime" { 0o500 } else { 0o400 },
                )?
            }
            Ok(data)
        },
    )?;
    let m: Manifest = serde_json::from_slice(&manifest).map_err(msg)?;
    for (id, role) in [
        ("runtime", Role::Runtime),
        ("program", Role::Program),
        ("policy", Role::Policy),
        ("permissions", Role::Permissions),
        ("tool-catalog", Role::ToolCatalog),
        ("containment", Role::Containment),
    ] {
        if !m.artifacts.iter().any(|a| a.id == id && a.role == role) {
            return Err(format!("missing named artifact: {id}"));
        }
    }
    let mut contents = BTreeSet::from([
        "manifest.json".into(),
        "signature.json".into(),
        "artifacts".into(),
    ]);
    if stage.is_none() {
        contents.insert("profile.json".into());
    }
    entries(bundle, &contents)?;
    entries(&bundle.join("artifacts"), &ids)?;
    let profile = json!({"format":"devlish-verified-profile","format_version":1,"manifest":"manifest.json","signature":"signature.json","trust":root.join("trust.json"),"requirements":root.join("requirements.json"),"admission_state":root.join("admission.json"),"artifacts":ids.iter().map(|id|json!({"id":id,"path":format!("artifacts/{id}")})).collect::<Vec<_>>(),"runtime_id":"runtime","program_id":"program","policy_id":"policy","permissions_id":"permissions","catalog_id":"tool-catalog","containment_id":"containment"});
    if let Some(stage) = stage {
        save(&stage.join("manifest.json"), &manifest, 0o400)?;
        save(&stage.join("signature.json"), &signature, 0o400)?;
        save(
            &stage.join("profile.json"),
            &serde_json::to_vec(&profile).map_err(msg)?,
            0o400,
        )?;
        sync_dir(&stage.join("artifacts"))?;
        sync_dir(stage)?;
    } else if serde_json::from_slice::<Value>(&bytes(&dir, "profile.json", MAX_METADATA_BYTES)?)
        .map_err(msg)?
        != profile
    {
        return Err("installed profile differs from operator bindings".into());
    }
    Ok(Package {
        revocations_valid_until: req.revocations_valid_until,
        manifest: m,
        digest: sha256(&manifest),
        verified,
    })
}
pub(super) fn install(args: &[String]) -> Result<()> {
    let provisioning = match args {
        [_, flag, _, option, directory] if flag=="--deployment" && option=="--provision-from" => {
            let root = Path::new(&args[2]);
            let operator = provision::Operator::load(Path::new(directory))?;
            if !root.try_exists().map_err(msg)? {
                operator.initialize(root, Path::new(&args[0]))?;
            }
            Some(operator)
        }
        [_,flag,_] if flag=="--deployment" => None,
        [_,flag,_,update] if flag=="--deployment" && update=="--update" => None,
        _ => return Err("usage: install-application BUNDLE --deployment DIRECTORY [--update | --provision-from TRUSTED_OPERATOR_DIRECTORY]".into()),
    };
    let root = Path::new(&args[2]).canonicalize().map_err(msg)?;
    private(&root)?;
    let lock = open_dir(&root)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("another package installation is running".into());
    }
    let proposed = match &provisioning {
        Some(operator) if operator.check(&root)? => Some(operator.requirements.as_slice()),
        _ => None,
    };
    let releases = root.join("releases");
    let bin = root.join("devlish-commands");
    mkdir(&root.join("credentials"))?;
    mkdir(&releases)?;
    mkdir(&bin)?;
    let stage = releases.join(format!(
        ".install-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(msg)?
            .as_nanos()
    ));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&stage)
        .map_err(msg)?;
    let result = (|| {
        mkdir(&stage.join("artifacts"))?;
        let package = inspect(Path::new(&args[0]), &root, Some(&stage), proposed)?;
        let command = bin.join(&package.manifest.workflow);
        let pointer = root.join("current");
        let existing = fs::symlink_metadata(&command).is_ok();
        if pointer.exists() && !existing {
            return Err(
                "deployment already selects another command or its bootstrap is missing".into(),
            );
        }
        if existing {
            if args.len() != 4 && provisioning.is_none() {
                return Err("command already exists; an upgrade requires --update".into());
            }
            let installed = bytes(
                &open_dir(&bin)?,
                &package.manifest.workflow,
                MAX_ARTIFACT_BYTES,
            )?;
            let bootstrap = devlish_audit::read_bounded(
                &std::env::current_exe().map_err(msg)?,
                MAX_ARTIFACT_BYTES,
            )?;
            if sha256(&installed) != sha256(&bootstrap) {
                return Err("command collision with another bootstrap".into());
            }
        }
        let dest = releases.join(&package.digest);
        if dest.exists() {
            let installed = inspect(&dest, &root, None, proposed)?;
            if installed.digest != package.digest {
                return Err("invalid existing release".into());
            }
        } else {
            fs::rename(&stage, &dest).map_err(msg)?;
            sync_dir(&releases)?;
        }
        let _floor = package.verified.admit(&root.join("admission.json"))?;
        if let Some(raw) = proposed {
            let pending = stage.with_extension("requirements");
            save(&pending, raw, 0o600)?;
            fs::rename(&pending, root.join("requirements.json")).map_err(msg)?;
            sync_dir(&root)?;
        }
        if !existing {
            let bootstrap = devlish_audit::read_bounded(
                &std::env::current_exe().map_err(msg)?,
                MAX_ARTIFACT_BYTES,
            )?;
            let temp = stage.with_extension("bootstrap");
            save(&temp, &bootstrap, 0o500)?;
            fs::hard_link(&temp, &command).map_err(msg)?;
            fs::remove_file(temp).map_err(msg)?;
            sync_dir(&bin)?;
        }
        let pending = root.join(format!(
            ".publish-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(msg)?
                .as_nanos()
        ));
        save(&pending, package.digest.as_bytes(), 0o600)?;
        fs::rename(&pending, &pointer).map_err(msg)?;
        sync_dir(&root)?;
        println!(
            "Installed {} at {} ({})",
            package.manifest.release_id,
            command.display(),
            package.digest
        );
        Ok(())
    })();
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(msg)?
    }
    result
}
pub(super) fn entrypoint() -> Result<Option<(PathBuf, String)>> {
    let exe = std::env::current_exe().map_err(msg)?;
    let Some(bin) = exe.parent() else {
        return Ok(None);
    };
    if bin.file_name().and_then(|s| s.to_str()) != Some("devlish-commands") {
        return Ok(None);
    }
    Ok(Some((
        bin.parent()
            .ok_or("invalid deployment root")?
            .canonicalize()
            .map_err(msg)?,
        exe.file_name()
            .and_then(|s| s.to_str())
            .ok_or("invalid command name")?
            .into(),
    )))
}
pub(super) fn launch(root: &Path, name: &str, args: Vec<String>) -> Result<()> {
    private(root)?;
    private(&root.join("devlish-commands"))?;
    private(&root.join("releases"))?;
    let dir = open_dir(root)?;
    let digest = String::from_utf8(bytes(&dir, "current", 64)?).map_err(msg)?;
    if digest.len() != 64 || !digest.bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err("invalid installed release reference".into());
    }
    let dest = root.join("releases").join(&digest);
    private(&dest)?;
    let package = inspect(&dest, root, None, None)?;
    if digest != package.digest || name != package.manifest.workflow {
        return Err("installed command does not match approved release".into());
    }
    let mut cmd = Command::new(dest.join("artifacts/runtime"));
    cmd.env_clear()
        .env("DEVLISH_VERIFIED_PROFILE", dest.join("profile.json"))
        .env("DEVLISH_CREDENTIALS_DIR", root.join("credentials"));
    let logs = root.join("logs");
    mkdir(&logs)?;
    match args.as_slice() {
        [s, options @ ..] if s == "serve" => {
            cmd.arg("serve-verified");
            match options {
                [] => {}
                [flag, value] if flag == "--port" => {
                    let port = value.parse::<u16>().map_err(msg)?;
                    if port < 1024 {
                        return Err("choose an unprivileged loopback port".into());
                    }
                    cmd.arg("--bind").arg(format!("127.0.0.1:{port}"));
                }
                _ => return Err("usage: serve [--port PORT]".into()),
            }
            let states = root.join("workflows");
            mkdir(&states)?;
            cmd.arg("--log-dir")
                .arg(logs)
                .arg("--workflow-state-dir")
                .arg(states);
        }
        [flag, input] if flag == "--input" => {
            let session = format!(
                "{}-{}-{}",
                name,
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(msg)?
                    .as_nanos()
            );
            cmd.arg("run-verified")
                .arg("--policy-log")
                .arg(logs.join(format!("{session}.jsonl")))
                .arg("--session-id")
                .arg(session)
                .arg("--input")
                .arg(input);
        }
        _ => return Err(format!("usage: {name} serve | {name} --input JSON")),
    }
    let _floor = package.verified.admit(&root.join("admission.json"))?;
    drop(_floor);
    Err(msg(cmd.exec()))
}

mod keychain;
pub(crate) use keychain::keychain_command;

fn visit_artifacts(
    m: &Manifest,
    source: &File,
    mut visit: impl FnMut(&devlish_audit::release::Artifact, &[u8]) -> Result<()>,
) -> Result<()> {
    let mut total = 0;
    for a in &m.artifacts {
        if a.id.len() > 128
            || !a
                .id
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b"_-".contains(&x))
        {
            return Err("invalid artifact identifier".into());
        }
        let data = bytes(source, &a.id, MAX_ARTIFACT_BYTES)?;
        total += data.len();
        if total > 256 * 1024 * 1024 || sha256(&data) != a.sha256 {
            return Err("release contents differ from manifest or exceed size limit".into());
        }
        visit(a, &data)?;
    }
    Ok(())
}

/// Assemble public release material only. Authority is evaluated independently
/// on the destination at installation time.
pub(super) fn pack(args: &[String]) -> Result<()> {
    let keychain = args.get(3).is_some_and(|flag| flag == "--keychain");
    if args.len() < 4
        || args[1] != "--manifest"
        || !(keychain || (args.len() == 7 && args[3] == "--signature" && args[5] == "--output"))
    {
        return Err("usage: pack-application ARTIFACT_DIRECTORY --manifest FILE (--signature FILE | --keychain SERVICE KEY_ID --trust FILE --requirements FILE) --output NEW_DIRECTORY".into());
    }
    let manifest = devlish_audit::read_bounded(Path::new(&args[2]), MAX_METADATA_BYTES)?;

    let m: Manifest = serde_json::from_slice(&manifest).map_err(msg)?;
    if m.format != "devlish-release-manifest"
        || m.format_version != 1
        || m.artifacts.len() > 128
        || !safe_name(&m.workflow)
    {
        return Err("unsupported package manifest".into());
    }
    let source = open_dir(Path::new(&args[0]))?;
    if keychain {
        return keychain::package(args, &manifest, &m, &source);
    }
    let signature = devlish_audit::read_bounded(Path::new(&args[4]), MAX_METADATA_BYTES)?;
    write_package(Path::new(&args[6]), &source, &m, &manifest, &signature)
}

fn write_package(
    output: &Path,
    source: &File,
    m: &Manifest,
    manifest: &[u8],
    signature: &[u8],
) -> Result<()> {
    // create_new directory semantics ensure cleanup only touches our own output.
    fs::DirBuilder::new()
        .mode(0o700)
        .create(output)
        .map_err(msg)?;
    let result = (|| {
        let assets = output.join("artifacts");
        mkdir(&assets)?;
        visit_artifacts(m, source, |a, data| save(&assets.join(&a.id), data, 0o400))?;
        save(&output.join("manifest.json"), &manifest, 0o400)?;
        save(&output.join("signature.json"), &signature, 0o400)?;
        sync_dir(&assets)?;
        sync_dir(output)?;
        println!(
            "Packaged {}. Installation verifies the signer against operator trust.",
            m.release_id
        );
        Ok(())
    })();
    if result.is_err() {
        fs::remove_dir_all(output).map_err(msg)?
    }
    result
}
