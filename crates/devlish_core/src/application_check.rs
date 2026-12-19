//! Static checks for the convention-v1 application layout. No VM is constructed.
pub mod completeness;
use super::{compile_source_with_root, parse_source, CompileOptions, Expression, StatementKind};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

const POLICY: &str = "policies/application.dvl";
const LIMITS: &str = "policies/limits.json";
const SETTINGS: &str = "config/application.dvl";
const ROUTES: &str = "config/routes.dvl";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Workflow {
    id: String,
    entry: String,
    input_schema: Option<String>,
    output_schema: Option<String>,
    policy: Option<String>,
}

struct Project(PathBuf);

impl Project {
    fn resolve(&self, path: &Path) -> Result<PathBuf, String> {
        let resolved = self
            .0
            .join(path)
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if !resolved.starts_with(&self.0) {
            return Err(format!(
                "{} resolves outside the application",
                path.display()
            ));
        }
        Ok(resolved)
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        let bytes = crate::integrity::read_regular_file(&self.resolve(path)?)?;
        String::from_utf8(bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn compile(&self, path: &Path) -> Result<String, String> {
        let source = self.read(path)?;
        let options = CompileOptions {
            source_path: Some(
                self.0
                    .join(path)
                    .to_str()
                    .ok_or("source path must be UTF-8")?
                    .into(),
            ),
            search_paths: vec![],
        };
        compile_source_with_root(&source, options, Some(&self.0))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(source)
    }

    fn entries(&self, path: &Path) -> Result<Vec<PathBuf>, String> {
        let entries =
            fs::read_dir(self.resolve(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut paths = Vec::new();
        for entry in entries {
            paths.push(
                path.join(
                    entry
                        .map_err(|e| format!("{}: {e}", path.display()))?
                        .file_name(),
                ),
            );
        }
        paths.sort();
        Ok(paths)
    }

    fn schema(&self, path: &Path) -> Result<(), String> {
        let schema: Value = serde_json::from_str(&self.read(path)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        schema_shape(&schema).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn check_feature_files(
        &self,
        dir: &Path,
        active: &mut HashSet<PathBuf>,
        checked: &HashSet<PathBuf>,
    ) -> Result<(), String> {
        let resolved = self.resolve(dir)?;
        if !active.insert(resolved.clone()) {
            return Err(format!("{}: directory cycle", dir.display()));
        }
        for path in self.entries(dir)? {
            if self.resolve(&path)?.is_dir() {
                self.check_feature_files(&path, active, checked)?;
            } else if !checked.contains(&path) {
                if path.extension().is_some_and(|s| s == "dvl") {
                    self.compile(&path)?;
                } else if path.to_string_lossy().ends_with(".schema.json") {
                    self.schema(&path)?;
                }
            }
        }
        active.remove(&resolved);
        Ok(())
    }

    fn workflow(&self, dir: &Path, ids: &mut HashSet<String>) -> Result<(), String> {
        let manifest = dir.join("workflow.toml");
        let w: Workflow = toml::from_str(&self.read(&manifest)?)
            .map_err(|e| format!("{}: {e}", manifest.display()))?;
        if !ids.insert(w.id.clone()) {
            return Err(format!(
                "{}: duplicate workflow id {:?}",
                manifest.display(),
                w.id
            ));
        }
        if dir.file_name().and_then(|s| s.to_str()) != Some(&w.id) || w.id.trim().is_empty() {
            return Err(format!(
                "{}: workflow id {:?} must match its directory",
                manifest.display(),
                w.id
            ));
        }
        let mut checked = HashSet::new();
        let references = [
            (w.entry.as_str(), "dvl"),
            (
                w.input_schema.as_deref().unwrap_or("input.schema.json"),
                "json",
            ),
            (
                w.output_schema.as_deref().unwrap_or("output.schema.json"),
                "json",
            ),
        ];
        for (name, extension) in references
            .into_iter()
            .chain(w.policy.as_deref().map(|p| (p, "dvl")))
        {
            let reference = Path::new(name);
            if reference
                .components()
                .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
                || reference.extension().and_then(|s| s.to_str()) != Some(extension)
            {
                return Err(format!(
                    "{}: invalid .{extension} reference {name:?}",
                    manifest.display()
                ));
            }
            let path = dir.join(reference);
            if checked.insert(path.clone()) {
                if extension == "dvl" {
                    self.compile(&path)?;
                } else {
                    self.schema(&path)?;
                }
            }
        }
        self.check_feature_files(dir, &mut HashSet::new(), &checked)
    }
}

// Structural checks only. Unknown vocabulary keywords are allowed and schema
// references are never fetched. Checking a request against a schema is a separate operation.
fn schema_shape(schema: &Value) -> Result<(), String> {
    if schema.is_boolean() {
        return Ok(());
    }
    let fields = schema
        .as_object()
        .ok_or("expected a JSON Schema object or boolean")?;
    for (key, value) in fields {
        match key.as_str() {
            "type" => {
                let valid = |v: &Value| {
                    matches!(
                        v.as_str(),
                        Some(
                            "null"
                                | "boolean"
                                | "object"
                                | "array"
                                | "number"
                                | "string"
                                | "integer"
                        )
                    )
                };
                if !valid(value)
                    && !value
                        .as_array()
                        .is_some_and(|a| !a.is_empty() && a.iter().all(valid))
                {
                    return Err("invalid schema type".into());
                }
            }
            "required"
                if !value
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_string)) =>
            {
                return Err("required must be a list of property names".into())
            }
            "properties" | "patternProperties" | "$defs" | "definitions" => {
                for (name, child) in value
                    .as_object()
                    .ok_or_else(|| format!("{key} must be an object"))?
                {
                    schema_shape(child).map_err(|e| format!("{key}.{name}: {e}"))?;
                }
            }
            "allOf" | "anyOf" | "oneOf" | "prefixItems" => {
                let items = value
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .ok_or_else(|| format!("{key} must be a nonempty schema array"))?;
                for child in items {
                    schema_shape(child).map_err(|e| format!("{key}: {e}"))?;
                }
            }
            "items" if value.is_array() => {
                for child in value.as_array().unwrap() {
                    schema_shape(child)?;
                }
            }
            "items" | "additionalProperties" | "contains" | "not" | "if" | "then" | "else" => {
                schema_shape(value).map_err(|e| format!("{key}: {e}"))?
            }
            "$ref" | "$schema" if !value.is_string() => {
                return Err(format!("{key} must be a string"))
            }
            _ => {}
        }
    }
    Ok(())
}

// Inspect only literal declarations. In particular never evaluate a builtin,
// import, branch, or effect to discover a route or a configuration path.
fn literal(expr: &Expression) -> Result<Value, String> {
    match expr {
        Expression::Literal(v) => Ok(v.clone()),
        Expression::RecordLiteral(fields) => {
            let mut record = serde_json::Map::new();
            for (key, value) in fields {
                if record.insert(key.clone(), literal(value)?).is_some() {
                    return Err(format!("duplicate field {key}"));
                }
            }
            Ok(Value::Object(record))
        }
        Expression::ListLiteral(items) => items.iter().map(literal).collect(),
        _ => Err("expected a literal declaration".into()),
    }
}

fn declaration(source: &str, empty: Value) -> Result<Value, String> {
    let program = parse_source(source).map_err(|e| e.to_string())?;
    let Some((last, bindings)) = program.statements.split_last() else {
        return Ok(empty);
    };
    let mut names = HashMap::new();
    for stmt in bindings {
        if let StatementKind::Assignment { target, value } = &stmt.kind {
            if names.insert(target, literal(value)?).is_some() {
                return Err(format!("duplicate declaration {target}"));
            }
        } else {
            return Err(format!("expected literal assignment on line {}", stmt.line));
        }
    }
    let resolve = |expr: &Expression| match expr {
        Expression::Variable(name) => names
            .get(name)
            .cloned()
            .ok_or_else(|| format!("unknown declaration {name}")),
        _ => literal(expr),
    };
    match &last.kind {
        StatementKind::RespondWith {
            value: Expression::ListLiteral(items),
        } => items.iter().map(resolve).collect(),
        StatementKind::RespondWith { value } => resolve(value),
        _ => Err("expected a final Respond with declaration".into()),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Route {
    method: String,
    path: String,
    workflow: String,
}

fn routes(source: &str, ids: &HashSet<String>) -> Result<(), String> {
    let routes: Vec<Route> = serde_json::from_value(declaration(source, Value::Array(Vec::new()))?)
        .map_err(|e| e.to_string())?;
    let mut pairs = HashSet::new();
    for route in routes {
        if route.method.is_empty()
            || !route.method.bytes().all(|c| c.is_ascii_uppercase())
            || !route.path.starts_with('/')
            || route.path.starts_with("//")
            || route.path.contains(['?', '#', '\\'])
            || route.path.chars().any(char::is_whitespace)
            || route.path.split('/').any(|s| matches!(s, "." | ".."))
        {
            return Err(format!("invalid route {:?} {:?}", route.method, route.path));
        }
        if !ids.contains(&route.workflow) {
            return Err(format!(
                "unknown workflow {:?} for {} {}",
                route.workflow, route.method, route.path
            ));
        }
        if !pairs.insert((route.method.clone(), route.path.clone())) {
            return Err(format!("duplicate route {} {}", route.method, route.path));
        }
    }
    Ok(())
}

pub fn check(root: &Path) -> Result<(), String> {
    let project = Project(
        root.canonicalize()
            .map_err(|e| format!("{}: {e}", root.display()))?,
    );
    let manifest: toml::Table = toml::from_str(&project.read(Path::new("devlish.toml"))?)
        .map_err(|e| format!("devlish.toml: {e}"))?;
    if manifest.get("convention").and_then(|v| v.as_str()) != Some("1") {
        return Err("devlish.toml: expected convention = \"1\"".into());
    }
    for field in ["name", "version"] {
        if manifest
            .get(field)
            .and_then(|v| v.as_str())
            .is_none_or(|s| s.trim().is_empty())
        {
            return Err(format!("devlish.toml: expected nonempty {field}"));
        }
    }
    for path in ["application.dvl", "boot.dvl", "lifecycle.dvl", POLICY] {
        project.compile(Path::new(path))?;
    }
    for path in [
        SETTINGS,
        "config/environments/development.dvl",
        "config/environments/production.dvl",
    ] {
        let settings = declaration(
            &project.compile(Path::new(path))?,
            Value::Object(Default::default()),
        )
        .map_err(|e| format!("{path}: {e}"))?;
        let record = settings
            .as_object()
            .ok_or_else(|| format!("{path}: expected a settings record"))?;
        for (field, expected) in [("policy", POLICY), ("limits", LIMITS)] {
            if record
                .get(field)
                .is_some_and(|v| v.as_str() != Some(expected))
            {
                return Err(format!("{path}: {field} must reference {expected}"));
            }
        }
        if let Some(frontend) = record.get("frontend") {
            if !matches!(frontend.as_str(), Some("vite" | "external" | "none")) {
                return Err(format!("{path}: invalid frontend"));
            }
        }
    }
    let budgets = serde_json::from_str(&project.read(Path::new(LIMITS))?)
        .map_err(|e| format!("{LIMITS}: {e}"))?;
    crate::service::execution_limits(&budgets).map_err(|e| format!("{LIMITS}: {e}"))?;
    let mut ids = HashSet::new();
    for dir in project.entries(Path::new("workflows"))? {
        if project.resolve(&dir)?.is_dir() {
            project.workflow(&dir, &mut ids)?;
        }
    }
    routes(&project.compile(Path::new(ROUTES))?, &ids).map_err(|e| format!("{ROUTES}: {e}"))
}
