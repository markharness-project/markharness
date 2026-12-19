use std::collections::{BTreeMap, BTreeSet};

use crate::check::{Checked, CheckedFeature, CheckedScenario};
use crate::fingerprint;
use crate::git::Observed;
use crate::model::{
    DisplayId, Keyword, Mode, RequirementStatus, ReviewedBinding, Target, TargetPath, Uid,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Unreviewed,
    Suspect,
    Dangling,
    Unsatisfied,
    Unguaranteed,
    BindingStale,
}

pub type Observations = BTreeMap<TargetPath, Observed>;

pub fn automated_targets(ck: &Checked) -> BTreeSet<&TargetPath> {
    ck.features
        .iter()
        .flat_map(|f| &f.scenarios)
        .filter_map(|s| match s.binding.as_ref().map(|b| &b.mode) {
            Some(Mode::Automated(targets)) => Some(targets.as_slice()),
            _ => None,
        })
        .flatten()
        .map(|t| &t.path)
        .collect()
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
    pub unguaranteed: Option<Unguaranteed>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unguaranteed {
    NoScenario,
    Undeclared(Vec<Uid>),
}

impl FeatureJudgment {
    pub fn has(&self, state: State) -> bool {
        match state {
            State::Unreviewed => self.unreviewed,
            State::Suspect => !self.suspect_requirements.is_empty(),
            State::Dangling => !self.dangling_requirements.is_empty(),
            State::Unguaranteed => self.unguaranteed.is_some(),
            State::Unsatisfied | State::BindingStale => false,
        }
    }
}

/// Scenario が unreviewed である理由。
#[derive(Debug, PartialEq, Eq)]
pub enum UnreviewedReason {
    /// 確認記録が無い。この理由だけを持つ。
    NotReviewed,
    CaseRevision,
    Feature,
    AuthoredBy,
    /// Binding の有無、または `mode` が、確認時と違う。
    Verification {
        reviewed: Kind,
        now: Kind,
    },
    /// 検証先の `path` と `keyword` の組の集合が、確認時と違う。並び順は問わない。
    Targets,
    /// 確認時と今で、検証先の内容(fingerprint)が違う。
    Content(TargetPath),
}

/// Binding の有無と `mode`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    None,
    Manual,
    Automated,
}

impl Kind {
    fn of<T>(mode: Option<&Mode<T>>) -> Kind {
        match mode {
            None => Kind::None,
            Some(Mode::Manual) => Kind::Manual,
            Some(Mode::Automated(_)) => Kind::Automated,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::None => "none",
            Kind::Manual => "manual",
            Kind::Automated => "automated",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScenarioJudgment {
    pub uid: Uid,
    pub id: DisplayId,
    pub feature: DisplayId,
    /// 空なら unreviewed ではない。
    pub unreviewed: Vec<UnreviewedReason>,
    pub suspect: bool,
    pub verification: Verification,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verification {
    Undeclared,
    Manual,
    Automated { stale: Vec<StaleTarget> },
}

#[derive(Debug, PartialEq, Eq)]
pub struct StaleTarget {
    pub path: TargetPath,
    pub keyword: Keyword,
    pub reason: StaleReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaleReason {
    NotRegularFile,
    KeywordNotFound,
    FingerprintDiffers,
}

impl std::fmt::Display for StaleReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StaleReason::NotRegularFile => "not a regular file",
            StaleReason::KeywordNotFound => "keyword not found",
            StaleReason::FingerprintDiffers => "fingerprint differs",
        })
    }
}

impl Verification {
    pub fn stale(&self) -> &[StaleTarget] {
        match self {
            Verification::Automated { stale } => stale,
            Verification::Undeclared | Verification::Manual => &[],
        }
    }
}

impl ScenarioJudgment {
    pub fn has_state(&self) -> bool {
        !self.unreviewed.is_empty() || self.suspect || self.has(State::BindingStale)
    }

