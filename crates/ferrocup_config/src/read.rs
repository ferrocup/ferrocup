//! Reading the text of a `ferrocup.toml` into settings, or into every problem it has.

use std::borrow::Cow;
use std::ops::{Range, RangeInclusive};
use std::panic;
use std::thread;

use ferrocup_diagnostics::Severity;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{ColumnUnit, Offset, SourceText, TextRange};
use toml::Spanned;
use toml::de::{DeInteger, DeTable, DeValue};

use crate::closest::closest;
use crate::formatter::{Field, FormatterKey, FormatterSettings, LineEnding, MarkerFault};
use crate::keys::{DefaultValue, Key, Table};
use crate::patterns::{Entry, PatternList};
use crate::problem::{KeyAdvice, Problem, ProblemKind};
use crate::settings::{Origin, Setting, Settings};
use crate::version_line::{FERROCUP_VERSION, first_line_of_the_form, is_exact};

/// A `ferrocup.toml` that was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigFile {
    settings: Option<Settings>,
    problems: Vec<Problem>,
}

impl ConfigFile {
    /// The settings, when the text has no error.
    pub fn settings(&self) -> Option<&Settings> {
        self.settings.as_ref()
    }

    /// Every problem, ordered by place. One about the whole file comes first.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }
}

/// Reads the text of one `ferrocup.toml`. It never fails: what is wrong is in the result.
///
/// Every problem is found in one reading, but for two that are reported alone. A mistake in the TOML
/// leaves no key to check. A file that names another version of Ferrocup than
/// [the running one](crate::FERROCUP_VERSION) may have keys that this version does not know.
pub fn read(text: &SourceText) -> ConfigFile {
    let mut reader = Reader {
        source: text,
        problems: Vec::new(),
    };
    let settings = reader.file();
    let mut problems = reader.problems;
    // Two at one place stay in the order they were found, which follows from the text alone.
    problems.sort_by_key(Problem::range);
    // The parser can report one mistake twice, when it reads a piece of text again to go on.
    problems.dedup();
    let has_error = problems
        .iter()
        .any(|problem| problem.severity() == Severity::Error);
    ConfigFile {
        settings: settings.filter(|_| !has_error),
        problems,
    }
}

/// A key as the parser gives it.
type Name<'a> = Spanned<Cow<'a, str>>;
/// A value as the parser gives it.
type Value<'a> = Spanned<DeValue<'a>>;

struct Reader<'t> {
    source: &'t SourceText,
    problems: Vec<Problem>,
}

/// The value of each key that a file sets and that is right.
#[derive(Default)]
struct Values {
    java_version: Option<Setting<JavaVersion>>,
    include: Option<Setting<PatternList>>,
    exclude: Option<Setting<PatternList>>,
    ferrocup_version: Option<Setting<String>>,
    formatter: FormatterSettings,
    formatter_origins: Vec<(FormatterKey, Origin)>,
    /// Whether the file sets a marker to what none can be.
    has_wrong_marker: bool,
}

impl Values {
    /// The settings, or `None` when a required key has no value.
    fn into_settings(self) -> Option<Settings> {
        Some(Settings {
            java_version: self.java_version?,
            include: self.include.unwrap_or_else(|| default_list(Key::Include)),
            exclude: self.exclude.unwrap_or_else(|| default_list(Key::Exclude)),
            ferrocup_version: self.ferrocup_version?,
            formatter: self.formatter,
            formatter_origins: self.formatter_origins,
        })
    }
}

/// The default of a key whose value is a list of patterns.
pub(crate) fn default_list(key: Key) -> Setting<PatternList> {
    let patterns = match key.definition().default {
        DefaultValue::Patterns(patterns) => patterns,
        DefaultValue::Required | DefaultValue::OfTheFormatter => &[],
    };
    let entries = patterns
        .iter()
        .map(|pattern| Entry {
            text: (*pattern).to_owned(),
            range: None,
        })
        .collect();
    Setting {
        value: PatternList::from_entries(entries).0,
        origin: Origin::Default,
    }
}

