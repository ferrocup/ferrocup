//! The cut of a line of source that is too long to show whole, around its marked part.

use ferrocup_text::{PrintedKind, printed_form};

/// The most display cells of a line that are shown, with each [`LEFT_OUT`] counted.
const LINE_CELLS: usize = 120;

/// The most display cells of marked text that are shown of a line that is cut.
const MARKED_CELLS: usize = 80;

/// The most characters that are shown of each part of a line. A character may take no cell, such as a
/// combining mark, so the cells alone don't limit how much is printed.
const PART_CHARACTERS: usize = 480;

/// What stands for the text that is left out. It takes [`LEFT_OUT_CELLS`]. Three full stops would
/// read as source, because they are a token of Java (JLS §3.11).
pub(crate) const LEFT_OUT: &str = "…";

/// The display cells that [`LEFT_OUT`] takes.
pub(crate) const LEFT_OUT_CELLS: usize = 1;

/// A line in three parts, or as much of each part as is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Line<'a> {
    /// The text before the marked part.
    pub(crate) before: &'a str,
    /// The marked part.
    pub(crate) marked: &'a str,
    /// The text after it.
    pub(crate) after: &'a str,
    /// Whether text is left out before `before`.
    pub(crate) cut_before: bool,
    /// Whether text is left out after `after`.
    pub(crate) cut_after: bool,
}

impl<'a> Line<'a> {
    /// As much of a line as is shown: all of it, unless it is too long.
    ///
    /// The spaces and tabs at the end of a line are not printed, so they don't make it too long,
    /// except up to the end of the marked part.
    pub(crate) fn new(before: &'a str, marked: &'a str, after: &'a str) -> Self {
        let after = after.trim_end_matches([' ', '\t']);
        let whole = Self {
            before,
            marked,
            after,
            cut_before: false,
            cut_after: false,
        };
        let (cells_before, cells_after) = (cells(before), cells(after));
        if cells_before + cells(marked) + cells_after <= LINE_CELLS {
            return whole;
        }

        let kept = start_of(marked, MARKED_CELLS);
        let marked_is_cut = kept.len() < marked.len();
        // What each side needs to be shown whole. After marks that are cut comes only the sign that
        // something is left out.
        let need_before = cells_before;
        let need_after = if marked_is_cut {
            LEFT_OUT_CELLS
        } else {
            cells_after
        };
        // Each side has a share of what the marked text leaves, and the rest of its share goes to
        // the other side when it needs less. The line is too long, so not both need less.
        let room = LINE_CELLS.saturating_sub(cells(kept));
        let share_before = room / 2;
        let share_after = room - share_before;
        let room_before = if need_before <= share_before {
            need_before
        } else if need_after <= share_after {
            room - need_after
        } else {
            share_before
        };
        let room_after = room - room_before;

        let cut_before = need_before > room_before;
        let cut_after = marked_is_cut || need_after > room_after;
        Self {
            before: if cut_before {
                end_of(before, room_before.saturating_sub(LEFT_OUT_CELLS))
            } else {
                before
            },
            marked: kept,
            after: if marked_is_cut {
                ""
            } else if cut_after {
                start_of(after, room_after.saturating_sub(LEFT_OUT_CELLS))
            } else {
                after
            },
            cut_before,
            cut_after,
        }
    }
}

/// The display cells that `text` is printed in. It stops counting once there are more than a line
/// may have, because a line may have millions. A text of too many characters counts as one of too many
/// cells.
fn cells(text: &str) -> usize {
    let mut cells = 0;
    for (index, character) in printed_form(text, PrintedKind::SourceLine).enumerate() {
        cells += character.cells;
        if cells > LINE_CELLS || index >= PART_CHARACTERS {
            return LINE_CELLS + 1;
        }
    }
    cells
}

/// As many characters from the start of `text` as are printed in at most `room` cells, up to
/// [`PART_CHARACTERS`].
fn start_of(text: &str, room: usize) -> &str {
    let mut cells = 0;
    let mut end = 0;
    for character in printed_form(text, PrintedKind::SourceLine).take(PART_CHARACTERS) {
        cells += character.cells;
        if cells > room {
            break;
        }
        end += character.source_len;
    }
    text.get(..end).unwrap_or_default()
}

/// As many characters from the end of `text` as are printed in at most `room` cells, up to
/// [`PART_CHARACTERS`]. It does not start with a character that takes no cell, such as a combining
/// mark, because that belongs to the character before it, which is left out.
fn end_of(text: &str, room: usize) -> &str {
    let mut shown = "";
    let mut cells_shown = 0;
    for (index, character) in text.char_indices().rev().take(PART_CHARACTERS) {
        let cells = cells(character.encode_utf8(&mut [0; 4]));
        cells_shown += cells;
        if cells_shown > room {
            break;
        }
        if cells > 0 {
            shown = text.get(index..).unwrap_or_default();
        }
    }
    shown
}
