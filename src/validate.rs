use std::collections::BTreeMap;

use crate::model::Uid;
use crate::workspace::{RelPath, StructureError, Workspace};

pub fn validate(ws: &Workspace) -> Vec<StructureError> {
    let mut errors = ids_not_matching_path(ws);
    errors.extend(duplicate_uids(ws));
    errors.extend(duplicate_paths(ws));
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
    requirements
        .chain(features)
        .filter(|(path, _, expected)| *path != expected)
        .map(|(path, id, expected)| StructureError {
            path: path.clone(),
            message: format!("display ID {id:?} does not match the file name; expected {expected}"),
        })
        .collect()
}

/// 読み込んだ状態では起こらない。`apply` が作る反映後の状態で、表示IDが重なる場合を拒否する。
fn duplicate_paths(ws: &Workspace) -> Vec<StructureError> {
    let mut seen: BTreeMap<&RelPath, usize> = BTreeMap::new();
    for (path, _) in &ws.requirements {
        *seen.entry(path).or_default() += 1;
    }
    for (path, _) in &ws.features {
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
        };
        let errors = validate(&ws);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].path, RelPath::requirement("req-b"));
    }
}
