//! Holds the depth of the trees of the corpus, and the parser's work on it, under a bound. It needs the
//! fetched files, so the default tests skip it, and `just parser-limits` runs it.

use std::path::Path;
use std::sync::Arc;
use std::{env, fs, thread};

use ferrocup_java_parser::{NESTING_LIMIT, STACK_SIZE, parse};
use ferrocup_java_syntax::check;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

use crate::depth;

/// The most looks at a token that the parser may take for each token of a file. The file that takes the
/// most had 13.2 when this was set.
const LOOKS_PER_TOKEN: f64 = 20.0;

/// Reads every file, and gives the depth of the deepest tree and the most looks for each token of one.
fn read_all(corpus: &Path) -> (usize, f64) {
    let list = fs::read_to_string(corpus.join("files.txt")).unwrap();
    let (mut files, mut deepest, mut most_looks) = (0, 0, 0.0_f64);
    for path in list.lines() {
        let text = SourceText::from_bytes(fs::read(corpus.join(path)).unwrap()).unwrap();
        let text = Arc::new(text);
        let parsed = parse(&text, JavaVersion::NEWEST).unwrap();
        assert_eq!(check(&parsed.tree), Ok(()), "{path}");
        assert_eq!(parsed.tree.text().as_str(), text.as_str(), "{path}");
        files += 1;
        deepest = deepest.max(depth(&parsed));
        #[expect(clippy::cast_precision_loss, reason = "no file has 2^52 tokens")]
        let looks = parsed.looks as f64 / parsed.tree.tokens().count() as f64;
        most_looks = most_looks.max(looks);
    }
    println!(
        "{files} files, {deepest} levels at most, {most_looks:.1} looks for each token at most"
    );
    (deepest, most_looks)
}

#[test]
#[ignore = "needs the corpus"]
fn no_file_of_the_corpus_is_near_a_limit() {
    let corpus = env::var_os("FERROCUP_CORPUS").expect("`just parser-limits` sets it");
    let thread = thread::Builder::new().stack_size(STACK_SIZE);
    let read = thread.spawn(move || read_all(Path::new(&corpus))).unwrap();
    let (deepest, looks) = read.join().unwrap();
    assert!(deepest > 0);
    assert!(4 * deepest <= NESTING_LIMIT, "{deepest} levels");
    assert!(looks <= LOOKS_PER_TOKEN, "{looks} looks for each token");
}
