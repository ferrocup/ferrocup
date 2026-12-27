//! The benchmarks of the stages: what one iteration calls, and what is checked before the clock.
//!
//! Each calls the public function that a caller calls, on every file of its input, at the newest Java
//! version Ferrocup reads.

use std::hint::black_box;
use std::sync::Arc;
use std::thread;

use ferrocup_config::FormatterSettings;
use ferrocup_java_lexer::lex;
use ferrocup_java_parser::{STACK_SIZE, parse};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{LineIndex, SourceText};

use crate::corpus::Project;
use crate::formatting::layout_alone;
use crate::harness::{Benchmark, Prepared, Work};
use crate::record::Fingerprint;
use crate::shapes::{Shape, Size, source};
use crate::{doc_comments, formatting, lsp};

/// The version that every input is read at.
pub(crate) const VERSION: JavaVersion = JavaVersion::NEWEST;

/// The same version inside the clock, where the compiler must not know it. It would build a parser for
/// that version alone, which `ferr` never runs.
pub(crate) fn timed_version() -> JavaVersion {
    black_box(VERSION)
}

/// What the text of a file goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Lex,
    Parse,
    Lines,
    Doc,
    /// The formatter with the default options.
    Format,
    /// The formatter with every switch off.
    FormatLayout,
}

/// What a benchmark reads.
#[derive(Clone)]
enum Input {
    Shape(Shape, Size),
    Project(Project),
    /// One file with nothing in it.
    Empty,
}

/// Which syntax errors an input may have.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Errors {
    None,
    Some,
    Any,
}

/// The files of an input, in memory.
struct Files {
    texts: Vec<Arc<SourceText>>,
    refused: u64,
    errors: Errors,
}

/// Every benchmark of a stage and of the language server: on shapes at these sizes, and on each project.
pub fn benchmarks(sizes: &[Size], projects: &[Project]) -> Vec<Benchmark> {
    let mut benchmarks = Vec::new();
    for stage in Stage::ALL {
        for shape in Shape::ALL {
            for size in sizes {
                if stage.reads(shape) {
                    benchmarks.push(benchmark(stage, Input::Shape(shape, *size)));
                }
            }
        }
        for project in projects {
            benchmarks.push(benchmark(stage, Input::Project(project.clone())));
        }
    }
    benchmarks.push(benchmark(Stage::Parse, Input::Empty));
    benchmarks.push(Benchmark {
        name: "thread/empty".into(),
        prepare: Box::new(|| {
            let files = Input::Empty.files()?;
            each_file(&files, check_parser, parse_on_a_new_thread)
        }),
    });
    benchmarks.extend(lsp::benchmarks(sizes, projects));
    benchmarks
}

fn benchmark(stage: Stage, input: Input) -> Benchmark {
    Benchmark {
        name: format!("{}/{}", stage.name(), input.name()),
        prepare: Box::new(move || {
            let files = input.files()?;
            let mut prepared = match stage {
                Stage::Lex => each_file(&files, check_lexer, |text| lex(text, timed_version())),
                Stage::Parse => {
                    each_file(&files, check_parser, |text| parse(text, timed_version()))
                }
                Stage::Lines => {
                    each_file(&files, check_lines, |text| LineIndex::new(text.as_str()))
                }
                Stage::Doc => doc_comments::prepare(&files.texts),
                Stage::Format => formatting::prepare(&files.texts, FormatterSettings::default()),
                Stage::FormatLayout => formatting::prepare(&files.texts, layout_alone()),
            }?;
            if files.refused > 0 {
                prepared.counts.push(("refused-files", files.refused));
            }
            Ok(prepared)
        }),
    }
}

/// Starts a thread with the stack that the parser needs, parses a file on it and joins it.
#[expect(
    clippy::expect_used,
    reason = "a run without the thread would be fast and wrong, so it stops here"
)]
fn parse_on_a_new_thread(text: &Arc<SourceText>) {
    let text = Arc::clone(text);
    let thread = thread::Builder::new().stack_size(STACK_SIZE);
    let thread = thread.spawn(move || drop(black_box(parse(&text, timed_version()))));
    let thread = thread.expect("the system starts a thread");
    thread.join().expect("the parser does not panic");
}

