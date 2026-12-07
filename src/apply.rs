use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

use crate::model::{
    AuthoredBy, Body, DisplayId, Feature, Requirement, RequirementStatus, Satisfies, Source, Uid,
};
use crate::plan::{Op, Plan};
use crate::validate;
use crate::workspace::{self, RelPath, Workspace};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(default)]
    requirements: Vec<RequirementDecl>,
    #[serde(default)]
    features: Vec<FeatureDecl>,
    #[serde(default)]
    remove: Vec<Uid>,
}

/// キーが書いてあれば、値が null でも `Some` にする。
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequirementDecl {
    uid: Option<Uid>,
    id: Option<DisplayId>,
    status: Option<RequirementStatus>,
    origin: Option<String>,
    statement: Option<String>,
    source: Option<Source>,
    unknowns: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    reviewed: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureDecl {
    uid: Option<Uid>,
    id: Option<DisplayId>,
    title: Option<String>,
    authored_by: Option<AuthoredBy>,
    description: Option<String>,
    satisfies: Option<Vec<String>>,
    procedures: Option<BTreeMap<String, Vec<String>>>,
    #[serde(default, deserialize_with = "present")]
    reviewed: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    scenarios: Option<Value>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApplyError {
    Structure(Vec<String>),
}

#[derive(Debug)]
pub struct Applied {
    pub plan: Plan,
    pub planned: Workspace,
    pub report: Vec<String>,
}

trait Element: Clone {
    const KIND: &'static str;
    const OWNS_DIR: bool;
    fn uid(&self) -> &Uid;
    fn id(&self) -> &DisplayId;
    fn path(&self) -> RelPath;
    fn render(&self) -> String;
}

impl Element for Requirement {
    const KIND: &'static str = "requirement";
    const OWNS_DIR: bool = false;

    fn uid(&self) -> &Uid {
        &self.uid
    }
    fn id(&self) -> &DisplayId {
        &self.id
    }
    fn path(&self) -> RelPath {
        RelPath::requirement(self.id.as_str())
    }
    fn render(&self) -> String {
        render_requirement(self)
    }
}

impl Element for Feature {
    const KIND: &'static str = "feature";
    const OWNS_DIR: bool = true;

    fn uid(&self) -> &Uid {
        &self.uid
    }
    fn id(&self) -> &DisplayId {
        &self.id
    }
    fn path(&self) -> RelPath {
        RelPath::feature(self.id.as_str())
    }
    fn render(&self) -> String {
        serde_yaml_ng::to_string(self).expect("a feature is always serializable")
    }
}

trait Declaration {
    fn uid(&self) -> Option<&Uid>;
}

impl Declaration for RequirementDecl {
    fn uid(&self) -> Option<&Uid> {
        self.uid.as_ref()
    }
}

impl Declaration for FeatureDecl {
    fn uid(&self) -> Option<&Uid> {
        self.uid.as_ref()
    }
}

struct Removed {
    path: RelPath,
    owns_dir: bool,
}

#[derive(Default)]
struct Changes {
    writes: Vec<(RelPath, String)>,
    removed: Vec<Removed>,
    report: Vec<String>,
    errors: Vec<String>,
    seen_uids: BTreeSet<Uid>,
}

pub fn apply(
    root: &Path,
    ws: &Workspace,
    input_bytes: Vec<u8>,
    new_uid: &mut dyn FnMut() -> Uid,
) -> Result<Applied, ApplyError> {
    let text = workspace::decode(input_bytes).map_err(|e| ApplyError::Structure(vec![e]))?;
    let input: Input =
        serde_yaml_ng::from_str(&text).map_err(|e| ApplyError::Structure(vec![e.to_string()]))?;
    reject_forbidden(&input)?;

    let mut requirements = ws.requirements.clone();
    let mut features = ws.features.clone();
    let mut changes = Changes::default();

    for (n, uid) in input.remove.iter().enumerate() {
        if !changes.seen_uids.insert(uid.clone()) {
            changes.errors.push(format!(
                "remove[{n}]: UID {uid} appears more than once in the input"
            ));
        } else if !take(&mut requirements, uid, &mut changes)
            && !take(&mut features, uid, &mut changes)
        {
            changes
                .errors
                .push(format!("remove[{n}]: no element has the UID {uid}"));
        }
    }
    declare(
        "requirements",
        input.requirements,
        &mut requirements,
        &mut changes,
        |old, decl| match old {
            Some(old) => update_requirement(old, decl),
            None => create_requirement(decl, &mut *new_uid),
        },
    );
    declare(
        "features",
        input.features,
        &mut features,
        &mut changes,
        |old, decl| build_feature(old, decl, &requirements, &mut *new_uid),
    );
    if !changes.errors.is_empty() {
        return Err(ApplyError::Structure(changes.errors));
    }

    let after = Workspace {
        requirements,
        features,
        errors: Vec::new(),
        ..Default::default()
    };
    let post = validate::validate(&after);
    if !post.is_empty() {
        return Err(ApplyError::Structure(
            post.iter().map(|e| e.to_string()).collect(),
        ));
    }
    Ok(into_applied(root, after, changes))
}

fn into_applied(root: &Path, after: Workspace, changes: Changes) -> Applied {
    let kept: BTreeSet<RelPath> = after
        .requirements
        .iter()
        .map(|(p, _)| p.clone())
        .chain(after.features.iter().map(|(p, _)| p.clone()))
        .collect();
    let mut report = changes.report;
    let mut ops = Vec::new();
    for (path, content) in changes.writes {
        let file = path.under(root);
        if let Some(dir) = file.parent() {
            ops.push(Op::EnsureDir(dir.to_path_buf()));
        }
        ops.push(Op::WriteFile {
            path: file,
            content,
        });
    }
    let mut dirs = Vec::new();
    for removed in changes.removed.iter().filter(|r| !kept.contains(&r.path)) {
        report.push(format!("removed {}", removed.path));
        let file = removed.path.under(root);
        if removed.owns_dir
            && let Some(dir) = file.parent()
        {
            dirs.push(Op::RemoveDirIfEmpty(dir.to_path_buf()));
        }
        ops.push(Op::Remove(file));
    }
    ops.extend(dirs);
    Applied {
        plan: Plan { ops },
        planned: after,
        report,
    }
}

fn take<E: Element>(entries: &mut Vec<(RelPath, E)>, uid: &Uid, changes: &mut Changes) -> bool {
    let Some(i) = entries.iter().position(|(_, e)| e.uid() == uid) else {
        return false;
    };
    let (path, _) = entries.remove(i);
    changes.removed.push(Removed {
        path,
        owns_dir: E::OWNS_DIR,
    });
    true
}

fn declare<E: Element, D: Declaration>(
    section: &str,
    decls: Vec<D>,
    entries: &mut Vec<(RelPath, E)>,
    changes: &mut Changes,
    mut build: impl FnMut(Option<&E>, D) -> Result<E, String>,
) {
    for (n, decl) in decls.into_iter().enumerate() {
        let label = format!("{section}[{n}]");
        let existing = match decl.uid() {
            Some(uid) => {
                if !changes.seen_uids.insert(uid.clone()) {
                    changes.errors.push(format!(
                        "{label}: UID {uid} appears more than once in the input"
                    ));
                    continue;
                }
                match entries.iter().position(|(_, e)| e.uid() == uid) {
                    Some(i) => Some(i),
                    None => {
                        changes
                            .errors
                            .push(format!("{label}: no {} has the UID {uid}", E::KIND));
                        continue;
                    }
                }
            }
            None => None,
        };
        let element = match build(existing.map(|i| &entries[i].1), decl) {
            Ok(e) => e,
            Err(message) => {
                changes.errors.push(format!("{label}: {message}"));
                continue;
            }
        };
        let path = element.path();
        let verb = if existing.is_some() {
            "updated"
        } else {
            "created"
        };
        changes.report.push(format!(
            "{verb} {} {} ({})",
            E::KIND,
            element.id(),
            element.uid()
        ));
        changes.writes.push((path.clone(), element.render()));
        match existing {
            Some(i) => {
                let (old_path, _) = std::mem::replace(&mut entries[i], (path.clone(), element));
                if old_path != path {
                    changes.removed.push(Removed {
                        path: old_path,
                        owns_dir: E::OWNS_DIR,
                    });
                }
            }
            None => entries.push((path, element)),
        }
    }
}

fn reject_forbidden(input: &Input) -> Result<(), ApplyError> {
    const REVIEWED: &str = "`reviewed` cannot be written; only `review` records it";
    const SCENARIOS: &str = "`scenarios` is not supported in this version";
    let mut errors = Vec::new();
    for (n, d) in input.requirements.iter().enumerate() {
        if d.reviewed.is_some() {
            errors.push(format!("requirements[{n}]: {REVIEWED}"));
        }
    }
    for (n, d) in input.features.iter().enumerate() {
        if d.reviewed.is_some() {
            errors.push(format!("features[{n}]: {REVIEWED}"));
        }
        if d.scenarios.is_some() {
            errors.push(format!("features[{n}]: {SCENARIOS}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApplyError::Structure(errors))
    }
}

fn missing(name: &str, kind: &str) -> String {
    format!("`{name}` is required to create a {kind}")
}

fn create_requirement(
    decl: RequirementDecl,
    new_uid: &mut dyn FnMut() -> Uid,
) -> Result<Requirement, String> {
    let missing = |name: &str| missing(name, "requirement");
    let id = decl.id.ok_or_else(|| missing("id"))?;
    let status = decl.status.ok_or_else(|| missing("status"))?;
    let origin = decl.origin.ok_or_else(|| missing("origin"))?;
    let body = match (decl.statement, decl.source) {
        (Some(s), None) => Body::Statement(s),
        (None, Some(s)) => Body::Source(s),
        (Some(_), Some(_)) => return Err(BOTH_BODIES.into()),
        (None, None) => return Err(missing("statement` or `source")),
    };
    Ok(Requirement {
        uid: new_uid(),
        id,
        status,
        origin,
        body,
        unknowns: decl.unknowns.unwrap_or_default(),
    })
}

const BOTH_BODIES: &str = "`statement` and `source` are mutually exclusive";

fn update_requirement(old: &Requirement, decl: RequirementDecl) -> Result<Requirement, String> {
    let body = match (decl.statement, decl.source) {
        (Some(_), Some(_)) => return Err(BOTH_BODIES.into()),
        (Some(s), None) => Body::Statement(s),
        (None, Some(s)) => Body::Source(s),
        (None, None) => old.body.clone(),
    };
    if std::mem::discriminant(&body) != std::mem::discriminant(&old.body) {
        return Err(
            "cannot switch between `statement` and `source`; remove the requirement and create it again"
                .into(),
        );
    }
    Ok(Requirement {
        uid: old.uid.clone(),
        id: decl.id.unwrap_or_else(|| old.id.clone()),
        status: decl.status.unwrap_or(old.status),
        origin: decl.origin.unwrap_or_else(|| old.origin.clone()),
        body,
        unknowns: decl.unknowns.unwrap_or_else(|| old.unknowns.clone()),
    })
}

fn build_feature(
    old: Option<&Feature>,
    decl: FeatureDecl,
    requirements: &[(RelPath, Requirement)],
    new_uid: &mut dyn FnMut() -> Uid,
) -> Result<Feature, String> {
    let satisfies = decl
        .satisfies
        .map(|refs| resolve_satisfies(refs, requirements))
        .transpose()?;
    match old {
        Some(old) => Ok(Feature {
            uid: old.uid.clone(),
            id: decl.id.unwrap_or_else(|| old.id.clone()),
            title: decl.title.unwrap_or_else(|| old.title.clone()),
            authored_by: decl.authored_by.unwrap_or(old.authored_by),
            description: decl.description.unwrap_or_else(|| old.description.clone()),
            satisfies: satisfies.unwrap_or_else(|| old.satisfies.clone()),
            procedures: decl.procedures.unwrap_or_else(|| old.procedures.clone()),
            reviewed: old.reviewed.clone(),
        }),
        None => {
            let missing = |name: &str| missing(name, "feature");
            Ok(Feature {
                uid: new_uid(),
                id: decl.id.ok_or_else(|| missing("id"))?,
                title: decl.title.ok_or_else(|| missing("title"))?,
                authored_by: decl.authored_by.ok_or_else(|| missing("authored_by"))?,
                description: decl.description.ok_or_else(|| missing("description"))?,
                satisfies: satisfies.ok_or_else(|| missing("satisfies"))?,
                procedures: decl.procedures.unwrap_or_default(),
                reviewed: None,
            })
        }
    }
}

fn resolve_satisfies(
    refs: Vec<String>,
    requirements: &[(RelPath, Requirement)],
) -> Result<Satisfies, String> {
    let uids = refs
        .into_iter()
        .map(|r| match Uid::try_from(r.clone()) {
            Ok(uid) => requirements
                .iter()
                .any(|(_, q)| q.uid == uid)
                .then_some(uid.clone())
                .ok_or_else(|| format!("no requirement has the UID {uid}")),
            Err(_) => {
                let id = DisplayId::try_from(r)?;
                requirements
                    .iter()
                    .find(|(_, q)| q.id == id)
                    .map(|(_, q)| q.uid.clone())
                    .ok_or_else(|| format!("no requirement has the display ID {id}"))
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    Satisfies::try_from(uids)
}

#[derive(Serialize)]
struct RequirementFile<'a> {
    uid: &'a Uid,
    id: &'a DisplayId,
    status: RequirementStatus,
    origin: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    statement: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a Source>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    unknowns: &'a [String],
}

fn render_requirement(r: &Requirement) -> String {
    let (statement, source) = match &r.body {
        Body::Statement(s) => (Some(s.as_str()), None),
        Body::Source(s) => (None, Some(s)),
    };
    serde_yaml_ng::to_string(&RequirementFile {
        uid: &r.uid,
        id: &r.id,
        status: r.status,
        origin: &r.origin,
        statement,
        source,
        unknowns: &r.unknowns,
    })
    .expect("a requirement is always serializable")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issued_uids_come_from_the_injected_source() {
        let mut uids = ["01J8AAAAAAAAAAAAAAAAAAAAAA", "01J8BBBBBBBBBBBBBBBBBBBBBB"]
            .into_iter()
            .map(|s| Uid::try_from(s.to_string()).unwrap());
        let input = "requirements:
  - {id: a, status: accepted, origin: o, statement: s}
  - {id: b, status: accepted, origin: o, statement: s}
";
        let applied = apply(
            Path::new("."),
            &Workspace::default(),
            input.as_bytes().to_vec(),
            &mut || uids.next().unwrap(),
        )
        .unwrap();
        assert_eq!(
            applied.report,
            [
                "created requirement a (01J8AAAAAAAAAAAAAAAAAAAAAA)",
                "created requirement b (01J8BBBBBBBBBBBBBBBBBBBBBB)",
            ]
        );
    }
}
