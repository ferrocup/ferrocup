//! Compares Ferrocup's trees of documentation comments with the JDK's, on the hand-written comments in
//! `tools/doc-comments/comments`.
//!
//! Beside each file is what the JDK of each version gave for it, which `just record-doc-comments`
//! writes. `just doc-comments` checks that it still does, and compares the corpus too. The design document is
//! `docs/design/doc-comments.md`.
#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::string_slice,
    reason = "a test stops at an answer that it cannot read"
)]
#![expect(
    clippy::disallowed_methods,
    clippy::print_stdout,
    reason = "a test reads its inputs, and says how many it compared"
)]

mod answers;
mod commonmark;
mod corpus;
mod differences;
mod markdown;
mod nesting;
mod records;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use expect_test::expect_file;
use ferrocup_java_doc::{
    DocComment, DocError, DocNode, PieceKind, check, parse_markdown, parse_traditional,
};
use ferrocup_java_lexer::{TokenKind, lex};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use answers::{Answer, Record};
use differences::Difference;

/// The versions at which every input is compared.
const COMPARED_VERSIONS: [u8; 6] = [8, 11, 17, 21, 25, 27];

fn folder() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/doc-comments/comments"
    ))
}

/// Every input: its name, its text and its recorded answers.
fn inputs() -> Vec<(String, Arc<SourceText>, String)> {
    let mut inputs = Vec::new();
    for entry in fs::read_dir(folder()).expect("the inputs are there") {
        let path = entry.expect("an input can be read").path();
        if path.extension().is_none_or(|extension| extension != "java") {
            continue;
        }
        let name = path.file_stem().and_then(|name| name.to_str());
        let name = name.expect("an input has a name").to_owned();
        let text = SourceText::from_bytes(fs::read(&path).expect(&name)).expect(&name);
        let recorded = fs::read_to_string(path.with_extension("txt")).expect(&name);
        inputs.push((name, Arc::new(text), recorded));
    }
    inputs.sort_by(|a, b| a.0.cmp(&b.0));
    inputs
}

/// The comments of a file that may be documentation comments, each with the ranges of its tokens: one,
/// or as many as it has lines with `///`.
fn comments(text: &SourceText, version: JavaVersion) -> Vec<Vec<TextRange>> {
    let mut comments: Vec<Vec<TextRange>> = Vec::new();
    let mut is_run = false;
    let mut line_ends = 0;
    for token in lex(text, version).tokens {
        match token.kind {
            TokenKind::Whitespace => {}
            TokenKind::LineTerminator => line_ends += 1,
            TokenKind::DocLineComment if is_run && line_ends == 1 => {
                comments
                    .last_mut()
                    .expect("a run has a line")
                    .push(token.range);
                line_ends = 0;
            }
            kind => {
                comments.push(vec![token.range]);
                is_run = kind == TokenKind::DocLineComment;
                line_ends = 0;
            }
        }
    }
    comments
}

fn is_markdown(text: &SourceText, token: TextRange) -> bool {
    text.as_str()[token.to_usize()].starts_with("///")
}

/// What a comparison of some comments comes to.
#[derive(Default)]
struct Report {
    /// How many comments agree with the JDK's tree, and how many of them are Markdown.
    compared: usize,
    markdown: usize,
    /// How many the JDK gives no tree, as no declaration has them.
    unpaired: usize,
    /// How many have a problem.
    with_problems: usize,
    applied: BTreeMap<Difference, usize>,
    /// The most levels that one comment nests, of all that counts to the limit on nesting.
    deepest: usize,
}

/// A comment as Ferrocup reads it, and what the comparison needs of it.
struct Ours {
    comment: DocComment,
    is_markdown: bool,
    records: Vec<Record<'static>>,
}

