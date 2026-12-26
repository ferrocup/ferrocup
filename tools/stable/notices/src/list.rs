//! The form of a list, which is for a person to read.

use std::collections::HashMap;
use std::fmt::Write;

/// Something that is built into `ferr`, with the texts to pass on for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// What it is, and its version, such as `hashbrown 0.17.1`.
    pub(crate) name: String,
    /// The license, as the project itself gives it.
    pub(crate) license: String,
    /// The name of each text, and the text. It ends with one line feed.
    pub(crate) texts: Vec<(String, String)>,
}

/// A text in the form that a list has it: with no byte-order mark, with line feeds, and with one
/// line feed at its end.
pub(crate) fn text(raw: &str) -> String {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    format!("{}\n", text.trim_end_matches('\n'))
}

/// The list of one target.
pub(crate) fn list(target: &str, crates: &[Entry], toolchain: &[Entry], unicode: &Entry) -> String {
    let mut list = format!(
        "Notices for ferr on {target}\n\n\
         Code or data of each project below is built into this ferr.\n"
    );
    // Where each text was first printed.
    let mut printed = HashMap::new();
    let parts = [
        ("Crates", crates),
        ("What the Rust toolchain adds", toolchain),
        ("Data", std::slice::from_ref(unicode)),
    ];
    for (heading, entries) in parts {
        // Writing to a string never fails.
        let _ = write!(list, "\n\n==== {heading}\n");
        for entry in entries {
            write_entry(&mut list, entry, &mut printed);
        }
    }
    list
}

fn write_entry<'a>(list: &mut String, entry: &'a Entry, printed: &mut HashMap<&'a str, String>) {
    let Entry {
        name,
        license,
        texts,
    } = entry;
    let _ = write!(list, "\n\n{name}\nlicense: {license}\n");
    if !texts.is_empty() {
        list.push('\n');
    }
    for (file, text) in texts {
        if let Some(first) = printed.get(text.as_str()) {
            let _ = write!(list, "\n--- {file}: the same text as {first} above\n");
        } else {
            let _ = write!(list, "\n--- {file}\n{text}");
            printed.insert(text, format!("{file} of {name}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    fn entry(name: &str, texts: &[(&str, &str)]) -> Entry {
        Entry {
            name: name.to_owned(),
            license: "MIT".to_owned(),
            texts: texts
                .iter()
                .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn a_text_is_printed_once_and_named_after_that() {
        let crates = [
            entry("a 1.0.0", &[("LICENSE-MIT", "A's\n"), ("NOTICE", "A's\n")]),
            entry("b 1.0.0", &[("LICENSE", "B's\n")]),
        ];
        let toolchain = [
            entry("c 1.0.0", &[("COPYING", "B's\n")]),
            entry("d 1.0.0", &[]),
        ];
        let unicode = entry("data 1.0.0", &[("license.txt", "Data's\n")]);
        expect![[r"
            Notices for ferr on x

            Code or data of each project below is built into this ferr.


            ==== Crates


            a 1.0.0
            license: MIT


            --- LICENSE-MIT
            A's

            --- NOTICE: the same text as LICENSE-MIT of a 1.0.0 above


            b 1.0.0
            license: MIT


            --- LICENSE
            B's


            ==== What the Rust toolchain adds


            c 1.0.0
            license: MIT


            --- COPYING: the same text as LICENSE of b 1.0.0 above


            d 1.0.0
            license: MIT


            ==== Data


            data 1.0.0
            license: MIT


            --- license.txt
            Data's
        "]]
        .assert_eq(&list("x", &crates, &toolchain, &unicode));
        // Another list starts afresh, so it never names an entry of this one.
        let other = list("y", &[], &toolchain, &unicode);
        assert!(other.contains("--- COPYING\nB's\n"), "{other}");
    }

    #[test]
    fn a_text_has_line_feeds_and_one_at_its_end() {
        for raw in [
            "a\n\nb",
            "a\n\nb\n",
            "a\r\n\r\nb\r\n\r\n",
            "a\r\rb\r",
            "\u{feff}a\n\nb",
        ] {
            assert_eq!(text(raw), "a\n\nb\n", "{raw:?}");
        }
        assert_eq!(text("\n  a \n"), "\n  a \n");
    }
}
