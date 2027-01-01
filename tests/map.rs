mod common;

use std::fs;

use common::{Diff, Repo, Run};

const MAP: &str = ".markharness/trace-map.md";

const LINKS: &str = "requirements:
  - id: req-a
    status: accepted
    origin: https://example.com/issues/1
    title: 要求Aの題
    statement: 要求Aの本文
  - id: req-b
    status: proposed
    origin: https://example.com/issues/2
    title: 要求Bの題
    statement: 要求Bの本文
features:
  - id: feat-a
    title: 機能Aの題
    authored_by: human
    description: 機能Aの仕様
    satisfies: [req-a]
    scenarios:
      - id: scn-a
        title: シナリオAの題
        authored_by: ai
        steps: [手順A]
        results: [結果A]
  - id: feat-b
    title: 機能Bの題
    authored_by: human
    description: 機能Bの仕様
    satisfies: [req-b]
    scenarios:
      - id: scn-b
        title: シナリオBの題
        authored_by: ai
        steps: [手順B]
        results: [結果B]
";

fn initialized() -> Repo {
    let repo = Repo::new();
    assert_eq!(repo.run(&["init"]).code, 0);
    repo
}

fn workspace(input: &str) -> Repo {
    let repo = initialized();
    apply(&repo, input);
    repo
}

fn apply(repo: &Repo, input: &str) -> Run {
    write(repo, "input.yml", input);
    let run = repo.run(&["apply", "input.yml"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    fs::remove_file(repo.path().join("input.yml")).unwrap();
    run
}

fn write(repo: &Repo, rel: &str, content: impl AsRef<[u8]>) {
    let path = repo.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(repo: &Repo, rel: &str) -> String {
    fs::read_to_string(repo.path().join(rel)).unwrap()
}

fn uid_of(repo: &Repo, rel: &str) -> String {
    read(repo, rel)
        .lines()
        .find_map(|l| l.strip_prefix("uid: "))
        .expect("uid")
        .to_string()
}

fn replace(repo: &Repo, rel: &str, from: &str, to: &str) {
    let before = read(repo, rel);
    let after = before.replacen(from, to, 1);
    assert_ne!(before, after, "{from:?} is not in {rel}");
    write(repo, rel, after);
}

fn remove_map(repo: &Repo) {
    let _ = fs::remove_file(repo.path().join(MAP));
}

fn map(repo: &Repo) -> String {
    let run = repo.run(&["map"]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    read(repo, MAP)
}

fn assert_ok_and_silent(run: &Run) {
    assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
    assert_eq!(run.stdout, "");
    assert_eq!(run.diff(), Diff::default());
}

/// 紐づけマップの1項目と、その下に入れ子になった行。形ではなく、関係を確かめるために使う。
struct Entry {
    at: usize,
    line: String,
    under: Vec<String>,
}

impl Entry {
    fn labels_under(&self) -> Vec<&str> {
        self.under.iter().map(|l| first_word(label(l))).collect()
    }

    fn text_under(&self) -> String {
        self.under.join("\n")
    }
}

fn label(line: &str) -> &str {
    line.trim_start()
        .trim_start_matches(['#', '-'])
        .trim_start()
}

fn first_word(label: &str) -> &str {
    label.split([':', ' ']).next().unwrap_or("")
}

fn depth(line: &str) -> usize {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') {
        trimmed.len() - trimmed.trim_start_matches('#').len()
    } else if trimmed.starts_with("- ") {
        10 + line.len() - trimmed.len()
    } else {
        100
    }
}

/// `id` の項目のうち、下に行を持つ、ただ1つのもの。
fn entry(map: &str, id: &str) -> Entry {
    let lines: Vec<&str> = map.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut found: Vec<Entry> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| first_word(label(line)) == id)
        .map(|(at, line)| Entry {
            at,
            line: line.to_string(),
            under: lines[at + 1..]
                .iter()
                .take_while(|l| depth(l) > depth(line))
                .map(|l| l.to_string())
                .collect(),
        })
        .filter(|e| !e.under.is_empty())
        .collect();
    assert_eq!(found.len(), 1, "{id}:\n{map}");
    found.remove(0)
}

fn assert_has(text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "{needle:?}: {text}");
    }
}

