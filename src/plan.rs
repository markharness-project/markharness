use std::path::PathBuf;

/// コマンドが返す書き込みの一覧。ファイルに書くのは `exec` だけ。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub ops: Vec<Op>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Op {
    /// 無ければ、親も含めて作る。あれば何もしない。
    CreateDir(PathBuf),
    /// 無いときだけ書く。ある場合は、実行時にも変えない。
    CreateFile { path: PathBuf, content: String },
}
