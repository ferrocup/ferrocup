//! One line of `.gitignore` syntax, read and written again as a glob for `globset`.
//!
//! The syntax is that of the pattern format in Git's documentation of `.gitignore`. What the
//! documentation leaves open was found by running Git, and `tests/gitignore/cases.txt` holds the
//! answers. How `globset` reads a set, and what it makes of a range, was read in the source of its
//! version 0.4.22 (Unlicense or MIT). None of it is copied.

use std::fmt;

/// A line that can match something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    /// The glob, for a path that is relative to the folder of the list.
    pub(crate) glob: String,
    /// It starts with `!`, so what it matches is taken back.
    pub(crate) is_negation: bool,
    /// It ends with `/`, so it matches no file.
    pub(crate) folders_only: bool,
}

/// Why a line matches nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatternFault {
    /// It is empty, or holds spaces alone.
    Blank,
    /// It starts with a `#`.
    Comment,
    /// It holds a line break, which an entry of a list may not.
    LineBreak,
    /// It holds a zero byte, and no path does.
    ZeroByte,
    /// It has no name: it is a `/` or a `!` with nothing else.
    NoName,
    /// It has a `/` with no name before it or after it, and no path has a name that is empty.
    EmptyName,
    /// A name in it is `.` or `..`. Git takes neither for a folder, and no path has such a name.
    DotName,
    /// Its last name ends with a backslash that has nothing after it.
    TrailingBackslash,
    /// A `[` has no `]`.
    UnclosedBracket,
    /// A set in brackets names a class that does not exist.
    UnknownClass(String),
    /// A set in brackets holds nothing but a `/`, which no set matches.
    SlashInBrackets,
    /// It is too large to be matched.
    TooLarge,
}

impl fmt::Display for PatternFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Blank => "it is blank",
            Self::Comment => "it starts with `#`, which makes it a comment",
            Self::LineBreak => "it holds a line break",
            Self::ZeroByte => "it holds a zero byte",
            Self::NoName => "it names nothing",
            Self::EmptyName => "it has a `/` with no name beside it",
            Self::DotName => "it has a name that is `.` or `..`",
            Self::TrailingBackslash => "its last name ends with a backslash",
            Self::UnclosedBracket => "it has a `[` that no `]` closes",
            Self::UnknownClass(name) => {
                return write!(f, "`[:{name}:]` is not a class of characters");
            }
            Self::SlashInBrackets => "`[/]` matches nothing, not even a `/`",
            Self::TooLarge => "it is too large",
        })
    }
}

/// Reads an entry of a list in a `ferrocup.toml`.
pub(crate) fn read_entry(entry: &str) -> Result<Line, PatternFault> {
    if entry.contains(['\n', '\r']) {
        return Err(PatternFault::LineBreak);
    }
    if entry.contains('\0') {
        return Err(PatternFault::ZeroByte);
    }
    read(entry)
}

/// Reads one line of a `.gitignore` file, which is given without its line ending. A carriage return
/// that is left in it is a character like any other.
pub(crate) fn read(line: &str) -> Result<Line, PatternFault> {
    if line.starts_with('#') {
        return Err(PatternFault::Comment);
    }
    let line = without_trailing_spaces(line);
    if line.is_empty() {
        return Err(PatternFault::Blank);
    }
    let (is_negation, line) = strip(line, |line| line.strip_prefix('!'));
    let (folders_only, line) = strip(line, |line| line.strip_suffix('/'));
    // A slash that is left anywhere, even in brackets, ties the pattern to the folder of its list.
    let is_tied = line.contains('/');
    let line = line.strip_prefix('/').unwrap_or(line);
    if line.is_empty() {
        return Err(PatternFault::NoName);
    }
    let mut glob = String::with_capacity(line.len() + 3);
    if !is_tied {
        glob.push_str("**/");
    }
    translate(line, is_tied, &mut glob)?;
    if glob.split('/').any(|name| matches!(name, "." | "..")) {
        return Err(PatternFault::DotName);
    }
    Ok(Line {
        glob,
        is_negation,
        folders_only,
    })
}

/// Whether `strip` took something from the line, and what is left.
fn strip(line: &str, strip: impl Fn(&str) -> Option<&str>) -> (bool, &str) {
    strip(line).map_or((false, line), |rest| (true, rest))
}

/// The line without the spaces at its end. A backslash before a space keeps it. A tab is kept.
fn without_trailing_spaces(line: &str) -> &str {
    let mut end = 0;
    let mut characters = line.char_indices();
    while let Some((at, character)) = characters.next() {
        if character == '\\' {
            end = characters
                .next()
                .map_or(line.len(), |(at, next)| at + next.len_utf8());
        } else if character != ' ' {
            end = at + character.len_utf8();
        }
    }
    line.get(..end).unwrap_or(line)
}

