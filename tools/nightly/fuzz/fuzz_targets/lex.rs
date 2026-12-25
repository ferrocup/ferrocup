//! Lexes any text, and checks what the lexer promises of a result.
//!
//! The first byte picks the Java version, and its highest bit picks how the rest is read: as the
//! bytes of a file, which are dropped when no Java file can hold them, or as a list of pieces of
//! Java.
#![no_main]
#![expect(
    clippy::disallowed_types,
    reason = "`fuzz_target!` expands to code that opens a file, which no code of Ferrocup does here"
)]

use ferrocup_java_lexer::{check, lex};
use ferrocup_text::SourceText;
use ferrocup_tool_fuzz::{java_text, java_version};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let text = if first < 0x80 {
        SourceText::from_bytes(rest.to_vec())
    } else {
        SourceText::from_string(java_text(rest))
    };
    if let Ok(text) = text {
        assert_eq!(check(&text, &lex(&text, java_version(first))), Ok(()));
    }
});
