//! Taskwarrior-style filter expressions for the CLI.
//!
//! Examples:
//! `project:Home +TODAY`, `+work or +next`, `due.before:tomorrow -BLOCKED`,
//! `title.contains:launch`, `/invoice/i`, `estimate.above:30m`,
//! `urgency.above:10`, `status:pending -tag:waiting`.
//!
//! The parser reads the database only to resolve project and tag paths to
//! ids. It produces the same `FilterNode` tree saved perspectives use, so the
//! query engine has one matching implementation.

use chrono::{DateTime, Duration, Utc};
use regex::Regex;

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::{
    Condition, DateField, DateRangeFilter, DueWindow, FilterNode, Priority, TaskStatus, TextMode,
    TextScope, UdaCompare, UdaType, VirtualTag,
};
use crate::parse::{parse_duration, parse_stamp};

pub fn parse_filter(input: &str, db: &Db, at: DateTime<Utc>) -> Result<FilterNode> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Ok(FilterNode::All(Vec::new()));
    }
    let mut parser = Parser {
        tokens,
        position: 0,
        db,
        at,
    };
    let node = parser.parse_expression()?;
    if parser.position < parser.tokens.len() {
        return Err(invalid(format!(
            "unexpected token “{}”",
            parser.tokens[parser.position]
        )));
    }
    Ok(node)
}

fn invalid(message: impl Into<String>) -> Error {
    Error::invalid(format!("filter: {}", message.into()))
}

/// Render a saved filter back into the Taskwarrior-style expression the
/// parser accepts. Returns `None` for rule trees that use editor-only
/// conditions the CLI filter language cannot express; callers fall back to
/// JSON in that case.
pub fn format_filter(db: &Db, filter: &FilterNode) -> Option<String> {
    match filter {
        FilterNode::All(nodes) => {
            let mut parts = Vec::with_capacity(nodes.len());
            for node in nodes {
                let text = format_filter(db, node)?;
                if !text.is_empty() {
                    parts.push(text);
                }
            }
            Some(parts.join(" "))
        }
        FilterNode::Any(nodes) => {
            let parts: Vec<String> = nodes
                .iter()
                .map(|node| format_filter(db, node))
                .collect::<Option<Vec<_>>>()?;
            if parts.is_empty() {
                return None;
            }
            if parts.len() == 1 {
                return parts.into_iter().next();
            }
            Some(
                parts
                    .into_iter()
                    .map(|part| parenthesize(&part))
                    .collect::<Vec<_>>()
                    .join(" or "),
            )
        }
        FilterNode::Not(node) => {
            let inner = format_filter(db, node)?;
            Some(format!("not {}", parenthesize(&inner)))
        }
        FilterNode::Condition(condition) => match condition {
            Condition::Project { id } => {
                let name = db.project_path(id);
                Some(format!("project:{}", quote_filter_value(&name)))
            }
            Condition::InInbox => Some("project:".to_string()),
            Condition::Tag {
                id,
                include_children,
            } if *include_children => {
                let tag = db.tags.get(id)?;
                Some(format!("+{}", quote_filter_value(&db.tag_path(&tag.id))))
            }
            Condition::Flagged { value } => {
                Some(format!("flagged:{}", if *value { "true" } else { "false" }))
            }
            Condition::Priority { value } => Some(format!("priority:{}", value.slug())),
            Condition::VirtualTag { tag } => Some(format!("+{}", tag.label())),
            Condition::Text { value } => Some(quote_filter_value(value)),
            Condition::Status { value } => match value {
                TaskStatus::Available => Some("status:available".to_string()),
                TaskStatus::Blocked => Some("status:blocked".to_string()),
                TaskStatus::Completed => Some("status:completed".to_string()),
                TaskStatus::Deferred => Some("status:deferred".to_string()),
                TaskStatus::Any => None,
            },
            Condition::Started { value } => {
                Some(format!("started:{}", if *value { "true" } else { "false" }))
            }
            _ => None,
        },
        FilterNode::None(_) | FilterNode::Comment(_) | FilterNode::Disabled(_) => None,
    }
}

fn parenthesize(part: &str) -> String {
    if part.contains(' ') || part.contains(" or ") {
        format!("({part})")
    } else {
        part.to_string()
    }
}

