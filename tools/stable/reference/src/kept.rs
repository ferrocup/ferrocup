//! What the reference formatter gave for a text, kept from one comparison on the corpus to the next.
//!
//! An entry is one run on one text. Its name is a hash of everything that the result depends on, and it
//! holds that hash and one of itself. One that cannot be read, is damaged or is of another input is no
//! entry, and the formatter is run again. `docs/design/formatter.md` says what is kept, and why.

use std::fs;
use std::path::PathBuf;
use std::process;

use crate::jar::sha256;
use crate::run::Results;

/// A part of every hash. It is another number once an entry has another form, so that what an earlier
/// version kept is not used.
const FORM: &str = "1";

/// A part of every hash too: the code that reads what the formatter says, so that no result read by an
/// earlier version of it is used.
const READER: &str = include_str!("run.rs");

/// How many bytes a hash has, in hexadecimal digits.
const HASH: usize = 64;

/// The first line of what an entry holds of a result. A text follows only the last two.
const UNCHANGED: &str = "unchanged\n";
const CHANGED: &str = "changed\n";
const REFUSED: &str = "refused\n";

/// The folder of the entries of one formatter with one list of flags.
pub(crate) struct Kept {
    folder: PathBuf,
    /// Everything but the text and the number of the run that a result depends on.
    setup: Vec<String>,
    /// Whether no entry is read, so that the formatter is run on everything. The results are kept all the
    /// same.
    is_afresh: bool,
    /// How many results came from an entry, and how many from the formatter.
    pub(crate) taken: usize,
    pub(crate) new: usize,
}

impl Kept {
    pub(crate) fn new(
        folder: PathBuf,
        setup: Vec<String>,
        is_afresh: bool,
    ) -> Result<Self, String> {
        fs::create_dir_all(&folder)
            .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
        Ok(Self {
            folder,
            setup,
            is_afresh,
            taken: 0,
            new: 0,
        })
    }

    /// The result for each text, on which the formatter was run `runs` times before. `run` is given the
    /// texts without an entry, if there are any, and what it gives for them is kept. Nothing is kept of a
    /// run that failed.
    pub(crate) fn results(
        &mut self,
        runs: usize,
        texts: &[&str],
        run: impl FnOnce(&[&str]) -> Result<Results, String>,
    ) -> Result<Results, String> {
        let hashes: Vec<String> = texts.iter().map(|text| self.hash(runs, text)).collect();
        let mut results: Vec<_> = hashes
            .iter()
            .zip(texts)
            .map(|(hash, text)| self.get(hash, text))
            .collect();
        let missing: Vec<&str> = results
            .iter()
            .zip(texts)
            .filter(|(result, _)| result.is_none())
            .map(|(_, text)| *text)
            .collect();
        self.taken += texts.len() - missing.len();
        self.new += missing.len();
        if !missing.is_empty() {
            let given = run(&missing)?;
            if given.len() != missing.len() {
                return Err("a run gave another number of results than of texts".to_owned());
            }
            let places = results.iter_mut().zip(hashes.iter().zip(texts));
            let places = places.filter(|(result, _)| result.is_none());
            for ((place, (hash, text)), result) in places.zip(given) {
                self.keep(hash, text, &result)?;
                *place = Some(result);
            }
        }
        Ok(results.into_iter().flatten().collect())
    }

    /// The hash of what a result depends on. Each part has its length before it, so that no two lists of
    /// parts are the same bytes.
    fn hash(&self, runs: usize, text: &str) -> String {
        let runs = runs.to_string();
        let mut bytes = Vec::new();
        let setup = self.setup.iter().map(String::as_str);
        for part in [FORM, READER].into_iter().chain(setup).chain([&runs, text]) {
            bytes.extend(part.len().to_string().into_bytes());
            bytes.push(b' ');
            bytes.extend(part.as_bytes());
        }
        sha256(&bytes)
    }

    fn get(&self, hash: &str, text: &str) -> Option<Result<String, String>> {
        if self.is_afresh {
            return None;
        }
        read(&fs::read(self.folder.join(hash)).ok()?, hash, text)
    }

