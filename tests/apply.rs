mod common;

use std::fs;
use std::path::PathBuf;

use common::{Diff, Repo, Run};

const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";

const NEW_REQUIREMENT: &str = "requirements:
  - id: req-a
    status: accepted
    origin: https://example.com/issues/1
    title: 題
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
            "uid: {uid}\nid: req-a\ntitle: 題\nstatus: accepted\n\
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
            "uid: {uid}\nid: req-a\ntitle: 題\nstatus: rejected\n\
             origin: https://example.com/issues/1\nstatement: |\n  本文\n"
        )
    );

    let run = apply(
        &repo,
        format!("requirements:\n  - uid: {uid}\n    title: 新しい題\n"),
    );
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let run = apply(
        &repo,
        format!("requirements:\n  - uid: {uid}\n    statement: 新しい本文\n"),
    );
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        read(&repo, ".markharness/requirements/req-a.yml"),
        format!(
            "uid: {uid}\nid: req-a\ntitle: 新しい題\nstatus: rejected\n\
             origin: https://example.com/issues/1\nstatement: 新しい本文\n"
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
fn reviewed_in_the_input_is_rejected_without_writing() {
    let repo = initialized();
    let input = "requirements:
  - id: req-a
    status: accepted
    origin: o
    title: 題
    statement: s
    reviewed:
      by: alice
";
    assert_rejected_without_writing(&apply(&repo, input), 1, "reviewed");
    assert_rejected_without_writing(&apply(&repo, "reviewed:\n  by: alice\n"), 1, "reviewed");
}

#[test]
fn a_bom_in_the_input_gives_the_same_result_as_no_bom() {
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
fn files_written_from_a_bom_input_have_no_bom() {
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

const MID_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn with_strictdoc() -> Repo {
    let repo = initialized();
    fs::create_dir_all(repo.path().join("docs")).unwrap();
    let sdoc = format!(
        "[DOCUMENT]\nTITLE: Fixture\nOPTIONS:\n  ENABLE_MID: True\n\n[REQUIREMENT]\nMID: {MID_A}\nSTATEMENT: 本文A\n"
    );
    fs::write(repo.path().join("docs/req.sdoc"), sdoc).unwrap();
    repo
}

fn source_input(mid: &str) -> String {
    let head = "requirements:
  - id: req-a
    status: accepted
    origin: o
";
    format!(
        "{head}    source:
      mid: {mid}
"
    )
}

#[test]
fn source_mid_creates_a_requirement_without_a_statement() {
    let repo = with_strictdoc();
    let run = apply(&repo, source_input(MID_A));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let uid = issued_uid(&run);
    assert_eq!(
        read(&repo, ".markharness/requirements/req-a.yml"),
        format!(
            "uid: {uid}
id: req-a
status: accepted
origin: o
source:
  mid: {MID_A}
"
        )
    );
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn a_mid_missing_from_strictdoc_is_rejected_without_writing() {
    let repo = with_strictdoc();
    let run = apply(&repo, source_input("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"));
    assert_rejected_without_writing(&run, 1, "not found");
}

#[test]
fn statement_and_source_together_are_rejected() {
    let repo = with_strictdoc();
    let input = format!(
        "{}    title: 題
    statement: s
",
        source_input(MID_A)
    );
    assert_rejected_without_writing(&apply(&repo, input), 1, "mutually exclusive");
}

#[test]
fn switching_statement_to_source_is_rejected_without_writing() {
    let repo = with_strictdoc();
    let uid = issued_uid(&apply(&repo, NEW_REQUIREMENT));
    let input = format!(
        "requirements:
  - uid: {uid}
    source:
      mid: {MID_A}
"
    );
    assert_rejected_without_writing(&apply(&repo, input), 1, "cannot switch");
}

#[test]
fn switching_source_to_statement_is_rejected_without_writing() {
    let repo = with_strictdoc();
    let uid = issued_uid(&apply(&repo, source_input(MID_A)));
    let input = format!(
        "requirements:
  - uid: {uid}
    statement: s
"
    );
    assert_rejected_without_writing(&apply(&repo, input), 1, "cannot switch");
}

#[test]
fn updating_the_mid_of_a_source_requirement_is_allowed() {
    let repo = with_strictdoc();
    let uid = issued_uid(&apply(&repo, source_input(MID_A)));
    let input = format!(
        "requirements:
  - uid: {uid}
    source:
      mid: {MID_A}
    status: rejected
"
    );
    assert_eq!(apply(&repo, input).code, 0);
}

#[test]
fn apply_without_strictdoc_exits_with_2_and_writes_nothing() {
    let repo = with_strictdoc();
    fs::write(repo.path().join("input.yml"), source_input(MID_A)).unwrap();
    let empty = tempfile::tempdir().unwrap();
    let run = repo.run_with_path(empty.path(), &["apply", "input.yml"]);
    assert_rejected_without_writing(&run, 2, "strictdoc");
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
  - {id: req-a, status: accepted, origin: o, title: 題, statement: A}
  - {id: req-b, status: accepted, origin: o, title: 題, statement: B}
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

const NEW_FEATURE: &str = "features:
  - id: feat-a
    title: 題名
    authored_by: human
    description: |
      仕様
    satisfies: [req-a]
";

fn with_requirement() -> (Repo, String) {
    let repo = initialized();
    let uid = issued_uid(&apply(&repo, NEW_REQUIREMENT));
    (repo, uid)
}

fn feature_yaml(uid: &str, id: &str, satisfies: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\ntitle: 題名\nauthored_by: human\ndescription: |\n  仕様\n\
         satisfies:\n- {satisfies}\n"
    )
}

#[test]
fn creating_a_feature_by_display_id_issues_a_uid_and_stores_the_requirement_uid() {
    let (repo, req) = with_requirement();
    let run = apply(&repo, NEW_FEATURE);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let uid = issued_uid(&run);
    assert_eq!(
        run.diff().added,
        vec![
            p(".markharness/features/feat-a"),
            p(".markharness/features/feat-a/feature.yml")
        ]
    );
    assert_eq!(
        read(&repo, ".markharness/features/feat-a/feature.yml"),
        feature_yaml(&uid, "feat-a", &req)
    );
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn a_feature_can_point_to_a_requirement_declared_in_the_same_input() {
    let repo = initialized();
    let run = apply(&repo, format!("{NEW_REQUIREMENT}{NEW_FEATURE}"));

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let req = issued_uid(&run);
    assert!(read(&repo, ".markharness/features/feat-a/feature.yml").contains(&req));
}

#[test]
fn satisfies_accepts_a_uid() {
    let (repo, req) = with_requirement();
    let input = NEW_FEATURE.replace("[req-a]", &format!("[{req}]"));
    let run = apply(&repo, input);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(read(&repo, ".markharness/features/feat-a/feature.yml").contains(&req));
}

#[test]
fn a_display_id_that_matches_no_requirement_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    let input = NEW_FEATURE.replace("[req-a]", "[req-zzz]");
    assert_rejected_without_writing(&apply(&repo, input), 1, "req-zzz");
}

#[test]
fn an_empty_satisfies_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    let created = NEW_FEATURE.replace("[req-a]", "[]");
    assert_rejected_without_writing(&apply(&repo, created), 1, "satisfies");

    let uid = issued_uid(&apply(&repo, NEW_FEATURE));
    let updated = format!("features:\n  - uid: {uid}\n    satisfies: []\n");
    assert_rejected_without_writing(&apply(&repo, updated), 1, "satisfies");
}

#[test]
fn a_new_feature_without_satisfies_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    let input = NEW_FEATURE.replace("    satisfies: [req-a]\n", "");
    assert_rejected_without_writing(&apply(&repo, input), 1, "`satisfies` is required");
}

#[test]
fn reviewed_on_a_feature_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    let input = format!("{NEW_FEATURE}    reviewed:\n      by: alice\n");
    assert_rejected_without_writing(&apply(&repo, input), 1, "reviewed");
    let null = format!("{NEW_FEATURE}    reviewed:\n");
    assert_rejected_without_writing(&apply(&repo, null), 1, "reviewed");
}

#[test]
fn updating_a_feature_by_uid_changes_only_the_written_fields() {
    let (repo, req) = with_requirement();
    let uid = issued_uid(&apply(&repo, NEW_FEATURE));

    let run = apply(
        &repo,
        format!("features:\n  - uid: {uid}\n    title: 新しい題名\n    authored_by: ai\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        read(&repo, ".markharness/features/feat-a/feature.yml"),
        feature_yaml(&uid, "feat-a", &req)
            .replace("title: 題名", "title: 新しい題名")
            .replace("authored_by: human", "authored_by: ai")
    );
}

#[test]
fn the_written_procedures_replace_the_stored_ones() {
    let (repo, _) = with_requirement();
    let created = format!("{NEW_FEATURE}    procedures:\n      p1: [a]\n      p2: [b]\n");
    let uid = issued_uid(&apply(&repo, created));

    let run = apply(
        &repo,
        format!("features:\n  - uid: {uid}\n    procedures:\n      p3: [c]\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let stored = read(&repo, ".markharness/features/feat-a/feature.yml");
    assert!(stored.contains("p3:") && !stored.contains("p1:") && !stored.contains("p2:"));
}

fn reviewed_feature(repo: &Repo, req: &str) -> (String, String) {
    let uid = issued_uid(&apply(repo, NEW_FEATURE));
    let stored = read(repo, ".markharness/features/feat-a/feature.yml");
    let reviewed = format!(
        "reviewed:\n  by: alice\n  description: 5d1a\n  requirements:\n    {req}: 9f2c\n  \
         authored_by: human\n"
    );
    fs::write(
        repo.path().join(".markharness/features/feat-a/feature.yml"),
        format!("{stored}{reviewed}"),
    )
    .unwrap();
    (uid, reviewed)
}

#[test]
fn renaming_a_feature_keeps_its_uid_and_reviewed() {
    let (repo, req) = with_requirement();
    let (uid, reviewed) = reviewed_feature(&repo, &req);

    let run = apply(
        &repo,
        format!("features:\n  - uid: {uid}\n    id: feat-b\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert_eq!(
        d.removed,
        vec![
            p(".markharness/features/feat-a"),
            p(".markharness/features/feat-a/feature.yml")
        ]
    );
    assert_eq!(
        d.added,
        vec![
            p(".markharness/features/feat-b"),
            p(".markharness/features/feat-b/feature.yml")
        ]
    );
    assert!(
        run.stdout
            .contains(".markharness/features/feat-a/feature.yml")
    );
    let stored = read(&repo, ".markharness/features/feat-b/feature.yml");
    assert!(stored.starts_with(&format!("uid: {uid}\nid: feat-b\n")));
    assert!(stored.ends_with(&reviewed), "{stored}");
}

#[test]
fn renaming_a_feature_keeps_the_files_other_than_feature_yml() {
    let (repo, _) = with_requirement();
    let uid = issued_uid(&apply(&repo, NEW_FEATURE));
    fs::write(
        repo.path().join(".markharness/features/feat-a/note.txt"),
        "memo",
    )
    .unwrap();

    let run = apply(
        &repo,
        format!("features:\n  - uid: {uid}\n    id: feat-b\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(read(&repo, ".markharness/features/feat-a/note.txt"), "memo");
}

#[test]
fn remove_deletes_a_feature_and_a_requirement() {
    let (repo, req) = with_requirement();
    let feat = issued_uid(&apply(&repo, NEW_FEATURE));

    let run = apply(&repo, format!("remove: [{feat}, {req}]\n"));

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert_eq!(
        d.removed,
        vec![
            p(".markharness/features/feat-a"),
            p(".markharness/features/feat-a/feature.yml"),
            p(".markharness/requirements/req-a.yml"),
        ]
    );
    assert_eq!(
        (d.added, d.changed),
        (vec![], vec![p(".markharness/trace-map.md")])
    );
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn removing_only_the_requirement_leaves_the_feature_dangling() {
    let (repo, req) = with_requirement();
    apply(&repo, NEW_FEATURE);

    let run = apply(&repo, format!("remove: [{req}]\n"));

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(repo.run(&["status"]).stdout.contains("dangling"));
}

#[test]
fn remove_with_an_unknown_uid_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    assert_rejected_without_writing(
        &apply(&repo, format!("remove: [{U1}]\n")),
        1,
        "no element has the UID",
    );
}

#[test]
fn a_uid_both_removed_and_declared_is_rejected_without_writing() {
    let (repo, req) = with_requirement();
    let input = format!("requirements:\n  - uid: {req}\n    status: rejected\nremove: [{req}]\n");
    assert_rejected_without_writing(
        &apply(&repo, input),
        1,
        "appears more than once in the input",
    );
}

#[test]
fn a_feature_display_id_used_twice_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    let input = format!("{NEW_FEATURE}{}", &NEW_FEATURE["features:\n".len()..]);
    assert_rejected_without_writing(&apply(&repo, input), 1, "more than one");
}

#[test]
fn a_feature_and_a_requirement_may_share_a_display_id() {
    let (repo, _) = with_requirement();
    let run = apply(&repo, NEW_FEATURE.replace("feat-a", "req-a"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

#[test]
fn an_unknown_feature_uid_is_rejected_without_writing() {
    let repo = initialized();
    let input = format!("features:\n  - uid: {U1}\n    title: t\n");
    assert_rejected_without_writing(&apply(&repo, input), 1, "no feature has the UID");
}

#[test]
fn a_uid_in_satisfies_that_matches_no_requirement_is_rejected_without_writing() {
    let (repo, _) = with_requirement();
    let input = NEW_FEATURE.replace("[req-a]", &format!("[{U1}]"));
    assert_rejected_without_writing(&apply(&repo, input), 1, "no requirement has the UID");
}

#[test]
fn updating_a_feature_without_satisfies_does_not_check_the_stored_references() {
    let (repo, req) = with_requirement();
    let feat = issued_uid(&apply(&repo, NEW_FEATURE));
    assert_eq!(
        apply(
            &repo,
            format!(
                "remove: [{req}]
"
            )
        )
        .code,
        0
    );

    let run = apply(
        &repo,
        format!(
            "features:
  - uid: {feat}
    title: 新
"
        ),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(repo.run(&["status"]).stdout.contains("dangling"));
}

#[test]
fn a_uid_removed_twice_is_rejected_without_writing() {
    let (repo, req) = with_requirement();
    assert_rejected_without_writing(
        &apply(
            &repo,
            format!(
                "remove: [{req}, {req}]
"
            ),
        ),
        1,
        "appears more than once in the input",
    );
}

#[test]
fn remove_and_create_again_switches_the_body_kind() {
    let repo = with_strictdoc();
    let uid = issued_uid(&apply(&repo, NEW_REQUIREMENT));
    let input = format!("{}remove: [{uid}]\n", source_input(MID_A));
    let run = apply(&repo, input);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let new_uid = issued_uid(&run);
    assert_eq!(
        read(&repo, ".markharness/requirements/req-a.yml"),
        format!(
            "uid: {new_uid}
id: req-a
status: accepted
origin: o
source:
  mid: {MID_A}
"
        )
    );
}

const FEATURE_WITH_PROCEDURE: &str = "requirements:
  - id: req-a
    status: accepted
    origin: o
    title: 題
    statement: s
features:
  - id: feat-a
    title: 題名
    authored_by: human
    description: |
      仕様
    satisfies: [req-a]
    procedures:
      prepare:
        - 前提を用意する
    scenarios:
      - id: scn-a
        title: シナリオ
        authored_by: ai
        steps:
          - use: prepare
          - 実行する
        results:
          - 成功する
";

const NEW_SCENARIO_ONLY: &str = "features:
  - uid: FEAT
    scenarios:
      - id: scn-b
        title: 別のシナリオ
        authored_by: human
        steps: [実行する]
        results: [成功する]
";

fn uids_in(run: &Run) -> Vec<String> {
    run.stdout
        .lines()
        .filter_map(|l| {
            let start = l.find('(')? + 1;
            l.get(start..start + 26).map(str::to_string)
        })
        .collect()
}

/// `FEATURE_WITH_PROCEDURE` を適用し、(リポジトリ, 要求UID, Feature UID, Scenario UID) を返す。
fn with_scenario() -> (Repo, String, String) {
    let repo = initialized();
    let run = apply(&repo, FEATURE_WITH_PROCEDURE);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let uids = uids_in(&run);
    assert_eq!(uids.len(), 3, "{}", run.stdout);
    (repo, uids[1].clone(), uids[2].clone())
}

#[test]
fn a_scenario_is_written_under_its_feature_and_status_accepts_it() {
    let (repo, feat, scn) = with_scenario();
    assert_eq!(
        read(&repo, ".markharness/features/feat-a/scn-a.yml"),
        format!(
            "uid: {scn}\nid: scn-a\ntitle: シナリオ\nauthored_by: ai\nsteps:\n- use: prepare\n\
             - 実行する\nresults:\n- 成功する\n"
        )
    );
    assert!(read(&repo, ".markharness/features/feat-a/feature.yml").contains(&feat));
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn updating_a_scenario_by_uid_changes_only_the_written_fields() {
    let (repo, feat, scn) = with_scenario();
    let input = format!(
        "features:\n  - uid: {feat}\n    scenarios:\n      - uid: {scn}\n        title: 新しい題名\n"
    );
    let run = apply(&repo, input);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let stored = read(&repo, ".markharness/features/feat-a/scn-a.yml");
    assert!(stored.contains("title: 新しい題名\n"), "{stored}");
    assert!(stored.contains("- use: prepare\n- 実行する\nresults:\n- 成功する\n"));
}

#[test]
fn renaming_a_scenario_moves_the_file_and_keeps_its_uid_and_reviewed() {
    let (repo, feat, scn) = with_scenario();
    let path = repo.path().join(".markharness/features/feat-a/scn-a.yml");
    let reviewed = "reviewed:\n  by: bob\n  case_revision: 3a1e\n  feature_uid: \
                    01J8AAAAAAAAAAAAAAAAAAAAAA\n  feature_description: 5d1a\n  authored_by: ai\n";
    fs::write(
        &path,
        format!(
            "{}{reviewed}",
            read(&repo, ".markharness/features/feat-a/scn-a.yml")
        ),
    )
    .unwrap();
    let input = format!(
        "features:\n  - uid: {feat}\n    scenarios:\n      - uid: {scn}\n        id: scn-z\n"
    );

    let run = apply(&repo, input);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains(".markharness/features/feat-a/scn-a.yml")
    );
    let stored = read(&repo, ".markharness/features/feat-a/scn-z.yml");
    assert!(stored.starts_with(&format!("uid: {scn}\nid: scn-z\n")));
    assert!(stored.ends_with(reviewed), "{stored}");
    assert!(!path.exists());
}

#[test]
fn moving_a_scenario_to_a_feature_without_the_procedure_is_rejected_without_writing() {
    let (repo, _, scn) = with_scenario();
    let other = apply(
        &repo,
        "features:\n  - id: feat-b\n    title: t\n    authored_by: human\n    description: d\n    \
         satisfies: [req-a]\n",
    );
    let feat_b = uids_in(&other)[0].clone();
    let input = format!("features:\n  - uid: {feat_b}\n    scenarios:\n      - uid: {scn}\n");
    assert_rejected_without_writing(&apply(&repo, input), 1, "use: prepare");
}

#[test]
fn a_scenario_can_move_to_a_feature_that_has_the_procedure() {
    let (repo, _, scn) = with_scenario();
    let other = apply(
        &repo,
        "features:\n  - id: feat-b\n    title: t\n    authored_by: human\n    description: d\n    \
         satisfies: [req-a]\n    procedures:\n      prepare: [別の前提]\n",
    );
    let feat_b = uids_in(&other)[0].clone();
    let input = format!("features:\n  - uid: {feat_b}\n    scenarios:\n      - uid: {scn}\n");

    let run = apply(&repo, input);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        !repo
            .path()
            .join(".markharness/features/feat-a/scn-a.yml")
            .exists()
    );
    assert!(read(&repo, ".markharness/features/feat-b/scn-a.yml").contains(&scn));
}

#[test]
fn a_scenario_display_id_that_breaks_the_format_is_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let input = NEW_SCENARIO_ONLY
        .replace("FEAT", &feat)
        .replace("id: scn-b", "id: Bad_Id");
    assert_rejected_without_writing(&apply(&repo, input), 1, "invalid display ID");
}

#[test]
fn a_stored_scenario_whose_id_differs_from_the_file_name_is_a_structure_error() {
    let (repo, _, _) = with_scenario();
    let from = repo.path().join(".markharness/features/feat-a/scn-a.yml");
    fs::rename(
        &from,
        repo.path().join(".markharness/features/feat-a/other.yml"),
    )
    .unwrap();
    let run = repo.run(&["status"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("does not match the file name"),
        "{}",
        run.stderr
    );
}

#[test]
fn renaming_a_feature_moves_its_scenarios_and_keeps_uid_and_reviewed() {
    let (repo, feat, scn) = with_scenario();
    let path = ".markharness/features/feat-a/scn-a.yml";
    let reviewed = "reviewed:\n  by: bob\n  case_revision: 3a1e\n  feature_uid: \
                    01J8AAAAAAAAAAAAAAAAAAAAAA\n  feature_description: 5d1a\n  authored_by: ai\n";
    fs::write(
        repo.path().join(path),
        format!("{}{reviewed}", read(&repo, path)),
    )
    .unwrap();

    let run = apply(
        &repo,
        format!("features:\n  - uid: {feat}\n    id: feat-b\n"),
    );

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.diff()
            .removed
            .contains(&p(".markharness/features/feat-a"))
    );
    assert!(!repo.path().join(".markharness/features/feat-a").exists());
    let stored = read(&repo, ".markharness/features/feat-b/scn-a.yml");
    assert!(stored.starts_with(&format!("uid: {scn}\nid: scn-a\n")));
    assert!(stored.ends_with(reviewed), "{stored}");
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn removing_a_feature_that_still_has_scenarios_is_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let run = apply(&repo, format!("remove: [{feat}]\n"));
    assert_rejected_without_writing(&run, 1, "scn-a");
}

#[test]
fn removing_the_scenarios_in_the_same_input_lets_the_feature_go() {
    let (repo, feat, scn) = with_scenario();
    let run = apply(&repo, format!("remove: [{feat}, {scn}]\n"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(!repo.path().join(".markharness/features/feat-a").exists());
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn moving_the_scenarios_away_lets_the_feature_go() {
    let (repo, feat, scn) = with_scenario();
    let other = apply(
        &repo,
        "features:\n  - id: feat-b\n    title: t\n    authored_by: human\n    description: d\n    \
         satisfies: [req-a]\n    procedures:\n      prepare: [別の前提]\n",
    );
    let feat_b = uids_in(&other)[0].clone();
    let input = format!(
        "features:\n  - uid: {feat_b}\n    scenarios:\n      - uid: {scn}\nremove: [{feat}]\n"
    );

    let run = apply(&repo, input);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(!repo.path().join(".markharness/features/feat-a").exists());
    assert!(read(&repo, ".markharness/features/feat-b/scn-a.yml").contains(&scn));
}

#[test]
fn removing_a_scenario_deletes_its_file() {
    let (repo, _, scn) = with_scenario();
    let run = apply(&repo, format!("remove: [{scn}]\n"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        run.diff().removed,
        vec![p(".markharness/features/feat-a/scn-a.yml")]
    );
}

fn scenario_input(body: &str) -> String {
    format!(
        "features:\n  - uid: FEAT\n    scenarios:\n      - id: scn-b\n        title: t\n        \
         authored_by: human\n{body}"
    )
}

#[test]
fn empty_or_blank_steps_results_and_use_are_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let cases = [
        ("        steps: []\n        results: [x]\n", "`steps`"),
        ("        steps: [x]\n        results: []\n", "`results`"),
        ("        steps: ['']\n        results: [x]\n", "`steps`"),
        ("        steps: ['   ']\n        results: [x]\n", "`steps`"),
        ("        steps: [x]\n        results: ['  ']\n", "`results`"),
        (
            "        steps:\n          - use: ''\n        results: [x]\n",
            "empty name",
        ),
        (
            "        steps:\n          - use:\n        results: [x]\n",
            "empty name",
        ),
    ];
    for (body, needle) in cases {
        let input = scenario_input(body).replace("FEAT", &feat);
        assert_rejected_without_writing(&apply(&repo, input), 1, needle);
    }
}

#[test]
fn an_unknown_procedure_in_a_new_scenario_is_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let input = scenario_input("        steps:\n          - use: nothing\n        results: [x]\n")
        .replace("FEAT", &feat);
    assert_rejected_without_writing(&apply(&repo, input), 1, "use: nothing");
}

#[test]
fn reviewed_on_a_scenario_is_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let input = scenario_input("        steps: [x]\n        results: [x]\n        reviewed:\n")
        .replace("FEAT", &feat);
    assert_rejected_without_writing(&apply(&repo, input), 1, "reviewed");
}

#[test]
fn a_new_scenario_without_required_fields_is_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let input = scenario_input("        steps: [x]\n").replace("FEAT", &feat);
    assert_rejected_without_writing(&apply(&repo, input), 1, "`results` is required");
}

#[test]
fn a_scenario_uid_that_matches_nothing_is_rejected_without_writing() {
    let (repo, feat, _) = with_scenario();
    let input = format!(
        "features:\n  - uid: {feat}\n    scenarios:\n      - uid: {U1}\n        title: t\n"
    );
    assert_rejected_without_writing(&apply(&repo, input), 1, "no scenario has the UID");
}

#[test]
fn a_scenario_whose_id_is_feature_is_rejected_without_overwriting_the_feature_file() {
    let (repo, feat, _) = with_scenario();
    let input = NEW_SCENARIO_ONLY
        .replace("FEAT", &feat)
        .replace("id: scn-b", "id: feature");
    assert_rejected_without_writing(&apply(&repo, input), 1, "is reserved");
}

#[test]
fn reserved_display_ids_are_rejected_without_writing() {
    let repo = initialized();
    for id in ["feature", "con", "nul", "com1", "lpt0", "com9"] {
        let input = NEW_REQUIREMENT.replace("req-a", id);
        assert_rejected_without_writing(&apply(&repo, input), 1, "is reserved");
    }
}

#[test]
fn reserved_display_ids_are_rejected_for_features_and_scenarios() {
    let (repo, feat, _) = with_scenario();
    let feature = "features:\n  - id: aux\n    title: t\n    authored_by: human\n    description: d\n    \
                   satisfies: [req-a]\n";
    assert_rejected_without_writing(&apply(&repo, feature), 1, "is reserved");
    let scenario = NEW_SCENARIO_ONLY
        .replace("FEAT", &feat)
        .replace("id: scn-b", "id: prn");
    assert_rejected_without_writing(&apply(&repo, scenario), 1, "is reserved");
}

#[test]
fn a_display_id_that_only_contains_a_reserved_word_is_accepted() {
    let repo = initialized();
    for id in ["feature-a", "con-1", "com10", "xcon", "com"] {
        let run = apply(&repo, NEW_REQUIREMENT.replace("req-a", id));
        assert_eq!(run.code, 0, "{id}: {}", run.stderr);
    }
}

#[test]
fn a_stored_requirement_with_a_reserved_id_is_a_structure_error() {
    let repo = initialized();
    let uid = issued_uid(&apply(&repo, NEW_REQUIREMENT));
    let text = read(&repo, ".markharness/requirements/req-a.yml").replace("id: req-a", "id: nul");
    fs::write(repo.path().join(".markharness/requirements/nul.yml"), text).unwrap();
    fs::remove_file(repo.path().join(".markharness/requirements/req-a.yml")).unwrap();
    let run = repo.run(&["status"]);
    assert_eq!(run.code, 1, "{uid}");
    assert!(run.stderr.contains("is reserved"), "{}", run.stderr);
}

#[test]
fn a_stored_feature_directory_with_a_reserved_name_is_a_structure_error_not_a_panic() {
    let (repo, _, _) = with_scenario();
    let from = repo.path().join(".markharness/features/feat-a");
    fs::rename(&from, repo.path().join(".markharness/features/con")).unwrap();
    let run = repo.run(&["status"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(
        run.stderr.trim_end(),
        "structure error: .markharness/features/con/feature.yml: display ID \"con\" is reserved",
    );
}

#[test]
fn an_unreadable_feature_is_one_structure_error_without_errors_for_its_scenarios() {
    let (repo, _, _) = with_scenario();
    fs::write(
        repo.path().join(".markharness/features/feat-a/feature.yml"),
        "uid: x\n",
    )
    .unwrap();
    let run = repo.run(&["status"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(
        run.stderr.trim_end(),
        "structure error: .markharness/features/feat-a/feature.yml: \
         invalid UID \"x\": expected a 26-character uppercase ULID",
    );
}

#[test]
fn a_statement_without_a_title_is_rejected() {
    const NEEDLE: &str = "`statement` requires `title`";
    let repo = initialized();
    let input = "requirements:\n  - {id: req-a, status: accepted, origin: o, statement: s}\n";
    assert_rejected_without_writing(&apply(&repo, input), 1, NEEDLE);

    let input =
        "requirements:\n  - {id: req-a, status: accepted, origin: o, title: 題, statement: s}\n";
    assert_eq!(apply(&repo, input).code, 0);
    let file = ".markharness/requirements/req-a.yml";
    let stored = read(&repo, file);
    fs::write(repo.path().join(file), stored.replace("title: 題\n", "")).unwrap();
    assert_rejected_without_writing(&repo.run(&["status"]), 1, NEEDLE);
}

#[test]
fn a_title_together_with_a_source_is_rejected() {
    const NEEDLE: &str = "`title` is not allowed with `source`";
    let repo = with_strictdoc();
    let input = format!("{}    title: 題\n", source_input(MID_A));
    assert_rejected_without_writing(&apply(&repo, input), 1, NEEDLE);

    let uid = issued_uid(&apply(&repo, source_input(MID_A)));
    let update = format!("requirements:\n  - uid: {uid}\n    title: 題\n");
    assert_rejected_without_writing(&apply(&repo, update), 1, NEEDLE);

    let file = ".markharness/requirements/req-a.yml";
    let stored = read(&repo, file);
    fs::write(repo.path().join(file), format!("{stored}title: 題\n")).unwrap();
    assert_rejected_without_writing(&repo.run(&["status"]), 1, NEEDLE);
}
