use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::init::MANAGED_DIR;
use crate::model::{Binding, DisplayId, Feature, PlacedScenario, Requirement, Scenario, Uid};

const SUPPORTED_SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelPath(String);

impl RelPath {
    pub fn requirement(id: &str) -> RelPath {
        RelPath(format!("{MANAGED_DIR}/requirements/{id}.yml"))
    }

    pub fn feature(id: &str) -> RelPath {
        RelPath(format!("{MANAGED_DIR}/features/{id}/feature.yml"))
    }

    pub fn scenario(feature_id: &str, id: &str) -> RelPath {
        RelPath(format!("{MANAGED_DIR}/features/{feature_id}/{id}.yml"))
    }

    pub fn binding(case_uid: &Uid) -> RelPath {
        RelPath(format!("{MANAGED_DIR}/bindings/{case_uid}.yml"))
    }

    pub fn trace_map() -> RelPath {
        RelPath(format!("{MANAGED_DIR}/trace-map.md"))
    }

    pub fn generated(case_uid: &Uid) -> RelPath {
        RelPath(format!("{MANAGED_DIR}/generated/{case_uid}.yml"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn under(&self, root: &Path) -> PathBuf {
        root.join(&self.0)
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureError {
    pub path: RelPath,
    pub message: String,
}

impl fmt::Display for StructureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

#[derive(Debug, Default)]
pub struct Workspace {
    pub requirements: Vec<(RelPath, Requirement)>,
    pub features: Vec<(RelPath, Feature)>,
    pub scenarios: Vec<(RelPath, PlacedScenario)>,
    pub bindings: Vec<(RelPath, Binding)>,
    pub errors: Vec<StructureError>,
}

#[derive(Debug)]
pub enum LoadError {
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

pub fn load(root: &Path) -> Result<Workspace, LoadError> {
    let base = root.join(MANAGED_DIR);
    check_config(&base)?;
    let mut ws = Workspace::default();
    for (name, entry_path) in list_requirement_files(&base.join("requirements"))? {
        let rel = RelPath::requirement(name.strip_suffix(".yml").unwrap_or(&name));
        if let Some(r) = read_entity(&entry_path, &rel, &mut ws.errors)? {
            ws.requirements.push((rel, r));
        }
    }
    for (dir, entry_path) in list_feature_files(&base.join("features"))? {
        let rel = RelPath::feature(&dir);
        let feature_id = match DisplayId::try_from(dir.clone()) {
            Ok(id) => id,
            Err(message) => {
                ws.errors.push(StructureError { path: rel, message });
                continue;
            }
        };
        let Some(f) = read_entity(&entry_path, &rel, &mut ws.errors)? else {
            continue;
        };
        ws.features.push((rel, f));
        let scenario_dir = base.join("features").join(&dir);
        for (name, path) in list_scenario_files(&scenario_dir)? {
            let rel = RelPath::scenario(&dir, name.strip_suffix(".yml").unwrap_or(&name));
            if let Some(scenario) = read_entity::<Scenario>(&path, &rel, &mut ws.errors)? {
                let placed = PlacedScenario {
                    feature: feature_id.clone(),
                    scenario,
                };
                ws.scenarios.push((rel, placed));
            }
        }
    }
    for (uid, entry_path) in list_binding_files(&base.join("bindings"))? {
        let rel = RelPath::binding(&uid);
        if let Some(b) = read_entity(&entry_path, &rel, &mut ws.errors)? {
            ws.bindings.push((rel, b));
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

fn list_scenario_files(dir: &Path) -> Result<Vec<(String, std::path::PathBuf)>, LoadError> {
    let mut out = Vec::new();
    for (name, path, is_file) in entries(dir)? {
        let is_scenario_name = name
            .strip_suffix(".yml")
            .is_some_and(|stem| stem != "feature" && DisplayId::is_valid(stem));
        if is_file && is_scenario_name {
            out.push((name, path));
        }
    }
    Ok(out)
}

fn list_binding_files(dir: &Path) -> Result<Vec<(Uid, std::path::PathBuf)>, LoadError> {
    let mut out = Vec::new();
    for (name, path, is_file) in entries(dir)? {
        let uid = name
            .strip_suffix(".yml")
            .and_then(|stem| Uid::try_from(stem.to_string()).ok());
        if let (true, Some(uid)) = (is_file, uid) {
            out.push((uid, path));
        }
    }
    Ok(out)
}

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
    rel: &RelPath,
    errors: &mut Vec<StructureError>,
) -> Result<Option<T>, LoadError> {
    let bytes = fs::read(path).map_err(|e| io_error(e, "read file", path))?;
    let parsed = decode(bytes)
        .and_then(|text| serde_yaml_ng::from_str::<T>(&text).map_err(|e| e.to_string()));
    match parsed {
        Ok(v) => Ok(Some(v)),
        Err(message) => {
            errors.push(StructureError {
                path: rel.clone(),
                message,
            });
            Ok(None)
        }
    }
}

pub fn decode(bytes: Vec<u8>) -> Result<String, String> {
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