impl Reader<'_> {
    fn problem(&mut self, kind: ProblemKind, span: Range<usize>) {
        let range = Some(self.range(span));
        self.problems.push(Problem { kind, range });
    }

    fn file(&mut self) -> Option<Settings> {
        let (top_level, mistakes) = parse(self.source.as_str());
        let settings = self.settings(top_level.get_ref(), mistakes);
        let_go(top_level.into_inner());
        settings
    }

    /// The settings of a file that the parser has read, with the mistakes that it found.
    fn settings(
        &mut self,
        top_level: &DeTable<'_>,
        mistakes: Vec<toml::de::Error>,
    ) -> Option<Settings> {
        if !mistakes.is_empty() {
            for mistake in mistakes {
                let message = mistake.message().to_owned();
                let range = mistake.span().map(|span| self.range(span));
                self.problems.push(Problem {
                    kind: ProblemKind::InvalidToml { message },
                    range,
                });
            }
            return None;
        }
        let not_numbers = not_numbers(top_level);
        if !not_numbers.is_empty() {
            for span in not_numbers {
                let written = self.source.as_str().get(span.clone()).unwrap_or_default();
                let message = format!("`{written}` is not a number");
                self.problem(ProblemKind::InvalidToml { message }, span);
            }
            return None;
        }
        if let Some((version, span)) = other_version(top_level) {
            let named = version.to_owned();
            self.problem(ProblemKind::OtherFerrocupVersion { named }, span);
            return None;
        }
        let mut values = Values::default();
        self.table(top_level, Table::TopLevel, top_level, &mut values);
        self.compare_markers(&values);
        for key in Key::all() {
            let definition = key.definition();
            if definition.default == DefaultValue::Required && !sets(top_level, definition.name) {
                self.problems.push(Problem {
                    kind: ProblemKind::MissingKey {
                        key: definition.name,
                        example: definition.example,
                    },
                    range: None,
                });
            }
        }
        values.into_settings()
    }

    /// Reads the keys of one table of the file whose top level is `top_level`.
    fn table(
        &mut self,
        top_level: &DeTable<'_>,
        table: Table,
        keys: &DeTable<'_>,
        values: &mut Values,
    ) {
        for (name, value) in keys {
            if let Some(key) = Key::named(table, name.get_ref()) {
                self.key(key, name, value, values);
            } else if table == Table::TopLevel
                && let Some((its_name, inner)) = Table::named(name.get_ref())
            {
                if let DeValue::Table(keys) = value.get_ref() {
                    // This goes no deeper, because only the top level holds a table.
                    self.table(top_level, inner, keys, values);
                } else {
                    let kind = ProblemKind::WrongType {
                        key: its_name,
                        is_entry: false,
                        expected: "a table",
                        found: type_of(value.get_ref()),
                        example: format!("[{its_name}]"),
                    };
                    self.problem(kind, value.span());
                }
            } else {
                let kind = ProblemKind::UnknownKey {
                    key: name.get_ref().clone().into_owned(),
                    table: table.name(),
                    advice: advice(top_level, table, name.get_ref()),
                };
                self.problem(kind, name.span());
            }
        }
    }

    /// Reads the value of one key.
    fn key(&mut self, key: Key, name: &Name<'_>, value: &Value<'_>, values: &mut Values) {
        let origin = Origin::File {
            key: self.range(name.span()),
            value: self.range(value.span()),
        };
        match key {
            Key::JavaVersion => {
                values.java_version = self
                    .java_version(value)
                    .map(|value| Setting { value, origin });
            }
            Key::Include => {
                values.include = self.list(key, value).map(|value| Setting { value, origin });
            }
            Key::Exclude => {
                values.exclude = self.list(key, value).map(|value| Setting { value, origin });
            }
            Key::FerrocupVersion => {
                values.ferrocup_version = self
                    .ferrocup_version(name, value)
                    .map(|value| Setting { value, origin });
            }
            Key::Formatter(key) => {
                if self.option(key, value, values) {
                    values.formatter_origins.push((key, origin));
                }
            }
        }
    }

    /// Reports the value of a key, or one entry of its list, as being of the wrong type.
    fn wrong_type(&mut self, key: Key, is_entry: bool, expected: &'static str, value: &Value<'_>) {
        let definition = key.definition();
        let kind = ProblemKind::WrongType {
            key: definition.name,
            is_entry,
            expected,
            found: type_of(value.get_ref()),
            example: format!("{} = {}", definition.name, definition.example),
        };
        self.problem(kind, value.span());
    }

    /// Reads the value of one key of the `formatter` table, and says whether it is right.
    fn option(&mut self, key: FormatterKey, value: &Value<'_>, values: &mut Values) -> bool {
        match key.field(&mut values.formatter) {
            Field::IndentWidth(field) => {
                let width = self.width(key, 1..=16, value);
                let width = width.and_then(|width| u8::try_from(width).ok());
                set(field, width)
            }
            Field::LineWidth(field) => set(field, self.width(key, 1..=1000, value)),
            Field::LineEnding(field) => set(field, self.line_ending(key, value)),
            Field::Switch(field) => set(field, self.switch(key, value)),
            Field::Marker(field) => {
                let is_right = set(field, self.marker(key, value));
                values.has_wrong_marker |= !is_right;
                is_right
            }
        }
    }

    /// Reads a whole number in `range`.
    fn width(
        &mut self,
        key: FormatterKey,
        range: RangeInclusive<u16>,
        value: &Value<'_>,
    ) -> Option<u16> {
        let DeValue::Integer(integer) = value.get_ref() else {
            self.wrong_type(Key::Formatter(key), false, "a whole number", value);
            return None;
        };
        let width = number(integer).filter(|width| range.contains(width));
        if width.is_none() {
            let definition = key.definition();
            let kind = ProblemKind::NumberOutOfRange {
                key: definition.name,
                written: self.written(value),
                range,
                example: definition.example,
            };
            self.problem(kind, value.span());
        }
        width
    }

    fn line_ending(&mut self, key: FormatterKey, value: &Value<'_>) -> Option<LineEnding> {
        let DeValue::String(name) = value.get_ref() else {
            self.wrong_type(Key::Formatter(key), false, "a string", value);
            return None;
        };
        let ending = LineEnding::named(name);
        if ending.is_none() {
            let written = name.clone().into_owned();
            self.problem(ProblemKind::UnknownLineEnding { written }, value.span());
        }
        ending
    }

    fn switch(&mut self, key: FormatterKey, value: &Value<'_>) -> Option<bool> {
        let DeValue::Boolean(is_on) = value.get_ref() else {
            self.wrong_type(Key::Formatter(key), false, "`true` or `false`", value);
            return None;
        };
        Some(*is_on)
    }

    fn marker(&mut self, key: FormatterKey, value: &Value<'_>) -> Option<String> {
        let DeValue::String(text) = value.get_ref() else {
            self.wrong_type(Key::Formatter(key), false, "a string", value);
            return None;
        };
        let mut is_right = true;
        for fault in MarkerFault::all_of(text) {
            is_right = false;
            let kind = ProblemKind::InvalidMarker {
                key: key.definition().name,
                written: text.clone().into_owned(),
                fault,
            };
            self.problem(kind, value.span());
        }
        is_right.then(|| text.clone().into_owned())
    }

    /// Reports two markers that are the same, at the one that comes later in the file.
    fn compare_markers(&mut self, values: &Values) {
        let settings = &values.formatter;
        if values.has_wrong_marker || settings.off_marker != settings.on_marker {
            return;
        }
        let place = |key| {
            values.formatter_origins.iter().find_map(|&(set, origin)| {
                let Origin::File { value, .. } = origin else {
                    return None;
                };
                (set == key).then_some(value)
            })
        };
        let off = (FormatterKey::OffMarker, place(FormatterKey::OffMarker));
        let on = (FormatterKey::OnMarker, place(FormatterKey::OnMarker));
        // One that is not set has no place, and comes before any that has one.
        let (first, second) = if off.1 < on.1 { (off, on) } else { (on, off) };
        self.problems.push(Problem {
            kind: ProblemKind::SameMarkers {
                key: second.0.definition().name,
                written: settings.off_marker.clone(),
                other: first.0.definition().name,
                other_is_default: first.1.is_none(),
            },
            range: second.1,
        });
    }

    /// A value as it is written in the file.
    fn written(&self, value: &Value<'_>) -> String {
        let written = self.source.as_str().get(value.span());
        written.unwrap_or_default().to_owned()
    }

    fn java_version(&mut self, value: &Value<'_>) -> Option<JavaVersion> {
        let DeValue::Integer(integer) = value.get_ref() else {
            self.wrong_type(Key::JavaVersion, false, "a whole number", value);
            return None;
        };
        let version = number(integer)
            .and_then(|number| u8::try_from(number).ok())
            .and_then(JavaVersion::new);
        if version.is_none() {
            let written = self.written(value);
            // A number too large to hold is newer than any version, unless it is below zero.
            let is_newer = match number(integer) {
                Some(number) => number > u16::from(JavaVersion::NEWEST.number()),
                None => !integer.as_str().starts_with('-'),
            };
            let kind = if is_newer {
                ProblemKind::JavaVersionTooNew { written }
            } else {
                ProblemKind::JavaVersionTooOld { written }
            };
            self.problem(kind, value.span());
        }
        version
    }

    fn list(&mut self, key: Key, value: &Value<'_>) -> Option<PatternList> {
        let DeValue::Array(array) = value.get_ref() else {
            self.wrong_type(key, false, "a list of strings", value);
            return None;
        };
        let mut entries = Vec::new();
        for item in array {
            if let DeValue::String(text) = item.get_ref() {
                entries.push(Entry {
                    text: text.clone().into_owned(),
                    range: Some(self.range(item.span())),
                });
            } else {
                self.wrong_type(key, true, "a string", item);
            }
        }
        let (list, faults) = PatternList::from_entries(entries);
        for (index, fault) in faults {
            if let Some(entry) = list.entries().get(index) {
                self.problems.push(Problem {
                    kind: ProblemKind::InvalidPattern {
                        key: key.definition().name,
                        written: entry.text.clone(),
                        fault,
                    },
                    range: entry.range,
                });
            }
        }
        Some(list)
    }

    fn ferrocup_version(&mut self, name: &Name<'_>, value: &Value<'_>) -> Option<String> {
        // Another reader must find the same key, and so the same version.
        let first = first_line_of_the_form(self.source.as_str());
        if let Some(first) = &first
            && first.start < name.span().start
        {
            let line = self.line(first.start);
            self.problem(ProblemKind::FerrocupVersionHidden { line }, name.span());
        }
        let DeValue::String(version) = value.get_ref() else {
            self.wrong_type(Key::FerrocupVersion, false, "a string", value);
            return None;
        };
        if !is_exact(version) {
            let written = version.clone().into_owned();
            self.problem(
                ProblemKind::InexactFerrocupVersion { written },
                value.span(),
            );
            return None;
        }
        // With no such line before the key, the key's own line is the first if it has the form.
        if first.is_none_or(|first| first.start > name.span().start) {
            self.problem(ProblemKind::FerrocupVersionForm, name.span());
        }
        Some(version.clone().into_owned())
    }

    /// The number, from 1, of the line that holds the byte at `at`.
    fn line(&self, at: usize) -> u64 {
        self.source
            .line_column(self.place(at), ColumnUnit::Utf8)
            .map_or(1, |place| u64::from(place.line) + 1)
    }

    /// A stretch of the text as the parser gives it.
    fn range(&self, span: Range<usize>) -> TextRange {
        let start = self.place(span.start);
        TextRange::new(start, self.place(span.end)).unwrap_or(TextRange::empty(start))
    }

    /// The last place in the text that is not after `at`.
    ///
    /// The parser reports a mistake at the end of a line at its line feed. After a carriage return,
    /// that is inside the line ending, which is no place in a [`SourceText`].
    fn place(&self, at: usize) -> Offset {
        let text = self.source.as_str();
        let mut at = text.floor_char_boundary(at);
        let bytes = text.as_bytes();
        if bytes.get(at) == Some(&b'\n') && at > 0 && bytes.get(at - 1) == Some(&b'\r') {
            at -= 1;
        }
        // A `SourceText` has no more bytes than a `u32` counts.
        Offset::from_usize(at).unwrap_or(Offset::new(u32::MAX))
    }
}

