//! `status --json` の出力を組み立てる。形は `spec/Formatting.md` の「status --json の出力」に従う。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::check::{Checked, CheckedFeature, CheckedRequirement, CheckedScenario};
use crate::judge::{
    self, FeatureJudgment, Report, RequirementEntry, ScenarioJudgment, StaleReason, Verification,
};
use crate::model::{
    AuthoredBy, Binding, DisplayId, Keyword, Mode, RequirementStatus, Reviewed, ScenarioReviewed,
    Source, Step, Target, TargetPath, Uid,
};
use crate::review::{self, FeatureCurrent, ScenarioCurrent};
use crate::workspace::{RelPath, StructureError};

#[derive(Serialize)]
struct Output<'a> {
    requirements: Vec<RequirementView<'a>>,
    features: Vec<FeatureView<'a>>,
    scenarios: Vec<ScenarioView<'a>>,
}

#[derive(Serialize)]
struct RequirementView<'a> {
    path: &'a str,
    uid: &'a Uid,
    id: &'a DisplayId,
    status: RequirementStatus,
    origin: &'a str,
    source: Option<&'a Source>,
    statement: &'a str,
    unknowns: &'a [String],
    states: Vec<RequirementState>,
}

#[derive(Serialize)]
struct FeatureView<'a> {
    path: &'a str,
    uid: &'a Uid,
    id: &'a DisplayId,
    title: &'a str,
    authored_by: AuthoredBy,
    description: &'a str,
    satisfies: &'a [Uid],
    procedures: &'a std::collections::BTreeMap<String, Vec<String>>,
    reviewed: Option<&'a Reviewed>,
    current: FeatureCurrent,
    states: Vec<FeatureState<'a>>,
}

#[derive(Serialize)]
struct ScenarioView<'a> {
    path: &'a str,
    uid: &'a Uid,
    id: &'a DisplayId,
    title: &'a str,
    authored_by: AuthoredBy,
    feature: &'a Uid,
    steps: &'a [Step],
    results: &'a [String],
    reviewed: Option<&'a ScenarioReviewed>,
    expanded_steps: Vec<ExpandedStepView<'a>>,
    current: ScenarioCurrent,
    binding: Option<BindingView<'a>>,
    states: Vec<ScenarioState<'a>>,
}

#[derive(Serialize)]
struct ExpandedStepView<'a> {
    text: &'a str,
    procedure: Option<&'a str>,
}

#[derive(Serialize)]
struct BindingView<'a> {
    path: String,
    case_uid: &'a Uid,
    mode: &'static str,
    targets: Option<&'a [Target]>,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum RequirementState {
    Unsatisfied,
    AcceptedWithUnknowns,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum FeatureState<'a> {
    Unreviewed,
    Suspect {
        requirement: &'a Uid,
    },
    Dangling {
        requirement: &'a Uid,
    },
    Unguaranteed {
        reason: UnguaranteedReason,
        scenario: Option<&'a Uid>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum UnguaranteedReason {
    NoScenario,
    Undeclared,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum ScenarioState<'a> {
    Unreviewed,
    Suspect,
    BindingStale {
        path: &'a TargetPath,
        keyword: &'a Keyword,
        reason: StaleReasonName,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum StaleReasonName {
    NotRegularFile,
    KeywordNotFound,
    FingerprintDiffers,
}

impl From<StaleReason> for StaleReasonName {
    fn from(reason: StaleReason) -> Self {
        match reason {
            StaleReason::NotRegularFile => StaleReasonName::NotRegularFile,
            StaleReason::KeywordNotFound => StaleReasonName::KeywordNotFound,
            StaleReason::FingerprintDiffers => StaleReasonName::FingerprintDiffers,
        }
    }
}

#[derive(Serialize)]
struct Errors<'a> {
    errors: Vec<ErrorView<'a>>,
}

#[derive(Serialize)]
struct ErrorView<'a> {
    path: &'a str,
    message: &'a str,
}

pub fn render_errors(errors: &[StructureError]) -> String {
    let mut errors: Vec<_> = errors
        .iter()
        .map(|e| ErrorView {
            path: e.path.as_str(),
            message: &e.message,
        })
        .collect();
    errors.sort_by_key(|e| e.path);
    serde_json::to_string(&Errors { errors }).expect("the errors are always serializable")
}

pub fn render(checked: &Checked, report: &Report) -> String {
    let requirement_judgments: BTreeMap<_, _> =
        report.requirements.iter().map(|j| (&j.uid, j)).collect();
    let feature_judgments: BTreeMap<_, _> = report.features.iter().map(|j| (&j.uid, j)).collect();
    let scenario_judgments: BTreeMap<_, _> = report.scenarios.iter().map(|j| (&j.uid, j)).collect();
    let mut requirements: Vec<_> = checked
        .requirements
        .iter()
        .map(|r| requirement_view(r, requirement_judgments[&r.requirement.uid]))
        .collect();
    requirements.sort_by_key(|v| v.path);
    let mut features: Vec<_> = checked
        .features
        .iter()
        .map(|f| feature_view(checked, f, feature_judgments[&f.feature.uid]))
        .collect();
    features.sort_by_key(|v| v.path);
    let mut scenarios: Vec<_> = checked
        .features
        .iter()
        .flat_map(|f| {
            let judgments = &scenario_judgments;
            f.scenarios
                .iter()
                .map(move |s| scenario_view(f, s, judgments[&s.scenario.uid]))
        })
        .collect();
    scenarios.sort_by_key(|v| v.path);
    serde_json::to_string(&Output {
        requirements,
        features,
        scenarios,
    })
    .expect("the output is always serializable")
}

