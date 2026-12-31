//! What `tools/javac/JavacAnswers.java` printed. The design document for the comparison describes
//! each record.

use ferrocup_java_version::JavaVersion;

/// What one version's javac gives for one file.
pub(crate) struct Answer<'a> {
    /// The build of the JDK, as `tools/jdks.txt` has it.
    pub(crate) jdk: &'a str,
    pub(crate) version: JavaVersion,
    pub(crate) status: Status<'a>,
    /// The code of each error of its parse.
    pub(crate) errors: Vec<&'a str>,
    /// Where the first of them is.
    pub(crate) first_error: Option<u32>,
    /// The first place in the file at which its scanner reported an error. Not every such error makes a
    /// token of the kind `ERROR`.
    pub(crate) scanner_error: Option<u32>,
    pub(crate) tokens: Vec<Token<'a>>,
    pub(crate) trees: Vec<Tree<'a>>,
    pub(crate) documented: Vec<Documented>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status<'a> {
    Ok,
    Error,
    NotUtf8,
    Unreadable,
    /// javac threw something of this class.
    Crashed(&'a str),
}

/// A place in the bytes of a file.
pub(crate) type Range = (u32, u32);

/// A token or a comment, in javac's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    Token {
        range: Range,
        kind: &'a str,
    },
    /// The javac of a version before 23 gives no range.
    Comment {
        range: Option<Range>,
        style: &'a str,
    },
}

/// A tree of javac's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tree<'a> {
    pub(crate) depth: u32,
    pub(crate) start: Option<u32>,
    pub(crate) end: Option<u32>,
    pub(crate) kind: &'a str,
}

/// A declaration that javac gives a documentation comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Documented {
    pub(crate) start: Option<u32>,
    /// Where the content of its comment starts, unless nothing is in it.
    pub(crate) content: Option<u32>,
}

/// Reads the answers of a file: for each JDK, its record and its version's, and then the records of
/// each file. Gives the path of the file with each answer.
///
/// # Panics
///
/// When a record is none that the program prints. An answer that is read wrongly could hide a
/// difference.
pub(crate) fn read(text: &str) -> Vec<(&str, Answer<'_>)> {
    let mut answers: Vec<(&str, Answer<'_>)> = Vec::new();
    let mut jdk = None;
    let mut version = None;
    for line in text.lines() {
        let (record, fields) = line.split_once(' ').expect(line);
        match record {
            "J" => (jdk, version) = (Some(fields), None),
            "V" => {
                let number = fields.parse().expect(line);
                version = Some(JavaVersion::new(number).expect(line));
            }
            "F" => {
                let (status, path) = fields.split_once(' ').expect(line);
                let answer = Answer {
                    jdk: jdk.expect(line),
                    version: version.expect(line),
                    status: self::status(status),
                    errors: Vec::new(),
                    first_error: None,
                    scanner_error: None,
                    tokens: Vec::new(),
                    trees: Vec::new(),
                    documented: Vec::new(),
                };
                answers.push((path, answer));
            }
            _ => {
                let (_, answer) = answers.last_mut().expect(line);
                add(answer, record, &fields.split(' ').collect::<Vec<_>>());
            }
        }
    }
    answers
}

fn status(field: &str) -> Status<'_> {
    match field {
        "ok" => Status::Ok,
        "error" => Status::Error,
        "not-utf8" => Status::NotUtf8,
        "unreadable" => Status::Unreadable,
        _ => Status::Crashed(field.strip_prefix("crashed:").expect(field)),
    }
}

fn add<'a>(answer: &mut Answer<'a>, record: &str, fields: &[&'a str]) {
    match (record, fields) {
        ("E", [start, end, at, code]) => {
            // The places say where a person should look, and are not compared.
            for place in [start, end] {
                position(place);
            }
            if answer.errors.is_empty() {
                answer.first_error = position(at);
            }
            answer.errors.push(code);
        }
        ("S", [start, end, at, _]) => {
            for place in [start, end] {
                position(place);
            }
            // The scanner does not report them in the order of the file.
            let at = position(at).expect("an error of the scanner has a place");
            answer.scanner_error = Some(answer.scanner_error.map_or(at, |first| first.min(at)));
        }
        ("T", [start, end, kind]) => {
            let range = (
                position(start).expect("a token has a start"),
                position(end).expect("a token has an end"),
            );
            answer.tokens.push(Token::Token { range, kind });
        }
        ("C", [start, end, style]) => {
            let range = match (position(start), position(end)) {
                (Some(start), Some(end)) => Some((start, end)),
                (None, None) => None,
                _ => panic!("a comment has half a range: {fields:?}"),
            };
            answer.tokens.push(Token::Comment { range, style });
        }
        ("N", [depth, start, end, kind]) => answer.trees.push(Tree {
            depth: depth.parse().expect(depth),
            start: position(start),
            end: position(end),
            kind,
        }),
        ("D", [start, content]) => answer.documented.push(Documented {
            start: position(start),
            content: position(content),
        }),
        _ => panic!("the record {record} {fields:?} is none that the program prints"),
    }
}

fn position(field: &str) -> Option<u32> {
    (field != "-").then(|| field.parse().expect(field))
}
