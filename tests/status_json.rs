mod common;

use std::fs;

use common::{Repo, Run};
use serde_json::Value;

const U1: &str = "01J8AAAAAAAAAAAAAAAAAAAAAA";
const U2: &str = "01J8BBBBBBBBBBBBBBBBBBBBBB";
const U3: &str = "01J8CCCCCCCCCCCCCCCCCCCCCC";
const U4: &str = "01J8DDDDDDDDDDDDDDDDDDDDDD";
const U5: &str = "01J8EEEEEEEEEEEEEEEEEEEEEE";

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
         title: 題 {id}\nstatement: |\n  本文 {id}\n"
    )
}

fn feature(uid: &str, id: &str, satisfies: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\ntitle: 題名\nauthored_by: human\ndescription: |\n  仕様 {id}\n\
         satisfies: {satisfies}\n"
    )
}

fn scenario(uid: &str, id: &str, steps: &str) -> String {
    format!(
        "uid: {uid}\nid: {id}\ntitle: 題名\nauthored_by: human\nsteps: {steps}\n\
         results: [結果]\n"
    )
}

fn json_status(repo: &Repo, extra: &[&str]) -> (Run, Value) {
    let mut args = vec!["status", "--json"];
    args.extend_from_slice(extra);
    let run = repo.run(&args);
    let value = serde_json::from_str(&run.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}\nstderr: {}", run.stdout, run.stderr));
    (run, value)
}

fn elements<'a>(output: &'a Value, kind: &str) -> &'a [Value] {
    output[kind].as_array().unwrap_or_else(|| panic!("{kind}"))
}

fn element<'a>(output: &'a Value, kind: &str, uid: &str) -> &'a Value {
    elements(output, kind)
        .iter()
        .find(|e| e["uid"] == uid)
        .unwrap_or_else(|| panic!("{kind} {uid} is missing in {output}"))
}

fn reviewed_workspace() -> Repo {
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
    write(
        &repo,
        ".markharness/features/feat-a/sc-a.yml",
        scenario(U3, "sc-a", "[手順]"),
    );
    assert_eq!(repo.run(&["bind", U3, "--mode", "manual"]).code, 0);
    let review = repo.run(&["review", "--all-unreviewed", "--by", "tester"]);
    assert_eq!(review.code, 0, "stderr: {}", review.stderr);
    repo
}

#[test]
fn json_lists_elements_without_states() {
    let repo = reviewed_workspace();
    let (run, output) = json_status(&repo, &[]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    for kind in ["requirements", "features", "scenarios"] {
        let list = elements(&output, kind);
        assert_eq!(list.len(), 1, "{kind}");
        assert_eq!(list[0]["states"], Value::Array(vec![]), "{kind}");
    }
}

#[test]
fn json_carries_format_version() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    let (run, output) = json_status(&repo, &[]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert_eq!(output["format_version"], serde_json::json!(0));
}

#[test]
fn json_lists_each_element_once() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U2, "req-b"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U3, "feat-a", &format!("[{U1}, {U2}]")),
    );
    let (_, output) = json_status(&repo, &[]);
    let features = elements(&output, "features");
    assert_eq!(features.len(), 1);
    assert_eq!(features[0]["satisfies"], serde_json::json!([U1, U2]));
}

#[test]
fn json_elements_are_ordered_by_path() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-c.yml",
        requirement(U1, "req-c"),
    );
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U2, "req-a"),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U3, "req-b"),
    );
    let (_, output) = json_status(&repo, &[]);
    let paths: Vec<&str> = elements(&output, "requirements")
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            ".markharness/requirements/req-a.yml",
            ".markharness/requirements/req-b.yml",
            ".markharness/requirements/req-c.yml",
        ]
    );
}

