//! The file of cases. The top of the file itself says what its format is.

use std::fmt::Write as _;

/// The signs that stand for a character that is hard to see or that an editor may drop.
const SIGNS: [(char, &str); 10] = [
    ('\u{2426}', "\u{80}"),
    ('\u{2400}', "\0"),
    ('\u{2420}', " "),
    ('\u{2409}', "\t"),
    ('\u{240D}', "\r"),
    ('\u{240B}', "\u{B}"),
    ('\u{240C}', "\u{C}"),
    ('\u{2421}', "\u{7F}"),
    ('\u{2417}', "\u{FEFF}"),
    // It ends the text of a `.gitignore` file that has no line feed at its end.
    ('\u{2403}', ""),
];

/// The sign for the end of a text.
const END: char = '\u{2403}';

/// The whole file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Record {
    /// The lines before the version, which say what the file is.
    header: Vec<String>,
    /// The version of Git that gave the answers, or `?` when none did.
    pub(crate) version: String,
    pub(crate) cases: Vec<Case>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Case {
    pub(crate) name: String,
    pub(crate) gitignores: Vec<Gitignore>,
    pub(crate) paths: Vec<Asked>,
}

/// One `.gitignore` file of a case.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Gitignore {
    pub(crate) path: String,
    /// Its lines as the file of cases has them, signs and all.
    lines: Vec<String>,
}

/// A path that Git is asked about.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    /// The path as the file of cases has it. One that ends with a `/` is a folder.
    written: String,
    /// What Git said, or `None` when it was not asked yet.
    pub(crate) answer: Option<Answer>,
}

/// What Git says of a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Kept,
    /// The `.gitignore` file and the line in it that ignore the path, such as `a/.gitignore:2`.
    Ignored(String),
}

impl Gitignore {
    /// The text of the file.
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(&without_signs(line));
            if !line.ends_with(END) {
                text.push('\n');
            }
        }
        text
    }
}

impl Asked {
    /// The path itself.
    pub(crate) fn path(&self) -> String {
        without_signs(&self.written)
    }
}

fn without_signs(text: &str) -> String {
    let mut plain = text.to_owned();
    for (sign, stands_for) in SIGNS {
        plain = plain.replace(sign, stands_for);
    }
    plain
}

/// Reads the file of cases.
pub(crate) fn read(text: &str) -> Result<Record, String> {
    let mut header = Vec::new();
    let mut version = None;
    let mut cases: Vec<Case> = Vec::new();
    let mut in_paths = false;
    for (index, line) in text.lines().enumerate() {
        let error = |message: &str| Err(format!("line {}: {message}: {line:?}", index + 1));
        if let Some(name) = line.strip_prefix("=== ") {
            if version.is_none() {
                return error("a case before the version of Git");
            }
            cases.push(Case {
                name: name.to_owned(),
                gitignores: Vec::new(),
                paths: Vec::new(),
            });
            in_paths = false;
            continue;
        }
        let Some(case) = cases.last_mut() else {
            if let Some(number) = line.strip_prefix("git ") {
                version = Some(number.to_owned());
            } else if line.starts_with('#') {
                header.push(line.to_owned());
            } else if !line.is_empty() {
                return error("not a comment, the version of Git or a case");
            }
            continue;
        };
        if in_paths {
            if line.is_empty() {
                continue;
            }
            let Some(asked) = read_path(line) else {
                return error("not an answer and a path");
            };
            case.paths.push(asked);
        } else if line == "+++" {
            in_paths = true;
        } else if let Some(path) = line.strip_prefix("--- ") {
            if path != ".gitignore" && !path.ends_with("/.gitignore") {
                return error("not the path of a .gitignore file");
            }
            case.gitignores.push(Gitignore {
                path: path.to_owned(),
                lines: Vec::new(),
            });
        } else if let Some(gitignore) = case.gitignores.last_mut() {
            gitignore.lines.push(line.to_owned());
        } else {
            return error("not in a .gitignore file");
        }
    }
    Ok(Record {
        header,
        version: version.ok_or("the version of Git is missing")?,
        cases,
    })
}

fn read_path(line: &str) -> Option<Asked> {
    let (word, rest) = line.split_once(' ')?;
    let (answer, path) = match word {
        "?" => (None, rest),
        "kept" => (Some(Answer::Kept), rest),
        "ignored" => {
            let (by, path) = rest.split_once(' ')?;
            (Some(Answer::Ignored(by.to_owned())), path)
        }
        _ => return None,
    };
    (!path.is_empty()).then(|| Asked {
        written: path.to_owned(),
        answer,
    })
}

/// The text of a file of cases.
pub(crate) fn write(cases: &Record) -> String {
    let mut text = String::new();
    for line in &cases.header {
        text.push_str(line);
        text.push('\n');
    }
    // Writing to a string never fails.
    let _ = writeln!(text, "\ngit {}", cases.version);
    for case in &cases.cases {
        let _ = writeln!(text, "\n=== {}", case.name);
        for gitignore in &case.gitignores {
            let _ = writeln!(text, "--- {}", gitignore.path);
            for line in &gitignore.lines {
                let _ = writeln!(text, "{line}");
            }
        }
        text.push_str("+++\n");
        for path in &case.paths {
            let _ = match &path.answer {
                None => writeln!(text, "? {}", path.written),
                Some(Answer::Kept) => writeln!(text, "kept {}", path.written),
                Some(Answer::Ignored(by)) => writeln!(text, "ignored {by} {}", path.written),
            };
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\
# What this is.

git 2.54.0

=== one
--- .gitignore
a␠␠␀

\\#b␍
--- c/.gitignore
␗d␃
+++
ignored c/.gitignore:1 c/d
kept a␠b
? e/

=== two
--- .gitignore
+++
kept a
";

    #[test]
    fn a_file_is_written_as_it_was_read() {
        assert_eq!(write(&read(TEXT).unwrap()), TEXT);
    }

    #[test]
    fn a_sign_stands_for_its_character() {
        let cases = read(TEXT).unwrap().cases;
        let texts: Vec<_> = cases[0].gitignores.iter().map(Gitignore::text).collect();
        assert_eq!(texts, ["a  \0\n\n\\#b\r\n", "\u{FEFF}d"]);
        let paths: Vec<_> = cases[0].paths.iter().map(Asked::path).collect();
        assert_eq!(paths, ["c/d", "a b", "e/"]);
        assert_eq!(cases[1].gitignores[0].text(), "");
    }

    #[test]
    fn an_answer_is_read() {
        let cases = read(TEXT).unwrap().cases;
        let answers: Vec<_> = cases[0].paths.iter().map(|path| &path.answer).collect();
        let ignored = Answer::Ignored("c/.gitignore:1".to_owned());
        assert_eq!(answers, [&Some(ignored), &Some(Answer::Kept), &None]);
    }

    #[test]
    fn a_file_in_another_form_is_refused_with_the_line() {
        for (text, line) in [
            ("=== a\n", "line 1: "),
            ("git 1\nx\n", "line 2: "),
            ("git 1\n=== a\nx\n", "line 3: "),
            ("git 1\n=== a\n--- x\n", "line 3: "),
            ("git 1\n=== a\n+++\nx y\n", "line 4: "),
            ("git 1\n=== a\n+++\nignored a:1\n", "line 4: "),
            ("# a\n", "the version of Git is missing"),
        ] {
            let error = read(text).unwrap_err();
            assert!(error.starts_with(line), "{text:?}: {error}");
        }
    }
}
