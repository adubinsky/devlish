#![cfg(feature = "native")]

use devlish_audit::{hex, sha256, signing_message, Purpose};
use devlish_core::{compile_source_to_json, CompileOptions};
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};
struct Fixture {
    dir: PathBuf,
    key: Ed25519KeyPair,
    manifest: Value,
    profile: Value,
    requirements: Value,
}
fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}
impl Fixture {
    fn new() -> Self {
        // The production limit also applies to the actual runtime and the test
        // executable used by library-host fixtures. Fail before fixture setup
        // instead of cascading into missing-log and server-startup failures.
        for executable in [
            PathBuf::from(env!("CARGO_BIN_EXE_devlish-core")),
            std::env::current_exe().unwrap(),
        ] {
            let size = fs::metadata(&executable).unwrap().len();
            assert!(
                size <= devlish_audit::MAX_ARTIFACT_BYTES,
                "test executable {} is {size} bytes, above the verified artifact limit; \
                 rebuild with CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0",
                executable.display()
            );
        }
        let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "devlish-verified-{}",
            hex(key.public_key().as_ref())
        ));
        fs::create_dir(&dir).unwrap();
        let compile = |source| {
            compile_source_to_json(
                source,
                CompileOptions {
                    source_path: None,
                    search_paths: vec![],
                },
            )
            .unwrap()
            .into_bytes()
        };
        let policy = compile("Rule:\n  id: test.verified\n  version: 1.0.0\nRespond with:\n  allow: true\n  reason: \"Synthetic test permission\"");
        let program = compile("Respond with \"verified success\"");
        fs::write(dir.join("policy"), &policy).unwrap();
        fs::write(dir.join("program"), &program).unwrap();
        let runtime = fs::read(env!("CARGO_BIN_EXE_devlish-core")).unwrap();
        let mut artifacts = vec![
            json!({"id":"runtime","role":"runtime","sha256":sha256(&runtime)}),
            json!({"id":"program","role":"program","sha256":sha256(&program)}),
            json!({"id":"policy","role":"policy","sha256":sha256(&policy)}),
        ];
        let mut mapping = vec![
            json!({"id":"program","path":"program"}),
            json!({"id":"policy","path":"policy"}),
        ];
        for role in [
            "compiler",
            "tool-catalog",
            "permissions",
            "containment",
            "source-closure",
            "build-attestation",
        ] {
            let data = match role {
                "permissions" => bytes(
                    &json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["respond"],"instruction_limit":10000}),
                ),
                "tool-catalog" => bytes(
                    &json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":["respond"]}),
                ),
                "containment" => bytes(
                    &json!({"format":"devlish-containment-profile","format_version":1,"mode":"in-process"}),
                ),
                _ => role.as_bytes().to_vec(),
            };
            fs::write(dir.join(role), &data).unwrap();
            artifacts.push(json!({"id":role,"role":role,"sha256":sha256(&data)}));
            mapping.push(json!({"id":role,"path":role}));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let manifest = json!({"format":"devlish-release-manifest","format_version":1,"release_id":"synthetic-test", "environment":"test","target":"test-host","sequence":5,
            "valid_from":now-60,"valid_until":now+3600,"repository":"synthetic","commit":"test-commit","workflow":"test-release","policy_id":"test.verified","policy_version":"1.0.0","artifacts":artifacts});
        let requirements = json!({"format":"devlish-release-requirements","format_version":1,"environment":"test","target":"test-host","repository":"synthetic","commit":"test-commit","workflow":"test-release","policy_id":"test.verified","policy_version":"1.0.0","minimum_sequence":5,
            "evaluated_at":1,"revocations_valid_from":now-60,"revocations_valid_until":now+3600,"revoked_manifest_sha256":[],"authorized_release_keys":["test-release"]});
        let profile = json!({"format":"devlish-verified-profile","format_version":1,"manifest":"manifest.json","signature":"signature.json","trust":"trust.json","requirements":"requirements.json","admission_state":"admission.json","artifacts":mapping,"runtime_id":"runtime","program_id":"program","policy_id":"policy","permissions_id":"permissions","catalog_id":"tool-catalog","containment_id":"containment"});
        let trust = json!({"format":"devlish-audit-trust","format_version":1,"keys":[{"id":"test-release","public_key_hex":hex(key.public_key().as_ref()),"purposes":["release-manifest"],"revoked":false}]});
        fs::write(dir.join("trust.json"), bytes(&trust)).unwrap();
        let f = Self {
            dir,
            key,
            manifest,
            profile,
            requirements,
        };
        f.save();
        devlish_audit::admission::initialize(
            &f.dir.join("admission.json"),
            &bytes(&f.requirements),
        )
        .unwrap();
        f
    }
    fn save(&self) {
        let manifest = bytes(&self.manifest);
        let signature = json!({"format":"devlish-detached-signature","format_version":1,"algorithm":"ed25519","key_id":"test-release","purpose":"release-manifest","signature_hex":hex(self.key.sign(&signing_message(Purpose::ReleaseManifest,&manifest)).as_ref())});
        for (name, data) in [
            ("manifest.json", manifest),
            ("signature.json", bytes(&signature)),
            ("requirements.json", bytes(&self.requirements)),
            ("profile.json", bytes(&self.profile)),
        ] {
            fs::write(self.dir.join(name), data).unwrap();
        }
    }
    fn command(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .current_dir(&self.dir)
            .env("DEVLISH_VERIFIED_PROFILE", self.dir.join("profile.json"))
            .env_remove("DEVLISH_AUDIT_LOG")
            .env_remove("DEVLISH_CREDENTIALS_DIR")
            .args(args)
            .output()
            .unwrap()
    }
    fn run(&self) -> Output {
        self.command(&[
            "run-verified",
            "--policy-log",
            "run.jsonl",
            "--session-id",
            "test-session",
        ])
    }
    fn assert_no_dispatch(&self) {
        assert!(!self.dir.join("run.jsonl").exists());
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
#[test]
fn approved_snapshots_run_and_record_release_session_and_live_evaluation_time() {
    let f = Fixture::new();
    let result = f.run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("verified success"));
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    let start: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(start["record"]["session_id"], "test-session");
    assert_eq!(
        start["record"]["verified_release"]["release_manifest_sha256"],
        sha256(&bytes(&f.manifest))
    );
    assert!(
        start["record"]["verified_release"]["evaluated_at"]
            .as_u64()
            .unwrap()
            > 1
    );
    assert!(
        !f.run().status.success(),
        "must not overwrite an existing audit log"
    );
}
#[test]
fn changed_artifact_and_wrong_runtime_fail_before_log_or_execution() {
    let f = Fixture::new();
    fs::write(f.dir.join("program"), b"changed").unwrap();
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
    let mut f = Fixture::new();
    f.manifest["artifacts"][0]["sha256"] = json!("0".repeat(64));
    f.save();
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}
#[test]
fn caller_cannot_override_policy_or_use_unsupported_execution_route() {
    let f = Fixture::new();
    for args in [
        vec!["run", "program"],
        vec!["serve"],
        vec!["mcp"],
        vec!["harness", "resume"],
        vec!["repl"],
        vec![
            "run-verified",
            "--policy-log",
            "run.jsonl",
            "--session-id",
            "test",
            "--policy",
            "weaker.json",
        ],
    ] {
        assert!(!f.command(&args).status.success(), "{args:?}");
        f.assert_no_dispatch();
    }
}
#[test]
fn expired_release_cannot_replay_an_old_operator_evaluation_time() {
    let mut f = Fixture::new();
    f.manifest["valid_from"] = json!(1);
    f.manifest["valid_until"] = json!(10);
    f.requirements["evaluated_at"] = json!(2);
    f.save();
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}
#[test]
fn policy_metadata_must_match_compiled_snapshot() {
    let mut f = Fixture::new();
    f.manifest["policy_id"] = json!("other");
    f.requirements["policy_id"] = json!("other");
    f.save();
    let result = f.run();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("verified execution rejected"));
    f.assert_no_dispatch();
}

#[test]
fn persisted_floor_rejects_older_release_even_if_requirements_are_lowered() {
    let mut f = Fixture::new();
    assert!(f.run().status.success());
    f.manifest["sequence"] = json!(4);
    f.requirements["minimum_sequence"] = json!(1);
    f.save();
    let result = f.command(&[
        "run-verified",
        "--policy-log",
        "older.jsonl",
        "--session-id",
        "older",
    ]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("verified execution rejected"));
    assert!(!f.dir.join("older.jsonl").exists());
}
#[test]
fn missing_state_requires_explicit_operator_recovery() {
    let f = Fixture::new();
    fs::remove_file(f.dir.join("admission.json")).unwrap();
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}

fn replace_compiled(f: &mut Fixture, id: &str, source: &str) {
    let data = compile_source_to_json(
        source,
        CompileOptions {
            source_path: None,
            search_paths: vec![],
        },
    )
    .unwrap();
    replace_bytecode(f, id, &data);
}
fn replace_bytecode(f: &mut Fixture, id: &str, data: &str) {
    fs::write(f.dir.join(id), data).unwrap();
    for artifact in f.manifest["artifacts"].as_array_mut().unwrap() {
        if artifact["id"] == id {
            artifact["sha256"] = json!(sha256(data.as_bytes()));
        }
    }
    f.save();
}
#[test]
fn verified_loop_control_does_not_recover_failures_outside_try() {
    for loop_header in [
        "While n is less than 2",
        "Until n equals 2",
        "For each item in list of 1, 2",
    ] {
        for control in ["Set n to n", "Stop loop", "Start next iteration"] {
            let mut f = Fixture::new();
            let source = format!(
                "Set n to 0\n{loop_header}:\n  Set n to n plus 1\n  Try:\n    {control}\n  Otherwise:\n    Respond with \"stale recovery\"\nFail with \"outside recovery\""
            );
            replace_compiled(&mut f, "program", &source);
            let result = f.run();
            assert!(!result.status.success(), "{loop_header}, {control}");
            assert!(result.stdout.is_empty());
            let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
            let records: Vec<Value> = log
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap()["record"].clone())
                .collect();
            assert_eq!(records[0]["session_id"], "test-session");
            assert_eq!(
                records[0]["verified_release"]["release_manifest_sha256"],
                sha256(&bytes(&f.manifest))
            );
            assert!(!log.contains("effect_decision"));
            assert!(!log.contains("effect_outcome"));
            assert_eq!(records.last().unwrap()["type"], "policy_run_finished");
            assert_eq!(records.last().unwrap()["success"], false);
        }
    }
}

#[test]
fn verified_failures_and_fallback_results_do_not_disclose_program_data() {
    let marker = "SYNTHETIC_NPPI_000_12_3456";
    for source in [
        format!("Fail with \"{marker}\""),
        format!("Set secret to \"{marker}\""),
    ] {
        let mut f = Fixture::new();
        replace_compiled(&mut f, "program", &source);
        let result = f.run();
        assert!(!String::from_utf8_lossy(&result.stdout).contains(marker));
        assert!(!String::from_utf8_lossy(&result.stderr).contains(marker));
        let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
        assert!(!log.contains(marker));
    }
}
#[test]
fn policy_denial_reason_cannot_leak_synthetic_nppi_to_logs_or_cli() {
    let marker = "SYNTHETIC_NPPI_000_12_3456";
    let mut f = Fixture::new();
    replace_compiled(&mut f,"policy",&format!("Rule:\n  id: test.verified\n  version: 1.0.0\nRespond with:\n  allow: false\n  reason: \"{marker}\""));
    replace_compiled(&mut f, "program", &format!("Respond with \"{marker}\""));
    let result = f.run();
    assert!(!result.status.success());
    assert!(!String::from_utf8_lossy(&result.stdout).contains(marker));
    assert!(!String::from_utf8_lossy(&result.stderr).contains(marker));
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    assert!(!log.contains(marker));
    assert!(log.contains("reason_sha256"));
}

