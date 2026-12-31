use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct Uid(String);

impl TryFrom<String> for Uid {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        const CROCKFORD_BASE32: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
        // 26文字で128ビットに収まるのは、先頭が `0`〜`7` のときだけ。
        let fits = s.starts_with(|c| ('0'..='7').contains(&c));
        if s.chars().count() == 26 && fits && s.chars().all(|c| CROCKFORD_BASE32.contains(c)) {
            Ok(Uid(s))
        } else {
            Err(format!(
                "invalid UID {s:?}: expected a 26-character uppercase ULID"
            ))
        }
    }
}

impl fmt::Display for Uid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct DisplayId(String);

impl DisplayId {
    pub fn is_valid(s: &str) -> bool {
        !s.is_empty()
            && s.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            })
    }

    /// 表示IDに使えない予約語。`spec/Formatting.md` の「予約語」に従う。
    fn is_reserved(s: &str) -> bool {
        let numbered_device = ["com", "lpt"].iter().any(|prefix| {
            s.strip_prefix(prefix)
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        });
        matches!(s, "feature" | "con" | "prn" | "aux" | "nul") || numbered_device
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DisplayId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl TryFrom<String> for DisplayId {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        if Self::is_valid(&s) && Self::is_reserved(&s) {
            Err(format!("display ID {s:?} is reserved"))
        } else if Self::is_valid(&s) {
            Ok(DisplayId(s))
        } else {
            Err(format!(
                "invalid display ID {s:?}: must match ^[a-z0-9]+(-[a-z0-9]+)*$"
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "Vec<Uid>")]
pub struct Satisfies(Vec<Uid>);

impl TryFrom<Vec<Uid>> for Satisfies {
    type Error = String;

    fn try_from(v: Vec<Uid>) -> Result<Self, String> {
        if v.is_empty() {
            Err("`satisfies` must contain at least one requirement UID".to_string())
        } else {
            Ok(Satisfies(v))
        }
    }
}

impl Satisfies {
    pub fn as_slice(&self) -> &[Uid] {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RequirementStatus {
    Proposed,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthoredBy {
    Human,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub mid: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Statement { title: String, statement: String },
    Source(Source),
}

pub const BOTH_BODIES: &str = "`statement` and `source` are mutually exclusive";
pub const TITLE_WITH_SOURCE: &str = "`title` is not allowed with `source`";

impl Body {
    /// `None` は、`statement` も `source` も無いこと。
    pub fn from_parts(
        title: Option<String>,
        statement: Option<String>,
        source: Option<Source>,
    ) -> Result<Option<Self>, String> {
        match (title, statement, source) {
            (_, Some(_), Some(_)) => Err(BOTH_BODIES.into()),
            (_, None, None) => Ok(None),
            (Some(title), Some(statement), None) => Ok(Some(Body::Statement { title, statement })),
            (None, Some(_), None) => Err("`statement` requires `title`".into()),
            (None, None, Some(source)) => Ok(Some(Body::Source(source))),
            (Some(_), None, Some(_)) => Err(TITLE_WITH_SOURCE.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequirement {
    uid: Uid,
    id: DisplayId,
    status: RequirementStatus,
    origin: String,
    title: Option<String>,
    statement: Option<String>,
    source: Option<Source>,
    #[serde(default)]
    unknowns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawRequirement")]
pub struct Requirement {
    pub uid: Uid,
    pub id: DisplayId,
    pub status: RequirementStatus,
    pub origin: String,
    pub body: Body,
    pub unknowns: Vec<String>,
}

impl TryFrom<RawRequirement> for Requirement {
    type Error = String;

    fn try_from(raw: RawRequirement) -> Result<Self, String> {
        let body = Body::from_parts(raw.title, raw.statement, raw.source)?
            .ok_or("one of `statement` or `source` is required")?;
        Ok(Requirement {
            uid: raw.uid,
            id: raw.id,
            status: raw.status,
            origin: raw.origin,
            body,
            unknowns: raw.unknowns,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reviewed {
    pub by: String,
    pub description: String,
    pub requirements: BTreeMap<Uid, String>,
    pub authored_by: AuthoredBy,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub uid: Uid,
    pub id: DisplayId,
    pub title: String,
    pub authored_by: AuthoredBy,
    pub description: String,
    pub satisfies: Satisfies,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub procedures: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed: Option<Reviewed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Step {
    Text(String),
    Use(UseStep),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UseStep {
    #[serde(rename = "use")]
    pub procedure: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioReviewed {
    pub by: String,
    pub case_revision: String,
    pub feature_uid: Uid,
    pub feature_description: String,
    pub authored_by: AuthoredBy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<ReviewedBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub uid: Uid,
    pub id: DisplayId,
    pub title: String,
    pub authored_by: AuthoredBy,
    pub steps: Vec<Step>,
    pub results: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed: Option<ScenarioReviewed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedScenario {
    pub feature: DisplayId,
    pub scenario: Scenario,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct TargetPath(String);

impl TryFrom<String> for TargetPath {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        let bad = |reason: &str| Err(format!("invalid target path {s:?}: {reason}"));
        if s.is_empty() {
            return bad("it is empty");
        }
        if s.contains('\\') {
            return bad("it contains `\\`; separate elements with `/`");
        }
        if s.starts_with('/') {
            return bad("it is absolute; give a path relative to the project root");
        }
        if s.ends_with('/') {
            return bad("it ends with `/`; give a file");
        }
        if s.split('/').any(str::is_empty) {
            return bad("it has an empty element");
        }
        if s.split('/').any(|e| e == "." || e == "..") {
            return bad("it has a `.` or `..` element");
        }
        let path = std::path::Path::new(&s);
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::Prefix(_)))
        {
            return bad("it is absolute; give a path relative to the project root");
        }
        Ok(TargetPath(s))
    }
}

impl TargetPath {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TargetPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct Keyword(String);

impl TryFrom<String> for Keyword {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        if s.is_empty() {
            Err("the keyword is empty".to_string())
        } else {
            Ok(Keyword(s))
        }
    }
}

impl Keyword {
    pub fn found_in(&self, stored: &[u8]) -> bool {
        stored.windows(self.0.len()).any(|w| w == self.0.as_bytes())
    }
}

impl fmt::Display for Keyword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub trait Declared {
    fn path(&self) -> &TargetPath;
    fn keyword(&self) -> &Keyword;
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub path: TargetPath,
    pub keyword: Keyword,
}

impl Declared for Target {
    fn path(&self) -> &TargetPath {
        &self.path
    }

    fn keyword(&self) -> &Keyword {
        &self.keyword
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewedTarget {
    pub path: TargetPath,
    pub keyword: Keyword,
    pub fingerprint: String,
}

impl Declared for ReviewedTarget {
    fn path(&self) -> &TargetPath {
        &self.path
    }

    fn keyword(&self) -> &Keyword {
        &self.keyword
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Targets<T>(Vec<T>);

impl<T: Declared> TryFrom<Vec<T>> for Targets<T> {
    type Error = String;

    fn try_from(v: Vec<T>) -> Result<Self, String> {
        if v.is_empty() {
            return Err("`targets` must contain at least one target".to_string());
        }
        for (i, t) in v.iter().enumerate() {
            if v[..i]
                .iter()
                .any(|u| u.path() == t.path() && u.keyword() == t.keyword())
            {
                return Err(format!(
                    "the target {:?} with keyword {:?} appears more than once",
                    t.path().as_str(),
                    t.keyword().to_string()
                ));
            }
        }
        Ok(Targets(v))
    }
}

impl<T> Targets<T> {
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode<T> {
    Manual,
    Automated(Targets<T>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum ModeName {
    Automated,
    Manual,
}

impl<T: Declared> Mode<T> {
    fn from_parts(mode: ModeName, targets: Option<Vec<T>>) -> Result<Self, String> {
        match (mode, targets) {
            (ModeName::Manual, None) => Ok(Mode::Manual),
            (ModeName::Manual, Some(_)) => {
                Err("`targets` is not allowed with `mode: manual`".to_string())
            }
            (ModeName::Automated, Some(targets)) => {
                Ok(Mode::Automated(Targets::try_from(targets)?))
            }
            (ModeName::Automated, None) => Err("`mode: automated` requires `targets`".to_string()),
        }
    }
}

impl<T> Mode<T> {
    fn into_parts(self) -> (ModeName, Option<Vec<T>>) {
        match self {
            Mode::Manual => (ModeName::Manual, None),
            Mode::Automated(targets) => (ModeName::Automated, Some(targets.0)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawBinding {
    case_uid: Uid,
    mode: ModeName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    targets: Option<Vec<Target>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "RawBinding", into = "RawBinding")]
pub struct Binding {
    pub case_uid: Uid,
    pub mode: Mode<Target>,
}

impl TryFrom<RawBinding> for Binding {
    type Error = String;

    fn try_from(raw: RawBinding) -> Result<Self, String> {
        Ok(Binding {
            case_uid: raw.case_uid,
            mode: Mode::from_parts(raw.mode, raw.targets)?,
        })
    }
}

impl From<Binding> for RawBinding {
    fn from(b: Binding) -> RawBinding {
        let (mode, targets) = b.mode.into_parts();
        RawBinding {
            case_uid: b.case_uid,
            mode,
            targets,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawReviewedBinding {
    mode: ModeName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    targets: Option<Vec<ReviewedTarget>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "RawReviewedBinding", into = "RawReviewedBinding")]
pub struct ReviewedBinding {
    pub mode: Mode<ReviewedTarget>,
}

impl TryFrom<RawReviewedBinding> for ReviewedBinding {
    type Error = String;

    fn try_from(raw: RawReviewedBinding) -> Result<Self, String> {
        Ok(ReviewedBinding {
            mode: Mode::from_parts(raw.mode, raw.targets)?,
        })
    }
}

impl From<ReviewedBinding> for RawReviewedBinding {
    fn from(b: ReviewedBinding) -> RawReviewedBinding {
        let (mode, targets) = b.mode.into_parts();
        RawReviewedBinding { mode, targets }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(keyword: &str, stored: &[u8]) -> bool {
        Keyword::try_from(keyword.to_string())
            .unwrap()
            .found_in(stored)
    }

    #[test]
    fn matching_is_case_sensitive_and_works_on_bytes() {
        assert!(found("Hello", b"say Hello"));
        assert!(!found("hello", b"say Hello"));
        assert!(found("a", &[0xff, b'a', 0xfe]));
        assert!(!found("a", b""));
    }
}
