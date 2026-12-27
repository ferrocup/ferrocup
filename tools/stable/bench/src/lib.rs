//! Benchmarks Ferrocup: the benchmarks and their inputs, the harness that times a benchmark and counts its memory, the file a
//! result is written to, and the comparison of two builds.
//!
//! The design document is `docs/design/benchmarks.md`.

pub mod allocator;
pub mod compare;
pub mod corpus;
mod doc_comments;
pub mod ferr_fmt;
pub mod ferr_lsp;
mod formatting;
pub mod harness;
mod lsp;
pub mod record;
pub mod shapes;
pub mod stages;
pub mod statistics;

#[cfg(test)]
mod tests {
    /// The lines of the release profile of a manifest.
    fn release_profile(manifest: &str) -> Vec<&str> {
        let lines = manifest
            .lines()
            .skip_while(|line| *line != "[profile.release]");
        let lines = lines.enumerate();
        let lines = lines.take_while(|(index, line)| *index == 0 || !line.starts_with('['));
        let lines = lines.map(|(_, line)| line.trim());
        lines
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect()
    }

    #[test]
    fn a_benchmark_is_built_as_ferr_is_released() {
        let ships = release_profile(include_str!("../../../../Cargo.toml"));
        assert!(ships.len() > 1);
        assert_eq!(release_profile(include_str!("../../Cargo.toml")), ships);
    }
}
