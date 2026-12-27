//! The open documents: their text, kept in step with the editor's.
//!
//! The text may exist nowhere else than in the editor, and an edit made for other text damages it.
//! So a document is let go as soon as its text can no longer be known for sure.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use ferrocup_text::{
    ColumnUnit, LineColumn, LineIndex, Offset, PositionError, TextEdit, TextRange, apply_edits,
};
use gen_lsp_types::{Position, Range};

use crate::message::{FieldError, Params};

/// One change to the text of a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    /// What is replaced, or `None` for the whole text.
    range: Option<Range>,
    text: String,
}

impl Change {
    /// Reads a change. One with a `range` is a change to that range, whatever the value of the
    /// field: taken for the whole text, it would put a part in the place of everything.
    pub(crate) fn read(mut change: Params) -> Result<Self, FieldError> {
        let range = if change.has(&["range"]) {
            Some(change.take(&["range"])?)
        } else {
            None
        };
        Ok(Self {
            range,
            text: change.take(&["text"])?,
        })
    }
}

/// Why the text of a document can no longer be known. The range of a request, which changes no text, is
/// refused for some of the same reasons, and the text is then known still.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    /// A message about it could not be read.
    Unreadable(FieldError),
    /// It was changed and was not open.
    NotOpen,
    /// A change did not have a higher version than the text held.
    OldVersion {
        /// The version of the text held.
        held: i32,
        /// The version of the change.
        given: i32,
    },
    /// The range of a change ends before it starts.
    BackwardRange,
    /// The range of a change starts or ends inside a character.
    InsideACharacter,
    /// The text has more bytes than an offset can count.
    TooLarge,
}

impl fmt::Display for Doubt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "in a message about it, {error}"),
            Self::NotOpen => write!(f, "it was changed and was not open"),
            Self::OldVersion { held, given } => {
                write!(f, "a change has version {given}, after version {held}")
            }
            Self::BackwardRange => write!(f, "the range of a change ends before it starts"),
            Self::InsideACharacter => {
                write!(f, "the range of a change starts or ends inside a character")
            }
            Self::TooLarge => write!(f, "its text is larger than {} bytes", u32::MAX),
        }
    }
}

/// The text of one open document.
#[derive(Clone, Debug)]
pub(crate) struct Document {
    /// The editor's number for the text, which rises with each change.
    version: i32,
    text: Arc<Text>,
}

impl Document {
    /// The editor's number for the text.
    pub(crate) fn version(&self) -> i32 {
        self.version
    }

    /// The text. It is shared with the work that reads it, and a change makes another one.
    pub(crate) fn text(&self) -> &Arc<Text> {
        &self.text
    }

    /// Whether `other` is this text at this version, and not one that was opened later with the
    /// same version.
    fn is(&self, other: &Self) -> bool {
        self.version == other.version && Arc::ptr_eq(&self.text, &other.text)
    }
}

/// Why the server has no text for a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotHeld {
    /// The editor did not open it, or closed it.
    NotOpen,
    /// It was let go.
    LetGo,
}

/// A text, with the index of its lines. It may be one that source text refuses.
#[derive(Clone, Debug)]
pub(crate) struct Text {
    text: String,
    lines: LineIndex,
}

