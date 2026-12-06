mod common;

use std::path::PathBuf;

use common::Repo;

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

#[test]
fn ac_060_init_creates_management_directory() {
    let repo = Repo::new();
    let run = repo.run(&["init"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert!(d.removed.is_empty() && d.changed.is_empty(), "{d:?}");
    for path in [
        ".markharness",
        ".markharness/config.yml",
        ".markharness/requirements",
        ".markharness/features",
        ".markharness/bindings",
        ".markharness/generated",
    ] {
        assert!(d.added.contains(&p(path)), "{path} が作られていない: {d:?}");
    }
    for dir in ["requirements", "features", "bindings", "generated"] {
        let keep = p(&format!(".markharness/{dir}/.keep"));
        assert_eq!(
            run.after[&keep].as_deref(),
            Some(&b""[..]),
            "{keep:?} が空で無い"
        );
    }
    assert!(
        d.added.iter().all(|a| a.starts_with(".markharness")),
        ".markharness/ の外に書いた: {d:?}"
    );
    let config = run.after[&p(".markharness/config.yml")].clone().unwrap();
    assert_eq!(String::from_utf8(config).unwrap(), "schema_version: 1\n");
}

#[test]
fn ac_060_second_init_changes_nothing() {
    let repo = Repo::new();
    let first = repo.run(&["init"]);
    let second = repo.run(&["init"]);

    assert_eq!(second.code, first.code);
    assert_eq!(second.diff(), common::Diff::default());
}

#[test]
fn ac_060_init_keeps_existing_files() {
    let repo = Repo::new();
    std::fs::create_dir_all(repo.path().join(".markharness/features/a")).unwrap();
    std::fs::write(
        repo.path().join(".markharness/config.yml"),
        "schema_version: 1\n# 手書き\n",
    )
    .unwrap();
    std::fs::write(repo.path().join(".markharness/features/a/feature.yml"), "x").unwrap();

    let run = repo.run(&["init"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert!(d.removed.is_empty() && d.changed.is_empty(), "{d:?}");
    assert!(
        !d.added.contains(&p(".markharness/config.yml")),
        "既存の config.yml を作り直した"
    );
}

#[test]
fn ac_067_init_creates_in_the_directory_it_runs_in() {
    let repo = Repo::new();
    std::fs::create_dir_all(repo.path().join("sub")).unwrap();

    let run = repo.run_in(std::path::Path::new("sub"), &["init"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert!(d.added.contains(&p("sub/.markharness/config.yml")), "{d:?}");
    assert!(
        d.added.iter().all(|a| a.starts_with("sub")),
        "実行したディレクトリの外に書いた: {d:?}"
    );
}

#[test]
fn ac_060_init_does_not_touch_unrelated_existing_files() {
    let repo = Repo::new();
    std::fs::create_dir_all(repo.path().join(".markharness")).unwrap();
    std::fs::write(
        repo.path().join(".markharness/config.tmp"),
        "利用者のファイル",
    )
    .unwrap();

    let run = repo.run(&["init"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert!(d.removed.is_empty() && d.changed.is_empty(), "{d:?}");
    assert_eq!(
        run.after[&p(".markharness/config.tmp")].as_deref(),
        Some("利用者のファイル".as_bytes())
    );
    assert!(d.added.contains(&p(".markharness/config.yml")), "{d:?}");
    assert!(
        d.added.iter().all(|a| !a.to_string_lossy().contains("tmp")),
        "一時ファイルが残った: {d:?}"
    );
}

#[test]
fn ac_068_init_adds_missing_keep_to_existing_directories() {
    let repo = Repo::new();
    std::fs::create_dir_all(repo.path().join(".markharness/features/a")).unwrap();
    std::fs::write(repo.path().join(".markharness/features/a/feature.yml"), "x").unwrap();

    let run = repo.run(&["init"]);

    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    let d = run.diff();
    assert!(d.removed.is_empty() && d.changed.is_empty(), "{d:?}");
    assert!(d.added.contains(&p(".markharness/features/.keep")), "{d:?}");
    assert_eq!(
        run.after[&p(".markharness/features/a/feature.yml")].as_deref(),
        Some(&b"x"[..])
    );
}

#[test]
fn ac_069_init_fails_when_managed_path_is_a_file() {
    let repo = Repo::new();
    std::fs::write(repo.path().join(".markharness"), "x").unwrap();

    let run = repo.run(&["init"]);

    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains(".markharness"),
        "stderr: {}",
        run.stderr
    );
    assert_eq!(run.diff(), common::Diff::default());
}
