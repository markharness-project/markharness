mod common;

use std::fs;
use std::path::Path;

use common::{Diff, Repo, Run};

const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";
const U2: &str = "01J8BBBBBBBBBBBBBBBBBBBBBB";
const U3: &str = "01J8CCCCCCCCCCCCCCCCCCCCCC";

fn initialized() -> Repo {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    repo
}

fn write(repo: &Repo, rel: &str, content: impl AsRef<[u8]>) {
    let path = repo.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn requirement(uid: &str, id: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\nstatus: accepted\norigin: https://example.com/issues/1\n\
         statement: |\n  本文\n"
    )
}

fn feature(uid: &str, id: &str, satisfies: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\ntitle: 題名\nauthored_by: human\ndescription: |\n  仕様\n\
         satisfies: {satisfies}\n"
    )
}

fn valid_workspace() -> Repo {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    repo
}

fn status(repo: &Repo) -> Run {
    repo.run(&["status"])
}

fn assert_structure_error(run: &Run, needle: &str) {
    assert_eq!(run.code, 1, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(
        run.stderr.contains(needle),
        "{needle:?} が無い: {}",
        run.stderr
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn status_of_valid_workspace_exits_zero_and_writes_nothing() {
    let repo = valid_workspace();
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn status_of_freshly_initialized_workspace_exits_zero() {
    let repo = initialized();
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn status_without_managed_directory_asks_for_init() {
    let repo = Repo::new();
    let run = status(&repo);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("init"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn managed_directory_only_in_a_parent_does_not_count() {
    let repo = initialized();
    fs::create_dir_all(repo.path().join("sub")).unwrap();
    let run = repo.run_in(Path::new("sub"), &["status"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("init"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn unknown_schema_version_asks_for_init() {
    let repo = initialized();
    write(&repo, ".markharness/config.yml", "schema_version: 99\n");
    let run = status(&repo);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("schema_version"),
        "stderr: {}",
        run.stderr
    );
    assert!(run.stderr.contains("init"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn missing_config_asks_for_init() {
    let repo = initialized();
    fs::remove_file(repo.path().join(".markharness/config.yml")).unwrap();
    let run = status(&repo);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("init"), "stderr: {}", run.stderr);
}

#[test]
fn missing_subdirectory_is_a_read_failure() {
    let repo = initialized();
    fs::remove_dir_all(repo.path().join(".markharness/requirements")).unwrap();
    let run = status(&repo);
    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("requirements"),
        "stderr: {}",
        run.stderr
    );
}

#[test]
fn feature_with_empty_satisfies_is_a_structure_error() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", "[]"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "features/feat-a/feature.yml");
}

#[test]
fn requirement_id_differing_from_file_name() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U3, "req-c"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-b.yml");
}

#[test]
fn feature_id_differing_from_directory_name() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-b/feature.yml",
        feature(U3, "feat-c", &format!("[{U1}]")),
    );
    let run = status(&repo);
    assert_structure_error(&run, "features/feat-b/feature.yml");
}

#[test]
fn same_display_id_in_two_files_is_a_structure_error() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U3, "req-a"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-b.yml");
}

#[test]
fn same_uid_across_requirement_and_feature() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U1, "feat-a", &format!("[{U1}]")),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
    assert!(
        run.stderr.contains("features/feat-a/feature.yml"),
        "stderr: {}",
        run.stderr
    );
}

#[test]
fn same_uid_between_two_requirements() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U1, "req-b"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-b.yml");
}

#[test]
fn display_id_violating_the_format_in_a_requirement() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "Req_A"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn display_id_violating_the_format_in_a_feature() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat--a", &format!("[{U1}]")),
    );
    let run = status(&repo);
    assert_structure_error(&run, "features/feat-a/feature.yml");
}

#[test]
fn unknown_field_is_a_structure_error() {
    let repo = valid_workspace();
    let mut text = requirement(U1, "req-a");
    text.push_str("extra: 1\n");
    write(&repo, ".markharness/requirements/req-a.yml", text);
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn missing_required_field_is_a_structure_error() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        format!("uid: {U2}\nid: feat-a\n"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "features/feat-a/feature.yml");
}

#[test]
fn malformed_uid_is_a_structure_error() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement("not-a-ulid", "req-a"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn uid_that_overflows_128_bits_is_a_structure_error() {
    let repo = valid_workspace();
    for bad in [
        "81J8AAAAAAAAAAAAAAAAAAAAAA",
        "01J8AAAAAAAAAAAAAAAAAAAAAI",
        "01J8aAAAAAAAAAAAAAAAAAAAAA",
    ] {
        write(
            &repo,
            ".markharness/requirements/req-a.yml",
            requirement(bad, "req-a"),
        );
        assert_structure_error(&status(&repo), "requirements/req-a.yml");
    }
}

#[test]
fn broken_yaml_is_a_structure_error() {
    let repo = valid_workspace();
    write(&repo, ".markharness/requirements/req-a.yml", "uid: [\n");
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn all_structure_errors_are_reported_together() {
    let repo = valid_workspace();
    write(&repo, ".markharness/requirements/req-a.yml", "uid: [\n");
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", "[]"),
    );
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
    assert!(
        run.stderr.contains("features/feat-a/feature.yml"),
        "stderr: {}",
        run.stderr
    );
}

#[test]
fn requirement_needs_exactly_one_of_statement_and_source() {
    let repo = valid_workspace();
    let both = format!("{}source:\n  mid: abc\n", requirement(U1, "req-a"));
    write(&repo, ".markharness/requirements/req-a.yml", both);
    assert_structure_error(&status(&repo), "requirements/req-a.yml");

    let neither = format!("uid: {U1}\nid: req-a\nstatus: accepted\norigin: x\n");
    write(&repo, ".markharness/requirements/req-a.yml", neither);
    assert_structure_error(&status(&repo), "requirements/req-a.yml");
}

#[test]
fn stored_feature_with_reviewed_is_readable() {
    let repo = valid_workspace();
    let text = format!(
        "{}reviewed:\n  by: alice\n  description: aaaa\n  requirements:\n    {U1}: bbbb\n  authored_by: human\n",
        feature(U2, "feat-a", &format!("[{U1}]"))
    );
    write(&repo, ".markharness/features/feat-a/feature.yml", text);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

#[test]
fn utf16_with_bom_is_rejected_as_not_utf8() {
    let repo = valid_workspace();
    let mut bytes = vec![0xFF, 0xFE];
    for unit in requirement(U1, "req-a").encode_utf16() {
        bytes.extend(unit.to_le_bytes());
    }
    write(&repo, ".markharness/requirements/req-a.yml", bytes);
    let run = status(&repo);
    assert_structure_error(&run, "UTF-8");
    assert!(
        run.stderr.contains("requirements/req-a.yml"),
        "stderr: {}",
        run.stderr
    );
}

#[test]
fn invalid_utf8_bytes_are_rejected_as_not_utf8() {
    let repo = valid_workspace();
    let mut bytes = requirement(U1, "req-a").into_bytes();
    bytes.extend([0xFF, 0xFE, 0x80, b'\n']);
    write(&repo, ".markharness/requirements/req-a.yml", bytes);
    let run = status(&repo);
    assert_structure_error(&run, "UTF-8");
}

#[test]
fn bom_after_the_start_is_a_structure_error() {
    let repo = valid_workspace();
    let text = requirement(U1, "req-a").replace("origin:", "origin: \u{FEFF}");
    write(&repo, ".markharness/requirements/req-a.yml", text);
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn second_bom_at_the_start_is_a_structure_error() {
    let repo = valid_workspace();
    let mut bytes = vec![0xEF, 0xBB, 0xBF, 0xEF, 0xBB, 0xBF];
    bytes.extend(requirement(U1, "req-a").into_bytes());
    write(&repo, ".markharness/requirements/req-a.yml", bytes);
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn leading_bom_is_skipped_once() {
    let repo = valid_workspace();
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend(requirement(U1, "req-a").into_bytes());
    write(&repo, ".markharness/requirements/req-a.yml", bytes);
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend(feature(U2, "feat-a", &format!("[{U1}]")).into_bytes());
    write(&repo, ".markharness/features/feat-a/feature.yml", bytes);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn files_with_non_matching_names_are_ignored_unread() {
    let repo = valid_workspace();
    let garbage = b"\xFF\xFE not yaml: [".to_vec();
    write(&repo, ".markharness/requirements/notes.txt", &garbage);
    write(&repo, ".markharness/requirements/Bad Name.yml", &garbage);
    write(&repo, ".markharness/requirements/Upper.yml", &garbage);
    write(&repo, ".markharness/requirements/req-a.yml.bak", &garbage);
    write(&repo, ".markharness/features/stray.yml", &garbage);
    write(&repo, ".markharness/features/Bad_Dir/feature.yml", &garbage);
    write(&repo, ".markharness/features/feat-a/Other.yml", &garbage);
    write(&repo, ".markharness/features/feat-a/.keep", "");
    write(&repo, ".markharness/features/empty-dir/readme.md", &garbage);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

fn requirement_with(uid: &str, id: &str, status: &str, unknowns: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\nstatus: {status}\norigin: https://example.com/issues/1\n\
         statement: |\n  本文\n{unknowns}"
    )
}

fn line_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} が無い: {text}"))
}

#[test]
fn feature_referencing_a_missing_requirement_is_dangling() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    let run = repo.run(&["status", "--fail-on", "dangling"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert!(run.stdout.contains("dangling"), "stdout: {}", run.stdout);
    assert!(run.stdout.contains("feat-a"), "stdout: {}", run.stdout);
    assert!(
        run.stdout.contains(U1),
        "理由に参照先 UID が無い: {}",
        run.stdout
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn feature_referencing_a_rejected_requirement_is_dangling() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement_with(U1, "req-a", "rejected", ""),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    let run = repo.run(&["status", "--fail-on", "dangling"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert!(run.stdout.contains("rejected"), "stdout: {}", run.stdout);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn dangling_does_not_stop_without_fail_on() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run.stdout.contains("dangling"), "stdout: {}", run.stdout);
}

#[test]
fn only_the_missing_reference_is_dangling() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-b/feature.yml",
        feature(U3, "feat-b", &format!("[{U1}, 01J8DDDDDDDDDDDDDDDDDDDDDD]")),
    );
    let run = repo.run(&["status", "--fail-on", "dangling"]);
    assert_eq!(run.code, 1);
    assert!(run.stdout.contains("01J8DDDDDDDDDDDDDDDDDDDDDD"));
    let feat_a = run.stdout.lines().find(|l| l.contains("feat-a")).unwrap();
    assert!(!feat_a.contains("dangling"), "stdout: {}", run.stdout);
}

#[test]
fn accepted_requirement_without_feature_is_unsatisfied() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    let run = repo.run(&["status", "--fail-on", "unsatisfied"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert!(run.stdout.contains("unsatisfied"), "stdout: {}", run.stdout);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn unsatisfied_does_not_stop_without_fail_on() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run.stdout.contains("unsatisfied"), "stdout: {}", run.stdout);
}

#[test]
fn proposed_and_rejected_requirements_are_not_unsatisfied() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement_with(U1, "req-a", "proposed", ""),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement_with(U2, "req-b", "rejected", ""),
    );
    let run = repo.run(&["status", "--fail-on", "unsatisfied"]);
    assert_eq!(run.code, 0, "stdout: {}", run.stdout);
    assert!(
        !run.stdout.contains("unsatisfied"),
        "stdout: {}",
        run.stdout
    );
}

#[test]
fn satisfied_requirement_passes_fail_on() {
    let repo = valid_workspace();
    let run = repo.run(&["status", "--fail-on", "unsatisfied,dangling"]);
    assert_eq!(run.code, 0, "stdout: {}", run.stdout);
}

#[test]
fn accepted_with_unknowns_is_shown_and_never_stops() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement_with(U1, "req-a", "accepted", "unknowns:\n  - 未決の点\n"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    let run = repo.run(&["status", "--fail-on", "unsatisfied,dangling"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains("accepted_with_unknowns"),
        "stdout: {}",
        run.stdout
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn proposed_requirement_with_unknowns_is_not_shown() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement_with(U1, "req-a", "proposed", "unknowns:\n  - 未決の点\n"),
    );
    let run = status(&repo);
    assert_eq!(run.code, 0);
    assert!(!run.stdout.contains("accepted_with_unknowns"));
}

#[test]
fn accepted_with_unknowns_cannot_be_a_fail_on_state() {
    let repo = initialized();
    let run = repo.run(&["status", "--fail-on", "accepted_with_unknowns"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("accepted_with_unknowns"));
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn fail_on_with_unknown_state_name_is_rejected_with_2() {
    let repo = valid_workspace();
    let run = repo.run(&["status", "--fail-on", "nonsense"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("nonsense"), "stderr: {}", run.stderr);
}

#[test]
fn rejection_takes_precedence_over_structure_errors() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "other-id"),
    );
    let run = repo.run(&["status", "--fail-on", "nonsense"]);
    assert_eq!(run.code, 2, "stderr: {}", run.stderr);
}

#[test]
fn deleting_requirement_and_all_its_features_leaves_no_judgment() {
    let repo = initialized();
    let run = repo.run(&["status", "--fail-on", "unsatisfied,dangling"]);
    assert_eq!(run.code, 0, "stdout: {}", run.stdout);
    for state in ["dangling", "unsatisfied", "suspect", "unreviewed"] {
        assert!(!run.stdout.contains(state), "stdout: {}", run.stdout);
    }
}

#[test]
fn features_with_a_state_are_listed_under_their_requirement_with_reason() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement_with(U1, "req-a", "rejected", ""),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U3, "req-b"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let out = &run.stdout;
    let req_a = line_of(out, "req-a");
    let feat = line_of(out, "feat-a");
    let req_b = line_of(out, "req-b");
    assert!(req_a < feat && feat < req_b, "stdout: {out}");
    let reason_line = out.lines().nth(feat).unwrap();
    assert!(
        reason_line.contains("dangling") && reason_line.contains("rejected"),
        "理由が無い: {out}"
    );
}

const MID_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// StrictDoc の文書。`MID_A` を持つ要求が1件ある。
fn strictdoc_fixture(repo: &Repo) {
    write(
        repo,
        "docs/req.sdoc",
        format!(
            "[DOCUMENT]\nTITLE: Fixture\nOPTIONS:\n  ENABLE_MID: True\n\n\
             [REQUIREMENT]\nMID: {MID_A}\nSTATEMENT: 本文A\n"
        ),
    );
}

fn source_requirement(uid: &str, id: &str, mid: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\nstatus: accepted\norigin: https://example.com/issues/1\n\
         source:\n  mid: {mid}\n"
    )
}

fn with_source(mid: &str) -> Repo {
    let repo = initialized();
    strictdoc_fixture(&repo);
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        source_requirement(U1, "req-a", mid),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    repo
}

#[test]
fn unique_mid_is_resolved_without_writing_anything() {
    let repo = with_source(MID_A);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn mid_not_in_strictdoc_is_a_structure_error() {
    let repo = with_source("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
    assert!(run.stderr.contains("not found"), "stderr: {}", run.stderr);
}

#[test]
fn strictdoc_not_runnable_exits_with_2() {
    let repo = with_source(MID_A);
    let empty = tempfile::tempdir().unwrap();
    let run = repo.run_with_path(empty.path(), &["status"]);
    assert_eq!(run.code, 2, "stderr: {}", run.stderr);
    assert!(run.stderr.contains("strictdoc"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn strictdoc_is_not_run_without_source_requirements() {
    let repo = valid_workspace();
    let empty = tempfile::tempdir().unwrap();
    let run = repo.run_with_path(empty.path(), &["status"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

// ---- Scenario の判定 ----

const U4: &str = "01J8DDDDDDDDDDDDDDDDDDDDDD";
const U5: &str = "01J8EEEEEEEEEEEEEEEEEEEEEE";
const U6: &str = "01J8FFFFFFFFFFFFFFFFFFFFFF";

// 次の値は、Python で、L3 の JSON 形式から独立に求めた。
const STATEMENT_HASH: &str = "6b2676d80da84264c9c704f58ab4ba961651f6e4de14d639e54431c44fd5da8e";
const DESC_HASH: &str = "32cd23cee2f2d8d54593e253c54fc78cbf9e46a1de5f783a04fa554252e1d35b";
const OTHER_DESC_HASH: &str = "30b9a0097c20e2dc34268d4f95a1875ee5b0e92150853806be7ac3cb1da91ad6";
// steps: ["操作"]、results: ["結果"]
const CASE: &str = "07d7c8e88a6cca7974102324e262926191548b501d06fa9e25bc74f0b0961f96";
// steps: ["準備", "操作"]、results: ["結果"]
const CASE_WITH_PROCEDURE: &str =
    "8e3356bb0eee56e27c037068d98c35f4f742ca31d0a419ddf9a7b93454df0ce0";

/// 確認済みの Feature。`procedures` は YAML の断片(空なら無し)。
fn reviewed_feature(
    uid: &str,
    id: &str,
    description: &str,
    description_hash: &str,
    procedures: &str,
) -> String {
    format!(
        "uid: {uid}\nid: {id}\ntitle: 題名\nauthored_by: human\ndescription: |\n  {description}\n\
         satisfies: [{U1}]\n{procedures}reviewed:\n  by: alice\n  description: {description_hash}\n  \
         requirements:\n    {U1}: {STATEMENT_HASH}\n  authored_by: human\n"
    )
}

struct Sc<'a> {
    uid: &'a str,
    id: &'a str,
    authored_by: &'a str,
    steps: &'a str,
    results: &'a str,
    /// 確認した時点の case_revision。None なら未確認。
    case_revision: Option<&'a str>,
    feature_uid: &'a str,
    feature_description: &'a str,
    reviewed_authored_by: &'a str,
    /// 確認時に manual の Binding があったか。
    reviewed_manual: bool,
}

impl<'a> Sc<'a> {
    fn reviewed(uid: &'a str, id: &'a str) -> Self {
        Sc {
            uid,
            id,
            authored_by: "human",
            steps: "- 操作",
            results: "- 結果",
            case_revision: Some(CASE),
            feature_uid: U2,
            feature_description: DESC_HASH,
            reviewed_authored_by: "human",
            reviewed_manual: false,
        }
    }

    fn yaml(&self) -> String {
        let mut out = format!(
            "uid: {}\nid: {}\ntitle: 題名\nauthored_by: {}\nsteps:\n{}\nresults:\n{}\n",
            self.uid, self.id, self.authored_by, self.steps, self.results
        );
        if let Some(case_revision) = self.case_revision {
            out += &format!(
                "reviewed:\n  by: alice\n  case_revision: {case_revision}\n  feature_uid: {}\n  \
                 feature_description: {}\n  authored_by: {}\n",
                self.feature_uid, self.feature_description, self.reviewed_authored_by
            );
            if self.reviewed_manual {
                out += "  binding:\n    mode: manual\n";
            }
        }
        out
    }

    fn write_to(&self, repo: &Repo, feature_id: &str) {
        write(
            repo,
            &format!(".markharness/features/{feature_id}/{}.yml", self.id),
            self.yaml(),
        );
    }
}

/// 要求と、確認済みの Feature `feat-a`(U2、説明は「仕様」)だけの作業ツリー。
fn scenario_workspace() -> Repo {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        reviewed_feature(U2, "feat-a", "仕様", DESC_HASH, ""),
    );
    repo
}

fn guarantee(repo: &Repo, feature_id: &str, uid: &str, id: &str, feature_uid: &str) {
    let sc = Sc {
        feature_uid,
        reviewed_manual: true,
        ..Sc::reviewed(uid, id)
    };
    sc.write_to(repo, feature_id);
    let run = repo.run(&["bind", uid, "--mode", "manual"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

fn has_line(run: &Run, line: &str) -> bool {
    run.stdout.lines().any(|l| l == line)
}

/// 行から ` [<UID>]` を除く。
fn without_uid(text: &str) -> String {
    match (text.find(" ["), text.find(']')) {
        (Some(open), Some(close)) => format!("{}{}", &text[..open], &text[close + 1..]),
        _ => text.to_string(),
    }
}

fn without_kind(text: &str) -> String {
    ["undeclared", "manual", "automated"]
        .iter()
        .fold(text.to_string(), |t, kind| {
            t.replacen(&format!(" ({kind})"), "", 1)
        })
}

/// 括弧書きの理由(入れ子を含む)を、直前の空白ごと除く。
fn without_reasons(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' if depth == 0 && chars.peek() == Some(&'(') => {}
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// Feature の下に字下げして並ぶ Scenario の行を、`<feature>/<scenario>[: <状態>]` に直したもの(UID は除く)。
/// 状態の理由(括弧書き)も除く。
fn scenario_lines(run: &Run) -> Vec<String> {
    let mut feature = String::new();
    let mut out = Vec::new();
    for line in run.stdout.lines() {
        if let Some(rest) = line.strip_prefix("    scenario ") {
            let row = without_kind(&without_uid(rest));
            let row = without_reasons(&row);
            out.push(format!("{feature}/{row}"));
        } else if let Some(rest) = line.strip_prefix("  feature ") {
            let row = without_uid(rest);
            feature = row.split(':').next().unwrap_or(&row).to_string();
        }
    }
    out
}

fn has_scenario(run: &Run, line: &str) -> bool {
    scenario_lines(run).iter().any(|l| l == line)
}

/// Scenario に判定状態が付いていない(Feature が出る場合は、Scenario は状態なしで並ぶ)。
fn no_scenario_state(run: &Run) -> bool {
    scenario_lines(run).iter().all(|l| !l.contains(':'))
}

fn no_scenario_line(run: &Run) -> bool {
    scenario_lines(run).is_empty()
}

#[test]
fn a_scenario_matching_its_review_has_no_state() {
    let repo = scenario_workspace();
    Sc::reviewed(U4, "sc-a").write_to(&repo, "feat-a");
    let run = repo.run(&["status", "--fail-on", "unreviewed,suspect"]);
    assert_eq!(run.code, 0, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(no_scenario_line(&run), "{}", run.stdout);
}

#[test]
fn a_scenario_never_reviewed_is_unreviewed_and_stops_fail_on() {
    let repo = scenario_workspace();
    let sc = Sc {
        case_revision: None,
        ..Sc::reviewed(U4, "sc-a")
    };
    sc.write_to(&repo, "feat-a");
    let run = repo.run(&["status", "--fail-on", "unreviewed"]);
    assert_eq!(run.code, 1, "{}", run.stdout);
    assert!(
        has_scenario(&run, "feat-a/sc-a: unreviewed"),
        "{}",
        run.stdout
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn changing_the_feature_description_makes_its_scenarios_suspect() {
    let repo = scenario_workspace();
    Sc::reviewed(U4, "sc-a").write_to(&repo, "feat-a");
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        reviewed_feature(U2, "feat-a", "直した仕様", DESC_HASH, ""),
    );
    let run = repo.run(&["status", "--fail-on", "suspect"]);
    assert_eq!(run.code, 1, "{}", run.stdout);
    assert!(has_scenario(&run, "feat-a/sc-a: suspect"), "{}", run.stdout);
}

#[test]
fn changing_steps_or_results_makes_the_scenario_unreviewed() {
    for (steps, results) in [("- 別の操作", "- 結果"), ("- 操作", "- 別の結果")] {
        let repo = scenario_workspace();
        let sc = Sc {
            steps,
            results,
            ..Sc::reviewed(U4, "sc-a")
        };
        sc.write_to(&repo, "feat-a");
        let run = repo.run(&["status", "--fail-on", "unreviewed"]);
        assert_eq!(run.code, 1, "{}", run.stdout);
        assert!(
            has_scenario(&run, "feat-a/sc-a: unreviewed"),
            "{}",
            run.stdout
        );
        assert!(
            run.stdout
                .contains("unreviewed (the steps or results differ from the reviewed ones)"),
            "{}",
            run.stdout
        );
    }
}

#[test]
fn renaming_only_the_display_id_of_a_scenario_leaves_no_state() {
    let repo = scenario_workspace();
    Sc::reviewed(U4, "sc-b").write_to(&repo, "feat-a");
    let run = repo.run(&["status", "--fail-on", "unreviewed,suspect"]);
    assert_eq!(run.code, 0, "{}", run.stdout);
    assert!(no_scenario_line(&run), "{}", run.stdout);
}

fn second_feature_for_move(repo: &Repo, description: &str, description_hash: &str) {
    write(
        repo,
        ".markharness/features/feat-b/feature.yml",
        reviewed_feature(U3, "feat-b", description, description_hash, ""),
    );
}

#[test]
fn moving_a_scenario_to_a_feature_with_the_same_description_makes_it_unreviewed() {
    let repo = scenario_workspace();
    second_feature_for_move(&repo, "仕様", DESC_HASH);
    Sc::reviewed(U4, "sc-a").write_to(&repo, "feat-b");
    let run = repo.run(&["status"]);
    assert!(
        has_scenario(&run, "feat-b/sc-a: unreviewed"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains("unreviewed (the feature differs from the reviewed one)"),
        "{}",
        run.stdout
    );
}

#[test]
fn moving_a_scenario_to_a_feature_with_another_description_makes_it_unreviewed_and_suspect() {
    let repo = scenario_workspace();
    second_feature_for_move(&repo, "別の仕様", OTHER_DESC_HASH);
    Sc::reviewed(U4, "sc-a").write_to(&repo, "feat-b");
    let run = repo.run(&["status"]);
    assert!(
        has_scenario(&run, "feat-b/sc-a: unreviewed, suspect"),
        "{}",
        run.stdout
    );
}

#[test]
fn changing_a_procedure_makes_only_the_scenarios_using_it_unreviewed() {
    let repo = scenario_workspace();
    let feature = |step: &str| {
        reviewed_feature(
            U2,
            "feat-a",
            "仕様",
            DESC_HASH,
            &format!("procedures:\n  prep:\n  - {step}\n"),
        )
    };
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature("準備"),
    );
    let using = Sc {
        steps: "- use: prep\n- 操作",
        case_revision: Some(CASE_WITH_PROCEDURE),
        ..Sc::reviewed(U4, "sc-a")
    };
    using.write_to(&repo, "feat-a");
    Sc::reviewed(U5, "sc-b").write_to(&repo, "feat-a");
    let run = repo.run(&["status", "--fail-on", "unreviewed,suspect"]);
    assert_eq!(run.code, 0, "{}", run.stdout);
    assert!(no_scenario_line(&run), "{}", run.stdout);

    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature("準備2"),
    );
    let run = repo.run(&["status"]);
    assert!(
        has_scenario(&run, "feat-a/sc-a: unreviewed"),
        "{}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("sc-b"),
        "状態のない Scenario が出ている: {}",
        run.stdout
    );
}

#[test]
fn rows_carry_a_kind_and_only_reviewable_rows_carry_a_uid() {
    let repo = scenario_workspace();
    let sc = Sc {
        case_revision: None,
        ..Sc::reviewed(U4, "sc-a")
    };
    sc.write_to(&repo, "feat-a");
    // 未確認の Feature(unreviewed)と、拒否された要求を参照する確認済みの Feature(dangling だけ)。
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement_with(U5, "req-b", "rejected", ""),
    );
    write(
        &repo,
        ".markharness/features/feat-b/feature.yml",
        reviewed_feature(U3, "feat-b", "仕様", DESC_HASH, "")
            .replace(&format!("satisfies: [{U1}]"), &format!("satisfies: [{U5}]"))
            .replace(
                &format!("{U1}: {STATEMENT_HASH}"),
                &format!("{U5}: {STATEMENT_HASH}"),
            ),
    );
    let run = status(&repo);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(
        has_line(
            &run,
            &format!(
                "  feature feat-a [{U2}]: unreviewed, unguaranteed (no verification declared for scenario {U4})"
            )
        ),
        "{}",
        run.stdout
    );
    assert!(
        has_line(
            &run,
            &format!("    scenario sc-a (undeclared) [{U4}]: unreviewed (not reviewed)")
        ),
        "{}",
        run.stdout
    );
    let dangling_only = run
        .stdout
        .lines()
        .find(|l| l.starts_with("  feature feat-b"))
        .unwrap_or_else(|| panic!("{}", run.stdout));
    assert!(
        dangling_only.contains("dangling") && !dangling_only.contains(U3),
        "{}",
        run.stdout
    );
}

#[test]
fn a_feature_with_only_scenario_states_is_listed_without_uid() {
    let repo = scenario_workspace();
    let sc = Sc {
        case_revision: None,
        ..Sc::reviewed(U4, "sc-a")
    };
    sc.write_to(&repo, "feat-a");
    guarantee(&repo, "feat-a", U5, "sc-b", U2);
    repo.run(&["bind", U4, "--mode", "manual"]);
    second_feature_for_move(&repo, "仕様", DESC_HASH);
    guarantee(&repo, "feat-b", U6, "sc-c", U3);
    let run = status(&repo);
    assert!(has_line(&run, "  feature feat-a"), "{}", run.stdout);
    assert!(
        has_line(
            &run,
            &format!("    scenario sc-a (manual) [{U4}]: unreviewed (not reviewed)")
        ),
        "{}",
        run.stdout
    );
    assert!(!run.stdout.contains("sc-b"), "{}", run.stdout);
    assert!(!run.stdout.contains("feat-b"), "{}", run.stdout);
}

#[test]
fn a_suspect_scenario_carries_its_reason() {
    let repo = scenario_workspace();
    Sc::reviewed(U4, "sc-a").write_to(&repo, "feat-a");
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        reviewed_feature(U2, "feat-a", "直した仕様", DESC_HASH, ""),
    );
    let run = status(&repo);
    assert!(
        has_line(
            &run,
            &format!(
                "    scenario sc-a (undeclared) [{U4}]: suspect (the description of the feature differs from the reviewed one)"
            )
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn changing_the_requirement_statement_does_not_change_a_scenario() {
    let repo = scenario_workspace();
    Sc::reviewed(U4, "sc-a").write_to(&repo, "feat-a");
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a").replace("本文", "新しい本文"),
    );
    let run = repo.run(&["status"]);
    assert!(no_scenario_state(&run), "{}", run.stdout);
}

#[test]
fn rewriting_authored_by_of_a_scenario_makes_it_unreviewed() {
    let repo = scenario_workspace();
    let sc = Sc {
        authored_by: "ai",
        reviewed_authored_by: "ai",
        ..Sc::reviewed(U4, "sc-a")
    };
    sc.write_to(&repo, "feat-a");
    let run = repo.run(&["status", "--fail-on", "unreviewed"]);
    assert_eq!(run.code, 0, "{}", run.stdout);
    let rewritten = Sc {
        authored_by: "human",
        ..sc
    };
    rewritten.write_to(&repo, "feat-a");
    let run = repo.run(&["status", "--fail-on", "unreviewed"]);
    assert_eq!(run.code, 1, "{}", run.stdout);
    assert!(
        has_scenario(&run, "feat-a/sc-a: unreviewed"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains("unreviewed (authored_by differs from the reviewed one)"),
        "{}",
        run.stdout
    );
}

fn requirement_lines(run: &Run) -> Vec<&str> {
    run.stdout
        .lines()
        .filter(|l| {
            !l.starts_with(' ')
                && !l.starts_with("Listed ")
                && !l.starts_with("Manual verification")
                && !l.starts_with('(')
        })
        .collect()
}

#[test]
fn requirements_without_a_state_are_not_listed_and_the_footer_counts() {
    let repo = scenario_workspace();
    guarantee(&repo, "feat-a", U4, "sc-ok", U2);
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement_with(U3, "req-b", "proposed", ""),
    );
    write(
        &repo,
        ".markharness/requirements/req-c.yml",
        requirement(U5, "req-c"),
    );
    let run = status(&repo);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        requirement_lines(&run),
        vec!["req-c [unsatisfied]"],
        "{}",
        run.stdout
    );
    assert!(
        has_line(&run, "Listed 1 of 3 requirements."),
        "{}",
        run.stdout
    );
}

#[test]
fn the_footer_is_printed_when_nothing_is_listed() {
    let repo = scenario_workspace();
    guarantee(&repo, "feat-a", U4, "sc-ok", U2);
    let run = status(&repo);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout.lines().next(),
        Some("Listed 0 of 1 requirements."),
        "{}",
        run.stdout
    );
}

#[test]
fn accepted_with_unknowns_is_listed() {
    let repo = scenario_workspace();
    guarantee(&repo, "feat-a", U4, "sc-ok", U2);
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement_with(U1, "req-a", "accepted", "unknowns:\n  - 未決の点\n"),
    );
    let run = status(&repo);
    assert_eq!(
        requirement_lines(&run),
        vec!["req-a [accepted_with_unknowns]"],
        "{}",
        run.stdout
    );
}

#[test]
fn a_requirement_with_a_feature_to_list_is_listed_without_a_state() {
    let repo = valid_workspace();
    let run = status(&repo);
    assert_eq!(requirement_lines(&run), vec!["req-a"], "{}", run.stdout);
    assert!(
        has_line(
            &run,
            &format!("  feature feat-a [{U2}]: unreviewed, unguaranteed (no scenario)")
        ),
        "{}",
        run.stdout
    );
    assert!(has_line(&run, "Listed 1 of 1 requirements."));
}

#[test]
fn a_missing_requirement_is_in_neither_count() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/features/feat-b/feature.yml",
        feature(U3, "feat-b", "[01J8DDDDDDDDDDDDDDDDDDDDDD]"),
    );
    let run = status(&repo);
    assert!(
        run.stdout
            .contains("(missing requirement 01J8DDDDDDDDDDDDDDDDDDDDDD)"),
        "{}",
        run.stdout
    );
    assert!(
        has_line(&run, "Listed 1 of 1 requirements."),
        "{}",
        run.stdout
    );
}
