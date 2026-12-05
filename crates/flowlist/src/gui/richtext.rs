//! Markdown-backed rich notes.
//!
//! Notes stay a plain string in the shared model, so the CLI, MCP server and
//! older libraries keep round-tripping them unchanged. The inspector renders a
//! small Markdown subset as styled text and leaves notes without markup in the
//! original plain-text view. Files and links belong in Attachments, not here.

use gpui::{
    AnyElement, FontStyle, FontWeight, HighlightStyle, StrikethroughStyle, StyledText, TextStyle,
    div, img, prelude::*, px,
};
use std::path::PathBuf;

use super::theme::{Appearance, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SpanStyle {
    bold: bool,
    italic: bool,
    strike: bool,
    underline: bool,
    code: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Inline {
    Text { text: String, style: SpanStyle },
}

#[derive(Clone, Debug, PartialEq)]
enum Block {
    Paragraph(Vec<Inline>),
    Heading(u8, Vec<Inline>),
    Bullet(usize, Vec<Inline>),
    Numbered(u32, usize, Vec<Inline>),
    Quote(Vec<Inline>),
    Image { alt: String, path: String },
    Rule,
    Blank,
}

/// True when the note contains anything the rich view would style. Plain notes
/// keep the original selectable text rendering instead of being rebuilt from
/// words.
pub(super) fn is_rich(notes: &str) -> bool {
    parse(notes).iter().any(|block| match block {
        Block::Paragraph(inlines) => inlines
            .iter()
            .any(|inline| matches!(inline, Inline::Text { style, .. } if *style != SpanStyle::default())),
        _ => true,
    })
}

/// A short inspector preview: image lines are omitted and long notes are cut
/// to a few lines/characters. The expanded editor is the only place with the
/// full note and its images.
pub(super) fn compact_preview(
    notes: &str,
    max_lines: usize,
    max_chars: usize,
) -> (String, bool) {
    let has_image = notes
        .lines()
        .any(|line| line.trim_start().starts_with("!["));
    let text = notes
        .lines()
        .filter(|line| !line.trim_start().starts_with("!["))
        .collect::<Vec<_>>()
        .join("\n");
    let text = text.trim();
    let lines: Vec<&str> = text.lines().collect();
    let limited = lines
        .iter()
        .take(max_lines)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let mut preview: String = limited.chars().take(max_chars).collect();
    let truncated = has_image || lines.len() > max_lines || text.chars().count() > max_chars;
    if truncated && !preview.trim().is_empty() {
        preview = preview.trim_end().to_string();
        preview.push('…');
    }
    (preview, truncated)
}

pub(super) fn render(
    theme: Theme,
    notes: &str,
    base_size: f32,
    colors: bool,
) -> AnyElement {
    let mut column = div().flex().flex_col().gap_1().w_full();
    for block in parse(notes) {
        column = column.child(render_block(theme, block, base_size, colors));
    }
    column.into_any_element()
}

fn render_block(theme: Theme, block: Block, base_size: f32, colors: bool) -> AnyElement {
    let line_height = (base_size * 1.5).max(18.0);
    match block {
        Block::Blank => div().h(px(6.)).into_any_element(),
        Block::Rule => div()
            .w_full()
            .h(px(1.))
            .bg(theme.border_soft)
            .into_any_element(),
        Block::Paragraph(inlines) => inline_text(
            theme,
            inlines,
            base_size,
            line_height,
            FontWeight::NORMAL,
            theme.text,
            colors,
        ),
        Block::Heading(level, inlines) => {
            let (size, line_height) = match level {
                1 => (base_size + 5.0, line_height + 6.0),
                2 => (base_size + 3.0, line_height + 3.0),
                _ => (base_size + 1.0, line_height + 1.0),
            };
            let color = if colors {
                heading_color(theme, level)
            } else {
                theme.text
            };
            div()
                .w_full()
                .pt_1()
                .child(inline_text(
                    theme,
                    inlines,
                    size,
                    line_height,
                    FontWeight::BOLD,
                    color,
                    colors,
                ))
                .into_any_element()
        }
        Block::Bullet(level, inlines) => div()
            .flex()
            .items_start()
            .gap_2()
            .w_full()
            .pl(px(level as f32 * 14.0))
            .child(
                div()
                    .w(px(22.))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .text_size(px(base_size))
                    .line_height(px(line_height))
                    .text_color(if colors {
                        marker_color(theme)
                    } else {
                        theme.text_faint
                    })
                    .child("•"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(inline_text(
                        theme,
                        inlines,
                        base_size,
                        line_height,
                        FontWeight::NORMAL,
                        theme.text,
                        colors,
                    )),
            )
            .into_any_element(),
        Block::Numbered(number, level, inlines) => div()
            .flex()
            .items_start()
            .gap_2()
            .w_full()
            .pl(px(level as f32 * 14.0))
            .child(
                div()
                    .w(px(22.))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .text_size(px(base_size))
                    .line_height(px(line_height))
                    .text_color(if colors {
                        marker_color(theme)
                    } else {
                        theme.text_faint
                    })
                    .child(numbered_label(number, level)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(inline_text(
                        theme,
                        inlines,
                        base_size,
                        line_height,
                        FontWeight::NORMAL,
                        theme.text,
                        colors,
                    )),
            )
            .into_any_element(),
        Block::Quote(inlines) => div()
            .w_full()
            .border_l_2()
            .border_color(if colors {
                theme.accent
            } else {
                theme.border
            })
            .pl_3()
            .text_color(theme.text_dim)
            .child(inline_text(
                theme,
                inlines,
                base_size,
                line_height,
                FontWeight::NORMAL,
                theme.text_dim,
                colors,
            ))
            .into_any_element(),
        Block::Image { alt, path } => image(theme, alt, path),
    }
}

fn image(theme: Theme, alt: String, path: String) -> AnyElement {
    let file = PathBuf::from(&path);
    if path.starts_with("http://") || path.starts_with("https://") {
        return div()
            .text_color(theme.text_faint)
            .child(if alt.is_empty() {
                path
            } else {
                alt
            })
            .into_any_element();
    }
    if file.is_file() {
        div()
            .w_full()
            .py_1()
            .child(
                img(file)
                    .max_w_full()
                    .max_h(px(320.))
                    .object_fit(gpui::ObjectFit::Contain)
                    .rounded_md(),
            )
            .into_any_element()
    } else {
        div()
            .text_color(theme.text_faint)
            .child(format!(
                "Image: {}",
                if alt.is_empty() { path } else { alt }
            ))
            .into_any_element()
    }
}

fn numbered_label(number: u32, level: usize) -> String {
    match level {
        0 => format!("{number}."),
        1 => {
            let index = number.saturating_sub(1);
            if index < 26 {
                format!("{}.", (b'a' + index as u8) as char)
            } else {
                format!("{number}.")
            }
        }
        2 => roman_label(number),
        _ => format!("{number}."),
    }
}

fn roman_label(number: u32) -> String {
    let value = number.clamp(1, 12);
    let roman = [
        "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii",
    ][value as usize - 1];
    format!("{roman}.")
}

fn heading_color(theme: Theme, level: u8) -> gpui::Hsla {
    let (light, dark) = match level {
        1 => (0x1F6FEB, 0x79B8FF),
        2 => (0x1A7F37, 0x7EE787),
        _ => (0x9A6700, 0xE3B341),
    };
    let value = match theme.appearance {
        Appearance::Light => light,
        Appearance::Dark => dark,
    };
    gpui::rgb(value).into()
}

fn marker_color(theme: Theme) -> gpui::Hsla {
    let value = match theme.appearance {
        Appearance::Light => 0x8250DF,
        Appearance::Dark => 0xD2A8FF,
    };
    gpui::rgb(value).into()
}

fn inline_text(
    theme: Theme,
    inlines: Vec<Inline>,
    size: f32,
    line_height: f32,
    weight: FontWeight,
    color: gpui::Hsla,
    colors: bool,
) -> AnyElement {
    let mut plain = String::new();
    let mut highlights = Vec::new();
    for Inline::Text { text, style } in inlines {
        let start = plain.len();
        plain.push_str(&text);
        if style.bold || style.italic || style.strike || style.underline || style.code {
            highlights.push((
                start..start + text.len(),
                HighlightStyle {
                    font_weight: style.bold.then_some(FontWeight::BOLD),
                    font_style: style.italic.then_some(FontStyle::Italic),
                    strikethrough: style.strike.then(|| StrikethroughStyle {
                        thickness: px(1.),
                        color: colors.then_some(theme.text_dim),
                    }),
                    underline: style.underline.then(|| gpui::UnderlineStyle {
                        thickness: px(1.),
                        color: colors.then_some(theme.text_dim),
                        wavy: false,
                    }),
                    color: style
                        .code
                        .then_some(if colors { marker_color(theme) } else { theme.text }),
                    background_color: style.code.then_some(if colors {
                        theme.accent_soft
                    } else {
                        theme.field
                    }),
                    ..Default::default()
                },
            ));
        }
    }
    let text_style = TextStyle {
        color,
        font_family: super::theme::UI_FONT.into(),
        font_size: px(size).into(),
        line_height: px(line_height).into(),
        font_weight: weight,
        ..Default::default()
    };
    div()
        .w_full()
        .text_size(px(size))
        .line_height(px(line_height))
        .child(
            StyledText::new(plain)
                .with_default_highlights(&text_style, highlights),
        )
        .into_any_element()
}

fn parse(notes: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = notes.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        let raw = lines[index];
        let line = raw.trim_end();
        let leading = line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .map(|ch| if ch == '\t' { 2 } else { 1 })
            .sum::<usize>();
        let level = (leading / 2).min(6);
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            blocks.push(Block::Blank);
        } else if trimmed == "---" || trimmed == "***" {
            blocks.push(Block::Rule);
        } else if let Some((level, rest)) = heading(trimmed) {
            blocks.push(Block::Heading(
                level,
                parse_inline(rest, SpanStyle::default()),
            ));
        } else if trimmed == "-"
            || trimmed == "*"
            || trimmed == "+"
            || trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed.starts_with("+ ")
        {
            let rest = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .or_else(|| trimmed.strip_prefix("+ "))
                .unwrap_or(&trimmed[1..]);
            let text = join_continuation(
                &lines,
                &mut index,
                rest.to_string(),
                raw.ends_with("  "),
            );
            blocks.push(Block::Bullet(
                level,
                parse_inline(&text, SpanStyle::default()),
            ));
        } else if let Some((number, rest)) = numbered(trimmed) {
            let text = join_continuation(
                &lines,
                &mut index,
                rest.to_string(),
                raw.ends_with("  "),
            );
            blocks.push(Block::Numbered(
                number,
                level,
                parse_inline(&text, SpanStyle::default()),
            ));
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            let text = join_continuation(
                &lines,
                &mut index,
                rest.to_string(),
                raw.ends_with("  "),
            );
            blocks.push(Block::Quote(parse_inline(&text, SpanStyle::default())));
        } else if let Some((alt, path, consumed)) = parse_image(trimmed)
            && consumed == trimmed.len()
        {
            blocks.push(Block::Image {
                alt: alt.to_string(),
                path: path.to_string(),
            });
        } else {
            // A paragraph may be wrapped over several source lines. Join them
            // with a space, the way CommonMark renders a soft break, so notes
            // written in a fixed-width editor reflow to the panel.
            let text = join_continuation(
                &lines,
                &mut index,
                line.to_string(),
                raw.ends_with("  "),
            );
            blocks.push(Block::Paragraph(parse_inline(
                &text,
                SpanStyle::default(),
            )));
        }
        index += 1;
    }
    renumber_lists(&mut blocks);
    blocks
}

/// Append the wrapped lines that belong to `text`. A list item or paragraph
/// continues until a blank line or the start of another block, so the item's
/// text reflows under its own marker instead of falling back to the margin.
fn join_continuation(
    lines: &[&str],
    index: &mut usize,
    mut text: String,
    mut hard_break: bool,
) -> String {
    while *index + 1 < lines.len() {
        let next_raw = lines[*index + 1];
        let next = next_raw.trim_end();
        if next.trim().is_empty() || starts_block(next.trim_start()) {
            break;
        }
        *index += 1;
        if text.ends_with('\\') {
            text.pop();
            text.push('\n');
        } else if hard_break {
            text.push('\n');
        } else {
            text.push(' ');
        }
        text.push_str(next.trim_start());
        hard_break = next_raw.ends_with("  ");
    }
    text
}

/// A line that starts a block other than a paragraph. Paragraph reflow must
/// stop before it so a list or heading written without a blank line still
/// begins its own block.
fn starts_block(trimmed: &str) -> bool {
    trimmed == "---"
        || trimmed == "***"
        || heading(trimmed).is_some()
        || trimmed == "-"
        || trimmed == "*"
        || trimmed == "+"
        || trimmed.starts_with("- ")
        || trimmed.starts_with("* ")
        || trimmed.starts_with("+ ")
        || numbered(trimmed).is_some()
        || trimmed.starts_with("> ")
        || parse_image(trimmed).is_some_and(|(_, _, consumed)| consumed == trimmed.len())
}

/// Markdown ignores the literal list numbers on screen. Top-level lists keep
/// their first number, every deeper level restarts at one, and consecutive
/// items increment within their level.
fn renumber_lists(blocks: &mut [Block]) {
    let mut counters = [0u32; 7];
    let mut last_list_level = None;
    let mut in_list = false;
    for block in blocks {
        match block {
            Block::Numbered(number, level, _) => {
                let level = (*level).min(6);
                if !in_list {
                    counters = [0; 7];
                }
                if level == 0 {
                    if counters[0] == 0 {
                        counters[0] = (*number).max(1);
                    } else {
                        counters[0] += 1;
                    }
                } else if counters[level] == 0
                    || last_list_level.is_none_or(|previous| previous < level)
                {
                    counters[level] = 1;
                } else {
                    counters[level] += 1;
                }
                for counter in &mut counters[level + 1..] {
                    *counter = 0;
                }
                *number = counters[level];
                last_list_level = Some(level);
                in_list = true;
            }
            Block::Bullet(level, _) => {
                let level = (*level).min(6);
                if !in_list {
                    counters = [0; 7];
                }
                for counter in &mut counters[level..] {
                    *counter = 0;
                }
                last_list_level = Some(level);
                in_list = true;
            }
            Block::Blank => {}
            _ => {
                counters = [0; 7];
                last_list_level = None;
                in_list = false;
            }
        }
    }
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let hashes = line.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = line[hashes..].strip_prefix(' ')?;
    Some((hashes as u8, rest))
}

fn numbered(line: &str) -> Option<(u32, &str)> {
    let dot = line.find('.')?;
    let marker = &line[..dot];
    if marker.is_empty() {
        return None;
    }
    let rest = &line[dot + 1..];
    let content = if rest.is_empty() {
        ""
    } else {
        rest.strip_prefix(' ')?
    };
    Some((marker_value(marker)?, content))
}

/// Ordered lists accept digits, one letter (a, b, c) or lowercase roman
/// numerals (i, ii, iii), so the source and the rendered list can use the
/// same marker.
fn marker_value(marker: &str) -> Option<u32> {
    if marker.chars().all(|ch| ch.is_ascii_digit()) {
        return marker.parse().ok();
    }
    let mut chars = marker.chars();
    let first = chars.next()?;
    if chars.next().is_none() && first.is_ascii_alphabetic() {
        let lower = first.to_ascii_lowercase();
        return Some((lower as u32 - b'a' as u32) + 1);
    }
    roman_value(marker)
}

fn roman_value(marker: &str) -> Option<u32> {
    let mut total = 0u32;
    let mut previous = 0u32;
    for ch in marker.chars().rev() {
        let value = match ch.to_ascii_lowercase() {
            'i' => 1,
            'v' => 5,
            'x' => 10,
            'l' => 50,
            'c' => 100,
            'd' => 500,
            'm' => 1000,
            _ => return None,
        };
        if value < previous {
            total = total.checked_sub(value)?;
        } else {
            total = total.checked_add(value)?;
            previous = value;
        }
    }
    (total > 0).then_some(total)
}

fn parse_inline(text: &str, base: SpanStyle) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("**")
            && let Some((inner, consumed)) = wrapped(rest, "**")
        {
            flush(&mut plain, &mut out, base);
            let style = SpanStyle { bold: true, ..base };
            out.extend(parse_inline(inner, style));
            index += consumed;
            continue;
        }
        if rest.starts_with("__")
            && let Some((inner, consumed)) = wrapped(rest, "__")
        {
            flush(&mut plain, &mut out, base);
            let style = SpanStyle { bold: true, ..base };
            out.extend(parse_inline(inner, style));
            index += consumed;
            continue;
        }
        if rest.starts_with("++")
            && let Some((inner, consumed)) = wrapped(rest, "++")
        {
            flush(&mut plain, &mut out, base);
            let style = SpanStyle { underline: true, ..base };
            out.extend(parse_inline(inner, style));
            index += consumed;
            continue;
        }
        if rest.starts_with("~~")
            && let Some((inner, consumed)) = wrapped(rest, "~~")
        {
            flush(&mut plain, &mut out, base);
            let style = SpanStyle { strike: true, ..base };
            out.extend(parse_inline(inner, style));
            index += consumed;
            continue;
        }
        if rest.starts_with('*')
            && let Some((inner, consumed)) = wrapped(rest, "*")
        {
            flush(&mut plain, &mut out, base);
            let style = SpanStyle { italic: true, ..base };
            out.extend(parse_inline(inner, style));
            index += consumed;
            continue;
        }
        if rest.starts_with('_')
            && let Some((inner, consumed)) = wrapped(rest, "_")
        {
            flush(&mut plain, &mut out, base);
            let style = SpanStyle { italic: true, ..base };
            out.extend(parse_inline(inner, style));
            index += consumed;
            continue;
        }
        if rest.starts_with('`')
            && let Some((inner, consumed)) = wrapped(rest, "`")
        {
            flush(&mut plain, &mut out, base);
            out.push(Inline::Text {
                text: inner.to_string(),
                style: SpanStyle { code: true, ..base },
            });
            index += consumed;
            continue;
        }
        let ch = rest.chars().next().expect("non-empty remainder");
        plain.push(ch);
        index += ch.len_utf8();
    }
    flush(&mut plain, &mut out, base);
    out
}