#[test]
fn map_shows_links_from_requirement_to_target() {
    let repo = workspace(LINKS);
    write(&repo, "tests/z.txt", "alpha\n");
    write(&repo, "tests/a.txt", "beta\n");
    let scn = uid_of(&repo, ".markharness/features/feat-a/scn-a.yml");
    let bound = repo.run(&[
        "bind",
        &scn,
        "--mode",
        "automated",
        "--target",
        "tests/z.txt#alpha",
        "--target",
        "tests/a.txt#beta",
    ]);
    assert_eq!(bound.code, 0, "stderr: {}", bound.stderr);

    let map = map(&repo);

    let req_a = entry(&map, "req-a");
    assert_has(
        &req_a.line,
        &["要求Aの題", "accepted", "https://example.com/issues/1"],
    );
    assert_eq!(req_a.labels_under(), ["feat-a"]);
    let req_b = entry(&map, "req-b");
    assert_has(
        &req_b.line,
        &["要求Bの題", "proposed", "https://example.com/issues/2"],
    );
    assert_eq!(req_b.labels_under(), ["feat-b"]);

    let feat = entry(&map, "feat-a");
    assert_has(&feat.line, &["機能Aの題"]);
    assert_has(&feat.text_under(), &["scn-a"]);
    assert!(!feat.text_under().contains("scn-b"), "{map}");

    let scenario = entry(&map, "scn-a");
    assert_has(&scenario.line, &["シナリオAの題"]);
    assert_eq!(scenario.under.len(), 2, "{map}");
    assert_has(&scenario.under[0], &["tests/z.txt", "alpha"]);
    assert_has(&scenario.under[1], &["tests/a.txt", "beta"]);
}

#[test]
fn map_lists_feature_under_each_requirement() {
    let repo =
        workspace(&LINKS.replacen("satisfies: [req-a]", "satisfies: [req-b, req-a, req-a]", 1));

    let map = map(&repo);

    assert_eq!(entry(&map, "req-a").labels_under(), ["feat-a"]);
    assert_eq!(entry(&map, "req-b").labels_under(), ["feat-a", "feat-b"]);
    assert_eq!(map.matches("scn-a").count(), 1, "{map}");
}

#[test]
fn map_orders_every_kind_by_display_id() {
    let scenario = |id: &str| {
        format!(
            "      - id: {id}\n        title: t\n        authored_by: ai\n        \
             steps: [x]\n        results: [y]\n"
        )
    };
    let requirement = |id: &str| {
        format!(
            "  - id: {id}\n    status: accepted\n    origin: o\n    title: t\n    statement: s\n"
        )
    };
    let feature = |id: &str| {
        format!(
            "  - id: {id}\n    title: t\n    authored_by: human\n    description: d\n    \
             satisfies: [r]\n"
        )
    };
    let repo = workspace(&format!(
        "requirements:\n{}{}features:\n{}{}    scenarios:\n{}{}",
        requirement("r-b"),
        requirement("r"),
        feature("f-b"),
        feature("f"),
        scenario("s-b"),
        scenario("s"),
    ));

    let map = map(&repo);

    assert!(entry(&map, "r").at < entry(&map, "r-b").at, "{map}");
    assert_eq!(entry(&map, "r").labels_under(), ["f", "f-b"]);
    assert!(entry(&map, "f").at < entry(&map, "f-b").at, "{map}");
    assert!(entry(&map, "s").at < entry(&map, "s-b").at, "{map}");
}

