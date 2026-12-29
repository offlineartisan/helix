//! Utility functions to traverse the unicode graphemes of a `Rope`'s text contents.
//!
//! Based on <https://github.com/cessen/led/blob/c4fa72405f510b7fd16052f90a598c429b3104a6/src/graphemes.rs>
use ropey::{
    str_utils::{byte_to_char_idx, char_to_byte_idx},
    RopeSlice,
};
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};
use unicode_width::UnicodeWidthStr;

use std::borrow::Cow;
use std::fmt::{self, Debug, Display};
use std::marker::PhantomData;
use std::ops::Deref;
use std::ptr::NonNull;
use std::{slice, str};

use crate::chars::{char_is_whitespace, char_is_word};
use crate::LineEnding;

#[inline]
pub fn tab_width_at(visual_x: usize, tab_width: u16) -> usize {
    tab_width as usize - (visual_x % tab_width as usize)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grapheme<'a> {
    Newline,
    Tab { width: usize },
    Other { g: GraphemeStr<'a> },
}

impl<'a> Grapheme<'a> {
    pub fn new_decoration(g: &'static str) -> Grapheme<'a> {
        assert_ne!(g, "\t");
        Grapheme::new(g.into(), 0, 0)
    }

    pub fn new(g: GraphemeStr<'a>, visual_x: usize, tab_width: u16) -> Grapheme<'a> {
        match g {
            g if g == "\t" => Grapheme::Tab {
                width: tab_width_at(visual_x, tab_width),
            },
            _ if LineEnding::from_str(&g).is_some() => Grapheme::Newline,
            _ => Grapheme::Other { g },
        }
    }

    pub fn change_position(&mut self, visual_x: usize, tab_width: u16) {
        if let Grapheme::Tab { width } = self {
            *width = tab_width_at(visual_x, tab_width)
        }
    }

    /// Returns the a visual width of this grapheme,
    #[inline]
    pub fn width(&self) -> usize {
        match *self {
            // width is not cached because we are dealing with
            // ASCII almost all the time which already has a fastpath
            // it's okay to convert to u16 here because no codepoint has a width larger
            // than 2 and graphemes are usually atmost two visible codepoints wide
            Grapheme::Other { ref g } => grapheme_width(g),
            Grapheme::Tab { width } => width,
            Grapheme::Newline => 1,
        }
    }

    pub fn is_whitespace(&self) -> bool {
        !matches!(&self, Grapheme::Other { g } if !g.chars().next().is_some_and(char_is_whitespace))
    }

    // TODO currently word boundaries are used for softwrapping.
    // This works best for programming languages and well for prose.
    // This could however be improved in the future by considering unicode
    // character classes but
    pub fn is_word_boundary(&self) -> bool {
        !matches!(&self, Grapheme::Other { g,.. } if g.chars().next().is_some_and(char_is_word))
    }
}

impl Display for Grapheme<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Grapheme::Newline => write!(f, " "),
            Grapheme::Tab { width } => {
                for _ in 0..width {
                    write!(f, " ")?;
                }
                Ok(())
            }
            Grapheme::Other { ref g } => f.write_str(&render_grapheme(g)),
        }
    }
}

/// Returns a terminal-safe representation of a grapheme while preserving its cell width.
///
/// Control characters are editable text, but writing them directly to a terminal can move the
/// cursor or trigger terminal behavior without advancing the cell grid. Replace them with the
/// one-cell replacement character when rendering.
#[must_use]
pub fn render_grapheme(g: &str) -> Cow<'_, str> {
    if g.chars().any(char::is_control) {
        g.chars()
            .map(|ch| if ch.is_control() { '\u{FFFD}' } else { ch })
            .collect::<String>()
            .into()
    } else {
        g.into()
    }
}

