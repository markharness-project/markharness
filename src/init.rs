use std::path::Path;

use crate::plan::{Op, Plan};

pub const MANAGED_DIR: &str = ".markharness";
const CONFIG: &str = "schema_version: 1\n";
const SUBDIRS: [&str; 4] = ["requirements", "features", "bindings", "generated"];

/// 管理ディレクトリを作る `Plan`。現在の状態を読まず、常に同じ内容になる。
/// すでにある物を変えないのは、`exec` の操作の性質(ディレクトリは確保、ファイルは無いときだけ作る)による。
pub fn plan(repo_root: &Path) -> Plan {
    let base = repo_root.join(MANAGED_DIR);
    let mut ops = vec![Op::CreateDir(base.clone())];
    for name in SUBDIRS {
        let dir = base.join(name);
        ops.push(Op::CreateDir(dir.clone()));
        // 空のままでも Git などの管理に残るよう、空のファイルを置く。
        ops.push(Op::CreateFile {
            path: dir.join(".keep"),
            content: String::new(),
        });
    }
    ops.push(Op::CreateFile {
        path: base.join("config.yml"),
        content: CONFIG.to_string(),
    });
    Plan { ops }
}
