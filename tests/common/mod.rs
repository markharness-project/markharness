//! CLI の継ぎ目で確かめるための土台。
//! 一時ディレクトリに実際の Git リポジトリを作り、`markharness` を実行して、
//! 終了コード・出力・`.git` を含む全ファイルの実行前後の差を返す。

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

/// リポジトリ内の全エントリ(`.git` を含む)の内容。ディレクトリは `None`。
pub type Snapshot = BTreeMap<PathBuf, Option<Vec<u8>>>;

pub struct Repo {
    dir: TempDir,
}

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub before: Snapshot,
    pub after: Snapshot,
}

/// スナップショットの差。実行前後で、追加・削除・内容変更があったパス。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub added: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub changed: Vec<PathBuf>,
}

impl Run {
    pub fn diff(&self) -> Diff {
        let mut d = Diff::default();
        for (p, v) in &self.after {
            match self.before.get(p) {
                None => d.added.push(p.clone()),
                Some(old) if old != v => d.changed.push(p.clone()),
                Some(_) => {}
            }
        }
        for p in self.before.keys() {
            if !self.after.contains_key(p) {
                d.removed.push(p.clone());
            }
        }
        d
    }
}

impl Repo {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        git(dir.path(), &["init", "--quiet"]);
        Repo { dir }
    }

    pub fn without_git() -> Self {
        Repo {
            dir: tempfile::tempdir().expect("tempdir"),
        }
    }

    pub fn symlink(&self, link: &str, target: &str) -> bool {
        let link = self.path().join(link);
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(target, link);
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(target, link);
        made.is_ok()
    }

    pub fn set_git_config(&self, key: &str, value: &str) {
        git(self.path(), &["config", key, value]);
    }

    /// 全ファイルをコミットし、`tag` を付ける。コミッターはテスト用に固定する。
    pub fn commit_all_and_tag(&self, message: &str, tag: &str) {
        git(self.path(), &["add", "-A"]);
        git(
            self.path(),
            &[
                "-c",
                "user.name=tester",
                "-c",
                "user.email=tester@example.com",
                "commit",
                "--quiet",
                "-m",
                message,
            ],
        );
        git(self.path(), &["tag", tag]);
    }

    pub fn checkout(&self, rev: &str) {
        git(self.path(), &["checkout", "--quiet", rev]);
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut out = Snapshot::new();
        walk(self.path(), self.path(), &mut out);
        out
    }

    pub fn run(&self, args: &[&str]) -> Run {
        self.run_in(Path::new(""), args)
    }

    /// `PATH` を差し替えて実行する。外部コマンドを見つけられない状況を作る。
    pub fn run_with_path(&self, path: &Path, args: &[&str]) -> Run {
        self.run_with(Path::new(""), args, Some(path), &[])
    }

    /// 外側の環境の `GIT_CONFIG_*` によらず、`core.autocrlf` を `value` にして実行する。
    pub fn run_with_autocrlf(&self, args: &[&str], value: &str) -> Run {
        let envs = [
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "core.autocrlf"),
            ("GIT_CONFIG_VALUE_0", value),
        ];
        self.run_with(Path::new(""), args, None, &envs)
    }

    pub fn run_without_global_git_config(&self, args: &[&str]) -> Run {
        let envs = [("GIT_CONFIG_GLOBAL", "NUL"), ("GIT_CONFIG_SYSTEM", "NUL")];
        self.run_with(Path::new(""), args, None, &envs)
    }

    /// リポジトリ内の `subdir`(ルートからの相対)をカレントにして実行する。
    pub fn run_in(&self, subdir: &Path, args: &[&str]) -> Run {
        self.run_with(subdir, args, None, &[])
    }

    fn run_with(
        &self,
        subdir: &Path,
        args: &[&str],
        path: Option<&Path>,
        envs: &[(&str, &str)],
    ) -> Run {
        let before = self.snapshot();
        let mut command = Command::new(env!("CARGO_BIN_EXE_markharness"));
        command.args(args).current_dir(self.path().join(subdir));
        if let Some(path) = path {
            command.env("PATH", path);
        }
        command.envs(envs.iter().copied());
        let output = command.output().expect("run markharness");
        let after = self.snapshot();
        Run {
            code: output.status.code().expect("exit code"),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            before,
            after,
        }
    }
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_CONFIG_SYSTEM", "NUL")
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

fn walk(root: &Path, dir: &Path, out: &mut Snapshot) {
    for entry in fs::read_dir(dir).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap().to_path_buf();
        if entry.file_type().unwrap().is_dir() {
            out.insert(rel, None);
            walk(root, &path, out);
        } else {
            out.insert(rel, Some(fs::read(&path).expect("read")));
        }
    }
}
