//! Gives the engine any bytes as a file, and checks that it formats or reports them, and that a
//! formatted file is formatted already.
//!
//! The first byte picks the Java version, and whether the rest is the bytes of the file or words of
//! Java. The second byte picks the line ending. The other settings are the defaults: the target
//! `format` tries the formatter with every option.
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
use ferrocup_engine::{FileResult, SYNTAX_ERRORS_SHOWN, format};
use ferrocup_java_syntax::STACK_SIZE;
use ferrocup_text::{SourceText, apply_edits};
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
    // As in the target `parse`.
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(4 * STACK_SIZE)
            .spawn_scoped(scope, || check(bytes, &settings))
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

fn check(bytes: Vec<u8>, settings: &Settings) {
    let text = SourceText::from_bytes(bytes).map(Arc::new);
    match format(text.as_ref(), settings) {
        FileResult::Formatted { edits } => {
            let text = text.expect("a refused text is not formatted");
            let result = apply_edits(text.as_str(), &edits).expect("the edits are in order");
            let result = Arc::new(SourceText::from_string(result).expect("the result is a file"));
            // It has no syntax error, and nothing is left to change.
            assert_eq!(
                format(Ok(&result), settings),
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