fn replace_json(f: &mut Fixture, id: &str, data: Value) {
    let data = bytes(&data);
    fs::write(f.dir.join(id), &data).unwrap();
    for artifact in f.manifest["artifacts"].as_array_mut().unwrap() {
        if artifact["id"] == id {
            artifact["sha256"] = json!(sha256(&data));
        }
    }
    f.save();
}
#[test]
fn signed_permissions_limit_effects_even_when_devlish_policy_allows_them() {
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":[],"instruction_limit":1000}),
    );
    let result = f.run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    let decision: Value = serde_json::from_str(log.lines().nth(1).unwrap()).unwrap();
    assert_eq!(decision["record"]["allow"], false);
    assert_eq!(decision["record"]["effect"], "respond");
    assert!(!log.contains("effect_outcome"));
}
#[test]
fn signed_instruction_budget_stops_nonterminating_program() {
    let mut f = Fixture::new();
    replace_compiled(&mut f, "program", "While true:\n  Set x to 1");
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":[],"instruction_limit":100}),
    );
    assert!(!f.run().status.success());
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    let finish: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(finish["record"]["success"], false);
}
#[test]
fn unsupported_containment_and_uncatalogued_effects_fail_before_execution() {
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "containment",
        json!({"format":"devlish-containment-profile","format_version":1,"mode":"hardware-isolated"}),
    );
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["write_file"],"instruction_limit":1000}),
    );
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}

#[test]
fn raw_evidence_requires_operator_opt_in_before_dispatch() {
    let f = Fixture::new();
    let result = f.command(&[
        "run-verified",
        "--policy-log",
        "run.jsonl",
        "--session-id",
        "test-session",
        "--policy-evidence",
    ]);
    assert!(!result.status.success());
    f.assert_no_dispatch();
}

#[test]
fn verified_evidence_replays_with_release_permissions_and_redacted_diagnostics() {
    let mut f = Fixture::new();
    f.profile["allow_raw_evidence"] = json!(true);
    f.save();
    let result = f.command(&[
        "run-verified",
        "--policy-log",
        "run.jsonl",
        "--session-id",
        "test-session",
        "--policy-evidence",
    ]);
    assert!(result.status.success());
    assert_process_replays(&f);
}

fn assert_process_replays(f: &Fixture) {
    assert_process_replays_with_runtime(f, PathBuf::from(env!("CARGO_BIN_EXE_devlish-core")), None);
}
fn assert_process_replays_with_runtime(f: &Fixture, runtime: PathBuf, evaluated_at: Option<u64>) {
    let files: Vec<_> = ["runtime", "program", "policy"]
        .iter()
        .map(|id| {
            let path = if *id == "runtime" {
                runtime.clone()
            } else {
                f.dir.join(id)
            };
            json!({"id":id,"role":id,"path":path,"sha256":sha256(&fs::read(&path).unwrap())})
        })
        .collect();
    fs::write(
        f.dir.join("app-manifest.json"),
        bytes(&json!({"format":"devlish-application-manifest","format_version":1,"files":files})),
    )
    .unwrap();
    fs::write(f.dir.join("cases.json"),bytes(&json!([{"name":"response","input":{"effect":"respond","request":"verified success"},"expected":{"allow":true,"reason":"Synthetic test permission"}}]))).unwrap();
    fs::write(f.dir.join("input.json"), b"{}").unwrap();
    let audit = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .current_dir(&f.dir)
            .env_remove("DEVLISH_VERIFIED_PROFILE")
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };
    audit(&[
        "report",
        "application",
        "app-manifest.json",
        "--output",
        "app-report.json",
    ]);
    audit(&[
        "report",
        "policy",
        "policy",
        "cases.json",
        "--output",
        "policy-report.json",
    ]);
    let args = [
        "report",
        "process",
        "program",
        "policy",
        "input.json",
        "run.jsonl",
        "app-report.json",
        "policy-report.json",
    ];
    let one = audit(&args);
    let two = audit(&args);
    assert_eq!(one.stdout, two.stdout);
    let report: Value = serde_json::from_slice(&one.stdout).unwrap();
    assert_eq!(report["passed"], true);
    // Independently bind a receipt to a real CLI log, including budget denials.
    let mut trust: Value =
        serde_json::from_slice(&fs::read(f.dir.join("trust.json")).unwrap()).unwrap();
    trust["keys"][0]["purposes"] = json!(["release-manifest", "audit-receipt"]);
    // Explicit evaluation time: historical verification is separate from fresh admission.
    let mut requirements = f.requirements.clone();
    requirements["require_recorded_controls"] = json!(true);
    requirements["evaluated_at"] = json!(evaluated_at.unwrap_or_else(|| SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()));
    let release = devlish_audit::release::verify_release(
        &bytes(&f.manifest),
        &fs::read(f.dir.join("signature.json")).unwrap(),
        &bytes(&trust),
        &bytes(&requirements),
        |id| {
            fs::read(if id == "runtime" {
                runtime.clone()
            } else {
                f.dir.join(id)
            })
            .map_err(|e| e.to_string())
        },
    )
    .unwrap();
    let log = fs::read(f.dir.join("run.jsonl")).unwrap();
    let start: Value = serde_json::from_slice(log.split(|b| *b == b'\n').next().unwrap()).unwrap();
    let session = start["record"]["session_id"].as_str().unwrap();
    let receipt = release
        .prepare_receipt(&log, session, devlish_audit::receipt::ReceiptKind::Terminal)
        .unwrap();
    let signature = json!({"format":"devlish-detached-signature","format_version":1,"algorithm":"ed25519","key_id":"test-release","purpose":"audit-receipt","signature_hex":hex(f.key.sign(&signing_message(Purpose::AuditReceipt,&receipt)).as_ref())});
    let bound = release
        .bind_receipt(
            &log,
            &receipt,
            &bytes(&signature),
            &bytes(&trust),
            &sha256(&receipt),
            session,
        )
        .unwrap();
    assert!(bound.recorded_controls_match_release);
    assert!(!bound.execution_origin_verified && !bound.policy_enforcement_verified);
}

fn model_route() -> Value {
    json!({"format":"devlish-model-route","format_version":1,"provider":"openrouter",
        "model":"synthetic/approved-model","credential":"SYNTHETIC_MODEL_KEY",
        "timeout_seconds":1,"max_request_bytes":4096,"max_response_bytes":4096,"max_tokens":100})
}

fn jev_batch() -> Value {
    let mut batch: Value = serde_json::from_str(include_str!(
        "../../devlish_llm/tests/fixtures/jev_batch.json"
    ))
    .unwrap();
    batch["model"] = json!("jev-1.13.0");
    batch
}

fn permit_jev(f: &mut Fixture) {
    replace_json(
        f,
        "tool-catalog",
        serde_json::from_str(include_str!("../../../examples/jev_checklist/catalog.json")).unwrap(),
    );
    replace_json(
        f,
        "permissions",
        serde_json::from_str(include_str!(
            "../../../examples/jev_checklist/permissions.json"
        ))
        .unwrap(),
    );
    replace_compiled(
        f,
        "program",
        include_str!("../../../examples/jev_checklist/check.dvl"),
    );
    replace_compiled(
        f,
        "policy",
        &include_str!("../../../examples/jev_checklist/policy.dvl")
            .replace("dealstar.jev_document_check_policy", "test.verified"),
    );
}

