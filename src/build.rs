//! `build` の核。ファイルも Git も触らず、生成物の内容・差分・書き込みの計画を作る。

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::check::Checked;
use crate::fingerprint;
use crate::model::{DisplayId, Uid};
use crate::plan::{Op, Plan};
use crate::workspace::RelPath;

/// フィールドの宣言順が、書き出す順になる(`spec/Formatting.md` の TestCase)。
#[derive(Serialize)]
struct TestCase<'a> {
    case_uid: &'a Uid,
    case_revision: String,
    feature_uid: &'a Uid,
    id: &'a DisplayId,
    title: &'a str,
    steps: &'a [String],
    results: &'a [String],
}

/// Scenario ごとの、あるべき生成物の内容。`case_uid` で引く。
pub fn expected(ck: &Checked) -> BTreeMap<Uid, String> {
    let mut out = BTreeMap::new();
    for feature in &ck.features {
        for s in &feature.scenarios {
            let case = TestCase {
                case_uid: &s.scenario.uid,
                case_revision: fingerprint::case_revision(&s.steps, &s.scenario.results),
                feature_uid: &feature.feature.uid,
                id: &s.scenario.id,
                title: &s.scenario.title,
                steps: s.steps.as_slice(),
                results: &s.scenario.results,
            };
            let content =
                serde_yaml_ng::to_string(&case).expect("a test case is always serializable");
            out.insert(s.scenario.uid.clone(), content);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diff {
    /// あるべき生成物が無い。
    Missing(Uid),
    /// 生成物の内容が違う。
    Differs(Uid),
    /// 対応する Scenario が無い生成物がある。
    Orphan(Uid),
}

impl Diff {
    fn uid(&self) -> &Uid {
        match self {
            Diff::Missing(u) | Diff::Differs(u) | Diff::Orphan(u) => u,
        }
    }

    /// `build` が、この差分を解消したときの報告の行。
    pub fn applied(&self) -> String {
        let verb = match self {
            Diff::Missing(_) => "created",
            Diff::Differs(_) => "updated",
            Diff::Orphan(_) => "removed",
        };
        format!("{verb} {}", RelPath::generated(self.uid()))
    }

    /// `build --check` が、この差分を見つけたときの報告の行。
    pub fn found(&self) -> String {
        let verb = match self {
            Diff::Missing(_) => "missing",
            Diff::Differs(_) => "differs",
            Diff::Orphan(_) => "orphaned",
        };
        format!("{verb} {}", RelPath::generated(self.uid()))
    }
}

/// `existing` は、ファイル名が `<ULID>.yml` に当たる既存の生成物だけを渡す。
pub fn diff(expected: &BTreeMap<Uid, String>, existing: &BTreeMap<Uid, String>) -> Vec<Diff> {
    let wanted = expected
        .iter()
        .filter_map(|(uid, content)| match existing.get(uid) {
            None => Some(Diff::Missing(uid.clone())),
            Some(found) if found != content => Some(Diff::Differs(uid.clone())),
            Some(_) => None,
        });
    let orphans = existing
        .keys()
        .filter(|uid| !expected.contains_key(*uid))
        .map(|uid| Diff::Orphan(uid.clone()));
    wanted.chain(orphans).collect()
}

pub fn plan(root: &Path, diffs: &[Diff], expected: &BTreeMap<Uid, String>) -> Plan {
    let mut ops = Vec::new();
    for d in diffs {
        let file = RelPath::generated(d.uid()).under(root);
        match d {
            Diff::Missing(uid) | Diff::Differs(uid) => {
                let dir = file.parent().expect("a generated file has a directory");
                ops.push(Op::EnsureDir(dir.to_path_buf()));
                ops.push(Op::WriteFile {
                    path: file,
                    content: expected[uid].clone(),
                });
            }
            Diff::Orphan(_) => ops.push(Op::Remove(file)),
        }
    }
    Plan { ops }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uid(n: u8) -> Uid {
        Uid::try_from(format!("01J8AAAAAAAAAAAAAAAAAAAAA{n}")).unwrap()
    }

    fn map(items: &[(u8, &str)]) -> BTreeMap<Uid, String> {
        items
            .iter()
            .map(|(n, c)| (uid(*n), c.to_string()))
            .collect()
    }

    #[test]
    fn diff_tells_missing_differs_and_orphan_apart() {
        let expected = map(&[(1, "a"), (2, "b"), (3, "c")]);
        let existing = map(&[(2, "x"), (3, "c"), (4, "d")]);
        assert_eq!(
            diff(&expected, &existing),
            vec![
                Diff::Missing(uid(1)),
                Diff::Differs(uid(2)),
                Diff::Orphan(uid(4))
            ]
        );
    }

    #[test]
    fn plan_writes_what_differs_and_removes_orphans_only() {
        let expected = map(&[(1, "a"), (2, "b")]);
        let diffs = [Diff::Missing(uid(1)), Diff::Orphan(uid(4))];
        let plan = plan(Path::new("r"), &diffs, &expected);
        let written: Vec<_> = plan
            .ops
            .iter()
            .filter(|op| matches!(op, Op::WriteFile { .. }))
            .collect();
        assert_eq!(written.len(), 1);
        assert!(matches!(plan.ops.last(), Some(Op::Remove(_))));
    }
}
