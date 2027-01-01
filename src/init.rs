use std::path::Path;

use crate::check::Checked;
use crate::plan::{Op, Plan};
use crate::trace_map;
use crate::workspace::RelPath;

pub const MANAGED_DIR: &str = ".markharness";
const CONFIG: &str = "schema_version: 1\n";
const SUBDIRS: [&str; 4] = ["requirements", "features", "bindings", "generated"];

pub fn plan(repo_root: &Path) -> Plan {
    let base = repo_root.join(MANAGED_DIR);
    let mut ops = vec![Op::EnsureDir(base.clone())];
    for name in SUBDIRS {
        let dir = base.join(name);
        ops.push(Op::EnsureDir(dir.clone()));
        // 空のままでも Git などの管理に残るよう、空のファイルを置く。
        ops.push(Op::CreateFileIfAbsent {
            path: dir.join(".keep"),
            content: String::new(),
        });
    }
    ops.push(Op::CreateFileIfAbsent {
        path: base.join("config.yml"),
        content: CONFIG.to_string(),
    });
    let empty = Checked {
        requirements: Vec::new(),
        features: Vec::new(),
    };
    ops.push(Op::CreateFileIfAbsent {
        path: RelPath::trace_map().under(repo_root),
        content: trace_map::render(&empty),
    });
    Plan { ops }
}
