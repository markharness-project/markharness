mod common;

use std::fs;
use std::path::PathBuf;

use common::{Diff, Repo, Run};

const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";
const U2: &str = "01J8BBBBBBBBBBBBBBBBBBBBBB";
const FEATURE_FILE: &str = ".markharness/features/feat-a/feature.yml";

// SHA-256(UTF-8)。テストの外で python の hashlib から求めた。
const STATEMENT: &str = "6b2676d80da84264c9c704f58ab4ba961651f6e4de14d639e54431c44fd5da8e";
const NEW_STATEMENT: &str = "f8ea4d156d0fbd09d63018cf8e37ba017c8321f894f04366d355809a9b7e64c9";
const DESCRIPTION: &str = "dae208138c140d9d2a0bbf93c03511129e54cb84016805001c944e1ceaf98c02";
const WEAKENED_DESCRIPTION: &str =
    "41154c6248fd9148b53b3bb6d4507dc9f1a0835e46a8339ede60f81683f7f099";

fn write(repo: &Repo, rel: &str, content: &str) {
    let path = repo.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn requirement(statement: &str) -> String {
    format!(
        "uid: {U1}\nid: req-a\nstatus: accepted\norigin: https://example.com/issues/1\n\
         statement: |\n  {statement}\n"
    )
}

fn feature(authored_by: &str, description: &str) -> String {
    format!(
        "uid: {U2}\nid: feat-a\ntitle: 題名\nauthored_by: {authored_by}\n\
         description: |\n  {description}\nsatisfies: [{U1}]\n"
    )
}

fn workspace(authored_by: &str, description: &str) -> Repo {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    repo.set_git_config("user.name", "alice");
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        &requirement("本文"),
    );
    write(&repo, FEATURE_FILE, &feature(authored_by, description));
    repo
}

fn read(repo: &Repo, rel: &str) -> String {
    fs::read_to_string(repo.path().join(rel)).unwrap()
}

fn reviewed_block(by: &str, requirement: &str, description: &str, authored_by: &str) -> String {
    format!(
        "reviewed:\n  by: {by}\n  description: {description}\n  requirements:\n    \
         {U1}: {requirement}\n  authored_by: {authored_by}\n"
    )
}

fn assert_rejected_without_writing(run: &Run, needle: &str) {
    assert_eq!(run.code, 2, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(
        run.stderr.contains(needle),
        "{needle:?} が無い: {}",
        run.stderr
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn review_writes_the_reviewed_record_and_nothing_else() {
    let repo = workspace("human", "機能仕様");
    let run = repo.run(&["review", U2]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run.stdout.contains(U2), "{}", run.stdout);
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![PathBuf::from(FEATURE_FILE)],
            ..Diff::default()
        }
    );
    assert_eq!(
        read(&repo, FEATURE_FILE),
        format!(
            "uid: {U2}\nid: feat-a\ntitle: 題名\nauthored_by: human\n\
             description: |\n  機能仕様\nsatisfies:\n- {U1}\n{}",
            reviewed_block("alice", STATEMENT, DESCRIPTION, "human")
        )
    );
}

#[test]
fn ac_002_review_after_a_requirement_change_records_the_new_requirement() {
    let repo = workspace("human", "機能仕様");
    assert_eq!(repo.run(&["review", U2]).code, 0);
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        &requirement("新しい本文"),
    );
    let run = repo.run(&["review", U2]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let saved = read(&repo, FEATURE_FILE);
    assert!(
        saved.ends_with(&reviewed_block(
            "alice",
            NEW_STATEMENT,
            DESCRIPTION,
            "human"
        )),
        "{saved}"
    );
    assert_eq!(repo.run(&["status", "--fail-on", "dangling"]).code, 0);
}

#[test]
fn ac_053_an_ai_review_of_a_weakened_feature_leaves_a_reviewed_diff() {
    let repo = workspace("ai", "機能仕様");
    assert_eq!(repo.run(&["review", U2]).code, 0);
    let first = read(&repo, FEATURE_FILE);
    write(&repo, FEATURE_FILE, &feature("ai", "弱めた機能仕様"));
    let run = repo.run(&["review", U2]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![PathBuf::from(FEATURE_FILE)],
            ..Diff::default()
        }
    );
    let saved = read(&repo, FEATURE_FILE);
    assert_ne!(saved, first);
    assert!(
        saved.ends_with(&reviewed_block(
            "alice",
            STATEMENT,
            WEAKENED_DESCRIPTION,
            "ai"
        )),
        "{saved}"
    );
}