impl Text {
    pub(crate) fn new(text: String) -> Result<Self, Doubt> {
        let lines = LineIndex::new(&text).ok_or(Doubt::TooLarge)?;
        Ok(Self { text, lines })
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// The position of an offset, or why it has none.
    pub(crate) fn position(&self, at: Offset, unit: ColumnUnit) -> Result<Position, PositionError> {
        let at = self.lines.line_column(&self.text, at, unit)?;
        Ok(Position::new(at.line, at.column))
    }

    /// The text that this one becomes with `change`.
    fn changed(&self, change: Change, unit: ColumnUnit) -> Result<Self, Doubt> {
        let Some(range) = change.range else {
            return Self::new(change.text);
        };
        let range = self.range(range, unit)?;
        // The offsets are those of this text, so the edit fits it.
        let text = apply_edits(&self.text, &[TextEdit::new(range, change.text)])
            .map_err(|_| Doubt::InsideACharacter)?;
        Self::new(text)
    }

    /// The bytes that a range of the editor's covers, in a change or in a request.
    pub(crate) fn range(&self, range: Range, unit: ColumnUnit) -> Result<TextRange, Doubt> {
        // As the editor wrote them, and not as offsets: two columns past the end of one line are
        // the same offset, and an editor that has them in the wrong order holds another text.
        if range.end < range.start {
            return Err(Doubt::BackwardRange);
        }
        TextRange::new(
            self.offset(range.start, unit)?,
            self.offset(range.end, unit)?,
        )
        .ok_or(Doubt::BackwardRange)
    }

    /// The offset of a position. The protocol takes a column past the end of its line for that end,
    /// before the line ending. It says nothing of a line past the last one, which is taken for the
    /// end of the text.
    fn offset(&self, at: Position, unit: ColumnUnit) -> Result<Offset, Doubt> {
        let at = LineColumn {
            line: at.line,
            column: at.character,
        };
        match self.lines.offset(&self.text, at, unit) {
            Ok(offset) => Ok(offset),
            Err(PositionError::PastTheEndOfTheLine { end, .. }) => Ok(end),
            Err(PositionError::PastTheLastLine { .. }) => {
                Offset::from_usize(self.text.len()).ok_or(Doubt::TooLarge)
            }
            Err(_) => Err(Doubt::InsideACharacter),
        }
    }
}

/// The documents that the editor has open, each by its address as the editor wrote it.
#[derive(Debug)]
pub(crate) struct Documents {
    /// What the `character` of a position counts.
    unit: ColumnUnit,
    open: HashMap<String, Document>,
    /// The documents that were let go, until the editor opens or closes them.
    let_go: HashSet<String>,
}

impl Documents {
    pub(crate) fn new(unit: ColumnUnit) -> Self {
        Self {
            unit,
            open: HashMap::new(),
            let_go: HashSet::new(),
        }
    }

    /// Holds the text of a document that was opened.
    pub(crate) fn open(&mut self, uri: String, version: i32, text: String) -> Result<(), Doubt> {
        self.close(&uri);
        let text = Arc::new(Text::new(text)?);
        self.open.insert(uri, Document { version, text });
        Ok(())
    }

    /// Makes `changes` to a document, in order, each to the text that the one before it left.
    ///
    /// When this refuses one, the text is dropped, and none of the changes counts.
    pub(crate) fn change(
        &mut self,
        uri: &str,
        version: i32,
        changes: Vec<Change>,
    ) -> Result<(), Doubt> {
        let (uri, mut document) = self.open.remove_entry(uri).ok_or(Doubt::NotOpen)?;
        if version <= document.version {
            return Err(Doubt::OldVersion {
                held: document.version,
                given: version,
            });
        }
        for change in changes {
            document.text = Arc::new(document.text.changed(change, self.unit)?);
        }
        document.version = version;
        self.open.insert(uri, document);
        Ok(())
    }

    /// The document as it is now.
    pub(crate) fn get(&self, uri: &str) -> Result<&Document, NotHeld> {
        self.open.get(uri).ok_or(if self.let_go.contains(uri) {
            NotHeld::LetGo
        } else {
            NotHeld::NotOpen
        })
    }

    /// Whether the document is open and is still what `snapshot` was made from.
    pub(crate) fn is_still(&self, uri: &str, snapshot: &Document) -> bool {
        self.open.get(uri).is_some_and(|held| held.is(snapshot))
    }

    /// What the `character` of a position counts.
    pub(crate) fn unit(&self) -> ColumnUnit {
        self.unit
    }

    /// Forgets a document that was closed. Gives back whether its text was held.
    pub(crate) fn close(&mut self, uri: &str) -> bool {
        self.let_go.remove(uri);
        self.open.remove(uri).is_some()
    }

    /// Lets a document go: its text is dropped, and it is no longer open here until the editor
    /// opens it again. Gives back whether that is news, and not so already.
    pub(crate) fn let_go(&mut self, uri: String) -> bool {
        self.open.remove(&uri);
        self.let_go.insert(uri)
    }

    /// The addresses of the open documents, in no order.
    pub(crate) fn addresses(&self) -> impl Iterator<Item = &str> {
        self.open.keys().map(String::as_str)
    }

    /// Forgets every document, open or let go.
    pub(crate) fn forget_all(&mut self) {
        self.open.clear();
        self.let_go.clear();
    }

    /// Lets every open document go. Gives back whether there was one.
    pub(crate) fn let_go_of_all(&mut self) -> bool {
        let had_one = !self.open.is_empty();
        self.let_go.extend(self.open.drain().map(|(uri, _)| uri));
        had_one
    }
}

#[cfg(test)]
mod tests {
    use ferrocup_text::ColumnUnit;
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use super::{Change, Documents, Doubt, NotHeld, Text};
    use crate::editor_model::{EditorModel, Position, Unit};
    use crate::message::Params;

