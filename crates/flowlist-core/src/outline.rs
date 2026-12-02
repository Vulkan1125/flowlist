//! Turn a pasted outline into a flat list of titles with their depth.
//!
//! The same rules cover a hand-written list and the tab-separated text
//! OmniOutliner puts on the clipboard:
//!
//! * a tab counts as four columns of indent, a space as one;
//! * a line deeper than the one before it is a child of it, a line at the
//!   same width is a sibling, and a shallower line pops back up;
//! * a blank line ends the current tree, so several outlines can be pasted
//!   at once;
//! * a leading bullet (`-`, `*`, `•`, `+`) or number (`1.`, `1)`) is
//!   decoration, not part of the title;
//! * text after a tab on the same line is another column and is ignored.

use crate::command::NewTask;
use crate::db::Position;
use crate::ids::TaskId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineItem {
    pub depth: usize,
    pub title: String,
}

/// Parse an indented outline. Empty text and text with no titles yield an
/// empty list.
pub fn parse_outline(text: &str) -> Vec<OutlineItem> {
    let mut items = Vec::new();
    // The indent widths that opened each depth, outermost first. A width
    // deeper than the last opens a level; equal stays; shallower pops.
    let mut widths: Vec<usize> = Vec::new();
    for line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let (width, rest) = split_indent(line);
        let content = strip_marker(rest.trim_end());
        if content.trim().is_empty() {
            widths.clear();
            continue;
        }
        let title = content.trim_start().split('\t').next().unwrap_or("").trim();
        if title.is_empty() {
            continue;
        }
        while widths.last().is_some_and(|open| *open > width) {
            widths.pop();
        }
        if widths.last().is_none_or(|open| *open < width) {
            widths.push(width);
        }
        items.push(OutlineItem {
            depth: widths.len().saturating_sub(1),
            title: title.to_string(),
        });
    }
    items
}

/// Build ready-to-create tasks, each child pointing at the task above it.
/// Every task gets its id up front so a batch command can link the tree.
pub fn new_tasks(text: &str) -> Vec<NewTask> {
    let mut tasks = Vec::new();
    // The task id that opened each depth, outermost first.
    let mut stack: Vec<TaskId> = Vec::new();
    for item in parse_outline(text) {
        let id = TaskId::new();
        let depth = item.depth.min(stack.len());
        let parent = depth
            .checked_sub(1)
            .and_then(|index| stack.get(index).cloned());
        let mut task = NewTask::new(item.title);
        task.id = Some(id.clone());
        task.parent = parent;
        task.position = Position::End;
        stack.truncate(depth);
        stack.push(id);
        tasks.push(task);
    }
    tasks
}

/// Leading whitespace as columns, and the rest of the line.
fn split_indent(line: &str) -> (usize, &str) {
    let mut width = 0;
    for (index, ch) in line.char_indices() {
        match ch {
            ' ' => width += 1,
            '\t' => width += 4,
            _ => return (width, &line[index..]),
        }
    }
    (width, "")
}

/// Drop one leading list marker, if there is one.
fn strip_marker(line: &str) -> &str {
    for prefix in ["- ", "* ", "• ", "+ ", "– ", "— "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return rest;
        }
    }
    // A marker with nothing after it is an empty row, not a title.
    if matches!(line, "-" | "*" | "•" | "+" | "–" | "—" | "." | ")") {
        return "";
    }
    let digits = line
        .char_indices()
        .take_while(|(_, ch)| ch.is_ascii_digit())
        .last()
        .map(|(index, _)| index + 1)
        .unwrap_or(0);
    if digits > 0 {
        let rest = &line[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return rest;
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{OutlineItem, new_tasks, parse_outline};

    fn item(depth: usize, title: &str) -> OutlineItem {
        OutlineItem {
            depth,
            title: title.to_string(),
        }
    }

    #[test]
    fn spaces_build_a_tree() {
        assert_eq!(
            parse_outline("Parent\n  Child\n    Grandchild\n  Sibling\nNext"),
            vec![
                item(0, "Parent"),
                item(1, "Child"),
                item(2, "Grandchild"),
                item(1, "Sibling"),
                item(0, "Next"),
            ]
        );
    }

    #[test]
    fn tabs_and_bullets_build_a_tree() {
        assert_eq!(
            parse_outline("- One\n\t- Two\n\t\t* Three\n+ Four"),
            vec![
                item(0, "One"),
                item(1, "Two"),
                item(2, "Three"),
                item(0, "Four"),
            ]
        );
    }

    #[test]
    fn numbered_lines_lose_their_numbers() {
        assert_eq!(
            parse_outline("1. First\n2) Second\n   1. Nested"),
            vec![item(0, "First"), item(0, "Second"), item(1, "Nested")]
        );
    }

    #[test]
    fn a_blank_line_starts_a_new_tree() {
        assert_eq!(
            parse_outline("A\n  A1\n\nB\n  B1"),
            vec![
                item(0, "A"),
                item(1, "A1"),
                item(0, "B"),
                item(1, "B1"),
            ]
        );
    }

    #[test]
    fn omnioutliner_columns_keep_the_first_column() {
        assert_eq!(
            parse_outline("Plan\tNote\tDue\n\tDetail\tTomorrow"),
            vec![item(0, "Plan"), item(1, "Detail")]
        );
    }

    #[test]
    fn an_indented_first_line_is_still_a_root() {
        assert_eq!(
            parse_outline("    First\n        Second"),
            vec![item(0, "First"), item(1, "Second")]
        );
    }

    #[test]
    fn tasks_link_their_parent_by_depth() {
        let tasks = new_tasks("Parent\n  Child\n    Grandchild\n  Sibling\nNext");
        assert_eq!(tasks.len(), 5);
        let ids: Vec<_> = tasks.iter().map(|task| task.id.clone().unwrap()).collect();
        assert_eq!(tasks[0].parent, None);
        assert_eq!(tasks[1].parent, Some(ids[0].clone()));
        assert_eq!(tasks[2].parent, Some(ids[1].clone()));
        assert_eq!(tasks[3].parent, Some(ids[0].clone()));
        assert_eq!(tasks[4].parent, None);
        assert!(tasks.iter().all(|task| task.position == crate::db::Position::End));
    }

    #[test]
    fn text_without_titles_is_empty() {
        assert!(parse_outline("").is_empty());
        assert!(parse_outline("   \n\t\n").is_empty());
        assert!(parse_outline("-\n- \n").is_empty());
    }
}