fn quote_filter_value(value: &str) -> String {
    if value.is_empty()
        || value
            .chars()
            .any(|ch| ch.is_whitespace() || matches!(ch, '(' | ')' | '"' | '\''))
    {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

fn tokenize(input: &str) -> Result<Vec<String>> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if ch == '(' || ch == ')' {
            tokens.push(ch.to_string());
            index += 1;
            continue;
        }
        let mut token = String::new();
        while index < chars.len() {
            let ch = chars[index];
            if ch.is_whitespace() || ch == '(' || ch == ')' {
                break;
            }
            if ch == '\'' || ch == '"' {
                let quote = ch;
                index += 1;
                let mut closed = false;
                while index < chars.len() {
                    let inner = chars[index];
                    if inner == '\\' && index + 1 < chars.len() {
                        token.push(chars[index + 1]);
                        index += 2;
                        continue;
                    }
                    if inner == quote {
                        index += 1;
                        closed = true;
                        break;
                    }
                    token.push(inner);
                    index += 1;
                }
                if !closed {
                    return Err(invalid("unterminated quote"));
                }
                continue;
            }
            token.push(ch);
            index += 1;
        }
        tokens.push(token);
    }
    Ok(tokens)
}

struct Parser<'a> {
    tokens: Vec<String>,
    position: usize,
    db: &'a Db,
    at: DateTime<Utc>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.position).map(String::as_str)
    }

    fn next(&mut self) -> Option<String> {
        let token = self.tokens.get(self.position).cloned();
        if token.is_some() {
            self.position += 1;
        }
        token
    }

    fn parse_expression(&mut self) -> Result<FilterNode> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<FilterNode> {
        let mut left = self.parse_and()?;
        while let Some(token) = self.peek() {
            match token.to_ascii_lowercase().as_str() {
                "or" => {
                    self.next();
                    let right = self.parse_and()?;
                    left = FilterNode::Any(vec![left, right]);
                }
                "xor" => {
                    self.next();
                    let right = self.parse_and()?;
                    let not_left = FilterNode::Not(Box::new(left.clone()));
                    let not_right = FilterNode::Not(Box::new(right.clone()));
                    left = FilterNode::Any(vec![
                        FilterNode::All(vec![left, not_right]),
                        FilterNode::All(vec![not_left, right]),
                    ]);
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<FilterNode> {
        let mut nodes = Vec::new();
        while let Some(token) = self.peek() {
            let lower = token.to_ascii_lowercase();
            if token == ")" || lower == "or" || lower == "xor" {
                break;
            }
            if lower == "and" {
                self.next();
                continue;
            }
            nodes.push(self.parse_unary()?);
        }
        if nodes.is_empty() {
            return Err(invalid("expected a filter term"));
        }
        Ok(match nodes.len() {
            1 => nodes.remove(0),
            _ => FilterNode::All(nodes),
        })
    }

    fn parse_unary(&mut self) -> Result<FilterNode> {
        let token = self
            .next()
            .ok_or_else(|| invalid("expected a filter term"))?;
        if token == "(" {
            let node = self.parse_expression()?;
            match self.next().as_deref() {
                Some(")") => return Ok(node),
                _ => return Err(invalid("missing closing parenthesis")),
            }
        }
        if token.eq_ignore_ascii_case("not") || token == "!" {
            return Ok(FilterNode::Not(Box::new(self.parse_unary()?)));
        }
        if token == ")" {
            return Err(invalid("unexpected closing parenthesis"));
        }
        self.term(&token)
    }

    fn term(&self, token: &str) -> Result<FilterNode> {
        if (token.starts_with('+') || token.starts_with('-')) && token.len() > 1 {
            let add = token.starts_with('+');
            let name = &token[1..];
            let node = self.tag_term(name)?;
            return Ok(if add {
                node
            } else {
                FilterNode::Not(Box::new(node))
            });
        }
        if let Some((left, right)) = token.split_once(':') {
            return self.field_term(left, right);
        }
        if token.starts_with('/') && token.len() >= 2 {
            return self.regex_term(token);
        }
        Ok(FilterNode::Condition(Condition::Text {
            value: token.to_lowercase(),
        }))
    }

    fn tag_term(&self, name: &str) -> Result<FilterNode> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(invalid("empty tag"));
        }
        let upper = trimmed.to_ascii_uppercase();
        if trimmed == upper
            && trimmed
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
            && let Some(tag) = VirtualTag::from_name(&upper)
        {
            return Ok(FilterNode::Condition(Condition::VirtualTag { tag }));
        }
        if let Some(id) = self.db.find_tag_path(trimmed) {
            return Ok(FilterNode::Condition(Condition::Tag {
                id,
                include_children: true,
            }));
        }
        // Not finding a tag is not an error: the filter simply matches nothing
        // (and `-missing` matches everything).
        Ok(FilterNode::Any(Vec::new()))
    }

    fn regex_term(&self, token: &str) -> Result<FilterNode> {
        let (pattern, case_sensitive) = parse_regex_literal(token)?;
        if let Err(error) = Regex::new(&if case_sensitive {
            pattern.clone()
        } else {
            format!("(?i){pattern}")
        }) {
            return Err(invalid(format!("invalid regular expression: {error}")));
        }
        Ok(FilterNode::Condition(Condition::TextMatch {
            scope: TextScope::Any,
            mode: TextMode::Regex,
            value: pattern,
            case_sensitive,
        }))
    }

    fn field_term(&self, left: &str, value: &str) -> Result<FilterNode> {
        let (field, modifier_name) = if left.to_ascii_lowercase().starts_with("uda.") {
            (left, None)
        } else {
            match left.split_once('.') {
                Some((field, modifier)) => (field, Some(modifier)),
                None => (left, None),
            }
        };
        let field = field.trim().to_ascii_lowercase();
        let modifier = Modifier::parse(modifier_name, value)?;
        if let Some(name) = field.strip_prefix("uda.") {
            return self.uda_term(name, modifier, value);
        }
        if self.db.settings.udas.contains_key(&field) {
            return self.uda_term(&field, modifier, value);
        }
        match field.as_str() {
            "project" | "proj" => self.project_term(modifier, value),
            "tag" | "tags" => self.tag_field_term(modifier, value),
            "priority" | "pri" => self.priority_term(modifier, value),
            "status" => self.status_term(modifier, value),
            "description" | "title" | "summary" => {
                self.text_term(TextScope::Title, modifier, value)
            }
            "notes" | "note" => self.text_term(TextScope::Notes, modifier, value),
            "annotation" | "annotations" => self.text_term(TextScope::Annotation, modifier, value),
            "due" => self.date_term(DateKind::Due, modifier, value),
            "defer" | "wait" | "deferred" => self.date_term(DateKind::Defer, modifier, value),
            "planned" | "plan" => self.date_term(DateKind::Planned, modifier, value),
            "latest_start" | "latest-start" | "lateststart" => {
                self.date_field_term(DateField::LatestStart, modifier, value)
            }
            "created" | "entry" | "added" => {
                self.date_field_term(DateField::Added, modifier, value)
            }
            "modified" | "changed" => self.date_field_term(DateField::Changed, modifier, value),
            "completed" => self.date_field_term(DateField::Completed, modifier, value),
            "dropped" => self.date_field_term(DateField::Dropped, modifier, value),
            "estimate" | "est" => self.estimate_term(modifier, value),
            "flagged" | "flag" => self.bool_term::<FlaggedCondition>(modifier, value),
            "repeat" | "recur" | "recurring" => self.bool_term::<RepeatCondition>(modifier, value),
            "fullscreen" | "fullscreen_reminder" => {
                self.bool_term::<FullscreenCondition>(modifier, value)
            }
            "started" | "active" | "start" => self.bool_term::<StartedCondition>(modifier, value),
            "annotated" | "has_annotation" | "has_annotations" => {
                self.bool_term::<AnnotatedCondition>(modifier, value)
            }
            "urg" | "urgency" => self.urgency_term(modifier, value),
            "depends" | "has_depends" => self.bool_term::<HasDependsCondition>(modifier, value),
            "blocked" => self.bool_term::<BlockedCondition>(modifier, value),
            "blocking" => self.bool_term::<BlockingCondition>(modifier, value),
            "ready" => self.bool_term::<ReadyCondition>(modifier, value),
            _ => Err(invalid(format!("unknown field “{field}”"))),
        }
    }

    fn uda_term(&self, name: &str, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() {
            return Err(invalid("missing UDA name"));
        }
        match modifier {
            Modifier::None => {
                return Ok(FilterNode::Condition(Condition::HasUda {
                    name,
                    value: false,
                }));
            }
            Modifier::Any => {
                return Ok(FilterNode::Condition(Condition::HasUda {
                    name,
                    value: true,
                }));
            }
            _ => {}
        }
        let kind = self
            .db
            .settings
            .udas
            .get(&name)
            .map(|definition| definition.kind)
            .unwrap_or(UdaType::String);
        let text_kind = matches!(kind, UdaType::String | UdaType::Uuid);
        let mode = match modifier {
            Modifier::Default | Modifier::Eq => UdaCompare::Eq,
            Modifier::Isnt => UdaCompare::Eq,
            Modifier::Contains | Modifier::NotContains => UdaCompare::Contains,
            Modifier::StartsWith => UdaCompare::StartsWith,
            Modifier::EndsWith => UdaCompare::EndsWith,
            Modifier::Word | Modifier::NotWord => UdaCompare::Word,
            Modifier::Before => UdaCompare::Before,
            Modifier::Lt => UdaCompare::Before,
            Modifier::After | Modifier::Gt => UdaCompare::After,
            Modifier::Gte => UdaCompare::Gte,
            Modifier::By => {
                if text_kind {
                    UdaCompare::Eq
                } else {
                    UdaCompare::By
                }
            }
            Modifier::Lte => {
                if text_kind {
                    UdaCompare::Eq
                } else {
                    UdaCompare::Lte
                }
            }
            Modifier::Regex => {
                return Err(invalid("regular expressions are not supported on UDAs"));
            }
            Modifier::None | Modifier::Any => unreachable!(),
        };
        if matches!(
            modifier,
            Modifier::Contains | Modifier::StartsWith | Modifier::EndsWith | Modifier::Word
        ) && !text_kind
        {
            return Err(invalid("text modifiers only apply to string or UUID UDAs"));
        }
        if matches!(
            modifier,
            Modifier::Before
                | Modifier::After
                | Modifier::By
                | Modifier::Gte
                | Modifier::Lt
                | Modifier::Gt
                | Modifier::Lte
        ) && text_kind
        {
            return Err(invalid(
                "range modifiers need a numeric, duration or date UDA",
            ));
        }
        let node = FilterNode::Condition(Condition::UdaMatch {
            name,
            value: unquote(value),
            mode,
        });
        Ok(negate_if(modifier, node))
    }

    fn project_term(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let value = unquote(value).trim().to_string();
        match modifier {
            Modifier::None => return Ok(FilterNode::Condition(Condition::InInbox)),
            Modifier::Any => {
                return Ok(FilterNode::Not(Box::new(FilterNode::Condition(
                    Condition::InInbox,
                ))));
            }
            _ => {}
        }
        let needle = value.to_lowercase();
        let match_modifier = match modifier {
            Modifier::Isnt => Modifier::Eq,
            Modifier::NotContains => Modifier::Contains,
            Modifier::NotWord => Modifier::Word,
            other => other,
        };
        let matching: Vec<FilterNode> = self
            .db
            .projects
            .values()
            .filter(|project| {
                let path = self.db.project_path(&project.id).to_lowercase();
                let path_slash = path.replace(" / ", "/");
                let name = project.name.to_lowercase();
                let hay = [name.as_str(), path.as_str(), path_slash.as_str()];
                match match_modifier {
                    Modifier::Default | Modifier::Eq | Modifier::By => {
                        hay.iter().any(|candidate| *candidate == needle)
                            || project.id.matches_spec(&value)
                    }
                    Modifier::Contains | Modifier::NotContains => {
                        hay.iter().any(|candidate| candidate.contains(&needle))
                    }
                    Modifier::StartsWith => {
                        hay.iter().any(|candidate| candidate.starts_with(&needle))
                    }
                    Modifier::EndsWith => hay.iter().any(|candidate| candidate.ends_with(&needle)),
                    Modifier::Word => hay.iter().any(|candidate| {
                        candidate
                            .split(|ch: char| !ch.is_alphanumeric())
                            .any(|word| word == needle)
                    }),
                    Modifier::Before => hay.iter().any(|candidate| *candidate < needle.as_str()),
                    Modifier::After | Modifier::Gt | Modifier::Gte => {
                        hay.iter().any(|candidate| *candidate > needle.as_str())
                    }
                    Modifier::Lt => hay.iter().any(|candidate| *candidate < needle.as_str()),
                    Modifier::Lte => hay.iter().any(|candidate| *candidate <= needle.as_str()),
                    _ => false,
                }
            })
            .map(|project| {
                FilterNode::Condition(Condition::Project {
                    id: project.id.clone(),
                })
            })
            .collect();
        let node = FilterNode::Any(matching);
        Ok(negate_if(modifier, node))
    }

    fn tag_field_term(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let value = unquote(value).trim().to_string();
        match modifier {
            Modifier::None => {
                return Ok(FilterNode::Condition(Condition::IsUntagged { value: true }));
            }
            Modifier::Any => {
                return Ok(FilterNode::Not(Box::new(FilterNode::Condition(
                    Condition::IsUntagged { value: true },
                ))));
            }
            _ => {}
        }
        let needle = value.to_lowercase();
        let match_modifier = match modifier {
            Modifier::Isnt => Modifier::Eq,
            Modifier::NotContains => Modifier::Contains,
            Modifier::NotWord => Modifier::Word,
            other => other,
        };
        let matching: Vec<FilterNode> = self
            .db
            .tags
            .values()
            .filter(|tag| {
                let path = self.db.tag_path(&tag.id).to_lowercase();
                let name = tag.name.to_lowercase();
                match match_modifier {
                    Modifier::Default | Modifier::Eq | Modifier::By => {
                        path == needle || name == needle || tag.id.matches_spec(&value)
                    }
                    Modifier::Contains | Modifier::NotContains => {
                        path.contains(&needle) || name.contains(&needle)
                    }
                    Modifier::StartsWith => path.starts_with(&needle),
                    Modifier::EndsWith => path.ends_with(&needle),
                    Modifier::Word => path
                        .split(|ch: char| !ch.is_alphanumeric())
                        .any(|word| word == needle),
                    Modifier::Before => path < needle,
                    Modifier::After | Modifier::Gt | Modifier::Gte => path > needle,
                    Modifier::Lt => path < needle,
                    Modifier::Lte => path <= needle,
                    _ => false,
                }
            })
            .map(|tag| {
                FilterNode::Condition(Condition::Tag {
                    id: tag.id.clone(),
                    include_children: true,
                })
            })
            .collect();
        // Any token named like an uppercase virtual tag is handled by +TAG;
        // `tag:...` only ever looks at real tags.
        let node = FilterNode::Any(matching);
        Ok(negate_if(modifier, node))
    }

    fn priority_term(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let all = || {
            FilterNode::Any(vec![
                FilterNode::Condition(Condition::Priority {
                    value: Priority::High,
                }),
                FilterNode::Condition(Condition::Priority {
                    value: Priority::Medium,
                }),
                FilterNode::Condition(Condition::Priority {
                    value: Priority::Low,
                }),
            ])
        };
        match modifier {
            Modifier::None => return Ok(FilterNode::Not(Box::new(all()))),
            Modifier::Any => return Ok(all()),
            _ => {}
        }
        let raw = unquote(value).trim().to_lowercase();
        let rank = |rank: u8| match rank {
            3 => Priority::High,
            2 => Priority::Medium,
            _ => Priority::Low,
        };
        let target = match raw.as_str() {
            "h" | "high" | "3" => 3,
            "m" | "medium" | "med" | "2" => 2,
            "l" | "low" | "1" => 1,
            "none" | "0" | "" => 0,
            other => return Err(invalid(format!("unknown priority “{other}”"))),
        };
        if matches!(
            modifier,
            Modifier::Default | Modifier::Eq | Modifier::By | Modifier::Isnt
        ) {
            let node = if target == 0 {
                FilterNode::Not(Box::new(all()))
            } else {
                FilterNode::Condition(Condition::Priority {
                    value: rank(target),
                })
            };
            return Ok(if modifier == Modifier::Isnt {
                FilterNode::Not(Box::new(node))
            } else {
                node
            });
        }
        // Priority order: Low < Medium < High; no priority is outside the scale.
        let accepts = |level: u8| match modifier {
            Modifier::Before | Modifier::Lt => level < target,
            Modifier::After | Modifier::Gt => level > target,
            Modifier::Gte => level >= target && target > 0,
            Modifier::Lte => level <= target,
            _ => false,
        };
        let nodes: Vec<FilterNode> = (1..=3)
            .filter(|level| accepts(*level))
            .map(|level| FilterNode::Condition(Condition::Priority { value: rank(level) }))
            .collect();
        let node = FilterNode::Any(nodes);
        Ok(negate_if(modifier, node))
    }

    fn status_term(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let raw = unquote(value).trim().to_lowercase();
        let any = FilterNode::Condition(Condition::VirtualTag {
            tag: VirtualTag::Pending,
        });
        let node = match modifier {
            Modifier::Any => FilterNode::All(Vec::new()),
            Modifier::None => return Err(invalid("use status:any or a status value")),
            _ => match raw.as_str() {
                "any" | "*" => FilterNode::All(Vec::new()),
                "pending" | "open" | "incomplete" => any,
                "completed" | "complete" | "done" => FilterNode::Condition(Condition::VirtualTag {
                    tag: VirtualTag::Completed,
                }),
                "deleted" | "trashed" | "trash" => FilterNode::Condition(Condition::VirtualTag {
                    tag: VirtualTag::Deleted,
                }),
                "available" => FilterNode::All(vec![
                    any,
                    FilterNode::Condition(Condition::Status {
                        value: TaskStatus::Available,
                    }),
                ]),
                "blocked" => FilterNode::All(vec![
                    any,
                    FilterNode::Not(Box::new(FilterNode::Condition(Condition::Status {
                        value: TaskStatus::Available,
                    }))),
                ]),
                "deferred" | "waiting" => FilterNode::All(vec![
                    any,
                    FilterNode::Condition(Condition::VirtualTag {
                        tag: VirtualTag::Waiting,
                    }),
                ]),
                "active" | "started" => FilterNode::All(vec![
                    any,
                    FilterNode::Condition(Condition::Started { value: true }),
                ]),
                other => return Err(invalid(format!("unknown status “{other}”"))),
            },
        };
        Ok(negate_if(modifier, node))
    }

    fn text_term(&self, scope: TextScope, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let value = unquote(value).trim().to_string();
        let any_annotation = || {
            FilterNode::Condition(Condition::TextMatch {
                scope: TextScope::Annotation,
                mode: TextMode::Contains,
                value: String::new(),
                case_sensitive: false,
            })
        };
        match modifier {
            Modifier::None | Modifier::Any => {
                let present = match scope {
                    TextScope::Annotation => any_annotation(),
                    TextScope::Notes => {
                        FilterNode::Not(Box::new(FilterNode::Condition(Condition::TextMatch {
                            scope,
                            mode: TextMode::Exact,
                            value: String::new(),
                            case_sensitive: false,
                        })))
                    }
                    _ => FilterNode::All(Vec::new()),
                };
                return Ok(if modifier == Modifier::None {
                    FilterNode::Not(Box::new(present))
                } else {
                    present
                });
            }
            _ => {}
        }
        let (mode, text, case_sensitive) = match modifier {
            Modifier::Default | Modifier::Contains => (TextMode::Contains, value, false),
            Modifier::Eq => (TextMode::Exact, value, false),
            Modifier::Isnt => (TextMode::Exact, value, false),
            Modifier::NotContains => (TextMode::Contains, value, false),
            Modifier::StartsWith => (TextMode::StartsWith, value, false),
            Modifier::EndsWith => (TextMode::EndsWith, value, false),
            Modifier::Word => (TextMode::Word, value, false),
            Modifier::NotWord => (TextMode::Word, value, false),
            Modifier::Regex => {
                let (pattern, case_sensitive) = if value.starts_with('/') {
                    parse_regex_literal(&value)?
                } else {
                    (value.clone(), false)
                };
                if let Err(error) = Regex::new(&if case_sensitive {
                    pattern.clone()
                } else {
                    format!("(?i){pattern}")
                }) {
                    return Err(invalid(format!("invalid regular expression: {error}")));
                }
                (TextMode::Regex, pattern, case_sensitive)
            }
            _ => return Err(invalid("that modifier does not apply to text fields")),
        };
        let node = FilterNode::Condition(Condition::TextMatch {
            scope,
            mode,
            value: text,
            case_sensitive,
        });
        // `isnt`/`hasnt`/`noword` are already negated by `negate_if`.
        Ok(negate_if(modifier, node))
    }

    fn date_term(&self, kind: DateKind, modifier: Modifier, value: &str) -> Result<FilterNode> {
        match modifier {
            Modifier::None => {
                return Ok(FilterNode::Condition(kind.date_window(DueWindow::NoDate)));
            }
            Modifier::Any => {
                return Ok(FilterNode::Not(Box::new(FilterNode::Condition(
                    kind.date_window(DueWindow::NoDate),
                ))));
            }
            _ => {}
        }
        let raw = unquote(value);
        let value = raw.trim();
        let date = parse_stamp(value, self.at)?.local_date();
        let match_modifier = if modifier == Modifier::Isnt {
            Modifier::Eq
        } else {
            modifier
        };
        let window = match match_modifier {
            Modifier::Default | Modifier::Eq => DueWindow::On(date),
            Modifier::By => DueWindow::Before(date + Duration::days(1)),
            Modifier::Before | Modifier::Lt => DueWindow::Before(date),
            Modifier::After | Modifier::Gt => DueWindow::After(date),
            Modifier::Gte => DueWindow::After(date - Duration::days(1)),
            Modifier::Lte => DueWindow::Before(date + Duration::days(1)),
            _ => return Err(invalid("that modifier does not apply to date fields")),
        };
        let node = FilterNode::Condition(kind.date_window(window));
        Ok(negate_if(modifier, node))
    }

    fn date_field_term(
        &self,
        field: DateField,
        modifier: Modifier,
        value: &str,
    ) -> Result<FilterNode> {
        match modifier {
            Modifier::None => {
                return Ok(FilterNode::Condition(Condition::HasDate {
                    field,
                    value: false,
                }));
            }
            Modifier::Any => {
                return Ok(FilterNode::Condition(Condition::HasDate {
                    field,
                    value: true,
                }));
            }
            _ => {}
        }
        let raw = unquote(value);
        let value = raw.trim();
        let date = parse_stamp(value, self.at)?.local_date();
        let match_modifier = if modifier == Modifier::Isnt {
            Modifier::Eq
        } else {
            modifier
        };
        let range = match match_modifier {
            Modifier::Default | Modifier::Eq => DateRangeFilter::On { date },
            Modifier::Before | Modifier::Lt => DateRangeFilter::Between {
                from: None,
                to: Some(date - Duration::days(1)),
            },
            Modifier::By | Modifier::Lte => DateRangeFilter::Between {
                from: None,
                to: Some(date),
            },
            Modifier::After | Modifier::Gt => DateRangeFilter::Between {
                from: Some(date + Duration::days(1)),
                to: None,
            },
            Modifier::Gte => DateRangeFilter::Between {
                from: Some(date),
                to: None,
            },
            _ => return Err(invalid("that modifier does not apply to date fields")),
        };
        let node = FilterNode::Condition(Condition::DateRange { field, range });
        Ok(negate_if(modifier, node))
    }

    fn estimate_term(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        match modifier {
            Modifier::None => {
                return Ok(FilterNode::Condition(Condition::HasEstimate {
                    value: false,
                }));
            }
            Modifier::Any => {
                return Ok(FilterNode::Condition(Condition::HasEstimate {
                    value: true,
                }));
            }
            _ => {}
        }
        let minutes =
            parse_duration(&unquote(value)).map_err(|error| invalid(error.to_string()))?;
        let condition = |min: Option<u32>, max: Option<u32>| {
            FilterNode::Condition(Condition::Estimate {
                min_minutes: min,
                max_minutes: max,
            })
        };
        let node = match modifier {
            Modifier::Default | Modifier::Eq => condition(Some(minutes), Some(minutes)),
            Modifier::Isnt => {
                return Ok(FilterNode::Not(Box::new(condition(
                    Some(minutes),
                    Some(minutes),
                ))));
            }
            Modifier::Before | Modifier::Lt => condition(None, minutes.checked_sub(1)),
            Modifier::By | Modifier::Lte => condition(None, Some(minutes)),
            Modifier::After | Modifier::Gt => condition(minutes.checked_add(1), None),
            Modifier::Gte => condition(Some(minutes), None),
            _ => return Err(invalid("that modifier does not apply to estimates")),
        };
        Ok(node)
    }

    fn urgency_term(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        match modifier {
            Modifier::Any => return Ok(FilterNode::All(Vec::new())),
            Modifier::None => return Ok(FilterNode::Any(Vec::new())),
            _ => {}
        }
        let raw = unquote(value);
        let number: f64 = raw
            .trim()
            .parse()
            .map_err(|_| invalid(format!("invalid urgency value “{raw}”")))?;
        let node = match modifier {
            Modifier::Default | Modifier::Eq => FilterNode::Condition(Condition::Urgency {
                min: Some(number),
                max: Some(number),
                exclusive_min: false,
                exclusive_max: false,
            }),
            Modifier::Isnt => {
                return Ok(FilterNode::Not(Box::new(FilterNode::Condition(
                    Condition::Urgency {
                        min: Some(number),
                        max: Some(number),
                        exclusive_min: false,
                        exclusive_max: false,
                    },
                ))));
            }
            Modifier::Before | Modifier::Lt => FilterNode::Condition(Condition::Urgency {
                min: None,
                max: Some(number),
                exclusive_min: false,
                exclusive_max: true,
            }),
            Modifier::By | Modifier::Lte => FilterNode::Condition(Condition::Urgency {
                min: None,
                max: Some(number),
                exclusive_min: false,
                exclusive_max: false,
            }),
            Modifier::After | Modifier::Gt => FilterNode::Condition(Condition::Urgency {
                min: Some(number),
                max: None,
                exclusive_min: true,
                exclusive_max: false,
            }),
            Modifier::Gte => FilterNode::Condition(Condition::Urgency {
                min: Some(number),
                max: None,
                exclusive_min: false,
                exclusive_max: false,
            }),
            _ => return Err(invalid("that modifier does not apply to urgency")),
        };
        Ok(node)
    }

    fn bool_term<B: BoolCondition>(&self, modifier: Modifier, value: &str) -> Result<FilterNode> {
        let raw = unquote(value).trim().to_lowercase();
        let truthy = || matches!(raw.as_str(), "true" | "yes" | "1" | "on" | "any" | "");
        let falsy = || matches!(raw.as_str(), "false" | "no" | "0" | "off" | "none");
        let node = match modifier {
            Modifier::None => FilterNode::Not(Box::new(B::make(false))),
            Modifier::Any => B::make(true),
            Modifier::Default | Modifier::Eq | Modifier::By => {
                if truthy() {
                    B::make(true)
                } else if falsy() {
                    B::make(false)
                } else {
                    return Err(invalid(format!("expected true or false, got “{raw}”")));
                }
            }
            Modifier::Isnt => {
                if truthy() {
                    FilterNode::Not(Box::new(B::make(true)))
                } else if falsy() {
                    FilterNode::Not(Box::new(B::make(false)))
                } else {
                    return Err(invalid(format!("expected true or false, got “{raw}”")));
                }
            }
            _ => return Err(invalid("that modifier does not apply to this field")),
        };
        Ok(node)
    }
}

fn negate_if(modifier: Modifier, node: FilterNode) -> FilterNode {
    if matches!(
        modifier,
        Modifier::Isnt | Modifier::NotContains | Modifier::NotWord
    ) {
        FilterNode::Not(Box::new(node))
    } else {
        node
    }
}

fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 {
        let first = trimmed.chars().next().unwrap_or(' ');
        let last = trimmed.chars().last().unwrap_or(' ');
        if (first == '\'' && last == '\'') || (first == '"' && last == '"') {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
    }
    trimmed.to_string()
}

/// Parse `/pattern/` or `/pattern/i` into the pattern and case-sensitivity.
fn parse_regex_literal(value: &str) -> Result<(String, bool)> {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix('/') {
        if let Some(end) = rest.rfind('/') {
            let pattern = &rest[..end];
            let flags = &rest[end + 1..];
            if flags.chars().all(|ch| ch == 'i') {
                return Ok((pattern.to_string(), !flags.contains('i')));
            }
            if !flags.is_empty() {
                return Err(invalid(format!("unknown regex flags “{flags}”")));
            }
            return Ok((pattern.to_string(), true));
        }
    }
    Ok((value.to_string(), false))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Modifier {
    Default,
    Eq,
    Isnt,
    None,
    Any,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    Word,
    NotWord,
    Before,
    After,
    By,
    Gt,
    Gte,
    Lt,
    Lte,
    Regex,
}

impl Modifier {
    fn parse(name: Option<&str>, value: &str) -> Result<Self> {
        let modifier = match name {
            None => {
                if value.trim().is_empty() {
                    Self::None
                } else {
                    Self::Default
                }
            }
            Some(name) => match name.trim().to_ascii_lowercase().as_str() {
                "is" | "equals" | "eq" | "=" | "==" | "on" => Self::Eq,
                "isnt" | "not" | "ne" | "!=" | "!==" => Self::Isnt,
                "none" => Self::None,
                "any" => Self::Any,
                "contains" | "has" | "contain" => Self::Contains,
                "hasnt" | "notcontains" | "doesntcontain" => Self::NotContains,
                "startswith" | "left" => Self::StartsWith,
                "endswith" | "right" => Self::EndsWith,
                "word" => Self::Word,
                "noword" => Self::NotWord,
                "before" | "under" | "below" | "<" => Self::Before,
                "after" | "over" | "above" | ">" => Self::After,
                "by" | "<=" => Self::By,
                "gt" => Self::Gt,
                "gte" => Self::Gte,
                "lt" => Self::Lt,
                "lte" => Self::Lte,
                "regex" | "matches" => Self::Regex,
                other => return Err(invalid(format!("unknown modifier “{other}”"))),
            },
        };
        Ok(modifier)
    }
}

#[derive(Clone, Copy)]
enum DateKind {
    Due,
    Defer,
    Planned,
}

impl DateKind {
    fn date_window(self, window: DueWindow) -> Condition {
        match self {
            DateKind::Due => Condition::Due { window },
            DateKind::Defer => Condition::Deferred { window },
            DateKind::Planned => Condition::Planned { window },
        }
    }
}

trait BoolCondition {
    fn make(value: bool) -> FilterNode;
}

struct FlaggedCondition;
impl BoolCondition for FlaggedCondition {
    fn make(value: bool) -> FilterNode {
        FilterNode::Condition(Condition::Flagged { value })
    }
}
struct RepeatCondition;
impl BoolCondition for RepeatCondition {
    fn make(value: bool) -> FilterNode {
        FilterNode::Condition(Condition::HasRepeat { value })
    }
}
struct FullscreenCondition;
impl BoolCondition for FullscreenCondition {
    fn make(value: bool) -> FilterNode {
        FilterNode::Condition(Condition::FullscreenReminder { value })
    }
}
struct StartedCondition;
impl BoolCondition for StartedCondition {
    fn make(value: bool) -> FilterNode {
        FilterNode::Condition(Condition::Started { value })
    }
}
struct AnnotatedCondition;
impl BoolCondition for AnnotatedCondition {
    fn make(value: bool) -> FilterNode {
        let node = FilterNode::Condition(Condition::TextMatch {
            scope: TextScope::Annotation,
            mode: TextMode::Contains,
            value: String::new(),
            case_sensitive: false,
        });
        if value {
            node
        } else {
            FilterNode::Not(Box::new(node))
        }
    }
}
struct HasDependsCondition;
impl BoolCondition for HasDependsCondition {
    fn make(value: bool) -> FilterNode {
        let node = FilterNode::Condition(Condition::VirtualTag {
            tag: VirtualTag::HasDepends,
        });
        if value {
            node
        } else {
            FilterNode::Not(Box::new(node))
        }
    }
}
struct BlockedCondition;
impl BoolCondition for BlockedCondition {
    fn make(value: bool) -> FilterNode {
        let node = FilterNode::Condition(Condition::VirtualTag {
            tag: VirtualTag::Blocked,
        });
        if value {
            node
        } else {
            FilterNode::Not(Box::new(node))
        }
    }
}
struct BlockingCondition;
impl BoolCondition for BlockingCondition {
    fn make(value: bool) -> FilterNode {
        let node = FilterNode::Condition(Condition::VirtualTag {
            tag: VirtualTag::Blocking,
        });
        if value {
            node
        } else {
            FilterNode::Not(Box::new(node))
        }
    }
}
struct ReadyCondition;
impl BoolCondition for ReadyCondition {
    fn make(value: bool) -> FilterNode {
        let node = FilterNode::Condition(Condition::VirtualTag {
            tag: VirtualTag::Ready,
        });
        if value {
            node
        } else {
            FilterNode::Not(Box::new(node))
        }
    }
}
