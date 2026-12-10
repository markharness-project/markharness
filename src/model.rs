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
    Statement(String),
    Source(Source),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequirement {
    uid: Uid,
    id: DisplayId,
    status: RequirementStatus,
    origin: String,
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
        let body = match (raw.statement, raw.source) {
            (Some(s), None) => Body::Statement(s),
            (None, Some(s)) => Body::Source(s),
            (Some(_), Some(_)) => {
                return Err("`statement` and `source` are mutually exclusive".into());
            }
            (None, None) => return Err("one of `statement` or `source` is required".into()),
        };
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

/// Scenario の手順。文字列、または Feature の共通手順への参照(`use:`)。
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
}

/// `features/<feature-id>/<scenario-id>.yml` の中身。所属 Feature は置かれたディレクトリで決まり、
/// ファイルには書かない。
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

/// 所属する Feature(のディレクトリ名)つきの Scenario。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedScenario {
    pub feature: DisplayId,
    pub scenario: Scenario,
}
