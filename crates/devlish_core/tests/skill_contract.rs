//! Retained synthetic DEVL-273 evidence, never dispatched to a VM.
use devlish_core::application_check::completeness::check;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

fn contract() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/skill-contract")
}
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/completeness")
        .join(name)
}
struct Scratch(PathBuf);
impl Scratch {
    fn new(from: &Path) -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "devlish-contract-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_file() {
                fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
            }
        }
        Self(dir)
    }
    fn edit(&self, name: &str, edit: impl FnOnce(&mut Value)) {
        let path = self.0.join(name);
        let mut value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        edit(&mut value);
        fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    }
    fn reject(&self, field: &str) {
        let err = check(&contract(), None, Some(&self.0), Some(&self.0)).unwrap_err();
        assert!(err.contains(field), "{field}: {err}");
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn fixtures_change_data_without_changing_identity() {
    let declared = check(&contract(), None, None, None).unwrap();
    assert_eq!(declared["source_checked"], false);
    for name in ["baseline", "changed", "known-structure"] {
        let dir = fixture(name);
        let output = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .args(["check", "--skill-contract"])
            .arg(contract())
            .arg("--inputs")
            .arg(&dir)
            .arg("--outputs")
            .arg(&dir)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let actual: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(actual["bindings"], declared["bindings"]);
        assert_eq!(actual["inputs_checked"], true);
        assert_eq!(actual["outputs_checked"], true);
    }
}

#[test]
fn identifies_bad_inputs_before_reading_outputs() {
    for (file, pointer, bad) in [
        ("requirements.json", "/rules/1/requirement_id", "R1"),
        ("requirements.json", "/site_ids/1", "P<&>"),
        ("requirements.json", "/rules/0/scope", "person"),
        ("requirements.json", "/structure", "unlisted"),
        ("requirements.json", "/stage", "unlisted"),
        ("inventory.json", "/evidence/0/review_state", "invalid"),
        ("inventory.json", "/evidence/1/target_id", "missing"),
        ("inventory.json", "/reviewed_targets/0", "unknown"),
    ] {
        let f = Scratch::new(&fixture("baseline"));
        f.edit(file, |v| *v.pointer_mut(pointer).unwrap() = json!(bad));
        fs::remove_file(f.0.join("summary.json")).unwrap();
        f.reject(&format!("{file}{pointer}"));
    }
    let f = Scratch::new(&fixture("baseline"));
    f.edit("inventory.json", |v| {
        v["evidence"][0]
            .as_object_mut()
            .unwrap()
            .remove("source_ref");
    });
    f.reject("inventory.json/evidence/0/source_ref");
}

#[test]
fn rejects_inconsistent_results_and_citations() {
    for (scenario, pointer, bad) in [
        ("baseline", "/stage", json!("closing")),
        ("baseline", "/matrix/0/requirement_ref", json!("invented")),
        ("baseline", "/matrix/0/target_id", json!("North")),
        ("baseline", "/matrix/1/evidence", json!([])),
        ("baseline", "/matrix/0/status", json!("partial")),
        ("changed", "/matrix/3/required", json!(true)),
        ("changed", "/matrix/7/status", json!("missing")),
    ] {
        let f = Scratch::new(&fixture(scenario));
        f.edit("summary.json", |v| *v.pointer_mut(pointer).unwrap() = bad);
        f.reject(&format!("summary.json{pointer}"));
    }
    let f = Scratch::new(&fixture("baseline"));
    f.edit("summary.json", |v| {
        v["matrix"].as_array_mut().unwrap().pop();
    });
    f.reject("summary.json/matrix/8");
    for (from, to, field) in [
        ("room:1", "room:999", "evidence/0"),
        ("&lt;signed&gt;", "<signed>", "evidence/0"),
        (">present<", ">missing<", "status"),
    ] {
        let f = Scratch::new(&fixture("baseline"));
        let path = f.0.join("report.html");
        fs::write(
            &path,
            fs::read_to_string(&path).unwrap().replacen(from, to, 1),
        )
        .unwrap();
        f.reject(&format!("report.html/table/0/{field}"));
    }
}

#[test]
fn rejects_changed_declarations_or_catalog_as_authority() {
    let name = "check-document-completeness.json";
    for field in [
        "/application/workflow/id",
        "/source/dependencies",
        "/source/files_sha256/app.dvl",
        "/operator/limits",
        "/operator/policy",
        "/workspace/write",
        "/contract_version",
        "/release/manifest_sha256",
    ] {
        let f = Scratch::new(&contract());
        f.edit(name, |v| {
            let fingerprint = v["catalog"]["fingerprint_sha256"].clone();
            *v.pointer_mut(field).unwrap() = fingerprint;
        });
        let error = check(&f.0, None, None, None).unwrap_err();
        assert!(error.contains(field), "{error}");
    }
    let f = Scratch::new(&contract());
    f.edit(name, |v| {
        v["catalog"].as_object_mut().unwrap().remove("revision");
    });
    assert!(check(&f.0, None, None, None)
        .unwrap_err()
        .contains("catalog/revision"));
    let f = Scratch::new(&contract());
    f.edit("input.schema.json", |v| {
        v["properties"]["inventory.json"] = json!(true)
    });
    assert!(check(&f.0, None, None, None)
        .unwrap_err()
        .contains("input.schema.json/properties/inventory.json"));
}

#[test]
fn duplicate_fields_and_missing_output_pairs_are_errors() {
    let f = Scratch::new(&fixture("baseline"));
    let path = f.0.join("inventory.json");
    let source = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        source.replacen(
            "\"review_state\":",
            "\"review_state\":\"invalid\",\"review_state\":",
            1,
        ),
    )
    .unwrap();
    f.reject("duplicate field \"review_state\"");
    fs::write(path, source).unwrap();
    fs::remove_file(f.0.join("report.html")).unwrap();
    f.reject("report.html");
    assert!(check(&contract(), None, None, Some(&f.0))
        .unwrap_err()
        .contains("--inputs"));
}
