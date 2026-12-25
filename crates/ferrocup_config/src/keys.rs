//! Every key of a `ferrocup.toml`, defined once.

use crate::formatter::FormatterKey;

/// A table of a `ferrocup.toml`. The top level counts as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Table {
    TopLevel,
    /// The formatter's options.
    Formatter,
    /// The linter's settings. It has no keys yet.
    Linter,
}

impl Table {
    /// Every table.
    pub(crate) const ALL: [Self; 3] = [Self::TopLevel, Self::Formatter, Self::Linter];

    /// The tables with a name, which are keys of the top level.
    pub(crate) const NAMED: [(&'static str, Self); 2] =
        [("formatter", Self::Formatter), ("linter", Self::Linter)];

    /// The name of the table, or `None` for the top level.
    pub(crate) fn name(self) -> Option<&'static str> {
        Self::NAMED
            .into_iter()
            .find_map(|(name, table)| (table == self).then_some(name))
    }

    /// The names that a key of this table may have: the keys that set a value, and then, at the top
    /// level, the tables.
    pub(crate) fn key_names(self) -> impl Iterator<Item = &'static str> {
        let keys = Key::all()
            .map(Key::definition)
            .filter(move |definition| definition.table == self)
            .map(|definition| definition.name);
        let tables = Self::NAMED
            .into_iter()
            .filter(move |_| self == Self::TopLevel)
            .map(|(name, _)| name);
        keys.chain(tables)
    }

    /// The table with this name, and the name.
    pub(crate) fn named(name: &str) -> Option<(&'static str, Self)> {
        Self::NAMED
            .into_iter()
            .find(|(its_name, _)| *its_name == name)
    }
}

/// A key that sets a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    JavaVersion,
    Include,
    Exclude,
    FerrocupVersion,
    Formatter(FormatterKey),
}

/// What a key means when a file does not set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefaultValue {
    /// Nothing: a file must set it.
    Required,
    /// These patterns.
    Patterns(&'static [&'static str]),
    /// What [`FormatterSettings::default`](crate::FormatterSettings) has.
    OfTheFormatter,
}

/// The definition of one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Definition {
    pub(crate) name: &'static str,
    /// The table it is a key of.
    pub(crate) table: Table,
    pub(crate) default: DefaultValue,
    /// A value that would be right, as it is written.
    pub(crate) example: &'static str,
}

impl Key {
    /// Every key: those of the top level in the order that the design document lists them, and then
    /// those of the `formatter` table.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        [
            Self::JavaVersion,
            Self::Include,
            Self::Exclude,
            Self::FerrocupVersion,
        ]
        .into_iter()
        .chain(FormatterKey::ALL.into_iter().map(Self::Formatter))
    }

    pub(crate) const fn definition(self) -> Definition {
        let (name, table, default, example) = match self {
            Self::JavaVersion => (
                "java-version",
                Table::TopLevel,
                DefaultValue::Required,
                "17",
            ),
            Self::Include => (
                "include",
                Table::TopLevel,
                DefaultValue::Patterns(&["*.java"]),
                "[\"*.java\"]",
            ),
            Self::Exclude => (
                "exclude",
                Table::TopLevel,
                DefaultValue::Patterns(&[]),
                "[\"src/generated/\"]",
            ),
            // No other version than the running one is right.
            Self::FerrocupVersion => (
                "ferrocup-version",
                Table::TopLevel,
                DefaultValue::Required,
                concat!("\"", env!("CARGO_PKG_VERSION"), "\""),
            ),
            Self::Formatter(key) => return key.definition(),
        };
        Definition {
            name,
            table,
            default,
            example,
        }
    }

    /// The key with this name in this table.
    pub(crate) fn named(table: Table, name: &str) -> Option<Self> {
        Self::all().find(|key| {
            let definition = key.definition();
            definition.table == table && definition.name == name
        })
    }
}
