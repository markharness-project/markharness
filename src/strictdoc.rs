use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::model::{Body, Requirement};
use crate::workspace::{RelPath, StructureError, Workspace};

#[derive(Debug)]
pub struct StrictdocError(String);

impl fmt::Display for StrictdocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub fn resolve(root: &Path, ws: &mut Workspace) -> Result<(), StrictdocError> {
    let sources: Vec<(&RelPath, &Requirement, &str)> = ws
        .requirements
        .iter()
        .filter_map(|(path, r)| match &r.body {
            Body::Source(s) => Some((path, r, s.mid.as_str())),
            Body::Statement(_) => None,
        })
        .collect();
    if sources.is_empty() {
        return Ok(());
    }
    let statements = requirement_statements(&export(root)?)?;
    let mut errors = Vec::new();
    let mut resolved = Vec::new();
    for (path, r, mid) in sources {
        match statements.get(mid) {
            Some(statement) => resolved.push((r.uid.clone(), statement.clone())),
            None => errors.push(StructureError {
                path: path.clone(),
                message: format!("MID {mid:?} is not found in the StrictDoc requirements"),
            }),
        }
    }
    ws.errors.extend(errors);
    ws.source_statements.extend(resolved);
    Ok(())
}

fn export(root: &Path) -> Result<String, StrictdocError> {
    let out = tempfile::tempdir()
        .map_err(|e| StrictdocError(format!("cannot create a temporary directory: {e}")))?;
    let output = Command::new("strictdoc")
        .args(["export", "--formats", "json", "--output-dir"])
        .arg(out.path())
        // StrictDoc は、設定ファイル(`strictdoc_config.py`)を、最初の入力パスで探す。
        .arg(".")
        .current_dir(root)
        .output()
        .map_err(|e| StrictdocError(format!("cannot run `strictdoc`: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        return Err(StrictdocError(format!(
            "`strictdoc export` failed ({}):\n{}",
            output.status,
            detail.trim_end()
        )));
    }
    let file = out.path().join("json").join("index.json");
    let bytes = std::fs::read(&file).map_err(|e| {
        StrictdocError(format!(
            "cannot read the output of `strictdoc export` ({}): {e}",
            file.display()
        ))
    })?;
    String::from_utf8(bytes)
        .map_err(|_| StrictdocError("the output of `strictdoc export` is not UTF-8".to_string()))
}

fn requirement_statements(json: &str) -> Result<BTreeMap<String, String>, StrictdocError> {
    let root: Value = serde_json::from_str(json).map_err(|e| {
        StrictdocError(format!(
            "cannot parse the output of `strictdoc export`: {e}"
        ))
    })?;
    let mut statements = BTreeMap::new();
    let mut stack = vec![&root];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(map) => {
                if let Some((mid, statement)) = requirement_statement(map) {
                    statements.insert(mid.to_string(), statement.to_string());
                }
                stack.extend(map.values());
            }
            Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
    Ok(statements)
}

fn requirement_statement(map: &serde_json::Map<String, Value>) -> Option<(&str, &str)> {
    if map.get("_NODE_TYPE").and_then(Value::as_str) != Some("REQUIREMENT") {
        return None;
    }
    let statement = map.get("STATEMENT")?.as_str()?;
    Some((map.get("MID")?.as_str()?, statement))
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"DOCUMENTS":[{"_NODE_TYPE":"DOCUMENT","MID":"d","NODES":[
        {"_NODE_TYPE":"REQUIREMENT","MID":"a","STATEMENT":"one"},
        {"_NODE_TYPE":"SECTION","MID":"s","NODES":[
            {"_NODE_TYPE":"TEXT","MID":"t","STATEMENT":"text"},
            {"_NODE_TYPE":"FEATURE","MID":"f","STATEMENT":"feature"},
            {"_NODE_TYPE":"REQUIREMENT","MID":"b","TITLE":"no statement"}]}]}]}"#;

    #[test]
    fn only_requirements_with_a_statement_count() {
        let statements = requirement_statements(JSON).unwrap();
        assert_eq!(
            statements,
            BTreeMap::from([("a".to_string(), "one".to_string())])
        );
    }
}
