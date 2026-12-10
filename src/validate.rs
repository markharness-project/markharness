use std::collections::BTreeMap;

use crate::model::{Step, Uid};
use crate::workspace::{RelPath, StructureError, Workspace};

pub fn validate(ws: &Workspace) -> Vec<StructureError> {
    let mut errors = ids_not_matching_path(ws);
    errors.extend(duplicate_uids(ws));
    errors.extend(display_ids_used_twice(ws));
    errors.extend(scenario_shapes(ws));
    errors
}

fn ids_not_matching_path(ws: &Workspace) -> Vec<StructureError> {
    let requirements = ws
        .requirements
        .iter()
        .map(|(path, r)| (path, r.id.as_str(), RelPath::requirement(r.id.as_str())));
    let features = ws
        .features
        .iter()
        .map(|(path, f)| (path, f.id.as_str(), RelPath::feature(f.id.as_str())));
    let scenarios = ws.scenarios.iter().map(|(path, s)| {
        (
            path,
            s.scenario.id.as_str(),
            RelPath::scenario(s.feature.as_str(), s.scenario.id.as_str()),
        )
    });
    requirements
        .chain(features)
        .chain(scenarios)
        .filter(|(path, _, expected)| *path != expected)
        .map(|(path, id, expected)| StructureError {
            path: path.clone(),
            message: format!("display ID {id:?} does not match the file name; expected {expected}"),
        })
        .collect()
}

fn display_ids_used_twice(ws: &Workspace) -> Vec<StructureError> {
    let mut seen: BTreeMap<&RelPath, usize> = BTreeMap::new();
    for (path, _) in &ws.requirements {
        *seen.entry(path).or_default() += 1;
    }
    for (path, _) in &ws.features {
        *seen.entry(path).or_default() += 1;
    }
    for (path, _) in &ws.scenarios {
        *seen.entry(path).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(path, _)| StructureError {
            path: path.clone(),
            message: "the display ID is used by more than one element".to_string(),
        })
        .collect()
}

fn duplicate_uids(ws: &Workspace) -> Vec<StructureError> {
    let mut seen: BTreeMap<&Uid, Vec<&RelPath>> = BTreeMap::new();
    for (path, r) in &ws.requirements {
        seen.entry(&r.uid).or_default().push(path);
    }
    for (path, f) in &ws.features {
        seen.entry(&f.uid).or_default().push(path);
    }
    for (path, s) in &ws.scenarios {
        seen.entry(&s.scenario.uid).or_default().push(path);
    }
    seen.into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .flat_map(|(uid, paths)| {
            let all = paths
                .iter()
                .map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            paths.into_iter().map(move |path| StructureError {
                path: path.clone(),
                message: format!("UID {uid} is duplicated ({all})"),
            })
        })
        .collect()
}

fn scenario_shapes(ws: &Workspace) -> Vec<StructureError> {
    let mut errors = Vec::new();
    for (path, placed) in &ws.scenarios {
        let scenario = &placed.scenario;
        let procedures = ws
            .features
            .iter()
            .find(|(_, f)| f.id == placed.feature)
            .map(|(_, f)| &f.procedures);
        let mut problems = Vec::new();
        if scenario.steps.is_empty() {
            problems.push("`steps` must contain at least one item".to_string());
        }
        if scenario.results.is_empty() {
            problems.push("`results` must contain at least one item".to_string());
        }
        for step in &scenario.steps {
            match step {
                Step::Text(text) if text.trim().is_empty() => {
                    problems.push("`steps` contains an empty item".to_string());
                }
                Step::Text(_) => {}
                Step::Use(u) => match u.procedure.as_deref().map(str::trim) {
                    None | Some("") => {
                        problems.push("a `use:` in `steps` has an empty name".to_string());
                    }
                    Some(name) => {
                        if !procedures.is_some_and(|p| p.contains_key(name)) {
                            problems.push(format!(
                                "`use: {name}` does not match a procedure of feature {}",
                                placed.feature
                            ));
                        }
                    }
                },
            }
        }
        if scenario.results.iter().any(|r| r.trim().is_empty()) {
            problems.push("`results` contains an empty item".to_string());
        }
        errors.extend(problems.into_iter().map(|message| StructureError {
            path: path.clone(),
            message,
        }));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Requirement;

    fn req(uid: &str) -> Requirement {
        serde_yaml_ng::from_str(&format!(
            "uid: {uid}
id: req-a
status: accepted
origin: o
statement: s
"
        ))
        .unwrap()
    }

    #[test]
    fn the_same_display_id_in_two_files_is_a_structure_error() {
        let ws = Workspace {
            requirements: vec![
                (
                    RelPath::requirement("req-a"),
                    req("01J8AAAAAAAAAAAAAAAAAAAAAA"),
                ),
                (
                    RelPath::requirement("req-b"),
                    req("01J8BBBBBBBBBBBBBBBBBBBBBB"),
                ),
            ],
            features: Vec::new(),
            errors: Vec::new(),
            ..Default::default()
        };
        let errors = validate(&ws);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].path, RelPath::requirement("req-b"));
    }
}