    pub fn has(&self, state: State) -> bool {
        match state {
            State::Unreviewed => !self.unreviewed.is_empty(),
            State::Suspect => self.suspect,
            State::BindingStale => !self.verification.stale().is_empty(),
            State::Dangling | State::Unsatisfied | State::Unguaranteed => false,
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
        for state in [
            State::Unreviewed,
            State::Suspect,
            State::Dangling,
            State::Unguaranteed,
            State::BindingStale,
        ] {
            if self.features.iter().any(|f| f.has(state))
                || self.scenarios.iter().any(|s| s.has(state))
            {
                out.insert(state);
            }
        }
        out
    }
}

pub fn judge(ck: &Checked, observations: Option<&Observations>) -> Report {
    let satisfied: BTreeSet<&Uid> = ck
        .features
        .iter()
        .flat_map(|f| f.feature.satisfies.as_slice())
        .collect();
    let requirements = ck
        .requirements
        .iter()
        .map(|r| &r.requirement)
        .map(|r| RequirementEntry {
            uid: r.uid.clone(),
            id: r.id.clone(),
            unsatisfied: r.status == RequirementStatus::Accepted && !satisfied.contains(&r.uid),
            accepted_with_unknowns: r.status == RequirementStatus::Accepted
                && !r.unknowns.is_empty(),
        })
        .collect();
    let features = ck.features.iter().map(|f| judge_feature(ck, f)).collect();
    let scenarios = ck
        .features
        .iter()
        .flat_map(|f| {
            f.scenarios
                .iter()
                .map(move |s| judge_scenario(f, s, observations))
        })
        .collect();
    Report {
        requirements,
        features,
        scenarios,
    }
}

fn judge_scenario(
    cf: &CheckedFeature,
    cs: &CheckedScenario,
    observations: Option<&Observations>,
) -> ScenarioJudgment {
    let (feature, scenario) = (&cf.feature, &cs.scenario);
    let unreviewed = match &scenario.reviewed {
        None => vec![UnreviewedReason::NotReviewed],
        Some(r) => {
            let mut reasons = Vec::new();
            if fingerprint::case_revision(&cs.steps, &scenario.results) != r.case_revision {
                reasons.push(UnreviewedReason::CaseRevision);
            }
            if r.feature_uid != feature.uid {
                reasons.push(UnreviewedReason::Feature);
            }
            if r.authored_by != scenario.authored_by {
                reasons.push(UnreviewedReason::AuthoredBy);
            }
            reasons.extend(binding_reasons(
                r.binding.as_ref(),
                cs.binding.as_ref().map(|b| &b.mode),
                observations,
            ));
            reasons
        }
    };
    let suspect = scenario
        .reviewed
        .as_ref()
        .is_some_and(|r| r.feature_description != fingerprint::of_text(&feature.description));
    ScenarioJudgment {
        uid: scenario.uid.clone(),
        id: scenario.id.clone(),
        feature: feature.id.clone(),
        unreviewed,
        suspect,
        verification: match cs.binding.as_ref().map(|b| &b.mode) {
            None => Verification::Undeclared,
            Some(Mode::Manual) => Verification::Manual,
            Some(Mode::Automated(targets)) => Verification::Automated {
                stale: observations.map_or_else(Vec::new, |observed| {
                    targets
                        .as_slice()
                        .iter()
                        .filter_map(|t| stale_target(t, observed.get(&t.path)?))
                        .collect()
                }),
            },
        },
    }
}

/// 確認時の Binding の写しと、今の Binding・検証先の内容を比べる。
fn binding_reasons(
    reviewed: Option<&ReviewedBinding>,
    now: Option<&Mode<Target>>,
    observations: Option<&Observations>,
) -> Vec<UnreviewedReason> {
    let reviewed = reviewed.map(|b| &b.mode);
    let (reviewed_kind, now_kind) = (Kind::of(reviewed), Kind::of(now));
    if reviewed_kind != now_kind {
        return vec![UnreviewedReason::Verification {
            reviewed: reviewed_kind,
            now: now_kind,
        }];
    }
    let (Some(Mode::Automated(then)), Some(Mode::Automated(now))) = (reviewed, now) else {
        return Vec::new();
    };
    let mut reasons: Vec<UnreviewedReason> = Vec::new();
    let declared_then: BTreeSet<_> = then
        .as_slice()
        .iter()
        .map(|t| (&t.path, &t.keyword))
        .collect();
    let declared_now: BTreeSet<_> = now
        .as_slice()
        .iter()
        .map(|t| (&t.path, &t.keyword))
        .collect();
    if declared_then != declared_now {
        reasons.push(UnreviewedReason::Targets);
    }
    let Some(observations) = observations else {
        return reasons;
    };
    for t in now.as_slice() {
        let recorded = then
            .as_slice()
            .iter()
            .find(|r| r.path == t.path && r.keyword == t.keyword);
        let (Some(recorded), Some(Observed::Stored(bytes))) = (recorded, observations.get(&t.path))
        else {
            continue;
        };
        let reason = UnreviewedReason::Content(t.path.clone());
        if fingerprint::of_stored(bytes) != recorded.fingerprint && !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    reasons
}

fn stale_target(target: &Target, observed: &Observed) -> Option<StaleTarget> {
    let reason = match observed {
        Observed::NotRegularFile(_) => StaleReason::NotRegularFile,
        Observed::Stored(bytes) if !target.keyword.found_in(bytes) => StaleReason::KeywordNotFound,
        Observed::Stored(bytes) if fingerprint::of_stored(bytes) != target.fingerprint => {
            StaleReason::FingerprintDiffers
        }
        Observed::Stored(_) => return None,
    };
    Some(StaleTarget {
        path: target.path.clone(),
        keyword: target.keyword.clone(),
        reason,
    })
}

fn judge_feature(ck: &Checked, cf: &CheckedFeature) -> FeatureJudgment {
    let f = &cf.feature;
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
        let Some(requirement) = ck.requirement(uid) else {
            dangling.push(uid.clone());
            continue;
        };
        if requirement.requirement.status == RequirementStatus::Rejected {
            dangling.push(uid.clone());
        }
        if let Some(then) = reviewed.and_then(|r| r.requirements.get(uid))
            && fingerprint::of_text(&requirement.statement) != *then
        {
            suspect.push(uid.clone());
        }
    }
    let undeclared: Vec<Uid> = cf
        .scenarios
        .iter()
        .filter(|s| s.binding.is_none())
        .map(|s| s.scenario.uid.clone())
        .collect();
    let unguaranteed = if cf.scenarios.is_empty() {
        Some(Unguaranteed::NoScenario)
    } else if undeclared.is_empty() {
        None
    } else {
        Some(Unguaranteed::Undeclared(undeclared))
    };
    FeatureJudgment {
        uid: f.uid.clone(),
        id: f.id.clone(),
        satisfies: satisfies.to_vec(),
        unreviewed,
        suspect_requirements: suspect,
        dangling_requirements: dangling,
        unguaranteed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::check;
    use crate::expand::ExpandedSteps;
    use crate::model::{Feature, PlacedScenario, Requirement, Scenario};
    use crate::workspace::{RelPath, Workspace};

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
            ..Default::default()
        }
    }

