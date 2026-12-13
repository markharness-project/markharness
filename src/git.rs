use std::collections::BTreeSet;
use std::fmt;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::model::TargetPath;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Missing,
    Directory,
    Symlink,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Why::Missing => "it does not exist",
            Why::Directory => "it is a directory",
            Why::Symlink => "it is a symbolic link",
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Observed {
    NotRegularFile(Why),
    Stored(Vec<u8>),
}

#[derive(Debug)]
pub struct GitError(String);

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub fn observe(root: &Path, paths: &[&TargetPath]) -> Result<Vec<Observed>, GitError> {
    ensure_work_tree(root)?;
    let mut observed: Vec<Option<Observed>> = Vec::new();
    for path in paths {
        observed.push(file_kind(root, path)?.map(Observed::NotRegularFile));
    }
    let regular: Vec<&TargetPath> = paths
        .iter()
        .zip(&observed)
        .filter(|(_, o)| o.is_none())
        .map(|(p, _)| *p)
        .collect();
    let mut stored = store(root, &regular)?.into_iter();
    Ok(observed
        .into_iter()
        .map(|o| o.unwrap_or_else(|| Observed::Stored(stored.next().expect("one blob per path"))))
        .collect())
}

/// 追跡中のファイルは、除外設定に合っても除外されない。
pub fn excluded(root: &Path, paths: &[&TargetPath]) -> Result<Vec<bool>, GitError> {
    ensure_work_tree(root)?;
    let input = nul_separated(paths);
    let output = run(
        Command::new("git")
            .args(["check-ignore", "--stdin", "-z"])
            .current_dir(root),
        &input,
    )?;
    // 終了コード1は、除外されたものが無いことを表す。
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(failed("git check-ignore", &output));
    }
    let ignored: BTreeSet<&[u8]> = output
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .collect();
    Ok(paths
        .iter()
        .map(|p| ignored.contains(p.as_str().as_bytes()))
        .collect())
}

fn ensure_work_tree(root: &Path) -> Result<(), GitError> {
    let output = run(
        Command::new("git")
            .args(["rev-parse", "--is-inside-work-tree"])
            .current_dir(root),
        &[],
    )?;
    if output.status.success() && output.stdout.trim_ascii() == b"true" {
        Ok(())
    } else {
        Err(GitError(
            "the project root is not inside a Git work tree; a fingerprint needs Git".to_string(),
        ))
    }
}

fn file_kind(root: &Path, path: &TargetPath) -> Result<Option<Why>, GitError> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match std::fs::symlink_metadata(root.join(path.as_str())) {
        Ok(m) if m.file_type().is_symlink() => Ok(Some(Why::Symlink)),
        Ok(m) if m.is_dir() => Ok(Some(Why::Directory)),
        Ok(_) => Ok(None),
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => Ok(Some(Why::Missing)),
        Err(e) => Err(GitError(format!("cannot inspect {path}: {e}"))),
    }
}

/// `git add` と同じく、パスに応じたフィルタを通した内容を返す。
fn store(root: &Path, paths: &[&TargetPath]) -> Result<Vec<Vec<u8>>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let objects = tempfile::tempdir()
        .map_err(|e| GitError(format!("cannot create a temporary directory: {e}")))?;
    let git = || {
        let mut command = Command::new("git");
        command
            .env("GIT_OBJECT_DIRECTORY", objects.path())
            .current_dir(root);
        command
    };
    let hashed = run(
        git().args(["hash-object", "-w", "--stdin-paths"]),
        &newline_separated(paths),
    )?;
    if !hashed.status.success() {
        return Err(failed("git hash-object", &hashed));
    }
    let oids: Vec<&[u8]> = hashed
        .stdout
        .split(|b| *b == b'\n')
        .filter(|oid| !oid.is_empty())
        .collect();
    if oids.len() != paths.len() {
        return Err(GitError(
            "git hash-object returned an unexpected number of objects".to_string(),
        ));
    }
    let mut request = Vec::new();
    for oid in oids {
        request.extend_from_slice(oid);
        request.push(b'\n');
    }
    let read = run(git().args(["cat-file", "--batch"]), &request)?;
    if !read.status.success() {
        return Err(failed("git cat-file", &read));
    }
    parse_batch(&read.stdout, paths.len())
}

fn parse_batch(mut rest: &[u8], count: usize) -> Result<Vec<Vec<u8>>, GitError> {
    let malformed = || GitError("git cat-file returned an unexpected output".to_string());
    let mut blobs = Vec::new();
    for _ in 0..count {
        let end = rest
            .iter()
            .position(|b| *b == b'\n')
            .ok_or_else(malformed)?;
        let header = std::str::from_utf8(&rest[..end]).map_err(|_| malformed())?;
        let size: usize = match header.split(' ').collect::<Vec<_>>()[..] {
            [_, "blob", size] => size.parse().map_err(|_| malformed())?,
            _ => return Err(malformed()),
        };
        let body = &rest[end + 1..];
        if body.len() <= size {
            return Err(malformed());
        }
        blobs.push(body[..size].to_vec());
        rest = &body[size + 1..];
    }
    Ok(blobs)
}

fn newline_separated(paths: &[&TargetPath]) -> Vec<u8> {
    paths
        .iter()
        .flat_map(|p| p.as_str().bytes().chain(*b"\n"))
        .collect()
}

fn nul_separated(paths: &[&TargetPath]) -> Vec<u8> {
    paths
        .iter()
        .flat_map(|p| p.as_str().bytes().chain([0]))
        .collect()
}

/// 標準入力へ書く側を別のスレッドに置き、出力が詰まっても止まらないようにする。
fn run(command: &mut Command, input: &[u8]) -> Result<Output, GitError> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| GitError(format!("cannot run `git`: {e}")))?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input));
        let output = child
            .wait_with_output()
            .map_err(|e| GitError(format!("cannot run `git`: {e}")))?;
        match writer.join().expect("writing to stdin does not panic") {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                Err(GitError(format!("cannot write to `git`: {e}")))
            }
            _ => Ok(output),
        }
    })
}

fn failed(what: &str, output: &Output) -> GitError {
    GitError(format!(
        "`{what}` failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fingerprint;

    fn path(s: &str) -> TargetPath {
        TargetPath::try_from(s.to_string()).unwrap()
    }

    fn git_in(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    }

    #[test]
    fn a_crlf_file_is_stored_as_lf_and_its_fingerprint_follows_the_stored_form() {
        let dir = tempfile::tempdir().unwrap();
        git_in(dir.path(), &["init", "--quiet"]);
        git_in(dir.path(), &["config", "core.autocrlf", "true"]);
        // 環境変数による `core.autocrlf` の上書きに左右されないよう、属性でも指定する。
        std::fs::write(dir.path().join(".gitattributes"), "t.txt text\n").unwrap();
        std::fs::write(dir.path().join("t.txt"), b"a\r\nb\r\n").unwrap();
        let p = path("t.txt");

        let observed = observe(dir.path(), &[&p]).unwrap();

        let Observed::Stored(stored) = &observed[0] else {
            panic!("{observed:?}");
        };
        assert_eq!(stored, b"a\nb\n");
        assert_eq!(
            fingerprint::of_stored(stored),
            fingerprint::of_stored(b"a\nb\n")
        );
    }
}