    const URI: &str = "file:///A.java";
    const BOTH: [ColumnUnit; 2] = [ColumnUnit::Utf8, ColumnUnit::Utf16];

    fn part(start: Position, end: Position, text: &str) -> Change {
        let position = |(line, character)| json!({ "line": line, "character": character });
        read(json!({
            "range": { "start": position(start), "end": position(end) },
            "text": text,
        }))
    }

    fn whole(text: &str) -> Change {
        read(json!({ "text": text }))
    }

    fn read(change: Value) -> Change {
        Change::read(Params::new(change)).unwrap()
    }

    fn opened(text: &str, unit: ColumnUnit) -> Documents {
        let mut documents = Documents::new(unit);
        documents.open(URI.to_owned(), 1, text.to_owned()).unwrap();
        documents
    }

    fn text(documents: &Documents) -> &str {
        &documents.open[URI].text.text
    }

    /// What `text` becomes with one change of a range.
    fn changed(
        text: &str,
        unit: ColumnUnit,
        start: Position,
        end: Position,
        new: &str,
    ) -> Result<String, Doubt> {
        let mut documents = opened(text, unit);
        documents.change(URI, 2, vec![part(start, end, new)])?;
        Ok(self::text(&documents).to_owned())
    }

    #[test]
    fn changes_are_made_in_order_each_to_the_text_before() {
        for unit in BOTH {
            let mut documents = opened("class A {}\n", unit);
            let changes = vec![part((0, 6), (0, 7), "B"), part((0, 7), (0, 7), "C")];
            documents.change(URI, 2, changes).unwrap();
            assert_eq!(text(&documents), "class BC {}\n");
            let changes = vec![
                whole("x"),
                part((0, 1), (0, 1), "y"),
                part((0, 0), (0, 1), ""),
            ];
            documents.change(URI, 9, changes).unwrap();
            assert_eq!(text(&documents), "y");
            assert_eq!(documents.open[URI].version, 9);
        }
    }

    #[test]
    fn a_column_counts_in_the_unit_agreed() {
        // `é` is 2 bytes and 1 code unit, `中` 3 and 1, `😀` 4 and 2.
        let insert = |unit, column| changed("é中😀x", unit, (0, column), (0, column), "|");
        assert_eq!(insert(ColumnUnit::Utf8, 2).unwrap(), "é|中😀x");
        assert_eq!(insert(ColumnUnit::Utf8, 5).unwrap(), "é中|😀x");
        assert_eq!(insert(ColumnUnit::Utf8, 9).unwrap(), "é中😀|x");
        assert_eq!(insert(ColumnUnit::Utf16, 2).unwrap(), "é中|😀x");
        assert_eq!(insert(ColumnUnit::Utf16, 4).unwrap(), "é中😀|x");
        for (unit, column) in [
            (ColumnUnit::Utf8, 1),
            (ColumnUnit::Utf8, 4),
            (ColumnUnit::Utf8, 8),
            (ColumnUnit::Utf16, 3),
        ] {
            assert_eq!(insert(unit, column), Err(Doubt::InsideACharacter));
        }
    }

    #[test]
    fn each_line_ending_ends_a_line() {
        for unit in BOTH {
            for ending in ["\n", "\r", "\r\n"] {
                let before = format!("ab{ending}cd{ending}");
                let change = |start, end| changed(&before, unit, start, end, "!").unwrap();
                assert_eq!(change((1, 1), (1, 2)), format!("ab{ending}c!{ending}"));
                assert_eq!(change((0, 2), (1, 0)), format!("ab!cd{ending}"));
                assert_eq!(change((2, 0), (2, 0)), format!("ab{ending}cd{ending}!"));
                // A column past the end of the line is the end, before the line ending.
                assert_eq!(change((0, 99), (0, 99)), format!("ab!{ending}cd{ending}"));
                // A line past the last one is the end of the text.
                assert_eq!(
                    change((3, 0), (u32::MAX, 7)),
                    format!("ab{ending}cd{ending}!")
                );
            }
            // A change can make one line ending of two, and two of one.
            assert_eq!(
                changed("a\rb\nc", unit, (1, 0), (1, 1), "").unwrap(),
                "a\r\nc"
            );
            assert_eq!(
                changed("a\r\nc", unit, (0, 1), (0, 1), "\n").unwrap(),
                "a\n\r\nc"
            );
        }
    }

