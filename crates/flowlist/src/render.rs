//! JSON shapes shared by the CLI (`--json`) and the MCP server. Keeping one
//! renderer means scripts and agents see identical field names.

use serde_json::{Value, json};

use flowlist_core::db::Db;
use flowlist_core::ids::{BoardId, ProjectId, TagId, TaskId};
use flowlist_core::model::{Board, BoardColumnKind, ProjectStatus, Task, TaskAlert};
use flowlist_core::query::availability;
use flowlist_core::query::board_view;
use flowlist_core::query::{Availability, Group};
use flowlist_core::stats::Stats;
use flowlist_core::time::now;

pub fn task_value(db: &Db, id: &TaskId) -> Value {
    task_value_with_blocking(db, id, None)
}

fn task_value_with_blocking(
    db: &Db,
    id: &TaskId,
    blocking_map: Option<&std::collections::BTreeMap<TaskId, Vec<TaskId>>>,
) -> Value {
    let Some(task) = db.tasks.get(id) else {
        return Value::Null;
    };
    let status = availability::availability(db, id, now());
    let blocking_ids = match blocking_map {
        Some(map) => map.get(id).cloned().unwrap_or_default(),
        None => flowlist_core::query::availability::blocking_tasks(db, &task.id),
    };
    let project_path = db
        .effective_project(id)
        .map(|project| db.project_path(&project));
    let heading_title = task_heading_title(db, task);
    let tags: Vec<String> = task
        .tags
        .iter()
        .filter_map(|tag| tag_path(db, tag))
        .collect();
    let mut value = json!({
        "id": task.id.to_string(),
        "short_id": task.id.short(),
        "title": task.title,
        "notes": task.notes,
        "project": task.project.as_ref().map(ToString::to_string),
        "project_path": project_path,
        "heading": task.heading.as_ref().map(ToString::to_string),
        "heading_title": heading_title,
        "parent": task.parent.as_ref().map(ToString::to_string),
        "tags": tags,
        "checklist": task.checklist.iter().map(|item| json!({
            "id": item.id.to_string(),
            "short_id": item.id.short(),
            "title": item.title,
            "completed": item.completed,
        })).collect::<Vec<_>>(),
        "checklist_completed": task.checklist_progress().0,
        "checklist_total": task.checklist_progress().1,
        "due": task.due.map(|stamp| stamp.to_input_string()),
        "due_at": task.due.map(|stamp| stamp.instant().to_rfc3339()),
        "due_zone": task.due.map(|stamp| stamp.zone.as_str()),
        "defer": task.defer.map(|stamp| stamp.to_input_string()),
        "defer_at": task.defer.map(|stamp| stamp.instant().to_rfc3339()),
        "defer_zone": task.defer.map(|stamp| stamp.zone.as_str()),
        "planned": task.planned.map(|stamp| stamp.to_input_string()),
        "planned_at": task.planned.map(|stamp| stamp.instant().to_rfc3339()),
        "planned_zone": task.planned.map(|stamp| stamp.zone.as_str()),
        "alerts": task.alerts.iter().map(|alert| json!({
            "event": alert.event.slug(),
            "offset_minutes": alert.offset_minutes,
        })).collect::<Vec<_>>(),
        "alerts_text": TaskAlert::format_list(&task.alerts),
        "fullscreen_reminder": task.fullscreen_reminder,
        "fullscreen_notifications": task
            .fullscreen_notifications
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        "removed_notifications": task.removed_notifications.iter().map(|kind| kind.slug()).collect::<Vec<_>>(),
        "custom_notifications": task.custom_notifications.iter().map(|stamp| stamp.to_input_string()).collect::<Vec<_>>(),
        "estimate_min": task.estimate_min,
        "flagged": task.flagged,
        "priority": task.priority.map(|priority| priority.label()),
        "priority_key": task.priority.map(|priority| priority.slug()),
        "annotations": task.annotations.iter().map(|annotation| json!({
            "id": annotation.id.to_string(),
            "short_id": annotation.id.short(),
            "at": annotation.at.to_rfc3339(),
            "text": annotation.text,
        })).collect::<Vec<_>>(),
        "started_at": task.started_at.map(|at| at.to_rfc3339()),
        "depends": task.depends.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "blocking": blocking_ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "urgency": flowlist_core::urgency::rounded(
            flowlist_core::urgency::score_with_blocking(
                db,
                task,
                now(),
                !blocking_ids.is_empty(),
            ),
        ),
        "udas": task.udas,
        "trashed_at": task.trashed_at.map(|at| at.to_rfc3339()),
        "trashed": task.is_trashed(),
        "completed": task.completed,
        "completed_at": task.completed_at.map(|at| at.to_rfc3339()),
        "repeat": task.repeat.as_ref().map(|rule| rule.description()),
        "repeat_series": task.repeat_series.as_ref().map(|id| id.to_string()),
        "sequential": task.sequential,
        "one_off": task.steps_one_off,
        "attachments": task.attachments,
        "availability": status.label(),
        "availability_key": availability_key(&status),
        "availability_detail": status.detail(db),
        "blocked_by": blocked_by_value(db, &status),
        "depth": db.task_depth(id),
        "created_at": task.created_at.to_rfc3339(),
        "modified_at": task.modified_at.to_rfc3339(),
    });
    // Collaboration fields are opt-in. Omitting them keeps ordinary personal
    // task JSON byte-for-byte compatible with older Flowlist clients.
    if let Some(object) = value.as_object_mut() {
        if let Some(assignee) = &task.assignee {
            object.insert("assignee".into(), json!(assignee));
        }
        if let Some(created_by) = &task.created_by {
            object.insert("created_by".into(), json!(created_by));
        }
        if let Some(updated_by) = &task.updated_by {
            object.insert("updated_by".into(), json!(updated_by));
        }
        if let Some(external_ref) = &task.external_ref {
            object.insert("external_ref".into(), json!(external_ref));
        }
    }
    value
}

