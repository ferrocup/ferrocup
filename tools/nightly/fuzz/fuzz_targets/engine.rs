//! Gives the engine any bytes as a file, and checks that it formats or reports them, and that a
//! formatted file is formatted already.
//!
//! The first byte picks the Java version, and whether the rest is the bytes of the file or words of
//! Java. The second byte picks the line ending. The other settings are the defaults: the target
//! `format` tries the formatter with every option. The last bytes pick a range of the file, which is
//! formatted too.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file, which no code of Ferrocup does here"
)]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a target stops at what is wrong"
)]

use std::sync::Arc;
use std::thread;

use ferrocup_config::{FERROCUP_VERSION, Settings, read};
use ferrocup_diagnostics::to_text;
use ferrocup_engine::{FileResult, Part, SYNTAX_ERRORS_SHOWN, format};
use ferrocup_java_syntax::STACK_SIZE;
use ferrocup_text::{Offset, SourceText, TextRange, apply_edits};
use ferrocup_tool_fuzz::{java_version, java_words};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let [first, second, rest @ ..] = data else {
        return;
    };
    let bytes = if first & 0x80 == 0 {
        rest.to_vec()
    } else {
        java_words(rest).into_bytes()
    };
    let settings = settings(*first, *second);
    let ends = rest.last_chunk().copied().unwrap_or_default();
    // As in the target `parse`.
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(4 * STACK_SIZE)
            .spawn_scoped(scope, || check(bytes, &settings, ends))
            .expect("the system starts a thread");
    });
});

fn settings(version: u8, ending: u8) -> Settings {
    let version = java_version(version & 0x7F);
    let ending = match ending % 3 {
        0 => "lf",
        1 => "crlf",
        _ => "cr",
    };
    let toml = format!(
        "java-version = {version}\nferrocup-version = \"{FERROCUP_VERSION}\"\n\
         [formatter]\nline-ending = \"{ending}\"\n"
    );
    let text = SourceText::from_string(toml).expect("the settings are a text");
    let file = read(&text);
    file.settings().expect("the settings are right").clone()
}

fn check(bytes: Vec<u8>, settings: &Settings, ends: [u8; 4]) {
    let text = SourceText::from_bytes(bytes).map(Arc::new);
    let whole = format(text.as_ref(), settings, Part::WholeFile);
    if let Ok(text) = &text {
        check_range(text, settings, ends, &whole);
    }
    match whole {
        FileResult::Formatted { edits } => {
            let text = text.expect("a refused text is not formatted");
            let result = apply_edits(text.as_str(), &edits).expect("the edits are in order");
            let result = Arc::new(SourceText::from_string(result).expect("the result is a file"));
            // It has no syntax error, and nothing is left to change.
            assert_eq!(
                format(Ok(&result), settings, Part::WholeFile),
                FileResult::Formatted { edits: Vec::new() }
            );
        }
        FileResult::Reported(reported) => {
            let shown = reported.diagnostics().len();
            assert!((1..=SYNTAX_ERRORS_SHOWN).contains(&shown));
            assert!(reported.left_out() == 0 || shown == SYNTAX_ERRORS_SHOWN);
            let text = text.ok();
            let subject = reported.subject("A.java", text.as_deref());
            to_text(subject, reported.diagnostics(), 0).expect("every place is in the text");
        }
        result => panic!("a text is formatted or reported, and not {result:?}"),
    }
}

/// Formats a range, and checks it against the result of the whole file: the file is reported for the same
/// reasons, or the whole of the new text is formatted to the same one.
fn check_range(text: &Arc<SourceText>, settings: &Settings, ends: [u8; 4], whole: &FileResult) {
    let [a, b, c, d] = ends.map(usize::from);
    let length = text.as_str().len();
    let mut ends = [(a << 8 | b) % (length + 1), (c << 8 | d) % (length + 1)];
    ends.sort_unstable();
    let [start, end] = ends.map(|end| Offset::from_usize(end).expect("the text is short"));
    let range = TextRange::new(start, end).expect("the ends are in order");
    let result = format(Ok(text), settings, Part::Range(range));
    let FileResult::Formatted { edits } = result else {
        assert_eq!(result, *whole);
        return;
    };
    let FileResult::Formatted { edits: all } = whole else {
        panic!("a file is reported, and a range of it is formatted");
    };
    let result = apply_edits(text.as_str(), &edits).expect("the edits are in order");
    let result = Arc::new(SourceText::from_string(result).expect("the result is a file"));
    let FileResult::Formatted { edits } = format(Ok(&result), settings, Part::WholeFile) else {
        panic!("the result is formatted");
    };
    assert_eq!(
        apply_edits(result.as_str(), &edits),
        apply_edits(text.as_str(), all)
    );
}