/// The size of the stack, in bytes, of the thread that the parser of the `toml` crate runs on.
///
/// The parser lets go of a value that it does not keep, such as that of a key that is set twice, by
/// calling itself once for each table inside another. Its limits, which [`let_go`] describes, allow
/// some 6,500 of them. On macOS those take 3.3 MiB of stack in a build with no optimization.
const STACK_SIZE: usize = 32 * 1024 * 1024;

/// What the parser of the `toml` crate gives for `text`, and the mistakes that it found.
///
/// It runs on a thread of its own, because the caller's stack may be too small for it.
fn parse(text: &str) -> (Spanned<DeTable<'_>>, Vec<toml::de::Error>) {
    thread::scope(|scope| {
        let parser = thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || DeTable::parse_recoverable(text));
        match parser {
            Ok(parser) => parser
                .join()
                .unwrap_or_else(|panic| panic::resume_unwind(panic)),
            // A browser has no threads. The playground reports a stack that is too small there.
            Err(_) => DeTable::parse_recoverable(text),
        }
    })
}

/// The place of each whole number that the parser gives and that TOML does not have.
///
/// The parser gives two kinds with no mistake: a radix and no digit, such as `0x`, and digits with
/// a `_` among them that other characters follow, such as `1_7x`. Read as a number, one of them
/// would be taken for a number that is too large.
fn not_numbers(top_level: &DeTable<'_>) -> Vec<Range<usize>> {
    let mut places = Vec::new();
    // The tables may be thousands deep, as `let_go` says, so this does not call itself either.
    let mut left: Vec<&Value<'_>> = top_level.values().collect();
    while let Some(value) = left.pop() {
        match value.get_ref() {
            DeValue::Integer(integer) if !has_digits_alone(integer) => places.push(value.span()),
            DeValue::Table(table) => left.extend(table.values()),
            DeValue::Array(array) => left.extend(array.iter()),
            _ => {}
        }
    }
    places
}