#[test]
fn signed_jev_route_is_admitted_and_missing_credentials_fail_inside_the_recorded_effect() {
    let mut f = Fixture::new();
    permit_jev(&mut f);
    let input = json!({"batch":jev_batch()}).to_string();
    let result = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
        .current_dir(&f.dir)
        .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
        .env_remove("JEV_API_KEY")
        .env_remove("DEVLISH_CREDENTIALS_DIR")
        .args([
            "run-verified",
            "--policy-log",
            "run.jsonl",
            "--session-id",
            "jev-test",
            "--input",
            &input,
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    let records: Vec<Value> = log
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(records[1]["record"]["effect"], "llm_complete");
    assert_eq!(records[1]["record"]["allow"], true);
    assert_eq!(records[2]["record"]["outcome"]["status"], "failed");
    assert!(records[2]["record"]["outcome"]["error_sha256"].is_string());
    for private in [
        "Example Solar",
        "SYNTHETIC TEST DOCUMENT",
        "document_text",
        "probabilities",
    ] {
        assert!(!log.contains(private));
    }
}

#[test]
fn unsigned_jev_catalog_changes_fail_before_any_run_log_or_dispatch() {
    let mut f = Fixture::new();
    permit_jev(&mut f);
    let mut catalog: Value =
        serde_json::from_slice(&fs::read(f.dir.join("tool-catalog")).unwrap()).unwrap();
    catalog["llm_route"]["model"] = json!("jev-1.12.0");
    fs::write(f.dir.join("tool-catalog"), bytes(&catalog)).unwrap();
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}

#[test]
#[ignore = "Explicit synthetic live API smoke test; requires operator-provided JEV_API_KEY"]
fn signed_jev_program_runs_the_live_synthetic_batch() {
    assert!(
        std::env::var("JEV_API_KEY").is_ok(),
        "operator must provide JEV_API_KEY"
    );
    let mut f = Fixture::new();
    permit_jev(&mut f);
    let input = json!({"batch":jev_batch()}).to_string();
    let result = f.command(&[
        "run-verified",
        "--policy-log",
        "run.jsonl",
        "--session-id",
        "jev-live-test",
        "--input",
        &input,
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let response: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(response["evaluation"]["model"], "jev-1.13.0");
    assert_eq!(
        response["evaluation"]["answers"]["document_type"]["choice"],
        "insurance"
    );
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    assert!(!log.contains("Example Solar"));
    assert!(!log.contains("probabilities"));
}
fn permit_model(f: &mut Fixture, route: Option<Value>) {
    let mut catalog =
        json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":["llm_complete"]});
    if let Some(route) = route {
        catalog["llm_route"] = route;
    }
    replace_json(f, "tool-catalog", catalog);
    replace_json(
        f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["llm_complete"],"instruction_limit":1000}),
    );
}
#[test]
fn model_permission_requires_an_approved_signed_route_before_admission() {
    for route in [
        None,
        Some(json!({"provider":"openrouter","base_url":"http://unapproved.invalid"})),
    ] {
        let mut f = Fixture::new();
        permit_model(&mut f, route);
        let result = f.run();
        assert!(!result.status.success());
        f.assert_no_dispatch();
    }
}
#[test]
fn verified_model_calls_cannot_fall_back_to_mutable_user_routing() {
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut f = Fixture::new();
    permit_model(&mut f, Some(model_route()));
    replace_compiled(&mut f,"program","Permissions:\n  Call language models\nSend \"public\" to the model \"synthetic/other-model\" expecting JSON and save as plan");
    f.profile["allow_raw_evidence"] = json!(true);
    f.save();
    fs::write(f.dir.join("untrusted.toml"),format!("default_provider = \"ollama\"\ndefault_model = \"synthetic/other-model\"\n[ollama]\nbase_url = \"http://{}\"\n",listener.local_addr().unwrap())).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
        .current_dir(&f.dir)
        .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
        .env("DEVLISH_CONFIG", f.dir.join("untrusted.toml"))
        .args([
            "run-verified",
            "--policy-log",
            "run.jsonl",
            "--session-id",
            "test-session",
            "--policy-evidence",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let records: Vec<Value> = fs::read_to_string(f.dir.join("run.jsonl"))
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(records[1]["record"]["allow"], true);
    assert_eq!(
        records[2]["record"]["exchange"]["err"],
        "model request conflicts with approved route"
    );
    assert_eq!(records.last().unwrap()["record"]["success"], false);
}

fn library_fixture() -> Fixture {
    let mut f = Fixture::new();
    let runtime = fs::read(std::env::current_exe().unwrap()).unwrap();
    for artifact in f.manifest["artifacts"].as_array_mut().unwrap() {
        if artifact["id"] == "runtime" {
            artifact["sha256"] = json!(sha256(&runtime));
        }
    }
    f.save();
    f
}
#[derive(Default)]
struct LibraryHost {
    responses: Vec<Value>,
    events: usize,
}
impl devlish_vm::HostEffects for LibraryHost {
    fn emit_event(&mut self, _: &Value) {
        self.events += 1;
    }
    fn write_file(&mut self, _: &Value) -> Result<(), String> {
        panic!("unexpected write")
    }
    fn respond(&mut self, value: &Value) -> Result<(), String> {
        self.responses.push(value.clone());
        Ok(())
    }
}
#[test]
fn shared_admitted_session_executes_retained_snapshots_after_path_substitution() {
    let f = library_fixture();
    let session = devlish_core::verified_session::VerifiedSession::admit(
        &f.dir.join("profile.json"),
        "shared-session",
        false,
    )
    .unwrap();
    assert_eq!(session.program_path(), f.dir.join("program"));
    assert!(session.model_route().is_none());
    for path in ["program", "policy", "permissions", "tool-catalog"] {
        fs::write(f.dir.join(path), b"tampered after admission").unwrap();
    }
    let mut host = LibraryHost::default();
    let completion = session
        .execute(
            json!({"private":"SYNTHETIC_PRIVATE_INPUT"}),
            &f.dir.join("shared.jsonl"),
            &mut host,
        )
        .unwrap();
    assert!(completion.response_emitted);
    assert!(!completion.paused);
    assert_eq!(host.responses, vec![json!("verified success")]);
    assert_eq!(host.events, 0);
    let log = fs::read_to_string(f.dir.join("shared.jsonl")).unwrap();
    assert!(!log.contains("SYNTHETIC_PRIVATE_INPUT"));
    let start: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(start["record"]["session_id"], "shared-session");
    assert_eq!(
        start["record"]["verified_release"]["release_manifest_sha256"],
        sha256(&bytes(&f.manifest))
    );
}
#[test]
fn shared_session_rejects_log_reuse_before_effects() {
    let f = library_fixture();
    fs::write(f.dir.join("occupied.jsonl"), b"existing evidence").unwrap();
    let session = devlish_core::verified_session::VerifiedSession::admit(
        &f.dir.join("profile.json"),
        "shared-session",
        false,
    )
    .unwrap();
    let mut host = LibraryHost::default();
    assert!(session
        .execute(json!({}), &f.dir.join("occupied.jsonl"), &mut host)
        .is_err());
    assert!(host.responses.is_empty());
    assert_eq!(
        fs::read(f.dir.join("occupied.jsonl")).unwrap(),
        b"existing evidence"
    );
}
#[test]
fn shared_session_validates_correlation_id_and_operator_evidence_consent() {
    let f = library_fixture();
    for id in ["", "../escape", "space id", "nonascii-é"] {
        assert!(devlish_core::verified_session::VerifiedSession::admit(
            &f.dir.join("profile.json"),
            id,
            false
        )
        .is_err());
    }
    assert!(devlish_core::verified_session::VerifiedSession::admit(
        &f.dir.join("profile.json"),
        "valid",
        true
    )
    .is_err());
    assert!(!f.dir.join("run.jsonl").exists());
}
#[cfg(unix)]
#[test]
fn shared_session_retains_rollback_lock_through_effect_dispatch() {
    use std::os::fd::AsRawFd;
    struct LockHost {
        state: fs::File,
        calls: usize,
    }
    impl devlish_vm::HostEffects for LockHost {
        fn emit_event(&mut self, _: &Value) {}
        fn write_file(&mut self, _: &Value) -> Result<(), String> {
            panic!("unexpected write")
        }
        fn respond(&mut self, _: &Value) -> Result<(), String> {
            assert_eq!(
                unsafe { libc::flock(self.state.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
                -1
            );
            assert_eq!(
                std::io::Error::last_os_error().kind(),
                std::io::ErrorKind::WouldBlock
            );
            self.calls += 1;
            Ok(())
        }
    }
    let f = library_fixture();
    let session = devlish_core::verified_session::VerifiedSession::admit(
        &f.dir.join("profile.json"),
        "shared-session",
        false,
    )
    .unwrap();
    let mut host = LockHost {
        state: fs::File::open(f.dir.join("admission.json")).unwrap(),
        calls: 0,
    };
    session
        .execute(json!({}), &f.dir.join("shared.jsonl"), &mut host)
        .unwrap();
    assert_eq!(host.calls, 1);
    assert_eq!(
        unsafe { libc::flock(host.state.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
}

#[test]
fn shared_session_anchors_relative_paths_before_working_directory_changes() {
    const CHILD: &str = "DEVLISH_TEST_RELATIVE_SESSION";
    if std::env::var_os(CHILD).is_some() {
        // Only this isolated child changes cwd; the parallel test runner does not.
        let original = std::env::current_dir().unwrap();
        let expected = fs::read(original.join("program")).unwrap();
        let session = devlish_core::verified_session::VerifiedSession::admit(
            std::path::Path::new("profile.json"),
            "relative-session",
            false,
        )
        .unwrap();
        std::env::set_current_dir(original.join("other")).unwrap();
        assert_eq!(
            fs::read(session.program_path()).unwrap(),
            expected,
            "credential lookup must remain anchored to the admitted program directory"
        );
        assert!(session.program_path().is_absolute());
        return;
    }
    let f = library_fixture();
    fs::create_dir(f.dir.join("other")).unwrap();
    fs::write(f.dir.join("other/program"), b"synthetic other directory").unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .current_dir(&f.dir)
        .env(CHILD, "1")
        .args([
            "--exact",
            "shared_session_anchors_relative_paths_before_working_directory_changes",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
struct VerifiedServer {
    child: std::process::Child,
    url: String,
}
#[cfg(unix)]
impl VerifiedServer {
    fn start(f: &Fixture) -> Self {
        Self::start_with_credentials(f, None)
    }
    fn start_with_credentials(f: &Fixture, credentials: Option<&std::path::Path>) -> Self {
        Self::start_inner(f, credentials, None)
    }
    fn start_inner(
        f: &Fixture,
        credentials: Option<&std::path::Path>,
        workflows: Option<&std::path::Path>,
    ) -> Self {
        Self::start_limited(f, credentials, workflows, None)
    }

    fn start_limited(
        f: &Fixture,
        credentials: Option<&std::path::Path>,
        workflows: Option<&std::path::Path>,
        limit: Option<libc::rlim_t>,
    ) -> Self {
        use std::{io::BufRead, os::unix::fs::PermissionsExt, process::Stdio};
        let logs = f.dir.join("http-logs");
        if !logs.exists() {
            fs::create_dir(&logs).unwrap();
            fs::set_permissions(&logs, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_devlish-core"));
        command
            .env_remove("HOME")
            .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
            .env("DEVLISH_SERVE_TOKEN", "a".repeat(64))
            .env_remove("DEVLISH_AUDIT_LOG")
            .env_remove("DEVLISH_CREDENTIALS_DIR")
            .args(["serve-verified", "--bind", "127.0.0.1:0", "--log-dir"])
            .arg(logs)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(directory) = workflows {
            command.arg("--workflow-state-dir").arg(directory);
        }
        if let Some(directory) = credentials {
            command
                .env("DEVLISH_CREDENTIALS_DIR", directory)
                .env("DEVLISH_SERVE_TOKEN", "b".repeat(64));
        }
        if let Some(cap) = limit {
            use std::os::unix::process::CommandExt;
            // SAFETY: only the child is affected. Use async-signal-safe calls
            // before exec. Return EFBIG to the writer instead of killing it.
            unsafe {
                command.pre_exec(move || {
                    let lim = libc::rlimit {
                        rlim_cur: cap,
                        rlim_max: cap,
                    };
                    if libc::signal(libc::SIGXFSZ, libc::SIG_IGN) == libc::SIG_ERR
                        || libc::setrlimit(libc::RLIMIT_FSIZE, &lim) != 0
                    {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        let mut child = command.spawn().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(stdout);
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            let _ = tx.send(line);
            // Drain until the owned child exits; private output is checked in logs/body.
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
        });
        let mut server = Self {
            child,
            url: String::new(),
        };
        let line = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        server.url = format!(
            "http://{}",
            line.trim()
                .strip_prefix("verified service listening on ")
                .expect("service must start")
        );
        server
    }
    fn request(&self, method: &str, path: &str, authorized: bool, body: &str) -> (u16, Value) {
        self.request_using_token(
            method,
            path,
            authorized.then(|| "a".repeat(64)).as_deref(),
            body,
        )
    }
    fn request_using_token(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: &str,
    ) -> (u16, Value) {
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(5))
            .build();
        let mut request = agent.request(method, &format!("{}{path}", self.url));
        if let Some(token) = token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let result = if method == "GET" {
            request.call()
        } else {
            request.send_string(body)
        };
        let response = match result {
            Ok(r) | Err(ureq::Error::Status(_, r)) => r,
            Err(e) => panic!("local request failed: {e}"),
        };
        (
            response.status(),
            serde_json::from_str(&response.into_string().unwrap()).unwrap(),
        )
    }
}
#[cfg(unix)]
impl Drop for VerifiedServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(unix)]
#[test]
fn verified_http_authentication_schema_and_duplicate_sessions_fail_closed() {
    let f = Fixture::new();
    let server = VerifiedServer::start(&f);
    let private = "synthetic-private-input";
    let body = json!({"session_id":"http-test", "input":private}).to_string();
    assert_eq!(server.request("POST", "/v1/run", false, &body).0, 401);
    assert_eq!(server.request("GET", "/v1/health", false, "").0, 401);
    assert_eq!(
        server.request("GET", "/v1/health", true, "").1["execution_origin_verified"],
        false
    );
    assert_eq!(server.request("POST", "/v1/compile", true, &body).0, 404);
    assert_eq!(
        server
            .request(
                "POST",
                "/v1/run",
                true,
                &json!({"session_id":"bad", "input":null,"policy":"weaker"}).to_string()
            )
            .0,
        400
    );
    assert_eq!(
        server
            .request("POST", "/v1/run", true, &"x".repeat(65_537))
            .0,
        413
    );
    assert_eq!(
        server
            .request(
                "POST",
                "/v1/run",
                true,
                &json!({"session_id":"../escape", "input":null}).to_string()
            )
            .0,
        503
    );
    assert_eq!(fs::read_dir(f.dir.join("http-logs")).unwrap().count(), 0);
    let (status, result) = server.request("POST", "/v1/run", true, &body);
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["responses"], json!(["verified success"]));
    assert!(!result.to_string().contains(private));
    let path = f.dir.join("http-logs/http-test.jsonl");
    let log = fs::read(&path).unwrap();
    assert!(!String::from_utf8_lossy(&log).contains(private));
    assert_eq!(server.request("POST", "/v1/run", true, &body).0, 409);
    assert_eq!(fs::read(path).unwrap(), log);
    // Admission is repeated per request, not merely at daemon startup.
    fs::write(f.dir.join("program"), "tampered").unwrap();
    assert_eq!(
        server
            .request(
                "POST",
                "/v1/run",
                true,
                &json!({"session_id":"after-tamper", "input":null}).to_string()
            )
            .0,
        503
    );
    assert!(!f.dir.join("http-logs/after-tamper.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn verified_http_denial_discards_buffered_output_and_private_errors() {
    let mut f = Fixture::new();
    replace_compiled(&mut f, "policy", "Rule:\n  id: test.verified\n  version: 1.0.0\nRespond with:\n  allow: false\n  reason: \"synthetic-private-reason\"");
    let server = VerifiedServer::start(&f);
    let (status, result) = server.request(
        "POST",
        "/v1/run",
        true,
        &json!({"session_id":"denied", "input":null}).to_string(),
    );
    assert_eq!(status, 500);
    assert!(!result.to_string().contains("synthetic-private-reason"));
    assert!(result.get("responses").is_none());
    assert!(f.dir.join("http-logs/denied.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn verified_http_execution_failure_withholds_private_diagnostics() {
    let mut f = Fixture::new();
    replace_compiled(&mut f, "program", "Fail with \"synthetic-private-failure\"");
    let server = VerifiedServer::start(&f);
    let (status, result) = server.request(
        "POST",
        "/v1/run",
        true,
        &json!({"session_id":"failed", "input":null}).to_string(),
    );
    assert_eq!(status, 500);
    assert!(!result.to_string().contains("synthetic-private-failure"));
    assert!(result.get("responses").is_none());
    assert_eq!(
        server
            .request(
                "POST",
                "/v1/run",
                true,
                &json!({"session_id":"failed", "input":null}).to_string()
            )
            .0,
        409
    );
}

#[cfg(unix)]
#[test]
fn verified_http_startup_rejects_unsafe_binding_storage_and_missing_authentication() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let logs = f.dir.join("logs");
    fs::create_dir(&logs).unwrap();
    fs::set_permissions(&logs, fs::Permissions::from_mode(0o755)).unwrap();
    for (bind, token) in [
        ("0.0.0.0:0", Some("a".repeat(64))),
        ("127.0.0.1:0", None),
        ("127.0.0.1:0", Some("short".into())),
        ("127.0.0.1:0", Some("a".repeat(64))),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_devlish-core"));
        command
            .env_remove("HOME")
            .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
            .env_remove("DEVLISH_CREDENTIALS_DIR")
            .env_remove("DEVLISH_SERVE_TOKEN");
        if let Some(token) = token {
            command.env("DEVLISH_SERVE_TOKEN", token);
        }
        let output = command
            .args(["serve-verified", "--bind", bind, "--log-dir"])
            .arg(&logs)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(!String::from_utf8_lossy(&output.stdout).contains("listening"));
    }
}

#[test]
fn signed_effect_budget_denial_replays_without_live_effects() {
    let mut f = Fixture::new();
    f.profile["allow_raw_evidence"] = json!(true);
    replace_compiled(&mut f, "program", "Read the current unix time as first\nRead the current unix time as second\nRespond with \"verified success\"");
    replace_json(
        &mut f,
        "tool-catalog",
        json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":["clock_now","respond"]}),
    );
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["clock_now","respond"],"instruction_limit":1000,"effect_budget":{"total":3,"per_effect":{"clock_now":1}}}),
    );
    let result = f.command(&[
        "run-verified",
        "--policy-log",
        "run.jsonl",
        "--session-id",
        "budget-test",
        "--policy-evidence",
    ]);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let records: Vec<Value> = fs::read_to_string(f.dir.join("run.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["record"].clone())
        .collect();
    assert_eq!(
        records[0]["verified_release"]["effect_budget"],
        json!({"total":3,"per_effect":{"clock_now":1}})
    );
    assert_eq!(
        records
            .iter()
            .filter(|r| r["type"] == "effect_outcome")
            .count(),
        1
    );
    assert_eq!(records[3]["allow"], false);
    assert_eq!(records.last().unwrap()["success"], false);
    assert_process_replays(&f);
}

#[test]
fn signed_effect_budget_with_unknown_permission_fails_before_log() {
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["respond"],"instruction_limit":1000,"effect_budget":{"total":1,"per_effect":{"llm_complete":1}}}),
    );
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}

#[cfg(unix)]
#[test]
fn verified_http_enforces_the_same_signed_effect_budget() {
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["respond"],"instruction_limit":1000,"effect_budget":{"total":1,"per_effect":{"respond":0}}}),
    );
    let server = VerifiedServer::start(&f);
    let (status, response) = server.request(
        "POST",
        "/v1/run",
        true,
        &json!({"session_id":"budget-http","input":null}).to_string(),
    );
    assert_eq!(status, 500);
    assert!(response.get("responses").is_none());
    let log = fs::read_to_string(f.dir.join("http-logs/budget-http.jsonl")).unwrap();
    assert!(!log.contains("effect_outcome"));
    assert_eq!(
        serde_json::from_str::<Value>(log.lines().nth(1).unwrap()).unwrap()["record"]["allow"],
        false
    );
}

#[cfg(unix)]
#[test]
fn invalid_operator_credential_source_rejects_cli_before_log() {
    let f = Fixture::new();
    let output = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
        .current_dir(&f.dir)
        .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
        .env(
            "DEVLISH_CREDENTIALS_DIR",
            f.dir.join("missing-sensitive-directory"),
        )
        .args([
            "run-verified",
            "--policy-log",
            "run.jsonl",
            "--session-id",
            "bad-credentials",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("missing-sensitive-directory"));
    f.assert_no_dispatch();
}

#[cfg(unix)]
#[test]
fn verified_http_rechecks_operator_credential_source_without_exposing_it() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let directory = f.dir.join("sensitive-credentials");
    fs::create_dir(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(directory.join("DEVLISH_SERVE_TOKEN"), "a".repeat(64)).unwrap();
    fs::set_permissions(
        directory.join("DEVLISH_SERVE_TOKEN"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let server = VerifiedServer::start_with_credentials(&f, Some(&directory));
    let command = |session| json!({"session_id":session,"input":null}).to_string();
    assert_eq!(
        server
            .request("POST", "/v1/run", true, &command("good-source"))
            .0,
        200
    );
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
    let (status, response) = server.request("POST", "/v1/run", true, &command("bad-source"));
    assert_eq!(status, 503);
    assert!(!response.to_string().contains("sensitive-credentials"));
    assert!(!f.dir.join("http-logs/bad-source.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn verified_http_mounted_token_overrides_environment_and_is_pinned_until_restart() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let directory = f.dir.join("credentials");
    fs::create_dir(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    let token_file = directory.join("DEVLISH_SERVE_TOKEN");
    fs::write(&token_file, format!("{}\n", "a".repeat(64))).unwrap();
    fs::set_permissions(&token_file, fs::Permissions::from_mode(0o600)).unwrap();
    let server = VerifiedServer::start_with_credentials(&f, Some(&directory));
    assert_eq!(server.request("GET", "/v1/health", true, "").0, 200);
    assert_eq!(
        server
            .request_using_token("GET", "/v1/health", Some(&"b".repeat(64)), "")
            .0,
        401
    );
    fs::write(&token_file, "b".repeat(64)).unwrap();
    assert_eq!(server.request("GET", "/v1/health", true, "").0, 200);
    assert_eq!(
        server
            .request_using_token("GET", "/v1/health", Some(&"b".repeat(64)), "")
            .0,
        401
    );
    drop(server);
    fs::remove_dir(f.dir.join("http-logs")).unwrap();
    let restarted = VerifiedServer::start_with_credentials(&f, Some(&directory));
    assert_eq!(restarted.request("GET", "/v1/health", true, "").0, 401);
    assert_eq!(
        restarted
            .request_using_token("GET", "/v1/health", Some(&"b".repeat(64)), "")
            .0,
        200
    );
}

#[cfg(unix)]
#[test]
fn verified_http_missing_or_unsafe_mounted_token_never_uses_environment() {
    use std::{
        io::Read,
        os::unix::fs::PermissionsExt,
        process::Stdio,
        time::{Duration, Instant},
    };
    let f = Fixture::new();
    let directory = f.dir.join("sensitive-token-directory");
    let logs = f.dir.join("logs");
    for path in [&directory, &logs] {
        fs::create_dir(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for (value, mode) in [
        (None, 0o600),
        (Some("short".into()), 0o600),
        (Some("a".repeat(64)), 0o644),
    ] {
        if let Some(value) = value {
            fs::write(directory.join("DEVLISH_SERVE_TOKEN"), value).unwrap();
            fs::set_permissions(
                directory.join("DEVLISH_SERVE_TOKEN"),
                fs::Permissions::from_mode(mode),
            )
            .unwrap();
        }
        let child = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
            .env("DEVLISH_CREDENTIALS_DIR", &directory)
            .env("DEVLISH_SERVE_TOKEN", "a".repeat(64))
            .args(["serve-verified", "--bind", "127.0.0.1:0", "--log-dir"])
            .arg(&logs)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // Reuse the owned-child guard so an unexpected listener is killed on panic.
        let mut server = VerifiedServer {
            child,
            url: String::new(),
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        let status = loop {
            if let Some(status) = server.child.try_wait().unwrap() {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "unsafe authentication source must reject startup"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(!status.success());
        let mut stdout = String::new();
        let mut stderr = String::new();
        server
            .child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut stdout)
            .unwrap();
        server
            .child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        assert!(!stdout.contains("listening"));
        assert!(!stderr.contains("sensitive-token-directory"));
        assert!(!stderr.contains(&"a".repeat(64)));
        assert_eq!(fs::read_dir(&logs).unwrap().count(), 0);
    }
}

#[test]
fn required_builder_statements_reject_opaque_evidence_before_native_dispatch() {
    let mut f = Fixture::new();
    f.manifest["commit"] = json!("a".repeat(40));
    f.requirements["commit"] = f.manifest["commit"].clone();
    let inputs = json!({"workflow":"synthetic-build","build_definition_sha256":sha256(b"definition"),"dependencies_sha256":sha256(b"dependencies"),"builder_image_sha256":sha256(b"image"),"options_sha256":sha256(b"options")});
    f.requirements["build_requirements"] =
        json!({"authorized_builder_keys":["builder"],"toolchain":inputs,"policy":inputs});
    f.save();
    let result = f.run();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("verified execution rejected"));
    f.assert_no_dispatch();
}

fn require_synthetic_builder(f: &mut Fixture) {
    let generated = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let builder = Ed25519KeyPair::from_pkcs8(generated.as_ref()).unwrap();
    if f.manifest["commit"] == "test-commit" {
        f.manifest["commit"] = json!("a".repeat(40));
    }
    f.requirements["commit"] = f.manifest["commit"].clone();
    let inputs = json!({"workflow":"synthetic-build","build_definition_sha256":sha256(b"definition"),"dependencies_sha256":sha256(b"dependencies"),"builder_image_sha256":sha256(b"image"),"options_sha256":sha256(b"options")});
    f.requirements["build_requirements"] =
        json!({"authorized_builder_keys":["builder"],"toolchain":inputs,"policy":inputs});
    let mut trust: Value =
        serde_json::from_slice(&fs::read(f.dir.join("trust.json")).unwrap()).unwrap();
    trust["keys"].as_array_mut().unwrap().push(json!({"id":"builder","public_key_hex":hex(builder.public_key().as_ref()),"purposes":["build-statement"],"revoked":false}));
    fs::write(f.dir.join("trust.json"), bytes(&trust)).unwrap();
    let digest = |id: &str| {
        f.manifest["artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
            .unwrap()["sha256"]
            .clone()
    };
    let source = digest("source-closure");
    let compiler = digest("compiler");
    let subjects: Vec<_> = [vec!["runtime", "compiler"], vec!["program", "policy"]]
        .into_iter()
        .map(|ids| {
            ids.into_iter()
                .map(|id| json!({"id":id,"sha256":digest(id)}))
                .collect::<Vec<_>>()
        })
        .collect();
    for (i, kind) in ["toolchain", "policy"].into_iter().enumerate() {
        let statement=serde_json::to_string(&json!({"format":"devlish-build-statement","format_version":1,"kind":kind,"repository":f.manifest["repository"],"commit":f.manifest["commit"],"release_workflow":f.manifest["workflow"],"target":f.manifest["target"],"valid_from":f.manifest["valid_from"],"valid_until":f.manifest["valid_until"],"source_closure_sha256":source,"compiler_sha256":if kind=="policy" {compiler.clone()} else {Value::Null},"inputs":inputs,"subjects":subjects[i]})).unwrap();
        let signature = json!({"format":"devlish-detached-signature","format_version":1,"algorithm":"ed25519","key_id":"builder","purpose":"build-statement","signature_hex":hex(builder.sign(&signing_message(Purpose::BuildStatement,statement.as_bytes())).as_ref())});
        let bundle = bytes(
            &json!({"format":"devlish-build-bundle","format_version":1,"statement":statement,"signature":signature}),
        );
        let id = if i == 0 {
            "build-attestation"
        } else {
            "policy-build"
        };
        fs::write(f.dir.join(id), &bundle).unwrap();
        let artifact = json!({"id":id,"role":"build-attestation","sha256":sha256(&bundle)});
        if i == 0 {
            *f.manifest["artifacts"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|a| a["id"] == id)
                .unwrap() = artifact;
        } else {
            f.manifest["artifacts"]
                .as_array_mut()
                .unwrap()
                .push(artifact);
            f.profile["artifacts"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":id,"path":id}));
        }
    }
    f.save();
}

#[test]
fn native_admission_requires_current_builder_authority_before_effects() {
    let mut f = Fixture::new();
    require_synthetic_builder(&mut f);
    let accepted = f.run();
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    assert!(String::from_utf8_lossy(&accepted.stdout).contains("verified success"));
    let mut trust: Value =
        serde_json::from_slice(&fs::read(f.dir.join("trust.json")).unwrap()).unwrap();
    trust["keys"][1]["revoked"] = json!(true);
    fs::write(f.dir.join("trust.json"), bytes(&trust)).unwrap();
    let denied = f.command(&[
        "run-verified",
        "--policy-log",
        "revoked-builder.jsonl",
        "--session-id",
        "revoked-builder",
    ]);
    assert!(!denied.status.success());
    assert!(denied.stdout.is_empty());
    assert!(!f.dir.join("revoked-builder.jsonl").exists());
}

#[test]
fn held_session_cannot_dispatch_after_builder_statement_expires() {
    let mut f = library_fixture();
    let release_expiry = f.manifest["valid_until"].clone();
    let expires = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 10;
    f.manifest["valid_until"] = json!(expires);
    require_synthetic_builder(&mut f);
    f.manifest["valid_until"] = release_expiry;
    f.save();
    let session = devlish_core::verified_session::VerifiedSession::admit(
        &f.dir.join("profile.json"),
        "held-builder",
        false,
    )
    .unwrap();
    let deadline = std::time::UNIX_EPOCH + std::time::Duration::from_secs(expires);
    if let Ok(remaining) = deadline.duration_since(std::time::SystemTime::now()) {
        std::thread::sleep(remaining);
    }
    let log = f.dir.join("expired-builder.jsonl");
    let mut host = LibraryHost::default();
    assert!(session.execute(json!({}), &log, &mut host).is_err());
    assert!(!log.exists());
    assert!(host.responses.is_empty());
    assert_eq!(host.events, 0);
}

#[test]
fn active_session_cannot_start_another_effect_after_authority_expires() {
    struct SlowHost {
        until: u64,
        clocks: usize,
        responses: usize,
    }
    impl devlish_vm::HostEffects for SlowHost {
        fn emit_event(&mut self, _: &Value) {
            panic!("unexpected diagnostic");
        }
        fn write_file(&mut self, _: &Value) -> Result<(), String> {
            panic!("unexpected write");
        }
        fn clock_now(&mut self, _: &str) -> Result<Value, String> {
            self.clocks += 1;
            let deadline = UNIX_EPOCH + std::time::Duration::from_secs(self.until);
            if let Ok(remaining) = deadline.duration_since(SystemTime::now()) {
                std::thread::sleep(remaining);
            }
            Ok(json!("synthetic time"))
        }
        fn respond(&mut self, _: &Value) -> Result<(), String> {
            self.responses += 1;
            Ok(())
        }
    }
    let mut f = library_fixture();
    f.profile["allow_raw_evidence"] = json!(true);
    replace_compiled(
        &mut f,
        "program",
        "Read the current unix time as first\nTry:\n  Respond with \"public\"\nOtherwise:\n  Set caught to true\nRespond with \"retry\"",
    );
    replace_json(
        &mut f,
        "tool-catalog",
        json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":["clock_now","respond"]}),
    );
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["clock_now","respond"],"instruction_limit":1000}),
    );
    let until = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 10;
    f.manifest["valid_until"] = json!(until);
    f.save();
    let session = devlish_core::verified_session::VerifiedSession::admit(
        &f.dir.join("profile.json"),
        "active-expiry",
        true,
    )
    .unwrap();
    let mut host = SlowHost {
        until,
        clocks: 0,
        responses: 0,
    };
    let log = f.dir.join("run.jsonl");
    assert!(session.execute(json!({}), &log, &mut host).is_err());
    assert_eq!(host.clocks, 1);
    assert_eq!(host.responses, 0);
    let records: Vec<Value> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records[4]["record"]["outcome"]["status"], "failed");
    assert_eq!(records[6]["record"]["outcome"]["status"], "failed");
    assert_eq!(records.last().unwrap()["record"]["success"], false);
    assert_process_replays_with_runtime(&f, std::env::current_exe().unwrap(), Some(until - 1));
}

#[test]
fn catalog_tool_effect_is_not_admitted_without_a_qualified_native_launcher() {
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "tool-catalog",
        json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":["run_tool"]}),
    );
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["run_tool"],"instruction_limit":1000}),
    );
    assert!(!f.run().status.success());
    f.assert_no_dispatch();
}

#[test]
fn verified_input_and_source_binding_fail_closed() {
    let f = Fixture::new();
    let options = [
        "run-verified",
        "--session-id",
        "check",
        "--policy-log",
        "run.jsonl",
    ];
    for extra in [
        &["--input-stdin", "--input", "{}"][..],
        &["--expect-source-sha256", ""][..],
        &["--expect-source-sha256", &"0".repeat(64)][..],
    ] {
        let output = f.command(&[&options[..], extra].concat());
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        f.assert_no_dispatch();
    }
}

#[test]
fn verified_stdin_matches_the_requested_snapshot() {
    use std::{io::Write, process::Stdio};
    let mut f = Fixture::new();
    replace_compiled(
        &mut f,
        "program",
        "Get note from the caller with prompt \"Note?\"\nRespond with note",
    );
    let program: Value = serde_json::from_slice(&fs::read(f.dir.join("program")).unwrap()).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_devlish-core"))
        .current_dir(&f.dir)
        .env("DEVLISH_VERIFIED_PROFILE", f.dir.join("profile.json"))
        .args([
            "run-verified",
            "--session-id",
            "stdin-test",
            "--policy-log",
            "run.jsonl",
            "--input-stdin",
            "--expect-source-sha256",
            program["source_hash"].as_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"note":"synthetic"}"#)
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        json!("synthetic")
    );
}

#[cfg(unix)]
fn workflow_directory(f: &Fixture) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = f.dir.join("workflows");
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn verified_workflows_record_state_across_restart_and_reject_stale_events() {
    let mut f = Fixture::new();
    replace_compiled(
        &mut f,
        "program",
        r#"Get workflow id from the caller with prompt "Workflow ID?"
Get state from the caller with prompt "State?"
Get event from the caller with prompt "Event?"
If kind of event equals "reject":
  Respond with:
    commit: false
    reason: "rejected"
If state equals null:
  Create a record named state:
    name: workflow id
    counter: 0
Set counter of state to counter of state plus 1
Respond with:
  commit: true
  state: state"#,
    );
    let dir = workflow_directory(&f);
    let path = "/v1/workflows/TEST-1";
    let advance = |server: &VerifiedServer, revision, session, kind| {
        server.request(
            "POST",
            path,
            true,
            &json!({"expected_revision":revision,"session_id":session,"event":{"kind":kind}})
                .to_string(),
        )
    };

    let server = VerifiedServer::start_inner(&f, None, Some(&dir));
    assert_eq!(server.request("GET", path, false, "").0, 401);
    assert_eq!(server.request("GET", path, true, "").0, 404);
    assert_eq!(
        server.request("GET", "/v1/workflows/bad.id", true, "").0,
        400
    );
    let (status, initial) = advance(&server, 0, "workflow-first", "advance");
    assert_eq!(status, 200, "{initial}");
    assert_eq!(initial["revision"], 1);
    assert_eq!(
        server.request("GET", "/v1/workflows/test-1", true, "").0,
        404
    );
    assert_eq!(initial["state"], json!({"name":"TEST-1","counter":1}));
    drop(server);

    let server = VerifiedServer::start_inner(&f, None, Some(&dir));
    assert_eq!(
        server.request("GET", path, true, ""),
        (200, initial.clone())
    );
    assert_eq!(advance(&server, 0, "workflow-stale", "advance").0, 409);
    assert_eq!(advance(&server, 1, "workflow-first", "advance").0, 409);
    assert_eq!(advance(&server, 1, "workflow-rejected", "reject").0, 422);
    assert_eq!(server.request("GET", path, true, ""), (200, initial));
    let (status, next) = advance(&server, 1, "workflow-next", "advance");
    assert_eq!(status, 200, "{next}");
    assert_eq!(next["revision"], 2);
    assert_eq!(next["state"]["counter"], 2);
    assert!(f.dir.join("http-logs/workflow-next.jsonl").is_file());
    assert!(f.dir.join("http-logs/workflow-rejected.jsonl").is_file());
    assert!(!f.dir.join("http-logs/workflow-stale.jsonl").exists());
    drop(server);

    f.manifest["sequence"] = json!(6);
    replace_compiled(&mut f, "program", "Respond with:\n  commit: false");
    let server = VerifiedServer::start_inner(&f, None, Some(&dir));
    assert_eq!(advance(&server, 2, "different-release", "advance").0, 409);
    assert!(!f.dir.join("http-logs/different-release.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn verified_workflows_refuse_releases_that_can_dispatch_other_effects() {
    let mut f = Fixture::new();
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,
            "allowed_effects":["respond","clock_now"],"instruction_limit":10000}),
    );
    replace_json(
        &mut f,
        "tool-catalog",
        json!({"format":"devlish-tool-catalog","format_version":1,
            "host_effects":["respond","clock_now"]}),
    );
    let dir = workflow_directory(&f);
    let server = VerifiedServer::start_inner(&f, None, Some(&dir));
    assert_eq!(
        server
            .request(
                "POST",
                "/v1/workflows/TEST-1",
                true,
                r#"{"expected_revision":0,"session_id":"rejected","event":{}}"#,
            )
            .0,
        403,
    );
    assert!(!f.dir.join("http-logs/rejected.jsonl").exists());
    assert_eq!(
        server.request("GET", "/v1/workflows/TEST-1", true, "").0,
        404,
    );
}

#[cfg(unix)]
#[test]
fn verified_workflow_can_reconcile_a_policy_log_without_a_state_commit() {
    let mut f = Fixture::new();
    replace_compiled(
        &mut f,
        "program",
        "Create a record named state:\n  recorded: true\nRespond with:\n  commit: true\n  state: state",
    );
    let dir = workflow_directory(&f);
    let staging_path = dir.join(format!("{}.pending", sha256(b"TEST-1")));
    fs::create_dir(&staging_path).unwrap();
    let path = "/v1/workflows/TEST-1";
    let event =
        |session| json!({"expected_revision":0,"session_id":session,"event":{}}).to_string();

    let server = VerifiedServer::start_inner(&f, None, Some(&dir));
    assert_eq!(
        server
            .request("POST", path, true, &event("failed-commit"))
            .0,
        503,
    );
    assert!(f.dir.join("http-logs/failed-commit.jsonl").is_file());
    assert_eq!(server.request("GET", path, true, "").0, 404);
    drop(server);

    fs::remove_dir(staging_path).unwrap();
    let server = VerifiedServer::start_inner(&f, None, Some(&dir));
    assert_eq!(
        server
            .request("POST", path, true, &event("failed-commit"))
            .0,
        409,
    );
    let (status, result) = server.request("POST", path, true, &event("retried-commit"));
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["revision"], 1);
    assert_eq!(result["state"], json!({"recorded":true}));
}

#[cfg(unix)]
#[test]
fn named_application_install_launch_and_upgrade() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let mut f = Fixture::new();
    let target = match (std::env::consts::ARCH, std::env::consts::OS) {
        ("aarch64", "macos") => "aarch64-apple-darwin",
        ("x86_64", "macos") => "x86_64-apple-darwin",
        ("x86_64", "linux") => "x86_64-unknown-linux-gnu",
        _ => return,
    };
    f.manifest["target"] = json!(target);
    f.requirements["target"] = json!(target);
    f.save();
    let deployment = f.dir.join("deployment");
    let bundle = f.dir.join("bundle");
    let artifacts = bundle.join("artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    fs::create_dir(&deployment).unwrap();
    fs::set_permissions(&deployment, fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["trust.json", "requirements.json"] {
        fs::copy(f.dir.join(name), deployment.join(name)).unwrap();
    }
    devlish_audit::admission::initialize(
        &deployment.join("admission.json"),
        &bytes(&f.requirements),
    )
    .unwrap();
    for a in f.manifest["artifacts"].as_array().unwrap() {
        let id = a["id"].as_str().unwrap();
        let src = if id == "runtime" {
            PathBuf::from(env!("CARGO_BIN_EXE_devlish-core"))
        } else {
            f.dir.join(id)
        };
        fs::copy(src, artifacts.join(id)).unwrap();
    }
    let copy_metadata = || {
        for name in ["manifest.json", "signature.json"] {
            fs::copy(f.dir.join(name), bundle.join(name)).unwrap();
        }
    };
    copy_metadata();
    // An authenticated distribution can provision a new private deployment.
    let fresh = f.dir.join("First Launch");
    let provision = || {
        Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .arg("install-application")
            .arg(&bundle)
            .arg("--deployment")
            .arg(&fresh)
            .arg("--provision-from")
            .arg(&f.dir)
            .output()
            .unwrap()
    };
    fs::write(bundle.join("signature.json"), b"{}").unwrap();
    assert!(!provision().status.success());
    assert!(!fresh.exists());
    copy_metadata();
    assert!(provision().status.success());
    let token_file = fresh.join("credentials/DEVLISH_SERVE_TOKEN");
    let token = fs::read(&token_file).unwrap();
    assert_eq!(token.len(), 64);
    assert_eq!(
        fs::metadata(&token_file).unwrap().permissions().mode() & 0o077,
        0
    );
    let pinned = fs::read(fresh.join("admission.json")).unwrap();
    assert!(provision().status.success());
    assert_eq!(fs::read(&token_file).unwrap(), token);
    assert_eq!(fs::read(fresh.join("admission.json")).unwrap(), pinned);
    let trusted = fs::read(f.dir.join("trust.json")).unwrap();
    fs::write(f.dir.join("trust.json"), b"{}").unwrap();
    assert!(!provision().status.success());
    assert_eq!(fs::read(fresh.join("trust.json")).unwrap(), trusted);
    fs::write(f.dir.join("trust.json"), trusted).unwrap();
    let installer = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_devlish-core"))
            .arg("install-application")
            .arg(&bundle)
            .arg("--deployment")
            .arg(&deployment)
            .args(args)
            .output()
            .unwrap()
    };
    let launch = |args: &[&str]| {
        Command::new(deployment.join("devlish-commands/test-release"))
            .env("DEVLISH_VERIFIED_PROFILE", "/invalid")
            .env("PATH", "/invalid")
            .args(args)
            .output()
            .unwrap()
    };
    for id in ["program", "policy", "tool-catalog", "runtime"] {
        let path = artifacts.join(id);
        let original = fs::read(&path).unwrap();
        fs::write(&path, b"wrong").unwrap();
        assert!(!installer(&[]).status.success(), "{id}");
        fs::write(path, original).unwrap();
    }
    symlink(f.dir.join("policy"), artifacts.join("extra")).unwrap();
    assert!(!installer(&[]).status.success());
    fs::remove_file(artifacts.join("extra")).unwrap();
    fs::remove_file(artifacts.join("policy")).unwrap();
    symlink(f.dir.join("policy"), artifacts.join("policy")).unwrap();
    assert!(!installer(&[]).status.success());
    fs::remove_file(artifacts.join("policy")).unwrap();
    fs::copy(f.dir.join("policy"), artifacts.join("policy")).unwrap();
    assert!(!deployment.join("current").exists());
    let original_sig = fs::read(bundle.join("signature.json")).unwrap();
    fs::write(bundle.join("signature.json"), b"{}").unwrap();
    assert!(!installer(&[]).status.success());
    fs::write(bundle.join("signature.json"), original_sig).unwrap();
    for (field, value) in [
        ("environment", json!("wrong")),
        ("target", json!("wrong")),
        ("authorized_release_keys", json!(["another-signer"])),
        ("revocations_valid_until", json!(1)),
        (
            "revoked_manifest_sha256",
            json!([sha256(&fs::read(bundle.join("manifest.json")).unwrap())]),
        ),
    ] {
        let mut altered = f.requirements.clone();
        altered[field] = value;
        fs::write(deployment.join("requirements.json"), bytes(&altered)).unwrap();
        assert!(!installer(&[]).status.success(), "{field}");
    }
    fs::write(deployment.join("requirements.json"), bytes(&f.requirements)).unwrap();
    assert!(!deployment.join("current").exists());
    let output = installer(&[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!installer(&[]).status.success());
    let result = launch(&["--input", "{}"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("verified success"));
    assert!(!launch(&["--input", "{}", "--profile", "weaker"])
        .status
        .success());
    // A logging path collision must stop a run before it can respond.
    fs::rename(deployment.join("logs"), deployment.join("saved-logs")).unwrap();
    fs::write(deployment.join("logs"), b"occupied").unwrap();
    assert!(!launch(&["--input", "{}"]).status.success());
    fs::remove_file(deployment.join("logs")).unwrap();
    fs::rename(deployment.join("saved-logs"), deployment.join("logs")).unwrap();
    let pointer = deployment.join("current");
    let first = fs::read_to_string(&pointer).unwrap();
    let prev_manifest = fs::read(bundle.join("manifest.json")).unwrap();
    let prev_sig = fs::read(bundle.join("signature.json")).unwrap();
    f.manifest["sequence"] = json!(6);
    f.save();
    for name in ["manifest.json", "signature.json"] {
        fs::copy(f.dir.join(name), bundle.join(name)).unwrap();
    }
    let mut renewed = f.requirements.clone();
    renewed["minimum_sequence"] = json!(6);
    fs::write(f.dir.join("requirements.json"), bytes(&renewed)).unwrap();
    assert!(provision().status.success());
    assert_eq!(fs::read(&token_file).unwrap(), token);
    fs::write(f.dir.join("requirements.json"), bytes(&f.requirements)).unwrap();
    assert!(!provision().status.success());
    assert_eq!(
        fs::read(fresh.join("requirements.json")).unwrap(),
        bytes(&renewed)
    );
    fs::remove_file(fresh.join("admission.json")).unwrap();
    fs::write(f.dir.join("requirements.json"), bytes(&renewed)).unwrap();
    assert!(!provision().status.success());
    assert!(!fresh.join("admission.json").exists());
    let update = installer(&["--update"]);
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    let latest = fs::read_to_string(&pointer).unwrap();
    assert_ne!(latest, first);
    // Model interruption after advancing the persistent floor but before publishing current.
    fs::write(&pointer, &first).unwrap();
    assert!(!launch(&["--input", "{}"]).status.success());
    assert!(installer(&["--update"]).status.success());
    assert_eq!(fs::read_to_string(&pointer).unwrap(), latest);
    fs::write(bundle.join("manifest.json"), prev_manifest).unwrap();
    fs::write(bundle.join("signature.json"), prev_sig).unwrap();
    assert!(!installer(&["--update"]).status.success());
    assert_eq!(fs::read_to_string(&pointer).unwrap(), latest);
    fs::write(&pointer, first).unwrap();
    assert!(!launch(&["--input", "{}"]).status.success());
}

// Exact DEVL-273 source lines and limits from the DEVL-283 mapping. Compile
// only inside the existing signed test fixture, with no operator credentials.
fn workspace_fixture(writes: u64) -> Fixture {
    let mut f = Fixture::new();
    let source: Value =
        serde_json::from_str(include_str!("fixtures/completeness/source.json")).unwrap();
    let mapping: Value = serde_json::from_str(include_str!(
        "../../../docs/skill-contract/check-document-completeness.json"
    ))
    .unwrap();
    let file = |name: &str| {
        let text: String = source[name]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| line.as_str().unwrap())
            .collect();
        assert_eq!(
            sha256(text.as_bytes()),
            mapping["source"]["files_sha256"][name]
        );
        text
    };
    let policy = json!("controller.document_completeness");
    f.manifest["policy_id"] = policy.clone();
    f.requirements["policy_id"] = policy;
    f.profile["admission_state"] = json!("workspace-admission.json");
    devlish_audit::admission::initialize(
        &f.dir.join("workspace-admission.json"),
        &bytes(&f.requirements),
    )
    .unwrap();
    // Revision 1 predates the grammar change. Use the Mini compiler's
    // captured bytecode for that exact source, under the test keys only.
    for (id, name, data) in [
        (
            "program",
            "app.dvl",
            include_str!("fixtures/completeness/app.bytecode.json"),
        ),
        (
            "policy",
            "policy.dvl",
            include_str!("fixtures/completeness/policy.bytecode.json"),
        ),
    ] {
        let compiled: Value = serde_json::from_str(data).unwrap();
        assert_eq!(compiled["source_hash"], sha256(file(name).as_bytes()));
        replace_bytecode(&mut f, id, data);
    }
    let mut permissions: Value = serde_json::from_str(&file("limits.json")).unwrap();
    permissions["format"] = json!("devlish-runtime-permissions");
    permissions["format_version"] = json!(1);
    permissions["allowed_effects"] = json!(["read_file", "write_file", "respond"]);
    permissions["effect_budget"]["per_effect"]["write_file"] = json!(writes);
    replace_json(
        &mut f,
        "tool-catalog",
        json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":permissions["allowed_effects"]}),
    );
    replace_json(&mut f, "permissions", permissions);
    replace_json(
        &mut f,
        "containment",
        json!({"format":"devlish-containment-profile","format_version":1,"mode":"check-document-completeness-v1"}),
    );
    f
}
fn workspace_file(case: &str, name: &str) -> String {
    fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/completeness")
            .join(case)
            .join(name),
    )
    .unwrap()
}
fn workspace_body(case: &str) -> String {
    let mut input = json!({});
    for name in ["requirements.json", "inventory.json"] {
        input[name] = serde_json::from_str(&workspace_file(case, name)).unwrap();
    }
    json!({"session_id":case,"input":input}).to_string()
}

#[test]
fn workspace_signed_runs_return_only_their_own_validated_files() {
    std::thread::scope(|scope| {
        for case in ["baseline", "changed"] {
            scope.spawn(move || {
                let f = workspace_fixture(2);
                let server = VerifiedServer::start(&f);
                let body = workspace_body(case);
                let (status, response) = server.request("POST", "/v1/run", true, &body);
                assert_eq!(status, 200, "{response}");
                assert_eq!(response["responses"], json!([]));
                assert_eq!(response["outputs"].as_object().unwrap().len(), 2);
                for name in ["summary.json", "report.html"] {
                    let artifact = &response["outputs"][name];
                    let text = artifact["content"].as_str().unwrap();
                    assert_eq!(artifact["sha256"], sha256(text.as_bytes()));
                    assert_eq!(artifact["bytes"], text.len());
                    assert_eq!(text, workspace_file(case, name));
                }
                assert_eq!(server.request("POST", "/v1/run", true, &body).0, 409);
                let duplicate = body.replace(case, "duplicate").replace(
                    "\"inventory.json\":",
                    "\"inventory.json\":{},\"inventory.json\":",
                );
                let (status, error) = server.request("POST", "/v1/run", true, &duplicate);
                assert_eq!(status, 422);
                assert!(error.get("outputs").is_none());
            });
        }
    });
}

#[test]
fn workspace_budget_denial_after_first_write_discards_all_files() {
    let f = workspace_fixture(1);
    let body: Value = serde_json::from_str(&workspace_body("baseline")).unwrap();
    let output = f.command(&[
        "run-verified",
        "--policy-log",
        "run.jsonl",
        "--session-id",
        "failure",
        "--input",
        &body["input"].to_string(),
    ]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let log = fs::read_to_string(f.dir.join("run.jsonl")).unwrap();
    let records: Vec<Value> = log
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap()["record"].clone())
        .collect();
    let writes: Vec<_> = records
        .iter()
        .filter(|r| r["effect"] == "write_file")
        .collect();
    assert_eq!(writes.len(), 3);
    assert_eq!(writes[0]["allow"], true);
    assert_eq!(writes[1]["outcome"]["status"], "succeeded");
    assert_eq!(writes[2]["allow"], false);
    assert!(!log.contains("inventory.json"));
}

#[test]
fn workspace_requires_signed_controls_and_a_fresh_log() {
    let mut f = workspace_fixture(2);
    let body: Value = serde_json::from_str(&workspace_body("baseline")).unwrap();
    let input = body["input"].to_string();
    let run = || {
        f.command(&[
            "run-verified",
            "--policy-log",
            "run.jsonl",
            "--session-id",
            "protected",
            "--input",
            &input,
        ])
    };
    let out = run();
    assert!(out.status.success());
    let results: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        results["outputs"]["report.html"]["content"],
        workspace_file("baseline", "report.html")
    );
    let log = fs::read(f.dir.join("run.jsonl")).unwrap();
    let retry = run();
    assert!(!retry.status.success() && retry.stdout.is_empty());
    assert_eq!(log, fs::read(f.dir.join("run.jsonl")).unwrap());
    let mut permissions: Value =
        serde_json::from_slice(&fs::read(f.dir.join("permissions")).unwrap()).unwrap();
    permissions["allowed_effects"] = json!(["read_file", "respond"]);
    permissions["effect_budget"]["per_effect"]
        .as_object_mut()
        .unwrap()
        .remove("write_file");
    replace_json(&mut f, "permissions", permissions);
    let denied = f.command(&[
        "run-verified",
        "--policy-log",
        "other.jsonl",
        "--session-id",
        "denied",
        "--input",
        &input,
    ]);
    assert!(!denied.status.success() && denied.stdout.is_empty());
    assert!(!f.dir.join("other.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn pinned_workspace_result_matches_synced_policy_records() {
    let f = workspace_fixture(2);
    let server = VerifiedServer::start(&f);
    let mut command: Value = serde_json::from_str(&workspace_body("baseline")).unwrap();
    let log = f.dir.join("http-logs/baseline.jsonl");
    for (pin, status) in [
        (Value::Null, 400),
        (json!("bad"), 400),
        (json!("0".repeat(64)), 412),
    ] {
        command["expected_release_sha256"] = pin;
        let (code, body) = server.request("POST", "/v1/run", true, &command.to_string());
        assert_eq!(code, status);
        assert!(body.get("record").is_none() && !log.exists());
    }
    let release = sha256(&fs::read(f.dir.join("manifest.json")).unwrap());
    command["expected_release_sha256"] = json!(release);
    let (status, body) = server.request("POST", "/v1/run", true, &command.to_string());
    assert_eq!(status, 200, "{body}");
    let r = &body["record"];
    let lines: Vec<Value> = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let start = &lines[0]["record"];
    assert_eq!(r["session_id"], "baseline");
    assert_eq!(r["version"], 1);
    assert_eq!(r["release_sha256"], release);
    assert_eq!(r["policy_sha256"], start["policy"]["verified_file_sha256"]);
    assert_eq!(r["input_sha256"], start["input_sha256"]);
    assert_eq!(r["request_input_sha256"], sha256(&bytes(&command["input"])));
    assert_eq!(r["terminal_sha256"], lines.last().unwrap()["record_sha256"]);
    assert_eq!(r["effect_attempts"], 5);
    assert_eq!(r["outcome"], "completed");
    assert_eq!(r["execution_origin_verified"], false);
    for name in ["summary.json", "report.html"] {
        assert_eq!(
            r["output_sha256"][name],
            sha256(workspace_file("baseline", name).as_bytes())
        );
    }
    assert!(!r.to_string().contains("room:"));
    assert!(!r.to_string().contains("/workspace"));
}

#[cfg(unix)]
#[test]
fn pinned_session_returns_no_record_on_incomplete_execution() {
    let f = workspace_fixture(1);
    let server = VerifiedServer::start(&f);
    let mut command: Value = serde_json::from_str(&workspace_body("changed")).unwrap();
    command["expected_release_sha256"] =
        json!(sha256(&fs::read(f.dir.join("manifest.json")).unwrap()));
    let send = || server.request("POST", "/v1/run", true, &command.to_string());
    for expected in [422, 409] {
        let (code, body) = send();
        assert_eq!(code, expected);
        for field in ["record", "responses", "outputs"] {
            assert!(body.get(field).is_none());
        }
    }
}

fn skill_fixture() -> Fixture {
    let mut f = workspace_fixture(2);
    let mapping = include_bytes!("../../../docs/skill-contract/check-document-completeness.json");
    let contract: Value = serde_json::from_slice(mapping).unwrap();
    for doc in [&mut f.requirements, &mut f.manifest] {
        doc["workflow"] = contract["catalog"]["id"].clone();
        doc["repository"] = contract["source"]["repository"].clone();
        doc["commit"] = contract["source"]["commit"].clone();
    }
    f.profile["admission_state"] = json!("skill-admission.json");
    devlish_audit::admission::initialize(
        &f.dir.join("skill-admission.json"),
        &bytes(&f.requirements),
    )
    .unwrap();
    replace_json(
        &mut f,
        "source-closure",
        json!({
            "format":"devlish-skill-source-v1", "mapping_sha256":sha256(mapping),
            "input_sha256":sha256(include_bytes!("../../../docs/skill-contract/input.schema.json")),
            "output_sha256":sha256(include_bytes!("../../../docs/skill-contract/output.schema.json")),
            "files_sha256":contract["source"]["files_sha256"],
            "catalog_sha256":contract["catalog"]["file_sha256"]
        }),
    );
    require_synthetic_builder(&mut f);
    f
}

fn install_skill(f: &Fixture) {
    let mut req = f.requirements.clone();
    req["evaluated_at"] = json!(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs());
    let read = |name: &str| fs::read(f.dir.join(name)).unwrap();
    let release = devlish_audit::release::verify_release(
        &read("manifest.json"),
        &read("signature.json"),
        &read("trust.json"),
        &bytes(&req),
        |id| {
            if id == "runtime" {
                Ok(fs::read(env!("CARGO_BIN_EXE_devlish-core")).unwrap())
            } else {
                Ok(read(id))
            }
        },
    )
    .unwrap();
    release.admit(&f.dir.join("skill-admission.json")).unwrap();
}

#[cfg(unix)]
#[test]
fn skill_binding_requires_installed_provenance_and_preserves_prior_evidence() {
    let mut f = skill_fixture();
    let original = fs::read(f.dir.join("skill-admission.json")).unwrap();
    assert!(
        devlish_core::verified_session::VerifiedSession::lookup_skill(&f.dir.join("profile.json"))
            .is_err()
    );
    assert_eq!(
        original,
        fs::read(f.dir.join("skill-admission.json")).unwrap()
    );
    install_skill(&f);
    let server = VerifiedServer::start(&f);
    let lookup = || server.request("GET", "/v1/skill-binding", true, "");
    assert_eq!(server.request("GET", "/v1/skill-binding", false, "").0, 401);
    let (code, old) = lookup();
    assert_eq!(code, 200, "{old}");
    assert_eq!(old["release"], sha256(&bytes(&f.manifest)));
    let send = |cmd: &Value| server.request("POST", "/v1/run", true, &cmd.to_string());
    let mut cmd: Value = serde_json::from_str(&workspace_body("baseline")).unwrap();
    cmd["expected_release_sha256"] = old["release"].clone();
    assert_eq!(send(&cmd).0, 412);
    cmd["expected_skill_fingerprint"] = json!("0".repeat(64));
    assert_eq!(send(&cmd).0, 412);
    cmd["expected_skill_fingerprint"] = old["fingerprint"].clone();
    let log = f.dir.join("http-logs/baseline.jsonl");
    assert!(!log.exists());
    let (code, first) = send(&cmd);
    assert_eq!(code, 200, "{first}");
    assert_eq!(first["record"]["release_sha256"], old["release"]);
    assert_eq!(
        first["outputs"]["summary.json"]["content"],
        workspace_file("baseline", "summary.json")
    );
    let first_log = fs::read(&log).unwrap();
    let lines: Vec<Value> = std::str::from_utf8(&first_log)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let binding = &lines[0]["record"]["verified_release"];
    assert_eq!(binding["skill_binding"], old);
    let head = first["record"]["terminal_sha256"].as_str().unwrap();
    let check =
        |data: &[u8]| devlish_audit::receipt::check_completed_session(data, binding, head, false);
    check(&first_log).unwrap();
    // Exhaustively omit each start, decision, outcome and terminal in the real run.
    assert_eq!(lines.len(), 12);
    for index in 0..lines.len() {
        let mut omitted = lines.clone();
        omitted.remove(index);
        let data = omitted.iter().map(|r| format!("{r}\n")).collect::<String>();
        assert!(check(data.as_bytes()).is_err(), "omission {index}");
    }
    // Check gaps even when the remaining records form a consistent chain.
    // The trusted head comes from the original receipt, never from the file.
    let rebuild = |records: &[Value]| {
        let mut prev = String::new();
        let mut data = Vec::new();
        for (i, record) in records.iter().enumerate() {
            let mut body = json!({"sequence":i,"previous_sha256":prev,"record":record});
            prev = sha256(&bytes(&body));
            body["record_sha256"] = json!(prev);
            serde_json::to_writer(&mut data, &body).unwrap();
            data.push(b'\n');
        }
        (data, prev)
    };
    let records: Vec<_> = lines.iter().map(|l| l["record"].clone()).collect();
    let (control, digest) = rebuild(&records);
    assert_eq!(digest, head);
    check(&control).unwrap();
    for i in 0..5 {
        let mut shortened = records.clone();
        shortened.drain(1 + i * 2..3 + i * 2);
        for (index, action) in shortened[1..9].iter_mut().enumerate() {
            action["effect_id"] = json!(index / 2 + 1);
        }
        assert!(check(&rebuild(&shortened).0).is_err(), "lost pair {i}");

        // Structural faults must fail even if given a matching recomputed head.
        for defect in [
            "missing outcome",
            "missing decision",
            "duplicate",
            "wrong action",
            "denied",
        ] {
            let mut changed = records.clone();
            let d = 1 + 2 * i;
            match defect {
                "missing outcome" => {
                    changed.remove(d + 1);
                }
                "missing decision" => {
                    changed.remove(d);
                }
                "duplicate" => changed.insert(d, records[d].clone()),
                "wrong action" => changed[d + 1]["effect"] = json!("other"),
                _ => changed[d]["allow"] = json!(false),
            }
            let (log, rewritten) = rebuild(&changed);
            assert!(
                devlish_audit::receipt::check_completed_session(&log, binding, &rewritten, false)
                    .is_err(),
                "accepted {defect} at {i}"
            );
        }
    }
    let mut wrong = binding.clone();
    wrong["skill_binding"]["revision"] = json!(999);
    assert!(
        devlish_audit::receipt::check_completed_session(&first_log, &wrong, head, false).is_err()
    );
    f.manifest["sequence"] = json!(6);
    f.manifest["release_id"] = json!("fixture-upgrade");
    f.save();
    assert_eq!(lookup().0, 409);
    install_skill(&f);
    let (code, next) = lookup();
    assert_eq!(code, 200);
    assert_ne!(next["release"], old["release"]);
    cmd["session_id"] = json!("after");
    assert_eq!(send(&cmd).0, 412);
    assert!(!f.dir.join("http-logs/after.jsonl").exists());
    cmd["expected_release_sha256"] = next["release"].clone();
    let (code, second) = send(&cmd);
    assert_eq!(code, 200);
    assert_eq!(second["record"]["release_sha256"], next["release"]);
    assert_eq!(fs::read(log).unwrap(), first_log);
    assert_ne!(first["session_id"], second["session_id"]);
}

#[cfg(unix)]
#[test]
fn skill_binding_rejects_revocation_expiry_untrusted_build_and_changed_source_before_dispatch() {
    let mut f = skill_fixture();
    install_skill(&f);
    let server = VerifiedServer::start(&f);
    let lookup = || server.request("GET", "/v1/skill-binding", true, "");
    let (code, proof) = lookup();
    assert_eq!(code, 200);
    let mut cmd: Value = serde_json::from_str(&workspace_body("baseline")).unwrap();
    cmd["expected_release_sha256"] = proof["release"].clone();
    cmd["expected_skill_fingerprint"] = proof["fingerprint"].clone();
    let logs = f.dir.join("http-logs");
    let blocked = || {
        assert_eq!(lookup().0, 409);
        assert_eq!(
            server.request("POST", "/v1/run", true, &cmd.to_string()).0,
            503
        );
        assert_eq!(fs::read_dir(&logs).unwrap().count(), 0);
    };
    let req = f.requirements.clone();
    f.requirements["revoked_manifest_sha256"] = json!([proof["release"]]);
    f.save();
    blocked();
    f.requirements = req.clone();
    f.requirements
        .as_object_mut()
        .unwrap()
        .remove("build_requirements");
    f.save();
    blocked();
    f.requirements = req;
    let end = f.manifest["valid_until"].clone();
    f.manifest["valid_until"] = json!(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            - 1
    );
    f.save();
    blocked();
    f.manifest["valid_until"] = end;
    f.save();
    assert_eq!(lookup().0, 200);
    fs::write(f.dir.join("source-closure"), b"modified").unwrap();
    blocked();
    // Even two valid signatures over an unrelated closure cannot bind this revision.
    f.manifest["sequence"] = json!(6);
    f.manifest["artifacts"].as_array_mut().unwrap().pop();
    f.profile["artifacts"].as_array_mut().unwrap().pop();
    let mut trust: Value =
        serde_json::from_slice(&fs::read(f.dir.join("trust.json")).unwrap()).unwrap();
    trust["keys"].as_array_mut().unwrap().pop();
    fs::write(f.dir.join("trust.json"), bytes(&trust)).unwrap();
    replace_json(&mut f, "source-closure", json!({"format":"changed"}));
    require_synthetic_builder(&mut f);
    install_skill(&f);
    blocked();
}

#[cfg(unix)]
#[test]
#[ignore = "Requires a built Polaris checkout, Playwright and Chrome"]
fn skill_binding_polaris_integration() {
    let root = std::env::var_os("POLARIS_TEST_ROOT")
        .expect("Set POLARIS_TEST_ROOT to the reviewed Polaris checkout");
    let f = skill_fixture();
    install_skill(&f);
    let server = VerifiedServer::start(&f);
    let ctx = json!({"release":sha256(&bytes(&f.manifest)), "port":server.url.rsplit(':').next().unwrap().parse::<u16>().unwrap(),
        "dir":PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/completeness")});
    let result = Command::new("node")
        .current_dir(root)
        .args(["--test", "tests/skill-result.browser.cjs"])
        .env("POLARIS_TEST_FIXTURE", ctx.to_string())
        .status()
        .unwrap();
    assert!(result.success());
}

#[cfg(unix)]
#[test]
fn checklist_partial_log_write_never_publishes_a_result() {
    let f = skill_fixture();
    install_skill(&f);
    let logs = f.dir.join("http-logs");
    let server = VerifiedServer::start(&f);
    let (status, proof) = server.request("GET", "/v1/skill-binding", true, "");
    assert_eq!(status, 200);
    let mut cmd: Value = serde_json::from_str(&workspace_body("baseline")).unwrap();
    cmd["expected_release_sha256"] = proof["release"].clone();
    cmd["expected_skill_fingerprint"] = proof["fingerprint"].clone();
    let send =
        |s: &VerifiedServer, cmd: &Value| s.request("POST", "/v1/run", true, &cmd.to_string());
    let (status, reply) = send(&server, &cmd);
    assert_eq!(status, 200);
    assert_eq!(reply["record"]["effect_attempts"], 5);
    let baseline = fs::read(logs.join("baseline.jsonl")).unwrap();
    let lines: Vec<_> = baseline.split_inclusive(|b| *b == b'\n').collect();
    assert_eq!(lines.len(), 12);
    let expected = [
        "read_file",
        "read_file",
        "write_file",
        "write_file",
        "respond",
    ];
    for (i, name) in expected.iter().enumerate() {
        for (j, kind) in ["effect_decision", "effect_outcome"].iter().enumerate() {
            let envelope: Value = serde_json::from_slice(lines[1 + i * 2 + j]).unwrap();
            let r = &envelope["record"];
            assert_eq!(r["type"], *kind);
            assert_eq!(r["effect"], *name);
            assert_eq!(r["effect_id"], i + 1);
            if j == 0 {
                assert_eq!(r["allow"], true);
            } else {
                assert_eq!(r["outcome"]["status"], "succeeded");
            }
        }
    }
    // Same-length IDs keep record boundaries aligned with the control run.
    let mut offset = 0;
    for (i, line) in lines.iter().enumerate() {
        let id = format!("fault-{i:02}");
        cmd["session_id"] = json!(id);
        let cap = offset + line.len() / 2;
        let limited = VerifiedServer::start_limited(&f, None, None, Some(cap as libc::rlim_t));
        let (status, error) = send(&limited, &cmd);
        assert!(status >= 400, "published success at record {i}");
        for key in ["record", "outputs", "responses"] {
            assert!(error.get(key).is_none(), "leaked {key} at record {i}");
        }
        assert_ne!(error["success"], true);
        let path = logs.join(format!("{id}.jsonl"));
        let partial = fs::read(&path).unwrap();
        assert_eq!(partial.len(), cap, "missed write fault at record {i}");
        assert_eq!(partial.iter().filter(|b| **b == b'\n').count(), i);
        // An unrestricted service cannot reuse a session with a partial log.
        assert_eq!(send(&server, &cmd).0, 409);
        assert_eq!(fs::read(path).unwrap(), partial);
        offset += line.len();
    }
    cmd["session_id"] = json!("recovery");
    assert_eq!(send(&server, &cmd).0, 200);
    assert_eq!(fs::read(logs.join("baseline.jsonl")).unwrap(), baseline);
}

#[cfg(unix)]
#[test]
fn worker_server_owns_the_process_and_redacts_events() {
    use std::os::unix::fs::PermissionsExt;
    let mut f = Fixture::new();
    let root = f.dir.canonicalize().unwrap();
    let workspaces = root.join("workspaces");
    fs::create_dir(&workspaces).unwrap();
    let ws = workspaces.join("DEMO-11");
    fs::create_dir(&ws).unwrap();
    fs::write(ws.join(".git"), "fixture").unwrap();
    let exe = root.join("fixture");
    fs::write(
        &exe,
        r#"#!/bin/sh
cat >/dev/null
test -z "$DEVLISH_SERVE_TOKEN" || exit 5
echo $$ >> runs
echo '{"type":"item.completed","item":{"type":"command_execution","command":"secret"}}'
if test "$(basename "$PWD")" = DEMO-11 && test $(wc -l < runs) -gt 1; then exec sleep 30; fi
"#,
    )
    .unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    replace_json(
        &mut f,
        "permissions",
        json!({"format":"devlish-runtime-permissions","format_version":1,"allowed_effects":["call_service","respond"],"instruction_limit":1000,"effect_budget":{"total":2,"per_effect":{"call_service":1,"respond":1}}}),
    );
    replace_json(
        &mut f,
        "tool-catalog",
        json!({"format":"devlish-tool-catalog","format_version":1,"host_effects":["call_service","respond"],"worker":{"workspaces":workspaces,"executable":exe,"sha256":sha256(&fs::read(&exe).unwrap())}}),
    );
    if let Some(desk) = std::env::var_os("POLARIS_TEST_CHECKOUT") {
        let source = PathBuf::from(desk).join("workflows/worker");
        f.manifest["policy_id"] = json!("polaris.worker_policy");
        f.requirements["policy_id"] = json!("polaris.worker_policy");
        f.profile["admission_state"] = json!("worker-admission.json");
        devlish_audit::admission::initialize(
            &root.join("worker-admission.json"),
            &bytes(&f.requirements),
        )
        .unwrap();
        replace_compiled(
            &mut f,
            "policy",
            &fs::read_to_string(source.join("policy.dvl")).unwrap(),
        );
        replace_compiled(
            &mut f,
            "program",
            &fs::read_to_string(source.join("workflow.dvl")).unwrap(),
        );
    } else {
        replace_compiled(&mut f, "program", "Get assignment from the caller with prompt \"Assignment?\"\nCreate worker entry with assignment as assignment\nRespond with true");
    }
    let server = VerifiedServer::start(&f);
    let pin = sha256(&bytes(&f.manifest));
    let run = |id: &str, a: Value| {
        server.request(
            "POST",
            "/v1/run",
            true,
            &json!({"session_id":id,"expected_release_sha256":pin,"input":{"assignment":a}})
                .to_string(),
        )
    };
    let job = json!({"issue":"DEMO-11","plan":{}});
    let response = run("first", job.clone());
    assert_eq!(response.0, 200, "{response:?}");
    assert_eq!(run("first", job.clone()).0, 409);
    assert_eq!(server.request("GET", "/v1/workers/first", false, "").0, 401);
    let wait = |id: &str| {
        for _ in 0..60 {
            let (_, v) = server.request("GET", &format!("/v1/workers/{id}"), true, "");
            if v["phase"] != "working" {
                return v;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("worker did not finish")
    };
    let v = wait("first");
    assert_eq!(v["phase"], "finished", "{v}");
    assert_eq!(v["events"], json!(["Local command finished."]));
    assert!(!v.to_string().contains("secret"));
    assert_eq!(
        fs::read_to_string(ws.join("runs")).unwrap().lines().count(),
        1
    );
    assert_eq!(run("second", job).0, 200);
    assert_eq!(run("cancel", json!({"stop":"second"})).0, 200);
    assert_eq!(wait("second")["phase"], "exited");

    if let Some(desk) = std::env::var_os("POLARIS_TEST_CHECKOUT") {
        let deployment = root.join("polaris-worker");
        fs::create_dir_all(deployment.join("credentials")).unwrap();
        fs::write(deployment.join("current"), pin).unwrap();
        let token = deployment.join("credentials/DEVLISH_SERVE_TOKEN");
        fs::write(&token, "a".repeat(64)).unwrap();
        fs::set_permissions(token, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(Command::new("node")
            .current_dir(desk)
            .args([
                "--test",
                "--test-name-pattern=attempt: manual",
                "tests/dispatch.test.mjs"
            ])
            .env("TEST_WORKER_ROOT", &root)
            .env("TEST_WORKER_PORT", server.url.rsplit(':').next().unwrap())
            .status()
            .unwrap()
            .success());
        assert_eq!(
            fs::read_to_string(workspaces.join("DEMO-10/runs"))
                .unwrap()
                .lines()
                .count(),
            2
        );
    }
}
