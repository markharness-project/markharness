use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::plan::{Op, Plan};

pub fn execute(plan: &Plan) -> io::Result<()> {
    for op in &plan.ops {
        match op {
            Op::EnsureDir(path) => {
                fs::create_dir_all(path).map_err(|e| context(e, "create directory", path))?
            }
            Op::CreateFileIfAbsent { path, content } => {
                create_file_atomically_if_absent(path, content)
                    .map_err(|e| context(e, "create file", path))?
            }
            Op::WriteFile { path, content } => replace_file_atomically(path, content)
                .map_err(|e| context(e, "write file", path))?,
            Op::Remove(path) => match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    return Err(context(e, "remove file", path));
                }
                _ => {}
            },
            Op::RemoveDirIfEmpty(path) => match fs::remove_dir(path) {
                Err(e)
                    if !matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                    ) =>
                {
                    return Err(context(e, "remove directory", path));
                }
                _ => {}
            },
        }
    }
    Ok(())
}

fn create_file_atomically_if_absent(path: &Path, content: &str) -> io::Result<()> {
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

fn replace_file_atomically(path: &Path, content: &str) -> io::Result<()> {
    let name = path.file_name().expect("file name").to_string_lossy();
    let (tmp, mut file) = create_temporary(path, &name)?;
    let written = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let replaced = written.and_then(|()| fs::rename(&tmp, path));
    if replaced.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    replaced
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

fn context(e: io::Error, operation: &str, path: &Path) -> io::Error {
    io::Error::new(
        e.kind(),
        format!("cannot {operation} {}: {e}", path.display()),
    )
}
