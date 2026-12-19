//! Computed urgency, inspired by Taskwarrior's polynomial score.
//!
//! Every term is a small, documented weight stored in library settings, so
//! `next`, `ready`, sorting and filters agree across the GUI, CLI and MCP.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::model::Task;
use crate::query::{availability, perspective};
use crate::time::local_date;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UrgencyWeights {
    pub due: f64,
    pub priority_high: f64,
    pub priority_medium: f64,
    pub priority_low: f64,
    pub flagged: f64,
    pub blocking: f64,
    pub blocked: f64,
    pub waiting: f64,
    pub active: f64,
    pub age: f64,
    pub age_max_days: f64,
    pub tags: f64,
    pub project: f64,
    pub annotations: f64,
    pub next: f64,
}

impl Default for UrgencyWeights {
    fn default() -> Self {
        Self {
            due: 12.0,
            priority_high: 6.0,
            priority_medium: 3.9,
            priority_low: 1.8,
            flagged: 2.0,
            blocking: 8.0,
            blocked: -5.0,
            waiting: -3.0,
            active: 4.0,
            age: 2.0,
            age_max_days: 365.0,
            tags: 1.0,
            project: 1.0,
            annotations: 1.0,
            next: 15.0,
        }
    }
}

impl UrgencyWeights {
    /// Set one weight by its CLI/settings key, returning false for an unknown key.
    pub fn set_key(&mut self, key: &str, value: f64) -> bool {
        match key.trim().to_ascii_lowercase().as_str() {
            "due" => self.due = value,
            "priority_high" | "high" => self.priority_high = value,
            "priority_medium" | "medium" => self.priority_medium = value,
            "priority_low" | "low" => self.priority_low = value,
            "flagged" | "flag" => self.flagged = value,
            "blocking" => self.blocking = value,
            "blocked" => self.blocked = value,
            "waiting" | "deferred" => self.waiting = value,
            "active" | "started" => self.active = value,
            "age" => self.age = value,
            "age_max_days" => self.age_max_days = value.max(1.0),
            "tags" => self.tags = value,
            "project" => self.project = value,
            "annotations" => self.annotations = value,
            "next" => self.next = value,
            _ => return false,
        }
        true
    }

    pub fn keys(&self) -> [(&'static str, f64); 15] {
        [
            ("urgency.due", self.due),
            ("urgency.priority_high", self.priority_high),
            ("urgency.priority_medium", self.priority_medium),
            ("urgency.priority_low", self.priority_low),
            ("urgency.flagged", self.flagged),
            ("urgency.blocking", self.blocking),
            ("urgency.blocked", self.blocked),
            ("urgency.waiting", self.waiting),
            ("urgency.active", self.active),
            ("urgency.age", self.age),
            ("urgency.age_max_days", self.age_max_days),
            ("urgency.tags", self.tags),
            ("urgency.project", self.project),
            ("urgency.annotations", self.annotations),
            ("urgency.next", self.next),
        ]
    }
}

/// The count multiplier Taskwarrior uses for tags and annotations.
fn count_factor(count: usize) -> f64 {
    match count {
        0 => 0.0,
        1 => 0.8,
        2 => 0.9,
        _ => 1.0,
    }
}

/// Computed urgency for one task. Higher means more pressing.
pub fn score(db: &Db, task: &Task, at: DateTime<Utc>) -> f64 {
    let w = &db.settings.urgency;
    let mut score = 0.0;

    if let Some(priority) = task.priority {
        score += match priority {
            crate::model::Priority::High => w.priority_high,
            crate::model::Priority::Medium => w.priority_medium,
            crate::model::Priority::Low => w.priority_low,
        };
    }
    if task.flagged {
        score += w.flagged;
    }
    if task.started_at.is_some() && !task.completed && !task.is_trashed() {
        score += w.active;
    }

    if let Some(due) = db.effective_due(&task.id) {
        let today = local_date(at);
        let days = (due.local_date() - today).num_days();
        if days < 0 {
            let overdue = (-days) as f64;
            score += w.due * (1.0 + (overdue.min(30.0) / 10.0));
        } else if days == 0 {
            score += w.due;
        } else if days <= 7 {
            score += w.due * (1.0 - days as f64 / 7.0);
        }
    }

    let open = !task.completed && !task.is_trashed();
    if open {
        if !availability::blocking_tasks(db, &task.id).is_empty() {
            score += w.blocking;
        }
        if !availability::dependency_blockers(db, &task.id).is_empty() {
            score += w.blocked;
        }
        if db
            .effective_defer(&task.id)
            .is_some_and(|defer| defer.instant() > at)
        {
            score += w.waiting;
        }
    }

    let age_days = (at - task.created_at).num_days().max(0) as f64;
    let age_max = w.age_max_days.max(1.0);
    score += w.age * (age_days.min(age_max) / age_max);

    let tags = perspective::effective_tags(db, task);
    score += w.tags * count_factor(tags.len()) * if tags.is_empty() { 0.0 } else { 1.0 };
    if tags.iter().any(|id| {
        db.tag_path(id)
            .split('/')
            .next_back()
            .is_some_and(|part| part.eq_ignore_ascii_case("next"))
    }) {
        score += w.next;
    }

    if db.effective_project(&task.id).is_some() {
        score += w.project;
    }
    score += w.annotations
        * count_factor(task.annotations.len())
        * if task.annotations.is_empty() {
            0.0
        } else {
            1.0
        };

    score
}

/// Round for display and JSON so clients do not disagree on long decimals.
pub fn rounded(score: f64) -> f64 {
    (score * 10_000.0).round() / 10_000.0
}
