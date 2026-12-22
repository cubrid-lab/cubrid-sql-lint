//! Converts byte offsets into one-based line and column numbers.
//!
//! Lines end at LF; a CR directly before an LF belongs to the line ending and
//! is never counted as a column. A lone CR is an ordinary character. Columns
//! count Unicode scalar values, so a three-byte Korean letter is one column.
//! A UTF-8 byte order mark at the start of the input is not counted.
//! Offsets inside the text are clamped to the nearest earlier character
//! boundary.

/// A one-based line and column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// Precomputed line starts for one source text.
#[derive(Clone, Debug)]
pub struct LineIndex<'s> {
    source: &'s str,
    line_starts: Vec<usize>,
}

impl<'s> LineIndex<'s> {
    pub fn new(source: &'s str) -> Self {
        let mut line_starts = vec![if source.starts_with('\u{feff}') { 3 } else { 0 }];
        line_starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
        Self {
            source,
            line_starts,
        }
    }

    /// The position of byte `offset`; offsets past the end map to the end.
    pub fn position(&self, offset: usize) -> Position {
        let mut offset = offset.min(self.source.len());
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_starts.partition_point(|&s| s <= offset).max(1) - 1;
        let start = self.line_starts[line].min(offset);
        let mut text = &self.source[start..offset];
        // The CR of a CRLF line ending is not a column.
        if text.ends_with('\r') && self.source[offset..].starts_with('\n') {
            text = &text[..text.len() - 1];
        }
        Position {
            line: line + 1,
            column: text.chars().count() + 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lf_crlf_and_multibyte() {
        let src = "ab\r\n이름 x\nz";
        let idx = LineIndex::new(src);
        assert_eq!(idx.position(0), Position { line: 1, column: 1 });
        assert_eq!(idx.position(2), Position { line: 1, column: 3 });
        assert_eq!(idx.position(3), Position { line: 1, column: 3 });
        assert_eq!(idx.position(4), Position { line: 2, column: 1 });
        let x = src.find('x').unwrap();
        assert_eq!(idx.position(x), Position { line: 2, column: 4 });
        assert_eq!(idx.position(src.len()), Position { line: 3, column: 2 });
    }

    #[test]
    fn bom_and_lone_cr() {
        let idx = LineIndex::new("\u{feff}a\rb");
        assert_eq!(idx.position(3), Position { line: 1, column: 1 });
        assert_eq!(idx.position(5), Position { line: 1, column: 3 });
    }

    #[test]
    fn offsets_inside_a_character_clamp() {
        let idx = LineIndex::new("이름");
        assert_eq!(idx.position(1), Position { line: 1, column: 1 });
        assert_eq!(idx.position(99), Position { line: 1, column: 3 });
    }
}