    #[test]
    fn text_that_the_engine_refuses_is_held() {
        // The mark is 3 bytes and 1 code unit, and a column counts it.
        for (unit, column) in [(ColumnUnit::Utf8, 3), (ColumnUnit::Utf16, 1)] {
            let after = changed("\u{FEFF}a", unit, (0, column), (0, column), "\0").unwrap();
            assert_eq!(after, "\u{FEFF}\0a");
        }
    }

    #[test]
    fn a_range_that_ends_before_it_starts_is_refused() {
        for unit in BOTH {
            for (start, end) in [((0, 2), (0, 1)), ((1, 0), (0, 3)), ((0, 99), (0, 98))] {
                assert_eq!(
                    changed("abc\nd", unit, start, end, "x"),
                    Err(Doubt::BackwardRange)
                );
            }
        }
    }

    #[test]
    fn a_change_needs_an_open_document_and_a_higher_version() {
        for given in [1, 0, -1] {
            let mut documents = opened("abc", ColumnUnit::Utf16);
            assert_eq!(
                documents.change(URI, given, vec![]),
                Err(Doubt::OldVersion { held: 1, given })
            );
            assert_eq!(documents.change(URI, 2, vec![]), Err(Doubt::NotOpen));
        }
        let mut documents = opened("abc", ColumnUnit::Utf16);
        assert_eq!(
            documents.change("file:///B.java", 2, vec![]),
            Err(Doubt::NotOpen)
        );
        // The same file written another way is another document.
        assert_eq!(
            documents.change("file:///%41.java", 2, vec![]),
            Err(Doubt::NotOpen)
        );
    }

    #[test]
    fn a_document_let_go_is_not_open_until_it_is_opened_again() {
        let mut documents = opened("a", ColumnUnit::Utf16);
        assert!(documents.let_go(URI.to_owned()));
        assert!(!documents.let_go(URI.to_owned()));
        assert_eq!(documents.change(URI, 2, vec![]), Err(Doubt::NotOpen));
        documents.open(URI.to_owned(), 1, "b".to_owned()).unwrap();
        assert_eq!(text(&documents), "b");
        assert!(documents.let_go(URI.to_owned()));
        assert!(!documents.close(URI));
        assert!(documents.let_go(URI.to_owned()));
    }

    #[test]
    fn a_snapshot_is_told_from_every_other_text() {
        let mut documents = opened("a", ColumnUnit::Utf16);
        let snapshot = documents.get(URI).unwrap().clone();
        assert!(documents.is_still(URI, &snapshot));
        // The same version and the same characters, opened again.
        documents.open(URI.to_owned(), 1, "a".to_owned()).unwrap();
        assert!(!documents.is_still(URI, &snapshot));
        let snapshot = documents.get(URI).unwrap().clone();
        documents.change(URI, 2, vec![]).unwrap();
        assert!(!documents.is_still(URI, &snapshot));
        assert_eq!(snapshot.text().as_str(), "a");
        documents.let_go(URI.to_owned());
        assert_eq!(documents.get(URI).unwrap_err(), NotHeld::LetGo);
        documents.close(URI);
        assert_eq!(documents.get(URI).unwrap_err(), NotHeld::NotOpen);
        assert!(!documents.is_still(URI, &snapshot));
    }

    #[test]
    fn all_documents_can_be_let_go_at_once() {
        let mut documents = opened("a", ColumnUnit::Utf16);
        documents.open("b".to_owned(), 1, String::new()).unwrap();
        assert!(documents.let_go_of_all());
        assert!(!documents.let_go_of_all());
        assert!(!documents.let_go("b".to_owned()));
        assert!(!documents.let_go(URI.to_owned()));
    }

    #[test]
    fn a_change_with_a_range_is_never_read_as_the_whole_text() {
        let range = json!({
            "start": { "line": 0, "character": 1 },
            "end": { "line": 0, "character": 1 },
        });
        // A field that is not used may be anything.
        assert_eq!(
            read(json!({ "range": range, "rangeLength": "odd", "text": "x" })),
            part((0, 1), (0, 1), "x")
        );
        for unreadable in [
            json!({ "range": null, "text": "x" }),
            json!({ "range": {}, "text": "x" }),
            json!({ "range": { "start": { "line": 0, "character": -1 }, "end": range["end"] }, "text": "x" }),
            json!({ "range": { "start": { "line": 0.5, "character": 0 }, "end": range["end"] }, "text": "x" }),
            json!({ "range": { "start": { "line": 4_294_967_296_u64, "character": 0 }, "end": range["end"] }, "text": "x" }),
            json!({ "range": range }),
            json!({ "range": range, "text": null }),
            json!({}),
            json!("x"),
        ] {
            assert!(
                Change::read(Params::new(unreadable.clone())).is_err(),
                "{unreadable}"
            );
        }
    }

