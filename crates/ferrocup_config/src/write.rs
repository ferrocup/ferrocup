//! Writes settings as the text of a `ferrocup.toml`.

use std::borrow::Cow;
use std::fmt::Write;

use ferrocup_text::{PrintedKind, printed_form};

use crate::formatter::{Field, FormatterKey, FormatterSettings};
use crate::keys::{Key, Table};
use crate::patterns::{Entry, PatternList};
use crate::settings::{Origin, Setting, Settings};

impl Settings {
    /// The settings as the text of a `ferrocup.toml`. It has every key, in the order of the design
    /// document, and a comment marks each that the file did not set and that has its default.
    ///
    /// [`read`](crate::read()) gives the same values for it.
    pub fn to_toml(&self) -> String {
        // A field is borrowed as the reader borrows it, to be written to.
        let mut formatter = self.formatter.clone();
        let mut text = String::new();
        for table in Table::ALL {
            let mut keys = Key::all()
                .filter(|key| key.definition().table == table)
                .peekable();
            if let Some(name) = table.name()
                && keys.peek().is_some()
            {
                let _ = write!(text, "\n[{name}]\n");
            }
            for key in keys {
                let (value, origin) = self.written(key, &mut formatter);
                // Writing to a `String` never fails.
                let _ = write!(text, "{} = {value}", key.definition().name);
                if origin == Origin::Default {
                    text += " # default";
                }
                text.push('\n');
            }
        }
        text
    }

    /// The value of a key as TOML, and where it comes from.
    fn written(&self, key: Key, formatter: &mut FormatterSettings) -> (String, Origin) {
        match key {
            Key::JavaVersion => written(&self.java_version, |version| version.number().to_string()),
            Key::Include => written(&self.include, list),
            Key::Exclude => written(&self.exclude, list),
            Key::FerrocupVersion => written(&self.ferrocup_version, |version| toml_string(version)),
            Key::Formatter(key) => (option(key, formatter), self.formatter_origin(key)),
        }
    }
}

fn written<T>(setting: &Setting<T>, write: impl FnOnce(&T) -> String) -> (String, Origin) {
    (write(setting.value()), setting.origin())
}

/// The value of a key of the `formatter` table.
fn option(key: FormatterKey, settings: &mut FormatterSettings) -> String {
    match key.field(settings) {
        Field::IndentWidth(width) => width.to_string(),
        Field::LineWidth(width) => width.to_string(),
        Field::LineEnding(ending) => toml_string(ending.name()),
        Field::Switch(is_on) => is_on.to_string(),
        Field::Marker(text) => toml_string(text),
    }
}

fn list(list: &PatternList) -> String {
    let entries: Vec<String> = list
        .entries()
        .iter()
        .map(Entry::text)
        .map(toml_string)
        .collect();
    format!("[{}]", entries.join(", "))
}

/// `text` as a basic string of TOML, with its quotation marks.
///
/// Each character that a terminal would obey, or that would hide from a reader or reorder the line,
/// is written as its code point. So the string stays on one line and may be in a comment.
pub fn toml_string(text: &str) -> String {
    let mut string = String::from("\"");
    for (character, printed) in text.chars().zip(printed_form(text, PrintedKind::OtherText)) {
        match character {
            '"' | '\\' => {
                string.push('\\');
                string.push(character);
            }
            _ if matches!(printed.text, Cow::Borrowed(_)) => string.push(character),
            // None of them has more than four digits.
            _ => {
                let _ = write!(string, "\\u{:04X}", u32::from(character));
            }
        }
    }
    string.push('"');
    string
}
