use std::path::Path;
use std::process::Command;

use crate::fingerprint;
use crate::judge::{Report, State};
use crate::model::{Reviewed, Uid};
use crate::plan::{Op, Plan};
use crate::workspace::Workspace;

pub struct Reviewing {
    pub plan: Plan,
    pub reviewed: Vec<String>,
    pub skipped: Vec<String>,
}

pub fn selected(report: &Report, all_unreviewed: bool, all_suspect: bool) -> Vec<Uid> {
    [
        (all_unreviewed, State::Unreviewed),
        (all_suspect, State::Suspect),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .flat_map(|(_, state)| {
        report
            .features
            .iter()
            .filter(move |f| f.has(state))
            .map(|f| f.uid.clone())
    })
    .collect()
}

/// `given` は利用者が指定した UID で、確認できないものが1件でもあればエラーにする。
/// `selected` は `--all-*` が選んだ UID で、確認できないものは飛ばす。
pub fn plan(
    root: &Path,
    ws: &Workspace,
    given: &[Uid],
    selected: &[Uid],
    reviewer: &str,
) -> Result<Reviewing, String> {
    let mut reviewing = Reviewing {
        plan: Plan { ops: Vec::new() },
        reviewed: Vec::new(),
        skipped: Vec::new(),
    };
    let mut seen: Vec<&Uid> = Vec::new();
    for uid in given {
        if !seen.contains(&uid) {
            seen.push(uid);
            record(root, ws, uid, reviewer, &mut reviewing)?;
        }
    }
    for uid in selected {
        if !seen.contains(&uid) {
            seen.push(uid);
            if let Err(reason) = record(root, ws, uid, reviewer, &mut reviewing) {
                reviewing.skipped.push(format!("skipped {uid}: {reason}"));
            }
        }
    }
    Ok(reviewing)
}

fn record(
    root: &Path,
    ws: &Workspace,
    uid: &Uid,
    reviewer: &str,
    reviewing: &mut Reviewing,
) -> Result<(), String> {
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
    reviewing.plan.ops.push(Op::WriteFile {
        path: path.under(root),
        content: serde_yaml_ng::to_string(&reviewed).expect("a feature is always serializable"),
    });
    reviewing
        .reviewed
        .push(format!("reviewed {} ({})", feature.id, feature.uid));
    Ok(())
}

pub fn reviewer_name(root: &Path, by: Option<&str>) -> Result<String, String> {
    if let Some(by) = by {
        return if by.trim().is_empty() {
            Err("`--by` is empty or blank; give the reviewer's name".to_string())
        } else {
            Ok(by.to_string())
        };
    }
    let output = Command::new("git")
        .args(["config", "user.name"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cannot run `git`: {e}"))?;
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() && !name.is_empty() {
        Ok(name)
    } else {
        Err("git `user.name` is not set; pass `--by <name>` or set it".to_string())
    }
}