/// The characters of a line that are still to be read.
struct Rest<'a> {
    text: &'a str,
}

impl Rest<'_> {
    fn next(&mut self) -> Option<char> {
        let mut characters = self.text.chars();
        let next = characters.next();
        self.text = characters.as_str();
        next
    }

    /// Passes over `prefix` when it is next.
    fn take(&mut self, prefix: &str) -> bool {
        let rest = self.text.strip_prefix(prefix);
        self.text = rest.unwrap_or(self.text);
        rest.is_some()
    }
}

/// Adds the glob that means what `line` means in a `.gitignore` file. `is_tied` says whether the line
/// is tied to the folder of its list. When it is not, it is matched against one name alone, and no
/// run of stars in it is special.
fn translate(line: &str, is_tied: bool, glob: &mut String) -> Result<(), PatternFault> {
    let mut rest = Rest { text: line };
    // Whether what comes next is the start of a name.
    let mut starts_name = true;
    while let Some(character) = rest.next() {
        let is_first = std::mem::replace(&mut starts_name, false);
        match character {
            '\\' => match rest.next() {
                Some('/') if is_first => return Err(PatternFault::EmptyName),
                Some(next) => {
                    push_literal(glob, next);
                    starts_name = next == '/';
                }
                None => return Err(PatternFault::TrailingBackslash),
            },
            '/' if is_first => return Err(PatternFault::EmptyName),
            '*' => {
                let mut is_run = false;
                while rest.take("*") {
                    is_run = true;
                }
                let is_whole = is_run && is_first;
                glob.push_str(if is_whole && rest.text.starts_with("\\/") {
                    // Git reads the slash as a character like any other, so that the stars stand
                    // for one folder or more, and never for none.
                    "*/**"
                } else if is_whole && is_tied && ends_name(rest.text) {
                    "**"
                } else {
                    "*"
                });
            }
            '?' => glob.push('?'),
            '[' => Set::read(&mut rest)?.write(glob)?,
            other => {
                push_literal(glob, other);
                starts_name = other == '/';
            }
        }
    }
    if starts_name {
        return Err(PatternFault::EmptyName);
    }
    Ok(())
}

/// Whether a name ends where `rest` starts.
fn ends_name(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with('/')
}

/// Adds a character that `globset` is to read as itself.
fn push_literal(glob: &mut String, character: char) {
    if "*?[]{},\\!^-".contains(character) {
        glob.push('\\');
    }
    glob.push(character);
}

/// The set of a bracket expression.
///
/// Git and `globset` both match a set against one byte. A character outside ASCII is several bytes,
/// and each of them is in the set by itself.
struct Set {
    is_negated: bool,
    /// Whether each character of ASCII is in the set.
    ascii: [bool; 128],
    /// The ranges that end outside ASCII. They are kept as they were written, because the bytes of
    /// two ranges that touch are not the bytes of the range over both.
    others: Vec<(char, char)>,
}

impl Set {
    /// Reads a set up to its `]`. The `[` was read.
    fn read(rest: &mut Rest<'_>) -> Result<Self, PatternFault> {
        let mut set = Self {
            is_negated: rest.take("!") || rest.take("^"),
            ascii: [false; 128],
            others: Vec::new(),
        };
        let mut is_first = true;
        // How much of the text is left at the next `]`. It is kept, so that a long set is read once.
        let mut left_at_close = usize::MAX;
        loop {
            let character = rest.next().ok_or(PatternFault::UnclosedBracket)?;
            if character == ']' && !is_first {
                return Ok(set);
            }
            is_first = false;
            if character == '[' && rest.text.starts_with(':') {
                // It is the name of a class when the next `]` comes right after another `:`.
                // Otherwise the `[` is a character like any other.
                if left_at_close > rest.text.len() {
                    let close = rest.text.find(']').ok_or(PatternFault::UnclosedBracket)?;
                    left_at_close = rest.text.len() - close;
                }
                let (inside, after) = rest
                    .text
                    .split_at_checked(rest.text.len() - left_at_close)
                    .ok_or(PatternFault::UnclosedBracket)?;
                let name = inside
                    .strip_prefix(':')
                    .and_then(|name| name.strip_suffix(':'));
                if let Some(name) = name {
                    let ranges =
                        class(name).ok_or_else(|| PatternFault::UnknownClass(name.to_owned()))?;
                    for &(first, last) in ranges {
                        set.add(first, last);
                    }
                    rest.text = after.strip_prefix(']').unwrap_or(after);
                    continue;
                }
            }
            let mut first = unescaped(character, rest)?;
            set.add(first, first);
            while rest.text.starts_with('-') && !rest.text.starts_with("-]") {
                rest.take("-");
                let last = rest.next().ok_or(PatternFault::UnclosedBracket)?;
                let last = unescaped(last, rest)?;
                set.add_range(first, last);
                if last.is_ascii() {
                    // A `-` right after a range is a character like any other.
                    break;
                }
                // The range ended at the first byte of `last`, so its last byte can start another.
                first = last;
            }
        }
    }