#[test]
fn json_requirement_carries_strictdoc_statement() {
    const MID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let repo = initialized();
    write(
        &repo,
        "docs/req.sdoc",
        format!(
            "[DOCUMENT]\nTITLE: Fixture\nOPTIONS:\n  ENABLE_MID: True\n\n\
             [REQUIREMENT]\nMID: {MID}\nSTATEMENT: 本文A\n"
        ),
    );
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        format!("uid: {U1}\nid: req-a\nstatus: accepted\norigin: o\nsource:\n  mid: {MID}\n"),
    );
    let (run, output) = json_status(&repo, &[]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let req = element(&output, "requirements", U1);
    assert_eq!(req["statement"].as_str().unwrap().trim(), "本文A");
    assert_eq!(req["source"]["mid"], MID);
}

fn states<'a>(output: &'a Value, kind: &str, uid: &str) -> &'a Value {
    &element(output, kind, uid)["states"]
}

#[test]
fn json_requirement_carries_its_states() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        format!("{}unknowns: [不明点]\n", requirement(U2, "req-b")),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U3, "feat-a", &format!("[{U2}]")),
    );
    let (_, output) = json_status(&repo, &[]);
    assert_eq!(
        states(&output, "requirements", U1),
        &serde_json::json!([{"state": "unsatisfied"}])
    );
    assert_eq!(
        states(&output, "requirements", U2),
        &serde_json::json!([{"state": "accepted_with_unknowns"}])
    );
}

#[test]
fn json_suspect_is_given_per_requirement() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        requirement(U2, "req-b"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U3, "feat-a", &format!("[{U2}, {U1}]")),
    );
    write(
        &repo,
        ".markharness/features/feat-a/sc-a.yml",
        scenario(U4, "sc-a", "[手順]"),
    );
    assert_eq!(repo.run(&["bind", U4, "--mode", "manual"]).code, 0);
    assert_eq!(
        repo.run(&["review", "--all-unreviewed", "--by", "tester"])
            .code,
        0
    );
    for (uid, id) in [(U1, "req-a"), (U2, "req-b")] {
        write(
            &repo,
            &format!(".markharness/requirements/{id}.yml"),
            requirement(uid, id).replace("本文", "書き換えた本文"),
        );
    }
    let (_, output) = json_status(&repo, &[]);
    assert_eq!(
        states(&output, "features", U3),
        &serde_json::json!([
            {"state": "suspect", "requirement": U1},
            {"state": "suspect", "requirement": U2},
        ])
    );
}

#[test]
fn json_unguaranteed_carries_reason() {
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
    write(
        &repo,
        ".markharness/features/feat-b/feature.yml",
        feature(U3, "feat-b", &format!("[{U1}]")),
    );
    write(
        &repo,
        ".markharness/features/feat-b/sc-a.yml",
        scenario(U4, "sc-a", "[手順]"),
    );
    let (_, output) = json_status(&repo, &[]);
    let unguaranteed = |uid| {
        let all = states(&output, "features", uid).as_array().unwrap();
        all.iter()
            .filter(|s| s["state"] == "unguaranteed")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        unguaranteed(U2),
        [serde_json::json!({"state": "unguaranteed", "reason": "no_scenario", "scenario": null})]
    );
    assert_eq!(
        unguaranteed(U3),
        [serde_json::json!({"state": "unguaranteed", "reason": "undeclared", "scenario": U4})]
    );
    assert_eq!(element(&output, "scenarios", U4)["binding"], Value::Null);
}

