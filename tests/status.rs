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
fn ac_062_status_without_managed_directory_asks_for_init() {
    let repo = Repo::new();
    let run = status(&repo);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("init"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_062_managed_directory_only_in_a_parent_does_not_count() {
    let repo = initialized();
    fs::create_dir_all(repo.path().join("sub")).unwrap();
    let run = repo.run_in(Path::new("sub"), &["status"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("init"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_062_unknown_schema_version_asks_for_init() {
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
fn ac_062_missing_config_asks_for_init() {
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
fn ac_018_feature_with_empty_satisfies_is_a_structure_error() {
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
fn ac_037_requirement_id_differing_from_file_name() {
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
fn ac_037_feature_id_differing_from_directory_name() {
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
fn ac_037_same_display_id_in_two_files_is_a_structure_error() {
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
fn ac_071_same_uid_across_requirement_and_feature() {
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
fn ac_071_same_uid_between_two_requirements() {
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
fn ac_037_display_id_violating_the_format_in_a_requirement() {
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
fn ac_037_display_id_violating_the_format_in_a_feature() {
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
fn ac_040_unknown_field_is_a_structure_error() {
    let repo = valid_workspace();
    let mut text = requirement(U1, "req-a");
    text.push_str("extra: 1\n");
    write(&repo, ".markharness/requirements/req-a.yml", text);
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn ac_040_missing_required_field_is_a_structure_error() {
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
fn ac_040_malformed_uid_is_a_structure_error() {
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
fn ac_040_uid_that_overflows_128_bits_is_a_structure_error() {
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
fn ac_040_broken_yaml_is_a_structure_error() {
    let repo = valid_workspace();
    write(&repo, ".markharness/requirements/req-a.yml", "uid: [\n");
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn ac_040_all_structure_errors_are_reported_together() {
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
fn ac_040_requirement_needs_exactly_one_of_statement_and_source() {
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
fn ac_046_utf16_with_bom_is_rejected_as_not_utf8() {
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
fn ac_046_invalid_utf8_bytes_are_rejected_as_not_utf8() {
    let repo = valid_workspace();
    let mut bytes = requirement(U1, "req-a").into_bytes();
    bytes.extend([0xFF, 0xFE, 0x80, b'\n']);
    write(&repo, ".markharness/requirements/req-a.yml", bytes);
    let run = status(&repo);
    assert_structure_error(&run, "UTF-8");
}

#[test]
fn ac_047_bom_after_the_start_is_a_structure_error() {
    let repo = valid_workspace();
    let text = requirement(U1, "req-a").replace("origin:", "origin: \u{FEFF}");
    write(&repo, ".markharness/requirements/req-a.yml", text);
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
}

#[test]
fn ac_047_second_bom_at_the_start_is_a_structure_error() {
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
fn ac_070_files_with_non_matching_names_are_ignored_unread() {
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
fn ac_019_feature_referencing_a_missing_requirement_is_dangling() {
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
fn ac_019_feature_referencing_a_rejected_requirement_is_dangling() {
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
fn ac_019_dangling_does_not_stop_without_fail_on() {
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
fn ac_019_only_the_missing_reference_is_dangling() {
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
fn ac_022_accepted_requirement_without_feature_is_unsatisfied() {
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
fn ac_022_unsatisfied_does_not_stop_without_fail_on() {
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
fn ac_022_proposed_and_rejected_requirements_are_not_unsatisfied() {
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
fn ac_022_satisfied_requirement_passes_fail_on() {
    let repo = valid_workspace();
    let run = repo.run(&["status", "--fail-on", "unsatisfied,dangling"]);
    assert_eq!(run.code, 0, "stdout: {}", run.stdout);
}

#[test]
fn ac_027_accepted_with_unknowns_is_shown_and_never_stops() {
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
fn ac_027_proposed_requirement_with_unknowns_is_not_shown() {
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
fn ac_027_accepted_with_unknowns_cannot_be_a_fail_on_state() {
    let repo = initialized();
    let run = repo.run(&["status", "--fail-on", "accepted_with_unknowns"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("accepted_with_unknowns"));
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_061_fail_on_with_states_unavailable_in_mvp_is_rejected_with_2() {
    for state in ["unguaranteed", "binding_stale"] {
        // 状態の有無にかかわらず 2 になる。構造エラーがあっても 1 にならない。
        for repo in [initialized(), valid_workspace()] {
            let run = repo.run(&["status", "--fail-on", state]);
            assert_eq!(run.code, 2, "{state}: {}", run.stderr);
            assert!(run.stderr.contains(state), "stderr: {}", run.stderr);
            assert_eq!(run.diff(), Diff::default());
        }
        let repo = valid_workspace();
        let run = repo.run(&["status", "--fail-on", &format!("dangling,{state}")]);
        assert_eq!(run.code, 2, "{state}: {}", run.stderr);
    }
}

#[test]
fn ac_061_fail_on_with_unknown_state_name_is_rejected_with_2() {
    let repo = valid_workspace();
    let run = repo.run(&["status", "--fail-on", "nonsense"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("nonsense"), "stderr: {}", run.stderr);
}

#[test]
fn ac_061_rejection_takes_precedence_over_structure_errors() {
    let repo = valid_workspace();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "other-id"),
    );
    let run = repo.run(&["status", "--fail-on", "unguaranteed"]);
    assert_eq!(run.code, 2, "stderr: {}", run.stderr);
}

#[test]
fn ac_021_deleting_requirement_and_all_its_features_leaves_no_judgment() {
    let repo = initialized();
    let run = repo.run(&["status", "--fail-on", "unsatisfied,dangling"]);
    assert_eq!(run.code, 0, "stdout: {}", run.stdout);
    for state in ["dangling", "unsatisfied", "suspect", "unreviewed"] {
        assert!(!run.stdout.contains(state), "stdout: {}", run.stdout);
    }
}

#[test]
fn ac_066_features_with_a_state_are_listed_under_their_requirement_with_reason() {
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
fn ac_058_unique_mid_is_resolved_without_writing_anything() {
    let repo = with_source(MID_A);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_058_mid_not_in_strictdoc_is_a_structure_error() {
    let repo = with_source("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    let run = status(&repo);
    assert_structure_error(&run, "requirements/req-a.yml");
    assert!(run.stderr.contains("not found"), "stderr: {}", run.stderr);
}

#[test]
fn ac_057_strictdoc_not_runnable_exits_with_2() {
    let repo = with_source(MID_A);
    let empty = tempfile::tempdir().unwrap();
    let run = repo.run_with_path(empty.path(), &["status"]);
    assert_eq!(run.code, 2, "stderr: {}", run.stderr);
    assert!(run.stderr.contains("strictdoc"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_057_strictdoc_is_not_run_without_source_requirements() {
    let repo = valid_workspace();
    let empty = tempfile::tempdir().unwrap();
    let run = repo.run_with_path(empty.path(), &["status"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}