    /// Adds the range `first-last` as Git reads it, byte by byte: the bytes from the last byte of
    /// `first` to the first byte of `last`, and then the bytes of `last`. The bytes of `first` are in
    /// the set already.
    fn add_range(&mut self, first: char, last: char) {
        if first < last {
            // `globset` takes a range that holds one character for its bytes alone. The range up to
            // U+00BF ends at the same byte as the one up to U+0080.
            let is_one_byte = last == '\u{80}';
            self.add(first, if is_one_byte { '\u{BF}' } else { last });
        } else if !last.is_ascii() {
            // `globset` refuses a range from a higher character to a lower one, and takes one from a
            // character to itself for its bytes alone. The bytes in between may still be a range. Characters of the block that starts at U+0080 have the
            // bytes for it, and add no byte that is not in the range already.
            self.add(last, last);
            let mut buffer = [0; 4];
            let end = first.encode_utf8(&mut buffer).bytes().last();
            let start = end.map_or('\u{80}', char::from);
            self.add(start, last.max('\u{BF}'));
        }
        // Otherwise there is no byte in between, and Git leaves out the character after the `-`.
    }

    /// Adds every character from `first` to `last`.
    fn add(&mut self, first: char, last: char) {
        for (character, is_in) in ('\0'..='\u{7F}').zip(&mut self.ascii) {
            *is_in |= first <= character && character <= last;
        }
        if !last.is_ascii() {
            self.others.push((first.max('\u{80}'), last));
        }
    }

    /// Takes a character of ASCII out of the set, and says whether it was in it.
    fn take(&mut self, character: char) -> bool {
        ('\0'..='\u{7F}')
            .zip(&mut self.ascii)
            .find(|(its, _)| *its == character)
            .is_some_and(|(_, is_in)| std::mem::take(is_in))
    }

    /// The characters of ASCII in the set, as ranges.
    fn ascii_ranges(&self) -> Vec<(char, char)> {
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut is_open = false;
        for (character, is_in) in ('\0'..='\u{7F}').zip(self.ascii) {
            match ranges.last_mut() {
                Some(range) if is_in && is_open => range.1 = character,
                _ if is_in => ranges.push((character, character)),
                _ => {}
            }
            is_open = is_in;
        }
        ranges
    }

    /// Adds a glob that matches one byte of the set.
    ///
    /// In a set, `globset` reads `]` as itself only at the start, `-` only at the start or the end,
    /// and `!` and `^` anywhere but at the start. Nothing can be escaped there.
    fn write(mut self, glob: &mut String) -> Result<(), PatternFault> {
        // No set matches a slash.
        self.take('/');
        let has_bracket = self.take(']');
        let has_dash = self.take('-');
        let has_bang = self.take('!');
        let has_caret = self.take('^');
        let mut ranges = self.ascii_ranges();
        ranges.append(&mut self.others);

        if !self.is_negated && !has_bracket && ranges.is_empty() {
            // What is left could start the set with a sign that negates it.
            glob.push_str(match (has_dash, has_bang, has_caret) {
                (false, false, false) => return Err(PatternFault::SlashInBrackets),
                (false, false, true) => "\\^",
                (false, true, false) => "\\!",
                (false, true, true) => "{\\!,\\^}",
                (true, false, false) => "\\-",
                (true, false, true) => "[-^]",
                (true, true, false) => "[-!]",
                (true, true, true) => "[-!^]",
            });
            return Ok(());
        }
        glob.push('[');
        if self.is_negated {
            glob.push('!');
        }
        if has_bracket {
            glob.push(']');
        }
        if self.is_negated {
            glob.push('/');
        }
        for (first, last) in ranges {
            glob.push(first);
            if first != last {
                glob.push('-');
                glob.push(last);
            }
        }
        if has_bang {
            glob.push('!');
        }
        if has_caret {
            glob.push('^');
        }
        if has_dash {
            glob.push('-');
        }
        glob.push(']');
        Ok(())
    }
}

/// The character itself, or the one after it when it is a backslash.
fn unescaped(character: char, rest: &mut Rest<'_>) -> Result<char, PatternFault> {
    if character == '\\' {
        rest.next().ok_or(PatternFault::UnclosedBracket)
    } else {
        Ok(character)
    }
}