    /// Writes an entry. It has its name once it is whole, so a run that is stopped leaves no half of one.
    fn keep(&self, hash: &str, text: &str, result: &Result<String, String>) -> Result<(), String> {
        let path = self.folder.join(hash);
        let unfinished = path.with_extension(process::id().to_string());
        fs::write(&unfinished, written(hash, text, result))
            .and_then(|()| fs::rename(&unfinished, &path))
            .map_err(|error| format!("cannot write {}: {error}", path.display()))
    }
}

/// An entry: the hash of the input, the result, and a hash of both that shows damage.
fn written(hash: &str, text: &str, result: &Result<String, String>) -> String {
    let (kind, rest) = match result {
        Ok(after) if after == text => (UNCHANGED, ""),
        Ok(after) => (CHANGED, after.as_str()),
        Err(error) => (REFUSED, error.as_str()),
    };
    let entry = format!("{hash}{kind}{rest}");
    let end = sha256(entry.as_bytes());
    entry + &end
}

/// The result of an entry, or `None` for one that is damaged or of another input.
fn read(entry: &[u8], hash: &str, text: &str) -> Option<Result<String, String>> {
    let (entry, end) = entry.split_last_chunk::<HASH>()?;
    if sha256(entry).as_bytes() != end {
        return None;
    }
    let result = str::from_utf8(entry).ok()?.strip_prefix(hash)?;
    if result == UNCHANGED {
        return Some(Ok(text.to_owned()));
    }
    if let Some(after) = result.strip_prefix(CHANGED) {
        return Some(Ok(after.to_owned()));
    }
    let error = result.strip_prefix(REFUSED)?;
    Some(Err(error.to_owned()))
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;
    use crate::run::{Outcome, outcomes};

    const CRASH: &str = "error: the formatter crashed: java.util.NoSuchElementException";

    /// An empty folder that is removed when this is dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = env::temp_dir().join(format!("ferrocup-kept-{}-{name}", process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn kept(&self, is_afresh: bool) -> Kept {
            self.of(&["jar", "jdk", "--flag"], is_afresh)
        }

        fn of(&self, setup: &[&str], is_afresh: bool) -> Kept {
            let setup = setup.iter().map(|&part| part.to_owned()).collect();
            Kept::new(self.0.clone(), setup, is_afresh).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Takes one `x` from the end of each text, and refuses `no` and `!`.
    fn shorten(texts: &[&str]) -> Results {
        let one = |text: &&str| match *text {
            "no" => Err("1:1: error: no\u{e9}".to_owned()),
            "!" => Err(CRASH.to_owned()),
            text => Ok(text.strip_suffix('x').unwrap_or(text).to_owned()),
        };
        texts.iter().map(one).collect()
    }

    fn not_run(texts: &[&str]) -> Result<Results, String> {
        panic!("the formatter was run on {texts:?}")
    }

    #[test]
    fn outcomes_from_entries_are_those_of_the_formatter() {
        for (name, inputs) in [
            ("settled", &["a", "bxxx", "no", "", "cx", "!", "a"][..]),
            ("refused-later", &["a", "nox"]),
            ("crashed-later", &["!x"]),
            ("never-settled", &["bxxxxxx", "a"]),
        ] {
            let folder = Folder::new(name);
            let plain = outcomes(inputs, |_, texts| Ok(shorten(texts)));
            let mut cold = folder.kept(false);
            let first = outcomes(inputs, |runs, texts| {
                cold.results(runs, texts, |texts| Ok(shorten(texts)))
            });
            let mut warm = folder.kept(false);
            let second = outcomes(inputs, |runs, texts| warm.results(runs, texts, not_run));
            assert_eq!(first, plain, "{name}");
            assert_eq!(second, plain, "{name}");
            assert_eq!((cold.taken, warm.new), (0, 0), "{name}");
            assert_eq!(cold.new, warm.taken, "{name}");
        }
        // The first list has each kind of outcome.
        let settled = outcomes(&["bxxx", "no", "!"], |_, texts| Ok(shorten(texts))).unwrap();
        assert!(matches!(settled[0], Outcome::Formatted { runs: 3, .. }));
        assert!(matches!(settled[1], Outcome::Refused(_)));
        assert_eq!(settled[2], Outcome::Refused(CRASH.to_owned()));
    }

    #[test]
    fn the_formatter_is_run_only_on_texts_without_an_entry() {
        let folder = Folder::new("missing");
        let mut kept = folder.kept(false);
        let run = |texts: &[&str]| Ok(shorten(texts));
        kept.results(0, &["ax", "no"], run).unwrap();
        let mut given = Vec::new();
        let texts = ["b", "no", "cx", "ax", "d"];
        let results = kept.results(0, &texts, |texts| {
            given = texts.iter().map(|&text| text.to_owned()).collect();
            Ok(shorten(texts))
        });
        assert_eq!(results.unwrap(), shorten(&texts));
        assert_eq!(given, ["b", "cx", "d"]);
        assert_eq!((kept.taken, kept.new), (2, 5));
    }

    #[test]
    fn an_entry_is_of_one_text_one_run_and_one_setup() {
        let folder = Folder::new("another");
        let setup = ["jar", "jdk", "--flag"];
        folder
            .of(&setup, false)
            .results(1, &["a"], |_| Ok(vec![Ok("first".to_owned())]))
            .unwrap();
        let is_new = |setup: &[&str], runs, text| {
            let kept = folder.of(setup, false);
            kept.get(&kept.hash(runs, text), text).is_none()
        };
        assert!(!is_new(&setup, 1, "a"));
        assert!(is_new(&setup, 1, "b"));
        // The same text gets another entry for each number of runs before.
        assert!(is_new(&setup, 0, "a"));
        assert!(is_new(&setup, 2, "a"));
        for other in [
            &["jar 2", "jdk", "--flag"][..],
            &["jar", "jdk 2", "--flag"],
            &["jar", "jdk", "--flag=2"],
            &["jar", "jdk"],
            &["jar", "jdk", "--flag", ""],
            &["jarjdk", "", "--flag"],
        ] {
            assert!(is_new(other, 1, "a"), "{other:?}");
        }
    }

    #[test]
    fn an_entry_that_is_damaged_or_of_another_input_is_not_used() {
        let folder = Folder::new("damaged");
        let mut kept = folder.kept(false);
        let texts = ["a", "bx", "no"];
        kept.results(0, &texts, |texts| Ok(shorten(texts))).unwrap();
        for (text, result) in texts.iter().zip(shorten(&texts)) {
            let hash = kept.hash(0, text);
            let path = folder.0.join(&hash);
            let whole = fs::read(&path).unwrap();
            assert_eq!(kept.get(&hash, text), Some(result.clone()));
            for at in 0..whole.len() {
                fs::write(&path, &whole[..at]).unwrap();
                assert_eq!(kept.get(&hash, text), None, "the first {at} bytes");
                let mut damaged = whole.clone();
                damaged[at] ^= 1;
                fs::write(&path, damaged).unwrap();
                assert_eq!(kept.get(&hash, text), None, "byte {at}");
            }
            fs::write(&path, [whole.as_slice(), b"\n"].concat()).unwrap();
            assert_eq!(kept.get(&hash, text), None);
            // The formatter gives it again, and the entry is whole again.
            let again = kept.results(0, &[text], |texts| Ok(shorten(texts)));
            assert_eq!(again.unwrap(), [result]);
            assert_eq!(fs::read(&path).unwrap(), whole);
        }
        let [one, other] = ["a", "bx"].map(|text| kept.hash(0, text));
        fs::copy(folder.0.join(one), folder.0.join(&other)).unwrap();
        assert_eq!(kept.get(&other, "bx"), None);
    }

    #[test]
    fn nothing_is_kept_of_a_run_that_failed() {
        let folder = Folder::new("failed");
        let mut kept = folder.kept(false);
        let failed = kept.results(0, &["a", "b"], |_| Err("out of memory".to_owned()));
        assert_eq!(failed, Err("out of memory".to_owned()));
        kept.results(0, &["a", "b"], |_| Ok(vec![Ok("a".to_owned())]))
            .unwrap_err();
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    #[test]
    fn afresh_uses_no_entry_and_writes_each_again() {
        let folder = Folder::new("afresh");
        let old = |_: &[&str]| Ok(vec![Ok("old".to_owned())]);
        let new = |_: &[&str]| Ok(vec![Ok("new".to_owned())]);
        folder.kept(false).results(0, &["a"], old).unwrap();
        let results = folder.kept(true).results(0, &["a"], new).unwrap();
        assert_eq!(results, [Ok("new".to_owned())]);
        let results = folder.kept(false).results(0, &["a"], not_run).unwrap();
        assert_eq!(results, [Ok("new".to_owned())]);
    }
}
