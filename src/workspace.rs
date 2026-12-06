//! `.markharness/` を読み、`Workspace` にする。ファイルシステムとの境界の1つ。
//! 文字コードの検査と YAML の読み込みもここで行い、型に合わないファイルは構造エラーとして集める。

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::init::MANAGED_DIR;
use crate::model::{DisplayId, Feature, Requirement};

const SUPPORTED_SCHEMA_VERSION: u64 = 1;

/// 構造エラー。`path` はプロジェクトルートからの相対で、区切りは `/`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for StructureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

#[derive(Debug, Default)]
pub struct Workspace {
    /// 読めたものだけ。(プロジェクトルートからの相対パス, 要素)
    pub requirements: Vec<(String, Requirement)>,
    pub features: Vec<(String, Feature)>,
    /// 読み込みで見つかった構造エラー。
    pub errors: Vec<StructureError>,
}

/// 読み込めない理由。どちらも入力不正(終了コード 2)にする。
#[derive(Debug)]
pub enum LoadError {
    /// `init` が必要。管理ディレクトリが無い、または `schema_version` が未知。
    NotInitialized(String),
    Io(io::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotInitialized(reason) => {
                write!(f, "{reason}; run `markharness init` in the project root")
            }
            LoadError::Io(e) => e.fmt(f),
        }
    }
}

/// 実行したディレクトリ(プロジェクトルート)の `.markharness/` を読む。
pub fn load(root: &Path) -> Result<Workspace, LoadError> {
    let base = root.join(MANAGED_DIR);
    check_config(&base)?;
    let mut ws = Workspace::default();
    for (name, entry_path) in list_requirement_files(&base.join("requirements"))? {
        let rel = format!("{MANAGED_DIR}/requirements/{name}");
        if let Some(r) = read_entity(&entry_path, &rel, &mut ws.errors)? {
            ws.requirements.push((rel, r));
        }
    }
    for (dir, entry_path) in list_feature_files(&base.join("features"))? {
        let rel = format!("{MANAGED_DIR}/features/{dir}/feature.yml");
        if let Some(f) = read_entity(&entry_path, &rel, &mut ws.errors)? {
            ws.features.push((rel, f));
        }
    }
    Ok(ws)
}

#[derive(Deserialize)]
struct Config {
    schema_version: Option<u64>,
}

fn check_config(base: &Path) -> Result<(), LoadError> {
    if !base.is_dir() {
        return Err(LoadError::NotInitialized(format!(
            "{MANAGED_DIR}/ does not exist"
        )));
    }
    let path = base.join("config.yml");
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(LoadError::NotInitialized(format!(
                "{MANAGED_DIR}/config.yml does not exist"
            )));
        }
        Err(e) => return Err(io_error(e, "read file", &path)),
    };
    let version = decode(bytes)
        .ok()
        .and_then(|text| serde_yaml_ng::from_str::<Config>(&text).ok())
        .and_then(|c| c.schema_version);
    if version == Some(SUPPORTED_SCHEMA_VERSION) {
        Ok(())
    } else {
        Err(LoadError::NotInitialized(format!(
            "schema_version in {MANAGED_DIR}/config.yml is missing or unknown"
        )))
    }
}

/// `requirements/<id>.yml`。名前に合わないものは読まずに無視する。
fn list_requirement_files(dir: &Path) -> Result<Vec<(String, std::path::PathBuf)>, LoadError> {
    let mut out = Vec::new();
    for (name, path, is_file) in entries(dir)? {
        let matches = name.strip_suffix(".yml").is_some_and(DisplayId::is_valid);
        if is_file && matches {
            out.push((name, path));
        }
    }
    Ok(out)
}

/// `features/<id>/feature.yml`。名前に合わないもの、`feature.yml` 以外は読まずに無視する。
fn list_feature_files(dir: &Path) -> Result<Vec<(String, std::path::PathBuf)>, LoadError> {
    let mut out = Vec::new();
    for (name, path, is_file) in entries(dir)? {
        if is_file || !DisplayId::is_valid(&name) {
            continue;
        }
        let file = path.join("feature.yml");
        if file.is_file() {
            out.push((name, file));
        }
    }
    Ok(out)
}

/// 名前の昇順(出力を決定的にする)。UTF-8 でない名前は、書式に合わないので除く。
fn entries(dir: &Path) -> Result<Vec<(String, std::path::PathBuf, bool)>, LoadError> {
    let read = fs::read_dir(dir).map_err(|e| io_error(e, "read directory", dir))?;
    let mut out = Vec::new();
    for entry in read {
        let entry = entry.map_err(|e| io_error(e, "read directory", dir))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let is_file = entry
            .file_type()
            .map_err(|e| io_error(e, "read directory", dir))?
            .is_file();
        out.push((name, entry.path(), is_file));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn read_entity<T: DeserializeOwned>(
    path: &Path,
    rel: &str,
    errors: &mut Vec<StructureError>,
) -> Result<Option<T>, LoadError> {
    let bytes = fs::read(path).map_err(|e| io_error(e, "read file", path))?;
    let parsed = decode(bytes)
        .and_then(|text| serde_yaml_ng::from_str::<T>(&text).map_err(|e| e.to_string()));
    match parsed {
        Ok(v) => Ok(Some(v)),
        Err(message) => {
            errors.push(StructureError {
                path: rel.to_string(),
                message,
            });
            Ok(None)
        }
    }
}

/// YAML のバイト列を UTF-8 の文字列にする。先頭の BOM は1回だけ読み飛ばす。
fn decode(bytes: Vec<u8>) -> Result<String, String> {
    const NOT_UTF8: &str = "the file is not UTF-8";
    if bytes.starts_with(&[0xFF, 0xFE])
        || bytes.starts_with(&[0xFE, 0xFF])
        || bytes.starts_with(&[0, 0, 0xFE, 0xFF])
    {
        return Err(format!("{NOT_UTF8} (UTF-16 or UTF-32 byte order mark)"));
    }
    let text =
        String::from_utf8(bytes).map_err(|_| format!("{NOT_UTF8} (invalid byte sequence)"))?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
    if text.contains('\u{FEFF}') {
        return Err("byte order mark (U+FEFF) found after the start of the file".to_string());
    }
    Ok(text.to_string())
}

fn io_error(e: io::Error, operation: &str, path: &Path) -> LoadError {
    LoadError::Io(io::Error::new(
        e.kind(),
        format!("cannot {operation} {}: {e}", path.display()),
    ))
}
