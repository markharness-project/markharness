use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::{
    AuthoredBy, BOTH_BODIES, Body, DisplayId, Feature, PlacedScenario, Requirement,
    RequirementStatus, Satisfies, Scenario, Source, Step, TITLE_WITH_SOURCE, Uid,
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

#[derive(Debug)]
struct KeyPresent;

fn key_present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<KeyPresent>, D::Error> {
    serde::de::IgnoredAny::deserialize(d).map(|_| Some(KeyPresent))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequirementDecl {
    uid: Option<Uid>,
    id: Option<DisplayId>,
    status: Option<RequirementStatus>,
    origin: Option<String>,
    title: Option<String>,
    statement: Option<String>,
    source: Option<Source>,
    unknowns: Option<Vec<String>>,
    #[serde(default, deserialize_with = "key_present")]
    reviewed: Option<KeyPresent>,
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
    #[serde(default, deserialize_with = "key_present")]
    reviewed: Option<KeyPresent>,
    scenarios: Option<Vec<ScenarioDecl>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioDecl {
    uid: Option<Uid>,
    id: Option<DisplayId>,
    title: Option<String>,
    authored_by: Option<AuthoredBy>,
    steps: Option<Vec<Step>>,
    results: Option<Vec<String>>,
    #[serde(default, deserialize_with = "key_present")]
    reviewed: Option<KeyPresent>,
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

impl Element for PlacedScenario {
    const KIND: &'static str = "scenario";
    const OWNS_DIR: bool = false;

    fn uid(&self) -> &Uid {
        &self.scenario.uid
    }
    fn id(&self) -> &DisplayId {
        &self.scenario.id
    }
    fn path(&self) -> RelPath {
        RelPath::scenario(self.feature.as_str(), self.scenario.id.as_str())
    }
    fn render(&self) -> String {
        serde_yaml_ng::to_string(&self.scenario).expect("a scenario is always serializable")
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

impl Declaration for ScenarioDecl {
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
    let mut scenarios = ws.scenarios.clone();
    let old_feature_ids: BTreeMap<Uid, DisplayId> = features
        .iter()
        .map(|(_, f)| (f.uid.clone(), f.id.clone()))
        .collect();
    let mut changes = Changes::default();

    for (n, uid) in input.remove.iter().enumerate() {
        if !changes.seen_uids.insert(uid.clone()) {
            changes.errors.push(format!(
                "remove[{n}]: UID {uid} appears more than once in the input"
            ));
        } else if !take(&mut requirements, uid, &mut changes)
            && !take(&mut features, uid, &mut changes)
            && !take(&mut scenarios, uid, &mut changes)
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
        |_, old, decl| match old {
            Some(old) => update_requirement(old, decl),
            None => create_requirement(decl, &mut *new_uid),
        },
    );
    let mut declared_scenarios = Vec::new();
    declare(
        "features",
        input.features,
        &mut features,
        &mut changes,
        |n, old, mut decl| {
            let nested = decl.scenarios.take();
            let feature = build_feature(old, decl, &requirements, &mut *new_uid)?;
            if let Some(nested) = nested {
                declared_scenarios.push((n, feature.id.clone(), nested));
            }
            Ok(feature)
        },
    );
    relocate_scenarios(&old_feature_ids, &features, &mut scenarios, &mut changes);
    for (n, feature_id, decls) in declared_scenarios {
        declare(
            &format!("features[{n}].scenarios"),
            decls,
            &mut scenarios,
            &mut changes,
            |_, old, decl| build_scenario(old, decl, &feature_id, &mut *new_uid),
        );
    }
    for (_, placed) in &scenarios {
        if !features.iter().any(|(_, f)| f.id == placed.feature) {
            changes.errors.push(format!(
                "scenario {} ({}) would be left without its feature {}; \
                 remove the scenario too, or move it to another feature",
                placed.scenario.id, placed.scenario.uid, placed.feature
            ));
        }
    }
    if !changes.errors.is_empty() {
        return Err(ApplyError::Structure(changes.errors));
    }

    let mut bindings = ws.bindings.clone();
    bindings.retain(|(path, b)| {
        let owned = scenarios.iter().any(|(_, s)| s.scenario.uid == b.case_uid);
        if !owned {
            changes.removed.push(Removed {
                path: path.clone(),
                owns_dir: false,
            });
        }
        owned
    });
    let after = Workspace {
        requirements,
        features,
        scenarios,
        bindings,
        errors: Vec::new(),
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
        .chain(after.scenarios.iter().map(|(p, _)| p.clone()))
        .chain(after.bindings.iter().map(|(p, _)| p.clone()))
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
    mut build: impl FnMut(usize, Option<&E>, D) -> Result<E, String>,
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
        let element = match build(n, existing.map(|i| &entries[i].1), decl) {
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
        for (m, s) in d.scenarios.iter().flatten().enumerate() {
            if s.reviewed.is_some() {
                errors.push(format!("features[{n}].scenarios[{m}]: {REVIEWED}"));
            }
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
    let body = Body::from_parts(decl.title, decl.statement, decl.source)?
        .ok_or_else(|| missing("statement` or `source"))?;
    Ok(Requirement {
        uid: new_uid(),
        id,
        status,
        origin,
        body,
        unknowns: decl.unknowns.unwrap_or_default(),
    })
}

fn update_requirement(old: &Requirement, decl: RequirementDecl) -> Result<Requirement, String> {
    const SWITCH: &str = "cannot switch between `statement` and `source`; remove the requirement and create it again";
    if decl.statement.is_some() && decl.source.is_some() {
        return Err(BOTH_BODIES.into());
    }
    let body = match &old.body {
        Body::Statement { title, statement } => {
            if decl.source.is_some() {
                return Err(SWITCH.into());
            }
            Body::Statement {
                title: decl.title.unwrap_or_else(|| title.clone()),
                statement: decl.statement.unwrap_or_else(|| statement.clone()),
            }
        }
        Body::Source(source) => {
            if decl.statement.is_some() {
                return Err(SWITCH.into());
            }
            if decl.title.is_some() {
                return Err(TITLE_WITH_SOURCE.into());
            }
            Body::Source(decl.source.unwrap_or_else(|| source.clone()))
        }
    };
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

fn relocate_scenarios(
    old_ids: &BTreeMap<Uid, DisplayId>,
    features: &[(RelPath, Feature)],
    scenarios: &mut [(RelPath, PlacedScenario)],
    changes: &mut Changes,
) {
    let renamed: BTreeMap<&DisplayId, &DisplayId> = features
        .iter()
        .filter_map(|(_, f)| {
            let old = old_ids.get(&f.uid)?;
            (old != &f.id).then_some((old, &f.id))
        })
        .collect();
    for (path, placed) in scenarios.iter_mut() {
        let Some(new_feature) = renamed.get(&placed.feature) else {
            continue;
        };
        placed.feature = (*new_feature).clone();
        let new_path = placed.path();
        changes.writes.push((new_path.clone(), placed.render()));
        let old_path = std::mem::replace(path, new_path);
        changes.removed.push(Removed {
            path: old_path,
            owns_dir: false,
        });
    }
}

fn build_scenario(
    old: Option<&PlacedScenario>,
    decl: ScenarioDecl,
    feature: &DisplayId,
    new_uid: &mut dyn FnMut() -> Uid,
) -> Result<PlacedScenario, String> {
    let scenario = match old {
        Some(old) => {
            let old = &old.scenario;
            Scenario {
                uid: old.uid.clone(),
                id: decl.id.unwrap_or_else(|| old.id.clone()),
                title: decl.title.unwrap_or_else(|| old.title.clone()),
                authored_by: decl.authored_by.unwrap_or(old.authored_by),
                steps: decl.steps.unwrap_or_else(|| old.steps.clone()),
                results: decl.results.unwrap_or_else(|| old.results.clone()),
                reviewed: old.reviewed.clone(),
            }
        }
        None => {
            let missing = |name: &str| missing(name, "scenario");
            Scenario {
                uid: new_uid(),
                id: decl.id.ok_or_else(|| missing("id"))?,
                title: decl.title.ok_or_else(|| missing("title"))?,
                authored_by: decl.authored_by.ok_or_else(|| missing("authored_by"))?,
                steps: decl.steps.ok_or_else(|| missing("steps"))?,
                results: decl.results.ok_or_else(|| missing("results"))?,
                reviewed: None,
            }
        }
    };
    Ok(PlacedScenario {
        feature: feature.clone(),
        scenario,
    })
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
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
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
    let (title, statement, source) = match &r.body {
        Body::Statement { title, statement } => {
            (Some(title.as_str()), Some(statement.as_str()), None)
        }
        Body::Source(s) => (None, None, Some(s)),
    };
    serde_yaml_ng::to_string(&RequirementFile {
        uid: &r.uid,
        id: &r.id,
        title,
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
  - {id: a, status: accepted, origin: o, title: t, statement: s}
  - {id: b, status: accepted, origin: o, title: t, statement: s}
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
