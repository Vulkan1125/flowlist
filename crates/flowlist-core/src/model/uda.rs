//! User-defined task attributes (UDAs).
//!
//! A UDA definition lives in library settings; task values are stored as
//! strings in `Task::udas` and validated against the definition when written.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UdaType {
    #[default]
    String,
    Numeric,
    Uuid,
    Date,
    Duration,
}

impl UdaType {
    pub const ALL: [UdaType; 5] = [
        UdaType::String,
        UdaType::Numeric,
        UdaType::Uuid,
        UdaType::Date,
        UdaType::Duration,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            UdaType::String => "string",
            UdaType::Numeric => "numeric",
            UdaType::Uuid => "uuid",
            UdaType::Date => "date",
            UdaType::Duration => "duration",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UdaType::String => "String",
            UdaType::Numeric => "Numeric",
            UdaType::Uuid => "UUID",
            UdaType::Date => "Date",
            UdaType::Duration => "Duration",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "string" | "str" | "text" => Some(UdaType::String),
            "numeric" | "number" | "num" | "float" | "integer" | "int" => Some(UdaType::Numeric),
            "uuid" => Some(UdaType::Uuid),
            "date" => Some(UdaType::Date),
            "duration" => Some(UdaType::Duration),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UdaDef {
    /// Lowercase identifier used on the command line and in filters.
    pub name: String,
    #[serde(rename = "type")]
    pub kind: UdaType,
    /// Human label shown in reports. Defaults to a capitalised name.
    pub label: Option<String>,
    /// Allowed values for a string UDA; empty means any value is allowed.
    pub values: Vec<String>,
    /// Value assigned to new tasks when none is supplied.
    pub default: Option<String>,
}

impl UdaDef {
    pub fn new(name: impl Into<String>, kind: UdaType) -> Self {
        Self {
            name: name.into(),
            kind,
            label: None,
            values: Vec::new(),
            default: None,
        }
    }

    pub fn display_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| {
            let mut chars = self.name.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => self.name.clone(),
            }
        })
    }
}

/// Field names reserved by the built-in task model; a UDA cannot shadow them.
pub const RESERVED_UDA_NAMES: [&str; 30] = [
    "id",
    "short_id",
    "title",
    "description",
    "summary",
    "notes",
    "note",
    "project",
    "parent",
    "heading",
    "tags",
    "tag",
    "checklist",
    "due",
    "defer",
    "planned",
    "estimate",
    "priority",
    "flag",
    "flagged",
    "repeat",
    "recur",
    "depends",
    "entry",
    "modified",
    "completed",
    "trashed",
    "status",
    "urgency",
    "fullscreen",
];

pub fn normalize_uda_name(name: &str) -> Result<String, String> {
    let name = name.trim().to_ascii_lowercase();
    if name.is_empty() {
        return Err("UDA name cannot be empty".to_string());
    }
    if name.starts_with("uda.") {
        return Err("write the UDA name without the “uda.” prefix".to_string());
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
    {
        return Err(format!(
            "invalid UDA name “{name}”: use letters, digits, underscores or hyphens"
        ));
    }
    if name.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        return Err("UDA name cannot start with a digit".to_string());
    }
    if RESERVED_UDA_NAMES.contains(&name.as_str()) {
        return Err(format!("“{name}” is a built-in field and cannot be a UDA"));
    }
    Ok(name)
}
