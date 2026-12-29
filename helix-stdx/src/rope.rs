//! Functions and types for working with [RopeSlice]
use std::fmt;
use std::ops::{Bound, RangeBounds};

pub use regex_cursor::engines::meta::{Builder as RegexBuilder, Regex};
pub use regex_cursor::regex_automata::util::syntax::Config;
use regex_cursor::{Input as RegexInput, RopeyCursor};
use ropey::iter::Chunks;
use ropey::RopeSlice;
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

/// Additional utility functions for [RopeSlice]
pub trait RopeSliceExt<'a>: Sized {
    fn ends_with(self, text: &str) -> bool;
    fn starts_with(self, text: &str) -> bool;
    #[must_use]
    fn regex_input(self) -> RegexInput<RopeyCursor<'a>>;
    #[must_use]
    fn regex_input_at_bytes<R: RangeBounds<usize>>(
        self,
        byte_range: R,
    ) -> RegexInput<RopeyCursor<'a>>;
    #[must_use]
    fn regex_input_at<R: RangeBounds<usize>>(self, char_range: R) -> RegexInput<RopeyCursor<'a>>;
    fn first_non_whitespace_char(self) -> Option<usize>;
    fn last_non_whitespace_char(self) -> Option<usize>;
    /// Finds the closest byte index not exceeding `byte_idx` which lies on a character boundary.
    ///
    /// If `byte_idx` already lies on a character boundary then it is returned as-is. When
    /// `byte_idx` lies between two character boundaries, this function returns the byte index of
    /// the lesser / earlier / left-hand-side boundary.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("⌚"); // three bytes: e2 8c 9a
    /// assert_eq!(text.floor_char_boundary(0), 0);
    /// assert_eq!(text.floor_char_boundary(1), 0);
    /// assert_eq!(text.floor_char_boundary(2), 0);
    /// assert_eq!(text.floor_char_boundary(3), 3);
    /// ```
    fn floor_char_boundary(self, byte_idx: usize) -> usize;
    /// Finds the closest byte index not below `byte_idx` which lies on a character boundary.
    ///
    /// If `byte_idx` already lies on a character boundary then it is returned as-is. When
    /// `byte_idx` lies between two character boundaries, this function returns the byte index of
    /// the greater / later / right-hand-side boundary.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("⌚"); // three bytes: e2 8c 9a
    /// assert_eq!(text.ceil_char_boundary(0), 0);
    /// assert_eq!(text.ceil_char_boundary(1), 3);
    /// assert_eq!(text.ceil_char_boundary(2), 3);
    /// assert_eq!(text.ceil_char_boundary(3), 3);
    /// ```
    fn ceil_char_boundary(self, byte_idx: usize) -> usize;
    /// Checks whether the given `byte_idx` lies on a character boundary.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("⌚"); // three bytes: e2 8c 9a
    /// assert!(text.is_char_boundary(0));
    /// assert!(!text.is_char_boundary(1));
    /// assert!(!text.is_char_boundary(2));
    /// assert!(text.is_char_boundary(3));
    /// ```
    #[allow(clippy::wrong_self_convention)]
    fn is_char_boundary(self, byte_idx: usize) -> bool;
    /// Finds the closest byte index not exceeding `byte_idx` which lies on a grapheme cluster
    /// boundary.
    ///
    /// If `byte_idx` already lies on a grapheme cluster boundary then it is returned as-is. When
    /// `byte_idx` lies between two grapheme cluster boundaries, this function returns the byte
    /// index of the lesser / earlier / left-hand-side boundary.
    ///
    /// `byte_idx` does not need to be aligned to a character boundary.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("\r\n"); // U+000D U+000A, hex: 0d 0a
    /// assert_eq!(text.floor_grapheme_boundary(0), 0);
    /// assert_eq!(text.floor_grapheme_boundary(1), 0);
    /// assert_eq!(text.floor_grapheme_boundary(2), 2);
    /// ```
    fn floor_grapheme_boundary(self, byte_idx: usize) -> usize;
    /// Finds the closest byte index not exceeding `byte_idx` which lies on a grapheme cluster
    /// boundary.
    ///
    /// If `byte_idx` already lies on a grapheme cluster boundary then it is returned as-is. When
    /// `byte_idx` lies between two grapheme cluster boundaries, this function returns the byte
    /// index of the greater / later / right-hand-side boundary.
    ///
    /// `byte_idx` does not need to be aligned to a character boundary.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("\r\n"); // U+000D U+000A, hex: 0d 0a
    /// assert_eq!(text.ceil_grapheme_boundary(0), 0);
    /// assert_eq!(text.ceil_grapheme_boundary(1), 2);
    /// assert_eq!(text.ceil_grapheme_boundary(2), 2);
    /// ```
    fn ceil_grapheme_boundary(self, byte_idx: usize) -> usize;
    /// Checks whether the `byte_idx` lies on a grapheme cluster boundary.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("\r\n"); // U+000D U+000A, hex: 0d 0a
    /// assert!(text.is_grapheme_boundary(0));
    /// assert!(!text.is_grapheme_boundary(1));
    /// assert!(text.is_grapheme_boundary(2));
    /// ```
    #[allow(clippy::wrong_self_convention)]
    fn is_grapheme_boundary(self, byte_idx: usize) -> bool;
    /// Returns an iterator over the grapheme clusters in the slice.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("😶‍🌫️🏴‍☠️🖼️");
    /// let graphemes: Vec<_> = text.graphemes().collect();
    /// assert_eq!(graphemes.as_slice(), &["😶‍🌫️", "🏴‍☠️", "🖼️"]);
    /// ```
    #[inline]
    #[must_use]
    fn graphemes(self) -> RopeGraphemes<'a> {
        self.graphemes_at(0)
    }
    /// Returns an iterator over the grapheme clusters in the slice, reversed.
    ///
    /// The returned iterator starts at the end of the slice and ends at the beginning of the
    /// slice.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::RopeSlice;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = RopeSlice::from("😶‍🌫️🏴‍☠️🖼️");
    /// let graphemes: Vec<_> = text.graphemes_rev().collect();
    /// assert_eq!(graphemes.as_slice(), &["🖼️", "🏴‍☠️", "😶‍🌫️"]);
    /// ```
    #[must_use]
    fn graphemes_rev(self) -> RopeGraphemes<'a>;
    /// Returns an iterator over the grapheme clusters in the slice at the given byte index.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::Rope;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = Rope::from_str("😶‍🌫️🏴‍☠️🖼️");
    /// // 14 is the byte index of the pirate flag's starting cluster boundary.
    /// let graphemes: Vec<_> = text.slice(..).graphemes_at(14).collect();
    /// assert_eq!(graphemes.as_slice(), &["🏴‍☠️", "🖼️"]);
    /// // 27 is the byte index of the pirate flag's ending cluster boundary.
    /// let graphemes: Vec<_> = text.slice(..).graphemes_at(27).reversed().collect();
    /// assert_eq!(graphemes.as_slice(), &["🏴‍☠️", "😶‍🌫️"]);
    /// ```
    #[must_use]
    fn graphemes_at(self, byte_idx: usize) -> RopeGraphemes<'a>;
    /// Returns an iterator over the grapheme clusters in a rope and the byte index where each
    /// grapheme cluster starts.
    ///
    /// Same as `grapheme_indices_at(0)`.
    #[inline]
    #[must_use]
    fn grapheme_indices(self) -> RopeGraphemeIndices<'a> {
        self.grapheme_indices_at(0)
    }
    /// Returns an iterator over the grapheme clusters in a rope and the byte index where each
    /// grapheme cluster starts.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::Rope;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = Rope::from_str("😶‍🌫️🏴‍☠️🖼️");
    /// let slice = text.slice(..);
    /// let graphemes: Vec<_> = slice.grapheme_indices_at(0).collect();
    /// assert_eq!(
    ///   graphemes.as_slice(),
    ///   &[(0, "😶‍🌫️".into()), (14, "🏴‍☠️".into()), (27, "🖼️".into())]
    /// );
    /// let graphemes: Vec<_> = slice.grapheme_indices_at(slice.len_bytes()).reversed().collect();
    /// assert_eq!(
    ///   graphemes.as_slice(),
    ///   &[(27, "🖼️".into()), (14, "🏴‍☠️".into()), (0, "😶‍🌫️".into())]
    /// );
    /// ```
    #[must_use]
    fn grapheme_indices_at(self, byte_idx: usize) -> RopeGraphemeIndices<'a>;
    /// Finds the byte index of the next grapheme boundary after `byte_idx`.
    ///
    /// If the byte index lies on the last grapheme cluster in the slice then this function
    /// returns `RopeSlice::len_bytes`.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::Rope;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = Rope::from_str("😶‍🌫️🏴‍☠️🖼️");
    /// let slice = text.slice(..);
    /// let mut byte_idx = 0;
    /// assert_eq!(slice.graphemes_at(byte_idx).next(), Some("😶‍🌫️".into()));
    /// byte_idx = slice.next_grapheme_boundary(byte_idx);
    /// assert_eq!(slice.graphemes_at(byte_idx).next(), Some("🏴‍☠️".into()));
    ///
    /// // If `byte_idx` does not lie on a character or grapheme boundary then this function is
    /// // functionally the same as `ceil_grapheme_boundary`.
    /// assert_eq!(slice.next_grapheme_boundary(byte_idx - 1), byte_idx);
    /// assert_eq!(slice.next_grapheme_boundary(byte_idx - 2), byte_idx);
    /// assert_eq!(slice.next_grapheme_boundary(byte_idx + 1), slice.next_grapheme_boundary(byte_idx));
    /// assert_eq!(slice.next_grapheme_boundary(byte_idx + 2), slice.next_grapheme_boundary(byte_idx));
    ///
    /// byte_idx = slice.next_grapheme_boundary(byte_idx);
    /// assert_eq!(slice.graphemes_at(byte_idx).next(), Some("🖼️".into()));
    /// byte_idx = slice.next_grapheme_boundary(byte_idx);
    /// assert_eq!(slice.graphemes_at(byte_idx).next(), None);
    /// assert_eq!(byte_idx, slice.len_bytes());
    /// ```
    fn next_grapheme_boundary(self, byte_idx: usize) -> usize {
        self.nth_next_grapheme_boundary(byte_idx, 1)
    }
    /// Finds the byte index of the `n`th grapheme cluster after the given `byte_idx`.
    ///
    /// If there are fewer than `n` grapheme clusters after `byte_idx` in the rope then this
    /// function returns `RopeSlice::len_bytes`.
    ///
    /// This is functionally equivalent to calling `next_grapheme_boundary` `n` times but is more
    /// efficient.
    fn nth_next_grapheme_boundary(self, byte_idx: usize, n: usize) -> usize;
    /// Finds the byte index of the previous grapheme boundary before `byte_idx`.
    ///
    /// If the byte index lies on the first grapheme cluster in the slice then this function
    /// returns zero.
    ///
    /// # Example
    ///
    /// ```
    /// # use ropey::Rope;
    /// # use helix_stdx::rope::RopeSliceExt;
    /// let text = Rope::from_str("😶‍🌫️🏴‍☠️🖼️");
    /// let slice = text.slice(..);
    /// let mut byte_idx = text.len_bytes();
    /// assert_eq!(slice.graphemes_at(byte_idx).prev(), Some("🖼️".into()));
    /// byte_idx = slice.prev_grapheme_boundary(byte_idx);
    /// assert_eq!(slice.graphemes_at(byte_idx).prev(), Some("🏴‍☠️".into()));
    ///
    /// // If `byte_idx` does not lie on a character or grapheme boundary then this function is
    /// // functionally the same as `floor_grapheme_boundary`.
    /// assert_eq!(slice.prev_grapheme_boundary(byte_idx + 1), byte_idx);
    /// assert_eq!(slice.prev_grapheme_boundary(byte_idx + 2), byte_idx);
    /// assert_eq!(slice.prev_grapheme_boundary(byte_idx - 1), slice.prev_grapheme_boundary(byte_idx));
    /// assert_eq!(slice.prev_grapheme_boundary(byte_idx - 2), slice.prev_grapheme_boundary(byte_idx));
    ///
    /// byte_idx = slice.prev_grapheme_boundary(byte_idx);
    /// assert_eq!(slice.graphemes_at(byte_idx).prev(), Some("😶‍🌫️".into()));
    /// byte_idx = slice.prev_grapheme_boundary(byte_idx);
    /// assert_eq!(slice.graphemes_at(byte_idx).prev(), None);
    /// assert_eq!(byte_idx, 0);
    /// ```
    fn prev_grapheme_boundary(self, byte_idx: usize) -> usize {
        self.nth_prev_grapheme_boundary(byte_idx, 1)
    }
    /// Finds the byte index of the `n`th grapheme cluster before the given `byte_idx`.
    ///
    /// If there are fewer than `n` grapheme clusters before `byte_idx` in the rope then this
    /// function returns zero.
    ///
    /// This is functionally equivalent to calling `prev_grapheme_boundary` `n` times but is more
    /// efficient.
    fn nth_prev_grapheme_boundary(self, byte_idx: usize, n: usize) -> usize;
}

