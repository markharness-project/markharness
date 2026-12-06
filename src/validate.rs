//! 読み込んだ `Workspace` の構造エラーを検査する純粋関数。ファイルは触らない。

use crate::init::MANAGED_DIR;
use crate::workspace::{StructureError, Workspace};

/// ファイル名(Feature ではディレクトリ名)が `id` と食い違う要素を、構造エラーにする。
/// この規則で、同じ種類の表示IDの重複も防げる。同じディレクトリに同じファイル名は置けないため。
pub fn validate(ws: &Workspace) -> Vec<StructureError> {
    let requirements = ws.requirements.iter().map(|(path, r)| {
        (
            path,
            r.id.as_str(),
            format!("{MANAGED_DIR}/requirements/{}.yml", r.id.as_str()),
        )
    });
    let features = ws.features.iter().map(|(path, f)| {
        (
            path,
            f.id.as_str(),
            format!("{MANAGED_DIR}/features/{}/feature.yml", f.id.as_str()),
        )
    });
    requirements
        .chain(features)
        .filter(|(path, _, expected)| *path != expected)
        .map(|(path, id, expected)| StructureError {
            path: path.clone(),
            message: format!("display ID {id:?} does not match the file name; expected {expected}"),
        })
        .collect()
}
