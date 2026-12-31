use devlish_core::{compile_source_to_json, governed_run::GovernedRun, CompileOptions};
use devlish_vm::{
    policy::{EffectPolicy, PolicyRecorder},
    HostEffects,
};
use serde_json::{json, Value};

fn compile(source: &str) -> Value {
    serde_json::from_str(
        &compile_source_to_json(
            source,
            CompileOptions {
                source_path: None,
                search_paths: vec![],
            },
        )
        .unwrap(),
    )
    .unwrap()
}

#[derive(Default)]
struct Host {
    responses: Vec<Value>,
}

fn short() -> Value {
    json!({"id":42,"title":"A short","link":"https://countdown-prod.fly.dev/videos/a-short",
        "writing_mode":"short","subtype":null,"runtime":"medium","status":"idea","batch":"ideas","hook":null})
}

impl HostEffects for Host {
    fn emit_event(&mut self, _: &Value) {}
    fn write_file(&mut self, _: &Value) -> Result<(), String> {
        panic!("unexpected write")
    }
    fn call_service(&mut self, req: &Value) -> Result<Value, String> {
        assert_eq!(
            *req,
            json!({"service":"countdown","action":"search","arguments":{"query":"random_short"}})
        );
        Ok(short())
    }
    fn respond(&mut self, value: &Value) -> Result<(), String> {
        self.responses.push(value.clone());
        Ok(())
    }
}
struct Records;
impl PolicyRecorder for Records {
    fn record(&mut self, _: &Value) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn returns_approved_short_from_service_call() {
    let program = compile(include_str!(
        "../../../examples/countdown_random_short/workflow.dvl"
    ));
    let policy = EffectPolicy::new(compile(include_str!(
        "../../../examples/countdown_random_short/policy.dvl"
    )))
    .unwrap();
    let run = GovernedRun::new(
        program,
        json!({}),
        policy,
        10000,
        ["call_service".into(), "respond".into()].into(),
    )
    .unwrap();
    let mut host = Host::default();
    run.run(&mut host, &mut Records).unwrap();
    assert_eq!(host.responses, vec![short()]);
}
