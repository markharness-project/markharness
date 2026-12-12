//! `status` の、Feature の保証(`unguaranteed`)と Binding(`binding_stale`)の判定。

mod common;

use std::fs;

use common::{Diff, Repo, Run};

fn requirement(statement: &str) -> String {
    format!(
        "requirements:\n  - id: req-a\n    status: accepted\n    origin: o\n    statement: {statement}\n"
    )
}

/// `scenarios` は、Scenario の `id`。Feature `feat-a` に、順に作る。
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

/// 初期化したリポジトリに `input` を `apply` し、作られた Scenario の UID を、作った順に返す。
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
fn ac_023_a_feature_without_a_scenario_is_unguaranteed_and_stops_fail_on() {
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
fn ac_024_a_scenario_without_a_binding_makes_its_feature_unguaranteed() {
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
fn ac_025_a_manual_binding_without_targets_is_a_declared_verification() {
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
fn ac_090_unguaranteed_lists_only_the_scenarios_without_a_binding() {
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
fn ac_094_status_without_an_automated_binding_does_not_use_git() {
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
fn ac_109_unguaranteed_is_judged_apart_from_the_other_states_of_the_feature() {
    let (repo, _) = workspace(&[]);
    let by = ["review", "--all-unreviewed", "--by", "tester"];
    assert_eq!(repo.run(&by).code, 0);
    // suspect(本文が変わる)、dangling(要求が rejected)、unreviewed(authored_by が変わる)。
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
