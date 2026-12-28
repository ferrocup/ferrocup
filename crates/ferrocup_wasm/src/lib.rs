//! The formatter for the playground, a page that runs it in the browser.
//!
//! [`format`](format()) takes the text of a Java file and the text of a `ferrocup.toml`, and gives an
//! [`Answer`] that the page can show as it is. It decides nothing itself: `ferrocup_engine` does, as
//! for the command line and an editor.
//!
//! `wasm-bindgen` writes the JavaScript that calls what is public here. That interface is for the
//! page of this repository alone, and may change at any time.
//!
//! The design document is `docs/design/playground.md`.

mod format;
#[expect(
    clippy::float_cmp,
    reason = "wasm-bindgen writes a comparison of the number that JavaScript has for a variant"
)]
mod kind;

use ferrocup_config::FERROCUP_VERSION;
use ferrocup_java_version::JavaVersion;
use wasm_bindgen::prelude::wasm_bindgen;

pub use kind::Kind;

/// What became of a text.
#[wasm_bindgen]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    kind: Kind,
    text: String,
}

#[wasm_bindgen]
impl Answer {
    /// What the answer says.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The text that goes with the [kind](Self::kind).
    #[wasm_bindgen(getter)]
    pub fn text(&self) -> String {
        self.text.clone()
    }
}

/// Formats the text of a Java file with the settings of a `ferrocup.toml`, whose text is
/// `configuration`.
///
/// The parser recurses over nested Java. A browser gives a call less stack than a thread of `ferr` has,
/// so code that nests close to the limit may overflow it. The browser then ends the call with an
/// exception, and the module must not be called again.
#[wasm_bindgen]
pub fn format(java: String, configuration: String) -> Answer {
    format::format(java, configuration)
}

/// The version of Ferrocup that this is.
#[wasm_bindgen]
pub fn version() -> String {
    FERROCUP_VERSION.to_owned()
}

/// A `ferrocup.toml` with the required keys alone: the newest Java version, and
/// [this version](version) of Ferrocup.
#[wasm_bindgen]
pub fn first_configuration() -> String {
    format!(
        "java-version = {}\nferrocup-version = \"{FERROCUP_VERSION}\"\n",
        JavaVersion::NEWEST.number()
    )
}
