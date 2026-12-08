//! 1人運用の一周(承認なし)。空のリポジトリから、CI の `--fail-on` で確認漏れを止めるまで。

mod common;

use std::fs;

use common::{Diff, Repo, Run};

const INPUT: &str = "requirements:
  - id: req-a
    status: accepted
    origin: https://example.com/issues/1
    statement: |
      本文
features:
  - id: feat-a
    title: 題名
    authored_by: human
    description: |
      仕様
    satisfies: [req-a]
";

const REQ_FILE: &str = ".markharness/requirements/req-a.yml";
const CI_FAIL_ON: &str = "unreviewed,suspect,dangling,unsatisfied";

fn ci(repo: &Repo) -> Run {
    repo.run(&["status", "--fail-on", CI_FAIL_ON])
}

fn assert_ci_passes(repo: &Repo) {
    let run = ci(repo);
    assert_eq!(run.code, 0, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

fn assert_ci_stops_with(repo: &Repo, state: &str) {
    let run = ci(repo);
    assert_eq!(run.code, 1, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(run.stdout.contains(state), "{}", run.stdout);
    assert_eq!(run.diff(), Diff::default());
}

/// `init` → `apply` → `review` までを、承認なしで実行した、確認済みのリポジトリ。
fn reviewed_repo() -> Repo {
    let repo = Repo::new();
    repo.set_git_config("user.name", "alice");
    assert_eq!(repo.run(&["init"]).code, 0);
    fs::write(repo.path().join("input.yml"), INPUT).unwrap();
    let applied = repo.run(&["apply", "input.yml"]);
    assert_eq!(applied.code, 0, "stderr: {}", applied.stderr);
    fs::remove_file(repo.path().join("input.yml")).unwrap();
    let reviewed = repo.run(&["review", "--all-unreviewed"]);
    assert_eq!(reviewed.code, 0, "stderr: {}", reviewed.stderr);
    repo
}

#[test]
fn ac_063_ci_stops_on_a_review_gap_and_passes_when_there_is_none() {
    let repo = Repo::new();
    repo.set_git_config("user.name", "alice");
    assert_eq!(repo.run(&["init"]).code, 0);
    fs::write(repo.path().join("input.yml"), INPUT).unwrap();
    assert_eq!(repo.run(&["apply", "input.yml"]).code, 0);

    assert_ci_stops_with(&repo, "unreviewed");

    assert_eq!(repo.run(&["review", "--all-unreviewed"]).code, 0);
    fs::remove_file(repo.path().join("input.yml")).unwrap();
    assert_ci_passes(&repo);

    let req = fs::read_to_string(repo.path().join(REQ_FILE)).unwrap();
    fs::write(
        repo.path().join(REQ_FILE),
        req.replace("本文", "変えた本文"),
    )
    .unwrap();
    assert_ci_stops_with(&repo, "suspect");

    assert_eq!(repo.run(&["review", "--all-suspect"]).code, 0);
    assert_ci_passes(&repo);
}

#[test]
fn ac_030_the_review_remains_across_release_tags() {
    let repo = reviewed_repo();
    repo.commit_all_and_tag("first", "v1.0.0");
    assert_ci_passes(&repo);

    fs::write(repo.path().join("README.md"), "unrelated\n").unwrap();
    repo.commit_all_and_tag("second", "v1.1.0");
    assert_ci_passes(&repo);

    repo.checkout("v1.0.0");
    assert_ci_passes(&repo);
    repo.checkout("v1.1.0");
    assert_ci_passes(&repo);

    let req = fs::read_to_string(repo.path().join(REQ_FILE)).unwrap();
    fs::write(
        repo.path().join(REQ_FILE),
        req.replace("本文", "変えた本文"),
    )
    .unwrap();
    assert_ci_stops_with(&repo, "suspect");
}