impl<'a> RopeSliceExt<'a> for RopeSlice<'a> {
    fn ends_with(self, text: &str) -> bool {
        let len = self.len_bytes();
        if len < text.len() {
            return false;
        }
        self.get_byte_slice(len - text.len()..)
            .is_some_and(|end| end == text)
    }

    fn starts_with(self, text: &str) -> bool {
        let len = self.len_bytes();
        if len < text.len() {
            return false;
        }
        self.get_byte_slice(..text.len())
            .is_some_and(|start| start == text)
    }

    fn regex_input(self) -> RegexInput<RopeyCursor<'a>> {
        RegexInput::new(self)
    }

    fn regex_input_at<R: RangeBounds<usize>>(self, char_range: R) -> RegexInput<RopeyCursor<'a>> {
        let start_bound = match char_range.start_bound() {
            Bound::Included(&val) => Bound::Included(self.char_to_byte(val)),
            Bound::Excluded(&val) => Bound::Excluded(self.char_to_byte(val)),
            Bound::Unbounded => Bound::Unbounded,
        };
        let end_bound = match char_range.end_bound() {
            Bound::Included(&val) => Bound::Included(self.char_to_byte(val)),
            Bound::Excluded(&val) => Bound::Excluded(self.char_to_byte(val)),
            Bound::Unbounded => Bound::Unbounded,
        };
        self.regex_input_at_bytes((start_bound, end_bound))
    }
    fn regex_input_at_bytes<R: RangeBounds<usize>>(
        self,
        byte_range: R,
    ) -> RegexInput<RopeyCursor<'a>> {
        let input = match byte_range.start_bound() {
            Bound::Included(&pos) | Bound::Excluded(&pos) => {
                RegexInput::new(RopeyCursor::at(self, pos))
            }
            Bound::Unbounded => RegexInput::new(self),
        };
        input.range(byte_range)
    }
    fn first_non_whitespace_char(self) -> Option<usize> {
        self.chars().position(|ch| !ch.is_whitespace())
    }
    fn last_non_whitespace_char(self) -> Option<usize> {
        self.chars_at(self.len_chars())
            .reversed()
            .position(|ch| !ch.is_whitespace())
            .map(|pos| self.len_chars() - pos - 1)
    }

    // These three are adapted from std:

    fn floor_char_boundary(self, byte_idx: usize) -> usize {
        if byte_idx >= self.len_bytes() {
            self.len_bytes()
        } else {
            let offset = self
                .bytes_at(byte_idx + 1)
                .reversed()
                .take(4)
                .position(is_utf8_char_boundary)
                // A char can only be four bytes long so we are guaranteed to find a boundary.
                .unwrap();

            byte_idx - offset
        }
    }

    fn ceil_char_boundary(self, byte_idx: usize) -> usize {
        if byte_idx > self.len_bytes() {
            self.len_bytes()
        } else {
            let upper_bound = self.len_bytes().min(byte_idx + 4);
            self.bytes_at(byte_idx)
                .position(is_utf8_char_boundary)
                .map_or(upper_bound, |pos| pos + byte_idx)
        }
    }

    fn is_char_boundary(self, byte_idx: usize) -> bool {
        if byte_idx == 0 {
            return true;
        }

        if byte_idx >= self.len_bytes() {
            byte_idx == self.len_bytes()
        } else {
            is_utf8_char_boundary(self.bytes_at(byte_idx).next().unwrap())
        }
    }

    fn floor_grapheme_boundary(self, mut byte_idx: usize) -> usize {
        let len = self.len_bytes();
        if byte_idx >= len {
            return len;
        }
        if byte_idx == 0 {
            return 0;
        }

        let (mut chunk, mut chunk_byte_idx, _, _) = self.chunk_at_byte(byte_idx);
        let local_idx = byte_idx - chunk_byte_idx;
        let bytes = chunk.as_bytes();
        let after = bytes[local_idx];

        // In UAX #29, every ASCII byte is a single scalar value in {Any, CR, LF, Control}.
        // Between two adjacent ASCII bytes there is a grapheme boundary iff they are not `\r\n`
        // (GB3/GB4/GB5/GB999). Before `\r`, GB5 also guarantees a boundary regardless of context.
        if after.is_ascii() {
            let before = if local_idx > 0 {
                bytes[local_idx - 1]
            } else {
                let prev_chunk = self.chunk_at_byte(byte_idx - 1).0;
                prev_chunk.as_bytes()[prev_chunk.len() - 1]
            };
            if before.is_ascii() {
                return if before == b'\r' && after == b'\n' {
                    byte_idx - 1
                } else {
                    byte_idx
                };
            }
        }

        // Advance to the end of the char containing `byte_idx` within `chunk` (a UTF-8 scalar
        // value never spans rope chunks).
        let mut next_local = local_idx + 1;
        while next_local < bytes.len() && !is_utf8_char_boundary(bytes[next_local]) {
            next_local += 1;
        }
        byte_idx = chunk_byte_idx + next_local;

        let mut cursor = GraphemeCursor::new(byte_idx, len, true);

        loop {
            match cursor.prev_boundary(chunk, chunk_byte_idx) {
                Ok(None) => return 0,
                Ok(Some(boundary)) => return boundary,
                Err(GraphemeIncomplete::PrevChunk) => {
                    let (ch, ch_byte_idx, _, _) = self.chunk_at_byte(chunk_byte_idx - 1);
                    chunk = ch;
                    chunk_byte_idx = ch_byte_idx;
                }
                Err(GraphemeIncomplete::PreContext(n)) => {
                    let ctx_chunk = self.chunk_at_byte(n - 1).0;
                    cursor.provide_context(ctx_chunk, n - ctx_chunk.len());
                }
                _ => unreachable!(),
            }
        }
    }

    fn ceil_grapheme_boundary(self, mut byte_idx: usize) -> usize {
        let len = self.len_bytes();
        if byte_idx >= len {
            return len;
        }
        if byte_idx == 0 {
            return 0;
        }

        let (mut chunk, mut chunk_byte_idx, _, _) = self.chunk_at_byte(byte_idx);
        let local_idx = byte_idx - chunk_byte_idx;
        let bytes = chunk.as_bytes();
        let after = bytes[local_idx];

        // Between two ASCII bytes, only `\r\n` suppresses a boundary, and GB4 guarantees a
        // boundary immediately after `\n`.
        if after.is_ascii() {
            let before = if local_idx > 0 {
                bytes[local_idx - 1]
            } else {
                let prev_chunk = self.chunk_at_byte(byte_idx - 1).0;
                prev_chunk.as_bytes()[prev_chunk.len() - 1]
            };
            if before.is_ascii() {
                return if before == b'\r' && after == b'\n' {
                    byte_idx + 1
                } else {
                    byte_idx
                };
            }
        }

        // Step to the start of the char containing `byte_idx - 1`.
        if local_idx > 0 {
            let mut prev_local = local_idx - 1;
            while !is_utf8_char_boundary(bytes[prev_local]) {
                prev_local -= 1;
            }
            byte_idx = chunk_byte_idx + prev_local;
        } else {
            let (prev_chunk, prev_byte_idx, _, _) = self.chunk_at_byte(byte_idx - 1);
            let prev_bytes = prev_chunk.as_bytes();
            let mut prev_local = prev_bytes.len() - 1;
            while !is_utf8_char_boundary(prev_bytes[prev_local]) {
                prev_local -= 1;
            }
            chunk = prev_chunk;
            chunk_byte_idx = prev_byte_idx;
            byte_idx = chunk_byte_idx + prev_local;
        }

        let mut cursor = GraphemeCursor::new(byte_idx, len, true);

        loop {
            match cursor.next_boundary(chunk, chunk_byte_idx) {
                Ok(None) => return len,
                Ok(Some(boundary)) => return boundary,
                Err(GraphemeIncomplete::NextChunk) => {
                    chunk_byte_idx += chunk.len();
                    chunk = self.chunk_at_byte(chunk_byte_idx).0;
                }
                Err(GraphemeIncomplete::PreContext(n)) => {
                    let ctx_chunk = self.chunk_at_byte(n - 1).0;
                    cursor.provide_context(ctx_chunk, n - ctx_chunk.len());
                }
                _ => unreachable!(),
            }
        }
    }

    fn is_grapheme_boundary(self, byte_idx: usize) -> bool {
        let len = self.len_bytes();
        if byte_idx == 0 {
            return true;
        }
        if byte_idx >= len {
            return byte_idx == len;
        }

        let (chunk, chunk_byte_idx, _, _) = self.chunk_at_byte(byte_idx);
        let local_idx = byte_idx - chunk_byte_idx;
        let bytes = chunk.as_bytes();
        let after = bytes[local_idx];

        // The byte must lie on a character boundary to lie on a grapheme cluster boundary.
        if !is_utf8_char_boundary(after) {
            return false;
        }

        if after.is_ascii() {
            let before = if local_idx > 0 {
                bytes[local_idx - 1]
            } else {
                let prev_chunk = self.chunk_at_byte(byte_idx - 1).0;
                prev_chunk.as_bytes()[prev_chunk.len() - 1]
            };
            if before.is_ascii() {
                return !(before == b'\r' && after == b'\n');
            }
        }

        let mut cursor = GraphemeCursor::new(byte_idx, len, true);

        loop {
            match cursor.is_boundary(chunk, chunk_byte_idx) {
                Ok(n) => return n,
                Err(GraphemeIncomplete::PreContext(n)) => {
                    let (ctx_chunk, ctx_byte_start, _, _) = self.chunk_at_byte(n - 1);
                    cursor.provide_context(ctx_chunk, ctx_byte_start);
                }
                Err(_) => unreachable!(),
            }
        }
    }

    fn graphemes_rev(self) -> RopeGraphemes<'a> {
        self.graphemes_at(self.len_bytes()).reversed()
    }

    fn graphemes_at(self, byte_idx: usize) -> RopeGraphemes<'a> {
        // Bounds check
        assert!(byte_idx <= self.len_bytes());

        let (mut chunks, chunk_byte_idx, _, _) = self.chunks_at_byte(byte_idx);
        let current_chunk = chunks.next().unwrap_or("");

        RopeGraphemes {
            text: self,
            chunks,
            current_chunk,
            chunk_byte_idx,
            byte_idx,
            cursor: GraphemeCursor::new(byte_idx, self.len_bytes(), true),
            is_reversed: false,
        }
    }

    fn grapheme_indices_at(self, byte_idx: usize) -> RopeGraphemeIndices<'a> {
        // Bounds check
        assert!(byte_idx <= self.len_bytes());
        RopeGraphemeIndices {
            front_offset: byte_idx,
            iter: self.graphemes_at(byte_idx),
            is_reversed: false,
        }
    }

    fn nth_next_grapheme_boundary(self, mut byte_idx: usize, mut n: usize) -> usize {
        let len = self.len_bytes();
        // Bounds check
        assert!(byte_idx <= len);
        if byte_idx == len {
            return len;
        }

        // Get the chunk with our byte index in it and align to a char boundary within the chunk.
        let (mut chunk, mut chunk_byte_idx, _, _) = self.chunk_at_byte(byte_idx);
        let mut local_idx = byte_idx - chunk_byte_idx;
        let init_bytes = chunk.as_bytes();
        while !is_utf8_char_boundary(init_bytes[local_idx]) {
            local_idx -= 1;
        }
        if n == 0 {
            return chunk_byte_idx + local_idx;
        }

        // Fast-path runs of ASCII bytes directly on rope chunks.
        'ascii: loop {
            let bytes = chunk.as_bytes();
            while n > 0 && local_idx < bytes.len() {
                let b0 = bytes[local_idx];
                if local_idx + 1 < bytes.len() {
                    let b1 = bytes[local_idx + 1];
                    if (b0 | b1) >= 0x80 {
                        break 'ascii;
                    }
                    local_idx += 1 + usize::from(b0 == b'\r' && b1 == b'\n');
                    n -= 1;
                } else {
                    if !b0.is_ascii() {
                        break 'ascii;
                    }
                    let next_chunk_start = chunk_byte_idx + bytes.len();
                    if next_chunk_start == len {
                        return len;
                    }
                    let next_chunk = self.chunk_at_byte(next_chunk_start).0;
                    let b1 = next_chunk.as_bytes()[0];
                    if !b1.is_ascii() {
                        break 'ascii;
                    }
                    chunk = next_chunk;
                    chunk_byte_idx = next_chunk_start;
                    local_idx = usize::from(b0 == b'\r' && b1 == b'\n');
                    n -= 1;
                    continue 'ascii;
                }
            }
            if n == 0 {
                return chunk_byte_idx + local_idx;
            }
            let next_chunk_start = chunk_byte_idx + bytes.len();
            if next_chunk_start == len {
                return len;
            }
            chunk = self.chunk_at_byte(next_chunk_start).0;
            chunk_byte_idx = next_chunk_start;
            local_idx = 0;
        }

        byte_idx = chunk_byte_idx + local_idx;

        // Set up the grapheme cursor for the non-ASCII fallback.
        let mut gc = GraphemeCursor::new(byte_idx, len, true);

        // Find the remaining nth next grapheme cluster boundary.
        for _ in 0..n {
            loop {
                match gc.next_boundary(chunk, chunk_byte_idx) {
                    Ok(None) => return len,
                    Ok(Some(boundary)) => {
                        byte_idx = boundary;
                        break;
                    }
                    Err(GraphemeIncomplete::NextChunk) => {
                        chunk_byte_idx += chunk.len();
                        let (a, _, _, _) = self.chunk_at_byte(chunk_byte_idx);
                        chunk = a;
                    }
                    Err(GraphemeIncomplete::PreContext(n)) => {
                        let ctx_chunk = self.chunk_at_byte(n - 1).0;
                        gc.provide_context(ctx_chunk, n - ctx_chunk.len());
                    }
                    _ => unreachable!(),
                }
            }
        }

        byte_idx
    }

    fn nth_prev_grapheme_boundary(self, mut byte_idx: usize, mut n: usize) -> usize {
        let len = self.len_bytes();
        // Bounds check
        assert!(byte_idx <= len);
        if byte_idx == 0 {
            return 0;
        }

        // Get the chunk with our byte index in it and align to a char boundary within the chunk.
        let (mut chunk, mut chunk_byte_idx, _, _) = self.chunk_at_byte(byte_idx);
        let mut local_idx = byte_idx - chunk_byte_idx;
        let init_bytes = chunk.as_bytes();
        while local_idx < init_bytes.len() && !is_utf8_char_boundary(init_bytes[local_idx]) {
            local_idx += 1;
        }
        if n == 0 {
            return chunk_byte_idx + local_idx;
        }

        // Fast-path runs of ASCII bytes directly on rope chunks.
        'ascii: loop {
            if local_idx == 0 {
                if chunk_byte_idx == 0 {
                    return 0;
                }
                let (prev_chunk, prev_start, _, _) = self.chunk_at_byte(chunk_byte_idx - 1);
                chunk = prev_chunk;
                chunk_byte_idx = prev_start;
                local_idx = chunk.len();
            }
            let bytes = chunk.as_bytes();
            while n > 0 && local_idx > 0 {
                if local_idx >= 2 {
                    let b_prev = bytes[local_idx - 1];
                    let b_prev2 = bytes[local_idx - 2];
                    if (b_prev | b_prev2) >= 0x80 {
                        break 'ascii;
                    }
                    local_idx -= 1 + usize::from(b_prev2 == b'\r' && b_prev == b'\n');
                    n -= 1;
                } else {
                    let b_prev = bytes[0];
                    if !b_prev.is_ascii() {
                        break 'ascii;
                    }
                    if chunk_byte_idx == 0 {
                        return 0;
                    }
                    let (prev_chunk, prev_start, _, _) = self.chunk_at_byte(chunk_byte_idx - 1);
                    let b_prev2 = prev_chunk.as_bytes()[prev_chunk.len() - 1];
                    if !b_prev2.is_ascii() {
                        break 'ascii;
                    }
                    chunk = prev_chunk;
                    chunk_byte_idx = prev_start;
                    local_idx = chunk.len() - usize::from(b_prev2 == b'\r' && b_prev == b'\n');
                    n -= 1;
                    continue 'ascii;
                }
            }
            if n == 0 {
                return chunk_byte_idx + local_idx;
            }
        }

        byte_idx = chunk_byte_idx + local_idx;

        // Set up the grapheme cursor for the non-ASCII fallback.
        let mut gc = GraphemeCursor::new(byte_idx, len, true);

        for _ in 0..n {
            loop {
                match gc.prev_boundary(chunk, chunk_byte_idx) {
                    Ok(None) => return 0,
                    Ok(Some(boundary)) => {
                        byte_idx = boundary;
                        break;
                    }
                    Err(GraphemeIncomplete::PrevChunk) => {
                        let (a, b, _, _) = self.chunk_at_byte(chunk_byte_idx - 1);
                        chunk = a;
                        chunk_byte_idx = b;
                    }
                    Err(GraphemeIncomplete::PreContext(n)) => {
                        let ctx_chunk = self.chunk_at_byte(n - 1).0;
                        gc.provide_context(ctx_chunk, n - ctx_chunk.len());
                    }
                    _ => unreachable!(),
                }
            }
        }

        byte_idx
    }
}