/// Whether what the parser gives for a whole number is a sign at most, and then digits of its
/// radix and nothing else. The parser has taken out each `_`.
fn has_digits_alone(integer: &DeInteger<'_>) -> bool {
    let written = integer.as_str();
    let digits = written.strip_prefix(['+', '-']).unwrap_or(written);
    !digits.is_empty() && digits.chars().all(|digit| digit.is_digit(integer.radix()))
}

/// Lets go of what the parser gave, one value at a time.
///
/// The parser limits how deep values are inside each other, and how many parts one key has. It does
/// not limit the two together, so a file of a few kilobytes can put thousands of tables inside each
/// other. Rust would let go of them by calling itself once for each, and a small stack does not
/// hold that many calls.
///
/// The two limits were read in the source of `toml` 1.2.3 (MIT or Apache-2.0), in `key.rs`,
/// `value.rs` and `mod.rs` of its `src/de/parser`. None of it is copied.
fn let_go(top_level: DeTable<'_>) {
    let mut left = vec![DeValue::Table(top_level)];
    while let Some(value) = left.pop() {
        match value {
            DeValue::Table(table) => {
                left.extend(table.into_iter().map(|(_, value)| value.into_inner()));
            }
            DeValue::Array(array) => left.extend(array.into_iter().map(Spanned::into_inner)),
            _ => {}
        }
    }
}

