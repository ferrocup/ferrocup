//! Reading the text of a `ferrocup.toml` into settings.

use std::borrow::Cow;
use std::ops::Range;

use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};
use toml::Spanned;
use toml::de::{DeInteger, DeTable, DeValue};

use crate::keys::{DefaultValue, Key, Table};
use crate::settings::{Entry, Origin, Setting, Settings};
use crate::version_line::{FERROCUP_VERSION, first_line_of_the_form, is_exact};

/// A `ferrocup.toml` that was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigFile {
    settings: Option<Settings>,
}

impl ConfigFile {
    /// The settings, when the text has no mistake.
    pub fn settings(&self) -> Option<&Settings> {
        self.settings.as_ref()
    }
}

/// Reads the text of one `ferrocup.toml`. It never fails: a text with a mistake gives a
/// [`ConfigFile`] with no settings.
///
/// A text that names another version of Ferrocup than [the running one](crate::FERROCUP_VERSION)
/// has a mistake, whatever else it says.
///
/// An entry of `include` or `exclude` may be any string. What it matches, and whether it can match at
/// all, is not looked at.
pub fn read(text: &SourceText) -> ConfigFile {
    let mut reader = Reader {
        text: text.as_str(),
        has_mistake: false,
    };
    let settings = reader.file();
    ConfigFile {
        settings: settings.filter(|_| !reader.has_mistake),
    }
}

/// A key as the parser gives it.
type Name<'a> = Spanned<Cow<'a, str>>;
/// A value as the parser gives it.
type Value<'a> = Spanned<DeValue<'a>>;

struct Reader<'t> {
    text: &'t str,
    has_mistake: bool,
}

/// The value of each key that a file sets and that is right.
#[derive(Default)]
struct Values {
    java_version: Option<Setting<JavaVersion>>,
    include: Option<Setting<Vec<Entry>>>,
    exclude: Option<Setting<Vec<Entry>>>,
    ferrocup_version: Option<Setting<String>>,
}

impl Values {
    /// The settings, or `None` when a required key has no value.
    fn into_settings(self) -> Option<Settings> {
        Some(Settings {
            java_version: self.java_version?,
            include: self.include.unwrap_or_else(|| default_list(Key::Include)),
            exclude: self.exclude.unwrap_or_else(|| default_list(Key::Exclude)),
            ferrocup_version: self.ferrocup_version?,
        })
    }
}

/// The default of a key whose value is a list of patterns.
fn default_list(key: Key) -> Setting<Vec<Entry>> {
    let patterns = match key.definition().default {
        DefaultValue::Patterns(patterns) => patterns,
        DefaultValue::Required => &[],
    };
    Setting {
        value: patterns
            .iter()
            .map(|pattern| Entry {
                text: (*pattern).to_owned(),
                range: None,
            })
            .collect(),
        origin: Origin::Default,
    }
}

impl Reader<'_> {
    fn mistake(&mut self) {
        self.has_mistake = true;
    }

    fn file(&mut self) -> Option<Settings> {
        let (top_level, mistakes) = DeTable::parse_recoverable(self.text);
        if !mistakes.is_empty() {
            self.mistake();
            return None;
        }
        let top_level = top_level.get_ref();
        if names_another_version(top_level) {
            self.mistake();
            return None;
        }
        let mut values = Values::default();
        self.table(Table::TopLevel, top_level, &mut values);
        for key in Key::ALL {
            let definition = key.definition();
            if definition.default == DefaultValue::Required
                && !top_level
                    .keys()
                    .any(|name| name.get_ref() == definition.name)
            {
                self.mistake();
            }
        }
        values.into_settings()
    }

    /// Reads the keys of one table.
    fn table(&mut self, table: Table, keys: &DeTable<'_>, values: &mut Values) {
        for (name, value) in keys {
            if let Some(key) = Key::named(table, name.get_ref()) {
                self.key(key, name, value, values);
            } else if table == Table::TopLevel
                && let Some(inner) = Table::named(name.get_ref())
            {
                match value.get_ref() {
                    // This goes no deeper, because only the top level holds a table.
                    DeValue::Table(keys) => self.table(inner, keys, values),
                    _ => self.mistake(),
                }
            } else {
                self.mistake();
            }
        }
    }

    /// Reads the value of one key.
    fn key(&mut self, key: Key, name: &Name<'_>, value: &Value<'_>, values: &mut Values) {
        let origin = Origin::File {
            key: range(name.span()),
            value: range(value.span()),
        };
        match key {
            Key::JavaVersion => {
                values.java_version = self
                    .java_version(value)
                    .map(|value| Setting { value, origin });
            }
            Key::Include => {
                values.include = self.list(value).map(|value| Setting { value, origin });
            }
            Key::Exclude => {
                values.exclude = self.list(value).map(|value| Setting { value, origin });
            }
            Key::FerrocupVersion => {
                values.ferrocup_version = self
                    .ferrocup_version(name, value)
                    .map(|value| Setting { value, origin });
            }
        }
    }

    fn java_version(&mut self, value: &Value<'_>) -> Option<JavaVersion> {
        let version = match value.get_ref() {
            DeValue::Integer(integer) => number(integer).and_then(JavaVersion::new),
            _ => None,
        };
        if version.is_none() {
            self.mistake();
        }
        version
    }

    fn list(&mut self, value: &Value<'_>) -> Option<Vec<Entry>> {
        let DeValue::Array(array) = value.get_ref() else {
            self.mistake();
            return None;
        };
        let mut entries = Vec::new();
        for item in array {
            if let DeValue::String(text) = item.get_ref() {
                entries.push(Entry {
                    text: text.clone().into_owned(),
                    range: Some(range(item.span())),
                });
            } else {
                self.mistake();
            }
        }
        Some(entries)
    }

    fn ferrocup_version(&mut self, name: &Name<'_>, value: &Value<'_>) -> Option<String> {
        let DeValue::String(version) = value.get_ref() else {
            self.mistake();
            return None;
        };
        // Another reader must find the same key, and so the same version.
        if !is_exact(version) || first_line_of_the_form(self.text) != Some(name.span()) {
            self.mistake();
            return None;
        }
        Some(version.clone().into_owned())
    }
}

/// Whether the file names one exact version of Ferrocup that is not the running one.
fn names_another_version(top_level: &DeTable<'_>) -> bool {
    top_level.iter().any(|(name, value)| {
        Key::named(Table::TopLevel, name.get_ref()) == Some(Key::FerrocupVersion)
            && matches!(
                value.get_ref(),
                DeValue::String(version) if is_exact(version) && version != FERROCUP_VERSION
            )
    })
}

/// The number an integer stands for, or `None` when it does not fit.
fn number(integer: &DeInteger<'_>) -> Option<u8> {
    u8::from_str_radix(integer.as_str(), integer.radix()).ok()
}

/// A place in a [`SourceText`], which has no more bytes than a `u32` counts, as the parser gives it.
fn range(span: Range<usize>) -> TextRange {
    let offset = |at| Offset::from_usize(at).unwrap_or(Offset::new(u32::MAX));
    let start = offset(span.start);
    TextRange::new(start, offset(span.end)).unwrap_or(TextRange::empty(start))
}