// copied from std
#[inline]
const fn is_utf8_char_boundary(b: u8) -> bool {
    // This is bit magic equivalent to: b < 128 || b >= 192
    (b as i8) >= -0x40
}

/// An iterator over the graphemes of a `RopeSlice`.
///
/// This iterator is cursor-like: rather than implementing DoubleEndedIterator it can be reversed
/// like a cursor. This style matches `Bytes` and `Chars` iterator types in Ropey and is more
/// natural and useful for wrapping `GraphemeCursor`.
#[derive(Clone)]
pub struct RopeGraphemes<'a> {
    text: RopeSlice<'a>,
    chunks: Chunks<'a>,
    current_chunk: &'a str,
    /// Byte index of the start of the current chunk.
    chunk_byte_idx: usize,
    /// Current cursor byte index in `text`.
    byte_idx: usize,
    cursor: GraphemeCursor,
    is_reversed: bool,
}

impl fmt::Debug for RopeGraphemes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RopeGraphemes")
            .field("text", &self.text)
            .field("chunks", &self.chunks)
            .field("current_chunk", &self.current_chunk)
            .field("chunk_byte_idx", &self.chunk_byte_idx)
            .field("byte_idx", &self.byte_idx)
            // .field("cursor", &self.cursor)
            .field("is_reversed", &self.is_reversed)
            .finish()
    }
}