#[test]
fn map_shows_missing_links() {
    let repo = workspace(
        "requirements:
  - id: req-a
    status: accepted
    origin: o
    title: t
    statement: s
  - id: req-lonely
    status: accepted
    origin: o
    title: t
    statement: s
features:
  - id: feat-a
    title: t
    authored_by: human
    description: d
    satisfies: [req-a]
    scenarios:
      - id: scn-manual
        title: t
        authored_by: ai
        steps: [x]
        results: [y]
      - id: scn-unbound
        title: t
        authored_by: ai
        steps: [x]
        results: [y]
  - id: feat-empty
    title: t
    authored_by: human
    description: d
    satisfies: [req-a]
  - id: feat-dangling
    title: t
    authored_by: human
    description: d
    satisfies: [req-a]
",
    );
    let manual = uid_of(&repo, ".markharness/features/feat-a/scn-manual.yml");
    assert_eq!(repo.run(&["bind", &manual, "--mode", "manual"]).code, 0);
    let (first, second) = ("01J8AAAAAAAAAAAAAAAAAAAAAA", "01J8BBBBBBBBBBBBBBBBBBBBBB");
    let req_a = uid_of(&repo, ".markharness/requirements/req-a.yml");
    replace(
        &repo,
        ".markharness/features/feat-dangling/feature.yml",
        &format!("- {req_a}"),
        &format!("- {second}\n- {first}"),
    );

    let map = map(&repo);

    assert_has(&entry(&map, "req-lonely").text_under(), &["no feature"]);
    assert_has(&entry(&map, "feat-empty").text_under(), &["no scenario"]);
    assert_has(&entry(&map, "scn-unbound").text_under(), &["no binding"]);
    let manual = entry(&map, "scn-manual").text_under();
    assert_has(&manual, &["manual"]);
    assert!(!manual.contains("no binding"), "{map}");
    for uid in [first, second] {
        let missing = entry(&map, uid);
        assert_has(&missing.line, &["not found"]);
        assert_eq!(missing.labels_under(), ["feat-dangling"]);
    }
    assert!(
        entry(&map, "req-lonely").at < entry(&map, first).at,
        "{map}"
    );
    assert!(entry(&map, first).at < entry(&map, second).at, "{map}");
}

#[test]
fn map_tells_where_to_read_source_files() {
    let repo = initialized();
    remove_map(&repo);

    let map = map(&repo);

    assert_has(
        &map,
        &[
            "requirements/<requirement-id>.yml",
            "features/<feature-id>/feature.yml",
            "features/<feature-id>/<scenario-id>.yml",
            "source.mid",
            ".sdoc",
            "use:",
            "procedures",
            "markharness status",
        ],
    );
}

#[test]
fn map_uses_strictdoc_title() {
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
    apply(
        &repo,
        &format!(
            "requirements:\n  - id: req-a\n    status: accepted\n    origin: o\n    source:\n      \
             mid: {WITH_TITLE}\n  - id: req-b\n    status: accepted\n    origin: o\n    source:\n      \
             mid: {WITHOUT_TITLE}\n"
        ),
    );

    let map = map(&repo);

    assert_has(&entry(&map, "req-a").line, &["req-a: 再試行の上限"]);
    let untitled = entry(&map, "req-b").line;
    assert_has(&untitled, &["req-b ("]);
    assert!(!untitled.contains("req-b:"), "{untitled}");
}

#[test]
fn content_change_leaves_map_unchanged() {
    let repo = workspace(LINKS);
    write(&repo, "t.txt", "keyword before\n");
    let scn = uid_of(&repo, ".markharness/features/feat-a/scn-a.yml");
    let bound = repo.run(&[
        "bind",
        &scn,
        "--mode",
        "automated",
        "--target",
        "t.txt#keyword",
    ]);
    assert_eq!(bound.code, 0, "stderr: {}", bound.stderr);
    map(&repo);

    let requirement = ".markharness/requirements/req-a.yml";
    replace(&repo, requirement, "要求Aの本文", "変えた本文");
    let feature = ".markharness/features/feat-a/feature.yml";
    replace(&repo, feature, "機能Aの仕様", "変えた仕様");
    let scenario = ".markharness/features/feat-a/scn-a.yml";
    replace(&repo, scenario, "手順A", "変えた手順");
    replace(&repo, scenario, "結果A", "変えた結果");
    write(&repo, "t.txt", "keyword after\n");
    let reviewed = repo.run(&["review", "--all-unreviewed", "--by", "bob"]);
    assert_eq!(reviewed.code, 0, "stderr: {}", reviewed.stderr);
    assert!(read(&repo, scenario).contains("reviewed:"));

    assert_ok_and_silent(&repo.run(&["map", "--check"]));
}

#[test]
fn map_writes_missing_or_differing_map() {
    let repo = workspace(LINKS);
    remove_map(&repo);

    let created = repo.run(&["map"]);

    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    assert_eq!(created.stdout, format!("created {MAP}\n"));
    assert_eq!(created.diff().added, [std::path::PathBuf::from(MAP)]);
    assert!(created.diff().changed.is_empty());
    let good = read(&repo, MAP);

    write(&repo, MAP, "edited by hand\n");
    let updated = repo.run(&["map"]);

    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    assert_eq!(updated.stdout, format!("updated {MAP}\n"));
    assert_eq!(read(&repo, MAP), good);
}