/// Sets a field to the value that was read, and says whether there was one.
fn set<T>(field: &mut T, value: Option<T>) -> bool {
    match value {
        Some(value) => {
            *field = value;
            true
        }
        None => false,
    }
}

/// The version of Ferrocup that the file names, and its place, when it is one exact version and not
/// the running one.
fn other_version<'a>(top_level: &'a DeTable<'_>) -> Option<(&'a str, Range<usize>)> {
    let name = Key::FerrocupVersion.definition().name;
    let (_, value) = top_level.iter().find(|(key, _)| key.get_ref() == name)?;
    match value.get_ref() {
        DeValue::String(version) if is_exact(version) && version != FERROCUP_VERSION => {
            Some((version, value.span()))
        }
        _ => None,
    }
}

/// Whether a table has a key with this name.
fn sets(table: &DeTable<'_>, name: &str) -> bool {
    table.keys().any(|key| key.get_ref() == name)
}

/// What to say of a key that is not known in `table`.
fn advice(top_level: &DeTable<'_>, table: Table, name: &str) -> KeyAdvice {
    let elsewhere = Table::ALL
        .into_iter()
        .find(|other| *other != table && other.key_names().any(|known| known == name));
    let Some(elsewhere) = elsewhere else {
        return closest(name, table.key_names()).map_or(KeyAdvice::NoKeys, KeyAdvice::Closest);
    };
    let is_set_there = match elsewhere.name() {
        None => sets(top_level, name),
        Some(its_name) => top_level.iter().any(|(key, value)| {
            key.get_ref() == its_name
                && matches!(value.get_ref(), DeValue::Table(keys) if sets(keys, name))
        }),
    };
    if is_set_there {
        KeyAdvice::SetWhereItBelongs
    } else if let Some((its_name, _)) = Table::named(name) {
        KeyAdvice::IsATable(its_name)
    } else {
        KeyAdvice::BelongsIn(elsewhere.name())
    }
}

/// The type of a value, for a message.
fn type_of(value: &DeValue<'_>) -> &'static str {
    match value {
        DeValue::String(_) => "a string",
        DeValue::Integer(_) => "a whole number",
        DeValue::Float(_) => "a floating-point number",
        DeValue::Boolean(_) => "a boolean",
        DeValue::Datetime(_) => "a date or a time",
        DeValue::Array(_) => "a list",
        DeValue::Table(_) => "a table",
    }
}

/// The number that an integer stands for, or `None` when it does not fit.
fn number(integer: &DeInteger<'_>) -> Option<u16> {
    u16::from_str_radix(integer.as_str(), integer.radix()).ok()
}