impl<'a> RopeGraphemes<'a> {
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<RopeSlice<'a>> {
        if self.is_reversed {
            self.prev_impl()
        } else {
            self.next_impl()
        }
    }

    #[inline]
    pub fn prev(&mut self) -> Option<RopeSlice<'a>> {
        if self.is_reversed {
            self.next_impl()
        } else {
            self.prev_impl()
        }
    }

    pub fn reverse(&mut self) {
        self.is_reversed = !self.is_reversed;
    }

    #[must_use]
    pub fn reversed(mut self) -> Self {
        self.reverse();
        self
    }

    #[inline]
    fn next_impl(&mut self) -> Option<RopeSlice<'a>> {
        let a = self.byte_idx;
        if let Some(local) = a.checked_sub(self.chunk_byte_idx) {
            let bytes = self.current_chunk.as_bytes();
            if local + 1 < bytes.len() {
                let b0 = bytes[local];
                let b1 = bytes[local + 1];
                if (b0 | b1) < 0x80 {
                    if b0 == b'\r' && b1 == b'\n' {
                        self.byte_idx = a + 2;
                        return Some((&self.current_chunk[local..local + 2]).into());
                    }
                    self.byte_idx = a + 1;
                    return Some((&self.current_chunk[local..local + 1]).into());
                }
            }
        }
        self.next_slow()
    }

    fn next_slow(&mut self) -> Option<RopeSlice<'a>> {
        let a = self.byte_idx;
        if self.cursor.cur_cursor() != a {
            self.cursor.set_cursor(a);
        }
        let b;
        loop {
            match self
                .cursor
                .next_boundary(self.current_chunk, self.chunk_byte_idx)
            {
                Ok(None) => return None,
                Ok(Some(boundary)) => {
                    b = boundary;
                    break;
                }
                Err(GraphemeIncomplete::NextChunk) => {
                    self.chunk_byte_idx += self.current_chunk.len();
                    self.current_chunk = self.chunks.next().unwrap_or("");
                }
                Err(GraphemeIncomplete::PreContext(idx)) => {
                    let (chunk, byte_idx, _, _) = self.text.chunk_at_byte(idx.saturating_sub(1));
                    self.cursor.provide_context(chunk, byte_idx);
                }
                _ => unreachable!(),
            }
        }
        self.byte_idx = b;

        if a < self.chunk_byte_idx {
            Some(self.text.byte_slice(a..b))
        } else {
            let a2 = a - self.chunk_byte_idx;
            let b2 = b - self.chunk_byte_idx;
            Some((&self.current_chunk[a2..b2]).into())
        }
    }

    #[inline]
    fn prev_impl(&mut self) -> Option<RopeSlice<'a>> {
        let a = self.byte_idx;
        if let Some(local) = a.checked_sub(self.chunk_byte_idx) {
            let bytes = self.current_chunk.as_bytes();
            if local >= 2 && local <= bytes.len() {
                let b_prev = bytes[local - 1];
                let b_prev2 = bytes[local - 2];
                if (b_prev | b_prev2) < 0x80 {
                    if b_prev2 == b'\r' && b_prev == b'\n' {
                        self.byte_idx = a - 2;
                        return Some((&self.current_chunk[local - 2..local]).into());
                    }
                    self.byte_idx = a - 1;
                    return Some((&self.current_chunk[local - 1..local]).into());
                }
            }
        }
        self.prev_slow()
    }

    fn prev_slow(&mut self) -> Option<RopeSlice<'a>> {
        let a = self.byte_idx;
        if self.cursor.cur_cursor() != a {
            self.cursor.set_cursor(a);
        }
        let b;
        loop {
            match self
                .cursor
                .prev_boundary(self.current_chunk, self.chunk_byte_idx)
            {
                Ok(None) => return None,
                Ok(Some(boundary)) => {
                    b = boundary;
                    break;
                }
                Err(GraphemeIncomplete::PrevChunk) => {
                    self.current_chunk = self.chunks.prev().unwrap_or("");
                    self.chunk_byte_idx -= self.current_chunk.len();
                }
                Err(GraphemeIncomplete::PreContext(idx)) => {
                    let (chunk, byte_idx, _, _) = self.text.chunk_at_byte(idx.saturating_sub(1));
                    self.cursor.provide_context(chunk, byte_idx);
                }
                _ => unreachable!(),
            }
        }
        self.byte_idx = b;

        if a >= self.chunk_byte_idx + self.current_chunk.len() {
            Some(self.text.byte_slice(b..a))
        } else {
            let a2 = a - self.chunk_byte_idx;
            let b2 = b - self.chunk_byte_idx;
            Some((&self.current_chunk[b2..a2]).into())
        }
    }
}

