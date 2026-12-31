//! A single admitted run owns all four slots. No OS path resolution, external
//! adapters, credential store, or shared namespace is reachable from this host.
use crate::application_check::completeness::{decode_workspace_inputs, validate_workspace_outputs};
use devlish_vm::{sha256_hex, HostEffects};
use serde_json::{json, Value};

pub(super) const MODE: &str = "check-document-completeness-v1";
const OUTPUT_LIMIT: usize = 512 * 1024;

pub(super) struct Workspace {
    inputs: [String; 2],
    read: [bool; 2],
    outputs: [Option<String>; 2],
}

impl Workspace {
    pub(super) fn stage(raw: &[u8]) -> Result<Self, String> {
        let files = decode_workspace_inputs(raw, 65536, 49152)
            .map_err(|_| "invalid or oversized workspace inputs")?;
        Ok(Self {
            inputs: files.map(|b| String::from_utf8(b).expect("serialized JSON")),
            read: [false; 2],
            outputs: [None, None],
        })
    }

    pub(super) fn collect(self) -> Result<Value, String> {
        let [Some(summary), Some(report)] = self.outputs else {
            return Err("incomplete workspace".into());
        };
        if self.read != [true, true] {
            return Err("unread workspace inputs".into());
        }
        validate_workspace_outputs(&self.inputs, &summary, &report)
            .map_err(|_| "invalid workspace outputs")?;
        let artifact = |content: String| {
            json!({
                "sha256":sha256_hex(content.as_bytes()), "bytes":content.len(), "content":content
            })
        };
        Ok(json!({"summary.json":artifact(summary),"report.html":artifact(report)}))
    }
}

impl HostEffects for Workspace {
    fn emit_event(&mut self, _: &Value) {}
    fn respond(&mut self, _: &Value) -> Result<(), String> {
        // Neither provisional acknowledgements nor arbitrary program data escape.
        Ok(())
    }
    fn read_file(&mut self, request: &Value) -> Result<Value, String> {
        let slot = match request["path"].as_str() {
            Some("/workspace/requirements.json") => 0,
            Some("/workspace/inventory.json") => 1,
            _ => return Err("undeclared workspace read".into()),
        };
        self.read[slot] = true;
        Ok(Value::String(self.inputs[slot].clone()))
    }
    fn write_file(&mut self, request: &Value) -> Result<(), String> {
        let slot = match request["path"].as_str() {
            Some("/workspace/summary.json") => 0,
            Some("/workspace/report.html") => 1,
            _ => return Err("undeclared workspace write".into()),
        };
        let content = request["content"].as_str().ok_or("missing content")?;
        if !matches!(
            request["mode"].as_str(),
            Some("export" | "write" | "overwrite")
        ) || self.outputs[slot].is_some()
            || content.len() > OUTPUT_LIMIT
        {
            return Err("invalid workspace write".into());
        }
        self.outputs[slot] = Some(content.to_owned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SUMMARY: &str = include_str!("../../tests/fixtures/completeness/baseline/summary.json");
    const REPORT: &str = include_str!("../../tests/fixtures/completeness/baseline/report.html");
    fn staged() -> Workspace {
        let input = json!({
            "requirements.json":serde_json::from_str::<Value>(include_str!("../../tests/fixtures/completeness/baseline/requirements.json")).unwrap(),
            "inventory.json":serde_json::from_str::<Value>(include_str!("../../tests/fixtures/completeness/baseline/inventory.json")).unwrap()
        });
        let mut host = Workspace::stage(input.to_string().as_bytes()).unwrap();
        for name in ["requirements.json", "inventory.json"] {
            let value = host
                .read_file(&json!({"path":format!("/workspace/{name}")}))
                .unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(value.as_str().unwrap()).unwrap(),
                input[name]
            );
        }
        host
    }
    fn write(host: &mut Workspace, path: &str, text: &str) -> Result<(), String> {
        host.write_file(&json!({"path":path,"mode":"write","content":text}))
    }
    #[test]
    fn only_exact_names_and_single_bounded_writes() {
        let mut host = staged();
        for path in [
            "/workspace/../policy",
            "/workspace//summary.json",
            "/workspace/./inventory.json",
            "/workspace/credentials",
            "/workspace/summary.json\0",
            "requirements.json",
            "/tmp/report.html",
        ] {
            assert!(host.read_file(&json!({"path":path})).is_err());
            assert!(write(&mut host, path, "bad").is_err());
        }
        for name in ["requirements.json", "inventory.json"] {
            assert!(write(&mut host, &format!("/workspace/{name}"), "bad").is_err());
        }
        let path = "/workspace/summary.json";
        assert!(write(&mut host, path, &"x".repeat(OUTPUT_LIMIT + 1)).is_err());
        assert!(host
            .write_file(&json!({"path":path,"mode":"append","content":"x"}))
            .is_err());
        write(&mut host, path, SUMMARY).unwrap();
        assert!(write(&mut host, path, SUMMARY).is_err());
        assert!(host.read_file(&json!({"path":path})).is_err());
        assert!(host.collect().is_err());
    }
    #[cfg(unix)]
    #[test]
    fn host_symlink_cannot_alias_a_slot() {
        let link = std::env::temp_dir().join(format!("devlish-284-{}", std::process::id()));
        std::os::unix::fs::symlink("/workspace/requirements.json", &link).unwrap();
        let mut host = staged();
        let result = host.read_file(&json!({"path":link}));
        let write_result = write(&mut host, link.to_str().unwrap(), "bad");
        std::fs::remove_file(link).unwrap();
        assert!(result.is_err() && write_result.is_err());
    }
    #[test]
    fn interrupted_and_invalid_pairs_never_survive_into_the_next_session() {
        let mut active = staged();
        write(&mut active, "/workspace/summary.json", SUMMARY).unwrap();
        for (summary, report) in [
            ("{}", REPORT),
            ("bad", REPORT),
            (SUMMARY, &REPORT.replace("room:1", "room:8")),
        ] {
            let mut other = staged();
            write(&mut other, "/workspace/summary.json", summary).unwrap();
            write(&mut other, "/workspace/report.html", report).unwrap();
            assert!(other.collect().is_err());
        }
        let mut abandoned = staged();
        write(&mut abandoned, "/workspace/summary.json", SUMMARY).unwrap();
        drop(abandoned);
        write(&mut active, "/workspace/report.html", REPORT).unwrap();
        drop(active.collect().unwrap());
        assert!(staged().collect().is_err());
    }
}
