//! Offline conformance check for the reviewed completeness revision.
//! Reads fixed filenames only. No routing, policy evaluation or VM dispatch.
use super::{schema_shape, Project};
use crate::{integrity, sha256_hex};
use jsonschema::error::ValidationErrorKind;
use scraper::{Html, Selector};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

const MAPPING: &str = "check-document-completeness.json";
const EXPECTED: &str =
    include_str!("../../../../docs/skill-contract/check-document-completeness.json");
const INPUT: &str = include_str!("../../../../docs/skill-contract/input.schema.json");
const OUTPUT: &str = include_str!("../../../../docs/skill-contract/output.schema.json");
type Result<T> = std::result::Result<T, String>;

fn directory(path: &Path) -> Result<Project> {
    let root = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !root.is_dir() {
        return Err(format!("{}: expected a directory", path.display()));
    }
    Ok(Project(root))
}

// serde_json::Value normally keeps only the last occurrence. Reject
// conflicting declarations at any depth before comparing or validating.
struct Unique(Value);
impl<'de> serde::Deserialize<'de> for Unique {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        use serde::de::{self, MapAccess, SeqAccess, Visitor};
        struct Json;
        impl<'de> Visitor<'de> for Json {
            type Value = Unique;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON document with unique keys")
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Unique, A::Error> {
                let mut object = serde_json::Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if object.contains_key(&key) {
                        return Err(de::Error::custom(format!("duplicate field {key:?}")));
                    }
                    object.insert(key, map.next_value::<Unique>()?.0);
                }
                Ok(Unique(Value::Object(object)))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Unique, A::Error> {
                let mut values = Vec::new();
                while let Some(item) = seq.next_element::<Unique>()? {
                    values.push(item.0)
                }
                Ok(Unique(Value::Array(values)))
            }
            fn visit_unit<E>(self) -> std::result::Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_bool<E>(self, v: bool) -> std::result::Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> std::result::Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> std::result::Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> std::result::Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> std::result::Result<Unique, E> {
                Ok(Unique(v.into()))
            }
        }
        d.deserialize_any(Json)
    }
}

fn read(dir: &Project, name: &str) -> Result<Value> {
    let text = dir.read(Path::new(name))?;
    serde_json::from_str::<Unique>(&text)
        .map(|v| v.0)
        .map_err(|e| format!("{name}: {e}"))
}

// Compare JSON values, not file formatting. The reviewed version is embedded
// in the checker. A candidate cannot redefine its own schemas or permissions.
fn compare(expected: &Value, actual: &Value, path: &str) -> Result<()> {
    match (expected, actual) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                let field = format!("{path}/{key}");
                compare(
                    value,
                    b.get(key)
                        .ok_or_else(|| format!("{field}: missing declaration"))?,
                    &field,
                )?;
            }
            if let Some(key) = b.keys().find(|k| !a.contains_key(*k)) {
                return Err(format!("{path}/{key}: unexpected declaration"));
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (left, right)) in a.iter().zip(b).enumerate() {
                compare(left, right, &format!("{path}/{i}"))?;
            }
        }
        _ if expected != actual => return Err(format!("{path}: conflicts with reference value")),
        _ => {}
    }
    Ok(())
}

fn schema(root: &Project, name: &str, reference: &str) -> Result<Value> {
    let value = read(root, name)?;
    schema_shape(&value).map_err(|e| format!("{name}: {e}"))?;
    compare(&serde_json::from_str(reference).unwrap(), &value, name)?;
    Ok(value)
}

fn validate(schema: &Value, value: &Value) -> Result<()> {
    let validator =
        jsonschema::validator_for(schema).map_err(|e| format!("invalid contract schema: {e}"))?;
    validator.validate(value).map_err(|e| {
        let path = e.instance_path.to_string();
        match e.kind {
            ValidationErrorKind::Required { property } => format!(
                "{path}/{}: required field missing",
                property.as_str().unwrap_or("?")
            ),
            ValidationErrorKind::AdditionalProperties { unexpected } => {
                format!("{path}: unexpected fields {}", unexpected.join(", "))
            }
            ValidationErrorKind::OneOfNotValid { .. } => {
                format!("{path}/required and {path}/status: incompatible combination")
            }
            _ => format!("{path}: violates {}", e.schema_path),
        }
    })
}