impl<'a> Iterator for RopeGraphemes<'a> {
    type Item = RopeSlice<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        RopeGraphemes::next(self)
    }
}

/// An iterator over the grapheme clusters in a rope and the byte indices where each grapheme
/// cluster starts.
///
/// This iterator wraps `RopeGraphemes` and is also cursor-like. Use `reverse` or `reversed` to
/// toggle the direction of the iterator. See [RopeGraphemes].
#[derive(Debug, Clone)]
pub struct RopeGraphemeIndices<'a> {
    front_offset: usize,
    iter: RopeGraphemes<'a>,
    is_reversed: bool,
}

impl<'a> RopeGraphemeIndices<'a> {
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<(usize, RopeSlice<'a>)> {
        if self.is_reversed {
            self.prev_impl()
        } else {
            self.next_impl()
        }
    }

    #[inline]
    pub fn prev(&mut self) -> Option<(usize, RopeSlice<'a>)> {
        if self.is_reversed {
            self.next_impl()
        } else {
            self.prev_impl()
        }
    }

    pub fn reverse(&mut self) {
        self.is_reversed = !self.is_reversed;
    }

    #[must_use]
    pub fn reversed(mut self) -> Self {
        self.reverse();
        self
    }

    #[inline]
    fn next_impl(&mut self) -> Option<(usize, RopeSlice<'a>)> {
        let slice = self.iter.next()?;
        let idx = self.front_offset;
        self.front_offset += slice.len_bytes();
        Some((idx, slice))
    }

