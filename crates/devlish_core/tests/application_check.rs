//! Exercise the installed CLI dispatch with isolated convention-v1 projects.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

const MANIFEST: &str = "name = 'sample'\nversion = '0.1'\nconvention = '1'\n";
const WORKFLOW: &str = "id = 'sample'\nentry = 'main.dvl'\n";
const ROUTE: &str = "sample_route equals record with \"POST\" as method and \"/sample\" as path and \"sample\" as workflow\nRespond with list of sample_route";
const EFFECT: &str =
    "Permissions:\n  Write files to \"effect.txt\"\nExport \"executed\" to \"effect.txt\"";

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "devlish-check-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let f = Self(root);
        f.write("devlish.toml", MANIFEST);
        for path in [
            "application.dvl",
            "boot.dvl",
            "lifecycle.dvl",
            "policies/application.dvl",
            "workflows/sample/main.dvl",
        ] {
            f.write(path, EFFECT);
        }
        for path in [
            "config/application.dvl",
            "config/environments/production.dvl",
            "config/environments/development.dvl",
        ] {
            f.write(path, "Respond with record with \"none\" as frontend");
        }
        f.write(
            "policies/limits.json",
            r#"{"instruction_limit":1,"effect_budget":{"total":1,"per_effect":{}}}"#,
        );
        f.write("config/routes.dvl", ROUTE);
        f.write("workflows/sample/workflow.toml", WORKFLOW);
        f.write("workflows/sample/input.schema.json", r#"{"type":"object"}"#);
        f.write("workflows/sample/output.schema.json", "true");
        f
    }
    fn root(&self) -> PathBuf {
        self.0.join("app")
    }
    fn write(&self, path: &str, content: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fn check(&self, args: &[&Path]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .current_dir(self.root())
            .env_remove("DEVLISH_VERIFIED_PROFILE")
            .env("DEVLISH_PATH", &self.0)
            .arg("check")
            .args(args)
            .output()
            .unwrap()
    }
    fn invalid(&self, diagnostic: &str) {
        let result = self.check(&[]);
        assert!(!result.status.success());
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(
            message.contains(diagnostic),
            "expected {diagnostic:?} in {message:?}"
        );
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn compiles_application_and_transitive_project_imports_without_effects() {
    let f = Fixture::new();
    f.write("workflows/sample/main.dvl", "Import \"shared.dvl\"");
    f.write(
        "lib/shared.dvl",
        "Use the math module\nImport \"effect.dvl\"",
    );
    f.write("lib/effect.dvl", EFFECT);
    for args in [vec![], vec![f.root()]] {
        let result = f.check(&args.iter().map(|p| p.as_path()).collect::<Vec<_>>());
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    assert!(!f.root().join("effect.txt").exists());
    assert!(!f.root().join(".devlish").exists());
}

#[test]
fn empty_route_registry_leaves_workflows_private() {
    let f = Fixture::new();
    f.write("config/routes.dvl", "# No public routes");
    f.write("config/environments/production.dvl", "");
    let result = f.check(&[]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn rejects_invalid_declarations_and_files_with_context() {
    for (path, contents, expected) in [
        ("devlish.toml", "name='legacy'", "convention"),
        ("devlish.toml", "convention=1", "convention"),
        (
            "workflows/sample/output.schema.json",
            r#"{"properties":{"bad":{"type":42}}}"#,
            "properties.bad",
        ),
        (
            "workflows/sample/output.schema.json",
            r#"{"required":"name"}"#,
            "required must be",
        ),
        (
            "config/routes.dvl",
            &ROUTE.replace("list of sample_route", "list of sample_route, sample_route"),
            "duplicate route POST /sample",
        ),
        (
            "config/routes.dvl",
            &ROUTE.replace("\"sample\"", "\"unknown\""),
            "unknown workflow",
        ),
        (
            "config/routes.dvl",
            &ROUTE.replace("/sample", "../x"),
            "invalid route",
        ),
        ("config/routes.dvl", EFFECT, "config/routes.dvl"),
        (
            "config/application.dvl",
            "Respond with record with \"/etc/file\" as policy",
            "policy must reference",
        ),
        (
            "config/environments/production.dvl",
            "Respond with record with \"other.json\" as limits",
            "limits must reference",
        ),
        (
            "workflows/z/workflow.toml",
            WORKFLOW,
            "duplicate workflow id",
        ),
        (
            "workflows/sample/workflow.toml",
            "id='other'\nentry='main.dvl'",
            "workflow id",
        ),
        (
            "workflows/sample/workflow.toml",
            &format!("{WORKFLOW}policy='../outside.dvl'"),
            "invalid .dvl reference",
        ),
        (
            "workflows/sample/workflow.toml",
            &format!("{WORKFLOW}output_schema='/outside.json'"),
            "invalid .json reference",
        ),
        (
            "workflows/sample/workflow.toml",
            &format!("{WORKFLOW}input_schema='absent.json'"),
            "absent.json",
        ),
        (
            "workflows/sample/input.schema.json",
            "[]",
            "input.schema.json",
        ),
        (
            "workflows/sample/output.schema.json",
            "{",
            "output.schema.json",
        ),
        (
            "workflows/sample/nested/helper.dvl",
            "Not a Devlish statement!",
            "nested/helper.dvl",
        ),
        (
            "policies/limits.json",
            r#"{"instruction_limit":0,"effect_budget":{}}"#,
            "instruction_limit",
        ),
        (
            "policies/limits.json",
            r#"{"instruction_limit":1,"effect_budget":{"total":1,"per_effect":{"respond":2}}}"#,
            "per-effect limit",
        ),
        (
            "policies/limits.json",
            r#"{"instruction_limit":1,"effect_budget":{},"extra":true}"#,
            "policies/limits.json",
        ),
    ] {
        let f = Fixture::new();
        f.write(path, contents);
        f.invalid(expected);
        assert!(!f.root().join("effect.txt").exists());
    }
    for path in [
        "boot.dvl",
        "config/routes.dvl",
        "policies/application.dvl",
        "workflows/sample/main.dvl",
        "workflows/sample/workflow.toml",
        "config/environments/development.dvl",
    ] {
        let f = Fixture::new();
        fs::remove_file(f.root().join(path)).unwrap();
        f.invalid(path);
    }
}

#[cfg(unix)]
#[test]
fn confines_discovery_references_and_recursive_compiler_reads() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let outside = f.0.join("outside.dvl");
    fs::write(&outside, EFFECT).unwrap();
    for path in [
        "workflows/sample/main.dvl",
        "workflows/sample/input.schema.json",
        "devlish.toml",
    ] {
        let link = f.root().join(path);
        let original = fs::read(&link).unwrap();
        fs::remove_file(&link).unwrap();
        symlink(&outside, &link).unwrap();
        f.invalid("outside the application");
        fs::remove_file(&link).unwrap();
        fs::write(&link, original).unwrap();
    }
    f.write("workflows/sample/main.dvl", "Import \"shared.dvl\"");
    f.write("lib/shared.dvl", "Import \"../../outside.dvl\"");
    f.invalid("import outside application");
    f.write(
        "lib/shared.dvl",
        &format!("Import \"{}\"", outside.display()),
    );
    f.invalid("absolute import path");
    symlink(&outside, f.root().join("lib/helper.dvl")).unwrap();
    for source in ["Import \"helper.dvl\"", "Use the helper module"] {
        f.write("lib/shared.dvl", source);
        f.invalid("import outside application");
    }
    f.write("lib/shared.dvl", "Import \"outside.dvl\"");
    f.invalid("Import not found");
    symlink(&f.0, f.root().join("workflows/escape")).unwrap();
    f.invalid("outside the application");
}

// Keep the example contract in the same static check path as an application.
// Reuse the existing effect fixture as an inert entry. No skill code is run.
#[test]
fn completeness_mapping_checks_both_schema_files_without_dispatch() {
    use serde_json::Value;
    let mapping: Value = serde_json::from_str(include_str!(
        "../../../docs/skill-contract/check-document-completeness.json"
    ))
    .unwrap();
    let workflow = &mapping["application"]["workflow"];
    let id = workflow["id"].as_str().unwrap();
    assert_eq!(id, "check-document-completeness");
    assert_eq!(mapping["catalog"]["id"], id);
    assert_eq!(mapping["application"]["convention"], "1");
    assert_eq!(mapping["contract_version"], 1);
    assert_eq!(
        mapping["release"].get("manifest_sha256"),
        Some(&Value::Null)
    );
    let f = Fixture::new();
    let feature = format!("workflows/{id}");
    // Leave the existing routed fixture in place. The skill is unexposed.
    let mut manifest = String::new();
    for key in ["id", "entry", "policy", "input_schema", "output_schema"] {
        let value = workflow[key].as_str().unwrap();
        assert_eq!(Path::new(value).file_name().unwrap(), value);
        manifest.push_str(&format!("{key} = '{value}'\n"));
    }
    f.write(&format!("{feature}/workflow.toml"), &manifest);
    for key in ["entry", "policy"] {
        let name = workflow[key].as_str().unwrap();
        let digest = mapping["source"]["files_sha256"][name].as_str().unwrap();
        assert!(
            digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid digest for {name}"
        );
        fs::copy(
            f.root().join("workflows/sample/main.dvl"),
            f.root().join(&feature).join(name),
        )
        .unwrap();
    }
    for (direction, access, source) in [
        (
            "input_schema",
            "read",
            include_str!("../../../docs/skill-contract/input.schema.json"),
        ),
        (
            "output_schema",
            "write",
            include_str!("../../../docs/skill-contract/output.schema.json"),
        ),
    ] {
        let schema: Value = serde_json::from_str(source).unwrap();
        let files = &mapping["workspace"][access];
        let required = schema["required"].as_array().unwrap();
        assert_eq!(required.len(), files.as_array().unwrap().len());
        assert_eq!(schema["additionalProperties"], false);
        let properties = schema["properties"].as_object().unwrap();
        assert_eq!(properties.len(), files.as_array().unwrap().len());
        for file in files.as_array().unwrap() {
            assert!(required.contains(file));
            assert!(properties.contains_key(file.as_str().unwrap()));
        }
        f.write(
            &format!("{feature}/{}", workflow[direction].as_str().unwrap()),
            source,
        );
    }
    let result = f.check(&[]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!f.root().join("effect.txt").exists());
    f.write(
        &format!("{feature}/input.schema.json"),
        r#"{"properties":{"inventory.json":{"type":"invalid"}}}"#,
    );
    f.invalid("properties.inventory.json");
}