#[must_use]
pub fn grapheme_width(g: &str) -> usize {
    if g.as_bytes()[0] <= 127 {
        // Fast-path ascii.
        // Point 1: theoretically, ascii control characters should have zero
        // width, but in our case we actually want them to have width: if they
        // show up in text, we want to treat them as textual elements that can
        // be edited.  So we can get away with making all ascii single width
        // here.
        // Point 2: we're only examining the first codepoint here, which means
        // we're ignoring graphemes formed with combining characters.  However,
        // if it starts with ascii, it's going to be a single-width grapeheme
        // regardless, so, again, we can get away with that here.
        // Point 3: we're only examining the first _byte_.  But for utf8, when
        // checking for ascii range values only, that works.
        1
    } else {
        // We use max(1) here because all grapeheme clusters--even illformed
        // ones--should have at least some width so they can be edited
        // properly.
        // TODO properly handle unicode width for all codepoints
        // example of where unicode width is currently wrong: 🤦🏼‍♂️ (taken from https://hsivonen.fi/string-length/)
        UnicodeWidthStr::width(g).max(1)
    }
}

// NOTE: for byte indexing versions of these functions see `RopeSliceExt`'s
// `floor_grapheme_boundary` and `ceil_grapheme_boundary` and the rope grapheme iterators.

#[must_use]
pub fn nth_prev_grapheme_boundary(slice: RopeSlice, char_idx: usize, mut n: usize) -> usize {
    // Bounds check
    debug_assert!(char_idx <= slice.len_chars());
    if char_idx == 0 || n == 0 {
        return char_idx;
    }

    let len_bytes = slice.len_bytes();
    let len_chars = slice.len_chars();

    // Locate the chunk containing `char_idx` in a single rope lookup.
    let (mut chunk, mut chunk_byte_idx, mut chunk_char_idx, _) = slice.chunk_at_char(char_idx);
    let mut local_byte = if len_bytes == len_chars {
        char_idx - chunk_char_idx
    } else {
        char_to_byte_idx(chunk, char_idx - chunk_char_idx)
    };
    let mut cur_char_idx = char_idx;

    // Fast-path ASCII runs directly on rope chunks: each ASCII byte is 1 char, and two
    // adjacent ASCII bytes always have a grapheme boundary between them unless they are `\r\n`.
    'ascii: loop {
        if local_byte == 0 {
            if chunk_byte_idx == 0 {
                return 0;
            }
            let (prev_chunk, prev_byte_idx, prev_char_idx, _) =
                slice.chunk_at_byte(chunk_byte_idx - 1);
            chunk = prev_chunk;
            chunk_byte_idx = prev_byte_idx;
            chunk_char_idx = prev_char_idx;
            local_byte = chunk.len();
        }
        let bytes = chunk.as_bytes();
        while n > 0 && local_byte > 0 {
            if local_byte >= 2 {
                let b_prev = bytes[local_byte - 1];
                let b_prev2 = bytes[local_byte - 2];
                if (b_prev | b_prev2) >= 0x80 {
                    break 'ascii;
                }
                let step = 1 + usize::from(b_prev2 == b'\r' && b_prev == b'\n');
                local_byte -= step;
                cur_char_idx -= step;
                n -= 1;
            } else {
                let b_prev = bytes[0];
                if !b_prev.is_ascii() {
                    break 'ascii;
                }
                if chunk_byte_idx == 0 {
                    return 0;
                }
                let (prev_chunk, prev_byte_idx, prev_char_idx, _) =
                    slice.chunk_at_byte(chunk_byte_idx - 1);
                let b_prev2 = prev_chunk.as_bytes()[prev_chunk.len() - 1];
                if !b_prev2.is_ascii() {
                    break 'ascii;
                }
                let is_crlf = usize::from(b_prev2 == b'\r' && b_prev == b'\n');
                chunk = prev_chunk;
                chunk_byte_idx = prev_byte_idx;
                chunk_char_idx = prev_char_idx;
                local_byte = chunk.len() - is_crlf;
                cur_char_idx -= 1 + is_crlf;
                n -= 1;
                continue 'ascii;
            }
        }
        if n == 0 {
            return cur_char_idx;
        }
    }

    let mut byte_idx = chunk_byte_idx + local_byte;

    // Set up the grapheme cursor for the non-ASCII fallback.
    let mut gc = GraphemeCursor::new(byte_idx, len_bytes, true);

    // Find the remaining previous grapheme cluster boundaries.
    for _ in 0..n {
        loop {
            match gc.prev_boundary(chunk, chunk_byte_idx) {
                Ok(None) => return 0,
                Ok(Some(n)) => {
                    byte_idx = n;
                    break;
                }
                Err(GraphemeIncomplete::PrevChunk) => {
                    let (a, b, c, _) = slice.chunk_at_byte(chunk_byte_idx - 1);
                    chunk = a;
                    chunk_byte_idx = b;
                    chunk_char_idx = c;
                }
                Err(GraphemeIncomplete::PreContext(n)) => {
                    let ctx_chunk = slice.chunk_at_byte(n - 1).0;
                    gc.provide_context(ctx_chunk, n - ctx_chunk.len());
                }
                _ => unreachable!(),
            }
        }
    }
    let tmp = byte_to_char_idx(chunk, byte_idx - chunk_byte_idx);
    chunk_char_idx + tmp
}