#[test]
fn json_binding_stale_is_given_per_target() {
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
    write(
        &repo,
        ".markharness/features/feat-a/sc-a.yml",
        scenario(U3, "sc-a", "[手順]"),
    );
    write(&repo, "first.txt", "kw one\n");
    write(&repo, "second.txt", "kw two\n");
    let bound = repo.run(&[
        "bind",
        U3,
        "--mode",
        "automated",
        "--target",
        "first.txt#kw",
        "--target",
        "second.txt#kw",
    ]);
    assert_eq!(bound.code, 0, "stderr: {}", bound.stderr);
    write(&repo, "first.txt", "changed\n");
    fs::remove_file(repo.path().join("second.txt")).unwrap();
    let (_, output) = json_status(&repo, &[]);
    let scenario = element(&output, "scenarios", U3);
    let binding = &scenario["binding"];
    assert_eq!(binding["path"], format!(".markharness/bindings/{U3}.yml"));
    assert_eq!(binding["case_uid"], U3);
    assert_eq!(binding["mode"], "automated");
    assert_eq!(binding["targets"].as_array().unwrap().len(), 2);
    assert_eq!(binding["targets"][0]["path"], "first.txt");
    let stale: Vec<&Value> = scenario["states"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["state"] == "binding_stale")
        .collect();
    assert_eq!(
        stale,
        [
            &serde_json::json!({
                "state": "binding_stale", "path": "first.txt", "keyword": "kw",
                "reason": "keyword_not_found"
            }),
            &serde_json::json!({
                "state": "binding_stale", "path": "second.txt", "keyword": "kw",
                "reason": "not_regular_file"
            }),
        ]
    );
}

#[test]
fn json_fail_on_keeps_exit_code() {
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
    let (run, output) = json_status(&repo, &["--fail-on", "unreviewed"]);
    assert_eq!(run.code, 1);
    assert!(
        states(&output, "features", U2)
            .as_array()
            .unwrap()
            .contains(&serde_json::json!({"state": "unreviewed"}))
    );
}

#[test]
fn json_scenario_carries_expanded_steps() {
    let repo = initialized();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        requirement(U1, "req-a"),
    );
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        format!(
            "{}procedures:\n  prep: [準備1, 準備2]\n",
            feature(U2, "feat-a", &format!("[{U1}]"))
        ),
    );
    write(
        &repo,
        ".markharness/features/feat-a/sc-a.yml",
        scenario(U3, "sc-a", "[{use: prep}, 実行する]"),
    );
    let (_, output) = json_status(&repo, &[]);
    let sc = element(&output, "scenarios", U3);
    assert_eq!(
        sc["steps"],
        serde_json::json!([{"use": "prep"}, "実行する"])
    );
    assert_eq!(
        sc["expanded_steps"],
        serde_json::json!([
            {"text": "準備1", "procedure": "prep"},
            {"text": "準備2", "procedure": "prep"},
            {"text": "実行する", "procedure": null},
        ])
    );
}

fn without_by(reviewed: &Value) -> Value {
    let mut value = reviewed.clone();
    value.as_object_mut().unwrap().remove("by");
    value
}

#[test]
fn json_current_matches_reviewed_after_review() {
    let repo = reviewed_workspace();
    write(
        &repo,
        ".markharness/features/feat-b/feature.yml",
        feature(U4, "feat-b", &format!("[{U1}]")),
    );
    write(
        &repo,
        ".markharness/features/feat-b/sc-b.yml",
        scenario(U5, "sc-b", "[手順]"),
    );
    let (_, output) = json_status(&repo, &[]);
    let reviewed_feature = element(&output, "features", U2);
    assert_eq!(
        without_by(&reviewed_feature["reviewed"]),
        reviewed_feature["current"]
    );
    let reviewed_scenario = element(&output, "scenarios", U3);
    assert_eq!(
        without_by(&reviewed_scenario["reviewed"]),
        reviewed_scenario["current"]
    );
    assert_eq!(element(&output, "features", U4)["reviewed"], Value::Null);
    assert_eq!(element(&output, "scenarios", U5)["reviewed"], Value::Null);
}

#[test]
fn json_current_shows_what_changed() {
    let repo = reviewed_workspace();
    write(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        feature(U2, "feat-a", &format!("[{U1}]")).replace("仕様", "書き換えた仕様"),
    );
    let (_, output) = json_status(&repo, &[]);
    let f = element(&output, "features", U2);
    assert_ne!(f["current"]["description"], f["reviewed"]["description"]);
    let sc = element(&output, "scenarios", U3);
    assert_ne!(
        sc["current"]["feature_description"],
        sc["reviewed"]["feature_description"]
    );
    assert!(
        sc["states"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!({"state": "suspect"}))
    );
}

