use std::path::PathBuf;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub ops: Vec<Op>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Op {
    CreateDir(PathBuf),
    CreateFile { path: PathBuf, content: String },
}
