use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

use crate::model::{Body, DisplayId, Requirement, RequirementStatus, Source, Uid};
use crate::plan::{Op, Plan};
use crate::validate;
use crate::workspace::{self, RelPath, Workspace};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(default)]
    requirements: Vec<RequirementDecl>,
    #[serde(default, deserialize_with = "present")]
    features: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    remove: Option<Value>,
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
    reviewed: Option<Value>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApplyError {
    Structure(Vec<String>),
    Unsupported(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Applied {
    pub plan: Plan,
    pub report: Vec<String>,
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
    if input.features.is_some() || input.remove.is_some() {
        return Err(ApplyError::Unsupported(
            "`features` and `remove` are not available in this version".into(),
        ));
    }
    if input.requirements.iter().any(|d| d.source.is_some()) {
        return Err(ApplyError::Unsupported(
            "`source` is not available in this version".into(),
        ));
    }

    let mut requirements = ws.requirements.clone();
    let mut removed = Vec::new();
    let mut ops_write = Vec::new();
    let mut report = Vec::new();
    let mut errors = Vec::new();
    let mut seen = BTreeSet::new();

    for (n, decl) in input.requirements.into_iter().enumerate() {
        let label = format!("requirements[{n}]");
        if let Some(uid) = &decl.uid
            && !seen.insert(uid.clone())
        {
            errors.push(format!("{label}: UID {uid} is declared more than once"));
            continue;
        }
        let existing = match &decl.uid {
            Some(uid) => match requirements.iter().position(|(_, r)| &r.uid == uid) {
                Some(i) => Some(i),
                None => {
                    errors.push(format!("{label}: no requirement has the UID {uid}"));
                    continue;
                }
            },
            None => None,
        };
        let merged = match existing {
            Some(i) => Ok(update(&requirements[i].1, decl)),
            None => create(decl, new_uid).map_err(|e| format!("{label}: {e}")),
        };
        let r = match merged {
            Ok(r) => r,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        let new_path = RelPath::requirement(r.id.as_str());
        match existing {
            Some(i) => {
                let old_path = requirements[i].0.clone();
                report.push(format!("updated requirement {} ({})", r.id, r.uid));
                if old_path != new_path {
                    report.push(format!("removed {old_path}"));
                    removed.push(old_path);
                }
                requirements[i] = (new_path.clone(), r.clone());
            }
            None => {
                report.push(format!("created requirement {} ({})", r.id, r.uid));
                requirements.push((new_path.clone(), r.clone()));
            }
        }
        ops_write.push(Op::WriteFile {
            path: new_path.under(root),
            content: render(&r),
        });
    }
    if !errors.is_empty() {
        return Err(ApplyError::Structure(errors));
    }

    let after = Workspace {
        requirements,
        features: ws.features.clone(),
        errors: Vec::new(),
    };
    let post = validate::validate(&after);
    if !post.is_empty() {
        return Err(ApplyError::Structure(
            post.iter().map(|e| e.to_string()).collect(),
        ));
    }
    let written: BTreeSet<&RelPath> = after.requirements.iter().map(|(p, _)| p).collect();
    let mut ops = ops_write;
    ops.extend(
        removed
            .into_iter()
            .filter(|p| !written.contains(p))
            .map(|p| Op::Remove(p.under(root))),
    );
    Ok(Applied {
        plan: Plan { ops },
        report,
    })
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
    let features = input.features.as_ref().and_then(Value::as_sequence);
    for (n, feature) in features.into_iter().flatten().enumerate() {
        if has_key(feature, "reviewed") {
            errors.push(format!("features[{n}]: {REVIEWED}"));
        }
        if has_key(feature, "scenarios") {
            errors.push(format!("features[{n}]: {SCENARIOS}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApplyError::Structure(errors))
    }
}

fn has_key(entry: &Value, key: &str) -> bool {
    entry.as_mapping().is_some_and(|m| m.contains_key(key))
}

fn create(decl: RequirementDecl, new_uid: &mut dyn FnMut() -> Uid) -> Result<Requirement, String> {
    let missing = |name: &str| format!("`{name}` is required to create a requirement");
    Ok(Requirement {
        uid: new_uid(),
        id: decl.id.ok_or_else(|| missing("id"))?,
        status: decl.status.ok_or_else(|| missing("status"))?,
        origin: decl.origin.ok_or_else(|| missing("origin"))?,
        body: Body::Statement(decl.statement.ok_or_else(|| missing("statement"))?),
        unknowns: decl.unknowns.unwrap_or_default(),
    })
}

fn update(old: &Requirement, decl: RequirementDecl) -> Requirement {
    Requirement {
        uid: old.uid.clone(),
        id: decl.id.unwrap_or_else(|| old.id.clone()),
        status: decl.status.unwrap_or(old.status),
        origin: decl.origin.unwrap_or_else(|| old.origin.clone()),
        body: match decl.statement {
            Some(s) => Body::Statement(s),
            None => old.body.clone(),
        },
        unknowns: decl.unknowns.unwrap_or_else(|| old.unknowns.clone()),
    }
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

fn render(r: &Requirement) -> String {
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