#[test]
fn json_dangling_points_to_missing_requirement() {
    let repo = reviewed_workspace();
    fs::remove_file(repo.path().join(".markharness/requirements/req-a.yml")).unwrap();
    let (_, output) = json_status(&repo, &[]);
    assert!(
        states(&output, "features", U2)
            .as_array()
            .unwrap()
            .contains(&serde_json::json!({"state": "dangling", "requirement": U1}))
    );
    assert!(
        elements(&output, "requirements")
            .iter()
            .all(|r| r["uid"] != U1)
    );
    assert_eq!(
        element(&output, "features", U2)["current"]["requirements"][U1],
        Value::Null
    );
}

const MID_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn with_strictdoc() -> Repo {
    let repo = initialized();
    write(
        &repo,
        "docs/req.sdoc",
        format!(
            "[DOCUMENT]\nTITLE: Fixture\nOPTIONS:\n  ENABLE_MID: True\n\n\
             [REQUIREMENT]\nMID: {MID_A}\nSTATEMENT: 本文A\n"
        ),
    );
    repo
}

#[test]
fn json_structure_error_is_output_as_errors() {
    let repo = with_strictdoc();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        format!(
            "uid: {U1}\nid: req-a\nstatus: accepted\norigin: o\nsource:\n  mid: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n"
        ),
    );
    write(
        &repo,
        ".markharness/requirements/req-b.yml",
        format!("{}bogus: 1\n", requirement(U2, "req-b")),
    );
    let (run, output) = json_status(&repo, &[]);
    assert_eq!(run.code, 1, "stderr: {}", run.stderr);
    assert_eq!(output.as_object().unwrap().len(), 2);
    assert_eq!(output["format_version"], serde_json::json!(0));
    let errors = output["errors"].as_array().unwrap();
    let paths: Vec<&str> = errors.iter().map(|e| e["path"].as_str().unwrap()).collect();
    assert_eq!(
        paths,
        [
            ".markharness/requirements/req-a.yml",
            ".markharness/requirements/req-b.yml"
        ]
    );
    assert!(
        errors
            .iter()
            .all(|e| !e["message"].as_str().unwrap().is_empty())
    );
}

#[test]
fn json_read_failure_outputs_nothing() {
    let repo = with_strictdoc();
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        format!("uid: {U1}\nid: req-a\nstatus: accepted\norigin: o\nsource:\n  mid: {MID_A}\n"),
    );
    let empty = tempfile::tempdir().unwrap();
    let run = repo.run_with_path(empty.path(), &["status", "--json"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.stdout, "");
    assert!(run.stderr.contains("strictdoc"), "stderr: {}", run.stderr);
}

fn reviewed_automated_workspace() -> Repo {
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
    write(
        &repo,
        ".markharness/features/feat-a/sc-a.yml",
        scenario(U3, "sc-a", "[手順]"),
    );
    write(&repo, "target.txt", "kw one\n");
    let bound = repo.run(&[
        "bind",
        U3,
        "--mode",
        "automated",
        "--target",
        "target.txt#kw",
    ]);
    assert_eq!(bound.code, 0, "stderr: {}", bound.stderr);
    let review = repo.run(&["review", "--all-unreviewed", "--by", "tester"]);
    assert_eq!(review.code, 0, "stderr: {}", review.stderr);
    repo
}

fn unreviewed_states<'a>(output: &'a Value, uid: &str) -> Vec<&'a Value> {
    states(output, "scenarios", uid)
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["state"] == "unreviewed")
        .collect()
}

