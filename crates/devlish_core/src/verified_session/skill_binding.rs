//! The first dedicated skill endpoint. The trusted runtime embeds the reviewed
//! mapping and schema bytes. A catalog or client cannot choose these inputs.
use devlish_audit::{
    release::{Manifest, ReleaseVerification, Role},
    sha256,
};
use serde_json::{json, Value};

const ID: &str = "check-document-completeness";
const MAPPING: &[u8] =
    include_bytes!("../../../../docs/skill-contract/check-document-completeness.json");
const INPUT: &[u8] = include_bytes!("../../../../docs/skill-contract/input.schema.json");
const OUTPUT: &[u8] = include_bytes!("../../../../docs/skill-contract/output.schema.json");

pub(super) fn verify(
    m: &Manifest,
    release: &ReleaseVerification,
    workspace: bool,
) -> Result<Option<Value>, String> {
    if m.workflow != ID {
        return Ok(None);
    }
    let mapping: Value = serde_json::from_slice(MAPPING).map_err(|e| e.to_string())?;
    let source = &mapping["source"];
    let skill = &mapping["catalog"];
    if !workspace
        || !release.builder_statements_authenticated
        || !release.builder_statements_required
        || source["repository"] != m.repository
        || source["commit"] != m.commit
        || skill["id"] != ID
        || mapping["application"]["workflow"]["id"] != ID
        || mapping["contract_version"] != 1
        || source["dependencies"] != json!([])
    {
        return Err(
            "skill requires its approved source, workspace and independent builders".into(),
        );
    }
    // Both builder statements must address this single closure. Reject extra
    // role choices so the profile cannot select a different admitted program.
    for role in [
        Role::SourceClosure,
        Role::Program,
        Role::Policy,
        Role::Compiler,
        Role::Runtime,
        Role::Permissions,
        Role::ToolCatalog,
        Role::Containment,
    ] {
        if m.artifacts.iter().filter(|a| a.role == role).count() != 1 {
            return Err("ambiguous skill release".into());
        }
    }
    let closure = json!({
        "format":"devlish-skill-source-v1",
        "mapping_sha256":sha256(MAPPING),
        "input_sha256":sha256(INPUT),
        "output_sha256":sha256(OUTPUT),
        "files_sha256":source["files_sha256"],
        "catalog_sha256":skill["file_sha256"]
    });
    let digest = sha256(&serde_json::to_vec(&closure).map_err(|e| e.to_string())?);
    if !m
        .artifacts
        .iter()
        .any(|a| a.role == Role::SourceClosure && a.sha256 == digest)
    {
        return Err("signed skill source or contract differs from review".into());
    }
    Ok(Some(json!({
        "version":1, "id":ID, "revision":skill["revision"], "fingerprint":skill["fingerprint_sha256"],
        "files":source["files_sha256"], "release":release.manifest_signature.artifact_sha256,
        "closure":digest, "expires":release.admission_valid_until()
    })))
}
