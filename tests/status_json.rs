mod common;

use std::fs;

use common::{Repo, Run};
use serde_json::Value;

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
         statement: |\n  本文 {id}\n"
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

/// 要求U1、Feature U2、Scenario U3を置き、Scenario を手動で検証すると宣言して、すべて確認する。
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
