//! Turn an `.eml` message into a task.
//!
//! The subject becomes the title, the plain-text body the note, and every MIME
//! attachment is written beside the library so the task can point at it. An
//! HTML-only message is reduced to readable text. Inline images that exist
//! only to decorate the HTML are skipped.

use std::path::Path;

use mail_parser::MessageParser;

use crate::command::NewTask;
use crate::db::Position;
use crate::error::{Error, Result};
use crate::ids::TaskId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmailAttachment {
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Email {
    pub from: String,
    pub subject: String,
    pub body: String,
    pub attachments: Vec<EmailAttachment>,
}

/// Parse one message. Anything without a usable body still becomes a task.
pub fn parse(bytes: &[u8]) -> Result<Email> {
    let message = MessageParser::default()
        .parse(bytes)
        .ok_or_else(|| Error::Invalid("this file is not a readable email message".to_string()))?;
    let from = message
        .from()
        .and_then(|list| list.first())
        .map(|mailbox| match (mailbox.name(), mailbox.address()) {
            (Some(name), Some(address)) => format!("{name} <{address}>"),
            (Some(name), None) => name.to_string(),
            (None, Some(address)) => address.to_string(),
            (None, None) => String::new(),
        })
        .unwrap_or_default();
    let subject = message
        .subject()
        .map(str::trim)
        .filter(|subject| !subject.is_empty())
        .unwrap_or("(No subject)")
        .to_string();
    let body = message
        .body_text(0)
        .map(|body| body.trim().to_string())
        .filter(|body| !body.is_empty())
        .or_else(|| message.body_html(0).map(|html| html_to_text(&html)))
        .map(|body| clean_body(&body))
        .unwrap_or_default();
    let mut attachments = Vec::new();
    for (index, part) in message.attachments().enumerate() {
        // Inline images exist for the HTML, not for the task.
        if part.content_id().is_some() {
            continue;
        }
        let name = part
            .attachment_name()
            .map(str::to_string)
            .unwrap_or_else(|| format!("attachment-{}", index + 1));
        attachments.push(EmailAttachment {
            name,
            data: part.decoded().into_owned(),
        });
    }
    let body = without_repeated_headers(&body, &from, &subject);
    Ok(Email {
        from,
        subject,
        body,
        attachments,
    })
}

/// Read a message from disk and build a task, writing its attachments into
/// `dir`.
pub fn task_from_file(path: &Path, id: &TaskId, dir: &Path) -> Result<NewTask> {
    let bytes = std::fs::read(path)?;
    let email = parse(&bytes)?;
    task_from_email(email, id, dir)
}

/// Build a task from an already-parsed message.
pub fn task_from_email(email: Email, id: &TaskId, dir: &Path) -> Result<NewTask> {
    task_from_email_keeping(email, id, dir, &[])
}

/// Build a task, writing only the attachments whose `keep` slot is true. An
/// empty `keep` keeps every attachment.
pub fn task_from_email_keeping(
    email: Email,
    id: &TaskId,
    dir: &Path,
    keep: &[bool],
) -> Result<NewTask> {
    let mut task = NewTask::new(email.subject);
    task.id = Some(id.clone());
    task.notes = email.body;
    task.position = Position::End;
    if !email.attachments.is_empty() {
        std::fs::create_dir_all(dir)?;
        for (index, attachment) in email.attachments.iter().enumerate() {
            if !keep.is_empty() && !keep.get(index).copied().unwrap_or(false) {
                continue;
            }
            let name = format!(
                "{}-{}-{}",
                id.as_str(),
                index + 1,
                safe_name(&attachment.name)
            );
            let path = dir.join(name);
            std::fs::write(&path, &attachment.data)?;
            task.attachments.push(path.to_string_lossy().to_string());
        }
    }
    Ok(task)
}

/// A file name that cannot escape the attachments directory.
fn safe_name(name: &str) -> String {
    // Keep only the final component, so a crafted path cannot walk out.
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = name
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '\0' => '_',
            ch if ch.is_control() => '_',
            ch => ch,
        })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.').trim();
    if trimmed.is_empty() {
        "attachment".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

/// Plain-text mail often starts by repeating the sender and subject. Those
/// lines add nothing to a task note, so drop them from the top.
fn without_repeated_headers(body: &str, from: &str, subject: &str) -> String {
    let name = from
        .rsplit_once('<')
        .map(|(name, _)| name.trim().trim_matches('"'))
        .filter(|name| !name.is_empty())
        .unwrap_or(from)
        .trim()
        .to_string();
    let mut lines: Vec<&str> = body.lines().collect();
    while let Some(first) = lines.first() {
        let first = first.trim();
        if first.is_empty()
            || (!name.is_empty() && first.eq_ignore_ascii_case(&name))
            || (!subject.is_empty() && first.eq_ignore_ascii_case(subject))
        {
            lines.remove(0);
        } else {
            break;
        }
    }
    lines.join("\n").trim().to_string()
}

/// Marketing mail is full of image links that mean nothing in a task. Drop
/// Markdown images, `cid:` references and bare URLs that point at an image,
/// then tidy the empty brackets they leave behind.
pub fn clean_body(text: &str) -> String {
    let mut out = strip_markdown_images(text);
    out = strip_cid_references(&out);
    out = strip_image_urls(&out);
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    // Empty brackets left where a link or image used to be.
    while out.contains("( )") || out.contains("()") || out.contains("[ ]") || out.contains("[]") {
        out = out
            .replace("( )", "")
            .replace("()", "")
            .replace("[ ]", "")
            .replace("[]", "");
    }
    out.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .map(|line| line.trim().to_string())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn strip_markdown_images(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("![") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(close) = after.find("](").and_then(|index| {
            after[index + 2..]
                .find(')')
                .map(|end| index + 2 + end + 1)
        }) else {
            out.push_str(&rest[start..]);
            return out;
        };
        rest = &after[close..];
    }
    out.push_str(rest);
    out
}

fn strip_cid_references(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find("cid:") {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let end = after
            .find(|ch: char| ch.is_whitespace() || matches!(ch, ')' | ']' | '>' | '"'))
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn strip_image_urls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find("http") {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let end = after
            .find(|ch: char| ch.is_whitespace() || matches!(ch, ')' | ']' | '>' | '"'))
            .unwrap_or(after.len());
        let url = &after[..end];
        if is_image_url(url) {
            // Drop the parenthetical that held the link, including the alt
            // text in front of it, and its closing bracket.
            let closing = if out.rfind('(').is_some_and(|open| {
                let tail = &out[open + 1..];
                tail.chars().count() <= 80 && !tail.contains(['(', ')'])
            }) {
                Some('(')
            } else if out.rfind('[').is_some_and(|open| {
                let tail = &out[open + 1..];
                tail.chars().count() <= 80 && !tail.contains(['[', ']'])
            }) {
                Some('[')
            } else {
                None
            };
            if let Some(open) = closing {
                let index = out.rfind(open).unwrap_or(out.len());
                out.truncate(index);
                // Drop the closing brackets, whichever side of the URL they
                // were on.
                let mut tail = &after[end..];
                while let Some(ch) = tail.chars().next() {
                    if ch == ')' || ch == ']' {
                        tail = &tail[1..];
                    } else {
                        break;
                    }
                }
                rest = tail;
                continue;
            }
        } else {
            out.push_str(url);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn is_image_url(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    [
        ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".bmp", ".tif", ".tiff", ".heic",
        ".avif",
    ]
    .iter()
    .any(|suffix| path.ends_with(suffix))
}

/// A small HTML-to-text pass: block tags become line breaks, list items keep a
/// marker, scripts and styles disappear, and the common entities are decoded.
pub fn html_to_text(html: &str) -> String {
    let chars: Vec<char> = html.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '<' {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        let mut close = index + 1;
        while close < chars.len() && chars[close] != '>' {
            close += 1;
        }
        let tag: String = chars[index + 1..close.min(chars.len())].iter().collect();
        index = (close + 1).min(chars.len());
        let name = tag
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let closing = tag.starts_with('/');
        match name.as_str() {
            "script" | "style" => {
                if !closing {
                    // Skip to the matching closing tag.
                    let rest: String = chars[index..].iter().collect();
                    let terminator = format!("</{name}");
                    if let Some(position) = rest.to_ascii_lowercase().find(&terminator) {
                        let skipped = rest[..position].chars().count();
                        index += skipped;
                        let tail: Vec<char> = rest[position..].chars().collect();
                        let mut end = 0;
                        while end < tail.len() && tail[end] != '>' {
                            end += 1;
                        }
                        index += end + 1;
                    } else {
                        index = chars.len();
                    }
                }
            }
            "br" | "p" | "div" | "tr" | "li" | "h1" | "h2" | "h3" | "h4" | "blockquote" => {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                if name == "li" && !closing {
                    out.push_str("• ");
                }
            }
            _ => {}
        }
    }
    let mut text = decode_entities(&out);
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text.trim().to_string()
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index..];
        let Some(end) = rest.find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            other => {
                let number = other
                    .strip_prefix("#x")
                    .or_else(|| other.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| {
                        other
                            .strip_prefix('#')
                            .and_then(|digits| digits.parse::<u32>().ok())
                    });
                number.and_then(char::from_u32)
            }
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{html_to_text, parse, safe_name};

    const MESSAGE: &str = concat!(
        "From: Sam <sam@example.com>\r\n",
        "To: me@example.com\r\n",
        "Subject: =?utf-8?B?UmV2aWV3IHRoZSBwcm9wb3NhbA==?=\r\n",
        "MIME-Version: 1.0\r\n",
        "Content-Type: multipart/mixed; boundary=\"outer\"\r\n",
        "\r\n",
        "--outer\r\n",
        "Content-Type: text/plain; charset=utf-8\r\n",
        "\r\n",
        "Please review the proposal.\r\n",
        "--outer\r\n",
        "Content-Type: application/pdf; name=\"brief.pdf\"\r\n",
        "Content-Disposition: attachment; filename=\"brief.pdf\"\r\n",
        "Content-Transfer-Encoding: base64\r\n",
        "\r\n",
        "JVBERi0xLjQK\r\n",
        "--outer--\r\n",
    );

    #[test]
    fn subject_body_and_attachment_come_through() {
        let email = parse(MESSAGE.as_bytes()).unwrap();
        assert_eq!(email.from, "Sam <sam@example.com>");
        assert_eq!(email.subject, "Review the proposal");
        assert_eq!(email.body, "Please review the proposal.");
        assert_eq!(email.attachments.len(), 1);
        assert_eq!(email.attachments[0].name, "brief.pdf");
        assert_eq!(email.attachments[0].data, b"%PDF-1.4\n");
    }

    #[test]
    fn an_html_only_message_becomes_readable_text() {
        let message = concat!(
            "Subject: Newsletter\r\n",
            "Content-Type: text/html; charset=utf-8\r\n",
            "\r\n",
            "<html><style>p { color: red }</style><body>",
            "<p>Hello &amp; welcome</p><ul><li>One</li><li>Two</li></ul>",
            "</body></html>",
        );
        let email = parse(message.as_bytes()).unwrap();
        assert_eq!(email.subject, "Newsletter");
        assert!(email.body.contains("Hello & welcome"), "{}", email.body);
        assert!(email.body.contains("One"), "{}", email.body);
        assert!(!email.body.contains("color: red"), "{}", email.body);
        assert!(!email.body.contains("<p>"), "{}", email.body);
    }

    #[test]
    fn marketing_image_links_are_dropped_from_the_body() {
        let message = concat!(
            "Subject: Receipt\r\n",
            "Content-Type: text/plain; charset=utf-8\r\n",
            "\r\n",
            "Receipt for ₹935.93.\r\n",
            "OpenCode (https://stripe-images.s3.amazonaws.com/emails/invoices/invoice_illustration.png)\r\n",
            "Download receipt (https://dashboard.stripe.com/invoice/abc)\r\n",
            "![hero](https://example.com/hero.jpg)\r\n",
            "cid:image001.png@01D9\r\n",
        );
        let email = parse(message.as_bytes()).unwrap();
        assert!(!email.body.contains(".png"), "{}", email.body);
        assert!(!email.body.contains(".jpg"), "{}", email.body);
        assert!(!email.body.contains("cid:"), "{}", email.body);
        assert!(email.body.contains("Receipt for"), "{}", email.body);
        assert!(
            email.body.contains("dashboard.stripe.com/invoice/abc"),
            "{}",
            email.body
        );
    }

    #[test]
    fn a_missing_subject_gets_a_placeholder() {
        let email = parse(b"Subject: \r\n\r\nBody").unwrap();
        assert_eq!(email.subject, "(No subject)");
    }

    #[test]
    fn html_blocks_become_lines() {
        assert_eq!(
            html_to_text("<p>One</p><p>Two</p>"),
            "One\n\nTwo".replace("\n\n", "\n")
        );
        assert_eq!(html_to_text("a<br>b"), "a\nb");
    }

    #[test]
    fn attachment_names_cannot_escape_the_folder() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("/absolute/path.pdf"), "path.pdf");
        assert_eq!(safe_name("a:b.pdf"), "a_b.pdf");
        assert_eq!(safe_name("   "), "attachment");
    }
}