/// Calls a function on each file, and drops what it gives back.
struct EachFile<F> {
    texts: Vec<Arc<SourceText>>,
    call: F,
}

impl<T, F: Fn(&Arc<SourceText>) -> T> Work for EachFile<F> {
    fn iterate(&mut self) {
        for text in &self.texts {
            drop(black_box((self.call)(black_box(text))));
        }
    }
}

/// What is counted in an input, by name.
type Counts = Vec<(&'static str, u64)>;

/// Checks that one iteration does the work, and makes ready a call for each file.
fn each_file<T>(
    files: &Files,
    check: impl Fn(&Files) -> Result<Counts, String>,
    call: impl Fn(&Arc<SourceText>) -> T + 'static,
) -> Result<Prepared, String> {
    Ok(Prepared {
        input: Fingerprint::of(files.texts.iter().map(|text| text.as_str())),
        counts: check(files)?,
        work: Box::new(EachFile {
            texts: files.texts.clone(),
            call,
        }),
    })
}

impl Stage {
    const ALL: [Self; 6] = [
        Self::Lex,
        Self::Parse,
        Self::Lines,
        Self::Doc,
        Self::Format,
        Self::FormatLayout,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Lex => "lex",
            Self::Parse => "parse",
            Self::Lines => "lines",
            Self::Doc => "doc",
            Self::Format => "format",
            Self::FormatLayout => "format-layout",
        }
    }

    /// Whether the shape tells something about the stage. An index of lines depends on how long the
    /// lines are and on whether they are ASCII, and on nothing else in them. The other shapes have few
    /// documentation comments. The formatter takes no file with a syntax error.
    fn reads(self, shape: Shape) -> bool {
        match self {
            Self::Lex | Self::Parse => true,
            Self::Lines => matches!(shape, Shape::Members | Shape::Comments | Shape::NonAscii),
            Self::Doc => matches!(shape, Shape::Comments | Shape::Markdown),
            Self::Format | Self::FormatLayout => shape != Shape::Broken,
        }
    }
}

impl Input {
    fn name(&self) -> String {
        match self {
            Self::Shape(shape, size) => shape.input_name(*size),
            Self::Project(project) => format!("corpus-{}", project.name),
            Self::Empty => "empty".into(),
        }
    }

    fn files(&self) -> Result<Files, String> {
        Ok(match self {
            Self::Shape(shape, size) => Files {
                texts: vec![source(shape.build(*size)?)?],
                refused: 0,
                errors: match shape {
                    Shape::Broken => Errors::Some,
                    _ => Errors::None,
                },
            },
            Self::Project(project) => {
                let files = project.read()?;
                Files {
                    texts: files.texts,
                    refused: files.refused,
                    errors: Errors::Any,
                }
            }
            Self::Empty => Files {
                texts: vec![source(String::new())?],
                refused: 0,
                errors: Errors::None,
            },
        })
    }
}

fn check_lexer(files: &Files) -> Result<Counts, String> {
    let (mut tokens, mut errors) = (0, 0);
    for text in &files.texts {
        let lexed = lex(text, VERSION);
        ferrocup_java_lexer::check(text, &lexed).map_err(|error| error.to_string())?;
        tokens += lexed.tokens.len() as u64;
        errors += lexed.errors.len() as u64;
    }
    // A file with a token missing may still have only tokens that the lexer reads.
    if files.errors == Errors::None && errors > 0 {
        return Err(format!("the lexer finds {errors} errors in the input"));
    }
    Ok(vec![("tokens", tokens), ("errors", errors)])
}

fn check_parser(files: &Files) -> Result<Counts, String> {
    let (mut tokens, mut nodes, mut errors, mut wrong_files) = (0, 0, 0, 0);
    for text in &files.texts {
        let parsed = parse(text, VERSION).map_err(|error| error.to_string())?;
        ferrocup_java_syntax::check(&parsed.tree).map_err(|error| error.to_string())?;
        if parsed.tree.root().text() != text.as_str() {
            return Err("a tree does not give its text back".into());
        }
        tokens += parsed.tree.tokens().count() as u64;
        nodes += parsed.tree.nodes().count() as u64;
        errors += parsed.errors.len() as u64;
        wrong_files += u64::from(!parsed.errors.is_empty());
    }
    let is_right = match files.errors {
        Errors::None => errors == 0,
        Errors::Some => errors > 0,
        Errors::Any => true,
    };
    if !is_right {
        return Err(format!("the input has {errors} syntax errors"));
    }
    Ok(vec![
        ("tokens", tokens),
        ("nodes", nodes),
        ("errors", errors),
        ("files-with-errors", wrong_files),
    ])
}