    #[inline]
    fn prev_impl(&mut self) -> Option<(usize, RopeSlice<'a>)> {
        let slice = self.iter.prev()?;
        self.front_offset -= slice.len_bytes();
        Some((self.front_offset, slice))
    }
}

impl<'a> Iterator for RopeGraphemeIndices<'a> {
    type Item = (usize, RopeSlice<'a>);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        RopeGraphemeIndices::next(self)
    }
}

#[cfg(test)]
mod tests {
    use ropey::{Rope, RopeSlice};
    use unicode_segmentation::UnicodeSegmentation;

    use crate::rope::RopeSliceExt;

    /// Checks every grapheme boundary and iterator method on `slice` against `unicode_segmentation`
    /// over the contiguous text for every byte index in `range`.
    fn assert_grapheme_parity(slice: RopeSlice, check_range: std::ops::RangeInclusive<usize>) {
        let text = slice.to_string();
        let mut boundaries: Vec<usize> = text.grapheme_indices(true).map(|(i, _)| i).collect();
        if boundaries.is_empty() {
            boundaries.push(0);
        } else if *boundaries.last().unwrap() != text.len() {
            boundaries.push(text.len());
        }

        let ref_fwd: Vec<(usize, &str)> = text.grapheme_indices(true).collect();
        let got_fwd: Vec<(usize, String)> = slice
            .grapheme_indices()
            .map(|(i, g)| (i, g.to_string()))
            .collect();
        assert_eq!(
            got_fwd
                .iter()
                .map(|(i, s)| (*i, s.as_str()))
                .collect::<Vec<_>>(),
            ref_fwd
        );

        let mut ref_rev = ref_fwd.clone();
        ref_rev.reverse();
        let got_rev: Vec<(usize, String)> = slice
            .grapheme_indices_at(slice.len_bytes())
            .reversed()
            .map(|(i, g)| (i, g.to_string()))
            .collect();
        assert_eq!(
            got_rev
                .iter()
                .map(|(i, s)| (*i, s.as_str()))
                .collect::<Vec<_>>(),
            ref_rev
        );

        for b in check_range {
            let expected_is = boundaries.binary_search(&b).is_ok();
            assert_eq!(
                slice.is_grapheme_boundary(b),
                expected_is,
                "is_grapheme_boundary({b})"
            );

            let expected_floor = if b >= text.len() {
                text.len()
            } else {
                match boundaries.binary_search(&b) {
                    Ok(i) => boundaries[i],
                    Err(i) => boundaries[i - 1],
                }
            };
            assert_eq!(
                slice.floor_grapheme_boundary(b),
                expected_floor,
                "floor_grapheme_boundary({b})"
            );

            let expected_ceil = if b >= text.len() {
                text.len()
            } else {
                match boundaries.binary_search(&b) {
                    Ok(i) => boundaries[i],
                    Err(i) => boundaries[i],
                }
            };
            assert_eq!(
                slice.ceil_grapheme_boundary(b),
                expected_ceil,
                "ceil_grapheme_boundary({b})"
            );

            if b <= text.len() {
                let fb = slice.floor_char_boundary(b);
                let cb = slice.ceil_char_boundary(b);
                for n in [0usize, 1, 2, 5, 64] {
                    let expected_next = if n == 0 {
                        fb
                    } else {
                        let pos = boundaries.partition_point(|&x| x <= fb);
                        boundaries.get(pos + n - 1).copied().unwrap_or(text.len())
                    };
                    assert_eq!(
                        slice.nth_next_grapheme_boundary(b, n),
                        expected_next,
                        "nth_next_grapheme_boundary({b}, {n})"
                    );

                    let expected_prev = if n == 0 {
                        cb
                    } else {
                        let pos = boundaries.partition_point(|&x| x < cb);
                        if pos < n {
                            0
                        } else {
                            boundaries[pos - n]
                        }
                    };
                    assert_eq!(
                        slice.nth_prev_grapheme_boundary(b, n),
                        expected_prev,
                        "nth_prev_grapheme_boundary({b}, {n})"
                    );
                }
            }
        }
    }

