use std::collections::{BTreeMap, BTreeSet};

use crate::model::{DisplayId, RequirementStatus, Uid};
use crate::workspace::Workspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Dangling,
    Unsatisfied,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RequirementEntry {
    pub id: DisplayId,
    pub unsatisfied: bool,
    pub accepted_with_unknowns: bool,
    pub dangling_features: Vec<DisplayId>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub requirements: Vec<RequirementEntry>,
    pub missing: BTreeMap<Uid, Vec<DisplayId>>,
}

impl Report {
    pub fn present(&self) -> BTreeSet<State> {
        let mut out = BTreeSet::new();
        if self.requirements.iter().any(|r| r.unsatisfied) {
            out.insert(State::Unsatisfied);
        }
        if !self.missing.is_empty()
            || self
                .requirements
                .iter()
                .any(|r| !r.dangling_features.is_empty())
        {
            out.insert(State::Dangling);
        }
        out
    }
}

pub fn judge(ws: &Workspace) -> Report {
    let mut requirements: Vec<RequirementEntry> = ws
        .requirements
        .iter()
        .map(|(_, r)| RequirementEntry {
            id: r.id.clone(),
            unsatisfied: false,
            accepted_with_unknowns: r.status == RequirementStatus::Accepted
                && !r.unknowns.is_empty(),
            dangling_features: Vec::new(),
        })
        .collect();
    let index: BTreeMap<&Uid, usize> = ws
        .requirements
        .iter()
        .enumerate()
        .map(|(i, (_, r))| (&r.uid, i))
        .collect();
    let mut satisfied = vec![false; requirements.len()];
    let mut missing: BTreeMap<Uid, Vec<DisplayId>> = BTreeMap::new();

    for (_, f) in &ws.features {
        for uid in f.satisfies.as_slice() {
            match index.get(uid) {
                None => missing.entry(uid.clone()).or_default().push(f.id.clone()),
                Some(&i) => {
                    satisfied[i] = true;
                    if ws.requirements[i].1.status == RequirementStatus::Rejected {
                        requirements[i].dangling_features.push(f.id.clone());
                    }
                }
            }
        }
    }
    for (i, (_, r)) in ws.requirements.iter().enumerate() {
        requirements[i].unsatisfied = r.status == RequirementStatus::Accepted && !satisfied[i];
    }
    Report {
        requirements,
        missing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Feature, Requirement};
    use crate::workspace::RelPath;

    const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";
    const U2: &str = "01J8BBBBBBBBBBBBBBBBBBBBBB";

    fn req(status: &str, unknowns: &str) -> Requirement {
        serde_yaml_ng::from_str(&format!(
            "uid: {U1}\nid: req-a\nstatus: {status}\norigin: o\nstatement: s\n{unknowns}"
        ))
        .unwrap()
    }

    fn feat(satisfies: &str) -> Feature {
        serde_yaml_ng::from_str(&format!(
            "uid: {U2}\nid: feat-a\ntitle: t\nauthored_by: human\ndescription: d\n\
             satisfies: [{satisfies}]\n"
        ))
        .unwrap()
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

    #[test]
    fn rejected_requirement_makes_the_pair_dangling_and_not_unsatisfied() {
        let r = judge(&ws(vec![req("rejected", "")], vec![feat(U1)]));
        assert_eq!(r.present(), BTreeSet::from([State::Dangling]));
        assert_eq!(r.requirements[0].dangling_features.len(), 1);
    }

    #[test]
    fn missing_requirement_is_grouped_by_uid() {
        let r = judge(&ws(vec![], vec![feat(U1)]));
        assert_eq!(r.present(), BTreeSet::from([State::Dangling]));
        assert_eq!(r.missing.len(), 1);
    }

    #[test]
    fn only_accepted_requirements_can_be_unsatisfied_or_have_unknowns() {
        let unknowns = "unknowns: [u]\n";
        let r = judge(&ws(vec![req("accepted", unknowns)], vec![]));
        assert!(r.requirements[0].unsatisfied && r.requirements[0].accepted_with_unknowns);
        let r = judge(&ws(vec![req("proposed", unknowns)], vec![]));
        assert!(r.present().is_empty() && !r.requirements[0].accepted_with_unknowns);
    }
}