/// Everything about one task: the list shape plus its heading, parent title
/// and direct subtasks. Used by the CLI `show` command.
pub fn task_detail_value(db: &Db, id: &TaskId) -> Value {
    let mut value = task_value(db, id);
    let Some(task) = db.tasks.get(id) else {
        return Value::Null;
    };
    let Some(object) = value.as_object_mut() else {
        return value;
    };
    let parent_title = task
        .parent
        .as_ref()
        .and_then(|parent| db.tasks.get(parent))
        .map(|parent| parent.title.clone());
    let subtasks: Vec<Value> = task
        .child_order
        .iter()
        .filter_map(|child_id| {
            let child = db.tasks.get(child_id)?;
            let status = availability::availability(db, child_id, now());
            Some(json!({
                "id": child.id.to_string(),
                "short_id": child.id.short(),
                "title": child.title,
                "completed": child.completed,
                "trashed": child.is_trashed(),
                "availability": status.label(),
                "availability_key": availability_key(&status),
                "availability_detail": status.detail(db),
            }))
        })
        .collect();
    let breakdown = flowlist_core::urgency::breakdown(db, task, now());
    let terms: serde_json::Map<String, Value> = breakdown
        .terms
        .iter()
        .map(|term| {
            (
                term.name.to_string(),
                json!(flowlist_core::urgency::rounded(term.value)),
            )
        })
        .collect();
    object.insert("parent_title".into(), json!(parent_title));
    object.insert("subtasks".into(), json!(subtasks));
    object.insert("urgency_breakdown".into(), Value::Object(terms));
    value
}

fn task_heading_title(db: &Db, task: &Task) -> Option<String> {
    let heading = task.heading.as_ref()?;
    let project = task
        .project
        .as_ref()
        .and_then(|project| db.projects.get(project))?;
    project
        .headings
        .iter()
        .find(|item| &item.id == heading)
        .map(|item| item.title.clone())
}

