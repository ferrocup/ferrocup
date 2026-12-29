//! The committed counts of the comparison on the corpus.

use std::path::Path;
use std::{fs, io};

/// The file with the counts, from the root of the repository.
const COUNTS: &str = "tools/stable/reference/corpus.txt";

/// Whether the file is written and not compared. A run in CI never writes it: it would pass whatever the
/// counts are.
pub(crate) fn writes(is_asked: bool, in_ci: bool) -> Result<bool, String> {
    if is_asked && in_ci {
        return Err("UPDATE_EXPECT is set in CI, where the counts are only compared".to_owned());
    }
    Ok(is_asked)
}

/// Writes the counts, or fails when they are not the ones in the file.
pub(crate) fn hold(root: &Path, counts: &str, writes: bool) -> Result<(), String> {
    let path = root.join(COUNTS);
    if writes {
        return fs::write(path, counts).map_err(|error| format!("cannot write {COUNTS}: {error}"));
    }
    let held = match fs::read_to_string(path) {
        Ok(held) => held,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("cannot read {COUNTS}: {error}")),
    };
    // Git can be set to write other line endings.
    let (held, now): (Vec<&str>, Vec<&str>) = (held.lines().collect(), counts.lines().collect());
    if held == now {
        return Ok(());
    }
    let only = |sign, some: &[&str], others: &[&str]| -> Vec<String> {
        let some = some.iter().filter(|line| !others.contains(line));
        some.map(|line| format!("  {sign} {line}")).collect()
    };
    let changed = [only('-', &held, &now), only('+', &now, &held)].concat();
    Err(format!(
        "the counts are not the ones in {COUNTS}:\n{}\nTie each new difference to a departure first. \
         Then run `UPDATE_EXPECT=1 just compare-corpus`, and commit the file.",
        changed.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::{env, process};

    use super::*;

    const NOW: &str = "files that are the same: 5\nfiles that differ: 2\n";

    /// A root with this file of counts, or with none. It goes when the test ends.
    struct Root(PathBuf);

    impl Root {
        fn new(test: &str, held: Option<&str>) -> Self {
            let root = env::temp_dir().join(format!("ferrocup-counts-{}-{test}", process::id()));
            let path = root.join(COUNTS);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            if let Some(held) = held {
                fs::write(path, held).unwrap();
            }
            Self(root)
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            // A folder left behind is in the place for temporary files.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_same_counts_pass() {
        for (test, held) in [
            ("same", NOW.to_owned()),
            ("crlf", NOW.replace('\n', "\r\n")),
        ] {
            assert_eq!(hold(&Root::new(test, Some(&held)).0, NOW, false), Ok(()));
        }
    }

    #[test]
    fn a_count_that_is_higher_lower_missing_or_one_too_many_fails() {
        for (test, held, told) in [
            (
                "higher",
                Some(NOW.replace('2', "3")),
                "- files that differ: 3\n  + files that differ: 2\n",
            ),
            (
                "lower",
                Some(NOW.replace('2', "1")),
                "- files that differ: 1\n  + files that differ: 2\n",
            ),
            (
                "missing",
                Some(NOW.replace("files that differ: 2\n", "")),
                "  + files that differ: 2\n",
            ),
            ("more", Some(format!("{NOW}lines: 1\n")), "  - lines: 1\n"),
            (
                "empty",
                Some(String::new()),
                "  + files that are the same: 5\n",
            ),
            ("none", None, "  + files that are the same: 5\n"),
        ] {
            let root = Root::new(test, held.as_deref());
            let error = hold(&root.0, NOW, false).unwrap_err();
            assert!(error.contains(told), "{test}: {error}");
            assert!(error.contains("`UPDATE_EXPECT=1 just compare-corpus`"));
            // Only what was asked for writes it.
            assert_eq!(fs::read_to_string(root.0.join(COUNTS)).ok(), held);
            assert_eq!(hold(&root.0, NOW, true), Ok(()));
            assert_eq!(hold(&root.0, NOW, false), Ok(()));
        }
    }

    #[test]
    fn ci_never_writes_the_counts() {
        assert!(writes(true, true).is_err());
        assert_eq!(writes(true, false), Ok(true));
        assert_eq!(
            [writes(false, true), writes(false, false)],
            [Ok(false), Ok(false)]
        );
    }
}