/// The characters of a class, which are all in ASCII.
fn class(name: &str) -> Option<&'static [(char, char)]> {
    Some(match name {
        "alnum" => &[('0', '9'), ('A', 'Z'), ('a', 'z')],
        "alpha" => &[('A', 'Z'), ('a', 'z')],
        "blank" => &[(' ', ' '), ('\t', '\t')],
        "cntrl" => &[('\0', '\u{1F}'), ('\u{7F}', '\u{7F}')],
        "digit" => &[('0', '9')],
        "graph" => &[('!', '~')],
        "lower" => &[('a', 'z')],
        "print" => &[(' ', '~')],
        "punct" => &[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')],
        // Not a vertical tab and not a form feed, which are between the line feed and the carriage
        // return. Git takes neither for a space.
        "space" => &[(' ', ' '), ('\t', '\n'), ('\r', '\r')],
        "upper" => &[('A', 'Z')],
        "xdigit" => &[('0', '9'), ('A', 'F'), ('a', 'f')],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The glob of a line that can match.
    #[track_caller]
    fn glob(line: &str) -> String {
        read(line).unwrap().glob
    }

    #[test]
    fn a_line_is_tied_to_its_folder_by_a_slash() {
        assert_eq!(glob("a"), "**/a");
        assert_eq!(glob("a/"), "**/a");
        assert_eq!(glob("/a"), "a");
        assert_eq!(glob("a/b/"), "a/b");
        assert_eq!(glob("a[b/]"), "a[b]");
    }

    #[test]
    fn a_line_says_whether_it_negates_and_whether_it_is_for_folders() {
        let line = read("!/a/  ").unwrap();
        assert!(line.is_negation && line.folders_only);
        assert_eq!(line.glob, "a");
        let line = read("\\!a\\/x").unwrap();
        assert!(!line.is_negation && !line.folders_only);
    }

    #[test]
    fn a_space_at_the_end_is_kept_by_a_backslash() {
        assert_eq!(glob("a  "), "**/a");
        assert_eq!(glob("a\\  "), "**/a ");
        assert_eq!(glob("a\\\\  "), "**/a\\\\");
        assert_eq!(glob("a\t"), "**/a\t");
        assert_eq!(glob("é "), "**/é");
    }

    #[test]
    fn stars_are_special_only_as_a_whole_name() {
        assert_eq!(glob("**/a/**/b/**"), "**/a/**/b/**");
        assert_eq!(glob("a**/b**c/**d"), "a*/b*c/*d");
        assert_eq!(glob("**"), "**/*");
        assert_eq!(glob("/**"), "**");
        assert_eq!(glob("**\\/a"), "*/**/a");
    }

    #[test]
    fn what_only_globset_treats_as_syntax_is_escaped() {
        assert_eq!(glob("{a,b}-]"), "**/\\{a\\,b\\}\\-\\]");
    }

    #[test]
    fn a_set_is_written_in_the_order_that_globset_reads() {
        for (written, expected) in [
            ("[ab]", "[a-b]"),
            ("[]a-]", "[]a-]"),
            ("[a!^]", "[a!^]"),
            ("[!!]", "[!/!]"),
            ("[+-0]", "[+-,.0-]"),
            ("[\\!]", "\\!"),
            ("[-!]", "[-!]"),
            ("[[:digit:]x]", "[0-9x]"),
            ("[a-é]", "[a-\u{7F}\u{80}-é]"),
            ("[é-a]", "[é]"),
            ("[à-é]", "[àà-é]"),
            ("[é-é]", "[éé\u{A9}-é]"),
            ("[a-\u{80}]", "[a-\u{7F}\u{80}-\u{BF}]"),
            ("[é-à]", "[éà\u{A9}-à]"),
        ] {
            assert_eq!(glob(written), format!("**/{expected}"), "{written}");
        }
    }

    #[test]
    fn a_line_that_matches_nothing_has_a_reason() {
        use PatternFault::*;
        for (line, fault) in [
            ("", Blank),
            ("  ", Blank),
            ("#a", Comment),
            ("!", NoName),
            ("/", NoName),
            ("!/ ", NoName),
            ("//", NoName),
            ("//a", EmptyName),
            ("\\/a", EmptyName),
            ("a//b", EmptyName),
            ("a//", EmptyName),
            ("**//", EmptyName),
            (".", DotName),
            ("./a", DotName),
            ("../a", DotName),
            ("/a/../b/", DotName),
            ("a/\\.", DotName),
            ("a\\", TrailingBackslash),
            ("a\\/", TrailingBackslash),
            ("a[b", UnclosedBracket),
            ("a[]", UnclosedBracket),
            ("a[b\\]", UnclosedBracket),
            ("a[b-", UnclosedBracket),
            ("a[[:alpha:", UnclosedBracket),
            ("[[:[:[:", UnclosedBracket),
            ("a[[:nope:]]", UnknownClass("nope".to_owned())),
            ("a[/]b", SlashInBrackets),
        ] {
            assert_eq!(read(line), Err(fault), "{line:?}");
        }
    }
}
