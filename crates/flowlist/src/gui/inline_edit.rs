//! Small in-cell editors for the Columns layout: project picker, tag picker
//! and estimate field. They sit under the clicked cell and route every edit
//! through the shared command layer, so undo and validation work normally.

use gpui::{
    Bounds, ClipboardItem, Context, IntoElement, KeyDownEvent, MouseButton, Window, div,
    prelude::*, px, size,
};

use flowlist_core::command::{Command, TaskPatch, TaskPlacement};
use flowlist_core::db::Position;
use flowlist_core::ids::{ProjectId, TagId, TaskId};
use flowlist_core::model::TagStatus;
use flowlist_core::parse::parse_duration;
use flowlist_core::time::format_duration;

use super::icons::{self, Icon};
use super::widgets::{self, TipExt};
use super::{FlowlistApp, FocusArea, handle_buffer_key, text};

pub(super) enum InlineCellEdit {
    Project {
        task: TaskId,
        query: text::TextBuffer,
        cursor: usize,
    },
    Tags {
        task: TaskId,
        query: text::TextBuffer,
        cursor: usize,
    },
    Estimate {
        task: TaskId,
        text: text::TextBuffer,
        error: Option<String>,
    },
}

impl InlineCellEdit {
    pub(super) fn kind(&self) -> &'static str {
        match self {
            InlineCellEdit::Project { .. } => "project",
            InlineCellEdit::Tags { .. } => "tags",
            InlineCellEdit::Estimate { .. } => "estimate",
        }
    }

    pub(super) fn task(&self) -> &TaskId {
        match self {
            InlineCellEdit::Project { task, .. }
            | InlineCellEdit::Tags { task, .. }
            | InlineCellEdit::Estimate { task, .. } => task,
        }
    }

    pub(super) fn query(&self) -> &str {
        match self {
            InlineCellEdit::Project { query, .. } | InlineCellEdit::Tags { query, .. } => {
                query.text()
            }
            InlineCellEdit::Estimate { text, .. } => text.text(),
        }
    }

    pub(super) fn error(&self) -> Option<&str> {
        match self {
            InlineCellEdit::Estimate { error, .. } => error.as_deref(),
            _ => None,
        }
    }

    fn buffer_mut(&mut self) -> &mut text::TextBuffer {
        match self {
            InlineCellEdit::Project { query, .. } | InlineCellEdit::Tags { query, .. } => query,
            InlineCellEdit::Estimate { text, .. } => text,
        }
    }
}

fn apply_hit(buffer: &mut text::TextBuffer, hit: &widgets::TextHit) {
    if hit.extend {
        buffer.set_cursor(hit.index, true);
    } else if hit.click_count >= 3 {
        buffer.select_all();
    } else if hit.click_count == 2 {
        buffer.select_word_at(hit.index);
    } else {
        buffer.set_cursor(hit.index, false);
    }
}

