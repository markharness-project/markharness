mod common;

use std::fs;

use common::{Diff, Repo, Run};

fn requirement(statement: &str) -> String {
    format!(
        "requirements:\n  - id: req-a\n    status: accepted\n    origin: o\n    statement: {statement}\n"
    )
}

fn input(scenarios: &[&str]) -> String {
    let mut out = requirement("s");
    out += "features:\n  - id: feat-a\n    title: 題名\n    authored_by: human\n    \
            description: |\n      仕様\n    satisfies: [req-a]\n";
    if !scenarios.is_empty() {
        out += "    scenarios:\n";
    }
    for id in scenarios {
        out += &format!(
            "      - id: {id}\n        title: シナリオ\n        authored_by: ai\n        \
             steps: [実行する]\n        results: [成功する]\n"
        );
    }
    out
}

fn workspace_in(repo: &Repo, scenarios: &[&str]) -> Vec<String> {
    assert_eq!(repo.run(&["init"]).code, 0);
    let run = apply(repo, &input(scenarios));
    run.stdout
        .lines()
        .filter(|l| l.starts_with("created scenario"))
        .map(|l| {
            let start = l.find('(').unwrap() + 1;
            l[start..start + 26].to_string()
        })
        .collect()
}

fn workspace(scenarios: &[&str]) -> (Repo, Vec<String>) {
    let repo = Repo::new();
    let uids = workspace_in(&repo, scenarios);
    (repo, uids)
}

