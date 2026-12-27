//! `gui` の外殻。`markharness-gui` を探して起動する。ファイルに書かないので `Plan` は返さない。

use std::env::consts::EXE_SUFFIX;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `Err` は起動できなかったこと、`Ok` は GUI の終了コード。
pub fn run(args: impl Iterator<Item = OsString>) -> Result<i32, String> {
    let own = std::env::current_exe()
        .map_err(|e| format!("cannot determine the path of markharness: {e}"))?;
    let name = format!("markharness-gui{EXE_SUFFIX}");
    let gui = find(&own, &name)
        .ok_or_else(|| format!("{name} not found next to markharness or in PATH"))?;
    // `PATH` には相対パスが入りうる。
    let gui = std::path::absolute(&gui).map_err(|e| cannot_start(&gui, e))?;
    let mut command = Command::new(&gui);
    command.args(args).env("MARKHARNESS_BIN", &own);
    launch(command, &gui)
}

fn find(own: &Path, name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    // `PATH` の空の項目はディレクトリではない。残すと、カレントディレクトリのファイルが起動する。
    let in_path = std::env::split_paths(&path).filter(|dir| !dir.as_os_str().is_empty());
    own.parent()
        .map(Path::to_path_buf)
        .into_iter()
        .chain(in_path)
        .map(|dir| dir.join(name))
        .find(|file| is_executable(file))
}

#[cfg(unix)]
fn is_executable(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    file.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(file: &Path) -> bool {
    file.is_file()
}

// Unix ではプロセスを置き換える。GUI がシグナルで終わっても、終了コードを作らずに済む。
#[cfg(unix)]
fn launch(mut command: Command, gui: &Path) -> Result<i32, String> {
    use std::os::unix::process::CommandExt;

    Err(cannot_start(gui, command.exec()))
}

#[cfg(windows)]
fn launch(mut command: Command, gui: &Path) -> Result<i32, String> {
    keep_running_on_ctrl_c()?;
    let status = command.status().map_err(|e| cannot_start(gui, e))?;
    status
        .code()
        .ok_or_else(|| format!("{} ended without an exit code", gui.display()))
}

// GUI の後片付けと終了を待つために、Ctrl+C を受けても終わらないようにする。ハンドラーに NULL を
// 渡す「無視」の設定は、子に引き継がれ、GUI が Ctrl+C を受け取れなくなるので使わない。
#[cfg(windows)]
fn keep_running_on_ctrl_c() -> Result<(), String> {
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    use windows_sys::core::BOOL;

    unsafe extern "system" fn handled(_: u32) -> BOOL {
        1
    }
    // SAFETY: `handled` は引数も状態も使わないので、どのスレッドから呼ばれてもよい。
    if unsafe { SetConsoleCtrlHandler(Some(handled), 1) } == 0 {
        let e = std::io::Error::last_os_error();
        return Err(format!("cannot handle Ctrl+C: {e}"));
    }
    Ok(())
}

fn cannot_start(gui: &Path, e: std::io::Error) -> String {
    format!("cannot start {}: {e}", gui.display())
}
