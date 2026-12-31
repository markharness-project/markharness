mod common;

use std::fs;
use std::path::PathBuf;

use common::{Diff, Repo, Run};

const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";
const U2: &str = "01J8BBBBBBBBBBBBBBBBBBBBBB";
const FEATURE_FILE: &str = ".markharness/features/feat-a/feature.yml";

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
        "uid: {U1}\nid: req-a\nstatus: accepted\norigin: https://example.com/issues/1\ntitle: 題\n\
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
fn review_after_a_requirement_change_records_the_new_requirement() {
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
fn an_ai_review_of_a_weakened_feature_leaves_a_reviewed_diff() {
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
    assert_rejected_without_writing(
        &repo.run(&["review", U1]),
        "not the UID of a feature or a scenario",
    );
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
fn review_needs_a_uid_or_a_bulk_option() {
    let repo = workspace("human", "機能仕様");
    assert_rejected_without_writing(&repo.run(&["review"]), "required");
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
fn review_without_by_and_without_a_git_user_name_is_rejected_without_writing() {
    let repo = without_git_user_name();
    let run = repo.run_without_global_git_config(&["review", U2]);
    assert_rejected_without_writing(&run, "user.name");
}

fn without_git_user_name() -> Repo {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    write(&repo, REQ_FILE, &requirement("本文"));
    write(&repo, FEATURE_FILE, &feature("human", "機能仕様"));
    repo
}

#[test]
fn a_blank_git_user_name_is_rejected_without_writing() {
    let repo = without_git_user_name();
    repo.set_git_config("user.name", "   ");
    let run = repo.run_without_global_git_config(&["review", U2]);
    assert_rejected_without_writing(&run, "user.name");
}

#[test]
fn by_is_recorded_as_the_reviewer_when_git_user_name_is_unset() {
    let repo = without_git_user_name();
    let run = repo.run_without_global_git_config(&["review", U2, "--by", "bob"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(read(&repo, FEATURE_FILE).contains(
        "reviewed:
  by: bob
"
    ));
}

#[test]
fn by_wins_over_a_different_git_user_name() {
    let repo = workspace("human", "機能仕様");
    let run = repo.run(&["review", U2, "--by", "bob"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(read(&repo, FEATURE_FILE).contains(
        "reviewed:
  by: bob
"
    ));
}

#[test]
fn an_empty_by_is_rejected_without_writing() {
    let repo = workspace("human", "機能仕様");
    for blank in ["", " "] {
        let run = repo.run(&["review", U2, "--by", blank]);
        assert_rejected_without_writing(&run, "--by");
    }
    let run = repo.run(&["review", "--all-unreviewed", "--by", ""]);
    assert_rejected_without_writing(&run, "--by");
}

#[test]
fn a_feature_satisfying_a_rejected_requirement_is_reviewed_and_stays_dangling() {
    let repo = workspace("human", "機能仕様");
    write(
        &repo,
        REQ_FILE,
        &requirement("本文").replace("status: accepted", "status: rejected"),
    );
    let run = repo.run(&["review", U2]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(read(&repo, FEATURE_FILE).contains("reviewed:"));
    let status = assert_stops_with(&repo, "dangling");
    assert!(!status.stdout.contains("unreviewed"), "{}", status.stdout);
}

const U3: &str = "01J8CCCCCCCCCCCCCCCCCCCCCC";
const U4: &str = "01J8DDDDDDDDDDDDDDDDDDDDDD";
const REQ_FILE: &str = ".markharness/requirements/req-a.yml";

fn reviewed_workspace() -> Repo {
    let repo = workspace("human", "機能仕様");
    assert_eq!(repo.run(&["review", U2]).code, 0);
    repo
}

fn all_clear(repo: &Repo) {
    let run = repo.run(&[
        "status",
        "--fail-on",
        "unreviewed,suspect,dangling,unsatisfied",
    ]);
    assert_eq!(run.code, 0, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(!run.stdout.contains("unreviewed"), "{}", run.stdout);
    assert!(!run.stdout.contains("suspect"), "{}", run.stdout);
    assert_eq!(run.diff(), Diff::default());
}

fn assert_stops_with(repo: &Repo, state: &str) -> Run {
    let run = repo.run(&["status", "--fail-on", state]);
    assert_eq!(run.code, 1, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(run.stdout.contains(state), "{}", run.stdout);
    assert_eq!(run.diff(), Diff::default());
    run
}

#[test]
fn a_feature_never_reviewed_is_unreviewed() {
    let repo = workspace("human", "機能仕様");
    assert_stops_with(&repo, "unreviewed");
    assert_eq!(repo.run(&["review", U2]).code, 0);
    all_clear(&repo);
}

#[test]
fn a_changed_requirement_makes_the_feature_suspect() {
    let repo = reviewed_workspace();
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let run = assert_stops_with(&repo, "suspect");
    assert!(!run.stdout.contains("unreviewed"), "{}", run.stdout);
}

#[test]
fn a_suspect_feature_is_listed_under_the_requirement_with_a_reason() {
    let repo = reviewed_workspace();
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let run = repo.run(&["status"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let lines: Vec<&str> = run.stdout.lines().collect();
    let req = lines.iter().position(|l| l.contains("req-a")).unwrap();
    let feature = lines.iter().position(|l| l.contains("feat-a")).unwrap();
    assert_eq!(feature, req + 1, "{}", run.stdout);
    assert!(
        lines[feature].contains("suspect (") && lines[feature].contains("statement"),
        "理由が無い: {}",
        run.stdout
    );
}

#[test]
fn a_change_of_consecutive_spaces_in_the_requirement_makes_the_feature_suspect() {
    let repo = workspace("human", "機能仕様");
    write(&repo, REQ_FILE, &requirement("A  B"));
    assert_eq!(repo.run(&["review", U2]).code, 0);
    all_clear(&repo);
    write(&repo, REQ_FILE, &requirement("A B"));
    assert_stops_with(&repo, "suspect");
}

#[test]
fn line_ending_changes_alone_leave_no_state() {
    let repo = reviewed_workspace();
    for rel in [REQ_FILE, FEATURE_FILE] {
        let text = read(&repo, rel).replace('\n', "\r\n");
        write(&repo, rel, &text);
    }
    all_clear(&repo);
}

#[test]
fn a_feature_reviewed_against_another_statement_is_suspect() {
    let repo = workspace("human", "機能仕様");
    let mut text = feature("human", "機能仕様");
    text.push_str(&format!(
        "reviewed:\n  by: bob\n  description: {DESCRIPTION}\n  requirements:\n    {U1}: {NEW_STATEMENT}\n  authored_by: human\n"
    ));
    write(&repo, FEATURE_FILE, &text);
    assert_stops_with(&repo, "suspect");
}

#[test]
fn renaming_only_the_display_id_of_a_feature_leaves_no_state() {
    let repo = reviewed_workspace();
    let text = read(&repo, FEATURE_FILE).replace("id: feat-a", "id: feat-b");
    fs::remove_dir_all(repo.path().join(".markharness/features/feat-a")).unwrap();
    write(&repo, ".markharness/features/feat-b/feature.yml", &text);
    all_clear(&repo);
}

#[test]
fn dropping_one_of_two_satisfies_makes_the_feature_unreviewed_until_review() {
    let repo = workspace("human", "機能仕様");
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        &format!(
            "uid: {U3}\nid: req-b\nstatus: proposed\norigin: o\ntitle: 題\nstatement: |\n  別の本文\n"
        ),
    );
    write(
        &repo,
        FEATURE_FILE,
        &feature("human", "機能仕様").replace(
            &format!("satisfies: [{U1}]"),
            &format!("satisfies: [{U1}, {U3}]"),
        ),
    );
    assert_eq!(repo.run(&["review", U2]).code, 0);
    all_clear(&repo);
    write(
        &repo,
        FEATURE_FILE,
        &read(&repo, FEATURE_FILE).replace(&format!("- {U3}\n"), ""),
    );
    assert_stops_with(&repo, "unreviewed");
    assert_eq!(repo.run(&["review", U2]).code, 0);
    all_clear(&repo);
}

#[test]
fn dropping_a_deleted_requirement_from_satisfies_makes_the_feature_unreviewed() {
    let repo = workspace("human", "機能仕様");
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        &format!(
            "uid: {U3}\nid: req-b\nstatus: accepted\norigin: o\ntitle: 題\nstatement: |\n  別\n"
        ),
    );
    write(
        &repo,
        FEATURE_FILE,
        &feature("human", "機能仕様").replace(
            &format!("satisfies: [{U1}]"),
            &format!("satisfies: [{U1}, {U3}]"),
        ),
    );
    assert_eq!(repo.run(&["review", U2]).code, 0);
    fs::remove_file(repo.path().join(".markharness/requirements/req-b.yml")).unwrap();
    write(
        &repo,
        FEATURE_FILE,
        &read(&repo, FEATURE_FILE).replace(&format!("- {U3}\n"), ""),
    );
    let run = assert_stops_with(&repo, "unreviewed");
    assert!(!run.stdout.contains("dangling"), "{}", run.stdout);
    assert_eq!(repo.run(&["review", U2]).code, 0);
    all_clear(&repo);
}

#[test]
fn rewriting_authored_by_from_ai_to_human_makes_the_feature_unreviewed() {
    let repo = workspace("ai", "機能仕様");
    assert_eq!(repo.run(&["review", U2]).code, 0);
    all_clear(&repo);
    write(
        &repo,
        FEATURE_FILE,
        &read(&repo, FEATURE_FILE).replacen("authored_by: ai", "authored_by: human", 1),
    );
    assert_stops_with(&repo, "unreviewed");
}

#[test]
fn a_bom_on_the_stored_files_leaves_no_state() {
    let repo = reviewed_workspace();
    for rel in [REQ_FILE, FEATURE_FILE] {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend(fs::read(repo.path().join(rel)).unwrap());
        fs::write(repo.path().join(rel), bytes).unwrap();
    }
    all_clear(&repo);
}

fn second_feature(repo: &Repo) {
    write(
        repo,
        ".markharness/features/feat-b/feature.yml",
        &format!(
            "uid: {U3}\nid: feat-b\ntitle: 題名\nauthored_by: human\ndescription: |\n  別の仕様\nsatisfies: [{U1}]\n"
        ),
    );
}

#[test]
fn review_all_suspect_clears_suspect_and_only_suspect() {
    let repo = reviewed_workspace();
    second_feature(&repo);
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let run = repo.run(&["review", "--all-suspect"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(U2) && !run.stdout.contains(U3),
        "{}",
        run.stdout
    );
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![PathBuf::from(FEATURE_FILE)],
            ..Diff::default()
        }
    );
    let status = repo.run(&["status", "--fail-on", "suspect"]);
    assert_eq!(status.code, 0, "{}", status.stdout);
    assert_stops_with(&repo, "unreviewed");
}

#[test]
fn review_all_unreviewed_reviews_every_unreviewed_feature_and_no_other() {
    let repo = reviewed_workspace();
    second_feature(&repo);
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let run = repo.run(&["review", "--all-unreviewed"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(U3) && !run.stdout.contains(U2),
        "{}",
        run.stdout
    );
    assert_stops_with(&repo, "suspect");
    assert_eq!(repo.run(&["status", "--fail-on", "unreviewed"]).code, 0);
}

#[test]
fn the_bulk_options_and_explicit_uids_combine_without_reviewing_twice() {
    let repo = reviewed_workspace();
    second_feature(&repo);
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let run = repo.run(&["review", U2, "--all-suspect", "--all-unreviewed"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout.matches(U2).count(), 1, "{}", run.stdout);
    all_clear(&repo);
}

#[test]
fn a_bulk_review_with_nothing_to_review_writes_nothing_and_succeeds() {
    let repo = reviewed_workspace();
    let run = repo.run(&["review", "--all-unreviewed", "--all-suspect"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

fn with_unreviewable_feature(repo: &Repo) {
    second_feature(repo);
    write(
        repo,
        ".markharness/features/feat-c/feature.yml",
        &format!(
            "uid: {U4}
id: feat-c
title: 題名
authored_by: human
description: |
  仕様
satisfies: [{U3}]
"
        ),
    );
}

#[test]
fn a_bulk_review_skips_what_it_cannot_review_and_exits_one() {
    let repo = workspace("human", "機能仕様");
    with_unreviewable_feature(&repo);
    let run = repo.run(&["review", "--all-unreviewed"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(U2) && run.stdout.contains(U3),
        "{}",
        run.stdout
    );
    assert!(run.stderr.contains(U4), "{}", run.stderr);
    assert!(!run.stdout.contains(U4), "{}", run.stdout);
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![
                PathBuf::from(FEATURE_FILE),
                PathBuf::from(".markharness/features/feat-b/feature.yml"),
            ],
            ..Diff::default()
        }
    );
}

#[test]
fn a_given_uid_that_cannot_be_reviewed_stops_the_whole_command() {
    let repo = workspace("human", "機能仕様");
    with_unreviewable_feature(&repo);
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let run = repo.run(&["review", U4, "--all-unreviewed"]);
    assert_rejected_without_writing(&run, "does not exist");
}

#[test]
fn a_bulk_review_with_nothing_to_review_still_needs_a_git_user_name() {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    let run = repo.run_without_global_git_config(&["review", "--all-unreviewed"]);
    assert_rejected_without_writing(&run, "user.name");
}

// ---- Scenario の確認 ----

const U5: &str = "01J8EEEEEEEEEEEEEEEEEEEEEE";
const SCENARIO_FILE: &str = ".markharness/features/feat-a/sc-a.yml";
// steps: ["操作"]、results: ["結果"]。Python で、L3 の JSON 形式から独立に求めた。
const CASE: &str = "07d7c8e88a6cca7974102324e262926191548b501d06fa9e25bc74f0b0961f96";

fn scenario(uid: &str, id: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\ntitle: 題\nauthored_by: human\nsteps:\n- 操作\nresults:\n- 結果\n"
    )
}

fn scenario_reviewed_block(case_revision: &str, feature_description: &str) -> String {
    format!(
        "reviewed:\n  by: alice\n  case_revision: {case_revision}\n  feature_uid: {U2}\n  \
         feature_description: {feature_description}\n  authored_by: human\n"
    )
}

fn workspace_with_scenario() -> Repo {
    let repo = workspace("human", "機能仕様");
    write(&repo, SCENARIO_FILE, &scenario(U5, "sc-a"));
    repo
}

fn scenario_line(repo: &Repo) -> Option<String> {
    let run = repo.run(&["status"]);
    run.stdout
        .lines()
        .find(|l| l.starts_with("    scenario sc-a"))
        .map(str::to_string)
}

#[test]
fn review_by_the_uid_of_a_scenario_records_the_review() {
    let repo = workspace_with_scenario();
    assert_eq!(
        scenario_line(&repo).as_deref(),
        Some(format!("    scenario sc-a (undeclared) [{U5}]: unreviewed (not reviewed)").as_str())
    );
    let run = repo.run(&["review", U5]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(&format!("reviewed sc-a ({U5})")),
        "{}",
        run.stdout
    );
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![PathBuf::from(SCENARIO_FILE)],
            ..Diff::default()
        }
    );
    assert_eq!(
        read(&repo, SCENARIO_FILE),
        format!(
            "{}{}",
            scenario(U5, "sc-a"),
            scenario_reviewed_block(CASE, DESCRIPTION)
        )
    );
    assert_eq!(scenario_line(&repo), None);
}

#[test]
fn all_unreviewed_also_reviews_scenarios_of_an_unreviewed_feature() {
    let repo = workspace_with_scenario();
    let run = repo.run(&["review", "--all-unreviewed"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(U2) && run.stdout.contains(U5),
        "{}",
        run.stdout
    );
    all_clear(&repo);
}

#[test]
fn all_suspect_also_reviews_scenarios_of_a_suspect_feature() {
    let repo = workspace_with_scenario();
    assert_eq!(repo.run(&["review", U2, U5]).code, 0);
    // 要求の変更で Feature が suspect に、Feature の説明の変更で Scenario が suspect になる。
    write(&repo, REQ_FILE, &requirement("新しい本文"));
    let saved = read(&repo, FEATURE_FILE);
    write(
        &repo,
        FEATURE_FILE,
        &saved.replace("機能仕様", "直した仕様"),
    );
    let run = repo.run(&["review", "--all-suspect"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run.stdout.contains(U5), "{}", run.stdout);
    assert_eq!(scenario_line(&repo), None);
    // Feature の説明が変わったので、Feature 自身は unreviewed のまま suspect が解消する。
    assert_eq!(repo.run(&["status", "--fail-on", "suspect"]).code, 0);
}

#[test]
fn a_scenario_of_a_dangling_feature_is_reviewed_and_the_feature_is_skipped() {
    let repo = workspace_with_scenario();
    fs::remove_file(repo.path().join(REQ_FILE)).unwrap();
    let run = repo.run(&["review", "--all-unreviewed"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(U5) && !run.stdout.contains(U2),
        "{}",
        run.stdout
    );
    assert!(run.stderr.contains(U2), "{}", run.stderr);
    assert!(read(&repo, SCENARIO_FILE).contains(&scenario_reviewed_block(CASE, DESCRIPTION)));
}

#[test]
fn a_scenario_given_twice_or_with_a_bulk_option_is_reviewed_once() {
    let repo = workspace_with_scenario();
    let run = repo.run(&["review", U5, U5, "--all-unreviewed"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout.matches(U5).count(), 1, "{}", run.stdout);
}

#[test]
fn a_scenario_review_is_recorded_for_the_current_expanded_steps() {
    let repo = workspace("human", "機能仕様");
    let saved = read(&repo, FEATURE_FILE);
    write(
        &repo,
        FEATURE_FILE,
        &format!("{saved}procedures:\n  prep:\n  - 準備\n"),
    );
    write(
        &repo,
        SCENARIO_FILE,
        &scenario(U5, "sc-a").replace("- 操作", "- use: prep\n- 操作"),
    );
    assert_eq!(repo.run(&["review", U5]).code, 0);
    // steps: ["準備", "操作"]、results: ["結果"]
    let expected = "8e3356bb0eee56e27c037068d98c35f4f742ca31d0a419ddf9a7b93454df0ce0";
    assert!(read(&repo, SCENARIO_FILE).contains(&format!("case_revision: {expected}")));
}

const U6: &str = "01J8FFFFFFFFFFFFFFFFFFFFFF";
const SCENARIO_FILE_B: &str = ".markharness/features/feat-a/sc-b.yml";
const SHA256_OF_A_KW: &str = "af5c3091aaf0c60dead518386c352d0de070a8e96b57384ae3a459cdbc74a1f5";
const SHA256_OF_B_KW2: &str = "eeecba10b92c9926d2a09b2511926c7f160428eaf57d7353ffec5367c86d6858";

fn bind_ok(repo: &Repo, args: &[&str]) {
    let mut full = vec!["bind"];
    full.extend(args);
    let run = repo.run(&full);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

fn with_second_scenario(repo: &Repo) {
    write(repo, SCENARIO_FILE_B, &scenario(U6, "sc-b"));
}

fn bound_workspace() -> Repo {
    let repo = workspace_with_scenario();
    write(&repo, "a.txt", "a kw\n");
    write(&repo, "b.txt", "b kw2\n");
    bind_ok(
        &repo,
        &[
            U5,
            "--mode",
            "automated",
            "--target",
            "a.txt#kw",
            "--target",
            "b.txt#kw2",
        ],
    );
    repo
}

#[test]
fn review_records_the_mode_and_the_fingerprint_of_each_target() {
    let repo = bound_workspace();
    let run = repo.run(&["review", U5]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let expected = format!(
        "  binding:\n    mode: automated\n    targets:\n    - path: a.txt\n      keyword: kw\n      \
         fingerprint: {SHA256_OF_A_KW}\n    - path: b.txt\n      keyword: kw2\n      fingerprint: {SHA256_OF_B_KW2}\n"
    );
    assert!(
        read(&repo, SCENARIO_FILE).ends_with(&expected),
        "{}",
        read(&repo, SCENARIO_FILE)
    );
}

#[test]
fn review_records_a_manual_binding_as_the_mode_only_and_no_binding_as_nothing() {
    let repo = workspace_with_scenario();
    with_second_scenario(&repo);
    bind_ok(&repo, &[U5, "--mode", "manual"]);
    assert_eq!(repo.run(&["review", U5, U6]).code, 0);
    assert!(
        read(&repo, SCENARIO_FILE)
            .ends_with("  authored_by: human\n  binding:\n    mode: manual\n")
    );
    assert!(read(&repo, SCENARIO_FILE_B).ends_with("  authored_by: human\n"));
}

#[test]
fn review_rejects_a_scenario_whose_target_file_or_keyword_is_missing() {
    let repo = bound_workspace();
    fs::remove_file(repo.path().join("b.txt")).unwrap();
    let run = repo.run(&["review", U5]);
    assert_rejected_without_writing(&run, "b.txt");
    write(&repo, "b.txt", "other\n");
    let run = repo.run(&["review", U5]);
    assert_rejected_without_writing(&run, "kw2");
}

#[test]
fn a_bulk_review_skips_a_scenario_whose_target_is_missing_and_reviews_the_rest() {
    let repo = bound_workspace();
    with_second_scenario(&repo);
    fs::remove_file(repo.path().join("a.txt")).unwrap();
    let run = repo.run(&["review", "--all-unreviewed"]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(U6) && !run.stdout.contains(U5),
        "{}",
        run.stdout
    );
    assert!(
        run.stderr.contains(&format!("skipped {U5}")) && run.stderr.contains("a.txt"),
        "{}",
        run.stderr
    );
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![PathBuf::from(FEATURE_FILE), PathBuf::from(SCENARIO_FILE_B)],
            ..Diff::default()
        }
    );
}

#[test]
fn a_manual_or_unbound_scenario_is_reviewed_outside_git() {
    let repo = Repo::without_git();
    assert_eq!(repo.run(&["init"]).code, 0);
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        &requirement("本文"),
    );
    write(&repo, FEATURE_FILE, &feature("human", "機能仕様"));
    write(&repo, SCENARIO_FILE, &scenario(U5, "sc-a"));
    with_second_scenario(&repo);
    bind_ok(&repo, &[U5, "--mode", "manual"]);
    let run = repo.run(&["review", U5, U6, "--by", "alice"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        read(&repo, SCENARIO_FILE).contains("binding:\n    mode: manual\n"),
        "{}",
        read(&repo, SCENARIO_FILE)
    );
    assert!(read(&repo, SCENARIO_FILE_B).contains("authored_by: human\n"));
}

#[test]
fn an_automated_scenario_is_not_reviewed_outside_git() {
    let repo = Repo::without_git();
    assert_eq!(repo.run(&["init"]).code, 0);
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        &requirement("本文"),
    );
    write(&repo, FEATURE_FILE, &feature("human", "機能仕様"));
    write(&repo, SCENARIO_FILE, &scenario(U5, "sc-a"));
    write(&repo, "a.txt", "a kw\n");
    write(
        &repo,
        &format!(".markharness/bindings/{U5}.yml"),
        &format!("case_uid: {U5}\nmode: automated\ntargets:\n- path: a.txt\n  keyword: kw\n"),
    );
    let run = repo.run(&["review", U5, "--by", "alice"]);
    assert_rejected_without_writing(&run, "Git");
}

#[test]
fn changing_only_the_requirement_title_keeps_the_review() {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    repo.set_git_config("user.name", "alice");
    write(
        &repo,
        "input.yml",
        "requirements:
  - {id: req-a, status: accepted, origin: o, title: 古い題, statement: 本文}
features:
  - id: feat-a
    title: 題名
    authored_by: human
    description: 機能仕様
    satisfies: [req-a]
    scenarios:
      - {id: sc-a, title: 題, authored_by: human, steps: [操作], results: [結果]}
",
    );
    let created = repo.run(&["apply", "input.yml"]);
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    let uid_of = |name: &str| {
        let line = created.stdout.lines().find(|l| l.contains(name)).unwrap();
        line[line.find('(').unwrap() + 1..][..26].to_string()
    };
    let (req, feature, sc) = (uid_of("req-a"), uid_of("feat-a"), uid_of("sc-a"));
    bind_ok(&repo, &[&sc, "--mode", "manual"]);
    assert_eq!(repo.run(&["review", &feature, &sc]).code, 0);

    write(
        &repo,
        "input.yml",
        &format!("requirements:\n  - uid: {req}\n    title: 新しい題\n"),
    );
    let updated = repo.run(&["apply", "input.yml"]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    assert!(read(&repo, REQ_FILE).contains("title: 新しい題\n"));

    let run = repo.run(&["status", "--json"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let output: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(output["features"][0]["uid"], feature.as_str());
    assert_eq!(output["features"][0]["states"], serde_json::json!([]));
    assert_eq!(output["scenarios"][0]["states"], serde_json::json!([]));
}
