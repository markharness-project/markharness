//! 永続エンティティの型。型に合わない入力は、読み込みで構造エラーになる。
//! 後続のコマンドが読むフィールドを含むので、いまは使われないものがある。
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

/// UID。26文字の大文字の ULID(Crockford base32)。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct Uid(String);

impl TryFrom<String> for Uid {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        const ALPHABET: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
        // 26文字で128ビットに収まるのは、先頭が `0`〜`7` のときだけ。
        let fits = s.starts_with(|c| ('0'..='7').contains(&c));
        if s.chars().count() == 26 && fits && s.chars().all(|c| ALPHABET.contains(c)) {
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

/// 表示ID。`^[a-z0-9]+(-[a-z0-9]+)*$` に合う。ファイル名にも使う。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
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

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DisplayId {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        if Self::is_valid(&s) {
            Ok(DisplayId(s))
        } else {
            Err(format!(
                "invalid display ID {s:?}: must match ^[a-z0-9]+(-[a-z0-9]+)*$"
            ))
        }
    }
}

/// Feature が満たす要求の UID。1件以上で、空の値は作れない。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RequirementStatus {
    Proposed,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthoredBy {
    Human,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub mid: String,
}

/// 要求の本文の持ち方。`statement` を持つか、StrictDoc の要求を `source` で指すかの、どちらか一方。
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

/// `review` が書く確認記録。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reviewed {
    pub by: String,
    pub description: String,
    pub requirements: BTreeMap<Uid, String>,
    pub authored_by: AuthoredBy,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub uid: Uid,
    pub id: DisplayId,
    pub title: String,
    pub authored_by: AuthoredBy,
    pub description: String,
    pub satisfies: Satisfies,
    #[serde(default)]
    pub procedures: BTreeMap<String, Vec<String>>,
    pub reviewed: Option<Reviewed>,
}