/// Finds the previous grapheme boundary before the given char position.
#[must_use]
#[inline(always)]
pub fn prev_grapheme_boundary(slice: RopeSlice, char_idx: usize) -> usize {
    nth_prev_grapheme_boundary(slice, char_idx, 1)
}

#[must_use]
pub fn nth_next_grapheme_boundary(slice: RopeSlice, char_idx: usize, mut n: usize) -> usize {
    // Bounds check
    let len_chars = slice.len_chars();
    debug_assert!(char_idx <= len_chars);
    if char_idx == len_chars || n == 0 {
        return char_idx;
    }

    let len_bytes = slice.len_bytes();

    // Locate the chunk containing `char_idx` in a single rope lookup.
    let (mut chunk, mut chunk_byte_idx, mut chunk_char_idx, _) = slice.chunk_at_char(char_idx);
    let mut local_byte = if len_bytes == len_chars {
        char_idx - chunk_char_idx
    } else {
        char_to_byte_idx(chunk, char_idx - chunk_char_idx)
    };
    let mut cur_char_idx = char_idx;

    // Fast-path ASCII runs directly on rope chunks.
    'ascii: loop {
        let bytes = chunk.as_bytes();
        while n > 0 && local_byte < bytes.len() {
            let b0 = bytes[local_byte];
            if local_byte + 1 < bytes.len() {
                let b1 = bytes[local_byte + 1];
                if (b0 | b1) >= 0x80 {
                    break 'ascii;
                }
                let step = 1 + usize::from(b0 == b'\r' && b1 == b'\n');
                local_byte += step;
                cur_char_idx += step;
                n -= 1;
            } else {
                if !b0.is_ascii() {
                    break 'ascii;
                }
                let next_chunk_start = chunk_byte_idx + bytes.len();
                if next_chunk_start == len_bytes {
                    return len_chars;
                }
                let (next_chunk, _, next_char_idx, _) = slice.chunk_at_byte(next_chunk_start);
                let b1 = next_chunk.as_bytes()[0];
                if !b1.is_ascii() {
                    break 'ascii;
                }
                let is_crlf = usize::from(b0 == b'\r' && b1 == b'\n');
                chunk = next_chunk;
                chunk_byte_idx = next_chunk_start;
                chunk_char_idx = next_char_idx;
                local_byte = is_crlf;
                cur_char_idx += 1 + is_crlf;
                n -= 1;
                continue 'ascii;
            }
        }
        if n == 0 {
            return cur_char_idx;
        }
        let next_chunk_start = chunk_byte_idx + bytes.len();
        if next_chunk_start == len_bytes {
            return len_chars;
        }
        let (next_chunk, _, next_char_idx, _) = slice.chunk_at_byte(next_chunk_start);
        chunk = next_chunk;
        chunk_byte_idx = next_chunk_start;
        chunk_char_idx = next_char_idx;
        local_byte = 0;
    }

    let mut byte_idx = chunk_byte_idx + local_byte;

    // Set up the grapheme cursor for the non-ASCII fallback.
    let mut gc = GraphemeCursor::new(byte_idx, len_bytes, true);

    // Find the remaining nth next grapheme cluster boundaries.
    for _ in 0..n {
        loop {
            match gc.next_boundary(chunk, chunk_byte_idx) {
                Ok(None) => return len_chars,
                Ok(Some(n)) => {
                    byte_idx = n;
                    break;
                }
                Err(GraphemeIncomplete::NextChunk) => {
                    chunk_byte_idx += chunk.len();
                    let (a, _, c, _) = slice.chunk_at_byte(chunk_byte_idx);
                    chunk = a;
                    chunk_char_idx = c;
                }
                Err(GraphemeIncomplete::PreContext(n)) => {
                    let ctx_chunk = slice.chunk_at_byte(n - 1).0;
                    gc.provide_context(ctx_chunk, n - ctx_chunk.len());
                }
                _ => unreachable!(),
            }
        }
    }
    let tmp = byte_to_char_idx(chunk, byte_idx - chunk_byte_idx);
    chunk_char_idx + tmp
}

