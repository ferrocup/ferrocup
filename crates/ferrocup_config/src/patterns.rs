//! Lists of patterns, and what they match.

use std::sync::Arc;

use ferrocup_text::TextRange;
use globset::{Candidate, Glob, GlobBuilder, GlobSet, GlobSetBuilder};

use crate::line::{self, Line, PatternFault};
use crate::text_path::{Kind, TextPath};

/// One entry of a [`PatternList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub(crate) text: String,
    pub(crate) range: Option<TextRange>,
}

impl Entry {
    /// The entry as it is written. For a line of a `.gitignore` file, it is what Git reads of it: the
    /// line up to its line ending, or up to a zero byte.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where an entry of a `ferrocup.toml` is written. It is `None` for an entry of a default, and
    /// for a line of a `.gitignore` file.
    pub fn range(&self) -> Option<TextRange> {
        self.range
    }
}

/// The lines of one `.gitignore` file, or the entries of one list of a `ferrocup.toml`, ready to be
/// matched.
///
/// The patterns are relative to the folder that holds the file, which is given when a path is
/// matched.
#[derive(Clone, Debug)]
pub struct PatternList {
    entries: Vec<Entry>,
    /// What the entries match. It follows from them.
    globs: Arc<Globs>,
}

impl PartialEq for PatternList {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Eq for PatternList {}

impl PatternList {
    /// Reads the bytes of a `.gitignore` file, as Git reads them.
    ///
    /// Bytes that are not UTF-8 become U+FFFD. A line that can never match is left out of the
    /// matching without a word, and is still one of the [entries](Self::entries).
    pub fn from_gitignore(bytes: &[u8]) -> Self {
        let text = String::from_utf8_lossy(bytes);
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
        let mut lines: Vec<&str> = text.split('\n').collect();
        // What follows the last line feed is a line only when it holds something.
        lines.pop_if(|last| last.is_empty());
        let entries = lines
            .into_iter()
            .map(|line| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                // To Git, a zero byte ends the pattern.
                let (line, _) = line.split_once('\0').unwrap_or((line, ""));
                Entry {
                    text: line.to_owned(),
                    range: None,
                }
            })
            .collect();
        Self::new(entries, line::read).0
    }

    /// Makes a list of a `ferrocup.toml`, and gives the index of each entry that matches nothing and
    /// the reason.
    pub(crate) fn from_entries(entries: Vec<Entry>) -> (Self, Vec<(usize, PatternFault)>) {
        Self::new(entries, line::read_entry)
    }

    fn new(
        entries: Vec<Entry>,
        read: fn(&str) -> Result<Line, PatternFault>,
    ) -> (Self, Vec<(usize, PatternFault)>) {
        let mut faults = Vec::new();
        let mut rules = Vec::new();
        let mut globs = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let line = match read(&entry.text) {
                Ok(line) => line,
                Err(fault) => {
                    faults.push((index, fault));
                    continue;
                }
            };
            let glob = GlobBuilder::new(&line.glob)
                .literal_separator(true)
                .backslash_escape(true)
                .case_insensitive(false)
                .build();
            // `line` writes only globs that `globset` accepts, so it is the size that it refuses.
            let Ok(glob) = glob else {
                faults.push((index, PatternFault::TooLarge));
                continue;
            };
            globs.push(glob);
            rules.push(Rule {
                entry: index,
                is_negation: line.is_negation,
                folders_only: line.folders_only,
            });
        }
        let mut sets = Vec::new();
        let mut too_large = Vec::new();
        add_sets(&globs, &rules, &mut sets, &mut too_large);
        faults.extend(
            too_large
                .into_iter()
                .map(|index| (index, PatternFault::TooLarge)),
        );
        faults.sort_by_key(|(index, _)| *index);
        let globs = Arc::new(Globs { sets });
        (Self { entries, globs }, faults)
    }

    /// Every entry. For a `.gitignore` file it is every line, also one that is blank or a comment.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The last entry that matches `path`, which is relative to the folder of the list.
    fn last_match(&self, path: &Candidate<'_>, kind: Kind) -> Option<&Rule> {
        self.globs.sets.iter().rev().find_map(|(set, rules)| {
            set.matches_candidate(path)
                .into_iter()
                .rev()
                .filter_map(|index| rules.get(index))
                .find(|rule| kind == Kind::Folder || !rule.folders_only)
        })
    }
}

