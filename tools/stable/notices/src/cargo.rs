//! What Cargo says of the crates.

use std::env;
use std::path::Path;
use std::process::Command;

/// Runs Cargo at the root of the repository, with the locked dependencies and no network, and gives
/// what it printed.
pub(crate) fn run(root: &Path, arguments: &[&str]) -> Result<String, String> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let shown = format!("cargo {}", arguments.join(" "));
    let output = Command::new(cargo)
        .args(arguments)
        .args(["--locked", "--offline"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("cannot run `{shown}`: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "`{shown}` failed. If a crate is missing, run `cargo fetch --locked`, which fetches the \
             crates of every target.\n{}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("`{shown}` printed no UTF-8 text"))
}
