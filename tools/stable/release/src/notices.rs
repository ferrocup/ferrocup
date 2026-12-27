//! What a build printed for `ferr licenses`.

use std::path::Path;

use crate::files;

/// The license files of Ferrocup, in the order in which `ferr licenses` prints them.
pub(crate) const LICENSES: [&str; 2] = ["LICENSE-MIT", "LICENSE-APACHE"];

/// Asks that `printed` is the two license files of `root` and then exactly the committed list of the
/// notices for `target`. It gives what comes before that list, which is the same for every target.
pub(crate) fn before_the_list<'a>(
    target: &str,
    root: &Path,
    printed: &'a [u8],
) -> Result<&'a [u8], String> {
    let list = files::read(&root.join(format!("crates/ferrocup_cli/notices/{target}.txt")))?;
    let before = printed.strip_suffix(list.as_slice());
    let mut rest = before;
    for name in LICENSES {
        let license = files::read(&root.join(name))?;
        rest = rest.and_then(|text| after(text, &license));
    }
    before.filter(|_| rest.is_some()).ok_or_else(|| {
        format!(
            "what the build for {target} printed is not the two licenses and then its list of notices"
        )
    })
}

/// What comes after the first `part` in `text`.
fn after<'a>(text: &'a [u8], part: &[u8]) -> Option<&'a [u8]> {
    let at = text
        .windows(part.len().max(1))
        .position(|window| window == part)?;
    text.get(at + part.len()..)
}