    fn judged(ws: Workspace) -> Report {
        let checked = check(std::path::Path::new("."), ws).expect("the workspace is valid");
        judge(&checked, None)
    }

    fn review_states(requirements: Vec<Requirement>, feature: Feature) -> BTreeSet<State> {
        let mut present = judged(ws(requirements, vec![feature])).present();
        present.remove(&State::Unguaranteed);
        present
    }

    #[test]
    fn rejected_requirement_makes_the_pair_dangling_and_not_unsatisfied() {
        let r = judged(ws(vec![req("rejected", "")], vec![feat(U1)]));
        assert!(r.present().contains(&State::Dangling));
        assert!(!r.present().contains(&State::Unsatisfied));
        assert_eq!(
            r.features[0].dangling_requirements,
            vec![Uid::try_from(U1.to_string()).unwrap()]
        );
    }

    #[test]
    fn missing_requirement_makes_the_pair_dangling() {
        let r = judged(ws(vec![], vec![feat(U1)]));
        assert!(r.present().contains(&State::Dangling));
    }

    #[test]
    fn only_accepted_requirements_can_be_unsatisfied_or_have_unknowns() {
        let unknowns = "unknowns: [u]
";
        let r = judged(ws(vec![req("accepted", unknowns)], vec![]));
        assert!(r.requirements[0].unsatisfied && r.requirements[0].accepted_with_unknowns);
        let r = judged(ws(vec![req("proposed", unknowns)], vec![]));
        assert!(r.present().is_empty() && !r.requirements[0].accepted_with_unknowns);
    }

