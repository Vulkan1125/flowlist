//! Encode the library path and optional task id into a Windows toast's
//! `launch` argument.
//!
//! Windows passes the launch string to the executable as one command-line
//! token, so it cannot contain spaces or quotes. Hex keeps arbitrary paths
//! (including non-ASCII ones) in a single safe token.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub fn encode(root: &Path, task: Option<&str>) -> String {
    let mut raw = root.to_string_lossy().as_bytes().to_vec();
    if let Some(task) = task {
        raw.push(b'\n');
        raw.extend_from_slice(task.as_bytes());
    }
    let mut encoded = String::with_capacity(raw.len() * 2);
    for byte in raw {
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

pub fn decode(encoded: &str) -> Option<(PathBuf, Option<String>)> {
    let bytes = decode_hex(encoded)?;
    let text = String::from_utf8(bytes).ok()?;
    let (root, task) = match text.split_once('\n') {
        Some((root, task)) => (root, Some(task.to_string())),
        None => (text.as_str(), None),
    };
    if root.is_empty() {
        return None;
    }
    Some((PathBuf::from(root), task))
}

fn decode_hex(encoded: &str) -> Option<Vec<u8>> {
    if !encoded.len().is_multiple_of(2) {
        return None;
    }
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let high = hex_digit(bytes[index])?;
        let low = hex_digit(bytes[index + 1])?;
        decoded.push((high << 4) | low);
        index += 2;
    }
    Some(decoded)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};
    use std::path::PathBuf;

    #[test]
    fn a_path_and_task_round_trip() {
        let encoded = encode(&PathBuf::from(r"C:\Users\manu\Flowlist"), Some("01ABC"));
        let (root, task) = decode(&encoded).unwrap();
        assert_eq!(root, PathBuf::from(r"C:\Users\manu\Flowlist"));
        assert_eq!(task.as_deref(), Some("01ABC"));
    }

    #[test]
    fn a_path_without_a_task_round_trips() {
        let encoded = encode(&PathBuf::from("/tmp/flowlist"), None);
        let (root, task) = decode(&encoded).unwrap();
        assert_eq!(root, PathBuf::from("/tmp/flowlist"));
        assert!(task.is_none());
    }

    #[test]
    fn bad_payloads_are_rejected() {
        assert!(decode("abc").is_none());
        assert!(decode("zz").is_none());
        assert!(decode("").is_none());
    }

    #[test]
    fn a_unicode_path_round_trips() {
        let original = PathBuf::from("/tmp/naïve library");
        let encoded = encode(&original, Some("01ABC"));
        assert_eq!(decode(&encoded).unwrap().0, original);
    }
}
