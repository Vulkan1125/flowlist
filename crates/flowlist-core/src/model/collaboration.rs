//! Opt-in collaboration metadata for shared workspace tasks.
//!
//! Personal libraries never set these fields; they are omitted from JSON when
//! absent so ordinary Flowlist data and clients are unchanged.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{Error, Result};

/// A stable person or service actor. InsightBooks user ids are expected to use
/// the `insightbooks` provider; Flowlist never stores their password.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Actor {
    #[serde(default)]
    pub provider: String,
    pub id: String,
    #[serde(default)]
    pub name: String,
}

impl Actor {
    pub fn new(
        provider: impl Into<String>,
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            provider: provider.into(),
            id: id.into(),
            name: name.into(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.provider.trim().is_empty() {
            return Err(Error::invalid("actor provider cannot be empty"));
        }
        if self.id.trim().is_empty() {
            return Err(Error::invalid("actor id cannot be empty"));
        }
        Ok(())
    }

    /// Two actors are the same person when provider and id match; display
    /// names may change without breaking assignment.
    pub fn same_actor(&self, other: &Self) -> bool {
        self.provider == other.provider && self.id == other.id
    }

    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
}

/// Link from a Flowlist task to an external record (for example an
/// InsightBooks purchase bill awaiting approval).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExternalRef {
    pub provider: String,
    #[serde(default)]
    pub workspace_id: String,
    #[serde(default)]
    pub company_id: Option<i64>,
    pub entity_type: String,
    #[serde(default, deserialize_with = "deserialize_loose_string")]
    pub entity_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

impl ExternalRef {
    pub fn validate(&self) -> Result<()> {
        if self.provider.trim().is_empty() {
            return Err(Error::invalid(
                "external reference provider cannot be empty",
            ));
        }
        if self.workspace_id.trim().is_empty() {
            return Err(Error::invalid(
                "external reference workspace_id cannot be empty",
            ));
        }
        if self.entity_type.trim().is_empty() {
            return Err(Error::invalid(
                "external reference entity_type cannot be empty",
            ));
        }
        if self.entity_id.trim().is_empty() {
            return Err(Error::invalid(
                "external reference entity_id cannot be empty",
            ));
        }
        Ok(())
    }

    /// Stable idempotency key for this reference.
    pub fn identity_key(&self) -> (String, String, Option<i64>, String, String) {
        (
            self.provider.clone(),
            self.workspace_id.clone(),
            self.company_id,
            self.entity_type.clone(),
            self.entity_id.clone(),
        )
    }
}

fn deserialize_loose_string<'de, D>(deserializer: D) -> std::result::Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::Error as _;
    match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::String(value) => Ok(value),
        serde_json::Value::Number(value) => Ok(value.to_string()),
        other => Err(D::Error::custom(format!(
            "expected a string or number id, got {other}"
        ))),
    }
}

/// Duplicate check used by `Db::validate`: maps identity keys to task ids.
pub fn find_duplicate_external_ref<'a>(
    refs: impl IntoIterator<Item = (&'a str, &'a ExternalRef)>,
) -> BTreeMap<(String, String, Option<i64>, String, String), String> {
    let mut seen = BTreeMap::new();
    for (task_id, reference) in refs {
        if let Some(previous) = seen.insert(reference.identity_key(), task_id.to_string()) {
            return BTreeMap::from([(reference.identity_key(), previous)]);
        }
    }
    BTreeMap::new()
}