    #[test]
    fn a_feature_without_a_review_is_unreviewed_and_not_suspect() {
        let s = review_states(vec![req("accepted", "")], feat(U1));
        assert_eq!(s, BTreeSet::from([State::Unreviewed]));
    }

    #[test]
    fn a_feature_matching_its_review_has_no_state() {
        let f = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "s")]));
        assert!(review_states(vec![req("accepted", "")], f).is_empty());
    }

    #[test]
    fn a_changed_statement_makes_the_feature_suspect_only() {
        let f = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "old")]));
        let s = review_states(vec![req("accepted", "")], f);
        assert_eq!(s, BTreeSet::from([State::Suspect]));
    }

    #[test]
    fn the_statement_is_compared_after_normalizing_line_breaks_only() {
        let reviewed_crlf = reviewed("human", "d", &[(U1, "a\r\nb")]);
        let same = feat_reviewed(U1, "human", "d", &reviewed_crlf);
        let r = req_with(U1, "req-a", "accepted", r#""a\nb""#, "");
        assert!(review_states(vec![r], same).is_empty());
        let spaced = feat_reviewed(U1, "human", "d", &reviewed("human", "d", &[(U1, "A  B")]));
        let r = req_with(U1, "req-a", "accepted", "A B", "");
        assert_eq!(
            review_states(vec![r], spaced),
            BTreeSet::from([State::Suspect])
        );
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
            let s = review_states(two.clone(), f);
            assert!(s.contains(&State::Unreviewed), "{s:?}");
        }
    }

    #[test]
    fn a_suspect_feature_stays_suspect_when_it_is_also_unreviewed() {
        let f = feat_reviewed(U1, "ai", "d", &reviewed("human", "d", &[(U1, "old")]));
        let s = review_states(vec![req("accepted", "")], f);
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
        assert!(review_states(vec![r], f).is_empty());
    }

    const U4: &str = "01J8DDDDDDDDDDDDDDDDDDDDDD";
    const U5: &str = "01J8EEEEEEEEEEEEEEEEEEEEEE";

    fn feat_with_procedure(uid: &str, description: &str, prep: &str) -> Feature {
        serde_yaml_ng::from_str(&format!(
            "uid: {uid}\nid: feat-a\ntitle: t\nauthored_by: human\n\
             description: {description}\nsatisfies: [{U1}]\nprocedures:\n  prep: [{prep}]\n"
        ))
        .unwrap()
    }

    fn scenario(steps: &str, authored_by: &str, reviewed: Option<ScenarioReview>) -> Scenario {
        let reviewed = reviewed.map_or(String::new(), |r| {
            let revision =
                fingerprint::case_revision(&ExpandedSteps::from_texts(r.steps), &["r".to_string()]);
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

    fn review_of_scenario() -> ScenarioReview<'static> {
        ScenarioReview {
            steps: &["p1", "do"],
            feature_uid: U2,
            description: "d",
            authored_by: "human",
        }
    }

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
        judged(w)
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
            .map(|s| (s.id.as_str(), !s.unreviewed.is_empty()))
            .collect();
        assert_eq!(unreviewed, vec![("sc-a", true), ("sc-b", false)]);
    }

    fn stale_reason(
        path_state: Observed,
        keyword: &str,
        fingerprint_of: &[u8],
    ) -> Option<StaleReason> {
        let target = Target {
            path: TargetPath::try_from("t.txt".to_string()).unwrap(),
            keyword: Keyword::try_from(keyword.to_string()).unwrap(),
            fingerprint: fingerprint::of_stored(fingerprint_of),
        };
        stale_target(&target, &path_state).map(|t| t.reason)
    }

    #[test]
    fn a_target_has_one_reason_in_the_order_file_keyword_fingerprint() {
        let gone = Observed::NotRegularFile(crate::git::Why::Missing);
        assert_eq!(
            stale_reason(gone, "kw", b"kw"),
            Some(StaleReason::NotRegularFile)
        );
        let other = Observed::Stored(b"other".to_vec());
        assert_eq!(
            stale_reason(other, "kw", b"kw"),
            Some(StaleReason::KeywordNotFound)
        );
        let changed = Observed::Stored(b"kw!".to_vec());
        assert_eq!(
            stale_reason(changed, "kw", b"kw"),
            Some(StaleReason::FingerprintDiffers)
        );
        assert_eq!(
            stale_reason(Observed::Stored(b"kw".to_vec()), "kw", b"kw"),
            None
        );
    }

    fn reviewed_binding(targets: &[(&str, &str, &[u8])]) -> ReviewedBinding {
        let targets: String = targets
            .iter()
            .map(|(path, keyword, stored)| {
                format!(
                    "- path: {path}\n  keyword: {keyword}\n  fingerprint: {}\n",
                    fingerprint::of_stored(stored)
                )
            })
            .collect();
        serde_yaml_ng::from_str(&format!("mode: automated\ntargets:\n{targets}")).unwrap()
    }

    fn declared(targets: &[(&str, &str)]) -> Mode<Target> {
        let targets: String = targets
            .iter()
            .map(|(path, keyword)| {
                format!(
                    "- path: {path}\n  keyword: {keyword}\n  fingerprint: {}\n",
                    "0".repeat(64)
                )
            })
            .collect();
        let binding: crate::model::Binding = serde_yaml_ng::from_str(&format!(
            "case_uid: {U4}\nmode: automated\ntargets:\n{targets}"
        ))
        .unwrap();
        binding.mode
    }

    fn observations(files: Vec<(&str, Observed)>) -> Observations {
        files
            .into_iter()
            .map(|(path, o)| (TargetPath::try_from(path.to_string()).unwrap(), o))
            .collect()
    }

    fn content(path: &str) -> UnreviewedReason {
        UnreviewedReason::Content(TargetPath::try_from(path.to_string()).unwrap())
    }

    fn stored(bytes: &[u8]) -> Observed {
        Observed::Stored(bytes.to_vec())
    }

    #[test]
    fn a_content_reason_is_given_per_changed_target_in_the_declared_order() {
        let then = reviewed_binding(&[
            ("a.txt", "k", b"old a"),
            ("b.txt", "k", b"b"),
            ("c.txt", "k", b"old c"),
        ]);
        let now = declared(&[("c.txt", "k"), ("b.txt", "k"), ("a.txt", "k")]);
        let seen = observations(vec![
            ("a.txt", stored(b"a")),
            ("b.txt", stored(b"b")),
            ("c.txt", stored(b"c")),
        ]);
        assert_eq!(
            binding_reasons(Some(&then), Some(&now), Some(&seen)),
            vec![content("c.txt"), content("a.txt")]
        );
    }

    #[test]
    fn a_target_that_is_not_a_regular_file_has_no_content_reason() {
        let then = reviewed_binding(&[("a.txt", "k", b"a")]);
        let now = declared(&[("a.txt", "k")]);
        let gone = observations(vec![(
            "a.txt",
            Observed::NotRegularFile(crate::git::Why::Missing),
        )]);
        assert_eq!(
            binding_reasons(Some(&then), Some(&now), Some(&gone)),
            vec![]
        );
    }

    #[test]
    fn the_content_is_compared_even_when_the_keyword_is_gone() {
        let then = reviewed_binding(&[("a.txt", "k", b"a k")]);
        let now = declared(&[("a.txt", "k")]);
        let seen = observations(vec![("a.txt", stored(b"a"))]);
        assert_eq!(
            binding_reasons(Some(&then), Some(&now), Some(&seen)),
            vec![content("a.txt")]
        );
    }

    #[test]
    fn the_content_is_not_compared_without_observations() {
        let then = reviewed_binding(&[("a.txt", "k", b"old")]);
        let now = declared(&[("a.txt", "k")]);
        assert_eq!(binding_reasons(Some(&then), Some(&now), None), vec![]);
    }

    #[test]
    fn the_reasons_of_a_scenario_follow_a_fixed_order() {
        let s = scenario("[{use: prep}, other]", "ai", Some(review_of_scenario()));
        let moved = feat_with_procedure(U3, "d", "p1");
        let report = scenario_report(moved, vec![s]);
        assert_eq!(
            report.scenarios[0].unreviewed,
            vec![
                UnreviewedReason::CaseRevision,
                UnreviewedReason::Feature,
                UnreviewedReason::AuthoredBy
            ]
        );
    }

    #[test]
    fn a_scenario_without_a_review_has_only_that_reason() {
        let report = scenario_report(feature_d(), vec![scenario("[do]", "ai", None)]);
        assert_eq!(
            report.scenarios[0].unreviewed,
            vec![UnreviewedReason::NotReviewed]
        );
    }

    fn reviewed_manual() -> ReviewedBinding {
        serde_yaml_ng::from_str("mode: manual").unwrap()
    }

    #[test]
    fn a_change_of_the_binding_kind_is_the_only_reason() {
        let then = reviewed_binding(&[("a.txt", "k", b"a")]);
        let now = declared(&[("a.txt", "k")]);
        let manual = Mode::Manual;
        let verification = |reviewed, now| vec![UnreviewedReason::Verification { reviewed, now }];
        assert_eq!(
            binding_reasons(Some(&then), Some(&manual), None),
            verification(Kind::Automated, Kind::Manual)
        );
        assert_eq!(
            binding_reasons(Some(&reviewed_manual()), Some(&now), None),
            verification(Kind::Manual, Kind::Automated)
        );
        assert_eq!(
            binding_reasons(None, Some(&now), None),
            verification(Kind::None, Kind::Automated)
        );
        assert_eq!(
            binding_reasons(Some(&then), None, None),
            verification(Kind::Automated, Kind::None)
        );
        assert_eq!(
            binding_reasons(Some(&reviewed_manual()), Some(&manual), None),
            vec![]
        );
        assert_eq!(binding_reasons(None, None, None), vec![]);
    }

    #[test]
    fn only_the_order_of_the_targets_changing_is_not_a_reason() {
        let then = reviewed_binding(&[("a.txt", "k", b"a"), ("b.txt", "k", b"b")]);
        let now = declared(&[("b.txt", "k"), ("a.txt", "k")]);
        let seen = observations(vec![("a.txt", stored(b"a")), ("b.txt", stored(b"b"))]);
        assert_eq!(
            binding_reasons(Some(&then), Some(&now), Some(&seen)),
            vec![]
        );
    }

    #[test]
    fn a_changed_set_of_pairs_is_a_reason_and_the_shared_pairs_are_still_compared() {
        let then = reviewed_binding(&[("a.txt", "k", b"old"), ("b.txt", "k", b"b")]);
        let seen = observations(vec![("a.txt", stored(b"a")), ("b.txt", stored(b"b"))]);
        let other_keyword = declared(&[("a.txt", "k"), ("b.txt", "k2")]);
        assert_eq!(
            binding_reasons(Some(&then), Some(&other_keyword), Some(&seen)),
            vec![UnreviewedReason::Targets, content("a.txt")]
        );
    }
}
