//! `status --json` の出力を組み立てる。形は `spec/Formatting.md` の「status --json の出力」に従う。

use serde::Serialize;

use crate::check::{Checked, CheckedFeature, CheckedRequirement, CheckedScenario};
use crate::judge::Report;
use crate::model::{
    AuthoredBy, DisplayId, RequirementStatus, Reviewed, ScenarioReviewed, Source, Step, Uid,
};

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
    states: Vec<()>,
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
    states: Vec<()>,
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
    states: Vec<()>,
}

pub fn render(checked: &Checked, _report: &Report) -> String {
    let mut requirements: Vec<_> = checked.requirements.iter().map(requirement_view).collect();
    requirements.sort_by_key(|v| v.path);
    let mut features: Vec<_> = checked.features.iter().map(feature_view).collect();
    features.sort_by_key(|v| v.path);
    let mut scenarios: Vec<_> = checked
        .features
        .iter()
        .flat_map(|f| f.scenarios.iter().map(move |s| scenario_view(f, s)))
        .collect();
    scenarios.sort_by_key(|v| v.path);
    serde_json::to_string(&Output {
        requirements,
        features,
        scenarios,
    })
    .expect("the output is always serializable")
}

fn requirement_view(cr: &CheckedRequirement) -> RequirementView<'_> {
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
        states: Vec::new(),
    }
}

fn feature_view(cf: &CheckedFeature) -> FeatureView<'_> {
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
        states: Vec::new(),
    }
}

fn scenario_view<'a>(cf: &'a CheckedFeature, cs: &'a CheckedScenario) -> ScenarioView<'a> {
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
        states: Vec::new(),
    }
}
