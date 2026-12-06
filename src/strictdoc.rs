//! StrictDoc の実行と、MID による要求の引き当て。外部との境界の1つ。
//! `strictdoc export --formats json` の出力だけで読む。独自のパーサーは持たない。

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::model::Body;
use crate::workspace::{StructureError, Workspace};

/// `source` を持つ要求の MID が、StrictDoc の要求にあるかを確かめる。無ければ、構造エラーにする。
/// 本文の利用(fingerprint)は、チケット 08 で足す。
/// `source` を持つ要求が無ければ、StrictDoc を実行しない。
/// `Err` は StrictDoc を実行できない場合で、入力不正(終了コード 2)にする。
pub fn resolve(root: &Path, ws: &mut Workspace) -> Result<(), String> {
    let sources: Vec<(&String, &str)> = ws
        .requirements
        .iter()
        .filter_map(|(path, r)| match &r.body {
            Body::Source(s) => Some((path, s.mid.as_str())),
            Body::Statement(_) => None,
        })
        .collect();
    if sources.is_empty() {
        return Ok(());
    }
    let mids = requirement_mids(&export(root)?)?;
    let errors: Vec<StructureError> = sources
        .into_iter()
        .filter(|(_, mid)| !mids.contains(*mid))
        .map(|(path, mid)| StructureError {
            path: path.clone(),
            message: format!("MID {mid:?} is not found in the StrictDoc requirements"),
        })
        .collect();
    ws.errors.extend(errors);
    Ok(())
}

/// プロジェクトルートで `strictdoc export --formats json` を実行し、JSON を返す。
/// 設定ファイル(`strictdoc_config.py`)の探索はルートで行われる。出力は一時ディレクトリへ出す。
fn export(root: &Path) -> Result<String, String> {
    let out =
        tempfile::tempdir().map_err(|e| format!("cannot create a temporary directory: {e}"))?;
    let output = Command::new("strictdoc")
        .args(["export", "--formats", "json", "--output-dir"])
        .arg(out.path())
        .arg(".")
        .current_dir(root)
        .output()
        .map_err(|e| format!("cannot run `strictdoc`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        return Err(format!(
            "`strictdoc export` failed ({}):\n{}",
            output.status,
            detail.trim_end()
        ));
    }
    let file = out.path().join("json").join("index.json");
    let bytes = std::fs::read(&file).map_err(|e| {
        format!(
            "cannot read the output of `strictdoc export` ({}): {e}",
            file.display()
        )
    })?;
    String::from_utf8(bytes)
        .map_err(|_| "the output of `strictdoc export` is not UTF-8".to_string())
}

/// JSON の中の要求の MID を集める。
/// 要求とは、`MID` と文字列の `STATEMENT` を持つ、`REQUIREMENT` 型のノード。
fn requirement_mids(json: &str) -> Result<BTreeSet<String>, String> {
    let root: Value = serde_json::from_str(json)
        .map_err(|e| format!("cannot parse the output of `strictdoc export`: {e}"))?;
    let mut mids = BTreeSet::new();
    let mut stack = vec![&root];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(map) => {
                if let Some(mid) = requirement_mid(map) {
                    mids.insert(mid.to_string());
                }
                stack.extend(map.values());
            }
            Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
    Ok(mids)
}

fn requirement_mid(map: &serde_json::Map<String, Value>) -> Option<&str> {
    if map.get("_NODE_TYPE")?.as_str()? != "REQUIREMENT" {
        return None;
    }
    map.get("STATEMENT")?.as_str()?;
    map.get("MID")?.as_str()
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
        let mids = requirement_mids(JSON).unwrap();
        assert_eq!(mids, BTreeSet::from(["a".to_string()]));
    }
}
