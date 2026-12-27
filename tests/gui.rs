//! `gui` を CLI の継ぎ目で確かめる。`markharness` を一時ディレクトリにコピーして実行し、
//! 隣に偽の `markharness-gui` を置く。

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard, OnceLock};

use tempfile::TempDir;

/// 一時ディレクトリにコピーした `markharness`。
struct Install {
    dir: TempDir,
    // コピー中の書き込みハンドルを別のテストの子プロセスが引き継ぐと、Linux では
    // 実行が "Text file busy" で失敗する。そのため、テストを直列にする。
    _lock: MutexGuard<'static, ()>,
}

impl Install {
    fn new() -> Self {
        static LOCK: Mutex<()> = Mutex::new(());
        let lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let install = Install {
            dir: tempfile::tempdir().expect("tempdir"),
            _lock: lock,
        };
        fs::copy(env!("CARGO_BIN_EXE_markharness"), install.markharness()).expect("copy");
        install
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn markharness(&self) -> PathBuf {
        self.path().join(format!("markharness{EXE_SUFFIX}"))
    }

    fn place_gui(&self) {
        let gui = self.path().join(format!("markharness-gui{EXE_SUFFIX}"));
        fs::copy(fake_gui(), gui).expect("copy");
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(self.markharness());
        command.args(args).current_dir(self.path());
        command
    }
}

fn fake_gui() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let out =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("markharness-gui{EXE_SUFFIX}"));
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/markharness-gui.rs");
        let status = Command::new("rustc")
            .args(["--edition", "2024", "--crate-name", "markharness_gui", "-o"])
            .args([&out, &source])
            .status()
            .expect("rustc");
        assert!(status.success(), "rustc failed");
        out
    })
}

fn output(command: &mut Command) -> (Option<i32>, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = command.output().expect("run markharness");
    (
        status.code(),
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn gui_passes_all_arguments_unchanged() {
    let install = Install::new();
    install.place_gui();
    let cases: [&[&str]; 2] = [
        &["--help", "--version", "--port", "0", "--", "x"],
        &["--", "x"],
    ];

    for args in cases {
        let (code, stdout, stderr) = output(install.command(&["gui"]).args(args));

        assert_eq!(code, Some(0), "stderr: {stderr}");
        let mut lines: Vec<&str> = stdout.lines().collect();
        let last = lines.pop().unwrap_or_default();
        assert!(last.starts_with("MARKHARNESS_BIN="), "stdout: {stdout}");
        let expected: Vec<String> = args.iter().map(|a| format!("arg={a}")).collect();
        assert_eq!(lines, expected);
    }
}

#[test]
fn gui_starts_without_checking_the_managed_directory() {
    let install = Install::new();
    install.place_gui();

    for config in [None, Some("schema_version: 999\n")] {
        if let Some(config) = config {
            fs::create_dir(install.path().join(".markharness")).expect("mkdir");
            fs::write(install.path().join(".markharness/config.yml"), config).expect("write");
        }
        let (code, stdout, stderr) = output(&mut install.command(&["gui"]));

        assert_eq!(code, Some(0), "stderr: {stderr}");
        assert!(stdout.starts_with("MARKHARNESS_BIN="), "stdout: {stdout}");
        assert_eq!(stderr, "");
    }
}

#[test]
fn gui_overrides_markharness_bin_with_its_own_path() {
    let install = Install::new();
    install.place_gui();

    let (code, stdout, stderr) = output(
        install
            .command(&["gui"])
            .env("MARKHARNESS_BIN", env!("CARGO_BIN_EXE_markharness")),
    );

    assert_eq!(code, Some(0), "stderr: {stderr}");
    let bin = stdout
        .trim_end()
        .strip_prefix("MARKHARNESS_BIN=")
        .expect("MARKHARNESS_BIN line");
    assert_eq!(
        fs::canonicalize(bin).expect("received path"),
        fs::canonicalize(install.markharness()).expect("copied path"),
    );
}

#[test]
fn gui_returns_the_exit_code_of_the_gui() {
    let install = Install::new();
    install.place_gui();

    let (code, _, stderr) = output(install.command(&["gui"]).env("FAKE_GUI_EXIT_CODE", "7"));

    assert_eq!(code, Some(7), "stderr: {stderr}");
}
