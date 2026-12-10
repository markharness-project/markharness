use std::collections::BTreeSet;

use crate::model::{DisplayId, Feature, PlacedScenario, RequirementStatus, Uid};
use crate::workspace::Workspace;
use crate::{expand, fingerprint};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Unreviewed,
    Suspect,
    Dangling,
    Unsatisfied,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RequirementEntry {
    pub uid: Uid,
    pub id: DisplayId,
    pub unsatisfied: bool,
    pub accepted_with_unknowns: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FeatureJudgment {
    pub uid: Uid,
    pub id: DisplayId,
    pub satisfies: Vec<Uid>,
    pub unreviewed: bool,
    pub suspect_requirements: Vec<Uid>,
    pub dangling_requirements: Vec<Uid>,
}

impl FeatureJudgment {
    pub fn has(&self, state: State) -> bool {
        match state {
            State::Unreviewed => self.unreviewed,
            State::Suspect => !self.suspect_requirements.is_empty(),
            State::Dangling => !self.dangling_requirements.is_empty(),
            State::Unsatisfied => false,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScenarioJudgment {
    pub uid: Uid,
    pub id: DisplayId,
    pub feature: DisplayId,
    pub unreviewed: bool,
    pub suspect: bool,
}

impl ScenarioJudgment {
    pub fn has(&self, state: State) -> bool {
        match state {
            State::Unreviewed => self.unreviewed,
            State::Suspect => self.suspect,
            State::Dangling | State::Unsatisfied => false,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub requirements: Vec<RequirementEntry>,
    pub features: Vec<FeatureJudgment>,
    pub scenarios: Vec<ScenarioJudgment>,
}

impl Report {
    pub fn present(&self) -> BTreeSet<State> {
        let mut out = BTreeSet::new();
        if self.requirements.iter().any(|r| r.unsatisfied) {
            out.insert(State::Unsatisfied);
        }
        for state in [State::Unreviewed, State::Suspect, State::Dangling] {
            if self.features.iter().any(|f| f.has(state))
                || self.scenarios.iter().any(|s| s.has(state))
            {
                out.insert(state);
            }
        }
        out
    }
}

pub fn judge(ws: &Workspace) -> Report {
    let satisfied: BTreeSet<&Uid> = ws
        .features
        .iter()
        .flat_map(|(_, f)| f.satisfies.as_slice())
        .collect();
    let requirements = ws
        .requirements
        .iter()
        .map(|(_, r)| RequirementEntry {
            uid: r.uid.clone(),
            id: r.id.clone(),
            unsatisfied: r.status == RequirementStatus::Accepted && !satisfied.contains(&r.uid),
            accepted_with_unknowns: r.status == RequirementStatus::Accepted
                && !r.unknowns.is_empty(),
        })
        .collect();
    let features = ws
        .features
        .iter()
        .map(|(_, f)| judge_feature(ws, f))
        .collect();
    let scenarios = ws
        .scenarios
        .iter()
        .filter_map(|(_, placed)| {
            // 所属 Feature が無いのは構造エラーで、status はその前に止まる。
            let (_, feature) = ws.features.iter().find(|(_, f)| f.id == placed.feature)?;
            Some(judge_scenario(placed, feature))
        })
        .collect();
    Report {
        requirements,
        features,
        scenarios,
    }
}

fn judge_scenario(placed: &PlacedScenario, feature: &Feature) -> ScenarioJudgment {
    let scenario = &placed.scenario;
    let unreviewed = match &scenario.reviewed {
        None => true,
        Some(r) => {
            // 展開できない `use:` は構造エラーで、通常はここへ来ない。来たら確認済みとはみなさない。
            let current = expand::steps(scenario, &feature.procedures)
                .map(|steps| fingerprint::case_revision(&steps, &scenario.results));
            current.as_deref() != Some(r.case_revision.as_str())
                || r.feature_uid != feature.uid
                || r.authored_by != scenario.authored_by
        }
    };
    let suspect = scenario
        .reviewed
        .as_ref()
        .is_some_and(|r| r.feature_description != fingerprint::of_text(&feature.description));
    ScenarioJudgment {
        uid: scenario.uid.clone(),
        id: scenario.id.clone(),
        feature: placed.feature.clone(),
        unreviewed,
        suspect,
    }
}

fn judge_feature(ws: &Workspace, f: &Feature) -> FeatureJudgment {
    let reviewed = f.reviewed.as_ref();
    let satisfies = f.satisfies.as_slice();
    let unreviewed = match reviewed {
        None => true,
        Some(r) => {
            r.description != fingerprint::of_text(&f.description)
                || r.authored_by != f.authored_by
                || r.requirements.keys().collect::<BTreeSet<_>>()
                    != satisfies.iter().collect::<BTreeSet<_>>()
        }
    };
    let mut suspect = Vec::new();
    let mut dangling = Vec::new();
    for uid in satisfies {
        let requirement = ws
            .requirements
            .iter()
            .map(|(_, r)| r)
            .find(|r| r.uid == *uid);
        let Some(requirement) = requirement else {
            dangling.push(uid.clone());
            continue;
        };
        if requirement.status == RequirementStatus::Rejected {
            dangling.push(uid.clone());
        }
        let now = ws.statement_of(requirement).map(fingerprint::of_text);
        let then = reviewed.and_then(|r| r.requirements.get(uid));
        if let (Some(now), Some(then)) = (now, then)
            && now != *then
        {
            suspect.push(uid.clone());
        }
    }
    FeatureJudgment {
        uid: f.uid.clone(),
        id: f.id.clone(),
        satisfies: satisfies.to_vec(),
        unreviewed,
        suspect_requirements: suspect,
        dangling_requirements: dangling,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Requirement, Scenario};
    use crate::workspace::RelPath;

    const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";
    const U2: &str = "01J8BBBBBBBBBBBBBBBBBBBBBB";
    const U3: &str = "01J8CCCCCCCCCCCCCCCCCCCCCC";

    fn req_with(uid: &str, id: &str, status: &str, statement: &str, unknowns: &str) -> Requirement {
        serde_yaml_ng::from_str(&format!(
            "uid: {uid}\nid: {id}\nstatus: {status}\norigin: o\nstatement: {statement}\n{unknowns}"
        ))
        .unwrap()
    }

    fn req(status: &str, unknowns: &str) -> Requirement {
        req_with(U1, "req-a", status, "s", unknowns)
    }

    fn feat_reviewed(
        satisfies: &str,
        authored_by: &str,
        description: &str,
        reviewed: &str,
    ) -> Feature {
        serde_yaml_ng::from_str(&format!(
            "uid: {U2}\nid: feat-a\ntitle: t\nauthored_by: {authored_by}\n\
             description: {description}\nsatisfies: [{satisfies}]\n{reviewed}"
        ))
        .unwrap()
    }

    fn feat(satisfies: &str) -> Feature {
        feat_reviewed(satisfies, "human", "d", "")
    }

    fn reviewed(authored_by: &str, description: &str, requirements: &[(&str, &str)]) -> String {
        let reqs: String = requirements
            .iter()
            .map(|(uid, statement)| format!("    {uid}: {}\n", fingerprint::of_text(statement)))
            .collect();
        format!(
            "reviewed:\n  by: a\n  description: {}\n  requirements:\n{reqs}  authored_by: {authored_by}\n",
            fingerprint::of_text(description)
        )
    }

    fn ws(requirements: Vec<Requirement>, features: Vec<Feature>) -> Workspace {
        Workspace {
            requirements: requirements
                .into_iter()
                .map(|r| (RelPath::requirement(r.id.as_str()), r))
                .collect(),
            features: features
                .into_iter()
                .map(|f| (RelPath::feature(f.id.as_str()), f))
                .collect(),
            errors: Vec::new(),
            ..Default::default()
        }
    }

    fn states(requirements: Vec<Requirement>, feature: Feature) -> BTreeSet<State> {
        judge(&ws(requirements, vec![feature])).present()
    }

    #[test]
    fn rejected_requirement_makes_the_pair_dangling_and_not_unsatisfied() {
        let r = judge(&ws(vec![req("rejected", "")], vec![feat(U1)]));
        assert!(r.present().contains(&State::Dangling));
        assert!(!r.present().contains(&State::Unsatisfied));
        assert_eq!(
            r.features[0].dangling_requirements,
            vec![Uid::try_from(U1.to_string()).unwrap()]
        );
    }

    #[test]
    fn missing_requirement_makes_the_pair_dangling() {
        let r = judge(&ws(vec![], vec![feat(U1)]));
        assert!(r.present().contains(&State::Dangling));
    }

    #[test]
    fn only_accepted_requirements_can_be_unsatisfied_or_have_unknowns() {
        let unknowns = "unknowns: [u]
";
        let r = judge(&ws(vec![req("accepted", unknowns)], vec![]));
        assert!(r.requirements[0].unsatisfied && r.requirements[0].accepted_with_unknowns);
        let r = judge(&ws(vec![req("proposed", unknowns)], vec![]));
        assert!(r.present().is_empty() && !r.requirements[0].accepted_with_unknowns);
    }

    #[test]
    fn a_feature_without_a_review_is_unreviewed_and_not_suspect() {
        let s = states(vec![req("accepted", "")], feat(U1));
        assert_eq!(s, BTreeSet::from([State::Unreviewed]));
    }

    #[test]
    fn a_feature_matching_its_review_has_no_state() {
        let f = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "s")]));
        assert!(states(vec![req("accepted", "")], f).is_empty());
    }

    #[test]
    fn a_changed_statement_makes_the_feature_suspect_only() {
        let f = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "old")]));
        let s = states(vec![req("accepted", "")], f);
        assert_eq!(s, BTreeSet::from([State::Suspect]));
    }

    #[test]
    fn the_statement_is_compared_after_normalizing_line_breaks_only() {
        let reviewed_crlf = reviewed("human", "d", &[(U1, "a\r\nb")]);
        let same = feat_reviewed(U1, "human", "d", &reviewed_crlf);
        let r = req_with(U1, "req-a", "accepted", r#""a\nb""#, "");
        assert!(states(vec![r], same).is_empty());
        let spaced = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "A  B")]));
        let r = req_with(U1, "req-a", "accepted", "A B", "");
        assert_eq!(states(vec![r], spaced), BTreeSet::from([State::Suspect]));
    }

    #[test]
    fn a_changed_description_authored_by_or_satisfies_makes_the_feature_unreviewed() {
        let two = vec![
            req_with(U1, "req-a", "accepted", "s", ""),
            req_with(U3, "req-b", "accepted", "s", ""),
        ];
        let review = reviewed("human", "d", &[(U1, "s")]);
        let cases = [
            feat_reviewed(U1, "human", "changed", &review),
            feat_reviewed(U1, "ai", "d", &review),
            feat_reviewed(&format!("{U1}, {U3}"), "human", "d", &review),
            feat_reviewed(U3, "human", "d", &review),
        ];
        for f in cases {
            let s = states(two.clone(), f);
            assert!(s.contains(&State::Unreviewed), "{s:?}");
        }
    }

    #[test]
    fn a_suspect_feature_stays_suspect_when_it_is_also_unreviewed() {
        let f = feat_reviewed(U1, "ai", "d", &reviewed("human", "d", &[(U1, "old")]));
        let s = states(vec![req("accepted", "")], f);
        assert_eq!(s, BTreeSet::from([State::Unreviewed, State::Suspect]));
    }

    #[test]
    fn display_id_title_status_origin_and_unknowns_do_not_matter() {
        let f = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "s")]));
        let r = req_with(
            U1,
            "renamed",
            "proposed",
            "s",
            "unknowns: [x]
",
        );
        assert!(states(vec![r], f).is_empty());
    }

    const U4: &str = "01J8DDDDDDDDDDDDDDDDDDDDDD";
    const U5: &str = "01J8EEEEEEEEEEEEEEEEEEEEEE";

    /// 説明が `d`、共通手順 `p`(`prep`)を持つ Feature。
    fn feat_with_procedure(uid: &str, description: &str, prep: &str) -> Feature {
        serde_yaml_ng::from_str(&format!(
            "uid: {uid}\nid: feat-a\ntitle: t\nauthored_by: human\n\
             description: {description}\nsatisfies: [{U1}]\nprocedures:\n  prep: [{prep}]\n"
        ))
        .unwrap()
    }

    fn scenario(steps: &str, authored_by: &str, reviewed: Option<ScenarioReview>) -> Scenario {
        let reviewed = reviewed.map_or(String::new(), |r| {
            let revision = fingerprint::case_revision(
                &r.steps.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                &["r".to_string()],
            );
            format!(
                "reviewed:\n  by: a\n  case_revision: {revision}\n  feature_uid: {}\n  \
                 feature_description: {}\n  authored_by: {}\n",
                r.feature_uid,
                fingerprint::of_text(r.description),
                r.authored_by
            )
        });
        serde_yaml_ng::from_str(&format!(
            "uid: {U4}\nid: sc-a\ntitle: t\nauthored_by: {authored_by}\nsteps: {steps}\n\
             results: [r]\n{reviewed}"
        ))
        .unwrap()
    }

    struct ScenarioReview<'a> {
        steps: &'a [&'a str],
        feature_uid: &'a str,
        description: &'a str,
        authored_by: &'a str,
    }

    /// `[prep, 操作]` を確認し、Feature(U2、説明 `d`)に置かれた Scenario。
    fn review_of_scenario() -> ScenarioReview<'static> {
        ScenarioReview {
            steps: &["p1", "do"],
            feature_uid: U2,
            description: "d",
            authored_by: "human",
        }
    }

    /// Scenario に出た状態だけ。Feature 自身の状態は含めない。
    fn scenario_states(feature: Feature, scenarios: Vec<Scenario>) -> BTreeSet<State> {
        let report = scenario_report(feature, scenarios);
        [State::Unreviewed, State::Suspect]
            .into_iter()
            .filter(|state| report.scenarios.iter().any(|s| s.has(*state)))
            .collect()
    }

    fn scenario_report(feature: Feature, scenarios: Vec<Scenario>) -> Report {
        let mut w = ws(vec![], vec![feature]);
        w.scenarios = scenarios
            .into_iter()
            .map(|s| {
                let path = RelPath::scenario("feat-a", s.id.as_str());
                let feature = DisplayId::try_from("feat-a".to_string()).unwrap();
                (
                    path,
                    PlacedScenario {
                        feature,
                        scenario: s,
                    },
                )
            })
            .collect();
        judge(&w)
    }

    fn reviewed_scenario() -> Scenario {
        scenario("[{use: prep}, do]", "human", Some(review_of_scenario()))
    }

    fn feature_d() -> Feature {
        feat_with_procedure(U2, "d", "p1")
    }

    #[test]
    fn a_scenario_without_a_review_is_unreviewed_and_not_suspect() {
        let s = scenario("[do]", "human", None);
        assert_eq!(
            scenario_states(feature_d(), vec![s]),
            BTreeSet::from([State::Unreviewed])
        );
    }

    #[test]
    fn a_scenario_matching_its_review_has_no_state() {
        assert!(scenario_states(feature_d(), vec![reviewed_scenario()]).is_empty());
    }

    #[test]
    fn changed_steps_or_results_make_the_scenario_unreviewed_only() {
        let changed_step = scenario("[{use: prep}, other]", "human", Some(review_of_scenario()));
        let mut changed_result = reviewed_scenario();
        changed_result.results = vec!["r2".to_string()];
        for s in [changed_step, changed_result] {
            let states = scenario_states(feature_d(), vec![s]);
            assert_eq!(states, BTreeSet::from([State::Unreviewed]));
        }
    }

    #[test]
    fn a_changed_authored_by_makes_the_scenario_unreviewed() {
        let s = scenario("[{use: prep}, do]", "ai", Some(review_of_scenario()));
        let states = scenario_states(feature_d(), vec![s]);
        assert_eq!(states, BTreeSet::from([State::Unreviewed]));
    }

    #[test]
    fn a_moved_scenario_is_unreviewed_and_suspect_only_when_the_description_differs() {
        let moved_same = feat_with_procedure(U3, "d", "p1");
        let states = scenario_states(moved_same, vec![reviewed_scenario()]);
        assert_eq!(states, BTreeSet::from([State::Unreviewed]));
        let moved_other = feat_with_procedure(U3, "other", "p1");
        let states = scenario_states(moved_other, vec![reviewed_scenario()]);
        assert_eq!(states, BTreeSet::from([State::Unreviewed, State::Suspect]));
    }

    #[test]
    fn a_changed_feature_description_makes_the_scenario_suspect_only() {
        let states = scenario_states(
            feat_with_procedure(U2, "changed", "p1"),
            vec![reviewed_scenario()],
        );
        assert_eq!(states, BTreeSet::from([State::Suspect]));
    }

    #[test]
    fn display_id_and_title_of_a_scenario_do_not_matter() {
        let mut s = reviewed_scenario();
        s.id = DisplayId::try_from("renamed".to_string()).unwrap();
        s.title = "other".to_string();
        assert!(scenario_states(feature_d(), vec![s]).is_empty());
    }

    #[test]
    fn a_changed_procedure_makes_only_the_scenarios_using_it_unreviewed() {
        let plain = {
            let mut s = scenario(
                "[p1, do]",
                "human",
                Some(ScenarioReview {
                    steps: &["p1", "do"],
                    ..review_of_scenario()
                }),
            );
            s.uid = Uid::try_from(U5.to_string()).unwrap();
            s.id = DisplayId::try_from("sc-b".to_string()).unwrap();
            s
        };
        let report = scenario_report(
            feat_with_procedure(U2, "d", "p2"),
            vec![reviewed_scenario(), plain],
        );
        let unreviewed: Vec<_> = report
            .scenarios
            .iter()
            .map(|s| (s.id.as_str(), s.unreviewed))
            .collect();
        assert_eq!(unreviewed, vec![("sc-a", true), ("sc-b", false)]);
    }
}