fn check_lines(files: &Files) -> Result<Counts, String> {
    let mut lines = 0;
    for text in &files.texts {
        let text = text.as_str();
        let index = LineIndex::new(text).ok_or("a file is too long for an index of lines")?;
        // A line ends with a line feed, a carriage return, or one of each.
        let ends = text.matches(['\n', '\r']).count() - text.matches("\r\n").count();
        if usize::try_from(index.last_line()) != Ok(ends) {
            return Err(format!(
                "the index has a last line {}, and the text has {ends} line endings",
                index.last_line()
            ));
        }
        lines += u64::from(index.last_line()) + 1;
    }
    Ok(vec![("lines", lines)])
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_benchmark_is_named_by_its_stage_and_its_input() {
        let project = Project {
            name: "one".into(),
            folder: "one".into(),
            files: vec![PathBuf::from("one/A.java")],
        };
        let benchmarks = benchmarks(&[Size::Small, Size::Large], &[project]);
        let names: HashSet<_> = benchmarks.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names.len(), benchmarks.len(), "no name is there twice");
        // The names that the design document gives its questions in.
        for name in [
            "lex/comments-256k",
            "lex/literals-1m",
            "lex/corpus-one",
            "parse/members-256k",
            "parse/nested-1m",
            "parse/lookahead-1m",
            "parse/corpus-one",
            "parse/empty",
            "doc/comments-256k",
            "doc/markdown-1m",
            "doc/corpus-one",
            "format/chain-256k",
            "format/corpus-one",
            "format-layout/members-1m",
            "format-layout/corpus-one",
            "lines/corpus-one",
            "thread/empty",
            "lsp-format/members-256k",
            "lsp-format/corpus-one",
            "lsp-format/unit",
            "lsp-format/unit-deep",
            "lsp-format-utf-8/non-ascii-1m",
            "lsp-range/members-256k",
            "lsp-change/members-1m",
            "lsp-ping/none",
            "lsp-open/members-1m",
            "lsp-open/unit",
        ] {
            assert!(names.contains(name), "{name}");
        }
        assert!(names.iter().all(|name| !name.contains([' ', '|'])));
        assert!(!names.contains("format/broken-256k"));
    }

    /// It starts no benchmark: it formats one unit of each shape, and checks the result.
    #[test]
    fn each_shape_that_the_formatter_reads_can_be_formatted() {
        let check = || {
            for shape in Shape::ALL {
                for (stage, settings) in [
                    (Stage::Format, FormatterSettings::default()),
                    (Stage::FormatLayout, layout_alone()),
                ] {
                    if stage.reads(shape) {
                        let files = Input::Shape(shape, Size::Unit).files().unwrap();
                        let prepared = formatting::prepare(&files.texts, settings);
                        let error = prepared.err();
                        assert_eq!(error, None, "{shape:?} for {}", stage.name());
                    }
                }
            }
        };
        let thread = thread::Builder::new().stack_size(STACK_SIZE);
        thread.spawn(check).unwrap().join().unwrap();
    }

    #[test]
    #[ignore = "it runs every benchmark once, which is asked for"]
    fn one_iteration_of_each_benchmark_does_its_work_on_one_unit() {
        let run = || {
            for benchmark in benchmarks(&[Size::Unit], &[]) {
                let prepared = (benchmark.prepare)();
                let mut prepared = prepared.unwrap_or_else(|e| panic!("{}: {e}", benchmark.name));
                assert!(prepared.counts.iter().any(|(_, count)| *count > 0));
                prepared.work.iterate();
                prepared.work.close().unwrap();
            }
        };
        let thread = thread::Builder::new().stack_size(STACK_SIZE);
        thread.spawn(run).unwrap().join().unwrap();
    }
}