    #[test]
    fn grapheme_ascii_and_unicode_edge_cases() {
        let cases = [
            "",
            "a",
            "\r",
            "\n",
            "\r\n",
            "ascii",
            "a\r\nb\r\r\nc\n\rd",
            "\x00\x01\t\n\r\r\n\x1f \x7e\x7f",
            "\x00\u{0301}\n\u{0301}\r\u{0301}\r\n\u{0301}\x7f\u{0301}a\u{0301}",
            "\u{0600}a\u{0600}b\u{0600}\r\n\u{0600}\n\u{0600}\x00",
            "a\u{0301}\u{0308}b\u{200d}🏴‍☠️c🇺🇸🇺🇸🇺🇸dक\u{094d}षe",
        ];
        for text in cases {
            let rope = Rope::from_str(text);
            let slice = rope.slice(..);
            assert_grapheme_parity(slice, 0..=text.len() + 2);

            // Check alternating next/prev on RopeGraphemes.
            if !text.is_empty() {
                let mut iter = slice.graphemes();
                let mut seen = Vec::new();
                for _ in 0..4 {
                    if let Some(g) = iter.next() {
                        seen.push(g.to_string());
                    }
                }
                let mut back = Vec::new();
                for _ in 0..seen.len() {
                    if let Some(g) = iter.prev() {
                        back.push(g.to_string());
                    }
                }
                back.reverse();
                assert_eq!(seen, back);
            }
        }
    }

