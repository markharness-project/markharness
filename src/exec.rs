use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::plan::{Op, Plan};

/// `Plan` を書く唯一の場所。
pub fn execute(plan: &Plan) -> io::Result<()> {
    for op in &plan.ops {
        match op {
            Op::CreateDir(path) => fs::create_dir_all(path)?,
            Op::CreateFile { path, content } => create_file(path, content)?,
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
    let written = file.write_all(content.as_bytes()).and_then(|()| file.sync_all());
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 前回の異常終了で、同じ名前の一時ファイルが残っていても、書き込める。残骸は消さない。
    #[test]
    fn create_file_survives_stale_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("config.yml");
        let stale = dir.path().join(format!(".config.yml.{}.0.tmp", std::process::id()));
        fs::write(&stale, "残骸").unwrap();

        create_file(&target, "schema_version: 1\n").unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "schema_version: 1\n");
        assert_eq!(fs::read_to_string(&stale).unwrap(), "残骸");
    }
}