#[test]
fn second_map_changes_nothing() {
    let repo = workspace(LINKS);
    remove_map(&repo);
    map(&repo);

    assert_ok_and_silent(&repo.run(&["map"]));
}

#[test]
fn map_check_reports_difference() {
    let repo = workspace(LINKS);
    remove_map(&repo);

    let missing = repo.run(&["map", "--check"]);

    assert_eq!(missing.code, 1, "stderr: {}", missing.stderr);
    assert_eq!(missing.stdout, format!("missing {MAP}\n"));
    assert_eq!(missing.diff(), Diff::default());

    write(&repo, MAP, "edited by hand\n");
    let differs = repo.run(&["map", "--check"]);

    assert_eq!(differs.code, 1, "stderr: {}", differs.stderr);
    assert_eq!(differs.stdout, format!("differs {MAP}\n"));
    assert_eq!(differs.diff(), Diff::default());
}

#[test]
fn map_check_passes_without_difference() {
    let repo = workspace(LINKS);
    map(&repo);

    assert_ok_and_silent(&repo.run(&["map", "--check"]));
}

#[test]
fn map_ignores_line_ending_difference() {
    let repo = workspace(LINKS);
    let lf = map(&repo);
    assert!(!lf.contains('\r'));
    write(&repo, MAP, lf.replace('\n', "\r\n"));

    assert_ok_and_silent(&repo.run(&["map", "--check"]));
    assert_ok_and_silent(&repo.run(&["map"]));

    write(&repo, MAP, lf.replacen("要求Aの題", "要求Aの題 ", 1));
    assert_eq!(repo.run(&["map", "--check"]).code, 1);
}

#[test]
fn a_map_that_cannot_be_read_exits_with_2() {
    let repo = workspace(LINKS);
    remove_map(&repo);
    fs::create_dir(repo.path().join(MAP)).unwrap();

    for args in [&["map"][..], &["map", "--check"]] {
        let run = repo.run(args);
        assert_eq!(run.code, 2, "{args:?}: {}", run.stderr);
        assert_has(&run.stderr, &["trace-map.md"]);
        assert_eq!(run.stdout, "");
        assert_eq!(run.diff(), Diff::default());
    }
}

fn assert_map_rejects(repo: &Repo, needle: &str) {
    for args in [&["map"][..], &["map", "--check"]] {
        let run = repo.run(args);
        assert_eq!(run.code, 1, "{args:?}: {}", run.stderr);
        assert_has(&run.stderr, &["structure error", needle]);
        assert_eq!(run.stdout, "");
        assert_eq!(run.diff(), Diff::default());
    }
}

#[test]
fn structure_error_stops_map() {
    let repo = workspace(LINKS);
    write(&repo, MAP, "edited by hand\n");
    write(
        &repo,
        ".markharness/requirements/unknown-field.yml",
        "x: 1\n",
    );

    assert_map_rejects(&repo, "unknown-field.yml");
}

#[test]
fn empty_satisfies_is_rejected_by_map() {
    let repo = workspace(LINKS);
    let req_a = uid_of(&repo, ".markharness/requirements/req-a.yml");
    replace(
        &repo,
        ".markharness/features/feat-a/feature.yml",
        &format!("satisfies:\n- {req_a}\n"),
        "satisfies: []\n",
    );

    assert_map_rejects(&repo, "satisfies");
}

fn reports_map(run: &Run, verb: &str) -> bool {
    run.stdout.lines().any(|l| l == format!("{verb} {MAP}"))
}

