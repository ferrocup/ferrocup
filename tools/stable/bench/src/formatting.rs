//! The benchmark of the formatter.
//!
//! Before the clock each file is parsed, and one with a syntax error is left out. One iteration calls
//! the formatter on the tree of every other file, and nothing else.

use std::hint::black_box;
use std::sync::Arc;

use ferrocup_config::FormatterSettings;
use ferrocup_java_format::format;
use ferrocup_java_parser::parse;
use ferrocup_java_syntax::SyntaxTree;
use ferrocup_text::{SourceText, apply_edits};

use crate::harness::{Prepared, Work};
use crate::record::Fingerprint;
use crate::stages::VERSION;

/// The default options with every switch off, which leaves the layout alone.
pub(crate) fn layout_alone() -> FormatterSettings {
    // Each field is named, so that a new switch does not stay on here unseen.
    let FormatterSettings {
        indent_width,
        line_width,
        line_ending,
        off_marker,
        on_marker,
        sort_imports: _,
        remove_unused_imports: _,
        reorder_modifiers: _,
        reflow_strings: _,
        format_doc_comments: _,
        remove_redundant_semicolons: _,
        remove_empty_annotation_parentheses: _,
        remove_lambda_parameter_parentheses: _,
        sort_module_directives: _,
        add_braces: _,
        uppercase_long_suffix: _,
        sort_doc_tags: _,
    } = FormatterSettings::default();
    FormatterSettings {
        indent_width,
        line_width,
        line_ending,
        off_marker,
        on_marker,
        sort_imports: false,
        remove_unused_imports: false,
        reorder_modifiers: false,
        reflow_strings: false,
        format_doc_comments: false,
        remove_redundant_semicolons: false,
        remove_empty_annotation_parentheses: false,
        remove_lambda_parameter_parentheses: false,
        sort_module_directives: false,
        add_braces: false,
        uppercase_long_suffix: false,
        sort_doc_tags: false,
    }
}

struct EachTree {
    trees: Vec<SyntaxTree>,
    settings: FormatterSettings,
}

impl Work for EachTree {
    fn iterate(&mut self) {
        for tree in &self.trees {
            drop(black_box(format(
                black_box(tree),
                black_box(&self.settings),
            )));
        }
    }
}

/// Parses some files, and checks and counts what the formatter gives for them. The input is the files
/// that are formatted.
///
/// # Errors
///
/// When the formatter refuses a file, when its result has a syntax error or is changed by a second run,
/// and when every file is left out.
pub(crate) fn prepare(
    texts: &[Arc<SourceText>],
    settings: FormatterSettings,
) -> Result<Prepared, String> {
    let (mut trees, mut wrong_files) = (Vec::new(), 0);
    let (mut nodes, mut edits, mut result_bytes) = (0, 0, 0);
    for text in texts {
        let parsed = parse(text, VERSION).map_err(|error| error.to_string())?;
        if !parsed.errors.is_empty() {
            wrong_files += 1;
            continue;
        }
        let given = format(&parsed.tree, &settings).map_err(|error| error.to_string())?;
        let result = apply_edits(text.as_str(), &given).map_err(|error| error.to_string())?;
        check(&result, &settings)?;
        nodes += parsed.tree.nodes().count() as u64;
        edits += given.len() as u64;
        result_bytes += result.len() as u64;
        trees.push(parsed.tree);
    }
    if trees.is_empty() {
        return Err("no file of the input can be formatted".into());
    }
    Ok(Prepared {
        input: Fingerprint::of(trees.iter().map(|tree| tree.text().as_str())),
        counts: vec![
            ("nodes", nodes),
            ("edits", edits),
            ("result-bytes", result_bytes),
            ("files-with-errors", wrong_files),
        ],
        work: Box::new(EachTree { trees, settings }),
    })
}

/// Checks that a result is Java, and that it is formatted.
fn check(result: &str, settings: &FormatterSettings) -> Result<(), String> {
    let text = SourceText::from_string(result.to_owned()).map_err(|error| error.to_string())?;
    let parsed = parse(&Arc::new(text), VERSION).map_err(|error| error.to_string())?;
    if !parsed.errors.is_empty() {
        return Err("a formatted file has a syntax error".into());
    }
    let again = format(&parsed.tree, settings).map_err(|error| error.to_string())?;
    if !again.is_empty() {
        return Err("a formatted file is changed by a second run".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::source;

    fn texts(files: &[&str]) -> Vec<Arc<SourceText>> {
        let files = files.iter().map(|file| source((*file).to_owned()).unwrap());
        files.collect()
    }

    #[test]
    fn a_file_with_a_syntax_error_is_left_out_and_counted() {
        let [right, wrong] = ["class A{}", "class"];
        let prepared = prepare(&texts(&[right, wrong]), FormatterSettings::default()).unwrap();
        assert_eq!(prepared.input, Fingerprint::of([right]));
        let count = |name| {
            let mut counts = prepared.counts.iter();
            counts
                .find(|(count, _)| *count == name)
                .map(|(_, count)| *count)
        };
        assert_eq!(count("files-with-errors"), Some(1));
        assert_eq!(count("result-bytes"), Some("class A {}\n".len() as u64));
        assert_ne!(count("edits"), Some(0));
        assert!(prepare(&texts(&[wrong]), FormatterSettings::default()).is_err());
    }

    #[test]
    fn a_result_that_is_wrong_is_an_error() {
        let settings = FormatterSettings::default();
        assert_eq!(check("class A {}\n", &settings), Ok(()));
        check("class A{}", &settings).unwrap_err();
        check("class", &settings).unwrap_err();
    }

    #[test]
    fn no_rewrite_is_made_when_every_switch_is_off() {
        let text = "import b.B;\nimport a.A;\n\n/** a   b */\n@C()\nfinal public class D {\n  \
                    long e = 1l;\n  ;\n\n  void f() {\n    if (g) h((i) -> i);\n  }\n}\n";
        assert_eq!(check(text, &layout_alone()), Ok(()));
        check(text, &FormatterSettings::default()).unwrap_err();
    }
}