fn unique<'a>(ids: &mut HashSet<&'a str>, id: &'a str, path: &str) -> Result<()> {
    if id.trim().is_empty() || !ids.insert(id) {
        return Err(format!("{path}: expected a unique nonempty identifier"));
    }
    Ok(())
}

/// Decode the original envelope before any lossy JSON conversion. The caller
/// supplies trusted limits and must also cap the transport before buffering.
/// Only the two canonical JSON byte sequences are suitable for staging.
pub fn decode_workspace_inputs(
    raw: &[u8],
    max_total: usize,
    max_file: usize,
) -> Result<[Vec<u8>; 2]> {
    if raw.len() > max_total {
        return Err("input envelope exceeds byte limit".into());
    }
    let Unique(values) = serde_json::from_slice(raw)
        .map_err(|_| "invalid input JSON or duplicate field".to_owned())?;
    let schema = serde_json::from_str(INPUT).map_err(|_| "invalid embedded input schema")?;
    validate(&schema, &values)?;
    let req = &values["requirements.json"];
    let inv = &values["inventory.json"];
    check_inputs(req, inv)?;
    let encode = |value: &Value| -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(value).map_err(|_| "invalid workspace input")?;
        if bytes.len() > max_file {
            return Err("workspace input exceeds file limit".into());
        }
        Ok(bytes)
    };
    let files = [encode(req)?, encode(inv)?];
    if files[0].len().saturating_add(files[1].len()) > max_total {
        return Err("staged inputs exceed total byte limit".into());
    }
    Ok(files)
}

pub(crate) fn validate_workspace_outputs(
    inputs: &[String; 2],
    summary: &str,
    report: &str,
) -> Result<()> {
    let parse = |s: &str| {
        serde_json::from_str::<Unique>(s)
            .map(|u| u.0)
            .map_err(|_| "invalid workspace JSON".to_string())
    };
    let summary = parse(summary)?;
    let schema = serde_json::from_str(OUTPUT).map_err(|_| "invalid embedded output schema")?;
    validate(
        &schema,
        &json!({"summary.json":summary,"report.html":report}),
    )?;
    check_summary(&parse(&inputs[0])?, &parse(&inputs[1])?, &summary)?;
    check_report(&summary, report)
}

// All indexed fields below have already passed the pinned JSON Schema.
fn check_inputs(req: &Value, inv: &Value) -> Result<()> {
    let mut targets = HashSet::new();
    unique(
        &mut targets,
        req["portfolio_id"].as_str().unwrap(),
        "requirements.json/portfolio_id",
    )?;
    for (i, site) in req["site_ids"].as_array().unwrap().iter().enumerate() {
        unique(
            &mut targets,
            site.as_str().unwrap(),
            &format!("requirements.json/site_ids/{i}"),
        )?;
    }
    let mut ids = HashSet::new();
    for (i, rule) in req["rules"].as_array().unwrap().iter().enumerate() {
        unique(
            &mut ids,
            rule["requirement_id"].as_str().unwrap(),
            &format!("requirements.json/rules/{i}/requirement_id"),
        )?;
    }
    let mut reviewed = HashSet::new();
    for (i, id) in inv["reviewed_targets"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let path = format!("inventory.json/reviewed_targets/{i}");
        let target = id.as_str().unwrap();
        if !targets.contains(target) {
            return Err(format!("{path}: unknown target"));
        }
        unique(&mut reviewed, target, &path)?;
    }
    for (i, item) in inv["evidence"].as_array().unwrap().iter().enumerate() {
        if !targets.contains(item["target_id"].as_str().unwrap()) {
            return Err(format!(
                "inventory.json/evidence/{i}/target_id: unknown target"
            ));
        }
    }
    Ok(())
}