fn apply(repo: &Repo, input: &str) -> Run {
    fs::write(repo.path().join("input.yml"), input).unwrap();
    let run = repo.run(&["apply", "input.yml"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    fs::remove_file(repo.path().join("input.yml")).unwrap();
    run
}

fn manual(repo: &Repo, uid: &str) {
    let run = repo.run(&["bind", uid, "--mode", "manual"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

fn feature_row(run: &Run) -> &str {
    run.stdout
        .lines()
        .find(|l| l.starts_with("  feature feat-a"))
        .unwrap_or_else(|| panic!("no feature row: {}", run.stdout))
}

#[test]
fn a_feature_without_a_scenario_is_unguaranteed_and_stops_fail_on() {
    let (repo, _) = workspace(&[]);
    let run = repo.run(&["status", "--fail-on", "unguaranteed"]);
    assert_eq!(run.code, 1, "stdout: {}", run.stdout);
    assert!(
        feature_row(&run).contains("unguaranteed (no scenario)"),
        "{}",
        run.stdout
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn a_scenario_without_a_binding_makes_its_feature_unguaranteed() {
    let (repo, uids) = workspace(&["scn-a"]);
    let run = repo.run(&["status", "--fail-on", "unguaranteed"]);
    assert_eq!(run.code, 1, "stdout: {}", run.stdout);
    assert!(
        feature_row(&run).contains(&format!(
            "unguaranteed (no verification declared for scenario {})",
            uids[0]
        )),
        "{}",
        run.stdout
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn a_manual_binding_without_targets_is_a_declared_verification() {
    let (repo, uids) = workspace(&["scn-a"]);
    manual(&repo, &uids[0]);
    let run = repo.run(&["status", "--fail-on", "unguaranteed"]);
    assert_eq!(run.code, 0, "stdout: {}", run.stdout);
    assert!(!run.stdout.contains("unguaranteed"), "{}", run.stdout);
    assert!(
        run.stdout
            .contains("Manual verification: 1 of 1 scenarios."),
        "{}",
        run.stdout
    );
}

#[test]
fn unguaranteed_lists_only_the_scenarios_without_a_binding() {
    let (repo, uids) = workspace(&["scn-a", "scn-b", "scn-c"]);
    manual(&repo, &uids[1]);
    let run = repo.run(&["status"]);
    let row = feature_row(&run);
    assert!(
        row.ends_with(&format!(
            "unguaranteed (no verification declared for scenario {}, {})",
            uids[0], uids[2]
        )),
        "{row}"
    );
}

#[test]
fn status_without_an_automated_binding_does_not_use_git() {
    let empty = tempfile::tempdir().unwrap();
    for with_manual in [false, true] {
        let repo = Repo::without_git();
        let uids = workspace_in(&repo, &["scn-a"]);
        if with_manual {
            manual(&repo, &uids[0]);
        }
        for run in [
            repo.run(&["status", "--fail-on", "unguaranteed"]),
            repo.run_with_path(empty.path(), &["status", "--fail-on", "unguaranteed"]),
        ] {
            assert_eq!(run.code, i32::from(!with_manual), "stderr: {}", run.stderr);
            assert!(run.stderr.is_empty(), "stderr: {}", run.stderr);
            assert_eq!(run.diff(), Diff::default());
        }
    }
}

#[test]
fn unguaranteed_is_judged_apart_from_the_other_states_of_the_feature() {
    let (repo, _) = workspace(&[]);
    let by = ["review", "--all-unreviewed", "--by", "tester"];
    assert_eq!(repo.run(&by).code, 0);
    let req = ".markharness/requirements/req-a.yml";
    let text = fs::read_to_string(repo.path().join(req)).unwrap();
    let text = text
        .replace("status: accepted", "status: rejected")
        .replace("statement: s", "statement: t");
    fs::write(repo.path().join(req), text).unwrap();
    let feature = ".markharness/features/feat-a/feature.yml";
    let text = fs::read_to_string(repo.path().join(feature)).unwrap();
    fs::write(
        repo.path().join(feature),
        text.replacen("authored_by: human", "authored_by: ai", 1),
    )
    .unwrap();
    let run = repo.run(&["status"]);
    let row = feature_row(&run);
    for mark in [
        "unreviewed",
        "suspect",
        "dangling",
        "unguaranteed (no scenario)",
    ] {
        assert!(row.contains(mark), "{mark}: {row}");
    }
    let run = repo.run(&["status", "--fail-on", "unguaranteed"]);
    assert_eq!(run.code, 1);
}

const HEX: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn write(repo: &Repo, rel: &str, content: impl AsRef<[u8]>) {
    fs::write(repo.path().join(rel), content).unwrap();
}

fn bind_with(repo: &Repo, uid: &str, targets: &[&str], autocrlf: &str) {
    let mut args = vec!["bind", uid, "--mode", "automated"];
    for t in targets {
        args.extend(["--target", t]);
    }
    let run = repo.run_with_autocrlf(&args, autocrlf);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

fn bind(repo: &Repo, uid: &str, targets: &[&str]) {
    bind_with(repo, uid, targets, "false");
}

fn stale_status(repo: &Repo, autocrlf: &str) -> Run {
    repo.run_with_autocrlf(&["status", "--fail-on", "binding_stale"], autocrlf)
}

fn stale_mark(run: &Run) -> Option<&str> {
    run.stdout
        .lines()
        .find(|l| l.starts_with("    scenario scn-a"))
        .and_then(|l| l.find("binding_stale").map(|i| &l[i..]))
}

fn assert_stale(run: &Run, mark: &str) {
    assert_eq!(run.code, 1, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert_eq!(stale_mark(run), Some(mark), "{}", run.stdout);
}

const CONTENT: &str = "unreviewed (the content of t.txt differs from the reviewed one)";

fn review_all(repo: &Repo, autocrlf: &str) {
    let by = ["review", "--all-unreviewed", "--by", "tester"];
    let run = repo.run_with_autocrlf(&by, autocrlf);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
}

/// `t.txt` を `kw` の検証先として bind し、確認する。
fn reviewed(content: impl AsRef<[u8]>) -> Repo {
    let (repo, uids) = workspace(&["scn-a"]);
    write(&repo, "t.txt", content);
    bind(&repo, &uids[0], &["t.txt#kw"]);
    review_all(&repo, "false");
    repo
}

fn unreviewed_status(repo: &Repo, autocrlf: &str) -> Run {
    repo.run_with_autocrlf(&["status", "--fail-on", "unreviewed"], autocrlf)
}

fn scenario_row(run: &Run) -> Option<&str> {
    run.stdout
        .lines()
        .find(|l| l.starts_with("    scenario scn-a"))
}

/// Scenario の行の `unreviewed (...)`(理由の括弧の入れ子を含む)。
fn unreviewed_mark(run: &Run) -> Option<&str> {
    let row = scenario_row(run)?;
    let start = row.find("unreviewed (")?;
    let mut depth = 0;
    for (i, c) in row[start..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&row[start..start + i + 1]);
                }
            }
            _ => {}
        }
    }
    None
}

fn assert_unreviewed_for_content(run: &Run) {
    assert_eq!(run.code, 1, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert_eq!(unreviewed_mark(run), Some(CONTENT), "{}", run.stdout);
}

fn assert_no_scenario_state(run: &Run) {
    assert_eq!(run.code, 0, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert_eq!(scenario_row(run), None, "{}", run.stdout);
}

#[test]
fn an_unchanged_target_keeps_the_review_and_the_scenario_is_not_listed() {
    let repo = reviewed("a kw\n");
    let run = repo.run_with_autocrlf(
        &["status", "--fail-on", "unreviewed,binding_stale"],
        "false",
    );
    assert_no_scenario_state(&run);
    assert_eq!(run.diff(), Diff::default());
    assert!(
        !run.stdout.contains("    scenario"),
        "判定なしの Scenario は出さない: {}",
        run.stdout
    );
}

#[test]
fn changing_the_whitespace_runs_of_a_target_makes_the_scenario_unreviewed() {
    let repo = reviewed("a  kw\n");
    write(&repo, "t.txt", "a kw\n");
    let run = unreviewed_status(&repo, "false");
    assert_unreviewed_for_content(&run);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn changing_only_the_line_endings_of_the_stored_content_makes_the_scenario_unreviewed() {
    let repo = reviewed("a\nkw\n");
    write(&repo, "t.txt", "a\r\nkw\r\n");
    assert_unreviewed_for_content(&unreviewed_status(&repo, "false"));
}

#[test]
fn a_work_tree_made_crlf_only_by_autocrlf_keeps_the_review() {
    let (repo, uids) = workspace(&["scn-a"]);
    write(&repo, "t.txt", "a\nkw\n");
    bind_with(&repo, &uids[0], &["t.txt#kw"], "true");
    review_all(&repo, "true");
    write(&repo, "t.txt", "a\r\nkw\r\n");
    let bytes = fs::read(repo.path().join("t.txt")).unwrap();
    assert!(bytes.windows(2).any(|w| w == b"\r\n"));
    assert_no_scenario_state(&unreviewed_status(&repo, "true"));
    assert_unreviewed_for_content(&unreviewed_status(&repo, "false"));
}

#[test]
fn deleting_the_keyword_makes_the_binding_stale_and_the_scenario_unreviewed() {
    let repo = reviewed("a kw\n");
    write(&repo, "t.txt", "a\n");
    let run = repo.run_with_autocrlf(
        &["status", "--fail-on", "binding_stale,unreviewed"],
        "false",
    );
    assert_eq!(run.code, 1, "stdout: {}", run.stdout);
    assert_eq!(unreviewed_mark(&run), Some(CONTENT), "{}", run.stdout);
    assert_eq!(
        stale_mark(&run),
        Some("binding_stale (t.txt#kw: keyword not found)"),
        "{}",
        run.stdout
    );
}

#[test]
fn reviewing_a_file_before_committing_it_stays_clean_whatever_autocrlf_is() {
    for autocrlf in ["true", "false", "input"] {
        let (repo, uids) = workspace(&["scn-a"]);
        repo.set_git_config("core.autocrlf", autocrlf);
        write(&repo, "t.txt", "a\r\nkw\r\n");
        bind_with(&repo, &uids[0], &["t.txt#kw"], autocrlf);
        review_all(&repo, autocrlf);
        repo.commit_all_and_tag("commit", "v1");
        let run = unreviewed_status(&repo, autocrlf);
        assert_no_scenario_state(&run);
        assert_eq!(run.diff(), Diff::default(), "autocrlf={autocrlf}");
    }
}

#[test]
fn adding_only_a_bom_to_a_target_makes_the_scenario_unreviewed() {
    let repo = reviewed("a kw\n");
    write(&repo, "t.txt", "\u{feff}a kw\n");
    assert_unreviewed_for_content(&unreviewed_status(&repo, "false"));
}

fn assert_stale_without_a_content_reason(repo: &Repo) {
    let run = repo.run_with_autocrlf(&["status", "--fail-on", "binding_stale"], "false");
    assert_stale(&run, "binding_stale (t.txt#kw: not a regular file)");
    assert_eq!(unreviewed_mark(&run), None, "{}", run.stdout);
    assert_eq!(unreviewed_status(repo, "false").code, 0);
}

#[test]
fn a_target_that_is_gone_or_a_directory_is_stale_without_a_content_reason() {
    let repo = reviewed("a kw\n");
    fs::remove_file(repo.path().join("t.txt")).unwrap();
    assert_stale_without_a_content_reason(&repo);
    // あとからディレクトリになる。
    fs::create_dir(repo.path().join("t.txt")).unwrap();
    assert_stale_without_a_content_reason(&repo);
}

#[test]
fn a_target_that_becomes_a_symbolic_link_is_stale_without_a_content_reason() {
    let repo = reviewed("a kw\n");
    write(&repo, "other.txt", "a kw\n");
    fs::remove_file(repo.path().join("t.txt")).unwrap();
    if repo.symlink("t.txt", "other.txt") {
        assert_stale_without_a_content_reason(&repo);
    } else {
        eprintln!("symbolic links cannot be created here; the symlink case is skipped");
    }
}

fn assert_unreviewed_for(run: &Run, reason: &str) {
    assert_eq!(run.code, 1, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert_eq!(
        unreviewed_mark(run),
        Some(format!("unreviewed ({reason})").as_str()),
        "{}",
        run.stdout
    );
}

#[test]
fn changing_the_mode_after_the_review_makes_the_scenario_unreviewed() {
    let (repo, uids) = workspace(&["scn-a"]);
    write(&repo, "t.txt", "a kw\n");
    bind(&repo, &uids[0], &["t.txt#kw"]);
    review_all(&repo, "false");
    manual(&repo, &uids[0]);
    let run = unreviewed_status(&repo, "false");
    assert_unreviewed_for(
        &run,
        "the verification differs from the reviewed one (reviewed: automated, now: manual)",
    );
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn changing_the_targets_after_the_review_makes_the_scenario_unreviewed() {
    let changes: [(&[&str], &[&str]); 4] = [
        (&["t.txt#kw"], &["t.txt#kw2"]),
        (&["t.txt#kw"], &["u.txt#kw"]),
        (&["t.txt#kw"], &["t.txt#kw", "u.txt#kw"]),
        (&["t.txt#kw", "u.txt#kw"], &["t.txt#kw"]),
    ];
    for (before, after) in changes {
        let (repo, uids) = workspace(&["scn-a"]);
        write(&repo, "t.txt", "a kw kw2\n");
        write(&repo, "u.txt", "b kw\n");
        bind(&repo, &uids[0], before);
        review_all(&repo, "false");
        bind(&repo, &uids[0], after);
        let run = unreviewed_status(&repo, "false");
        assert_unreviewed_for(&run, "the targets differ from the reviewed ones");
    }
}

#[test]
fn reordering_the_targets_after_the_review_keeps_the_review() {
    let (repo, uids) = workspace(&["scn-a"]);
    write(&repo, "t.txt", "a kw\n");
    write(&repo, "u.txt", "b kw\n");
    bind(&repo, &uids[0], &["t.txt#kw", "u.txt#kw"]);
    review_all(&repo, "false");
    bind(&repo, &uids[0], &["u.txt#kw", "t.txt#kw"]);
    assert_no_scenario_state(&unreviewed_status(&repo, "false"));
}

#[test]
fn binding_after_the_review_makes_the_scenario_unreviewed() {
    let (repo, uids) = workspace(&["scn-a"]);
    review_all(&repo, "false");
    write(&repo, "t.txt", "a kw\n");
    bind(&repo, &uids[0], &["t.txt#kw"]);
    assert_unreviewed_for(
        &unreviewed_status(&repo, "false"),
        "the verification differs from the reviewed one (reviewed: none, now: automated)",
    );
}

#[test]
fn every_target_gets_its_own_reason_whatever_the_review_state_of_the_scenario() {
    let (repo, uids) = workspace(&["scn-a"]);
    write(&repo, "ok.txt", "kw\n");
    write(&repo, "moved.txt", "kw\n");
    write(&repo, "edited.txt", "kw\n");
    write(&repo, "gone.txt", "kw\n");
    bind(
        &repo,
        &uids[0],
        &["ok.txt#kw", "moved.txt#kw", "edited.txt#kw", "gone.txt#kw"],
    );
    fs::remove_file(repo.path().join("moved.txt")).unwrap();
    write(&repo, "edited.txt", "kw!\n");
    write(&repo, "gone.txt", "other\n");
    let mark = "binding_stale (moved.txt#kw: not a regular file; edited.txt#kw: fingerprint differs; gone.txt#kw: keyword not found)";
    let run = stale_status(&repo, "false");
    assert_stale(&run, mark);
    let row = run
        .stdout
        .lines()
        .find(|l| l.starts_with("    scenario scn-a"))
        .unwrap();
    assert!(
        row.starts_with(&format!(
            "    scenario scn-a (automated) [{}]: unreviewed (not reviewed), ",
            uids[0]
        )),
        "{row}"
    );
}

#[test]
fn an_automated_binding_outside_a_git_work_tree_stops_status_with_2() {
    let empty = tempfile::tempdir().unwrap();
    let repo = Repo::without_git();
    let uids = workspace_in(&repo, &["scn-a"]);
    write(&repo, "t.txt", "a kw\n");
    fs::create_dir_all(repo.path().join(".markharness/bindings")).unwrap();
    write(
        &repo,
        &format!(".markharness/bindings/{}.yml", uids[0]),
        format!(
            "case_uid: {}\nmode: automated\ntargets:\n- path: t.txt\n  keyword: kw\n  fingerprint: {HEX}\n",
            uids[0]
        ),
    );
    let run = repo.run(&["status"]);
    assert_eq!(run.code, 2, "stdout: {}", run.stdout);
    assert!(run.stderr.contains("Git"), "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
    let run = repo.run_with_path(empty.path(), &["status"]);
    assert_eq!(run.code, 2, "stdout: {}", run.stdout);
}

#[test]
fn fail_on_takes_unguaranteed_and_binding_stale_and_all_six_states() {
    let all = "dangling,unsatisfied,unreviewed,suspect,unguaranteed,binding_stale";
    let (repo, uids) = workspace(&["scn-a", "scn-b"]);
    write(&repo, "t.txt", "a kw\n");
    bind(&repo, &uids[0], &["t.txt#kw"]);
    manual(&repo, &uids[1]);
    assert_eq!(
        repo.run(&["review", "--all-unreviewed", "--by", "tester"])
            .code,
        0
    );
    let fail_on = |states: &str| repo.run(&["status", "--fail-on", states]).code;
    assert_eq!(fail_on(all), 0);
    write(&repo, "t.txt", "a\n");
    assert_eq!(fail_on("binding_stale"), 1);
    assert_eq!(fail_on(all), 1);
    assert_eq!(fail_on("unguaranteed"), 0);
    fs::remove_file(
        repo.path()
            .join(format!(".markharness/bindings/{}.yml", uids[1])),
    )
    .unwrap();
    assert_eq!(fail_on("unguaranteed"), 1);
    assert_eq!(repo.run(&["status"]).code, 0);
}
