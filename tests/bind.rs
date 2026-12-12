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
    scenarios:
      - id: scn-a
        title: シナリオ
        authored_by: ai
        steps: [実行する]
        results: [成功する]
";

const HELLO: &str = "hello keyword\n";
const HELLO_SHA: &str = "c6f482faaf07bbaa54bf6dcc1812a922733ab1f0441444a5254f2adee5fa0b2e";
const LF_SHA: &str = "953168eb2964e8d2c29bcd1e40d96c6f22835819653dbd5e2eb6752fdeefbf95";
const BINARY: &[u8] = b"a\xff\xfekw\x00";
const BINARY_SHA: &str = "8e387de5ab8adc97ea795e44a27983c637c32ff59393a11cfe32aa1bc2617a73";
const MORE_SHA: &str = "f7799fbdbf03898007f82f13d29d99d0afc36e64c1ac45aa91e92e6c351c9635";

/// リポジトリと、そこへ `apply` した Scenario の UID。
fn workspace() -> (Repo, String) {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    let scenario = apply(&repo, SCENARIOS);
    (repo, scenario)
}

fn apply(repo: &Repo, input: &str) -> String {
    fs::write(repo.path().join("input.yml"), input).unwrap();
    let run = repo.run(&["apply", "input.yml"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    fs::remove_file(repo.path().join("input.yml")).unwrap();
    run.stdout
        .lines()
        .find(|l| l.starts_with("created scenario"))
        .map(|l| {
            let start = l.find('(').unwrap() + 1;
            l[start..start + 26].to_string()
        })
        .expect("the scenario UID")
}

fn feature_uid(repo: &Repo) -> String {
    let feature = read(repo, ".markharness/features/feat-a/feature.yml");
    feature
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

fn binding_file(uid: &str) -> String {
    format!(".markharness/bindings/{uid}.yml")
}

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn automated(uid: &str, target: &str) -> Vec<String> {
    ["bind", uid, "--mode", "automated", "--target", target]
        .map(String::from)
        .to_vec()
}

fn bind(repo: &Repo, args: &[String]) -> Run {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    repo.run(&args)
}

fn assert_rejected(run: &Run, needle: &str) {
    assert_eq!(run.code, 2, "stdout: {} stderr: {}", run.stdout, run.stderr);
    assert!(
        run.stderr.contains(needle),
        "{needle:?} が無い: {}",
        run.stderr
    );
    assert_eq!(run.diff(), Diff::default());
}

/// 保存済みの Binding を置き、`status` と `apply` が構造エラーで拒否することを確かめる。
fn assert_stored_binding_is_a_structure_error(repo: &Repo, uid: &str, content: &str, needle: &str) {
    write(repo, &binding_file(uid), content);
    write(repo, "empty.yml", "{}\n");
    for args in [&["status"][..], &["apply", "empty.yml"]] {
        let run = repo.run(args);
        assert_eq!(run.code, 1, "{args:?}: {}", run.stderr);
        assert!(run.stderr.contains("structure error"), "{}", run.stderr);
        assert!(run.stderr.contains(needle), "{needle:?}: {}", run.stderr);
    }
}

fn stored(uid: &str, body: &str) -> String {
    format!("case_uid: {uid}\n{body}")
}

fn automated_content(uid: &str, fingerprint: &str) -> String {
    format!(
        "case_uid: {uid}\nmode: automated\ntargets:\n- path: t.txt\n  keyword: keyword\n  \
         fingerprint: {fingerprint}\n"
    )
}

#[test]
fn a_declared_automated_binding_records_the_stored_fingerprint_and_writes_only_its_file() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    let run = bind(&repo, &automated(&uid, "t.txt#keyword"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run.stdout.contains(&uid), "{}", run.stdout);
    assert_eq!(
        run.diff(),
        Diff {
            added: vec![p(&binding_file(&uid))],
            ..Diff::default()
        }
    );
    assert_eq!(
        read(&repo, &binding_file(&uid)),
        automated_content(&uid, HELLO_SHA)
    );
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn several_targets_are_all_recorded() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    write(&repo, "dir/e2e.txt", "e2e keyword\n");
    let mut args = automated(&uid, "t.txt#keyword");
    args.extend(["--target".into(), "dir/e2e.txt#e2e".into()]);
    assert_eq!(bind(&repo, &args).code, 0);
    let stored = read(&repo, &binding_file(&uid));
    assert!(stored.contains("path: t.txt"), "{stored}");
    assert!(stored.contains("path: dir/e2e.txt"), "{stored}");
}

#[test]
fn ac_026_automated_without_a_target_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    let run = repo.run(&["bind", &uid, "--mode", "automated"]);
    assert_rejected(&run, "--target");
}

#[test]
fn ac_026_a_stored_automated_binding_without_targets_is_a_structure_error() {
    let (repo, uid) = workspace();
    for body in ["mode: automated\n", "mode: automated\ntargets: []\n"] {
        assert_stored_binding_is_a_structure_error(
            &repo,
            &uid,
            &stored(&uid, body),
            &binding_file(&uid),
        );
    }
}

#[test]
fn ac_036_a_binding_without_a_scenario_is_a_structure_error() {
    let (repo, _) = workspace();
    let other = "01J8AAAAAAAAAAAAAAAAAAAAAA";
    assert_stored_binding_is_a_structure_error(
        &repo,
        other,
        &stored(other, "mode: manual\n"),
        "no scenario has the UID",
    );
}

#[test]
fn a_binding_whose_case_uid_differs_from_its_file_name_is_a_structure_error() {
    let (repo, uid) = workspace();
    let other = "01J8AAAAAAAAAAAAAAAAAAAAAA";
    assert_stored_binding_is_a_structure_error(
        &repo,
        other,
        &stored(&uid, "mode: manual\n"),
        "does not match the file name",
    );
}

#[test]
fn ac_042_manual_with_a_target_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    let run = repo.run(&[
        "bind",
        &uid,
        "--mode",
        "manual",
        "--target",
        "t.txt#keyword",
    ]);
    assert_rejected(&run, "--target");
}

#[test]
fn ac_042_a_stored_manual_binding_with_targets_is_a_structure_error() {
    let (repo, uid) = workspace();
    for targets in [
        "targets: []\n",
        "targets:\n- path: t.txt\n  keyword: k\n  fingerprint: f\n",
    ] {
        assert_stored_binding_is_a_structure_error(
            &repo,
            &uid,
            &stored(&uid, &format!("mode: manual\n{targets}")),
            "not allowed with `mode: manual`",
        );
    }
}

#[test]
fn ac_043_the_target_is_split_at_the_first_hash() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", "a#b\n");
    let run = bind(&repo, &automated(&uid, "t.txt#a#b"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let stored = read(&repo, &binding_file(&uid));
    assert!(stored.contains("path: t.txt\n"), "{stored}");
    assert!(stored.contains("keyword: a#b\n"), "{stored}");
}

#[test]
fn a_target_without_a_hash_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    assert_rejected(&bind(&repo, &automated(&uid, "t.txt")), "`#`");
}

#[test]
fn ac_092_a_project_root_outside_a_git_work_tree_is_rejected_without_writing() {
    let repo = Repo::without_git();
    assert_eq!(repo.run(&["init"]).code, 0);
    let uid = apply(&repo, SCENARIOS);
    write(&repo, "t.txt", HELLO);
    assert_rejected(&bind(&repo, &automated(&uid, "t.txt#keyword")), "Git");
}

#[test]
fn ac_092_a_missing_git_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    let empty = tempfile::tempdir().unwrap();
    let args = automated(&uid, "t.txt#keyword");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    assert_rejected(&repo.run_with_path(empty.path(), &args), "git");
}