#[test]
fn review_records_the_crlf_and_lf_forms_of_a_text_the_same_way() {
    let lf = workspace("human", "機能仕様");
    let crlf = workspace("human", "機能仕様");
    write(
        &crlf,
        FEATURE_FILE,
        &feature("human", "機能仕様").replace('\n', "\r\n"),
    );
    assert_eq!(lf.run(&["review", U2]).code, 0);
    assert_eq!(crlf.run(&["review", U2]).code, 0);
    assert!(read(&crlf, FEATURE_FILE).ends_with(&reviewed_block(
        "alice",
        STATEMENT,
        DESCRIPTION,
        "human"
    )));
}

#[test]
fn a_uid_that_is_not_a_feature_is_rejected_without_writing() {
    let repo = workspace("human", "機能仕様");
    let missing = "01J8CCCCCCCCCCCCCCCCCCCCCC";
    assert_rejected_without_writing(&repo.run(&["review", missing]), missing);
    assert_rejected_without_writing(&repo.run(&["review", U1]), "not the UID of a feature");
}

#[test]
fn one_unreviewable_uid_stops_the_whole_command() {
    let repo = workspace("human", "機能仕様");
    let missing = "01J8CCCCCCCCCCCCCCCCCCCCCC";
    assert_rejected_without_writing(&repo.run(&["review", U2, missing]), missing);
}

#[test]
fn a_feature_whose_requirement_is_missing_is_rejected_without_writing() {
    let repo = workspace("human", "機能仕様");
    fs::remove_file(repo.path().join(".markharness/requirements/req-a.yml")).unwrap();
    assert_rejected_without_writing(&repo.run(&["review", U2]), "does not exist");
}

#[test]
fn review_needs_a_uid_and_rejects_bulk_options_for_now() {
    let repo = workspace("human", "機能仕様");
    assert_rejected_without_writing(&repo.run(&["review"]), "required");
    assert_rejected_without_writing(
        &repo.run(&["review", "--all-unreviewed"]),
        "--all-unreviewed",
    );
}

#[test]
fn review_with_a_structure_error_exits_one_without_writing() {
    let repo = workspace("human", "機能仕様");
    write(&repo, ".markharness/requirements/req-b.yml", "uid: x\n");
    let run = repo.run(&["review", U2]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn review_of_a_source_requirement_records_the_strictdoc_statement() {
    const MID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    // StrictDoc の STATEMENT「本文A」の SHA-256。python の hashlib で求めた。
    const SOURCE_STATEMENT: &str =
        "f0289bcf310434292569a1740087b472a8485988bdd465394bd130fbe8952b29";
    let repo = workspace("human", "機能仕様");
    fs::create_dir_all(repo.path().join("docs")).unwrap();
    let sdoc = format!(
        "[DOCUMENT]\nTITLE: Fixture\nOPTIONS:\n  ENABLE_MID: True\n\n\
         [REQUIREMENT]\nMID: {MID}\nSTATEMENT: 本文A\n"
    );
    fs::write(repo.path().join("docs/req.sdoc"), sdoc).unwrap();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        &format!("uid: {U1}\nid: req-a\nstatus: accepted\norigin: o\nsource:\n  mid: {MID}\n"),
    );
    let run = repo.run(&["review", U2]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(read(&repo, FEATURE_FILE).ends_with(&reviewed_block(
        "alice",
        SOURCE_STATEMENT,
        DESCRIPTION,
        "human"
    )));
}

#[test]
fn ac_078_review_without_a_git_user_name_is_rejected_without_writing() {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        &requirement("本文"),
    );
    write(&repo, FEATURE_FILE, &feature("human", "機能仕様"));
    let run = repo.run_without_global_git_config(&["review", U2]);
    assert_rejected_without_writing(&run, "user.name");
}