/// Finds the next grapheme boundary after the given char position.
#[must_use]
#[inline(always)]
pub fn next_grapheme_boundary(slice: RopeSlice, char_idx: usize) -> usize {
    nth_next_grapheme_boundary(slice, char_idx, 1)
}

/// Returns the passed char index if it's already a grapheme boundary,
/// or the next grapheme boundary char index if not.
#[must_use]
#[inline]
pub fn ensure_grapheme_boundary_next(slice: RopeSlice, char_idx: usize) -> usize {
    if char_idx == 0 {
        char_idx
    } else {
        next_grapheme_boundary(slice, char_idx - 1)
    }
}

/// Returns the passed char index if it's already a grapheme boundary,
/// or the prev grapheme boundary char index if not.
#[must_use]
#[inline]
pub fn ensure_grapheme_boundary_prev(slice: RopeSlice, char_idx: usize) -> usize {
    if char_idx == slice.len_chars() {
        char_idx
    } else {
        prev_grapheme_boundary(slice, char_idx + 1)
    }
}

/// A highly compressed Cow<'a, str> that holds
/// atmost u31::MAX bytes and is readonly
pub struct GraphemeStr<'a> {
    ptr: NonNull<u8>,
    len: u32,
    phantom: PhantomData<&'a str>,
}

impl GraphemeStr<'_> {
    const MASK_OWNED: u32 = 1 << 31;

    fn compute_len(&self) -> usize {
        (self.len & !Self::MASK_OWNED) as usize
    }
}

impl Deref for GraphemeStr<'_> {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        unsafe {
            let bytes = slice::from_raw_parts(self.ptr.as_ptr(), self.compute_len());
            str::from_utf8_unchecked(bytes)
        }
    }
}

impl Drop for GraphemeStr<'_> {
    fn drop(&mut self) {
        if self.len & Self::MASK_OWNED != 0 {
            // free allocation
            unsafe {
                drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                    self.ptr.as_ptr(),
                    self.compute_len(),
                )));
            }
        }
    }
}

impl<'a> From<&'a str> for GraphemeStr<'a> {
    fn from(g: &'a str) -> Self {
        GraphemeStr {
            ptr: unsafe { NonNull::new_unchecked(g.as_bytes().as_ptr() as *mut u8) },
            len: i32::try_from(g.len()).unwrap() as u32,
            phantom: PhantomData,
        }
    }
}

impl From<String> for GraphemeStr<'_> {
    fn from(g: String) -> Self {
        let len = g.len();
        let ptr = Box::into_raw(g.into_bytes().into_boxed_slice()) as *mut u8;
        GraphemeStr {
            ptr: unsafe { NonNull::new_unchecked(ptr) },
            len: (i32::try_from(len).unwrap() as u32) | Self::MASK_OWNED,
            phantom: PhantomData,
        }
    }
}

impl<'a> From<Cow<'a, str>> for GraphemeStr<'a> {
    fn from(g: Cow<'a, str>) -> Self {
        match g {
            Cow::Borrowed(g) => g.into(),
            Cow::Owned(g) => g.into(),
        }
    }
}

