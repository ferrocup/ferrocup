//! Fuzzes the reading of `.gitignore` text and the matching of a path. No text and no path may make it
//! panic or hang, and for every one of them:
//!
//! - each line of the text is an entry;
//! - the entry that matches is one that can;
//! - the answer for a path is the same whether its folders are asked one by one from the top or all
//!   at once.
//!
//! An input is a path, the text of a `.gitignore` file in the highest folder, and the text of one in
//! the first folder of the path, with a zero byte after each. What cannot be in a path is left out
//! of it. An odd first byte makes the path a folder.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file"
)]

use ferrocup_config::{Kind, Match, PatternList, TextPath, find_match};
use libfuzzer_sys::fuzz_target;

/// The most bytes that Linux takes in a path.
const LONGEST_PATH: usize = 4096;

fn path(bytes: &[u8]) -> Option<TextPath> {
    let bytes = bytes.get(..LONGEST_PATH).unwrap_or(bytes);
    let text = String::from_utf8_lossy(bytes);
    let names: Vec<&str> = text
        .split('/')
        .filter(|name| !matches!(*name, "" | "." | ".."))
        .collect();
    TextPath::new(names.join("/"))
}

fn check(lists: &[(&TextPath, &PatternList)], path: &TextPath, kind: Kind) {
    let found = find_match(lists, path, kind);
    if let Some(Match { list, entry }) = found {
        let entry = lists
            .get(list)
            .and_then(|(_, list)| list.entries().get(entry));
        let text = entry.map_or("", |entry| entry.text());
        assert_ne!(text.trim_start_matches(' '), "");
        assert!(!text.starts_with(['#', '!']));
        assert!(kind == Kind::Folder || path.as_str().contains('/') || !text.ends_with('/'));
    }
    // The first folder from the top that is matched decides for all that it holds.
    let from_the_top = path
        .as_str()
        .match_indices('/')
        .filter_map(|(end, _)| path.as_str().get(..end))
        .filter_map(TextPath::new)
        .find_map(|folder| find_match(lists, &folder, Kind::Folder));
    if from_the_top.is_some() {
        assert_eq!(found, from_the_top);
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    let kind = if mode & 1 == 0 {
        Kind::File
    } else {
        Kind::Folder
    };
    let mut parts = rest.splitn(3, |&byte| byte == 0);
    let mut next = || parts.next().unwrap_or_default();
    let (path, text, inner_text) = (path(next()), next(), next());
    let list = PatternList::from_gitignore(text);
    let line_feeds = text.split(|&byte| byte == b'\n').count() - 1;
    let last_line = !(text.is_empty() || text.ends_with(b"\n") || text == b"\xEF\xBB\xBF");
    assert_eq!(list.entries().len(), line_feeds + usize::from(last_line));

    let (Some(top), Some(path)) = (TextPath::new(""), path) else {
        return;
    };
    let first_folder = path.as_str().split('/').next().and_then(TextPath::new);
    let Some(first_folder) = first_folder else {
        return;
    };
    let inner = PatternList::from_gitignore(inner_text);
    check(&[(&top, &list), (&first_folder, &inner)], &path, kind);
});
