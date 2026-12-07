use std::path::Path;
use std::process::Command;

use crate::fingerprint;
use crate::model::{Reviewed, Uid};
use crate::plan::{Op, Plan};
use crate::workspace::Workspace;

pub struct Reviewing {
    pub plan: Plan,
    pub report: Vec<String>,
}

/// 指定した Feature に、現在の内容の確認記録を書く計画を作る。
/// 1件でも確認できなければ、何も書かない。
pub fn plan(
    root: &Path,
    ws: &Workspace,
    uids: &[Uid],
    reviewer: &str,
) -> Result<Reviewing, String> {
    let mut ops = Vec::new();
    let mut report = Vec::new();
    for uid in uids {
        let Some((path, feature)) = ws.features.iter().find(|(_, f)| f.uid == *uid) else {
            return Err(format!("{uid} is not the UID of a feature"));
        };
        let mut requirements = std::collections::BTreeMap::new();
        for req_uid in feature.satisfies.as_slice() {
            let statement = ws
                .requirements
                .iter()
                .find(|(_, r)| r.uid == *req_uid)
                .and_then(|(_, r)| ws.statement_of(r))
                .ok_or_else(|| {
                    format!(
                        "cannot review {}: the requirement {req_uid} it satisfies does not exist",
                        feature.id
                    )
                })?;
            requirements.insert(req_uid.clone(), fingerprint::of_text(statement));
        }
        let mut reviewed = feature.clone();
        reviewed.reviewed = Some(Reviewed {
            by: reviewer.to_string(),
            description: fingerprint::of_text(&feature.description),
            requirements,
            authored_by: feature.authored_by,
        });
        ops.push(Op::WriteFile {
            path: path.under(root),
            content: serde_yaml_ng::to_string(&reviewed).expect("a feature is always serializable"),
        });
        report.push(format!("reviewed {} ({})", feature.id, feature.uid));
    }
    Ok(Reviewing {
        plan: Plan { ops },
        report,
    })
}

/// 確認者。git の `user.name`。
pub fn reviewer_name(root: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .args(["config", "user.name"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cannot run `git`: {e}"))?;
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() && !name.is_empty() {
        Ok(name)
    } else {
        Err("git `user.name` is not set; it is recorded as the reviewer".to_string())
    }
}