    #[test]
    fn grapheme_multi_chunk_seams() {
        // Place ASCII, CRLF, combining mark, and Prepend sequences across real rope chunk seams.
        let base = Rope::from_str(&"a".repeat(2048));
        let seam = base.chunks().next().unwrap().len();
        assert!(seam < base.len_bytes(), "expected multi-chunk rope");

        for payload in ["xy", "\r\n", "a\u{0301}", "\u{0600}a", "🏴‍☠️"] {
            for shift in 0..=payload.len() {
                let prefix_len = seam.saturating_sub(shift);
                let mut text = "a".repeat(prefix_len);
                text.push_str(payload);
                text.push_str(&"b".repeat(1200));
                let rope = Rope::from_str(&text);
                let lo = prefix_len.saturating_sub(6);
                let hi = (prefix_len + payload.len() + 6).min(text.len());
                assert_grapheme_parity(rope.slice(..), lo..=hi);
            }
        }

        // Force a `\r` | `\n` split directly on a chunk boundary via targeted insertion.
        let mut split_crlf = Rope::from_str(&"a".repeat(2048));
        let s = split_crlf.chunks().next().unwrap().len();
        split_crlf.remove(s - 1..s + 1);
        split_crlf.insert(s - 1, "\r\n");
        let lo = s.saturating_sub(6);
        let hi = (s + 6).min(split_crlf.len_bytes());
        assert_grapheme_parity(split_crlf.slice(..), lo..=hi);
    }

    #[test]
    fn starts_with() {
        assert!(RopeSlice::from("asdf").starts_with("a"));
    }

    #[test]
    fn ends_with() {
        assert!(RopeSlice::from("asdf").ends_with("f"));
    }

    #[test]
    fn char_boundaries() {
        let ascii = RopeSlice::from("ascii");
        // When the given index lies on a character boundary, the index should not change.
        for byte_idx in 0..=ascii.len_bytes() {
            assert_eq!(ascii.floor_char_boundary(byte_idx), byte_idx);
            assert_eq!(ascii.ceil_char_boundary(byte_idx), byte_idx);
            assert!(ascii.is_char_boundary(byte_idx));
        }

        // This is a polyfill of a method of this trait which was replaced by ceil_char_boundary.
        // It returns the _character index_ of the given byte index, rounding up if it does not
        // already lie on a character boundary.
        fn byte_to_next_char(slice: RopeSlice, byte_idx: usize) -> usize {
            slice.byte_to_char(slice.ceil_char_boundary(byte_idx))
        }

        for i in 0..=6 {
            assert_eq!(byte_to_next_char(RopeSlice::from("foobar"), i), i);
        }
        for char_idx in 0..10 {
            let len = "😆".len();
            assert_eq!(
                byte_to_next_char(RopeSlice::from("😆😆😆😆😆😆😆😆😆😆"), char_idx * len),
                char_idx
            );
            for i in 1..=len {
                assert_eq!(
                    byte_to_next_char(RopeSlice::from("😆😆😆😆😆😆😆😆😆😆"), char_idx * len + i),
                    char_idx + 1
                );
            }
        }
    }

    #[test]
    fn grapheme_boundaries() {
        let ascii = RopeSlice::from("ascii");
        // When the given index lies on a grapheme boundary, the index should not change.
        for byte_idx in 0..=ascii.len_bytes() {
            assert_eq!(ascii.floor_char_boundary(byte_idx), byte_idx);
            assert_eq!(ascii.ceil_char_boundary(byte_idx), byte_idx);
            assert!(ascii.is_grapheme_boundary(byte_idx));
        }

        // 🏴‍☠️: U+1F3F4 U+200D U+2620 U+FE0F
        // 13 bytes, hex: f0 9f 8f b4 + e2 80 8d + e2 98 a0 + ef b8 8f
        let g = RopeSlice::from("🏴‍☠️\r\n");
        let emoji_len = "🏴‍☠️".len();
        let end = g.len_bytes();

        for byte_idx in 0..emoji_len {
            assert_eq!(g.floor_grapheme_boundary(byte_idx), 0);
        }
        for byte_idx in emoji_len..end {
            assert_eq!(g.floor_grapheme_boundary(byte_idx), emoji_len);
        }
        assert_eq!(g.floor_grapheme_boundary(end), end);

        assert_eq!(g.ceil_grapheme_boundary(0), 0);
        for byte_idx in 1..=emoji_len {
            assert_eq!(g.ceil_grapheme_boundary(byte_idx), emoji_len);
        }
        for byte_idx in emoji_len + 1..=end {
            assert_eq!(g.ceil_grapheme_boundary(byte_idx), end);
        }

        assert!(g.is_grapheme_boundary(0));
        assert!(g.is_grapheme_boundary(emoji_len));
        assert!(g.is_grapheme_boundary(end));
        for byte_idx in (1..emoji_len).chain(emoji_len + 1..end) {
            assert!(!g.is_grapheme_boundary(byte_idx));
        }
    }
}