impl<T: Deref<Target = str>> PartialEq<T> for GraphemeStr<'_> {
    fn eq(&self, other: &T) -> bool {
        self.deref() == other.deref()
    }
}
impl PartialEq<str> for GraphemeStr<'_> {
    fn eq(&self, other: &str) -> bool {
        self.deref() == other
    }
}
impl Eq for GraphemeStr<'_> {}
impl Debug for GraphemeStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Debug::fmt(self.deref(), f)
    }
}
impl Display for GraphemeStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(self.deref(), f)
    }
}
impl Clone for GraphemeStr<'_> {
    fn clone(&self) -> Self {
        self.deref().to_owned().into()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ensure_grapheme_boundary_next, ensure_grapheme_boundary_prev, grapheme_width,
        nth_next_grapheme_boundary, nth_prev_grapheme_boundary, render_grapheme,
    };
    use ropey::Rope;
    use std::borrow::Cow;
    use unicode_segmentation::UnicodeSegmentation;

    #[test]
    fn grapheme_boundary_char_indices_match_unicode_segmentation() {
        let base = Rope::from_str(&"a".repeat(2048));
        let seam = base.chunks().next().unwrap().len();
        assert!(seam < base.len_bytes(), "expected multi-chunk rope");

        let mut cases: Vec<String> = vec![
            String::new(),
            "a".into(),
            "\r\n".into(),
            "hello\r\nworld\nfoo\rbar".into(),
            "a\u{0301}b\u{0600}c\u{0600}\r\nd\r\n\u{0301}e🏴‍☠️fक\u{094d}षg".into(),
        ];

        for payload in ["xy", "\r\n", "a\u{0301}", "\u{0600}a", "🏴‍☠️"] {
            for shift in [
                0usize,
                1,
                payload.chars().count(),
                payload.chars().count() + 5,
            ] {
                let mut text = "a".repeat(seam.saturating_sub(shift));
                text.push_str(payload);
                text.push_str(&"b".repeat(1200));
                cases.push(text);
            }
        }

        for text in cases {
            let rope = Rope::from_str(&text);
            let slice = rope.slice(..);

            let mut char_boundaries: Vec<usize> = Vec::new();
            let mut char_pos = 0;
            for g in text.graphemes(true) {
                char_boundaries.push(char_pos);
                char_pos += g.chars().count();
            }
            char_boundaries.push(char_pos);
            let len_chars = slice.len_chars();
            assert_eq!(len_chars, char_pos);

            let check_indices: Vec<usize> = if len_chars <= 64 {
                (0..=len_chars).collect()
            } else {
                let lo = seam.saturating_sub(8);
                let hi = (seam + 12).min(len_chars);
                [0, 1, len_chars - 1, len_chars]
                    .into_iter()
                    .chain(lo..=hi)
                    .collect()
            };

            for c in check_indices {
                for n in [0usize, 1, 2, 5, 32] {
                    let expected_next = if n == 0 {
                        c
                    } else {
                        let pos = char_boundaries.partition_point(|&x| x <= c);
                        char_boundaries
                            .get(pos + n - 1)
                            .copied()
                            .unwrap_or(len_chars)
                    };
                    assert_eq!(
                        nth_next_grapheme_boundary(slice, c, n),
                        expected_next,
                        "nth_next({c}, {n})"
                    );

                    let expected_prev = if n == 0 {
                        c
                    } else {
                        let pos = char_boundaries.partition_point(|&x| x < c);
                        if pos < n {
                            0
                        } else {
                            char_boundaries[pos - n]
                        }
                    };
                    assert_eq!(
                        nth_prev_grapheme_boundary(slice, c, n),
                        expected_prev,
                        "nth_prev({c}, {n})"
                    );
                }

                let expected_en = if c == 0 {
                    0
                } else {
                    let pos = char_boundaries.partition_point(|&x| x < c);
                    char_boundaries.get(pos).copied().unwrap_or(len_chars)
                };
                assert_eq!(ensure_grapheme_boundary_next(slice, c), expected_en);

                let expected_ep = if c == len_chars {
                    len_chars
                } else {
                    let pos = char_boundaries.partition_point(|&x| x <= c);
                    if pos == 0 {
                        0
                    } else {
                        char_boundaries[pos - 1]
                    }
                };
                assert_eq!(ensure_grapheme_boundary_prev(slice, c), expected_ep);
            }
        }
    }

    #[test]
    fn render_control_characters_as_one_cell() {
        for control in ["\0", "\x01", "\x1f", "\x7f"] {
            let rendered = render_grapheme(control);
            assert_eq!(rendered, "\u{FFFD}");
            assert_eq!(grapheme_width(&rendered), 1);
        }
    }

    #[test]
    fn render_regular_graphemes_without_allocating() {
        assert!(matches!(render_grapheme("hello"), Cow::Borrowed("hello")));
        assert_eq!(render_grapheme("界"), "界");
    }
}