#[test]
fn apply_updates_map() {
    let repo = initialized();

    let first = apply(&repo, LINKS);

    assert!(reports_map(&first, "updated"), "{}", first.stdout);
    assert!(first.diff().changed.contains(&MAP.into()));
    assert_ok_and_silent(&repo.run(&["map", "--check"]));
    assert_ok_and_silent(&repo.run(&["map"]));

    // 既存の要素より表示IDが前の要素を、まとめて足す。
    let feat_a = uid_of(&repo, ".markharness/features/feat-a/feature.yml");
    let added = apply(
        &repo,
        &format!(
            "requirements:\n  - id: req-0\n    status: accepted\n    origin: o\n    title: t\n    \
             statement: s\nfeatures:\n  - id: feat-0\n    title: t\n    authored_by: human\n    \
             description: d\n    satisfies: [req-0, req-a]\n  - uid: {feat_a}\n    scenarios:\n      \
             - id: scn-0\n        title: t\n        authored_by: ai\n        steps: [x]\n        \
             results: [y]\n"
        ),
    );

    assert!(reports_map(&added, "updated"), "{}", added.stdout);
    assert_ok_and_silent(&repo.run(&["map"]));

    let feat_b = uid_of(&repo, ".markharness/features/feat-b/feature.yml");
    let scn_b = uid_of(&repo, ".markharness/features/feat-b/scn-b.yml");
    let moved = apply(
        &repo,
        &format!("features:\n  - uid: {feat_a}\n    id: feat-z\nremove: [{scn_b}, {feat_b}]\n"),
    );

    assert!(reports_map(&moved, "updated"), "{}", moved.stdout);
    assert_ok_and_silent(&repo.run(&["map"]));

    remove_map(&repo);
    let recreated = apply(&repo, "{}\n");
    assert!(reports_map(&recreated, "created"), "{}", recreated.stdout);
    assert_ok_and_silent(&repo.run(&["map", "--check"]));
}

#[test]
fn apply_that_keeps_the_links_neither_writes_nor_reports_the_map() {
    let repo = workspace(LINKS);
    let feat = uid_of(&repo, ".markharness/features/feat-a/feature.yml");

    let run = apply(
        &repo,
        &format!("features:\n  - uid: {feat}\n    description: 変えた仕様\n"),
    );

    assert!(!run.stdout.contains(MAP), "{}", run.stdout);
    assert!(!run.diff().changed.contains(&MAP.into()));
}

#[test]
fn rejected_apply_leaves_map_alone() {
    let repo = workspace(LINKS);
    let feat = uid_of(&repo, ".markharness/features/feat-a/feature.yml");
    write(
        &repo,
        "input.yml",
        format!(
            "features:\n  - uid: {feat}\n    title: 別の題\n    scenarios:\n      - id: scn-new\n        \
             title: t\n        authored_by: ai\n        steps:\n          - use: nothing\n        \
             results: [y]\n"
        ),
    );

    for existing in [Some("stale\n"), None] {
        remove_map(&repo);
        if let Some(content) = existing {
            write(&repo, MAP, content);
        }

        let run = repo.run(&["apply", "input.yml"]);

        assert_eq!(run.code, 1, "stderr: {}", run.stderr);
        assert_has(&run.stderr, &["use: nothing"]);
        assert_eq!(run.stdout, "");
        assert_eq!(run.diff(), Diff::default());
    }
}

#[test]
fn bind_updates_map() {
    let repo = workspace(LINKS);
    write(&repo, "t.txt", "keyword\n");
    let scn = uid_of(&repo, ".markharness/features/feat-a/scn-a.yml");
    let args = [
        "bind",
        &scn,
        "--mode",
        "automated",
        "--target",
        "t.txt#keyword",
    ];

    let bound = repo.run(&args);

    assert_eq!(bound.code, 0, "stderr: {}", bound.stderr);
    assert!(reports_map(&bound, "updated"), "{}", bound.stdout);
    assert_eq!(bound.diff().changed, [std::path::PathBuf::from(MAP)]);
    assert_ok_and_silent(&repo.run(&["map", "--check"]));

    let again = repo.run(&args);
    assert_eq!(again.code, 0, "stderr: {}", again.stderr);
    assert!(!again.stdout.contains(MAP), "{}", again.stdout);
    assert_eq!(again.diff(), Diff::default());

    remove_map(&repo);
    let recreated = repo.run(&args);
    assert!(reports_map(&recreated, "created"), "{}", recreated.stdout);
    assert_ok_and_silent(&repo.run(&["map", "--check"]));

    write(&repo, MAP, "stale\n");
    let rejected = repo.run(&[
        "bind",
        &scn,
        "--mode",
        "automated",
        "--target",
        "t.txt#none",
    ]);
    assert_eq!(rejected.code, 2, "stderr: {}", rejected.stderr);
    assert_eq!(rejected.diff(), Diff::default());
}

