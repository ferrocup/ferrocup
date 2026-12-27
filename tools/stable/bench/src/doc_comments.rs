//! The benchmark of the two parsers of documentation comments.
//!
//! Before the clock each file is parsed and its documentation comments are found. One iteration calls
//! the parser of each comment's form on every one of them, and nothing else.

use std::hint::black_box;
use std::sync::Arc;

use ferrocup_java_doc::{DocComment, DocError, DocPiece, parse_markdown, parse_traditional};
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::{DocCommentForm, SyntaxToken, SyntaxTree, doc_comments};
use ferrocup_text::{SourceText, TextRange};

use crate::harness::{Prepared, Work};
use crate::record::{COMMENT_BYTES, Fingerprint};
use crate::stages::{VERSION, timed_version};

/// Where a documentation comment is, in the form that its parser takes.
enum Place {
    Traditional(TextRange),
    /// The range of each `///` line.
    Markdown(Vec<TextRange>),
}

/// A file, with its documentation comments.
struct File {
    text: Arc<SourceText>,
    comments: Vec<Place>,
}

struct EachComment(Vec<File>);

impl Work for EachComment {
    fn iterate(&mut self) {
        for file in &self.0 {
            for comment in &file.comments {
                drop(black_box(read(black_box(&file.text), black_box(comment))));
            }
        }
    }
}

fn read(text: &Arc<SourceText>, comment: &Place) -> Result<DocComment, DocError> {
    match comment {
        Place::Traditional(range) => parse_traditional(text, *range, timed_version()),
        Place::Markdown(lines) => parse_markdown(text, lines, timed_version()),
    }
}

/// The documentation comments of a tree, in the order of the file.
fn places(tree: &SyntaxTree) -> Vec<Place> {
    let comments = doc_comments(tree).into_iter();
    let places = comments.map(|comment| match comment.form() {
        DocCommentForm::Traditional => Place::Traditional(comment.range(tree)),
        DocCommentForm::Markdown => {
            Place::Markdown(comment.tokens(tree).map(SyntaxToken::range).collect())
        }
    });
    places.collect()
}

/// Finds the comments of some files, and checks and counts what the parsers give for them.
///
/// # Errors
///
/// When a parser refuses a comment, or its tree is not the comment.
pub(crate) fn prepare(texts: &[Arc<SourceText>]) -> Result<Prepared, String> {
    let (mut traditional, mut markdown, mut bytes) = (0, 0, 0);
    let (mut pieces, mut nodes, mut problems) = (0, 0, 0);
    let mut files = Vec::new();
    for text in texts {
        let parsed = parse(text, VERSION).map_err(|error| error.to_string())?;
        let comments = places(&parsed.tree);
        for comment in &comments {
            match comment {
                Place::Traditional(_) => traditional += 1,
                Place::Markdown(_) => markdown += 1,
            }
            let read = read(text, comment).map_err(|error| error.to_string())?;
            ferrocup_java_doc::check(&read).map_err(|error| error.to_string())?;
            let written: String = read.pieces().map(DocPiece::text).collect();
            if text.as_str().get(read.range().to_usize()) != Some(written.as_str()) {
                return Err("the tree of a comment does not give its text back".into());
            }
            bytes += written.len() as u64;
            pieces += read.pieces().count() as u64;
            nodes += read.nodes().count() as u64;
            problems += read.problems().len() as u64;
        }
        files.push(File {
            text: Arc::clone(text),
            comments,
        });
    }
    Ok(Prepared {
        input: Fingerprint::of(texts.iter().map(|text| text.as_str())),
        counts: vec![
            ("traditional", traditional),
            ("markdown", markdown),
            (COMMENT_BYTES, bytes),
            ("pieces", pieces),
            ("nodes", nodes),
            ("problems", problems),
        ],
        work: Box::new(EachComment(files)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{Shape, Size, source};

    #[test]
    fn each_comment_is_found_in_its_form() {
        let text = "/** a */ class A {\n  /// b\n  /// c\n  int d; /* e */\n\n  /// f\n}\n";
        let text = source(text.to_owned()).unwrap();
        let tree = parse(&text, VERSION).unwrap().tree;
        let shown = |range: &TextRange| text.as_str().get(range.to_usize()).unwrap();
        let places = places(&tree);
        let places = places.iter().map(|place| match place {
            Place::Traditional(range) => vec!["traditional", shown(range)],
            Place::Markdown(lines) => lines.iter().map(shown).collect(),
        });
        let places: Vec<Vec<&str>> = places.collect();
        assert_eq!(
            places,
            [
                vec!["traditional", "/** a */"],
                vec!["/// b", "/// c"],
                vec!["/// f"]
            ]
        );
    }

    #[test]
    fn the_comments_of_a_shape_have_no_problem() {
        for shape in [Shape::Comments, Shape::Markdown] {
            let text = source(shape.build(Size::Unit).unwrap()).unwrap();
            let tree = parse(&text, VERSION).unwrap().tree;
            for comment in places(&tree) {
                assert_eq!(read(&text, &comment).unwrap().problems(), [], "{shape:?}");
            }
        }
    }
}
