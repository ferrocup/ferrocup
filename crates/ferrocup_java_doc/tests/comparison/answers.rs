//! What `DocAnswers.java` and `MarkdownAnswers.java` in `tools/doc-comments` printed. They describe
//! each record.

use ferrocup_java_version::JavaVersion;

/// What the JDK of one version gives for one file.
pub(crate) struct Answer<'a> {
    pub(crate) version: JavaVersion,
    /// The build and the vendor of the JDK, as it names them.
    pub(crate) jdk: &'a str,
    pub(crate) path: &'a str,
    /// Whether the JDK could read the file.
    pub(crate) is_read: bool,
    /// Each documentation comment that the JDK gave a tree for.
    pub(crate) comments: Vec<Comment<'a>>,
}

/// What the JDK gives for one comment.
#[derive(Default)]
pub(crate) struct Comment<'a> {
    pub(crate) records: Vec<Record<'a>>,
    /// The nodes of the JDK's own Markdown parser, for each description of a Markdown comment. A
    /// node of depth 0 is a block of a description.
    pub(crate) markdown: Vec<Record<'a>>,
    /// What each link that the JDK makes from Markdown refers to.
    pub(crate) links: Vec<&'a str>,
}

/// A node of a tree, in the JDK's terms. A place is an offset in the file's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Record<'a> {
    pub(crate) depth: usize,
    /// The JDK gives neither for some nodes, and Ferrocup always both.
    pub(crate) start: Option<usize>,
    pub(crate) end: Option<usize>,
    pub(crate) kind: &'a str,
}

/// Reads the answers for one file, of each version.
///
/// # Panics
///
/// When a record is none that the program prints. An answer that is read wrongly could hide a
/// difference.
pub(crate) fn read(text: &str) -> Vec<Answer<'_>> {
    let mut answers: Vec<Answer<'_>> = Vec::new();
    let mut version = None;
    let mut jdk = "";
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        match *fields.as_slice() {
            ["J", ..] => {
                version = None;
                jdk = &line["J ".len()..];
            }
            ["V", number] => version = JavaVersion::new(number.parse().expect(line)),
            ["F", "ok", path] => answers.push(Answer {
                version: version.expect(line),
                jdk,
                path,
                is_read: true,
                comments: Vec::new(),
            }),
            ["D"] => answers
                .last_mut()
                .expect(line)
                .comments
                .push(Comment::default()),
            [letter @ ("N" | "M"), depth, start, end, kind] => {
                let comments = &mut answers.last_mut().expect(line).comments;
                let comment = comments.last_mut().expect(line);
                let records = match letter {
                    "N" => &mut comment.records,
                    _ => &mut comment.markdown,
                };
                records.push(Record {
                    depth: depth.parse().expect(line),
                    start: position(start),
                    end: position(end),
                    kind,
                });
            }
            ["L", ..] => {
                let comments = &mut answers.last_mut().expect(line).comments;
                let links = &mut comments.last_mut().expect(line).links;
                links.push(&line["L ".len()..]);
            }
            // The hand-written comments have none. The corpus may have a file that a JDK refuses.
            ["F", _, path] => answers.push(Answer {
                version: version.expect(line),
                jdk,
                path,
                is_read: false,
                comments: Vec::new(),
            }),
            _ => panic!("{line:?} is no record"),
        }
    }
    answers
}

fn position(field: &str) -> Option<usize> {
    (field != "-").then(|| field.parse().expect(field))
}