impl FlowlistApp {
    pub(super) fn open_inline_project(
        &mut self,
        task: TaskId,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        if !self.store.db().tasks.contains_key(&task) {
            return;
        }
        self.select_only(task.clone());
        self.focus = FocusArea::Content;
        self.date_picker = None;
        self.inline_date_anchor.set(None);
        self.inline_cell_edit = Some(InlineCellEdit::Project {
            task,
            query: text::TextBuffer::empty(),
            cursor: 0,
        });
        self.inline_cell_anchor.set(Some(Bounds {
            origin: position,
            size: size(px(1.), px(1.)),
        }));
        self.inline_edit_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    pub(super) fn open_inline_tags(
        &mut self,
        task: TaskId,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        if !self.store.db().tasks.contains_key(&task) {
            return;
        }
        self.select_only(task.clone());
        self.focus = FocusArea::Content;
        self.date_picker = None;
        self.inline_date_anchor.set(None);
        self.inline_cell_edit = Some(InlineCellEdit::Tags {
            task,
            query: text::TextBuffer::empty(),
            cursor: 0,
        });
        self.inline_cell_anchor.set(Some(Bounds {
            origin: position,
            size: size(px(1.), px(1.)),
        }));
        self.inline_edit_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    pub(super) fn open_inline_estimate(
        &mut self,
        task: TaskId,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self
            .store
            .db()
            .tasks
            .get(&task)
            .map(|task| task.estimate_min)
        else {
            return;
        };
        self.select_only(task.clone());
        self.focus = FocusArea::Content;
        self.date_picker = None;
        self.inline_date_anchor.set(None);
        let mut text = text::TextBuffer::empty();
        if let Some(minutes) = current {
            text.set(format_duration(minutes));
        }
        text.select_all();
        self.inline_cell_edit = Some(InlineCellEdit::Estimate {
            task,
            text,
            error: None,
        });
        self.inline_cell_anchor.set(Some(Bounds {
            origin: position,
            size: size(px(1.), px(1.)),
        }));
        cx.notify();
    }

    pub(super) fn close_inline_edit(&mut self, cx: &mut Context<Self>) {
        self.inline_cell_anchor.set(None);
        if self.inline_cell_edit.take().is_some() {
            cx.notify();
        }
    }

    fn inline_project_matches(&self, query: &str) -> Vec<(Option<ProjectId>, String)> {
        let db = self.store.db();
        let mut entries: Vec<(Option<ProjectId>, String)> =
            vec![(None, "Inbox (no project)".to_string())];
        for project in db.projects.values() {
            if project.is_archived() {
                continue;
            }
            entries.push((Some(project.id.clone()), db.project_path(&project.id)));
        }
        entries.sort_by(|left, right| {
            let left_empty = left.0.is_none();
            let right_empty = right.0.is_none();
            (!left_empty, left.1.to_lowercase()).cmp(&(!right_empty, right.1.to_lowercase()))
        });
        let words: Vec<String> = query
            .split_whitespace()
            .map(|word| word.to_lowercase())
            .collect();
        if words.is_empty() {
            return entries;
        }
        entries
            .into_iter()
            .filter(|(_, label)| {
                let haystack = label.to_lowercase();
                words.iter().all(|word| haystack.contains(word))
            })
            .collect()
    }

    fn inline_tag_matches(&self, task: &TaskId, query: &str) -> Vec<(TagId, String, bool)> {
        let db = self.store.db();
        let current: Vec<TagId> = db
            .tasks
            .get(task)
            .map(|task| task.tags.iter().cloned().collect())
            .unwrap_or_default();
        let mut entries: Vec<(TagId, String, bool)> = db
            .tags
            .keys()
            .map(|id| {
                (
                    id.clone(),
                    db.tag_path(id),
                    current.iter().any(|tag| tag == id),
                )
            })
            .collect();
        let words: Vec<String> = query
            .split_whitespace()
            .map(|word| {
                word.trim_start_matches('#')
                    .trim_start_matches('-')
                    .to_lowercase()
            })
            .filter(|word| !word.is_empty())
            .collect();
        if !words.is_empty() {
            entries.retain(|(_, label, _)| {
                let haystack = label.to_lowercase();
                words.iter().all(|word| haystack.contains(word))
            });
        }
        entries.sort_by(|left, right| {
            (!left.2, left.1.to_lowercase()).cmp(&(!right.2, right.1.to_lowercase()))
        });
        entries
    }

    fn inline_match_count(&self) -> usize {
        match &self.inline_cell_edit {
            Some(InlineCellEdit::Project { query, .. }) => {
                self.inline_project_matches(query.text()).len()
            }
            Some(InlineCellEdit::Tags { task, query, .. }) => {
                self.inline_tag_matches(task, query.text()).len()
            }
            _ => 0,
        }
    }

    fn toggle_inline_tag(&mut self, tag: TagId, cx: &mut Context<Self>) {
        let Some(InlineCellEdit::Tags { task, .. }) = &self.inline_cell_edit else {
            return;
        };
        let task = task.clone();
        let has = self
            .store
            .db()
            .tasks
            .get(&task)
            .is_some_and(|item| item.tags.contains(&tag));
        let command = if has {
            Command::SetTaskTags {
                ids: vec![task],
                add: Vec::new(),
                remove: vec![tag],
            }
        } else {
            Command::SetTaskTags {
                ids: vec![task],
                add: vec![tag],
                remove: Vec::new(),
            }
        };
        self.execute(command);
        if let Some(InlineCellEdit::Tags { query, cursor, .. }) = &mut self.inline_cell_edit {
            query.clear();
            *cursor = 0;
        }
        self.inline_edit_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    fn submit_inline_tags(&mut self, cx: &mut Context<Self>) {
        let Some(InlineCellEdit::Tags {
            task,
            query,
            cursor,
        }) = &self.inline_cell_edit
        else {
            return;
        };
        let task = task.clone();
        let raw = query.text().trim().to_string();
        if raw.is_empty() {
            self.close_inline_edit(cx);
            return;
        }
        let matches = self.inline_tag_matches(&task, &raw);
        if let Some((tag, _, _)) = matches
            .get((*cursor).min(matches.len().saturating_sub(1)))
            .cloned()
        {
            self.toggle_inline_tag(tag, cx);
            return;
        }
        let name = raw.trim_start_matches('#').trim().to_string();
        if name.is_empty() {
            self.close_inline_edit(cx);
            return;
        }
        let tag = self.store.db().find_tag_path(&name).or_else(|| {
            self.execute(Command::CreateTag {
                name: name.clone(),
                parent: None,
                status: TagStatus::Available,
                location: None,
                position: Position::End,
            })
            .and_then(|outcome| outcome.created.first().cloned())
            .map(TagId::from_string)
        });
        if let Some(tag) = tag {
            self.execute(Command::SetTaskTags {
                ids: vec![task],
                add: vec![tag],
                remove: Vec::new(),
            });
            if let Some(InlineCellEdit::Tags { query, cursor, .. }) = &mut self.inline_cell_edit {
                query.clear();
                *cursor = 0;
            }
        }
        cx.notify();
    }

    fn submit_inline_project(&mut self, cx: &mut Context<Self>) {
        let Some(InlineCellEdit::Project {
            task,
            query,
            cursor,
        }) = &self.inline_cell_edit
        else {
            return;
        };
        let task = task.clone();
        let matches = self.inline_project_matches(query.text());
        let Some((project, _)) = matches.get(*cursor).cloned() else {
            self.close_inline_edit(cx);
            return;
        };
        self.close_inline_edit(cx);
        let placement = match project {
            Some(project) => TaskPlacement::Project {
                project,
                position: Position::End,
            },
            None => TaskPlacement::Inbox(Position::End),
        };
        self.move_tasks_checked(vec![task], placement, cx);
    }

    fn submit_inline_estimate(&mut self, cx: &mut Context<Self>) {
        let Some(InlineCellEdit::Estimate { task, text, error }) = &mut self.inline_cell_edit
        else {
            return;
        };
        let task = task.clone();
        let raw = text.text().trim().to_string();
        let parsed = if raw.is_empty() || raw.eq_ignore_ascii_case("none") || raw == "0" {
            Ok(None)
        } else {
            parse_duration(&raw).map(Some)
        };
        match parsed {
            Ok(estimate) => {
                *error = None;
                self.inline_cell_edit = None;
                self.inline_cell_anchor.set(None);
                self.execute(Command::UpdateTask {
                    id: task,
                    patch: TaskPatch {
                        estimate_min: Some(estimate),
                        ..Default::default()
                    },
                });
                cx.notify();
            }
            Err(message) => {
                *error = Some(message.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn inline_cell_buffer_mut(&mut self) -> Option<&mut text::TextBuffer> {
        self.inline_cell_edit.as_mut().map(|edit| edit.buffer_mut())
    }

    pub(super) fn inline_cell_text_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.inline_cell_edit {
            match edit {
                InlineCellEdit::Project { cursor, .. } | InlineCellEdit::Tags { cursor, .. } => {
                    *cursor = 0
                }
                InlineCellEdit::Estimate { error, .. } => *error = None,
            }
        }
        self.inline_edit_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    pub(super) fn handle_inline_cell_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let stroke = event.keystroke.clone();
        let mods = stroke.modifiers;
        if self.store.is_unlocked() {
            self.vault_active_at = Some(std::time::Instant::now());
        }
        match stroke.key.as_str() {
            "escape" => {
                self.close_inline_edit(cx);
                return;
            }
            "enter" | "return" => {
                match self.inline_cell_edit.as_ref() {
                    Some(InlineCellEdit::Project { .. }) => self.submit_inline_project(cx),
                    Some(InlineCellEdit::Tags { .. }) => self.submit_inline_tags(cx),
                    Some(InlineCellEdit::Estimate { .. }) => self.submit_inline_estimate(cx),
                    None => {}
                }
                return;
            }
            "up" | "down" => {
                let count = self.inline_match_count();
                let delta: isize = if stroke.key == "up" { -1 } else { 1 };
                let mut moved = false;
                match &mut self.inline_cell_edit {
                    Some(InlineCellEdit::Project { cursor, .. })
                    | Some(InlineCellEdit::Tags { cursor, .. }) => {
                        if count > 0 {
                            let next = if delta < 0 {
                                cursor.saturating_sub(1)
                            } else {
                                (*cursor + 1).min(count - 1)
                            };
                            if next != *cursor {
                                *cursor = next;
                                moved = true;
                            }
                        }
                    }
                    _ => {}
                }
                if moved {
                    let cursor = match &self.inline_cell_edit {
                        Some(InlineCellEdit::Project { cursor, .. })
                        | Some(InlineCellEdit::Tags { cursor, .. }) => *cursor,
                        _ => 0,
                    };
                    self.inline_edit_scroll.scroll_to_item(cursor);
                    cx.notify();
                }
                return;
            }
            _ => {}
        }
        let paste = if super::command_modifier(&mods) && stroke.key == "v" {
            cx.read_from_clipboard().and_then(|item| item.text())
        } else {
            None
        };
        if super::command_modifier(&mods) && stroke.key == "a" {
            if let Some(edit) = &mut self.inline_cell_edit {
                edit.buffer_mut().select_all();
            }
            cx.notify();
            return;
        }
        if super::command_modifier(&mods) && (stroke.key == "c" || stroke.key == "x") {
            if let Some(edit) = &mut self.inline_cell_edit {
                let buffer = edit.buffer_mut();
                let selected = buffer.selected_text();
                cx.write_to_clipboard(ClipboardItem::new_string(selected));
                if stroke.key == "x" {
                    buffer.delete_selection();
                }
            }
            cx.notify();
            return;
        }
        if let Some(edit) = &mut self.inline_cell_edit {
            let changed = matches!(
                handle_buffer_key(edit.buffer_mut(), &stroke, paste.as_deref()),
                super::BufferKey::Changed
            );
            if changed {
                match edit {
                    InlineCellEdit::Project { cursor, .. }
                    | InlineCellEdit::Tags { cursor, .. } => *cursor = 0,
                    InlineCellEdit::Estimate { error, .. } => *error = None,
                }
                self.inline_edit_scroll
                    .set_offset(gpui::point(px(0.), px(0.)));
                cx.notify();
            }
        }
    }

    pub(super) fn render_inline_cell_editor(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let edit = self.inline_cell_edit.as_ref()?;
        let anchor = self.inline_cell_anchor.get()?;
        let theme = self.theme;
        let viewport = self.window_size.unwrap_or((1254.0, 1404.0));
        match edit {
            InlineCellEdit::Project {
                task,
                query,
                cursor,
            } => {
                let task = task.clone();
                let current_project = self.store.db().effective_project(&task).or_else(|| {
                    self.store
                        .db()
                        .tasks
                        .get(&task)
                        .and_then(|task| task.project.clone())
                });
                let entries = self.inline_project_matches(query.text());
                let cursor = (*cursor).min(entries.len().saturating_sub(1));
                let height = (entries.len() as f32 * 30.0 + 96.0).min(360.0);
                let (x, y) = super::inline_date_picker_position(anchor, viewport, 320.0, height);
                let mut list = div()
                    .id("inline-project-list")
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .max_h(px((height - 86.0).max(80.0)))
                    .overflow_y_scroll()
                    .track_scroll(&self.inline_edit_scroll)
                    .p_1();
                if entries.is_empty() {
                    list = list.child(
                        div()
                            .px_2()
                            .py_3()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("No matching project"),
                    );
                }
                for (index, (project, label)) in entries.iter().enumerate() {
                    let selected = index == cursor;
                    let active = *project == current_project;
                    let pick = project.clone();
                    let click_task = task.clone();
                    list = list.child(
                        div()
                            .id(super::sid(format!("inline-project-{index}")))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(if selected {
                                theme.selection
                            } else {
                                theme.clear
                            })
                            .text_sm()
                            .text_color(if selected { theme.accent } else { theme.text })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(icons::icon(
                                        if pick.is_some() {
                                            Icon::Project
                                        } else {
                                            Icon::Inbox
                                        },
                                        13.0,
                                        if selected {
                                            theme.accent
                                        } else {
                                            theme.text_faint
                                        },
                                    ))
                                    .child(div().min_w_0().truncate().child(label.clone())),
                            )
                            .when(active, |this| {
                                this.child(icons::icon(Icon::Check, 12.0, theme.accent))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.close_inline_edit(cx);
                                let placement = match &pick {
                                    Some(project) => TaskPlacement::Project {
                                        project: project.clone(),
                                        position: Position::End,
                                    },
                                    None => TaskPlacement::Inbox(Position::End),
                                };
                                this.move_tasks_checked(vec![click_task.clone()], placement, cx);
                            })),
                    );
                }
                let panel = div()
                    .flex()
                    .flex_col()
                    .w(px(320.))
                    .max_h(px(height))
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.raised)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.stop_propagation()),
                    )
                    .child(
                        div()
                            .px_2()
                            .pt_2()
                            .pb_1()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Project"),
                    )
                    .child(div().px_2().pb_1().child(widgets::text_field_with_cursor(
                        theme,
                        query,
                        "Find a project…",
                        true,
                        cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                            if let Some(InlineCellEdit::Project { query, cursor, .. }) =
                                &mut this.inline_cell_edit
                            {
                                apply_hit(query, hit);
                                *cursor = 0;
                            }
                            cx.notify();
                        }),
                    )))
                    .child(list)
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .border_t_1()
                            .border_color(theme.border_soft)
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("↑↓ choose · ↵ move · esc close"),
                    );
                Some(self.inline_editor_layer(x, y, panel.into_any_element(), cx))
            }
            InlineCellEdit::Tags {
                task,
                query,
                cursor,
            } => {
                let task = task.clone();
                let entries = self.inline_tag_matches(&task, query.text());
                let cursor = (*cursor).min(entries.len().saturating_sub(1));
                let height = (entries.len() as f32 * 30.0 + 106.0).clamp(150.0, 360.0);
                let (x, y) = super::inline_date_picker_position(anchor, viewport, 300.0, height);
                let mut list = div()
                    .id("inline-tags-list")
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .max_h(px((height - 100.0).max(70.0)))
                    .overflow_y_scroll()
                    .track_scroll(&self.inline_edit_scroll)
                    .p_1();
                if entries.is_empty() {
                    let create = query.text().trim().trim_start_matches('#');
                    list = list.child(
                        div()
                            .px_2()
                            .py_2()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child(if create.is_empty() {
                                "No tags yet".to_string()
                            } else {
                                format!("↵ Create and add #{create}")
                            }),
                    );
                }
                for (index, (tag_id, label, has)) in entries.iter().enumerate() {
                    let selected = index == cursor;
                    let tag = tag_id.clone();
                    let label = label.clone();
                    let has = *has;
                    list = list.child(
                        div()
                            .id(super::sid(format!("inline-tag-{index}")))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(if selected {
                                theme.selection
                            } else {
                                theme.clear
                            })
                            .text_sm()
                            .text_color(if selected { theme.accent } else { theme.text })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(icons::icon(Icon::Tag, 13.0, theme.text_faint))
                                    .child(div().min_w_0().truncate().child(label)),
                            )
                            .when(has, |this| {
                                this.child(icons::icon(Icon::Check, 12.0, theme.accent))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_inline_tag(tag.clone(), cx);
                            })),
                    );
                }
                let panel = div()
                    .flex()
                    .flex_col()
                    .w(px(300.))
                    .max_h(px(height))
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.raised)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.stop_propagation()),
                    )
                    .child(
                        div()
                            .px_2()
                            .pt_2()
                            .pb_1()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Tags"),
                    )
                    .child(div().px_2().pb_1().child(widgets::text_field_with_cursor(
                        theme,
                        query,
                        "Find or add a tag…",
                        true,
                        cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                            if let Some(InlineCellEdit::Tags { query, cursor, .. }) =
                                &mut this.inline_cell_edit
                            {
                                apply_hit(query, hit);
                                *cursor = 0;
                            }
                            cx.notify();
                        }),
                    )))
                    .child(list)
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .border_t_1()
                            .border_color(theme.border_soft)
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("↑↓ choose · ↵ toggle · esc close"),
                    );
                Some(self.inline_editor_layer(x, y, panel.into_any_element(), cx))
            }
            InlineCellEdit::Estimate { text, error, .. } => {
                let (x, y) = super::inline_date_picker_position(anchor, viewport, 240.0, 128.0);
                let panel = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w(px(240.))
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.raised)
                    .shadow_lg()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.stop_propagation()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Estimate"),
                    )
                    .child(widgets::text_field_with_cursor(
                        theme,
                        text,
                        "e.g. 30m or 1h 30m",
                        true,
                        cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                            if let Some(InlineCellEdit::Estimate { text, error, .. }) =
                                &mut this.inline_cell_edit
                            {
                                apply_hit(text, hit);
                                *error = None;
                            }
                            cx.notify();
                        }),
                    ))
                    .when_some(error.as_ref(), |this, error| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(theme.danger)
                                .child(error.clone()),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("↵ save · esc cancel · empty clears"),
                    );
                Some(self.inline_editor_layer(x, y, panel.into_any_element(), cx))
            }
        }
    }

    fn inline_editor_layer(
        &self,
        x: f32,
        y: f32,
        panel: gpui::AnyElement,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .id("inline-cell-layer")
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .child(
                div()
                    .id("inline-cell-scrim")
                    .absolute()
                    .left_0()
                    .top_0()
                    .size_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.close_inline_edit(cx)),
                    ),
            )
            .child(
                div()
                    .id("inline-cell-panel")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .child(panel),
            )
            .into_any_element()
    }
}