#[test]
fn a_manual_binding_needs_no_git() {
    let repo = Repo::without_git();
    assert_eq!(repo.run(&["init"]).code, 0);
    let uid = apply(&repo, SCENARIOS);
    let run = repo.run(&["bind", &uid, "--mode", "manual"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        read(&repo, &binding_file(&uid)),
        stored(&uid, "mode: manual\n")
    );
}

#[test]
fn ac_095_an_untracked_file_can_be_bound_and_the_binding_survives_a_commit() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    let args = automated(&uid, "t.txt#keyword");
    assert_eq!(bind(&repo, &args).code, 0);
    let before = read(&repo, &binding_file(&uid));
    repo.commit_all_and_tag("commit", "v1");
    let run = bind(&repo, &args);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
    assert_eq!(read(&repo, &binding_file(&uid)), before);
}

#[test]
fn ac_095_the_fingerprint_follows_the_stored_form_not_the_work_tree_bytes() {
    let (repo, uid) = workspace();
    write(&repo, ".gitattributes", "t.txt text\n");
    write(&repo, "t.txt", "a\r\nkw\r\n");
    let run = bind(&repo, &automated(&uid, "t.txt#kw"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        read(&repo, &binding_file(&uid)).contains(&format!("fingerprint: {LF_SHA}\n")),
        "{}",
        read(&repo, &binding_file(&uid))
    );
}

#[test]
fn ac_096_an_ignored_file_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, ".gitignore", "t.txt\n");
    write(&repo, "t.txt", HELLO);
    assert_rejected(&bind(&repo, &automated(&uid, "t.txt#keyword")), "ignore");
}