    /// Text in which lines are short, and line endings and wide characters are common.
    fn any_text(longest: usize) -> impl Strategy<Value = String> {
        let character = prop_oneof![
            4 => prop::sample::select(vec!['\r', '\n']),
            4 => prop::sample::select(vec!['a', ' ', 'é', '中', '😀', '\u{301}', '\u{2028}', '\u{FEFF}']),
            1 => any::<char>(),
        ];
        prop::collection::vec(character, 0..longest).prop_map(String::from_iter)
    }

    /// An end of a range, which is turned into a position once the text it is for is known.
    #[derive(Clone, Debug)]
    enum End {
        /// Before a character of the text.
        At(prop::sample::Index),
        /// Any position, which may be past an end or inside a character.
        Any(Position),
    }

    fn any_end() -> impl Strategy<Value = End> {
        prop_oneof![
            9 => any::<prop::sample::Index>().prop_map(End::At),
            1 => (0_u32..8, 0_u32..8).prop_map(End::Any),
        ]
    }

    fn position(end: &End, model: &EditorModel) -> Position {
        match end {
            End::At(index) => model.position(index.index(model.text().chars().count() + 1)),
            End::Any(position) => *position,
        }
    }

    /// The ends of a range, in order nearly always, or `None` for the whole text.
    fn any_range() -> impl Strategy<Value = Option<(End, End, bool)>> {
        prop_oneof![
            19 => (any_end(), any_end(), prop::bool::weighted(0.98))
                .prop_map(Some),
            1 => Just(None),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            failure_persistence: None,
            cases: 2048,
            ..ProptestConfig::default()
        })]

        /// A range of a request covers the bytes that the editor means, or is refused.
        #[test]
        fn a_range_is_the_bytes_that_the_editor_means(
            text in any_text(40),
            (one, other) in (any_end(), any_end()),
        ) {
            for (unit, model_unit) in [
                (ColumnUnit::Utf8, Unit::Bytes),
                (ColumnUnit::Utf16, Unit::Utf16),
            ] {
                let model = EditorModel::new(&text, model_unit);
                let (start, end) = (position(&one, &model), position(&other, &model));
                let at = |(line, character)| gen_lsp_types::Position::new(line, character);
                let range = Text::new(text.clone())
                    .unwrap()
                    .range(gen_lsp_types::Range::new(at(start), at(end)), unit);
                let bytes = range.ok().map(|range| range.start().to_usize()..range.end().to_usize());
                prop_assert_eq!(bytes, model.bytes((start, end)));
            }
        }

        /// The text held is the editor's after every message, or a change was refused.
        #[test]
        fn the_text_held_is_the_text_of_the_editor(
            start in any_text(40),
            messages in prop::collection::vec(
                prop::collection::vec((any_range(), any_text(6)), 0..4),
                0..12,
            ),
            in_bytes in any::<bool>(),
        ) {
            let (unit, model_unit) = if in_bytes {
                (ColumnUnit::Utf8, Unit::Bytes)
            } else {
                (ColumnUnit::Utf16, Unit::Utf16)
            };
            let mut documents = opened(&start, unit);
            let mut model = EditorModel::new(&start, model_unit);
            for (version, message) in (2..).zip(messages) {
                let mut is_accepted = true;
                let mut changes = Vec::new();
                for (range, text) in message {
                    let range = range.map(|(one, other, is_ordered)| {
                        let (one, other) = (position(&one, &model), position(&other, &model));
                        if is_ordered { (one.min(other), one.max(other)) } else { (one, other) }
                    });
                    changes.push(match range {
                        Some((start, end)) => part(start, end, &text),
                        None => whole(&text),
                    });
                    is_accepted = is_accepted && model.replace(range, &text);
                }
                let result = documents.change(URI, version, changes);
                prop_assert_eq!(result.is_ok(), is_accepted, "{:?}", result);
                if !is_accepted {
                    break;
                }
                prop_assert_eq!(text(&documents), model.text());
            }
        }
    }
}