#[test]
fn json_unreviewed_is_given_per_reason() {
    let repo = reviewed_automated_workspace();
    let path = repo.path().join(".markharness/features/feat-a/sc-a.yml");
    let stored = fs::read_to_string(&path).unwrap();
    fs::write(&path, stored.replacen("手順", "別の手順", 1)).unwrap();
    write(&repo, "target.txt", "kw changed\n");
    let (_, output) = json_status(&repo, &[]);
    assert_eq!(
        unreviewed_states(&output, U3),
        [
            &serde_json::json!({
                "state": "unreviewed", "reason": "case_revision",
                "path": null, "reviewed": null, "now": null
            }),
            &serde_json::json!({
                "state": "unreviewed", "reason": "content",
                "path": "target.txt", "reviewed": null, "now": null
            }),
        ]
    );
    let sc = element(&output, "scenarios", U3);
    assert_ne!(
        sc["current"]["binding"]["targets"][0]["fingerprint"],
        sc["reviewed"]["binding"]["targets"][0]["fingerprint"]
    );
}

#[test]
fn json_unreviewed_verification_carries_kinds() {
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
    write(
        &repo,
        ".markharness/features/feat-a/sc-a.yml",
        scenario(U3, "sc-a", "[手順]"),
    );
    let review = repo.run(&["review", "--all-unreviewed", "--by", "tester"]);
    assert_eq!(review.code, 0, "stderr: {}", review.stderr);
    assert_eq!(repo.run(&["bind", U3, "--mode", "manual"]).code, 0);
    let (_, output) = json_status(&repo, &[]);
    assert_eq!(
        unreviewed_states(&output, U3),
        [&serde_json::json!({
            "state": "unreviewed", "reason": "verification",
            "path": null, "reviewed": "undeclared", "now": "manual"
        })]
    );
    let sc = element(&output, "scenarios", U3);
    assert_eq!(sc["reviewed"]["binding"], Value::Null);
    assert_eq!(sc["current"]["binding"]["mode"], "manual");
}

#[test]
fn json_current_binding_of_missing_target_is_null() {
    let repo = reviewed_automated_workspace();
    fs::remove_file(repo.path().join("target.txt")).unwrap();
    let (_, output) = json_status(&repo, &[]);
    let sc = element(&output, "scenarios", U3);
    let current = &sc["current"]["binding"]["targets"][0];
    assert_eq!(current["path"], "target.txt");
    assert_eq!(current["keyword"], "kw");
    assert_eq!(current["fingerprint"], Value::Null);
    assert!(
        sc["reviewed"]["binding"]["targets"][0]["fingerprint"]
            .as_str()
            .is_some()
    );
}

#[test]
fn json_requirement_carries_its_title() {
    const WITH_TITLE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const WITHOUT_TITLE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let repo = initialized();
    write(
        &repo,
        "docs/req.sdoc",
        format!(
            "[DOCUMENT]\nTITLE: Fixture\nOPTIONS:\n  ENABLE_MID: True\n\n\
             [REQUIREMENT]\nMID: {WITH_TITLE}\nTITLE: 再試行の上限\nSTATEMENT: 本文A\n\n\
             [REQUIREMENT]\nMID: {WITHOUT_TITLE}\nSTATEMENT: 本文B\n"
        ),
    );
    write(
        &repo,
        ".markharness/requirements/req-a.yml",
        format!(
            "uid: {U1}\nid: req-a\nstatus: accepted\norigin: o\ntitle: ファイルの題\n\
             statement: 本文\n"
        ),
    );
    for (uid, id, mid) in [(U2, "req-b", WITH_TITLE), (U3, "req-c", WITHOUT_TITLE)] {
        write(
            &repo,
            &format!(".markharness/requirements/{id}.yml"),
            format!("uid: {uid}\nid: {id}\nstatus: accepted\norigin: o\nsource:\n  mid: {mid}\n"),
        );
    }
    let (run, output) = json_status(&repo, &[]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let title = |uid: &str| {
        element(&output, "requirements", uid)
            .get("title")
            .cloned()
            .unwrap_or_else(|| panic!("no `title` key: {output}"))
    };
    assert_eq!(title(U1), "ファイルの題");
    assert_eq!(title(U2), "再試行の上限");
    assert_eq!(title(U3), Value::Null);
}
