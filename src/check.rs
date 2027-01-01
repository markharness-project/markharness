use std::collections::BTreeMap;
use std::path::Path;

use crate::expand::{self, ExpandError, ExpandedSteps};
use crate::model::{Binding, Body, DisplayId, Feature, Requirement, Scenario, Uid};
use crate::strictdoc::{self, StrictdocError, StrictdocRequirement};
use crate::validate;
use crate::workspace::{RelPath, StructureError, Workspace};

#[derive(Debug)]
pub struct Checked {
    pub requirements: Vec<CheckedRequirement>,
    pub features: Vec<CheckedFeature>,
}

#[derive(Debug)]
pub struct CheckedRequirement {
    pub path: RelPath,
    pub requirement: Requirement,
    pub title: Option<String>,
    pub statement: String,
}

#[derive(Debug)]
pub struct CheckedFeature {
    pub path: RelPath,
    pub feature: Feature,
    pub scenarios: Vec<CheckedScenario>,
}

#[derive(Debug)]
pub struct CheckedScenario {
    pub path: RelPath,
    pub scenario: Scenario,
    pub steps: ExpandedSteps,
    pub binding: Option<Binding>,
}

impl Checked {
    pub fn requirement(&self, uid: &Uid) -> Option<&CheckedRequirement> {
        self.requirements.iter().find(|r| r.requirement.uid == *uid)
    }

    pub fn feature(&self, uid: &Uid) -> Option<&CheckedFeature> {
        self.features.iter().find(|f| f.feature.uid == *uid)
    }

    /// 対象の Scenario の Binding を置き換える。
    pub fn set_binding(&mut self, binding: Binding) {
        let scenarios = self.features.iter_mut().flat_map(|f| &mut f.scenarios);
        for s in scenarios.filter(|s| s.scenario.uid == binding.case_uid) {
            s.binding = Some(binding.clone());
        }
    }

    pub fn scenario(&self, uid: &Uid) -> Option<(&CheckedFeature, &CheckedScenario)> {
        self.features.iter().find_map(|f| {
            f.scenarios
                .iter()
                .find(|s| s.scenario.uid == *uid)
                .map(|s| (f, s))
        })
    }
}

#[derive(Debug)]
pub enum CheckError {
    Structure(Vec<StructureError>),
    Strictdoc(StrictdocError),
}

pub fn check(root: &Path, mut ws: Workspace) -> Result<Checked, CheckError> {
    let mut errors = std::mem::take(&mut ws.errors);
    errors.extend(validate::validate(&ws));
    let has_source = ws
        .requirements
        .iter()
        .any(|(_, r)| matches!(r.body, Body::Source(_)));
    let by_mid = if has_source {
        strictdoc::requirements_by_mid(root).map_err(CheckError::Strictdoc)?
    } else {
        BTreeMap::new()
    };
    let checked = assemble(ws, &by_mid, &mut errors);
    if errors.is_empty() {
        Ok(checked)
    } else {
        Err(CheckError::Structure(errors))
    }
}

fn assemble(
    ws: Workspace,
    by_mid: &BTreeMap<String, StrictdocRequirement>,
    errors: &mut Vec<StructureError>,
) -> Checked {
    let mut requirements = Vec::new();
    for (path, requirement) in ws.requirements {
        let (title, statement) = match &requirement.body {
            Body::Statement { title, statement } => (Some(title.clone()), statement.clone()),
            Body::Source(s) => match by_mid.get(&s.mid) {
                Some(found) => (found.title.clone(), found.statement.clone()),
                None => {
                    errors.push(StructureError {
                        message: format!(
                            "MID {:?} is not found in the StrictDoc requirements",
                            s.mid
                        ),
                        path,
                    });
                    continue;
                }
            },
        };
        requirements.push(CheckedRequirement {
            path,
            requirement,
            title,
            statement,
        });
    }

    let mut placed: BTreeMap<RelPath, Vec<(RelPath, Scenario)>> = BTreeMap::new();
    for (path, p) in ws.scenarios {
        placed
            .entry(RelPath::feature(p.feature.as_str()))
            .or_default()
            .push((path, p.scenario));
    }
    let mut features = Vec::new();
    for (path, feature) in ws.features {
        let mut scenarios = Vec::new();
        for (scenario_path, scenario) in placed.remove(&path).unwrap_or_default() {
            match expand::steps(&scenario, &feature.procedures) {
                Ok(steps) => {
                    let binding = ws
                        .bindings
                        .iter()
                        .find(|(_, b)| b.case_uid == scenario.uid)
                        .map(|(_, b)| b.clone());
                    scenarios.push(CheckedScenario {
                        path: scenario_path,
                        scenario,
                        steps,
                        binding,
                    });
                }
                Err(problems) => errors.extend(problems.into_iter().map(|p| StructureError {
                    path: scenario_path.clone(),
                    message: describe(&p, &feature.id),
                })),
            }
        }
        features.push(CheckedFeature {
            path,
            feature,
            scenarios,
        });
    }
    for (path, _) in placed.into_values().flatten() {
        errors.push(StructureError {
            path,
            message: "the scenario is not under a readable feature".to_string(),
        });
    }

    Checked {
        requirements,
        features,
    }
}

fn describe(problem: &ExpandError, feature: &DisplayId) -> String {
    match problem {
        ExpandError::EmptyName => "a `use:` in `steps` has an empty name".to_string(),
        ExpandError::UnknownProcedure(name) => {
            format!("`use: {name}` does not match a procedure of feature {feature}")
        }
    }
}
