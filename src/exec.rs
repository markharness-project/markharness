use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::plan::{Op, Plan};

/// `Plan` を書く唯一の場所。
pub fn execute(plan: &Plan) -> io::Result<()> {
    for op in &plan.ops {
        match op {
            Op::CreateDir(path) => {
                fs::create_dir_all(path).map_err(|e| context(e, "create directory", path))?
            }
            Op::CreateFile { path, content } => {
                create_file(path, content).map_err(|e| context(e, "create file", path))?
            }
        }
    }
    Ok(())
}

/// 無いときだけ作る。中身を書いた一時ファイルをハードリンクで置くので、
/// 途中の状態が見えず、既存のファイルは上書きしない。
/// 一時ファイルの名前が、残骸や別のプロセスと重なったときは、次の名前に進める。
fn create_file(path: &Path, content: &str) -> io::Result<()> {
    let name = path.file_name().expect("file name").to_string_lossy();
    let (tmp, mut file) = create_temporary(path, &name)?;
    let written = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let linked = written.and_then(|()| fs::hard_link(&tmp, path));
    let _ = fs::remove_file(&tmp);
    match linked {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        other => other,
    }
}

fn create_temporary(path: &Path, name: &str) -> io::Result<(PathBuf, fs::File)> {
    const ATTEMPTS: u32 = 1000;
    for attempt in 0..ATTEMPTS {
        let tmp = path.with_file_name(format!(".{name}.{}.{attempt}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("could not create a temporary file"))
}

/// 失敗した操作とパスを、OS のエラーの前に足す。
fn context(e: io::Error, operation: &str, path: &Path) -> io::Error {
    io::Error::new(
        e.kind(),
        format!("cannot {operation} {}: {e}", path.display()),
    )
}
