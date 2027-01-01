use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

#[derive(Debug)]
pub struct StrictdocError(String);

impl fmt::Display for StrictdocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrictdocRequirement {
    pub title: Option<String>,
    pub statement: String,
}

pub fn requirements_by_mid(
    root: &Path,
) -> Result<BTreeMap<String, StrictdocRequirement>, StrictdocError> {
    requirements(&export(root)?)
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

fn requirements(json: &str) -> Result<BTreeMap<String, StrictdocRequirement>, StrictdocError> {
    let root: Value = serde_json::from_str(json).map_err(|e| {
        StrictdocError(format!(
            "cannot parse the output of `strictdoc export`: {e}"
        ))
    })?;
    let mut requirements = BTreeMap::new();
    let mut stack = vec![&root];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(map) => {
                if let Some((mid, found)) = requirement(map) {
                    requirements.insert(mid.to_string(), found);
                }
                stack.extend(map.values());
            }
            Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
    Ok(requirements)
}

fn requirement(map: &serde_json::Map<String, Value>) -> Option<(&str, StrictdocRequirement)> {
    if map.get("_NODE_TYPE").and_then(Value::as_str) != Some("REQUIREMENT") {
        return None;
    }
    let statement = map.get("STATEMENT")?.as_str()?;
    let found = StrictdocRequirement {
        title: map.get("TITLE").and_then(Value::as_str).map(str::to_string),
        statement: statement.to_string(),
    };
    Some((map.get("MID")?.as_str()?, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"DOCUMENTS":[{"_NODE_TYPE":"DOCUMENT","MID":"d","NODES":[
        {"_NODE_TYPE":"REQUIREMENT","MID":"a","STATEMENT":"one"},
        {"_NODE_TYPE":"REQUIREMENT","MID":"c","TITLE":"Three","STATEMENT":"three"},
        {"_NODE_TYPE":"SECTION","MID":"s","NODES":[
            {"_NODE_TYPE":"TEXT","MID":"t","STATEMENT":"text"},
            {"_NODE_TYPE":"FEATURE","MID":"f","STATEMENT":"feature"},
            {"_NODE_TYPE":"REQUIREMENT","MID":"b","TITLE":"no statement"}]}]}]}"#;

    #[test]
    fn only_requirements_with_a_statement_count() {
        let found = requirements(JSON).unwrap();
        let of = |title: Option<&str>, statement: &str| StrictdocRequirement {
            title: title.map(str::to_string),
            statement: statement.to_string(),
        };
        assert_eq!(
            found,
            BTreeMap::from([
                ("a".to_string(), of(None, "one")),
                ("c".to_string(), of(Some("Three"), "three")),
            ])
        );
    }
}
