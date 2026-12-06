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
fn requirement_with_source_instead_of_statement_is_readable() {
    let repo = valid_workspace();
    let text = format!("uid: {U1}\nid: req-a\nsource:\n  mid: abc\nstatus: accepted\norigin: x\n");
    write(&repo, ".markharness/requirements/req-a.yml", text);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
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
    write(&repo, ".markharness/features/feat-a/other.yml", &garbage);
    write(&repo, ".markharness/features/feat-a/.keep", "");
    write(&repo, ".markharness/features/empty-dir/readme.md", &garbage);
    let run = status(&repo);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}