/// The patterns that can match, in order, in as few sets as `globset` can hold them in.
#[derive(Debug)]
struct Globs {
    /// Each set, with one rule for each of its globs.
    sets: Vec<(GlobSet, Vec<Rule>)>,
}

/// What an entry does with a path that its glob matches.
#[derive(Clone, Copy, Debug)]
struct Rule {
    /// The index of the entry.
    entry: usize,
    is_negation: bool,
    folders_only: bool,
}

/// Builds `globs` into one set, or into several when one would be too large. `rules` has one rule
/// for each. An entry that is too large by itself goes into `too_large`.
fn add_sets(
    globs: &[Glob],
    rules: &[Rule],
    sets: &mut Vec<(GlobSet, Vec<Rule>)>,
    too_large: &mut Vec<usize>,
) {
    if globs.is_empty() {
        return;
    }
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        builder.add(glob.clone());
    }
    if let Ok(set) = builder.build() {
        sets.push((set, rules.to_vec()));
    } else if let [rule] = rules {
        too_large.push(rule.entry);
    } else {
        let half = globs.len() / 2;
        let (globs, more_globs) = globs.split_at(half);
        let (rules, more_rules) = rules.split_at(half.min(rules.len()));
        add_sets(globs, rules, sets, too_large);
        add_sets(more_globs, more_rules, sets, too_large);
    }
}

/// The entry that a path is matched by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    /// The index of the list, of those that were asked.
    pub list: usize,
    /// The index of the entry in the list's [entries](PatternList::entries).
    pub entry: usize,
}

