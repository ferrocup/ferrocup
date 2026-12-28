//! The kinds of answer. They have a module of their own because the lint exception for the code that
//! `wasm-bindgen` writes for an enum can only be made for a module.

use wasm_bindgen::prelude::wasm_bindgen;

/// What an [`Answer`](crate::Answer) says of the text.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The text was formatted. The answer's text is all of the new text.
    Formatted,
    /// The text is left as it is. The answer's text is the diagnostics that say why.
    Reported,
    /// The `ferrocup.toml` leaves the file out. The answer's text is empty.
    LeftOut,
    /// Ferrocup itself failed, which says nothing about the text. The answer's text says how.
    Failed,
}
