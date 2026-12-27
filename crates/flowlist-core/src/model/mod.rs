//! Entity definitions.

pub mod annotation;
pub mod attachment;
pub mod board;
pub mod collaboration;
pub mod folder;
pub mod icon;
pub mod perspective;
pub mod project;
pub mod repeat;
pub mod report;
pub mod settings;
pub mod tag;
pub mod task;
pub mod uda;

pub use annotation::Annotation;
pub use board::{
    Board, BoardCardField, BoardColumn, BoardColumnKind, BoardSwimlane, CardPlacement,
    CardPosition, ColumnPosition, PreviousPlacement, WipPolicy, default_card_fields,
};
pub use collaboration::{Actor, ExternalRef};
pub use folder::Folder;
pub use icon::IconSpec;
pub use perspective::{
    AvailabilityFilter, BuiltinPerspective, Condition, DateField, DateRangeFilter, DateUnit,
    DueWindow, FilterNode, FilterStatus, GroupBy, ItemKindFilter, Perspective, ProjectStatusFilter,
    SortBy, TagStatusFilter, TaskStatus, TextMode, TextScope, UdaCompare, VirtualTag,
};
pub use project::{Project, ProjectHeading, ProjectIcon, ProjectKind, ProjectStatus};
pub use repeat::{
    RepeatEnd, RepeatMode, RepeatOutcome, RepeatPattern, RepeatRule, RepeatSchedule,
    increment_repeat_title,
};
pub use report::{ReportDef, ReportKind, ReportPeriod, SummaryBy};
pub use settings::{ColumnAlign, MapProvider, Settings, SidebarOptions};
pub use tag::{Geo, Tag, TagStatus};
pub use task::ChecklistItem;
pub use task::{AlertEvent, DefaultNotification, Priority, Task, TaskAlert};
pub use uda::{UdaDef, UdaType};
