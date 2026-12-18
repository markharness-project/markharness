use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde::Serialize;

use crate::check::{Checked, CheckedFeature, CheckedScenario};
use crate::fingerprint;
use crate::judge::{Report, State};
use crate::model::{AuthoredBy, Reviewed, ScenarioReviewed, Uid};
use crate::plan::{Op, Plan};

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
        let features = report
            .features
            .iter()
            .filter(move |f| f.has(state))
            .map(|f| f.uid.clone());
        let scenarios = report
            .scenarios
            .iter()
            .filter(move |s| s.has(state))
            .map(|s| s.uid.clone());
        features.chain(scenarios)
    })
    .collect()
}

pub enum Request {
    Named(Uid),
    Swept(Uid),
}

pub fn plan(
    root: &Path,
    ck: &Checked,
    requests: &[Request],
    reviewer: &str,
) -> Result<Reviewing, String> {
    let mut reviewing = Reviewing {
        plan: Plan { ops: Vec::new() },
        reviewed: Vec::new(),
        skipped: Vec::new(),
    };
    let mut seen: Vec<&Uid> = Vec::new();
    for request in requests {
        let uid = match request {
            Request::Named(uid) | Request::Swept(uid) => uid,
        };
        if seen.contains(&uid) {
            continue;
        }
        seen.push(uid);
        let recorded = record(root, ck, uid, reviewer, &mut reviewing);
        match (request, recorded) {
            (_, Ok(())) => {}
            (Request::Named(_), Err(reason)) => return Err(reason),
            (Request::Swept(_), Err(reason)) => {
                reviewing.skipped.push(format!("skipped {uid}: {reason}"));
            }
        }
    }
    Ok(reviewing)
}

fn record(
    root: &Path,
    ck: &Checked,
    uid: &Uid,
    reviewer: &str,
    reviewing: &mut Reviewing,
) -> Result<(), String> {
    if let Some(cf) = ck.feature(uid) {
        return record_feature(root, ck, cf, reviewer, reviewing);
    }
    if let Some((cf, cs)) = ck.scenario(uid) {
        record_scenario(root, cf, cs, reviewer, reviewing);
        return Ok(());
    }
    Err(format!("{uid} is not the UID of a feature or a scenario"))
}

/// 現在の値から作る、Feature の `reviewed`(`by` を除く)。存在しない要求の値は `None`。
#[derive(Serialize)]
pub struct FeatureCurrent {
    pub description: String,
    pub requirements: BTreeMap<Uid, Option<String>>,
    pub authored_by: AuthoredBy,
}

pub fn feature_current(ck: &Checked, cf: &CheckedFeature) -> FeatureCurrent {
    let feature = &cf.feature;
    FeatureCurrent {
        description: fingerprint::of_text(&feature.description),
        requirements: feature
            .satisfies
            .as_slice()
            .iter()
            .map(|uid| {
                let fingerprint = ck
                    .requirement(uid)
                    .map(|r| fingerprint::of_text(&r.statement));
                (uid.clone(), fingerprint)
            })
            .collect(),
        authored_by: feature.authored_by,
    }
}

/// 現在の値から作る、Scenario の `reviewed`(`by` を除く)。
#[derive(Serialize)]
pub struct ScenarioCurrent {
    pub case_revision: String,
    pub feature_uid: Uid,
    pub feature_description: String,
    pub authored_by: AuthoredBy,
}

pub fn scenario_current(cf: &CheckedFeature, cs: &CheckedScenario) -> ScenarioCurrent {
    ScenarioCurrent {
        case_revision: fingerprint::case_revision(&cs.steps, &cs.scenario.results),
        feature_uid: cf.feature.uid.clone(),
        feature_description: fingerprint::of_text(&cf.feature.description),
        authored_by: cs.scenario.authored_by,
    }
}

fn record_feature(
    root: &Path,
    ck: &Checked,
    cf: &CheckedFeature,
    reviewer: &str,
    reviewing: &mut Reviewing,
) -> Result<(), String> {
    let feature = &cf.feature;
    let current = feature_current(ck, cf);
    let mut requirements = BTreeMap::new();
    for req_uid in feature.satisfies.as_slice() {
        let fingerprint = current.requirements[req_uid].clone().ok_or_else(|| {
            format!(
                "cannot review {}: the requirement {req_uid} it satisfies does not exist",
                feature.id
            )
        })?;
        requirements.insert(req_uid.clone(), fingerprint);
    }
    let mut reviewed = feature.clone();
    reviewed.reviewed = Some(Reviewed {
        by: reviewer.to_string(),
        description: current.description,
        requirements,
        authored_by: current.authored_by,
    });
    reviewing.plan.ops.push(Op::WriteFile {
        path: cf.path.under(root),
        content: serde_yaml_ng::to_string(&reviewed).expect("a feature is always serializable"),
    });
    reviewing
        .reviewed
        .push(format!("reviewed {} ({})", feature.id, feature.uid));
    Ok(())
}

fn record_scenario(
    root: &Path,
    cf: &CheckedFeature,
    cs: &CheckedScenario,
    reviewer: &str,
    reviewing: &mut Reviewing,
) {
    let scenario = &cs.scenario;
    let current = scenario_current(cf, cs);
    let mut reviewed = scenario.clone();
    reviewed.reviewed = Some(ScenarioReviewed {
        by: reviewer.to_string(),
        case_revision: current.case_revision,
        feature_uid: current.feature_uid,
        feature_description: current.feature_description,
        authored_by: current.authored_by,
    });
    reviewing.plan.ops.push(Op::WriteFile {
        path: cs.path.under(root),
        content: serde_yaml_ng::to_string(&reviewed).expect("a scenario is always serializable"),
    });
    reviewing
        .reviewed
        .push(format!("reviewed {} ({})", scenario.id, scenario.uid));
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
