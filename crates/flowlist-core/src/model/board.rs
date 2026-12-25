//! Kanban boards: ordered columns, per-board card placements and WIP limits.
//!
//! A board is a first-class library object. Card membership comes from the
//! board's filter; column position and manual rank are stored per board so one
//! task can sit in different columns on different boards.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::ids::{BoardId, ColumnId, TaskId};
use crate::model::{FilterNode, IconSpec};
use crate::time::now;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WipPolicy {
    #[default]
    Block,
    Warn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoardColumnKind {
    #[default]
    Normal,
    Done,
}

impl BoardColumnKind {
    pub fn slug(self) -> &'static str {
        match self {
            BoardColumnKind::Normal => "normal",
            BoardColumnKind::Done => "done",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "normal" | "regular" => Some(BoardColumnKind::Normal),
            "done" | "complete" | "completed" => Some(BoardColumnKind::Done),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardSwimlane {
    Project,
    Folder,
    Tag,
    Priority,
    Flag,
}

impl BoardSwimlane {
    pub fn slug(self) -> &'static str {
        match self {
            BoardSwimlane::Project => "project",
            BoardSwimlane::Folder => "folder",
            BoardSwimlane::Tag => "tag",
            BoardSwimlane::Priority => "priority",
            BoardSwimlane::Flag => "flag",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "project" | "projects" => Some(BoardSwimlane::Project),
            "folder" | "folders" => Some(BoardSwimlane::Folder),
            "tag" | "tags" => Some(BoardSwimlane::Tag),
            "priority" => Some(BoardSwimlane::Priority),
            "flag" | "flagged" => Some(BoardSwimlane::Flag),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardCardField {
    Project,
    Tags,
    Due,
    Defer,
    Planned,
    Priority,
    Flag,
    Estimate,
    Checklist,
    Attachments,
    Description,
    Created,
    Changed,
    Urgency,
}

impl BoardCardField {
    pub const ALL: [BoardCardField; 14] = [
        BoardCardField::Project,
        BoardCardField::Tags,
        BoardCardField::Due,
        BoardCardField::Defer,
        BoardCardField::Planned,
        BoardCardField::Priority,
        BoardCardField::Flag,
        BoardCardField::Estimate,
        BoardCardField::Checklist,
        BoardCardField::Attachments,
        BoardCardField::Description,
        BoardCardField::Created,
        BoardCardField::Changed,
        BoardCardField::Urgency,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            BoardCardField::Project => "project",
            BoardCardField::Tags => "tags",
            BoardCardField::Due => "due",
            BoardCardField::Defer => "defer",
            BoardCardField::Planned => "planned",
            BoardCardField::Priority => "priority",
            BoardCardField::Flag => "flag",
            BoardCardField::Estimate => "estimate",
            BoardCardField::Checklist => "checklist",
            BoardCardField::Attachments => "attachments",
            BoardCardField::Description => "description",
            BoardCardField::Created => "created",
            BoardCardField::Changed => "changed",
            BoardCardField::Urgency => "urgency",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|field| field.slug() == value)
    }
}

pub fn default_card_fields() -> Vec<BoardCardField> {
    vec![
        BoardCardField::Project,
        BoardCardField::Tags,
        BoardCardField::Due,
        BoardCardField::Priority,
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardColumn {
    pub id: ColumnId,
    pub name: String,
    #[serde(default)]
    pub kind: BoardColumnKind,
    #[serde(default)]
    pub wip_limit: Option<u32>,
    #[serde(default)]
    pub wip_policy: WipPolicy,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub description: String,
}

impl BoardColumn {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: ColumnId::new(),
            name: name.into(),
            kind: BoardColumnKind::Normal,
            wip_limit: None,
            wip_policy: WipPolicy::Block,
            color: None,
            description: String::new(),
        }
    }

    pub fn done(name: impl Into<String>) -> Self {
        Self {
            kind: BoardColumnKind::Done,
            ..Self::new(name)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreviousPlacement {
    pub column: ColumnId,
    pub rank: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardPlacement {
    pub column: ColumnId,
    #[serde(default)]
    pub rank: f64,
    #[serde(default = "now")]
    pub entered_at: DateTime<Utc>,
    /// Where the card was before being completed into a Done column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<PreviousPlacement>,
    /// Optional card colour: one of [`CARD_COLORS`] or `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Explicitly added to the board without matching its filter. Filter-
    /// matched cards stay governed by the filter until removed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub manual: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The card and column colour palette. Each token resolves to the same tone
/// in every theme family; the UI applies it as an accent stripe and tint.
pub const CARD_COLORS: [(&str, u32); 10] = [
    ("red", 0xE5484D),
    ("orange", 0xF76B15),
    ("amber", 0xF5A524),
    ("green", 0x30A46C),
    ("teal", 0x12A594),
    ("blue", 0x0090FF),
    ("indigo", 0x3E63DD),
    ("purple", 0x8E4EC6),
    ("pink", 0xE93D82),
    ("gray", 0x8B8D98),
];

/// Validate and canonicalise a colour token, synonym or `#RRGGBB` value.
/// Empty values, `none` and `auto` clear the colour.
pub fn normalize_board_color(input: &str) -> Result<Option<String>> {
    let raw = input.trim().to_ascii_lowercase();
    if raw.is_empty() || matches!(raw.as_str(), "none" | "auto" | "default") {
        return Ok(None);
    }
    if let Some(hex) = raw.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Ok(Some(format!("#{}", hex.to_ascii_uppercase())));
        }
        return Err(Error::invalid(format!(
            "invalid colour “{input}”; use #RRGGBB or one of: {}",
            CARD_COLORS
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let canonical = match raw.as_str() {
        "red" | "danger" | "coral" => "red",
        "orange" => "orange",
        "amber" | "yellow" | "warning" => "amber",
        "green" | "success" => "green",
        "teal" | "cyan" => "teal",
        "blue" | "info" => "blue",
        "indigo" => "indigo",
        "purple" | "violet" => "purple",
        "pink" | "rose" => "pink",
        "gray" | "grey" | "slate" => "gray",
        _ => {
            return Err(Error::invalid(format!(
                "unknown colour “{input}”; use one of: {} or #RRGGBB",
                CARD_COLORS
                    .iter()
                    .map(|(name, _)| *name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    };
    Ok(Some(canonical.to_string()))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardPosition {
    Top,
    Bottom,
    Before(TaskId),
    After(TaskId),
    Index(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnPosition {
    Start,
    End,
    Before(ColumnId),
    After(ColumnId),
    Index(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: BoardId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub filter: FilterNode,
    #[serde(default)]
    pub columns: Vec<BoardColumn>,
    #[serde(default)]
    pub placements: BTreeMap<TaskId, CardPlacement>,
    #[serde(default)]
    pub swimlane_by: Option<BoardSwimlane>,
    #[serde(default = "default_card_fields")]
    pub card_fields: Vec<BoardCardField>,
    #[serde(default)]
    pub position: u32,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub icon: Option<IconSpec>,
    /// Optional board identity colour: one of [`CARD_COLORS`] or `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default = "now")]
    pub created_at: DateTime<Utc>,
    #[serde(default = "now")]
    pub modified_at: DateTime<Utc>,
}

impl Board {
    pub fn new(name: impl Into<String>) -> Self {
        let at = now();
        Self {
            id: BoardId::new(),
            name: name.into(),
            description: String::new(),
            filter: FilterNode::default(),
            columns: Vec::new(),
            placements: BTreeMap::new(),
            swimlane_by: None,
            card_fields: default_card_fields(),
            position: 0,
            archived: false,
            icon: None,
            color: None,
            created_at: at,
            modified_at: at,
        }
    }

    pub fn column(&self, id: &ColumnId) -> Result<&BoardColumn> {
        self.columns
            .iter()
            .find(|column| &column.id == id)
            .ok_or_else(|| Error::not_found(ColumnId::label(), id.to_string()))
    }

    pub fn column_mut(&mut self, id: &ColumnId) -> Result<&mut BoardColumn> {
        self.columns
            .iter_mut()
            .find(|column| &column.id == id)
            .ok_or_else(|| Error::not_found(ColumnId::label(), id.to_string()))
    }

    pub fn done_column(&self) -> Option<&BoardColumn> {
        self.columns
            .iter()
            .find(|column| column.kind == BoardColumnKind::Done)
    }

    pub fn default_column(&self) -> Option<&BoardColumn> {
        self.columns.first()
    }

    /// Resolve a column by id, unique short id or case-insensitive name.
    pub fn resolve_column(&self, spec: &str) -> Result<ColumnId> {
        let spec = spec.trim();
        if spec.is_empty() {
            return Err(Error::invalid("empty column reference"));
        }
        let by_id: Vec<&BoardColumn> = self
            .columns
            .iter()
            .filter(|column| column.id.matches_spec(spec))
            .collect();
        match by_id.as_slice() {
            [one] => return Ok(one.id.clone()),
            many if many.len() > 1 => {
                return Err(Error::Ambiguous {
                    prefix: spec.to_string(),
                    matches: many.len(),
                });
            }
            _ => {}
        }
        let by_name: Vec<&BoardColumn> = self
            .columns
            .iter()
            .filter(|column| column.name.eq_ignore_ascii_case(spec))
            .collect();
        match by_name.as_slice() {
            [] => Err(Error::not_found(ColumnId::label(), spec.to_string())),
            [one] => Ok(one.id.clone()),
            many => Err(Error::Ambiguous {
                prefix: spec.to_string(),
                matches: many.len(),
            }),
        }
    }
}
