use std::collections::BTreeMap;

use crate::init::MANAGED_DIR;
use crate::model::Uid;
use crate::workspace::{StructureError, Workspace};

pub fn validate(ws: &Workspace) -> Vec<StructureError> {
    let mut errors = id_mismatches(ws);
    errors.extend(duplicate_uids(ws));
    errors
}

fn id_mismatches(ws: &Workspace) -> Vec<StructureError> {
    let requirements = ws.requirements.iter().map(|(path, r)| {
        (
            path,
            r.id.as_str(),
            format!("{MANAGED_DIR}/requirements/{}.yml", r.id.as_str()),
        )
    });
    let features = ws.features.iter().map(|(path, f)| {
        (
            path,
            f.id.as_str(),
            format!("{MANAGED_DIR}/features/{}/feature.yml", f.id.as_str()),
        )
    });
    requirements
        .chain(features)
        .filter(|(path, _, expected)| *path != expected)
        .map(|(path, id, expected)| StructureError {
            path: path.clone(),
            message: format!("display ID {id:?} does not match the file name; expected {expected}"),
        })
        .collect()
}

fn duplicate_uids(ws: &Workspace) -> Vec<StructureError> {
    let mut seen: BTreeMap<&Uid, Vec<&String>> = BTreeMap::new();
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