fn requirement_view<'a>(cr: &'a CheckedRequirement, j: &RequirementEntry) -> RequirementView<'a> {
    let r = &cr.requirement;
    RequirementView {
        path: cr.path.as_str(),
        uid: &r.uid,
        id: &r.id,
        status: r.status,
        origin: &r.origin,
        source: match &r.body {
            crate::model::Body::Source(s) => Some(s),
            crate::model::Body::Statement(_) => None,
        },
        statement: &cr.statement,
        unknowns: &r.unknowns,
        states: requirement_states(j),
    }
}

fn feature_view<'a>(
    ck: &Checked,
    cf: &'a CheckedFeature,
    j: &'a FeatureJudgment,
) -> FeatureView<'a> {
    let f = &cf.feature;
    FeatureView {
        path: cf.path.as_str(),
        uid: &f.uid,
        id: &f.id,
        title: &f.title,
        authored_by: f.authored_by,
        description: &f.description,
        satisfies: f.satisfies.as_slice(),
        procedures: &f.procedures,
        reviewed: f.reviewed.as_ref(),
        current: review::feature_current(ck, cf),
        states: feature_states(j),
    }
}

fn scenario_view<'a>(
    cf: &'a CheckedFeature,
    cs: &'a CheckedScenario,
    j: &'a ScenarioJudgment,
) -> ScenarioView<'a> {
    let s = &cs.scenario;
    ScenarioView {
        path: cs.path.as_str(),
        uid: &s.uid,
        id: &s.id,
        title: &s.title,
        authored_by: s.authored_by,
        feature: &cf.feature.uid,
        steps: &s.steps,
        results: &s.results,
        reviewed: s.reviewed.as_ref(),
        expanded_steps: cs
            .steps
            .as_slice()
            .iter()
            .map(|step| ExpandedStepView {
                text: &step.text,
                procedure: step.procedure.as_deref(),
            })
            .collect(),
        current: review::scenario_current(cf, cs),
        binding: cs.binding.as_ref().map(binding_view),
        states: scenario_states(j),
    }
}

fn binding_view(b: &Binding) -> BindingView<'_> {
    let (mode, targets) = match &b.mode {
        Mode::Manual => ("manual", None),
        Mode::Automated(targets) => ("automated", Some(targets.as_slice())),
    };
    BindingView {
        path: RelPath::binding(&b.case_uid).to_string(),
        case_uid: &b.case_uid,
        mode,
        targets,
    }
}

fn requirement_states(j: &RequirementEntry) -> Vec<RequirementState> {
    let mut states = Vec::new();
    if j.unsatisfied {
        states.push(RequirementState::Unsatisfied);
    }
    if j.accepted_with_unknowns {
        states.push(RequirementState::AcceptedWithUnknowns);
    }
    states
}

fn sorted(uids: &[Uid]) -> Vec<&Uid> {
    let mut uids: Vec<&Uid> = uids.iter().collect();
    uids.sort();
    uids
}

fn feature_states(j: &FeatureJudgment) -> Vec<FeatureState<'_>> {
    let mut states = Vec::new();
    if j.unreviewed {
        states.push(FeatureState::Unreviewed);
    }
    for requirement in sorted(&j.suspect_requirements) {
        states.push(FeatureState::Suspect { requirement });
    }
    for requirement in sorted(&j.dangling_requirements) {
        states.push(FeatureState::Dangling { requirement });
    }
    match &j.unguaranteed {
        None => {}
        Some(judge::Unguaranteed::NoScenario) => states.push(FeatureState::Unguaranteed {
            reason: UnguaranteedReason::NoScenario,
            scenario: None,
        }),
        Some(judge::Unguaranteed::Undeclared(uids)) => {
            for scenario in sorted(uids) {
                states.push(FeatureState::Unguaranteed {
                    reason: UnguaranteedReason::Undeclared,
                    scenario: Some(scenario),
                });
            }
        }
    }
    states
}

fn scenario_states(j: &ScenarioJudgment) -> Vec<ScenarioState<'_>> {
    let mut states = Vec::new();
    if j.unreviewed {
        states.push(ScenarioState::Unreviewed);
    }
    if j.suspect {
        states.push(ScenarioState::Suspect);
    }
    if let Verification::Automated { stale } = &j.verification {
        states.extend(stale.iter().map(|t| ScenarioState::BindingStale {
            path: &t.path,
            keyword: &t.keyword,
            reason: t.reason.into(),
        }));
    }
    states
}