#[test]
fn init_creates_empty_map() {
    let repo = Repo::new();

    let run = repo.run(&["init"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run.diff().added.contains(&MAP.into()), "{:?}", run.diff());
    assert_ok_and_silent(&repo.run(&["map", "--check"]));
}

#[test]
fn init_leaves_an_existing_map_alone() {
    let repo = Repo::new();
    write(&repo, MAP, "mine\n");

    assert_eq!(repo.run(&["init"]).code, 0);

    assert_eq!(read(&repo, MAP), "mine\n");
}

/// StrictDoc はプロジェクトルート配下の Markdown も読むので、読めない紐づけマップは `source` を持つ要求を止める。
#[test]
fn a_strictdoc_project_stays_readable_with_the_map() {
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
    assert_eq!(repo.run(&["status"]).code, 0);

    apply(
        &repo,
        &format!(
            "requirements:\n  - id: req-a\n    status: accepted\n    origin: |\n      o\n    \
             source:\n      mid: {MID}\nfeatures:\n  - id: feat-a\n    title: |\n      題\n    \
             authored_by: human\n    description: d\n    satisfies: [req-a]\n"
        ),
    );

    let status = repo.run(&["status"]);
    assert_eq!(status.code, 0, "{}", status.stderr);
}

#[test]
fn map_rejects_a_stored_scenario_with_a_bad_or_mismatched_display_id() {
    for (id, needle) in [
        ("Bad_Id", "invalid display ID"),
        ("other", "does not match the file name"),
    ] {
        let repo = workspace(LINKS);
        replace(
            &repo,
            ".markharness/features/feat-a/scn-a.yml",
            "id: scn-a",
            &format!("id: {id}"),
        );

        assert_map_rejects(&repo, needle);
    }
}

#[test]
fn map_rejects_stored_scenarios_with_empty_steps_results_or_use() {
    let repo = workspace(LINKS);
    let scenario = ".markharness/features/feat-a/scn-a.yml";
    let uid = uid_of(&repo, scenario);
    for (body, needle) in [
        ("steps: []\nresults: [x]\n", "`steps`"),
        ("steps: [x]\nresults: []\n", "`results`"),
        ("steps: ['']\nresults: [x]\n", "`steps`"),
        ("steps: ['   ']\nresults: [x]\n", "`steps`"),
        ("steps: [x]\nresults: ['  ']\n", "`results`"),
        ("steps:\n- use: ''\nresults: [x]\n", "empty name"),
        ("steps:\n- use:\nresults: [x]\n", "empty name"),
    ] {
        write(
            &repo,
            scenario,
            format!("uid: {uid}\nid: scn-a\ntitle: t\nauthored_by: ai\n{body}"),
        );

        assert_map_rejects(&repo, needle);
        let status = repo.run(&["status"]);
        assert_eq!(status.code, 1, "{body}: {}", status.stderr);
    }
}

#[test]
fn renaming_a_feature_keeps_the_review_and_the_binding() {
    let repo = workspace(LINKS);
    let scn = uid_of(&repo, ".markharness/features/feat-a/scn-a.yml");
    assert_eq!(repo.run(&["bind", &scn, "--mode", "manual"]).code, 0);
    let reviewed = repo.run(&["review", "--all-unreviewed", "--by", "bob"]);
    assert_eq!(reviewed.code, 0, "stderr: {}", reviewed.stderr);
    let scenario = read(&repo, ".markharness/features/feat-a/scn-a.yml");
    let binding = format!(".markharness/bindings/{scn}.yml");
    let bound = read(&repo, &binding);
    assert!(scenario.contains("reviewed:"), "{scenario}");
    let feat = uid_of(&repo, ".markharness/features/feat-a/feature.yml");

    apply(
        &repo,
        &format!("features:\n  - uid: {feat}\n    id: feat-z\n"),
    );

    assert_eq!(
        read(&repo, ".markharness/features/feat-z/scn-a.yml"),
        scenario
    );
    assert_eq!(read(&repo, &binding), bound);
    let status = repo.run(&["status", "--fail-on", "unreviewed,suspect"]);
    assert_eq!(status.code, 0, "{}{}", status.stdout, status.stderr);
    assert_ok_and_silent(&repo.run(&["map", "--check"]));
}
