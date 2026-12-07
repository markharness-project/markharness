use std::path::PathBuf;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub ops: Vec<Op>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Op {
    EnsureDir(PathBuf),
    CreateFileIfAbsent {
        path: PathBuf,
        content: String,
    },
    WriteFile {
        path: PathBuf,
        content: String,
    },
    Remove(PathBuf),
    /// 空のときだけ消す。中に何かあれば、そのままにする。
    RemoveDirIfEmpty(PathBuf),
}
