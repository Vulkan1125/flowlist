//! A tiny text buffer with a cursor, used by every editable field.
//!
//! Indices are in characters so multi-byte input behaves. Rendering splits the
//! buffer into three runs (before / selection / after) so the caret and the
//! selection highlight land exactly where the text does.

#[derive(Clone, Debug, Default)]
pub struct TextBuffer {
    text: String,
    /// Caret position in characters.
    cursor: usize,
    /// Selection anchor in characters; equal to `cursor` when there is none.
    anchor: usize,
    /// Column remembered across a run of Up/Down presses. Short lines clamp
    /// the caret without losing the column the run started from.
    vertical_goal: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WordKind {
    Word,
    Space,
    Punct,
}

impl WordKind {
    fn of(ch: char) -> Self {
        if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
            Self::Word
        } else if ch.is_whitespace() {
            Self::Space
        } else {
            Self::Punct
        }
    }
}

impl TextBuffer {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.chars().count();
        Self {
            text,
            cursor,
            anchor: cursor,
            vertical_goal: None,
        }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn cursor_chars(&self) -> usize {
        self.text.chars().count()
    }

    /// Caret position in characters.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.cursor_chars();
        self.anchor = self.cursor;
        self.vertical_goal = None;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.anchor = 0;
        self.vertical_goal = None;
    }

    pub fn take(&mut self) -> String {
        let text = std::mem::take(&mut self.text);
        self.cursor = 0;
        self.anchor = 0;
        self.vertical_goal = None;
        text
    }

    fn byte_index(&self, char_index: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_index)
            .map(|(index, _)| index)
            .unwrap_or(self.text.len())
    }

    pub fn selection(&self) -> (usize, usize) {
        if self.cursor < self.anchor {
            (self.cursor, self.anchor)
        } else {
            (self.anchor, self.cursor)
        }
    }

    pub fn has_selection(&self) -> bool {
        self.cursor != self.anchor
    }

    pub fn delete_selection(&mut self) -> bool {
        if !self.has_selection() {
            return false;
        }
        let (start, end) = self.selection();
        let start_byte = self.byte_index(start);
        let end_byte = self.byte_index(end);
        self.text.replace_range(start_byte..end_byte, "");
        self.cursor = start;
        self.anchor = start;
        self.vertical_goal = None;
        true
    }

    pub fn insert(&mut self, ch: char) {
        self.delete_selection();
        let index = self.byte_index(self.cursor);
        self.text.insert(index, ch);
        self.cursor += 1;
        self.anchor = self.cursor;
        self.vertical_goal = None;
    }

    pub fn insert_str(&mut self, value: &str) {
        self.delete_selection();
        let index = self.byte_index(self.cursor);
        self.text.insert_str(index, value);
        self.cursor += value.chars().count();
        self.anchor = self.cursor;
        self.vertical_goal = None;
    }

    pub fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let index = self.byte_index(self.cursor - 1);
        self.text.remove(index);
        self.cursor -= 1;
        self.anchor = self.cursor;
        self.vertical_goal = None;
    }

    pub fn delete_forward(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.cursor >= self.cursor_chars() {
            return;
        }
        let index = self.byte_index(self.cursor);
        self.text.remove(index);
        self.vertical_goal = None;
    }

    pub fn move_left(&mut self, extend: bool) {
        self.cursor = self.cursor.saturating_sub(1);
        if !extend {
            self.anchor = self.cursor;
        }
        self.vertical_goal = None;
    }

    pub fn move_right(&mut self, extend: bool) {
        self.cursor = (self.cursor + 1).min(self.cursor_chars());
        if !extend {
            self.anchor = self.cursor;
        }
        self.vertical_goal = None;
    }

    pub fn home(&mut self, extend: bool) {
        self.cursor = 0;
        if !extend {
            self.anchor = 0;
        }
        self.vertical_goal = None;
    }

    pub fn end(&mut self, extend: bool) {
        self.cursor = self.cursor_chars();
        if !extend {
            self.anchor = self.cursor;
        }
        self.vertical_goal = None;
    }

    /// Move one logical line up, keeping the column the vertical run started
    /// from. On the first line this behaves like Home.
    pub fn move_line_up(&mut self, extend: bool) {
        let chars: Vec<char> = self.text.chars().collect();
        let (line_start, _) = self.line_bounds(&chars, self.cursor);
        let goal = self
            .vertical_goal
            .unwrap_or_else(|| self.cursor.saturating_sub(line_start));
        if line_start == 0 {
            self.cursor = 0;
        } else {
            let previous_end = line_start - 1;
            let previous_start = chars[..previous_end]
                .iter()
                .rposition(|ch| *ch == '\n')
                .map(|index| index + 1)
                .unwrap_or(0);
            self.cursor = previous_start + goal.min(previous_end - previous_start);
        }
        if !extend {
            self.anchor = self.cursor;
        }
        self.vertical_goal = Some(goal);
    }

    /// Move one logical line down, keeping the column the vertical run
    /// started from. On the last line this behaves like End.
    pub fn move_line_down(&mut self, extend: bool) {
        let chars: Vec<char> = self.text.chars().collect();
        let (line_start, line_end) = self.line_bounds(&chars, self.cursor);
        let goal = self
            .vertical_goal
            .unwrap_or_else(|| self.cursor.saturating_sub(line_start));
        if line_end >= chars.len() {
            self.cursor = chars.len();
        } else {
            let next_start = line_end + 1;
            let next_end = chars[next_start..]
                .iter()
                .position(|ch| *ch == '\n')
                .map(|index| next_start + index)
                .unwrap_or(chars.len());
            self.cursor = next_start + goal.min(next_end - next_start);
        }
        if !extend {
            self.anchor = self.cursor;
        }
        self.vertical_goal = Some(goal);
    }

    fn line_bounds(&self, chars: &[char], index: usize) -> (usize, usize) {
        let index = index.min(chars.len());
        let start = chars[..index]
            .iter()
            .rposition(|ch| *ch == '\n')
            .map(|position| position + 1)
            .unwrap_or(0);
        let end = chars[index..]
            .iter()
            .position(|ch| *ch == '\n')
            .map(|position| index + position)
            .unwrap_or(chars.len());
        (start, end)
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.cursor_chars();
        self.vertical_goal = None;
    }

    /// Select the word under a character index, the way a double-click does.
    /// A click on whitespace selects that run of whitespace; punctuation forms
    /// its own run so double-clicking a comma does not take the next word.
    pub fn select_word_at(&mut self, index: usize) {
        let chars: Vec<char> = self.text.chars().collect();
        if chars.is_empty() {
            self.anchor = 0;
            self.cursor = 0;
            return;
        }
        let index = index.min(chars.len() - 1);
        let kind = WordKind::of(chars[index]);
        let mut start = index;
        while start > 0 && WordKind::of(chars[start - 1]) == kind {
            start -= 1;
        }
        let mut end = index + 1;
        while end < chars.len() && WordKind::of(chars[end]) == kind {
            end += 1;
        }
        self.anchor = start;
        self.cursor = end;
        self.vertical_goal = None;
    }

    /// Put the caret at a character index, clamped to the text. `extend`
    /// keeps the old anchor, which turns a mouse drag into a selection.
    pub fn set_cursor(&mut self, index: usize, extend: bool) {
        self.cursor = index.min(self.cursor_chars());
        if !extend {
            self.anchor = self.cursor;
        }
        self.vertical_goal = None;
    }

    pub fn move_word_left(&mut self, extend: bool) {
        let chars: Vec<char> = self.text.chars().collect();
        let mut index = self.cursor;
        while index > 0 && chars[index - 1].is_whitespace() {
            index -= 1;
        }
        while index > 0 && !chars[index - 1].is_whitespace() {
            index -= 1;
        }
        self.cursor = index;
        if !extend {
            self.anchor = index;
        }
        self.vertical_goal = None;
    }

    pub fn move_word_right(&mut self, extend: bool) {
        let chars: Vec<char> = self.text.chars().collect();
        let mut index = self.cursor;
        while index < chars.len() && !chars[index].is_whitespace() {
            index += 1;
        }
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        self.cursor = index;
        if !extend {
            self.anchor = index;
        }
        self.vertical_goal = None;
    }

    pub fn selected_text(&self) -> String {
        let (start, end) = self.selection();
        self.text.chars().skip(start).take(end - start).collect()
    }

    /// Multi-line helper: insert a newline at the caret.
    pub fn newline(&mut self) {
        self.insert('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_cursor_clamps_and_can_extend_a_selection() {
        let mut buffer = TextBuffer::new("hello");
        buffer.set_cursor(2, false);
        assert_eq!(buffer.cursor(), 2);
        assert!(!buffer.has_selection());
        buffer.set_cursor(4, true);
        assert_eq!(buffer.selection(), (2, 4));
        buffer.set_cursor(99, false);
        assert_eq!(buffer.cursor(), 5);
        assert!(!buffer.has_selection());
    }

    #[test]
    fn up_and_down_move_one_line_at_a_time() {
        let mut buffer = TextBuffer::new("abc\ndefgh\nij\nklmnop");
        buffer.set_cursor(1, false);
        buffer.move_line_down(false);
        assert_eq!(buffer.cursor(), 5);
        buffer.move_line_down(false);
        assert_eq!(buffer.cursor(), 11);
        buffer.move_line_down(false);
        assert_eq!(buffer.cursor(), 14);
        buffer.move_line_down(false);
        assert_eq!(buffer.cursor(), 19);
        buffer.move_line_up(false);
        assert_eq!(buffer.cursor(), 11);
        buffer.move_line_up(false);
        assert_eq!(buffer.cursor(), 5);
        buffer.move_line_up(false);
        assert_eq!(buffer.cursor(), 1);
        buffer.move_line_up(false);
        assert_eq!(buffer.cursor(), 0);
    }

    #[test]
    fn a_short_line_does_not_lose_the_vertical_column() {
        let mut buffer = TextBuffer::new("abcdef\n\nxyz");
        buffer.set_cursor(5, false);
        buffer.move_line_down(false);
        assert_eq!(buffer.cursor(), 7);
        buffer.move_line_down(false);
        assert_eq!(buffer.cursor(), 11);
        buffer.move_line_up(false);
        assert_eq!(buffer.cursor(), 7);
        buffer.move_line_up(false);
        assert_eq!(buffer.cursor(), 5);
    }

    #[test]
    fn shift_arrows_extend_a_line_selection() {
        let mut buffer = TextBuffer::new("abc\ndef");
        buffer.set_cursor(1, false);
        buffer.move_line_down(true);
        assert_eq!(buffer.selection(), (1, 5));
    }

    #[test]
    fn select_word_at_covers_words_and_punctuation() {
        let mut buffer = TextBuffer::new("Buy milk, then rest");
        buffer.select_word_at(1);
        assert_eq!(buffer.selected_text(), "Buy");
        buffer.select_word_at(5);
        assert_eq!(buffer.selected_text(), "milk");
        buffer.select_word_at(8);
        assert_eq!(buffer.selected_text(), ",");
        buffer.select_word_at(9);
        assert_eq!(buffer.selected_text(), " ");
        buffer.select_word_at(999);
        assert_eq!(buffer.selected_text(), "rest");
    }

    #[test]
    fn select_word_at_handles_empty_text() {
        let mut buffer = TextBuffer::empty();
        buffer.select_word_at(3);
        assert_eq!(buffer.selection(), (0, 0));
    }
}
