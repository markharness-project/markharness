mod common;

use std::fs;
use std::path::PathBuf;

use common::{Diff, Repo, Run};

const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";

const NEW_REQUIREMENT: &str = "requirements:
  - id: req-a
    status: accepted
    origin: https://example.com/issues/1
    statement: |
      本文
";

fn initialized() -> Repo {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    repo
}

fn apply(repo: &Repo, input: impl AsRef<[u8]>) -> Run {
    fs::write(repo.path().join("input.yml"), input).unwrap();
    repo.run(&["apply", "input.yml"])
}

fn read(repo: &Repo, rel: &str) -> String {
    fs::read_to_string(repo.path().join(rel)).unwrap()
}

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

/// 発行された UID を、標準出力から取る。
fn issued_uid(run: &Run) -> String {
    let start = run.stdout.find('(').expect("UID in stdout") + 1;
    run.stdout[start..start + 26].to_string()
}

fn assert_rejected_without_writing(run: &Run, code: i32, needle: &str) {
    assert_eq!(
        run.code, code,
        "stdout: {} stderr: {}",
        run.stdout, run.stderr
    );
    assert!(
        run.stderr.contains(needle),
        "{needle:?} が無い: {}",
        run.stderr
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn creating_a_requirement_issues_a_uid_and_writes_the_file() {
    let repo = initialized();
    let run = apply(&repo, NEW_REQUIREMENT);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let uid = issued_uid(&run);
    assert_eq!(
        run.diff().added,
        vec![p(".markharness/requirements/req-a.yml")]
    );
    assert_eq!(
        read(&repo, ".markharness/requirements/req-a.yml"),
        format!(
            "uid: {uid}\nid: req-a\nstatus: accepted\n\
             origin: https://example.com/issues/1\nstatement: |\n  本文\n"
        )
    );
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn updating_by_uid_changes_only_the_written_fields() {
    let repo = initialized();
    let uid = issued_uid(&apply(&repo, NEW_REQUIREMENT));

    let run = apply(
        &repo,
        format!("requirements:\n  - uid: {uid}\n    status: rejected\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        read(&repo, ".markharness/requirements/req-a.yml"),
        format!(
            "uid: {uid}\nid: req-a\nstatus: rejected\n\
             origin: https://example.com/issues/1\nstatement: |\n  本文\n"
        )
    );
}

#[test]
fn changing_the_display_id_moves_the_file_and_reports_the_old_path() {
    let repo = initialized();
    let uid = issued_uid(&apply(&repo, NEW_REQUIREMENT));

    let run = apply(
        &repo,
        format!("requirements:\n  - uid: {uid}\n    id: req-b\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert_eq!(d.removed, vec![p(".markharness/requirements/req-a.yml")]);
    assert_eq!(d.added, vec![p(".markharness/requirements/req-b.yml")]);
    assert!(run.stdout.contains(".markharness/requirements/req-a.yml"));
    assert!(read(&repo, ".markharness/requirements/req-b.yml").contains(&uid));
}

#[test]
fn ac_041_reviewed_in_the_input_is_rejected_without_writing() {
    let repo = initialized();
    let input = "requirements:
  - id: req-a
    status: accepted
    origin: o
    statement: s
    reviewed:
      by: alice
";
    assert_rejected_without_writing(&apply(&repo, input), 1, "reviewed");
    assert_rejected_without_writing(&apply(&repo, "reviewed:\n  by: alice\n"), 1, "reviewed");
}

#[test]
fn ac_065_scenarios_in_the_input_is_rejected_without_writing() {
    let repo = initialized();
    let input = "requirements:
  - id: req-a
    status: accepted
    origin: o
    statement: s
    scenarios: []
";
    assert_rejected_without_writing(&apply(&repo, input), 1, "not supported in this version");
    assert_rejected_without_writing(&apply(&repo, "scenarios: []\n"), 1, "not supported");
}

#[test]
fn ac_044_a_bom_in_the_input_gives_the_same_result_as_no_bom() {
    let plain = initialized();
    let with_bom = initialized();
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(NEW_REQUIREMENT.as_bytes());

    let a = apply(&plain, NEW_REQUIREMENT);
    let b = apply(&with_bom, bytes);

    assert_eq!(b.code, 0, "stderr: {}", b.stderr);
    let without_uid = |repo: &Repo| {
        read(repo, ".markharness/requirements/req-a.yml")
            .lines()
            .filter(|l| !l.starts_with("uid:"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(without_uid(&plain), without_uid(&with_bom));
    assert_eq!(a.diff(), b.diff());
}

#[test]
fn ac_048_files_written_from_a_bom_input_have_no_bom() {
    let repo = initialized();
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(NEW_REQUIREMENT.as_bytes());

    let run = apply(&repo, bytes);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let written = fs::read(repo.path().join(".markharness/requirements/req-a.yml")).unwrap();
    assert!(!written.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(!written.contains(&b'\r'));
}

#[test]
fn an_input_that_is_not_utf8_is_a_structure_error() {
    let repo = initialized();
    let utf16: Vec<u8> = [0xFF, 0xFE, b'a', 0].to_vec();
    assert_rejected_without_writing(&apply(&repo, utf16), 1, "not UTF-8");
}

#[test]
fn one_bad_entry_means_nothing_is_written() {
    let repo = initialized();
    let input = format!("{NEW_REQUIREMENT}  - id: req-b\n    status: accepted\n");
    assert_rejected_without_writing(&apply(&repo, input), 1, "`origin` is required");
}

#[test]
fn a_display_id_used_twice_is_rejected_without_writing() {
    let repo = initialized();
    let input = format!(
        "{NEW_REQUIREMENT}{}",
        &NEW_REQUIREMENT["requirements:\n".len()..]
    );
    assert_rejected_without_writing(&apply(&repo, input), 1, "more than one");
}

#[test]
fn an_unknown_uid_is_rejected_without_writing() {
    let repo = initialized();
    let input = format!("requirements:\n  - uid: {U1}\n    status: rejected\n");
    assert_rejected_without_writing(&apply(&repo, input), 1, "no requirement has the UID");
}

#[test]
fn input_not_available_in_this_version_is_invalid_input() {
    let repo = initialized();
    for input in [
        "features: []\n",
        "remove: []\n",
        "requirements:\n  - id: a\n    status: accepted\n    origin: o\n    source:\n      mid: m\n",
    ] {
        assert_rejected_without_writing(&apply(&repo, input), 2, "not available in this version");
    }
}

#[test]
fn an_unknown_key_is_a_structure_error() {
    let repo = initialized();
    assert_rejected_without_writing(&apply(&repo, "bogus: 1\n"), 1, "bogus");
}

#[test]
fn apply_without_init_asks_for_init() {
    let repo = Repo::new();
    let run = apply(&repo, NEW_REQUIREMENT);
    assert_rejected_without_writing(&run, 2, "markharness init");
}

#[test]
fn a_missing_input_file_is_invalid_input() {
    let repo = initialized();
    let run = repo.run(&["apply", "nothing.yml"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn swapping_two_display_ids_keeps_both_files() {
    let repo = initialized();
    let both = "requirements:
  - {id: req-a, status: accepted, origin: o, statement: A}
  - {id: req-b, status: accepted, origin: o, statement: B}
";
    let run = apply(&repo, both);
    let uid_a = run.stdout.lines().next().unwrap();
    let uid_a = &uid_a[uid_a.find('(').unwrap() + 1..][..26];
    let uid_b = run.stdout.lines().nth(1).unwrap();
    let uid_b = &uid_b[uid_b.find('(').unwrap() + 1..][..26];

    let run = apply(
        &repo,
        format!(
            "requirements:\n  - {{uid: {uid_a}, id: req-b}}\n  - {{uid: {uid_b}, id: req-a}}\n"
        ),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(read(&repo, ".markharness/requirements/req-b.yml").contains(uid_a));
    assert!(read(&repo, ".markharness/requirements/req-a.yml").contains(uid_b));
}
