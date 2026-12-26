//! What `tools/doc-comments/DocAnswers.java` printed. The design document describes each record.

use ferrocup_java_version::JavaVersion;

/// What the JDK of one version gives for one file.
pub(crate) struct Answer<'a> {
    pub(crate) version: JavaVersion,
    /// The tree of each documentation comment that the JDK gave one for.
    pub(crate) comments: Vec<Vec<Record<'a>>>,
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
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        match *fields.as_slice() {
            ["J", ..] => version = None,
            ["V", number] => version = JavaVersion::new(number.parse().expect(line)),
            ["F", "ok", _] => answers.push(Answer {
                version: version.expect(line),
                comments: Vec::new(),
            }),
            ["D"] => answers.last_mut().expect(line).comments.push(Vec::new()),
            ["N", depth, start, end, kind] => {
                let comments = &mut answers.last_mut().expect(line).comments;
                comments.last_mut().expect(line).push(Record {
                    depth: depth.parse().expect(line),
                    start: position(start),
                    end: position(end),
                    kind,
                });
            }
            _ => panic!("{line:?} is no record"),
        }
    }
    answers
}

fn position(field: &str) -> Option<usize> {
    (field != "-").then(|| field.parse().expect(field))
}