/// The documentation comments of a file, as Ferrocup reads them at one version. Or says what is wrong
/// with one.
fn read(text: &Arc<SourceText>, version: JavaVersion) -> Result<Vec<Ours>, String> {
    let mut read = Vec::new();
    for tokens in comments(text, version) {
        let comment = match tokens.as_slice() {
            [token] if !is_markdown(text, *token) => parse_traditional(text, *token, version),
            // Before Java 23 these lines document nothing.
            _ if version < JavaVersion::JAVA_23 => continue,
            lines => parse_markdown(text, lines, version),
        };
        let comment = match comment {
            Ok(comment) => comment,
            Err(DocError::NotAComment(_)) => continue,
            Err(error) => return Err(error.to_string()),
        };
        check(&comment).map_err(|error| error.to_string())?;
        records::check_frame(&comment)?;
        read.push(Ours {
            is_markdown: is_markdown(text, tokens[0]),
            records: records::records(&comment, version),
            comment,
        });
    }
    Ok(read)
}

/// Compares the comments of one file at one version, and adds what comes of it to the report. Or says
/// where the two part.
fn compare(
    text: &SourceText,
    read: &[Ours],
    answer: &Answer<'_>,
    report: &mut Report,
) -> Result<(), String> {
    let mut theirs = answer.comments.iter().peekable();
    for ours in read {
        let comment = &ours.comment;
        report.deepest = report.deepest.max(nesting::levels(comment));
        report.with_problems += usize::from(!comment.problems().is_empty());
        let is_markdown = ours.is_markdown;
        let ours = ours.records.clone();
        // The JDK's tree has the comment that it starts in. One with nothing in it starts nowhere.
        let (start, end) = records::offsets(comment.range());
        let their =
            theirs.next_if(
                |their| match their.records.first().and_then(|first| first.start) {
                    Some(place) => (start..end).contains(&place),
                    None => ours.is_empty(),
                },
            );
        let Some(their) = their else {
            report.unpaired += 1;
            continue;
        };
        if ours.is_empty() && their.records.len() == 1 && their.records[0].kind == "DOC_COMMENT" {
            report.compared += 1;
            continue;
        }
        let version = answer.version.number();
        let nodes = their.records.clone();
        let applied = if is_markdown {
            let mut applied = markdown::compare(ours, nodes, comment, version, text.as_str())?;
            // What the JDK loses of a comment is not there to compare.
            if !applied.contains(&Difference::LostAfterAnInlineTag) {
                applied.extend(commonmark::compare(comment, their, text.as_str())?);
            }
            report.markdown += 1;
            applied
        } else {
            let pieces = comment.root().descendants().flat_map(DocNode::pieces);
            let margins = pieces.filter(|piece| piece.kind() == PieceKind::Margin);
            let margins = margins
                .map(|piece| records::offsets(piece.range()).1)
                .collect();
            differences::compare(ours, nodes, version, text.as_str(), &margins)?
        };
        report.compared += 1;
        for difference in applied {
            *report.applied.entry(difference).or_insert(0) += 1;
        }
    }
    if theirs.next().is_some() {
        return Err("the JDK has a tree for a comment that Ferrocup has not".to_owned());
    }
    Ok(())
}

