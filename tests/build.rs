mod common;

use std::fs;
use std::path::PathBuf;

use common::{Diff, Repo, Run};

const SCENARIOS: &str = "requirements:
  - id: req-a
    status: accepted
    origin: o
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
        - 前提を確かめる
    scenarios:
      - id: scn-a
        title: シナリオ
        authored_by: ai
        steps:
          - use: prepare
          - 実行する
        results: [成功する]
";

const OTHER_UID: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";

fn workspace_with_scenario() -> (Repo, String) {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    let run = apply(&repo, SCENARIOS);
    let uid = run
        .stdout
        .lines()
        .find(|l| l.starts_with("created scenario"))
        .map(|l| {
            let start = l.find('(').unwrap() + 1;
            l[start..start + 26].to_string()
        })
        .expect("the scenario UID");
    (repo, uid)
}

fn apply(repo: &Repo, input: &str) -> Run {
    write(repo, "input.yml", input);
    let run = repo.run(&["apply", "input.yml"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    fs::remove_file(repo.path().join("input.yml")).unwrap();
    run
}

fn feature_uid(repo: &Repo) -> String {
    read(repo, ".markharness/features/feat-a/feature.yml")
        .lines()
        .next()
        .unwrap()
        .trim_start_matches("uid: ")
        .to_string()
}

fn write(repo: &Repo, rel: &str, content: impl AsRef<[u8]>) {
    let path = repo.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(repo: &Repo, rel: &str) -> String {
    fs::read_to_string(repo.path().join(rel)).unwrap()
}

fn generated(uid: &str) -> String {
    format!(".markharness/generated/{uid}.yml")
}

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn added(paths: &[&str]) -> Diff {
    Diff {
        added: paths.iter().map(|s| p(s)).collect(),
        ..Diff::default()
    }
}

#[test]
fn build_writes_a_test_case_with_the_common_steps_expanded() {
    let (repo, uid) = workspace_with_scenario();
    let feat = feature_uid(&repo);

    let run = repo.run(&["build"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, format!("created {}\n", generated(&uid)));
    assert_eq!(run.diff(), added(&[&generated(&uid)]));
    let stored = read(&repo, &generated(&uid));
    let (head, tail) = stored.split_once("case_revision: ").unwrap();
    let (revision, tail) = tail.split_once('\n').unwrap();
    assert_eq!(head, format!("case_uid: {uid}\n"));
    assert_eq!(revision.len(), 64);
    assert!(revision.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(
        tail,
        format!(
            "feature_uid: {feat}\nid: scn-a\ntitle: シナリオ\nsteps:\n- 前提を用意する\n\
             - 前提を確かめる\n- 実行する\nresults:\n- 成功する\n"
        )
    );
}

#[test]
fn building_twice_changes_nothing_the_second_time() {
    let (repo, _) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);

    let run = repo.run(&["build"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, "");
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn build_rewrites_only_the_file_that_differs() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    let good = read(&repo, &generated(&uid));
    write(&repo, &generated(&uid), "edited by hand\n");

    let run = repo.run(&["build"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, format!("updated {}\n", generated(&uid)));
    assert_eq!(read(&repo, &generated(&uid)), good);
}

#[test]
fn build_creates_the_generated_directory_when_it_is_missing() {
    let (repo, uid) = workspace_with_scenario();
    fs::remove_dir_all(repo.path().join(".markharness/generated")).unwrap();

    let run = repo.run(&["build"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(repo.path().join(generated(&uid)).exists());
}

#[test]
fn a_description_change_of_the_feature_does_not_change_the_test_case() {
    let (repo, _) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    let feat = feature_uid(&repo);
    apply(
        &repo,
        &format!("features:\n  - uid: {feat}\n    description: 変えた\n    title: 別の題名\n"),
    );

    assert_eq!(repo.run(&["build", "--check"]).code, 0);
}

#[test]
fn ac_105_files_that_are_not_ulid_named_are_neither_changed_nor_reported() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    let strays = [
        ".markharness/generated/notes.txt",
        ".markharness/generated/not-a-ulid.yml",
        ".markharness/generated/01j8aaaaaaaaaaaaaaaaaaaaaa.yml",
        ".markharness/generated/01J8AAAAAAAAAAAAAAAAAAAAAA.yaml",
        ".markharness/generated/01J8AAAAAAAAAAAAAAAAAAAAAAA.yml",
        ".markharness/generated/sub/01J8AAAAAAAAAAAAAAAAAAAAAA.yml",
    ];
    for stray in strays {
        write(&repo, stray, "stray\n");
    }
    fs::create_dir_all(
        repo.path()
            .join(".markharness/generated/01J8AAAAAAAAAAAAAAAAAAAAAB.yml"),
    )
    .unwrap();
    assert!(repo.path().join(".markharness/generated/.keep").exists());

    for args in [&["build", "--check"][..], &["build"]] {
        let run = repo.run(args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "");
        assert_eq!(run.diff(), Diff::default());
    }
    assert!(repo.path().join(generated(&uid)).exists());
}

#[test]
fn ac_106_check_reports_a_missing_generated_file_and_writes_nothing() {
    let (repo, uid) = workspace_with_scenario();

    let run = repo.run(&["build", "--check"]);

    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, format!("missing {}\n", generated(&uid)));
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_106_check_reports_a_generated_file_whose_content_differs() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    write(&repo, &generated(&uid), "edited by hand\n");

    let run = repo.run(&["build", "--check"]);

    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, format!("differs {}\n", generated(&uid)));
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_106_check_reports_a_generated_file_without_a_scenario() {
    let (repo, _) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    write(&repo, &generated(OTHER_UID), "orphan\n");

    let run = repo.run(&["build", "--check"]);

    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, format!("orphaned {}\n", generated(OTHER_UID)));
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn check_exits_with_0_when_nothing_differs() {
    let (repo, _) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);

    let run = repo.run(&["build", "--check"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, "");
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn build_removes_a_generated_file_without_a_scenario() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    write(&repo, &generated(OTHER_UID), "orphan\n");

    let run = repo.run(&["build"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.stdout, format!("removed {}\n", generated(OTHER_UID)));
    assert_eq!(run.diff().removed, vec![p(&generated(OTHER_UID))]);
    assert!(repo.path().join(generated(&uid)).exists());
}

fn assert_build_rejects_without_touching_generated(repo: &Repo, needle: &str) {
    write(repo, &generated(OTHER_UID), "orphan\n");
    for args in [&["build"][..], &["build", "--check"]] {
        let run = repo.run(args);
        assert_eq!(run.code, 1, "{args:?}: {}", run.stderr);
        assert!(run.stderr.contains("structure error"), "{}", run.stderr);
        assert!(run.stderr.contains(needle), "{needle:?}: {}", run.stderr);
        assert_eq!(run.stdout, "");
        assert_eq!(run.diff(), Diff::default());
    }
}

#[test]
fn ac_107_a_structure_error_stops_generation_deletion_and_the_diff_check() {
    let (repo, _) = workspace_with_scenario();
    write(
        &repo,
        ".markharness/requirements/unknown-field.yml",
        "x: 1\n",
    );
    assert_build_rejects_without_touching_generated(&repo, "unknown-field.yml");
}

#[test]
fn ac_026_a_stored_automated_binding_without_targets_is_rejected_by_build() {
    for body in ["mode: automated\n", "mode: automated\ntargets: []\n"] {
        let (repo, uid) = workspace_with_scenario();
        write(
            &repo,
            &format!(".markharness/bindings/{uid}.yml"),
            format!("case_uid: {uid}\n{body}"),
        );
        assert_build_rejects_without_touching_generated(&repo, &uid);
    }
}

#[test]
fn ac_042_a_stored_manual_binding_with_targets_is_rejected_by_build() {
    let (repo, uid) = workspace_with_scenario();
    write(
        &repo,
        &format!(".markharness/bindings/{uid}.yml"),
        format!(
            "case_uid: {uid}\nmode: manual\ntargets:\n- path: t.txt\n  keyword: k\n  fingerprint: f\n"
        ),
    );
    assert_build_rejects_without_touching_generated(&repo, &uid);
}

#[test]
fn ac_064_a_feature_with_empty_satisfies_is_rejected_by_build() {
    let (repo, _) = workspace_with_scenario();
    let path = ".markharness/features/feat-a/feature.yml";
    let mut lines: Vec<String> = read(&repo, path).lines().map(String::from).collect();
    let at = lines.iter().position(|l| l == "satisfies:").unwrap();
    lines[at] = "satisfies: []".to_string();
    lines.remove(at + 1);
    write(&repo, path, lines.join("\n") + "\n");
    assert_build_rejects_without_touching_generated(&repo, "satisfies");
}

#[test]
fn ac_108_apply_and_review_leave_generated_alone() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["build"]).code, 0);
    write(&repo, &generated(OTHER_UID), "orphan\n");
    let feat = feature_uid(&repo);

    for run in [
        apply(
            &repo,
            &format!(
                "features:\n  - uid: {feat}\n    scenarios:\n      - id: scn-b\n        title: t\n        \
                 authored_by: ai\n        steps: [x]\n        results: [y]\n      - uid: {uid}\n        \
                 results: [変えた]\n"
            ),
        ),
        repo.run(&["review", "--all-unreviewed", "--by", "bob"]),
    ] {
        assert_eq!(run.code, 0, "stderr: {}", run.stderr);
        let touched = [run.diff().added, run.diff().removed, run.diff().changed].concat();
        assert!(
            touched
                .iter()
                .all(|f| !f.starts_with(".markharness/generated")),
            "{touched:?}"
        );
    }
}

#[test]
fn ac_035_removing_a_scenario_removes_its_binding_and_then_its_test_case() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["bind", &uid, "--mode", "manual"]).code, 0);
    assert_eq!(repo.run(&["build"]).code, 0);

    let run = apply(&repo, &format!("remove: [{uid}]\n"));
    assert!(
        run.diff()
            .removed
            .contains(&p(&format!(".markharness/bindings/{uid}.yml")))
    );
    assert!(repo.path().join(generated(&uid)).exists());

    let check = repo.run(&["build", "--check"]);
    assert_eq!(check.code, 1, "stderr: {}", check.stderr);
    assert_eq!(check.stdout, format!("orphaned {}\n", generated(&uid)));
    assert_eq!(check.diff(), Diff::default());

    let build = repo.run(&["build"]);
    assert_eq!(build.code, 0, "stderr: {}", build.stderr);
    assert_eq!(build.stdout, format!("removed {}\n", generated(&uid)));
    assert_eq!(build.diff().removed, vec![p(&generated(&uid))]);
    assert_eq!(repo.run(&["build", "--check"]).code, 0);
}

#[test]
fn ac_051_and_ac_086_renaming_a_feature_keeps_the_review_the_binding_and_the_test_case() {
    let (repo, uid) = workspace_with_scenario();
    assert_eq!(repo.run(&["bind", &uid, "--mode", "manual"]).code, 0);
    assert_eq!(
        repo.run(&["review", "--all-unreviewed", "--by", "bob"])
            .code,
        0
    );
    assert_eq!(repo.run(&["build"]).code, 0);
    let scenario = read(&repo, ".markharness/features/feat-a/scn-a.yml");
    let binding = read(&repo, &format!(".markharness/bindings/{uid}.yml"));
    assert!(scenario.contains("reviewed:"), "{scenario}");
    let feat = feature_uid(&repo);

    apply(
        &repo,
        &format!("features:\n  - uid: {feat}\n    id: feat-b\n"),
    );

    assert_eq!(
        read(&repo, ".markharness/features/feat-b/scn-a.yml"),
        scenario
    );
    assert_eq!(
        read(&repo, &format!(".markharness/bindings/{uid}.yml")),
        binding
    );
    let status = repo.run(&["status", "--fail-on", "unreviewed,suspect"]);
    assert_eq!(status.code, 0, "{}{}", status.stdout, status.stderr);
    assert_eq!(repo.run(&["build", "--check"]).code, 0);
}