#[test]
fn ac_097_wrong_targets_and_scenarios_are_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    fs::create_dir_all(repo.path().join("dir")).unwrap();
    let unknown = "01J8AAAAAAAAAAAAAAAAAAAAAA";
    assert_rejected(
        &bind(&repo, &automated(unknown, "t.txt#keyword")),
        "not the UID of a scenario",
    );
    assert_rejected(
        &bind(&repo, &automated(&uid, "nope.txt#keyword")),
        "not exist",
    );
    assert_rejected(&bind(&repo, &automated(&uid, "dir#keyword")), "directory");
    assert_rejected(&bind(&repo, &automated(&uid, "t.txt#missing")), "not found");
    if repo.symlink("link.txt", "t.txt") {
        assert_rejected(
            &bind(&repo, &automated(&uid, "link.txt#keyword")),
            "symbolic link",
        );
    } else {
        eprintln!("symbolic links cannot be created here; the symlink case is skipped");
    }
}

#[test]
fn ac_097_the_uid_of_a_feature_is_not_a_scenario() {
    let (repo, _) = workspace();
    write(&repo, "t.txt", HELLO);
    let uid = feature_uid(&repo);
    assert_rejected(
        &bind(&repo, &automated(&uid, "t.txt#keyword")),
        "not the UID of a scenario",
    );
}

const BAD_PATHS: [&str; 6] = [
    "/abs.txt",
    "a\\b.txt",
    "./t.txt",
    "a/../t.txt",
    "dir/",
    "a//b.txt",
];

#[test]
fn ac_098_malformed_paths_are_rejected_by_bind_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    for path in BAD_PATHS {
        assert_rejected(
            &bind(&repo, &automated(&uid, &format!("{path}#keyword"))),
            "invalid target path",
        );
    }
}

#[test]
fn ac_098_malformed_paths_in_a_stored_binding_are_structure_errors() {
    let (repo, uid) = workspace();
    for path in BAD_PATHS {
        let content = format!(
            "case_uid: {uid}\nmode: automated\ntargets:\n- path: {path:?}\n  keyword: k\n  \
             fingerprint: f\n"
        );
        assert_stored_binding_is_a_structure_error(&repo, &uid, &content, "invalid target path");
    }
}

#[test]
fn ac_099_an_empty_keyword_and_a_repeated_pair_are_rejected_by_bind_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    assert_rejected(&bind(&repo, &automated(&uid, "t.txt#")), "empty");
    let mut args = automated(&uid, "t.txt#keyword");
    args.extend(["--target".into(), "t.txt#keyword".into()]);
    assert_rejected(&bind(&repo, &args), "more than once");
}

#[test]
fn ac_099_an_empty_keyword_and_a_repeated_pair_in_a_stored_binding_are_structure_errors() {
    let (repo, uid) = workspace();
    let empty = format!(
        "case_uid: {uid}\nmode: automated\ntargets:\n- path: t.txt\n  keyword: ''\n  fingerprint: f\n"
    );
    assert_stored_binding_is_a_structure_error(&repo, &uid, &empty, "empty");
    let twice = format!(
        "case_uid: {uid}\nmode: automated\ntargets:\n- path: t.txt\n  keyword: k\n  \
         fingerprint: f\n- path: t.txt\n  keyword: k\n  fingerprint: g\n"
    );
    assert_stored_binding_is_a_structure_error(&repo, &uid, &twice, "more than once");
}

#[test]
fn ac_100_new_targets_replace_the_old_ones_and_manual_removes_them() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    write(&repo, "u.txt", "other keyword\n");
    assert_eq!(bind(&repo, &automated(&uid, "t.txt#keyword")).code, 0);
    assert_eq!(bind(&repo, &automated(&uid, "u.txt#other")).code, 0);
    let stored = read(&repo, &binding_file(&uid));
    assert!(stored.contains("path: u.txt"), "{stored}");
    assert!(!stored.contains("t.txt"), "{stored}");
    let run = repo.run(&["bind", &uid, "--mode", "manual"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(read(&repo, &binding_file(&uid)), stored_manual(&uid));
}

fn stored_manual(uid: &str) -> String {
    stored(uid, "mode: manual\n")
}

#[test]
fn ac_100_declaring_the_same_content_again_changes_nothing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    let args = automated(&uid, "t.txt#keyword");
    assert_eq!(bind(&repo, &args).code, 0);
    let run = bind(&repo, &args);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
    let manual = ["bind", uid.as_str(), "--mode", "manual"];
    assert_eq!(repo.run(&manual).code, 0);
    assert_eq!(repo.run(&manual).diff(), Diff::default());
}