fn flush(plain: &mut String, out: &mut Vec<Inline>, style: SpanStyle) {
    if plain.is_empty() {
        return;
    }
    out.push(Inline::Text {
        text: std::mem::take(plain),
        style,
    });
}

fn wrapped<'a>(text: &'a str, marker: &str) -> Option<(&'a str, usize)> {
    let inner = text.strip_prefix(marker)?;
    let close = inner.find(marker)?;
    let consumed = marker.len() + close + marker.len();
    Some((&inner[..close], consumed))
}

fn parse_image(text: &str) -> Option<(&str, &str, usize)> {
    let inner = text.strip_prefix("![")?;
    let close = inner.find("](")?;
    let alt = &inner[..close];
    let tail = &inner[close + 2..];
    let end = tail.find(')')?;
    Some((alt, &tail[..end], close + end + 5))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(inlines: &[Inline]) -> String {
        inlines
            .iter()
            .map(|inline| {
                let Inline::Text { text, .. } = inline;
                text.clone()
            })
            .collect()
    }

    fn paragraphs(notes: &str) -> Vec<String> {
        parse(notes)
            .into_iter()
            .filter_map(|block| match block {
                Block::Paragraph(inlines) => Some(text(&inlines)),
                _ => None,
            })
            .collect()
    }

    fn items(notes: &str) -> Vec<String> {
        parse(notes)
            .into_iter()
            .filter_map(|block| match block {
                Block::Bullet(_, inlines) | Block::Numbered(_, _, inlines) => {
                    Some(text(&inlines))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn wrapped_list_items_keep_their_text_together() {
        assert_eq!(
            items("1. First line\ncontinues here\nand ends here."),
            vec!["First line continues here and ends here."]
        );
        assert_eq!(
            items("- First line\ncontinues here"),
            vec!["First line continues here"]
        );
    }

    #[test]
    fn a_blank_line_ends_a_list_item() {
        let blocks = parse("1. First line\n\nA new paragraph");
        assert_eq!(blocks.len(), 3);
        assert!(matches!(blocks[0], Block::Numbered(1, _, _)));
        assert!(matches!(blocks[1], Block::Blank));
        assert_eq!(
            blocks[2],
            Block::Paragraph(parse_inline("A new paragraph", SpanStyle::default()))
        );
    }

    #[test]
    fn a_nested_item_is_not_absorbed() {
        let items = items("1. Parent item\n- Nested item");
        assert_eq!(items, vec!["Parent item", "Nested item"]);
    }

    #[test]
    fn a_hard_break_inside_an_item_survives() {
        assert_eq!(
            items("1. First line  \nSecond line"),
            vec!["First line\nSecond line"]
        );
    }

    #[test]
    fn wrapped_lines_join_into_one_paragraph() {
        assert_eq!(
            paragraphs("A paragraph wrapped at eighty\ncharacters keeps reflowing\nin the panel."),
            vec!["A paragraph wrapped at eighty characters keeps reflowing in the panel."]
        );
    }

    #[test]
    fn a_blank_line_separates_paragraphs() {
        assert_eq!(
            paragraphs("First paragraph\nstill first\n\nSecond paragraph"),
            vec!["First paragraph still first", "Second paragraph"]
        );
    }

    #[test]
    fn two_trailing_spaces_keep_a_hard_break() {
        assert_eq!(
            paragraphs("First line  \nSecond line"),
            vec!["First line\nSecond line"]
        );
    }

    #[test]
    fn a_backslash_keeps_a_hard_break() {
        assert_eq!(
            paragraphs("First line\\\nSecond line"),
            vec!["First line\nSecond line"]
        );
    }

    #[test]
    fn a_list_without_a_blank_line_starts_a_new_block() {
        let blocks = parse("Intro text wrapped\nover two lines\n- first item");
        assert_eq!(blocks.len(), 2);
        assert_eq!(
            blocks[0],
            Block::Paragraph(parse_inline("Intro text wrapped over two lines", SpanStyle::default()))
        );
        assert!(matches!(blocks[1], Block::Bullet(_, _)));
    }

    #[test]
    fn parses_headings_lists_and_quotes() {
        let blocks = parse("# Today\n- one\n2. two\n> note\n---");
        assert_eq!(
            blocks[0],
            Block::Heading(1, parse_inline("Today", SpanStyle::default()))
        );
        assert!(matches!(blocks[1], Block::Bullet(_, _)));
        assert!(matches!(blocks[2], Block::Numbered(2, _, _)));
        assert!(matches!(blocks[3], Block::Quote(_)));
        assert_eq!(blocks[4], Block::Rule);
    }

    #[test]
    fn parses_inline_emphasis_and_code() {
        let inlines = parse_inline(
            "plain **bold** *italic* ~~gone~~ ++under++ `code`",
            SpanStyle::default(),
        );
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            Inline::Text { text, style } if text == "bold" && style.bold
        )));
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            Inline::Text { text, style } if text == "italic" && style.italic
        )));
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            Inline::Text { text, style } if text == "gone" && style.strike
        )));
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            Inline::Text { text, style } if text == "under" && style.underline
        )));
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            Inline::Text { text, style } if text == "code" && style.code
        )));
    }

    #[test]
    fn images_on_their_own_line_become_blocks() {
        let blocks = parse("![Cover](/tmp/cover.png)");
        assert!(matches!(
            &blocks[0],
            Block::Image { alt, path } if alt == "Cover" && path == "/tmp/cover.png"
        ));
    }

    #[test]
    fn tabbed_numbered_items_restart_the_nested_sequence() {
        let blocks = parse("1. one\n2. two\n3. three\n  4. nested");
        let numbers: Vec<u32> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Numbered(number, _, _) => Some(*number),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, vec![1, 2, 3, 1]);
    }

    #[test]
    fn alphabetic_ordered_markers_are_lists() {
        let blocks = parse("a. first\nb. second");
        assert!(matches!(&blocks[0], Block::Numbered(1, 0, _)));
        assert!(matches!(&blocks[1], Block::Numbered(2, 0, _)));
    }

    #[test]
    fn nested_numbered_markers_use_letters_and_roman() {
        assert_eq!(numbered_label(1, 0), "1.");
        assert_eq!(numbered_label(2, 1), "b.");
        assert_eq!(numbered_label(3, 2), "iii.");
    }

    #[test]
    fn nested_lists_keep_their_indent() {
        let blocks = parse("  - child\n    1. grandchild");
        assert!(matches!(&blocks[0], Block::Bullet(1, _)));
        assert!(matches!(&blocks[1], Block::Numbered(1, 2, _)));
    }

    #[test]
    fn compact_preview_hides_images_and_caps_length() {
        let (preview, truncated) =
            compact_preview("one\n![Shot](/tmp/a.png)\ntwo\nthree", 2, 100);
        assert_eq!(preview, "one\ntwo…");
        assert!(truncated);
        let (preview, truncated) = compact_preview("short note", 8, 320);
        assert_eq!(preview, "short note");
        assert!(!truncated);
        let (preview, truncated) = compact_preview("![Shot](/tmp/a.png)", 8, 320);
        assert!(preview.is_empty());
        assert!(truncated);
    }

    #[test]
    fn plain_notes_stay_plain() {
        assert!(!is_rich("Just a note\nwith two lines"));
        assert!(is_rich("A **bold** note"));
        assert!(is_rich("- a list"));
    }
}
