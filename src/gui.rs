//! `gui` の外殻。`markharness-gui` を探して起動する。ファイルに書かないので `Plan` は返さない。

use std::env::consts::EXE_SUFFIX;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// `Err` は起動できなかったこと、`Ok` は GUI の終了コード。
pub fn run(args: impl Iterator<Item = OsString>) -> Result<i32, String> {
    let own = std::env::current_exe()
        .map_err(|e| format!("cannot determine the path of markharness: {e}"))?;
    let name = format!("markharness-gui{EXE_SUFFIX}");
    let gui = own.with_file_name(&name);
    if !gui.is_file() {
        return Err(format!("{name} not found"));
    }
    let mut command = Command::new(&gui);
    command.args(args).env("MARKHARNESS_BIN", &own);
    launch(command, &gui)
}

// Unix ではプロセスを置き換える。GUI がシグナルで終わっても、終了コードを作らずに済む。
#[cfg(unix)]
fn launch(mut command: Command, gui: &Path) -> Result<i32, String> {
    use std::os::unix::process::CommandExt;

    Err(cannot_start(gui, command.exec()))
}

#[cfg(not(unix))]
fn launch(mut command: Command, gui: &Path) -> Result<i32, String> {
    let status = command.status().map_err(|e| cannot_start(gui, e))?;
    status
        .code()
        .ok_or_else(|| format!("{} ended without an exit code", gui.display()))
}

fn cannot_start(gui: &Path, e: std::io::Error) -> String {
    format!("cannot start {}: {e}", gui.display())
}
