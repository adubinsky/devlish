//! Exclusive per-run policy logs. A successful append is synced before dispatch.
use devlish_vm::{policy::PolicyRecorder, sha256_hex};
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

pub struct PolicyLog {
    file: File,
    path: std::path::PathBuf,
    committed: u64,
    poisoned: bool,
    finished: bool,

    pub(crate) effect_failed: bool,
    pub(crate) effects: u64,
    sequence: u64,
    pub(crate) previous_hash: String,
}

impl PolicyLog {
    pub fn create(
        path: &Path,
        policy: &Value,
        program: &Value,
        input: &Value,
    ) -> Result<Self, String> {
        Self::create_for_run(path, policy, program, input, true, false)
    }

    pub fn create_for_run(
        path: &Path,
        policy: &Value,
        program: &Value,
        input: &Value,
        emit_events: bool,
        capture_evidence: bool,
    ) -> Result<Self, String> {
        Self::create_for_bound_run(
            path,
            policy,
            program,
            input,
            emit_events,
            capture_evidence,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_for_bound_run(
        path: &Path,
        policy: &Value,
        program: &Value,
        input: &Value,
        emit_events: bool,
        capture_evidence: bool,
        binding: Option<&Value>,
    ) -> Result<Self, String> {
        let executable = std::env::current_exe().map_err(|e| e.to_string())?;
        let runtime = crate::integrity::read_regular_file(&executable)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(path)
            .map_err(|e| format!("cannot create policy log {}: {e}", path.display()))?;
        let mut log = Self {
            file,
            path: path.to_owned(),
            committed: 0,
            poisoned: false,
            finished: false,

            effect_failed: false,
            effects: 0,
            sequence: 0,
            previous_hash: String::new(),
        };
        let mut start = json!({"type":"policy_run_started", "format_version":3,
            "runtime_file_sha256":sha256_hex(&runtime),
            "emit_events":emit_events, "capture_evidence":capture_evidence,
            "policy":policy,
            "program_sha256": sha256_hex(&serde_json::to_vec_pretty(program).map_err(|e| e.to_string())?),
            "input_sha256": sha256_hex(&serde_json::to_vec(input).map_err(|e| e.to_string())?)});
        if let Some(binding) = binding {
            if binding["runtime_file_sha256"] != start["runtime_file_sha256"] {
                return Err("runtime file changed after release verification".into());
            }
            start["redact_diagnostics"] = json!(true);
            start["verified_release"] = binding.clone();
            start["session_id"] = binding["session_id"].clone();
        }
        log.record(&start)?;
        // Persist the newly created directory entry as well as the file contents.
        #[cfg(unix)]
        File::open(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )
        .and_then(|dir| dir.sync_all())
        .map_err(|e| format!("cannot sync policy log directory: {e}"))?;
        Ok(log)
    }
}

impl PolicyLog {
    fn check_file(&self, length: u64) -> Result<(), String> {
        let named = std::fs::symlink_metadata(&self.path).map_err(|_| "policy log missing")?;
        let open = self.file.metadata().map_err(|_| "policy log unavailable")?;
        if !named.is_file() || named.len() != length || open.len() != length {
            return Err("policy log length or type changed".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (open.dev(), open.ino()) != (named.dev(), named.ino())
                || open.nlink() != 1
                || open.mode() & 0o077 != 0
            {
                return Err("policy log identity or permissions changed".into());
            }
        }
        Ok(())
    }

    #[cfg(feature = "native")]
    pub(crate) fn verify_completion(&self, context: &Value, paused: bool) -> Result<(), String> {
        if self.poisoned || !self.finished || self.sequence < 2 {
            return Err("missing durable terminal record".into());
        }
        self.check_file(self.committed)?;
        let log = devlish_audit::read_bounded(&self.path, devlish_audit::MAX_ARTIFACT_BYTES)?;
        devlish_audit::receipt::check_completed_session(
            &log,
            context,
            &self.previous_hash,
            paused,
        )?;
        self.check_file(self.committed)
    }
}

impl PolicyRecorder for PolicyLog {
    fn record(&mut self, record: &Value) -> Result<(), String> {
        if self.poisoned || self.finished {
            return Err("policy log closed".into());
        }
        self.poisoned = true;
        self.check_file(self.committed)?;
        if (self.sequence == 0) != (record["type"] == "policy_run_started") {
            return Err("invalid policy log start".into());
        }
        // A program may catch a denial. Never publish staged files after one.
        self.effect_failed |= match record["type"].as_str() {
            Some("effect_decision") => record["allow"] != true,
            Some("effect_outcome") => record["outcome"]["status"] != "succeeded",
            _ => false,
        };
        let mut envelope = json!({"sequence":self.sequence, "previous_sha256":self.previous_hash,
            "record":record});
        let hash = sha256_hex(&serde_json::to_vec(&envelope).map_err(|e| e.to_string())?);
        envelope["record_sha256"] = json!(hash);
        let mut bytes = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        self.file
            .write_all(&bytes)
            .and_then(|()| self.file.sync_all())
            .map_err(|e| format!("cannot persist policy record: {e}"))?;
        self.committed += bytes.len() as u64;
        self.check_file(self.committed)?;
        // Catch an acknowledged but missing or corrupted write before dispatch.
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            let mut actual = vec![0; bytes.len()];
            self.file
                .read_exact_at(&mut actual, self.committed - bytes.len() as u64)
                .map_err(|_| "cannot read back policy record")?;
            if actual != bytes {
                return Err("policy record differs after sync".into());
            }
        }
        if record["type"] == "policy_run_finished" {
            self.finished = true;
        }
        self.poisoned = false;
        if record["type"] == "effect_decision" {
            self.effects += 1;
        }
        self.previous_hash = hash;
        self.sequence += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_error_stays_fatal_after_writer_is_restored() {
        let path =
            std::env::temp_dir().join(format!("devlish-readonly-{}.jsonl", std::process::id()));
        let empty = json!({});
        let mut log = PolicyLog::create(&path, &empty, &empty, &empty).unwrap();
        let readonly = File::open(&path).unwrap();
        let original = std::mem::replace(&mut log.file, readonly);
        let record = json!({"type":"policy_run_finished","success":true});
        assert!(log.record(&record).unwrap_err().contains("cannot persist"));
        log.file = original;
        assert!(log.record(&record).is_err());
        assert!(!log.finished);
        std::fs::remove_file(path).unwrap();
    }
}
