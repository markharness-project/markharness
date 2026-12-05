use std::path::Path;

use crate::plan::{Op, Plan};

pub const MANAGED_DIR: &str = ".markharness";
const CONFIG: &str = "schema_version: 1\n";
const SUBDIRS: [&str; 4] = ["requirements", "features", "bindings", "generated"];

/// 管理ディレクトリを作る `Plan`。すでにあるものは、`Plan` に入れない。
pub fn plan(repo_root: &Path) -> Plan {
    let base = repo_root.join(MANAGED_DIR);
    let mut ops = Vec::new();
    if !base.exists() {
        ops.push(Op::CreateDir(base.clone()));
    }
    for name in SUBDIRS {
        let dir = base.join(name);
        if !dir.exists() {
            // 空のままでも Git などの管理に残るよう、作るディレクトリにだけ置く。
            ops.push(Op::CreateDir(dir.clone()));
            ops.push(Op::CreateFile { path: dir.join(".keep"), content: String::new() });
        }
    }
    let config = base.join("config.yml");
    if !config.exists() {
        ops.push(Op::CreateFile { path: config, content: CONFIG.to_string() });
    }
    Plan { ops }
}
