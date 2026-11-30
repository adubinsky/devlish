use super::{read_body, reply, ResponseBuffer, State, VerifiedSession, MAX_BODY};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
};
use tiny_http::{Method, Request};

type HttpError = (u16, &'static str);

const STORAGE_ERROR: HttpError = (503, "workflow state unavailable");
const COMMIT_ERROR: HttpError = (
    503,
    "workflow commit uncertain; read current state before retrying",
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Advance {
    expected_revision: u64,
    session_id: String,
    event: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    revision: u64,
    release_sha256: String,
    session_id: String,
    state: Value,
}

pub(super) fn handle(request: Request, server: &State, directory: &Path) -> Result<(), String> {
    let mut request = request;
    let id = request.url().strip_prefix("/v1/workflows/").unwrap_or("");
    if !valid_id(id) {
        return reply(request, 400, json!({"error":"invalid workflow ID"}));
    }
    let id = id.to_owned();
    let result = match request.method() {
        Method::Get => load(directory, &id).and_then(|snapshot| {
            snapshot
                .map(|value| (200, json!(value)))
                .ok_or((404, "workflow not found"))
        }),
        Method::Post => read_body(&mut request).and_then(|body| {
            let command = serde_json::from_slice(&body)
                .map_err(|_| (400, "invalid workflow advance request"))?;
            advance(server, directory, &id, command)
        }),
        _ => Err((405, "unsupported workflow method")),
    };
    match result {
        Ok((status, body)) => reply(request, status, body),
        Err((status, error)) => reply(request, status, json!({"error":error})),
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn advance(
    server: &State,
    directory: &Path,
    id: &str,
    command: Advance,
) -> Result<(u16, Value), HttpError> {
    if !valid_id(&command.session_id) || !command.event.is_object() {
        return Err((400, "workflow requires a session ID and a record event"));
    }
    let lock = private_file(directory, ".workflow.lock", false).map_err(|_| STORAGE_ERROR)?;
    // Serialize read, execution and commit across servers sharing the directory.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(
            if io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock {
                (503, "workflow store is busy")
            } else {
                STORAGE_ERROR
            },
        );
    }
    let previous = load(directory, id)?;
    let revision = previous.as_ref().map_or(0, |snapshot| snapshot.revision);
    if command.expected_revision != revision {
        return Err((409, "workflow revision changed; read current state"));
    }
    let revision = revision.checked_add(1).ok_or(STORAGE_ERROR)?;

    let admitted = VerifiedSession::admit(&server.profile, &command.session_id, false)
        .map_err(|_| (503, "verified admission rejected"))?;
    let release_sha256 = admitted
        .response_only_release()
        .ok_or((403, "workflow transitions require a response-only release"))?
        .to_owned();
    if previous
        .as_ref()
        .is_some_and(|snapshot| snapshot.release_sha256 != release_sha256)
    {
        return Err((409, "workflow is pinned to a different signed release"));
    }
    let log = server.logs.join(format!("{}.jsonl", command.session_id));
    match fs::symlink_metadata(&log) {
        Ok(_) => {
            return Err((
                409,
                "session already exists; read current state before retrying",
            ))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(STORAGE_ERROR),
    }
    let credentials = super::super::CredentialStore::verified()
        .map_err(|_| (503, "operator credential source unavailable"))?;
    let mut host = super::super::NativeHost::new(credentials, None);
    host.response_buffer = Some(ResponseBuffer::new());
    let input = json!({
        "workflow_id": id,
        "state": previous.map(|snapshot| snapshot.state),
        "event": command.event,
    });
    let completion = admitted
        .execute(input, &log, &mut host)
        .map_err(|_| (500, "verified workflow execution failed"))?;
    let output = host
        .response_buffer
        .take()
        .expect("installed response sink");
    let [decision] = output.values.as_slice() else {
        return Err((500, "workflow must respond with exactly one decision"));
    };
    if completion.paused {
        return Err((500, "workflow must return its next state"));
    }
    match decision.get("commit").and_then(Value::as_bool) {
        Some(false) => Ok((422, decision.clone())),
        Some(true) => {
            let next = decision
                .get("state")
                .filter(|value| value.is_object())
                .ok_or((500, "workflow must return a record state"))?;
            let snapshot = Snapshot {
                revision,
                session_id: command.session_id,
                release_sha256,
                state: next.clone(),
            };
            save(directory, id, &snapshot).map_err(|_| COMMIT_ERROR)?;
            Ok((200, json!(snapshot)))
        }
        None => Err((500, "workflow must return a commit decision")),
    }
}

fn private_file(directory: &Path, name: &str, truncate: bool) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(truncate)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(directory.join(name))
}

fn snapshot_key(id: &str) -> String {
    // Preserve case-sensitive workflow identity on case-insensitive filesystems.
    devlish_audit::sha256(id.as_bytes())
}

fn load(directory: &Path, id: &str) -> Result<Option<Snapshot>, HttpError> {
    let key = snapshot_key(id);
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(directory.join(format!("{key}.json")))
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(STORAGE_ERROR),
    };
    let mut data = Vec::new();
    file.take(MAX_BODY as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| STORAGE_ERROR)?;
    if data.len() > MAX_BODY {
        return Err(STORAGE_ERROR);
    }
    let snapshot: Snapshot = serde_json::from_slice(&data).map_err(|_| STORAGE_ERROR)?;
    if snapshot.revision == 0 || !snapshot.state.is_object() {
        return Err(STORAGE_ERROR);
    }
    Ok(Some(snapshot))
}

fn save(directory: &Path, id: &str, snapshot: &Snapshot) -> io::Result<()> {
    let contents = serde_json::to_vec(snapshot)?;
    if contents.len() > MAX_BODY {
        return Err(io::Error::other("workflow snapshot exceeds storage limit"));
    }
    let key = snapshot_key(id);
    let temporary = format!("{key}.pending");
    let mut file = private_file(directory, &temporary, true)?;
    file.write_all(&contents)?;
    file.sync_all()?;
    fs::rename(
        directory.join(temporary),
        directory.join(format!("{key}.json")),
    )?;
    File::open(directory)?.sync_all()
}
