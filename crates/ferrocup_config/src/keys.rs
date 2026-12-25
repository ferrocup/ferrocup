//! Every key of a `ferrocup.toml`, defined once.

/// A table of a `ferrocup.toml`. The top level counts as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Table {
    TopLevel,
    /// The formatter's options. It has no keys yet.
    Formatter,
    /// The linter's settings. It has no keys yet.
    Linter,
}

impl Table {
    /// The tables with a name, which are keys of the top level.
    pub(crate) const NAMED: [(&'static str, Self); 2] =
        [("formatter", Self::Formatter), ("linter", Self::Linter)];

    /// The table with this name.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .into_iter()
            .find_map(|(its_name, table)| (its_name == name).then_some(table))
    }
}

/// A key that sets a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    JavaVersion,
    Include,
    Exclude,
    FerrocupVersion,
}

/// What a key means when a file does not set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefaultValue {
    /// Nothing: a file must set it.
    Required,
    /// These patterns.
    Patterns(&'static [&'static str]),
}

/// The definition of one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Definition {
    pub(crate) name: &'static str,
    /// The table it is a key of.
    pub(crate) table: Table,
    pub(crate) default: DefaultValue,
}

impl Key {
    /// Every key, in the order that the design document lists them.
    pub(crate) const ALL: [Self; 4] = [
        Self::JavaVersion,
        Self::Include,
        Self::Exclude,
        Self::FerrocupVersion,
    ];

    pub(crate) const fn definition(self) -> Definition {
        let (name, table, default) = match self {
            Self::JavaVersion => ("java-version", Table::TopLevel, DefaultValue::Required),
            Self::Include => (
                "include",
                Table::TopLevel,
                DefaultValue::Patterns(&["*.java"]),
            ),
            Self::Exclude => ("exclude", Table::TopLevel, DefaultValue::Patterns(&[])),
            Self::FerrocupVersion => ("ferrocup-version", Table::TopLevel, DefaultValue::Required),
        };
        Definition {
            name,
            table,
            default,
        }
    }

    /// The key with this name in this table.
    pub(crate) fn named(table: Table, name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| {
            let definition = key.definition();
            definition.table == table && definition.name == name
        })
    }
}