#[test]
fn ac_101_a_missing_mode_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    let run = repo.run(&["bind", &uid, "--target", "t.txt#keyword"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn ac_104_keywords_are_case_sensitive_and_match_non_utf8_files_by_bytes() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", "Hello\n");
    assert_rejected(&bind(&repo, &automated(&uid, "t.txt#hello")), "not found");
    write(&repo, "b.bin", BINARY);
    let run = bind(&repo, &automated(&uid, "b.bin#kw"));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        read(&repo, &binding_file(&uid)).contains(&format!("fingerprint: {BINARY_SHA}\n")),
        "{}",
        read(&repo, &binding_file(&uid))
    );
}

#[test]
fn a_structure_error_stops_bind_with_exit_1() {
    let (repo, uid) = workspace();
    write(&repo, ".markharness/requirements/bad.yml", "unknown: 1\n");
    let run = repo.run(&["bind", &uid, "--mode", "manual"]);
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(run.diff(), Diff::default());
}

#[test]
fn removing_a_scenario_through_apply_removes_its_binding() {
    let (repo, uid) = workspace();
    assert_eq!(repo.run(&["bind", &uid, "--mode", "manual"]).code, 0);
    write(&repo, "input.yml", format!("remove: [{uid}]\n"));
    let run = repo.run(&["apply", "input.yml"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains(&format!("removed {}", binding_file(&uid))),
        "{}",
        run.stdout
    );
    assert!(run.diff().removed.contains(&p(&binding_file(&uid))));
    assert_eq!(repo.run(&["status"]).code, 0);
}

#[test]
fn renaming_a_scenario_through_apply_keeps_its_binding() {
    let (repo, uid) = workspace();
    assert_eq!(repo.run(&["bind", &uid, "--mode", "manual"]).code, 0);
    let feature = feature_uid(&repo);
    write(
        &repo,
        "input.yml",
        format!(
            "features:\n  - uid: {feature}\n    scenarios:\n      - uid: {uid}\n        id: scn-b\n"
        ),
    );
    let run = repo.run(&["apply", "input.yml"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let diff = run.diff();
    assert!(!diff.removed.contains(&p(&binding_file(&uid))), "{diff:?}");
    assert!(!diff.changed.contains(&p(&binding_file(&uid))), "{diff:?}");
    assert_eq!(repo.run(&["status"]).code, 0);
}

fn refresh(uid: &str) -> Vec<String> {
    ["bind", uid, "--refresh"].map(String::from).to_vec()
}

#[test]
fn ac_102_refresh_without_a_binding_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    assert_rejected(&bind(&repo, &refresh(&uid)), "no binding");
}

#[test]
fn ac_102_refresh_of_a_manual_binding_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    assert_eq!(repo.run(&["bind", &uid, "--mode", "manual"]).code, 0);
    assert_rejected(&bind(&repo, &refresh(&uid)), "manual");
}

#[test]
fn ac_102_refresh_with_mode_or_target_is_rejected_without_writing() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    assert_eq!(bind(&repo, &automated(&uid, "t.txt#keyword")).code, 0);
    for extra in [&["--mode", "automated"][..], &["--target", "t.txt#keyword"]] {
        let mut args = refresh(&uid);
        args.extend(extra.iter().map(|s| s.to_string()));
        let run = bind(&repo, &args);
        assert_eq!(run.code, 2, "{extra:?}: {}", run.stderr);
        assert_eq!(run.diff(), Diff::default());
    }
}

#[test]
fn ac_103_one_missing_keyword_or_path_updates_no_target() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    write(&repo, "u.txt", "other keyword\n");
    let mut args = automated(&uid, "t.txt#keyword");
    args.extend(["--target".into(), "u.txt#other".into()]);
    assert_eq!(bind(&repo, &args).code, 0);
    write(&repo, "t.txt", "hello keyword\nmore\n");
    write(&repo, "u.txt", "no longer\n");
    assert_rejected(&bind(&repo, &refresh(&uid)), "not found");
    fs::remove_file(repo.path().join("u.txt")).unwrap();
    assert_rejected(&bind(&repo, &refresh(&uid)), "not exist");
}

#[test]
fn refresh_updates_only_the_fingerprints() {
    let (repo, uid) = workspace();
    write(&repo, "t.txt", HELLO);
    assert_eq!(bind(&repo, &automated(&uid, "t.txt#keyword")).code, 0);
    write(&repo, "t.txt", "hello keyword\nmore\n");
    let run = bind(&repo, &refresh(&uid));
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(
        run.diff(),
        Diff {
            changed: vec![p(&binding_file(&uid))],
            ..Diff::default()
        }
    );
    assert_eq!(
        read(&repo, &binding_file(&uid)),
        automated_content(&uid, MORE_SHA)
    );
}