#[test]
fn every_comment_is_read_as_the_jdk_of_each_version_reads_it() {
    let mut failures = Vec::new();
    let mut compared = BTreeMap::new();
    let mut shown: BTreeMap<_, BTreeMap<String, BTreeMap<u8, usize>>> = BTreeMap::new();
    for (name, text, recorded) in inputs() {
        let answers = answers::read(&recorded);
        let versions: BTreeSet<u8> = answers.iter().map(|it| it.version.number()).collect();
        assert!(
            COMPARED_VERSIONS.iter().all(|it| versions.contains(it)),
            "{name}"
        );
        for answer in answers {
            let version = answer.version.number();
            let mut report = Report::default();
            let read = read(&text, answer.version);
            match read.and_then(|read| compare(&text, &read, &answer, &mut report)) {
                // Each comment of these files is one that the JDK reads.
                Ok(()) if report.unpaired > 0 => failures.push(format!(
                    "{name}, Java {version}: the JDK has no tree for {} comments",
                    report.unpaired
                )),
                Ok(()) => {
                    *compared.entry(version).or_insert(0) += report.compared;
                    for (difference, count) in report.applied {
                        let shown = shown.entry(difference).or_default();
                        let versions = shown.entry(name.clone()).or_default();
                        *versions.entry(version).or_insert(0) += count;
                    }
                }
                Err(difference) => failures.push(format!("{name}, Java {version}: {difference}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    for (version, count) in &compared {
        println!("Java {version}: {count} comments agree");
    }

    // An entry of the list that no comment shows would hide a difference that nobody has seen.
    assert!(
        Difference::ALL.iter().eq(shown.keys()),
        "{:?}",
        shown.keys()
    );
    let mut table = String::new();
    for (difference, inputs) in &shown {
        writeln!(table, "{difference:?}").expect("a string can be written to");
        for (name, versions) in inputs {
            let versions: Vec<String> = versions
                .iter()
                .map(|(v, count)| format!("{v}x{count}"))
                .collect();
            writeln!(table, "  {name}: {}", versions.join(" "))
                .expect("a string can be written to");
        }
    }
    expect_file![concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/snapshots/differences.txt"
    )]
    .assert_eq(&table);
}

/// Without this, a comparison that sees nothing would pass the test above.
#[test]
fn an_answer_that_is_changed_is_a_difference() {
    for (name, text, recorded) in inputs() {
        // The newest version alone, as each version is compared by itself.
        let last = recorded.rfind("J ").expect("an answer has a JDK");
        let version = answers::read(&recorded[last..])[0].version;
        // Only the answer changes, so Ferrocup reads the file once.
        let read = read(&text, version).expect(&name);
        let differs = |recorded: &str| {
            let answers = answers::read(recorded);
            answers.iter().any(|answer| {
                let mut report = Report::default();
                compare(&text, &read, answer, &mut report).is_err() || report.unpaired > 0
            })
        };
        let lines: Vec<&str> = recorded[last..].lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let with = |changed: &[&str]| {
                [&lines[..index], changed, &lines[index + 1..]]
                    .concat()
                    .join("\n")
            };
            // That of a comment with nothing in it says nothing.
            let has_nodes = lines
                .get(index + 1)
                .is_some_and(|next| next.starts_with("N 1 "));
            if line.starts_with("L ") {
                assert!(differs(&with(&[])), "{name}: without {line}");
                assert!(differs(&with(&["L Other"])), "{name}: {line}");
                continue;
            }
            let is_node = line.starts_with("N ") && (!line.starts_with("N 0 ") || has_nodes);
            // What the JDK's parser gives beside these is not compared.
            let text = ["Text", "SoftLineBreak", "TableHead", "TableBody"];
            let is_markdown = line.starts_with("M ") && !text.iter().any(|it| line.ends_with(it));
            // The type arguments of `[List<String>]` are HTML to that parser, and `[_a_]` has emphasis.
            // What it has in a reference is not compared.
            // Neither is a cell with nothing in it, nor a comment that the JDK loses the end of.
            let is_left_out = line.ends_with(" - - TableCell")
                || (name == "markdown-inline-tag-as-a-block-tag" && is_markdown)
                || name == "commonmark-references" && line.ends_with(" HtmlInline")
                || name == "commonmark-references-with-underscores" && line.ends_with("Emphasis");
            if is_left_out || (!is_node && !is_markdown) {
                continue;
            }
            let (record, kind) = line.rsplit_once(' ').expect(line);
            let other = format!("{record} OTHER");
            assert!(differs(&with(&[&other])), "{name}: {other}");
            // Text that is missing or given twice may be joined with what is beside it.
            if !matches!(kind, "TEXT" | "MARKDOWN") {
                assert!(differs(&with(&[])), "{name}: without {line}");
                assert!(differs(&with(&[line, line])), "{name}: {line} twice");
            }
            let fields: Vec<&str> = line.split(' ').collect();
            for field in [2, 3] {
                let Ok(place) = fields[field].parse::<usize>() else {
                    continue;
                };
                let mut fields = fields.clone();
                let moved = (place + 10_000).to_string();
                fields[field] = &moved;
                let moved = fields.join(" ");
                assert!(differs(&with(&[&moved])), "{name}: {moved}");
            }
        }
    }
}
