use std::path::Path;

use crate::check::Checked;
use crate::git::Observed;
use crate::model::{Binding, Keyword, Mode, Target, TargetPath, Targets, Uid};
use crate::plan::{Op, Plan};
use crate::workspace::RelPath;

pub enum Request {
    Manual,
    Automated(Vec<(TargetPath, Keyword)>),
}

pub struct Bound {
    pub binding: Binding,
    pub plan: Plan,
    pub report: String,
}

pub struct Declaration<'a> {
    scenario_id: String,
    case_uid: &'a Uid,
    kind: Kind,
    wanted: Vec<(TargetPath, Keyword)>,
    exists: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Manual,
    Automated,
}

pub fn declare<'a>(
    ck: &Checked,
    case_uid: &'a Uid,
    request: Request,
) -> Result<Declaration<'a>, String> {
    let Some((_, scenario)) = ck.scenario(case_uid) else {
        return Err(format!("{case_uid} is not the UID of a scenario"));
    };
    let existing = scenario.binding.as_ref().map(|b| &b.mode);
    let (kind, wanted) = match request {
        Request::Manual => (Kind::Manual, Vec::new()),
        Request::Automated(wanted) => (Kind::Automated, wanted),
    };
    Ok(Declaration {
        scenario_id: scenario.scenario.id.to_string(),
        case_uid,
        kind,
        wanted,
        exists: existing.is_some(),
    })
}

impl Declaration<'_> {
    pub fn wanted(&self) -> &[(TargetPath, Keyword)] {
        &self.wanted
    }

    pub fn rejects_excluded(&self) -> bool {
        self.kind == Kind::Automated
    }

    pub fn finish(self, root: &Path, observed: Vec<Observed>) -> Result<Bound, String> {
        let mode = match self.kind {
            Kind::Manual => Mode::Manual,
            Kind::Automated => {
                let mut targets = Vec::new();
                for ((path, keyword), seen) in self.wanted.into_iter().zip(observed) {
                    let stored = match seen {
                        Observed::Stored(bytes) => bytes,
                        Observed::NotRegularFile(why) => {
                            return Err(format!("{path} is not a regular file: {why}"));
                        }
                    };
                    if !keyword.found_in(&stored) {
                        return Err(format!(
                            "the keyword {:?} is not found in {path}",
                            keyword.to_string()
                        ));
                    }
                    targets.push(Target { path, keyword });
                }
                Mode::Automated(Targets::try_from(targets)?)
            }
        };
        let file = RelPath::binding(self.case_uid).under(root);
        let binding = Binding {
            case_uid: self.case_uid.clone(),
            mode,
        };
        let content = serde_yaml_ng::to_string(&binding).expect("a binding is always serializable");
        let dir = file.parent().expect("a binding file has a directory");
        let verb = match (self.kind, self.exists) {
            (_, true) => "updated",
            (_, false) => "created",
        };
        Ok(Bound {
            binding,
            plan: Plan {
                ops: vec![
                    Op::EnsureDir(dir.to_path_buf()),
                    Op::WriteFile {
                        path: file,
                        content,
                    },
                ],
            },
            report: format!(
                "{verb} binding of scenario {} ({})",
                self.scenario_id, self.case_uid
            ),
        })
    }
}
