//! CLI adapter for the shared admitted session.
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};

pub(super) fn run(args: Vec<String>) -> Result<(), String> {
    devlish_core::logutil::set_level(devlish_core::logutil::LogLevel::Error);
    const USAGE: &str = "Usage: DEVLISH_VERIFIED_PROFILE=<operator-profile.json> devlish-core run-verified --policy-log <new-path> --session-id <id> [--input <json> | --input-stdin] [--expect-source-sha256 <hex>] [--policy-evidence]";
    let mut options = BTreeMap::new();
    let mut evidence = false;
    let mut stdin = false;
    let mut index = 1;
    while index < args.len() {
        if args[index] == "--policy-evidence" && !evidence {
            evidence = true;
            index += 1;
            continue;
        }
        if args[index] == "--input-stdin" && !stdin {
            stdin = true;
            index += 1;
            continue;
        }
        if ![
            "--policy-log",
            "--session-id",
            "--input",
            "--expect-source-sha256",
        ]
        .contains(&args[index].as_str())
            || index + 1 >= args.len()
            || options
                .insert(args[index].as_str(), args[index + 1].as_str())
                .is_some()
        {
            return Err(USAGE.into());
        }
        index += 2;
    }
    let log = options.get("--policy-log").ok_or(USAGE)?;
    let session = options.get("--session-id").ok_or(USAGE)?;
    let mut buffer = Vec::new();
    let input = match (stdin, options.get("--input")) {
        (true, Some(_)) => return Err(USAGE.into()),
        (true, None) => {
            const LIMIT: u64 = 1024 * 1024;
            std::io::stdin()
                .lock()
                .take(LIMIT + 1)
                .read_to_end(&mut buffer)
                .map_err(|_| "cannot read verified input")?;
            if buffer.len() as u64 > LIMIT {
                return Err("verified input exceeds 1 MiB".into());
            }
            buffer.as_slice()
        }
        (false, Some(json)) => json.as_bytes(),
        (false, None) => b"{}".as_slice(),
    };
    let path = std::env::var_os("DEVLISH_VERIFIED_PROFILE")
        .map(PathBuf::from)
        .ok_or("run-verified requires an operator-configured DEVLISH_VERIFIED_PROFILE")?;
    let admitted =
        devlish_core::verified_session::VerifiedSession::admit(&path, session, evidence)?;
    if let Some(hash) = options.get("--expect-source-sha256") {
        admitted.require_source_hash(hash)?;
    }
    if admitted.requires_workspace() {
        let outputs = admitted.execute_workspace(input, Path::new(log))?;
        println!("{}", json!({"success":true,"outputs":outputs}));
        return Ok(());
    }
    let input: Value = serde_json::from_slice(input).map_err(|_| "invalid input JSON")?;
    let mut host = super::NativeHost::new(super::CredentialStore::verified()?, None);
    host.verified_model_route = Some(admitted.model_route());
    let completion = admitted.execute(input, Path::new(log), &mut host)?;
    if !completion.response_emitted {
        println!(
            "{}",
            json!({"success":true,"response_emitted":false,"paused":completion.paused})
        );
    }
    Ok(())
}