fn check_summary(req: &Value, inv: &Value, summary: &Value) -> Result<()> {
    for field in ["stage", "structure"] {
        compare(
            &req[field],
            &summary[field],
            &format!("summary.json/{field}"),
        )?;
    }
    let mut evidence: HashMap<(&str, &str), Vec<&Value>> = HashMap::new();
    for item in inv["evidence"].as_array().unwrap() {
        evidence
            .entry((
                item["target_id"].as_str().unwrap(),
                item["doc_type"].as_str().unwrap(),
            ))
            .or_default()
            .push(item);
    }
    let reviewed: HashSet<_> = inv["reviewed_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let rows = summary["matrix"].as_array().unwrap();
    let mut i = 0;
    for rule in req["rules"].as_array().unwrap() {
        let targets = if rule["scope"] == "portfolio" {
            std::slice::from_ref(&req["portfolio_id"])
        } else {
            req["site_ids"].as_array().unwrap().as_slice()
        };
        for target in targets {
            let path = format!("summary.json/matrix/{i}");
            let row = rows.get(i).ok_or_else(|| format!("{path}: missing row"))?;
            i += 1;
            for field in ["requirement_id", "scope", "doc_type"] {
                compare(&rule[field], &row[field], &format!("{path}/{field}"))?;
            }
            compare(target, &row["target_id"], &format!("{path}/target_id"))?;
            compare(
                &rule["source_ref"],
                &row["requirement_ref"],
                &format!("{path}/requirement_ref"),
            )?;
            let stage_matches = rule["stage"] == "all" || rule["stage"] == req["stage"];
            let conditional = rule["structure"] != "all";
            let required = if !stage_matches {
                Value::Bool(false)
            } else if conditional && req["structure"] == "unknown" {
                Value::Null
            } else {
                Value::Bool(!conditional || rule["structure"] == req["structure"])
            };
            if row["required"] != required {
                return Err(format!(
                    "{path}/required: inconsistent with stage or structure"
                ));
            }
            let target = target.as_str().unwrap();
            let matches = if required == true {
                evidence
                    .get(&(target, rule["doc_type"].as_str().unwrap()))
                    .map(Vec::as_slice)
                    .unwrap_or_default()
            } else {
                &[]
            };
            if !row["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .eq(matches.iter().copied())
            {
                return Err(format!(
                    "{path}/evidence: expected original matching inventory records in order"
                ));
            }
            // Check corroboration only. Never construct a replacement matrix.
            let complete = matches.iter().any(|e| e["review_state"] == "complete");
            let partial = matches.iter().any(|e| e["review_state"] == "partial");
            let valid = match row["status"].as_str().unwrap() {
                "present" => complete,
                "partial" => !complete && partial,
                "missing" => matches.is_empty() && reviewed.contains(target),
                "not-applicable" => required == false,
                "not-reviewed" => {
                    required.is_null()
                        || (!complete
                            && !partial
                            && (!matches.is_empty() || !reviewed.contains(target)))
                }
                _ => false,
            };
            if !valid {
                return Err(format!(
                    "{path}/status: inconsistent with review coverage or evidence"
                ));
            }
        }
    }
    if i != rows.len() {
        return Err(format!("summary.json/matrix/{i}: unexpected row"));
    }
    Ok(())
}

fn check_report(summary: &Value, report: &str) -> Result<()> {
    let html = Html::parse_document(report);
    let table = Selector::parse("table").unwrap();
    let body = Selector::parse("table > tbody").unwrap();
    let rows = Selector::parse("table > tbody > tr").unwrap();
    let matrix = summary["matrix"].as_array().unwrap();
    if html.select(&table).count() != 1
        || html.select(&body).count() != 1
        || html.select(&rows).count() != matrix.len()
    {
        return Err("report.html/table: expected one body with all summary rows".into());
    }
    for (i, (tr, row)) in html.select(&rows).zip(matrix).enumerate() {
        let path = format!("report.html/table/{i}");
        let cells: Vec<_> = tr.child_elements().collect();
        if cells.len() != 5 || cells.iter().any(|c| c.value().name() != "td") {
            return Err(format!("{path}: expected five cells"));
        }
        for (cell, key) in
            cells
                .iter()
                .zip(["requirement_id", "target_id", "status", "requirement_ref"])
        {
            if cell.child_elements().next().is_some()
                || cell.text().collect::<String>().trim() != row[key].as_str().unwrap().trim()
            {
                return Err(format!(
                    "{path}/{key}: differs from summary or contains markup"
                ));
            }
        }
        let lists: Vec<_> = cells[4].child_elements().collect();
        if lists.len() != 1 || lists[0].value().name() != "ul" {
            return Err(format!("{path}/evidence: expected a list"));
        }
        // Element iteration omits text nodes beside the list or its entries.
        for parent in [cells[4], lists[0]] {
            if parent.children().any(|node| {
                node.value()
                    .as_text()
                    .is_some_and(|text| !text.trim().is_empty())
            }) {
                return Err(format!(
                    "{path}/evidence: unexpected text outside citations"
                ));
            }
        }
        let entries: Vec<_> = lists[0].child_elements().collect();
        let evidence = row["evidence"].as_array().unwrap();
        if entries.len() != evidence.len() {
            return Err(format!("{path}/evidence: wrong record count"));
        }
        for (j, (li, item)) in entries.iter().zip(evidence).enumerate() {
            let citation = format!(
                "{} — {}",
                item["title"].as_str().unwrap(),
                item["source_ref"].as_str().unwrap()
            );
            if li.value().name() != "li"
                || li.child_elements().next().is_some()
                || li.text().collect::<String>().trim() != citation.trim()
            {
                return Err(format!(
                    "{path}/evidence/{j}: expected escaped title and source reference"
                ));
            }
        }
    }
    Ok(())
}

fn digest(value: Value) -> String {
    sha256_hex(&serde_json::to_vec(&value).unwrap())
}

fn bindings(m: &Value, input: &Value, output: &Value) -> Value {
    let source = &m["source"];
    let files = &source["files_sha256"];
    let program = digest(json!([files["app.dvl"], source["dependencies"]]));
    let contract = digest(json!([
        m["contract_version"],
        m["application"],
        m["workspace"],
        input,
        output
    ]));
    let binding = digest(json!([
        program,
        contract,
        m["operator"],
        files["policy.dvl"],
        files["limits.json"],
        m["catalog"],
        source["commit"]
    ]));
    json!({
        "program_sha256": program,
        "contract_sha256": contract,
        "revision_binding_sha256": binding
    })
}

/// Verify optional retained evidence for one published catalog revision.
/// These fingerprints cannot authorize dispatch or replace verified admission.
pub fn check(
    root: &Path,
    source: Option<&Path>,
    inputs: Option<&Path>,
    outputs: Option<&Path>,
) -> Result<Value> {
    let dir = directory(root)?;
    let mapping = read(&dir, MAPPING)?;
    compare(&serde_json::from_str(EXPECTED).unwrap(), &mapping, MAPPING)?;
    let input = schema(&dir, "input.schema.json", INPUT)?;
    let output = schema(&dir, "output.schema.json", OUTPUT)?;
    if let Some(path) = source {
        let src = directory(path)?;
        for (name, hash) in mapping["source"]["files_sha256"].as_object().unwrap() {
            integrity::read_verified(&src.resolve(Path::new(name))?, hash.as_str().unwrap())?;
        }
        integrity::read_verified(
            &src.resolve(Path::new("skill.json"))?,
            mapping["catalog"]["file_sha256"].as_str().unwrap(),
        )?;
    }
    if outputs.is_some() && inputs.is_none() {
        return Err("--outputs requires --inputs".into());
    }
    if let Some(path) = inputs {
        let src = directory(path)?;
        let values = json!({
            "requirements.json": read(&src, "requirements.json")?,
            "inventory.json": read(&src, "inventory.json")?
        });
        validate(&input, &values)?;
        let req = &values["requirements.json"];
        let inv = &values["inventory.json"];
        check_inputs(req, inv)?;
        if let Some(path) = outputs {
            let out = directory(path)?;
            let values = json!({
                "summary.json": read(&out, "summary.json")?,
                "report.html": out.read(Path::new("report.html"))?
            });
            validate(&output, &values)?;
            check_summary(req, inv, &values["summary.json"])?;
            check_report(
                &values["summary.json"],
                values["report.html"].as_str().unwrap(),
            )?;
        }
    }
    Ok(json!({
        "skill": mapping["catalog"]["id"],
        "revision": mapping["catalog"]["revision"],
        "source_checked": source.is_some(),
        "inputs_checked": inputs.is_some(),
        "outputs_checked": outputs.is_some(),
        "bindings": bindings(&mapping, &input, &output)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_inputs_are_bounded_and_contract_checked_before_staging() {
        let input = json!({
            "requirements.json": {"stage":"closing","structure":"unknown",
                "portfolio_id":"p","site_ids":[],"rules":[]},
            "inventory.json":{"reviewed_targets":["p"],"evidence":[]}
        });
        let raw = input.to_string();
        let file_limit = input["requirements.json"].to_string().len();
        let files = decode_workspace_inputs(raw.as_bytes(), raw.len(), file_limit).unwrap();
        for (bytes, key) in files.iter().zip(["requirements.json", "inventory.json"]) {
            assert_eq!(serde_json::from_slice::<Value>(bytes).unwrap(), input[key]);
        }
        assert!(decode_workspace_inputs(raw.as_bytes(), raw.len() - 1, file_limit).is_err());
        assert!(decode_workspace_inputs(raw.as_bytes(), raw.len(), file_limit - 1).is_err());
        for bad in [
            raw.replace("inventory.json", "../inventory.json"),
            raw.replace(r#""stage":"#, r#""stage":"closing","stage":"#),
            raw.replace(r#"["p"]"#, r#"["unknown"]"#),
            raw.replacen('{', r#"{"path":"/tmp/other","#, 1),
            "{}".to_string(),
        ] {
            assert!(decode_workspace_inputs(bad.as_bytes(), 4096, 4096).is_err());
        }
    }

    #[test]
    fn report_rejects_extra_evidence_text() {
        let summary = json!({"matrix": [{
            "requirement_id":"R", "target_id":"T", "status":"missing", "requirement_ref":"ref",
            "evidence":[{"title":"A", "source_ref":"B"}]
        }]});
        let report = "<table><tr><td>R</td><td>T</td><td>missing</td><td>ref</td><td> <ul> <li>A — B</li> </ul> </td></tr></table>";
        check_report(&summary, report).unwrap();
        for marker in ["<ul>", "<li>", "</li>", "</ul>"] {
            let changed = report.replace(marker, &format!("{marker}contradiction"));
            assert!(check_report(&summary, &changed).is_err());
        }
    }
    #[test]
    fn program_contract_and_policy_changes_invalidate_their_bindings() {
        let m: Value = serde_json::from_str(EXPECTED).unwrap();
        let input = serde_json::from_str(INPUT).unwrap();
        let output = serde_json::from_str(OUTPUT).unwrap();
        let original = bindings(&m, &input, &output);
        for (pointer, program_change, contract_change) in [
            ("/source/files_sha256/app.dvl", true, false),
            ("/source/dependencies", true, false),
            ("/source/files_sha256/policy.dvl", false, false),
            ("/source/files_sha256/limits.json", false, false),
            ("/contract_version", false, true),
            ("/operator/policy", false, false),
        ] {
            let mut changed = m.clone();
            *changed.pointer_mut(pointer).unwrap() = json!("changed");
            let result = bindings(&changed, &input, &output);
            assert_ne!(
                original["revision_binding_sha256"], result["revision_binding_sha256"],
                "{pointer}"
            );
            assert_eq!(
                original["program_sha256"] != result["program_sha256"],
                program_change,
                "{pointer}"
            );
            assert_eq!(
                original["contract_sha256"] != result["contract_sha256"],
                contract_change,
                "{pointer}"
            );
        }
    }
}
