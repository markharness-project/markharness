//! `gui` を CLI の継ぎ目で確かめる。`markharness` を一時ディレクトリにコピーして実行し、
//! 偽の `markharness-gui` を、隣か `PATH` のディレクトリに置く。

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard, OnceLock};

use tempfile::TempDir;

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

    fn gui(&self) -> PathBuf {
        self.path().join(gui_name())
    }

    fn place_gui(&self) {
        fs::copy(fake_gui(), self.gui()).expect("copy");
    }

    fn create_path_dir(&self) -> PathBuf {
        let dir = self.path().join("on-path");
        fs::create_dir(&dir).expect("mkdir");
        dir
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(self.markharness());
        command.args(args).current_dir(self.path());
        command
    }
}

fn gui_name() -> String {
    format!("markharness-gui{EXE_SUFFIX}")
}

fn assert_starts(expected: &Path, install: &Install, path: &Path) {
    let (code, stdout, stderr) = output(
        install
            .command(&["gui"])
            .env("PATH", path)
            .env("FAKE_GUI_PRINT_EXE", "1"),
    );

    assert_eq!(code, Some(0), "stderr: {stderr}");
    let exe = stdout
        .lines()
        .find_map(|line| line.strip_prefix("exe="))
        .expect("exe line");
    assert_eq!(
        fs::canonicalize(exe).expect("started path"),
        fs::canonicalize(expected).expect("expected path"),
    );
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

#[test]
fn gui_prefers_the_same_directory_over_path() {
    let install = Install::new();
    install.place_gui();
    let dir = install.create_path_dir();
    fs::copy(fake_gui(), dir.join(gui_name())).expect("copy");

    assert_starts(&install.gui(), &install, &dir);
}

#[test]
fn gui_finds_the_gui_in_path() {
    let install = Install::new();
    let dir = install.create_path_dir();
    fs::copy(fake_gui(), dir.join(gui_name())).expect("copy");

    assert_starts(&dir.join(gui_name()), &install, &dir);
}

#[test]
fn gui_skips_empty_entries_in_path() {
    let install = Install::new();
    let dir = install.create_path_dir();
    fs::copy(fake_gui(), dir.join(gui_name())).expect("copy");
    let path = std::env::join_paths(["", "no-such-dir", ""]).expect("PATH");

    let (code, stdout, stderr) = output(
        install
            .command(&["gui"])
            .current_dir(&dir)
            .env("PATH", path),
    );

    assert_eq!(code, Some(2), "stderr: {stderr}");
    assert!(stderr.contains(&gui_name()), "stderr: {stderr}");
    assert_eq!(stdout, "", "カレントディレクトリの GUI が起動した");
}

// Windows では、通常のファイルなら候補にする(TKT-CMD-GUI-002)。
#[cfg(unix)]
#[test]
fn gui_skips_a_file_without_execute_permission() {
    use std::os::unix::fs::PermissionsExt;

    let install = Install::new();
    install.place_gui();
    fs::set_permissions(install.gui(), fs::Permissions::from_mode(0o644)).expect("chmod");
    let dir = install.create_path_dir();
    fs::copy(fake_gui(), dir.join(gui_name())).expect("copy");

    assert_starts(&dir.join(gui_name()), &install, &dir);
}

#[test]
fn gui_not_found_exits_with_2() {
    let install = Install::new();
    let dir = install.create_path_dir();

    let (code, stdout, stderr) = output(install.command(&["gui"]).env("PATH", &dir));

    assert_eq!(code, Some(2), "stderr: {stderr}");
    assert!(stderr.contains(&gui_name()), "stderr: {stderr}");
    assert_eq!(stdout, "");
}

#[test]
fn gui_that_cannot_start_exits_with_2_without_trying_the_next_one() {
    let install = Install::new();
    #[cfg(windows)]
    fs::write(install.gui(), "not an executable").expect("write");
    // 中身が不正なだけのファイルは、sh のスクリプトとして実行されうる。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::write(install.gui(), "#!/nonexistent/interpreter\n").expect("write");
        fs::set_permissions(install.gui(), fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let dir = install.create_path_dir();
    fs::copy(fake_gui(), dir.join(gui_name())).expect("copy");

    let (code, stdout, stderr) = output(install.command(&["gui"]).env("PATH", &dir));

    assert_eq!(code, Some(2), "stderr: {stderr}");
    let reported = stderr
        .split_once("cannot start ")
        .and_then(|(_, rest)| rest.split_once(&gui_name()))
        .map(|(parent, _)| Path::new(parent).join(gui_name()))
        .expect("path in the error");
    assert_eq!(
        fs::canonicalize(reported).expect("reported path"),
        fs::canonicalize(install.gui()).expect("broken path"),
    );
    assert_eq!(stdout, "", "PATH の GUI が起動した");
}

/// Ctrl+C が、テストを実行している端末に届かず、`markharness` と GUI には届くようにする。
#[cfg(windows)]
fn isolate_ctrl_c(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // 「Ctrl+C を無視する」設定は子に引き継がれる。親のシェルから受けていると届かないので解除する。
    // SAFETY: NULL のハンドラーと FALSE は、この設定を解除するだけである。
    assert_ne!(unsafe { SetConsoleCtrlHandler(None, 0) }, 0);
    // CREATE_NEW_PROCESS_GROUP は Ctrl+C を無効にするので使わない。
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(unix)]
fn isolate_ctrl_c(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    command.process_group(0);
}

#[test]
fn gui_waits_for_the_gui_on_ctrl_c() {
    let install = Install::new();
    install.place_gui();
    let mut command = install.command(&["gui"]);
    command.env("FAKE_GUI_CTRL_C", "1");
    isolate_ctrl_c(&mut command);

    let (code, stdout, stderr) = output(&mut command);

    assert_eq!(code, Some(130), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stdout.contains("cleanup done"), "stdout: {stdout}");
}
