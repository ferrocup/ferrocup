//! What the Rust toolchain builds into `ferr`, from a file that is kept by hand.
//!
//! The top of that file says what its form is. It names the toolchain it was written for, so that a
//! person reads it again when the toolchain moves.

use std::collections::HashMap;

use crate::list::{Entry, text};

/// How the license of an item with no text ends.
const NO_NOTICE: &str = ", which asks for no notice";

/// What the toolchain adds to some of the builds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Item {
    /// The targets whose builds hold it.
    targets: Vec<String>,
    entry: Entry,
}

/// The entries of the items that the build for `target` holds.
pub(crate) fn of_target(items: &[Item], target: &str) -> Vec<Entry> {
    items
        .iter()
        .filter(|item| item.targets.iter().any(|named| named == target))
        .map(|item| item.entry.clone())
        .collect()
}

/// Reads the items. `pinned` is the text of `rust-toolchain.toml`, and `targets` are the ones of a
/// release.
pub(crate) fn read(file: &str, pinned: &str, targets: &[&str]) -> Result<Vec<Item>, String> {
    let pinned = channel(pinned)?;
    let written_for = file
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("toolchain: "))
        .ok_or("its first line is not `toolchain: ` and a version")?;
    if written_for != pinned {
        return Err(format!(
            "it was written for Rust {written_for}, and the toolchain is now {pinned}. Read again \
             what the toolchain builds into `ferr`, and change the file to match"
        ));
    }
    // Each text so far, by the words that a later item names it with.
    let mut texts = HashMap::new();
    let mut items = Vec::new();
    for item in file.split("\n=== ").skip(1) {
        items.push(read_item(item, targets, &mut texts)?);
    }
    if items.is_empty() {
        return Err("it has no item".to_owned());
    }
    for target in targets {
        if of_target(&items, target).is_empty() {
            return Err(format!("no item is for {target}"));
        }
    }
    Ok(items)
}

/// The version that `rust-toolchain.toml` pins.
fn channel(pinned: &str) -> Result<&str, String> {
    pinned
        .lines()
        .find_map(|line| line.strip_prefix("channel = \"")?.strip_suffix('"'))
        .ok_or_else(|| "rust-toolchain.toml names no channel".to_owned())
}

/// Reads one item, from after its `=== `.
fn read_item(
    item: &str,
    targets: &[&str],
    known: &mut HashMap<String, String>,
) -> Result<Item, String> {
    let mut parts = item.split("\n--- ");
    let mut head = parts.next().unwrap_or_default().lines();
    let name = head.next().unwrap_or_default();
    let mut field = |key: &str| {
        head.next()
            .and_then(|line| line.strip_prefix(key))
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("{name}: no line `{key}` where one is expected"))
    };
    let named = field("targets: ")?;
    let license = field("license: ")?;
    if let Some(line) = head.find(|line| !line.is_empty()) {
        return Err(format!("{name}: `{line}` is in no text"));
    }
    let named: Vec<_> = if named == "all" {
        targets.iter().map(|&target| target.to_owned()).collect()
    } else {
        named.split(' ').map(str::to_owned).collect()
    };
    if let Some(unknown) = named.iter().find(|name| !targets.contains(&name.as_str())) {
        return Err(format!("{name}: `{unknown}` is not a target of a release"));
    }
    let texts = parts
        .map(|part| {
            let (first, rest) = part.split_once('\n').unwrap_or((part, ""));
            let same = first
                .split_once(": the same text as ")
                .and_then(|(file, rest)| Some((file, rest.strip_suffix(" above")?)));
            let (file, text) = match same {
                Some((file, other)) if rest.trim().is_empty() => {
                    let text = known.get(other);
                    let text = text.ok_or_else(|| format!("{name}: no `{other}` is above"))?;
                    (file, text.clone())
                }
                Some(_) => return Err(format!("{name}: `{first}` has a text of its own")),
                None if rest.trim().is_empty() => {
                    return Err(format!("{name}: `{first}` has no text"));
                }
                None => (first, text(rest)),
            };
            known.insert(format!("{file} of {name}"), text.clone());
            Ok((file.to_owned(), text))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if texts.is_empty() && !license.ends_with(NO_NOTICE) {
        return Err(format!(
            "{name}: it has no text, and its license does not end with `{NO_NOTICE}`"
        ));
    }
    Ok(Item {
        targets: named,
        entry: Entry {
            name: name.to_owned(),
            license: license.to_owned(),
            texts,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINNED: &str = "[toolchain]\nchannel = \"1.2.3\"\n";

    const FILE: &str = "\
toolchain: 1.2.3

What the file is.

=== std 1.2.3
targets: all
license: MIT

--- LICENSE
std's

  a line
---- not the start of a text

=== libc 4.5.6
targets: b c
license: MIT AND X

--- COPYING
libc's
--- LICENSE: the same text as LICENSE of std 1.2.3 above

=== start files
targets: c
license: X, which asks for no notice
";

    #[test]
    fn each_target_has_the_items_that_name_it() {
        let items = read(FILE, PINNED, &["a", "b", "c"]).unwrap();
        let names = |target| -> Vec<String> {
            let entries = of_target(&items, target);
            entries.into_iter().map(|entry| entry.name).collect()
        };
        assert_eq!(names("a"), ["std 1.2.3"]);
        assert_eq!(names("b"), ["std 1.2.3", "libc 4.5.6"]);
        assert_eq!(names("c"), ["std 1.2.3", "libc 4.5.6", "start files"]);
        let text = "std's\n\n  a line\n---- not the start of a text\n";
        let of = |file: &str, text: &str| (file.to_owned(), text.to_owned());
        assert_eq!(
            of_target(&items, "c")[1..],
            [
                Entry {
                    name: "libc 4.5.6".to_owned(),
                    license: "MIT AND X".to_owned(),
                    texts: vec![of("COPYING", "libc's\n"), of("LICENSE", text)],
                },
                Entry {
                    name: "start files".to_owned(),
                    license: "X, which asks for no notice".to_owned(),
                    texts: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn a_part_written_for_another_toolchain_stops_the_tool() {
        let error = read(FILE, &PINNED.replace("1.2.3", "1.2.4"), &["a", "b", "c"]).unwrap_err();
        assert!(
            error.starts_with("it was written for Rust 1.2.3, and the toolchain is now 1.2.4"),
            "{error}"
        );
    }

    #[test]
    fn a_mistake_in_the_file_is_named() {
        let targets = ["a", "b", "c"];
        for (from, to, says) in [
            ("toolchain: 1.2.3", "Rust 1.2.3", "its first line"),
            ("targets: b c", "targets: b d", "`d` is not a target"),
            ("targets: b c\n", "", "no line `targets: `"),
            ("license: MIT AND X\n", "", "no line `license: `"),
            (
                "license: MIT\n",
                "license: MIT\nmore\n",
                "`more` is in no text",
            ),
            (
                "LICENSE of std 1.2.3",
                "LICENSE of c 1",
                "no `LICENSE of c 1` is above",
            ),
            (
                "of std 1.2.3 above\n",
                "of std 1.2.3 above\nx\n",
                "a text of its own",
            ),
            ("libc's\n", "", "`COPYING` has no text"),
            ("X, which asks for no notice", "X", "it has no text"),
            ("targets: all", "targets: b", "no item is for a"),
        ] {
            let error = read(&FILE.replace(from, to), PINNED, &targets).unwrap_err();
            assert!(error.contains(says), "{to:?}: {error}");
        }
    }
}