/// The entry that matches `path`, or `None` when the lists do not match it.
///
/// Each list comes with the folder it is in, and `lists` goes from the highest folder down. A list
/// in a folder that is not above the path has no say.
///
/// The folders above the path are asked about first, from the top, and then the path. For each, the
/// last entry that matches decides, and an entry of a deeper list wins over one of a higher list.
/// Once a folder is matched, so is all that it holds.
pub fn find_match(
    lists: &[(&TextPath, &PatternList)],
    path: &TextPath,
    kind: Kind,
) -> Option<Match> {
    let below: Vec<(usize, &str, &PatternList)> = lists
        .iter()
        .enumerate()
        .filter_map(|(index, (folder, list))| Some((index, path.below(folder)?, *list)))
        .collect();
    let whole = path.as_str();
    let ends = whole
        .match_indices('/')
        .map(|(at, _)| (at, Kind::Folder))
        .chain([(whole.len(), kind)]);
    for (end, kind) in ends {
        // What is cut off the end is the same for every list.
        let cut = whole.len() - end;
        let last = below.iter().rev().find_map(|(index, relative, list)| {
            let relative = relative.get(..relative.len().checked_sub(cut)?)?;
            if relative.is_empty() {
                return None;
            }
            let rule = list.last_match(&Candidate::new(relative), kind)?;
            Some((*index, rule))
        });
        if let Some((list, rule)) = last
            && !rule.is_negation
        {
            return Some(Match {
                list,
                entry: rule.entry,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(lines: &[&str]) -> PatternList {
        PatternList::from_gitignore(lines.join("\n").as_bytes())
    }

    fn path(text: &str) -> TextPath {
        TextPath::new(text).unwrap()
    }

    #[test]
    fn a_file_has_an_entry_for_each_line() {
        let texts = |bytes: &[u8]| -> Vec<String> {
            let list = PatternList::from_gitignore(bytes);
            list.entries()
                .iter()
                .map(|entry| entry.text().to_owned())
                .collect()
        };
        assert_eq!(texts(b""), [""; 0]);
        assert_eq!(texts(b"\n"), [""]);
        assert_eq!(texts(b"a\n\n#b\r\nc\r\r\n"), ["a", "", "#b", "c\r"]);
        assert_eq!(texts(b"a\nb"), ["a", "b"]);
        assert_eq!(texts(b"a\0b\n\0\nc\r\0\r\n"), ["a", "", "c\r"]);
        assert_eq!(
            texts(b"\xEF\xBB\xBF\xEF\xBB\xBFa\xFF"),
            ["\u{FEFF}a\u{FFFD}"]
        );
    }

    #[test]
    fn a_match_names_the_list_and_the_entry() {
        let top = list(&["# generated", "gen/", "*.txt"]);
        let inner = list(&["!*.txt", "b.txt"]);
        let lists = [(&path("x"), &top), (&path("x/a"), &inner)];
        let find = |text: &str| find_match(&lists, &path(text), Kind::File);
        let matched = |list, entry| Some(Match { list, entry });
        assert_eq!(find("x/gen/A.java"), matched(0, 1));
        assert_eq!(find("x/c.txt"), matched(0, 2));
        assert_eq!(find("x/a/c.txt"), None);
        assert_eq!(find("x/a/b.txt"), matched(1, 1));
        // The lists have no say outside their folders.
        assert_eq!(find("gen/A.java"), None);
        assert_eq!(find("b.txt"), None);
    }

    #[test]
    fn the_folder_of_a_list_is_not_matched_by_it() {
        let all = list(&["*"]);
        let folder = path("a");
        let find = |text: &str| find_match(&[(&folder, &all)], &path(text), Kind::Folder);
        assert_eq!(find(""), None);
        assert_eq!(find("a"), None);
        assert_eq!(find("a/b"), Some(Match { list: 0, entry: 0 }));
    }

    #[test]
    fn a_name_may_hold_any_character_but_a_slash() {
        let any = list(&["a*c", "x/**", "y?z", "u[!a]v"]);
        for text in ["a\nc", "x/\n", "y\nz", "u\nv", "a\\c", "y\u{7F}z"] {
            // On Windows no name holds a backslash, and `globset` reads one as a slash.
            if cfg!(windows) && text.contains('\\') {
                continue;
            }
            let found = find_match(&[(&path(""), &any)], &path(text), Kind::File);
            assert!(found.is_some(), "{text:?}");
        }
    }

    #[test]
    fn patterns_that_are_too_large_together_are_matched() {
        // One set can hold one of the first two, and not both.
        let long = "[a-y]".repeat(80_000);
        let lines = [format!("{long}0"), format!("{long}1")]
            .into_iter()
            .chain(["b/*x".to_owned(), "!b/cx".to_owned()]);
        let (list, faults) =
            PatternList::from_entries(lines.map(|text| Entry { text, range: None }).collect());
        assert_eq!(faults, []);
        assert!(list.globs.sets.len() > 1);
        let find = |text: &str| {
            find_match(&[(&path(""), &list)], &path(text), Kind::File).map(|found| found.entry)
        };
        assert_eq!(find(&format!("{}1", "m".repeat(80_000))), Some(1));
        assert_eq!(find("b/x"), Some(2));
        assert_eq!(find("b/cx"), None);
    }

    #[test]
    fn the_last_of_several_sets_that_has_an_answer_gives_it() {
        // One set can hold one of the two long lines, and not both, so the first two lines and the
        // last two are in different sets.
        let long = "[a-y]".repeat(80_000);
        let lines = [
            "x",
            "!y",
            &format!("/{long}0"),
            &format!("/{long}1"),
            "!x",
            "y",
        ];
        let entry = |text: &str| Entry {
            text: text.to_owned(),
            range: None,
        };
        let (list, faults) = PatternList::from_entries(lines.map(entry).into());
        assert_eq!(faults, []);
        assert!(list.globs.sets.len() > 1);
        let find = |text: &str| {
            find_match(&[(&path(""), &list)], &path(text), Kind::File).map(|found| found.entry)
        };
        assert_eq!(find("x"), None);
        assert_eq!(find("y"), Some(5));
    }

    #[test]
    fn a_pattern_that_is_too_large_alone_is_a_fault() {
        let entry = |text: String| Entry { text, range: None };
        let (list, faults) = PatternList::from_entries(vec![
            entry("a".to_owned()),
            entry("[a-y]".repeat(200_000)),
            entry("b".to_owned()),
        ]);
        assert_eq!(faults, [(1, PatternFault::TooLarge)]);
        let find = |text: &str| find_match(&[(&path(""), &list)], &path(text), Kind::File);
        assert!(find("a").is_some() && find("b").is_some());
    }
}
