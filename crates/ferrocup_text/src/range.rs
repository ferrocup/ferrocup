//! Offsets and ranges, which are checked when they are made.

use std::fmt;
use std::ops::Range;

/// A count of bytes from the start of a text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Offset(u32);

impl Offset {
    /// The offset `bytes` bytes from the start.
    pub const fn new(bytes: u32) -> Self {
        Self(bytes)
    }

    /// The offset of an index into a text, or `None` when it does not fit in a `u32`.
    pub fn from_usize(index: usize) -> Option<Self> {
        u32::try_from(index).ok().map(Self)
    }

    /// The number of bytes from the start.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The offset as an index into a text.
    pub const fn to_usize(self) -> usize {
        self.0 as usize
    }

    /// The offset `bytes` bytes further on, or `None` when it does not fit in a `u32`.
    #[must_use]
    pub fn checked_add(self, bytes: u32) -> Option<Self> {
        self.0.checked_add(bytes).map(Self)
    }
}

impl fmt::Display for Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A stretch of a text: from its start up to, but not including, its end. The start is never after
/// the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextRange {
    start: Offset,
    end: Offset,
}

impl TextRange {
    /// The range from `start` to `end`, or `None` when `start` is after `end`.
    pub fn new(start: Offset, end: Offset) -> Option<Self> {
        (start <= end).then_some(Self { start, end })
    }

    /// The empty range at `at`: a place, which is where an insertion goes.
    pub const fn empty(at: Offset) -> Self {
        Self { start: at, end: at }
    }

    /// The offset of the first byte.
    pub const fn start(self) -> Offset {
        self.start
    }

    /// The offset just after the last byte.
    pub const fn end(self) -> Offset {
        self.end
    }

    /// The number of bytes in the range.
    pub const fn len(self) -> u32 {
        // The start is never after the end, so this never goes below zero.
        self.end.0 - self.start.0
    }

    /// Whether the range holds no byte.
    pub const fn is_empty(self) -> bool {
        self.start.0 == self.end.0
    }

    /// The range as indexes into a text, for `str::get`.
    pub const fn to_usize(self) -> Range<usize> {
        self.start.to_usize()..self.end.to_usize()
    }
}

impl fmt::Display for TextRange {
    /// Writes `start..end`, in bytes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_has_a_start_an_end_and_a_length() {
        let range = TextRange::new(Offset::new(2), Offset::new(5)).unwrap();
        assert_eq!(range.start(), Offset::new(2));
        assert_eq!(range.end(), Offset::new(5));
        assert_eq!(range.len(), 3);
        assert!(!range.is_empty());
        assert_eq!(range.to_usize(), 2..5);
        assert_eq!(range.to_string(), "2..5");
    }

    #[test]
    fn a_range_whose_start_is_after_its_end_is_refused() {
        assert_eq!(TextRange::new(Offset::new(3), Offset::new(2)), None);
    }

    #[test]
    fn an_empty_range_is_a_place() {
        let at = Offset::new(4);
        let range = TextRange::empty(at);
        assert_eq!(TextRange::new(at, at), Some(range));
        assert_eq!((range.start(), range.end()), (at, at));
        assert_eq!(range.len(), 0);
        assert!(range.is_empty());
    }

    #[test]
    fn the_largest_offset_is_the_largest_u32() {
        let largest = Offset::new(u32::MAX);
        let index = usize::try_from(u32::MAX).unwrap();
        assert_eq!(Offset::from_usize(index), Some(largest));
        assert_eq!(largest.to_usize(), index);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn an_index_that_does_not_fit_in_a_u32_is_refused() {
        let index = usize::try_from(u32::MAX).unwrap() + 1;
        assert_eq!(Offset::from_usize(index), None);
        assert_eq!(Offset::from_usize(usize::MAX), None);
    }

    #[test]
    fn adding_past_the_largest_offset_is_refused() {
        let near_the_end = Offset::new(u32::MAX - 1);
        assert_eq!(near_the_end.checked_add(1), Some(Offset::new(u32::MAX)));
        assert_eq!(near_the_end.checked_add(2), None);
    }
}
