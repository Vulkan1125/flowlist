//! Named report definitions saved with the library.

use serde::{Deserialize, Serialize};

use crate::ids::{BoardId, ReportId};
use crate::model::{FilterNode, GroupBy, SortBy};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryBy {
    Project,
    Folder,
    Tag,
}

impl SummaryBy {
    pub fn slug(self) -> &'static str {
        match self {
            SummaryBy::Project => "project",
            SummaryBy::Folder => "folder",
            SummaryBy::Tag => "tag",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SummaryBy::Project => "Project",
            SummaryBy::Folder => "Folder",
            SummaryBy::Tag => "Tag",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "project" | "projects" | "proj" => Some(SummaryBy::Project),
            "folder" | "folders" => Some(SummaryBy::Folder),
            "tag" | "tags" => Some(SummaryBy::Tag),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportPeriod {
    Day,
    Week,
    Month,
    Year,
}

impl ReportPeriod {
    pub fn slug(self) -> &'static str {
        match self {
            ReportPeriod::Day => "day",
            ReportPeriod::Week => "week",
            ReportPeriod::Month => "month",
            ReportPeriod::Year => "year",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ReportPeriod::Day => "Day",
            ReportPeriod::Week => "Week",
            ReportPeriod::Month => "Month",
            ReportPeriod::Year => "Year",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "day" | "daily" | "days" => Some(ReportPeriod::Day),
            "week" | "weekly" | "weeks" => Some(ReportPeriod::Week),
            "month" | "monthly" | "months" => Some(ReportPeriod::Month),
            "year" | "yearly" | "annual" | "annually" | "years" => Some(ReportPeriod::Year),
            _ => None,
        }
    }

    pub fn default_periods(self) -> usize {
        match self {
            ReportPeriod::Day => 14,
            ReportPeriod::Week => 8,
            ReportPeriod::Month => 6,
            ReportPeriod::Year => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReportKind {
    Summary {
        by: SummaryBy,
    },
    List {
        #[serde(default)]
        group_by: GroupBy,
        #[serde(default)]
        sort: SortBy,
        #[serde(default)]
        show_completed: bool,
        #[serde(default)]
        columns: Vec<String>,
    },
    History {
        by: ReportPeriod,
        periods: usize,
    },
    Burndown {
        by: ReportPeriod,
        periods: usize,
    },
    /// Board flow metrics: WIP aging, cycle time and cumulative flow.
    Flow {
        #[serde(default)]
        board: Option<BoardId>,
        by: ReportPeriod,
        #[serde(default = "default_flow_periods")]
        periods: usize,
    },
}

fn default_flow_periods() -> usize {
    8
}

impl ReportKind {
    pub fn slug(&self) -> &'static str {
        match self {
            ReportKind::Summary { .. } => "summary",
            ReportKind::List { .. } => "list",
            ReportKind::History { .. } => "history",
            ReportKind::Burndown { .. } => "burndown",
            ReportKind::Flow { .. } => "flow",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportDef {
    pub id: ReportId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub kind: ReportKind,
    #[serde(default)]
    pub filter: FilterNode,
}

impl ReportDef {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: ReportId::new(),
            name: name.into(),
            description: String::new(),
            kind: ReportKind::Summary {
                by: SummaryBy::Project,
            },
            filter: FilterNode::All(Vec::new()),
        }
    }
}
