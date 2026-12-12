//! `bind` の核。ファイルも Git も触らず、宣言から書き込みの計画を作る。

use std::path::Path;

use crate::check::Checked;
use crate::fingerprint;
use crate::git::Observed;
use crate::model::{Binding, Keyword, Mode, Target, TargetPath, Targets, Uid};
use crate::plan::{Op, Plan};
use crate::workspace::RelPath;

pub enum Request {
    Manual,
    Automated(Vec<(TargetPath, Keyword)>),
    Refresh,
}

pub struct Bound {
    pub plan: Plan,
    pub report: String,
}

/// 検証先を確かめる前の、宣言。確かめるべき検証先を `wanted` が返す。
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
    Refresh,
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
        Request::Refresh => match existing {
            Some(Mode::Automated(targets)) => (
                Kind::Refresh,
                targets
                    .as_slice()
                    .iter()
                    .map(|t| (t.path.clone(), t.keyword.clone()))
                    .collect(),
            ),
            Some(Mode::Manual) => {
                return Err(format!(
                    "the binding of {case_uid} is manual; `--refresh` needs `mode: automated`"
                ));
            }
            None => return Err(format!("{case_uid} has no binding to refresh")),
        },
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

    /// 除外されたファイルを拒否するのは、新しく宣言するときだけである。
    pub fn rejects_excluded(&self) -> bool {
        self.kind == Kind::Automated
    }

    /// `observed` は、`wanted` と同じ順に、検証先の観測結果を並べたもの。
    pub fn finish(self, root: &Path, observed: Vec<Observed>) -> Result<Bound, String> {
        let mode = match self.kind {
            Kind::Manual => Mode::Manual,
            Kind::Automated | Kind::Refresh => {
                let mut targets = Vec::new();
                for ((path, keyword), seen) in self.wanted.into_iter().zip(observed) {
                    let stored = match seen {
                        Observed::Stored(bytes) => bytes,
                        Observed::NotRegularFile(why) => {
                            return Err(format!("{path} is not a regular file: {why}"));
                        }
                    };
                    if !contains(&stored, keyword.as_bytes()) {
                        return Err(format!(
                            "the keyword {:?} is not found in {path}",
                            keyword.to_string()
                        ));
                    }
                    targets.push(Target {
                        fingerprint: fingerprint::of_stored(&stored),
                        path,
                        keyword,
                    });
                }
                Mode::Automated(Targets::try_from(targets)?)
            }
        };
        let file = RelPath::binding(self.case_uid).under(root);
        let content = serde_yaml_ng::to_string(&Binding {
            case_uid: self.case_uid.clone(),
            mode,
        })
        .expect("a binding is always serializable");
        let dir = file.parent().expect("a binding file has a directory");
        let verb = match (self.kind, self.exists) {
            (Kind::Refresh, _) => "refreshed",
            (_, true) => "updated",
            (_, false) => "created",
        };
        Ok(Bound {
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

/// 大文字と小文字を区別するバイト列の部分一致。
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_is_case_sensitive_and_works_on_bytes() {
        assert!(contains(b"say Hello", b"Hello"));
        assert!(!contains(b"say Hello", b"hello"));
        assert!(contains(&[0xff, b'a', 0xfe], b"a"));
        assert!(!contains(b"", b"a"));
    }
}