fn availability_key(status: &Availability) -> &'static str {
    match status {
        Availability::Available => "available",
        Availability::Completed => "completed",
        Availability::ProjectOnHold(_) => "project_on_hold",
        Availability::ProjectDone(_) => "project_done",
        Availability::ProjectDropped(_) => "project_dropped",
        Availability::Deferred(_) => "deferred",
        Availability::ProjectDeferred(_, _) => "project_deferred",
        Availability::BlockedByTag(_) => "blocked_by_tag",
        Availability::BlockedBySequence(_) => "blocked_by_sequence",
        Availability::BlockedByDependency(_) => "blocked_by_dependency",
        Availability::ParentUnavailable(_) => "parent_unavailable",
    }
}

fn blocked_by_value(db: &Db, status: &Availability) -> Value {
    match status {
        Availability::BlockedByTag(id) => db
            .tags
            .get(id)
            .map(|tag| {
                json!({
                    "kind": "tag",
                    "id": id.to_string(),
                    "name": tag.name,
                    "path": db.tag_path(id),
                })
            })
            .unwrap_or(Value::Null),
        Availability::BlockedBySequence(id)
        | Availability::ParentUnavailable(id)
        | Availability::BlockedByDependency(id) => db
            .tasks
            .get(id)
            .map(|task| {
                json!({
                    "kind": match status {
                        Availability::BlockedBySequence(_) => "sequence",
                        Availability::BlockedByDependency(_) => "dependency",
                        _ => "parent",
                    },
                    "id": id.to_string(),
                    "short_id": id.short(),
                    "title": task.title,
                })
            })
            .unwrap_or(Value::Null),
        Availability::ProjectOnHold(id)
        | Availability::ProjectDone(id)
        | Availability::ProjectDropped(id) => db
            .projects
            .get(id)
            .map(|project| {
                json!({
                    "kind": "project",
                    "id": id.to_string(),
                    "short_id": id.short(),
                    "name": project.name,
                    "status": status_key(project.status),
                })
            })
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

pub fn groups_value(db: &Db, groups: &[Group]) -> Value {
    let blocking = availability::blocking_map(db);
    json!({
        "groups": groups.iter().map(|group| json!({
            "key": group.key,
            "title": group.title,
            "projects": group.projects.iter().map(|id| project_value(db, id)).collect::<Vec<_>>(),
            "tasks": group.rows.iter().map(|row| {
                let mut value = task_value_with_blocking(db, &row.id, Some(&blocking));
                if let Some(object) = value.as_object_mut() {
                    object.insert("group".into(), json!(group.title));
                    object.insert("depth".into(), json!(row.depth));
                }
                value
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "count": groups.iter().map(|group| group.rows.len() + group.projects.len()).sum::<usize>(),
    })
}

pub fn project_value(db: &Db, id: &ProjectId) -> Value {
    let Some(project) = db.projects.get(id) else {
        return Value::Null;
    };
    let (completed, total) = db.project_progress(id);
    json!({
        "id": project.id.to_string(),
        "short_id": project.id.short(),
        "name": project.name,
        "path": db.project_path(id),
        "notes": project.notes,
        "status": project.status.label(),
        "status_key": status_key(project.status),
        "flagged": project.flagged,
        "completed_at": project.completed_at.map(|at| at.to_rfc3339()),
        "dropped_at": project.dropped_at.map(|at| at.to_rfc3339()),
        "folder": project.folder.as_ref().map(ToString::to_string),
        "folder_path": project.folder.as_ref().map(|folder| db.folder_path(folder)),
        "tags": project.tags.iter().filter_map(|tag| tag_path(db, tag)).collect::<Vec<_>>(),
        "due": project.due.map(|stamp| stamp.to_input_string()),
        "due_zone": project.due.map(|stamp| stamp.zone.as_str()),
        "defer": project.defer.map(|stamp| stamp.to_input_string()),
        "defer_zone": project.defer.map(|stamp| stamp.zone.as_str()),
        "planned": project.planned.map(|stamp| stamp.to_input_string()),
        "planned_zone": project.planned.map(|stamp| stamp.zone.as_str()),
        "alerts": project.alerts,
        "alerts_text": TaskAlert::format_list(&project.alerts),
        "fullscreen_reminder": project.fullscreen_reminder,
        "removed_notifications": project.removed_notifications.iter().map(|kind| kind.slug()).collect::<Vec<_>>(),
        "custom_notifications": project.custom_notifications.iter().map(|stamp| stamp.to_input_string()).collect::<Vec<_>>(),
        "review_interval_days": project.review_interval_days,
        "next_review": project.next_review.format("%Y-%m-%d").to_string(),
        "last_reviewed": project.last_reviewed.map(|date| date.format("%Y-%m-%d").to_string()),
        "review_due": project.is_due_for_review(flowlist_core::time::local_date(now())),
        "sequential": project.sequential,
        "kind": project.effective_kind().label(),
        "kind_key": project.effective_kind().slug(),
        "complete_with_last_action": project.complete_with_last_action,
        "archived": project.is_archived(),
        "icon": &project.icon,
        "attachments": project.attachments,
        "completed_tasks": completed,
        "total_tasks": total,
        "created_at": project.created_at.to_rfc3339(),
        "modified_at": project.modified_at.to_rfc3339(),
    })
}

pub fn project_values(db: &Db, ids: &[ProjectId]) -> Value {
    Value::Array(ids.iter().map(|id| project_value(db, id)).collect())
}

pub fn tag_value(db: &Db, id: &TagId) -> Value {
    let usage = db.tag_usage_count(id, true);
    tag_value_with_usage(db, id, usage)
}

fn tag_value_with_usage(db: &Db, id: &TagId, usage: usize) -> Value {
    let Some(tag) = db.tags.get(id) else {
        return Value::Null;
    };
    json!({
        "id": tag.id.to_string(),
        "short_id": tag.id.short(),
        "name": tag.name,
        "path": db.tag_path(id),
        "status": tag.status.label(),
        "status_key": tag_status_key(tag.status),
        "parent": tag.parent.as_ref().map(ToString::to_string),
        "location": tag.location.map(|geo| json!({"lat": geo.lat, "lon": geo.lon})),
        "usage": usage,
    })
}

pub fn perspective_value(perspective: &flowlist_core::model::Perspective) -> Value {
    json!({
        "id": perspective.id.to_string(),
        "short_id": perspective.id.short(),
        "name": perspective.name,
        "filter": perspective.filter,
        "group_by": perspective.group_by.slug(),
        "sort": perspective.sort.slug(),
        "project_group_by": perspective.project_group_by.slug(),
        "project_sort": perspective.project_sort.slug(),
        "show_completed": perspective.show_completed,
        "position": perspective.position,
        "pinned": perspective.pinned,
        "icon": perspective.icon,
        "description": perspective.description,
    })
}

pub fn tag_values(db: &Db, ids: &[TagId]) -> Value {
    let usage = db.tag_usage_counts(true);
    Value::Array(
        ids.iter()
            .map(|id| tag_value_with_usage(db, id, usage.get(id).copied().unwrap_or(0)))
            .collect(),
    )
}

pub fn stats_value(stats: &Stats) -> Value {
    json!({
        "total_tasks": stats.total_tasks,
        "open_tasks": stats.open_tasks,
        "completed_tasks": stats.completed_tasks,
        "inbox": stats.inbox,
        "available": stats.available,
        "blocked": stats.blocked,
        "deferred": stats.deferred,
        "flagged": stats.flagged,
        "due_today": stats.due_today,
        "overdue": stats.overdue,
        "completed_today": stats.completed_today,
        "active_projects": stats.active_projects,
        "on_hold_projects": stats.on_hold_projects,
        "projects_due_review": stats.projects_due_review,
        "tags": stats.tags,
        "folders": stats.folders,
        "trashed_tasks": stats.trashed_tasks,
    })
}

pub fn search_value(_db: &Db, hits: &[flowlist_core::search::SearchHit]) -> Value {
    json!({
        "hits": hits.iter().map(|hit| json!({
            "kind": hit.kind.label(),
            "id": hit.id,
            "short_id": hit.short_id(),
            "title": hit.title,
            "subtitle": hit.subtitle,
            "score": hit.score,
        })).collect::<Vec<_>>(),
        "count": hits.len(),
    })
}

/// Library-wide settings shared by the GUI, CLI and MCP server.
pub fn settings_value(db: &Db) -> Value {
    let settings = &db.settings;
    let time =
        |value: Option<chrono::NaiveTime>| value.map(|time| time.format("%H:%M").to_string());
    json!({
        "default_review_days": settings.default_review_days,
        "show_completed_days": settings.show_completed_days,
        "changed_days": settings.changed_days,
        "week_starts_on": settings.week_starts_on,
        "due_soon_days": settings.due_soon_days,
        "default_due_time": time(settings.default_due_time),
        "default_defer_time": time(settings.default_defer_time),
        "current_location": settings.current_location,
        "current_location_name": settings.current_location_name,
        "home_tag": settings.home_tag.as_ref().map(|id| db.tag_path(id)),
        "nearby_radius_km": settings.nearby_radius_km,
        "nearby_map_provider": settings.nearby_map_provider.slug(),
        "trash_retention_days": settings.trash_retention_days,
        "forecast_due_counts": settings.forecast_due_counts,
        "forecast_tag": settings.forecast_tag.as_ref().map(|id| db.tag_path(id)),
        "forecast_flagged": settings.forecast_flagged,
        "default_defer_notification": settings.default_defer_notification,
        "default_planned_notification": settings.default_planned_notification,
        "default_latest_start_notification": settings.default_latest_start_notification,
        "default_due_notification": settings.default_due_notification,
        "default_custom_notification_time": time(settings.default_custom_notification_time),
        "auto_archive_closed_projects": settings.auto_archive_closed_projects,
        "column_header_align": settings.column_header_align.slug(),
        "column_value_align": settings.column_value_align.slug(),
        "urgency": settings.urgency,
        "udas": settings.udas,
    })
}

fn board_summary_fields(board: &Board, cards: usize) -> Value {
    json!({
        "id": board.id.to_string(),
        "short_id": board.id.short(),
        "name": board.name,
        "description": board.description,
        "filter": serde_json::to_value(&board.filter).unwrap_or(Value::Null),
        "swimlane_by": board.swimlane_by.map(|value| value.slug()),
        "card_fields": board.card_fields.iter().map(|field| field.slug()).collect::<Vec<_>>(),
        "column_count": board.columns.len(),
        "card_count": cards,
        "archived": board.archived,
        "position": board.position,
        "icon": &board.icon,
        "created_at": board.created_at.to_rfc3339(),
        "modified_at": board.modified_at.to_rfc3339(),
    })
}

pub fn board_summary_value(db: &Db, board: &Board, at: chrono::DateTime<chrono::Utc>) -> Value {
    let view = board_view(db, board, at);
    let cards = view
        .columns
        .iter()
        .map(|column| column.count)
        .sum::<usize>();
    board_summary_fields(board, cards)
}

pub fn board_values(db: &Db, ids: &[BoardId]) -> Value {
    let at = now();
    Value::Array(
        ids.iter()
            .filter_map(|id| db.boards.get(id))
            .map(|board| board_summary_value(db, board, at))
            .collect(),
    )
}

pub fn board_value(db: &Db, id: &BoardId, at: chrono::DateTime<chrono::Utc>) -> Value {
    let Some(board) = db.boards.get(id) else {
        return Value::Null;
    };
    let view = board_view(db, board, at);
    let cards_total = view
        .columns
        .iter()
        .map(|column| column.count)
        .sum::<usize>();
    let blocking = availability::blocking_map(db);
    let mut value = board_summary_fields(board, cards_total);
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "columns".into(),
            Value::Array(
                view.columns
                    .iter()
                    .map(|column| {
                        let cards: Vec<Value> = column
                            .cards
                            .iter()
                            .filter_map(|card| {
                                let task = db.tasks.get(&card.task)?;
                                let placement = card.placement.as_ref();
                                Some(json!({
                                    "task_id": task.id.to_string(),
                                    "short_id": task.id.short(),
                                    "title": task.title,
                                    "placed": placement.is_some(),
                                    "rank": placement.map(|placement| placement.rank),
                                    "color": placement.and_then(|placement| placement.color.as_deref()),
                                    "manual": placement.is_some_and(|placement| placement.manual),
                                    "entered_at": placement.map(|placement| placement.entered_at.to_rfc3339()),
                                    "previous_column": placement
                                        .and_then(|placement| placement.previous.as_ref())
                                        .map(|previous| previous.column.to_string()),
                                    "task": task_value_with_blocking(db, &task.id, Some(&blocking)),
                                }))
                            })
                            .collect();
                        json!({
                            "id": column.column.id.to_string(),
                            "short_id": column.column.id.short(),
                            "name": column.column.name,
                            "kind": column.column.kind.slug(),
                            "wip_limit": column.column.wip_limit,
                            "wip_policy": match column.column.wip_policy {
                                flowlist_core::model::WipPolicy::Block => "block",
                                flowlist_core::model::WipPolicy::Warn => "warn",
                            },
                            "color": column.column.color,
                            "description": column.column.description,
                            "count": column.count,
                            "over_wip": column.over_wip,
                            "cards": cards,
                        })
                    })
                    .collect(),
            ),
        );
    }
    value
}

pub fn tag_path(db: &Db, id: &TagId) -> Option<String> {
    db.tags.get(id).map(|_| db.tag_path(id))
}

pub fn status_key(status: ProjectStatus) -> &'static str {
    match status {
        ProjectStatus::Active => "active",
        ProjectStatus::OnHold => "on_hold",
        ProjectStatus::Done => "done",
        ProjectStatus::Dropped => "dropped",
    }
}

pub fn tag_status_key(status: flowlist_core::model::TagStatus) -> &'static str {
    use flowlist_core::model::TagStatus;
    match status {
        TagStatus::Available => "available",
        TagStatus::Blocked => "blocked",
        TagStatus::OnHold => "on_hold",
        TagStatus::Dropped => "dropped",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flowlist_core::command::{Command, NewTask};
    use flowlist_core::model::{Actor, ExternalRef};
    use flowlist_core::paths::DataPaths;
    use flowlist_core::store::Store;

    #[test]
    fn task_json_keeps_personal_shape_and_includes_workspace_fields_only_when_set() {
        let dir = tempfile::tempdir().unwrap();
        let paths = DataPaths::new(dir.path().join("library"));
        let mut store = Store::open(paths).unwrap();
        let id = store
            .execute(Command::CreateTask(NewTask::new("Personal")))
            .unwrap()
            .created[0]
            .clone();
        let id = store.db().resolve_task(&id).unwrap();
        let personal = task_value(store.db(), &id);
        for key in ["assignee", "created_by", "updated_by", "external_ref"] {
            assert!(
                personal.get(key).is_none(),
                "{key} leaked into personal JSON"
            );
        }

        let actor = Actor::new("insightbooks", "42", "Reviewer");
        let mut shared = NewTask::new("Shared review");
        shared.assignee = Some(actor.clone());
        shared.created_by = Some(actor);
        shared.external_ref = Some(ExternalRef {
            provider: "insightbooks".into(),
            workspace_id: "ib-hub-1".into(),
            company_id: Some(1),
            entity_type: "approval".into(),
            entity_id: "123".into(),
            url: None,
            summary: None,
        });
        let shared_id = store.execute(Command::CreateTask(shared)).unwrap().created[0].clone();
        let shared_id = store.db().resolve_task(&shared_id).unwrap();
        let value = task_value(store.db(), &shared_id);
        assert_eq!(value["assignee"]["id"], "42");
        assert_eq!(value["created_by"]["provider"], "insightbooks");
        assert_eq!(value["external_ref"]["entity_id"], "123");
        assert_eq!(value["external_ref"]["company_id"], 1);
    }
}
