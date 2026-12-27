//! The program that runs the benchmarks. The recipes of the `justfile` start it.
#![expect(
    clippy::disallowed_methods,
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "a tool that writes a file and prints what it measured"
)]

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs, thread};

use ferrocup_java_parser::STACK_SIZE;
use ferrocup_tool_bench::compare::compare;
use ferrocup_tool_bench::corpus::projects;
use ferrocup_tool_bench::harness::{Benchmark, Plan, check_build, measure};
use ferrocup_tool_bench::record::{Header, Results, TABLE_HEAD};
use ferrocup_tool_bench::shapes::Size;
use ferrocup_tool_bench::stages::benchmarks;
use ferrocup_tool_bench::{ferr_fmt, ferr_lsp};

const USAGE: &str = "\
usage: ferrocup_tool_bench list [--corpus <folder>]
       ferrocup_tool_bench run --commit <hash> --tree <clean|dirty> --rustc <version>
           --target <triple> --machine <label> [--output <file>]
           [--corpus <folder> [--require-corpus]] [--ferr <program>]
           [<part of a name>]
       ferrocup_tool_bench compare --earlier <file>... --later <file>...";

/// What went wrong: the words were not understood, or the work failed.
enum Failure {
    Usage(String),
    Work(String),
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["list"] => list(None),
        ["list", "--corpus", folder] => list(Some(folder)),
        ["run", arguments @ ..] => read_options(arguments)
            .map_err(Failure::Usage)
            .and_then(|options| on_a_large_stack(|| run(options)).map_err(Failure::Work)),
        ["compare", "--earlier", files @ ..] => sides(files)
            .ok_or_else(|| Failure::Usage("`compare` needs files on both sides".into()))
            .and_then(|(earlier, later)| print_comparison(earlier, later).map_err(Failure::Work)),
        _ => Err(Failure::Usage("name one thing to do".into())),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Work(message)) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
        Err(Failure::Usage(message)) => {
            eprintln!("error: {message}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn list(corpus: Option<&str>) -> Result<(), Failure> {
    for benchmark in all(corpus, false, Some("ferr")).map_err(Failure::Work)? {
        println!("{}", benchmark.name);
    }
    Ok(())
}

/// Every benchmark. Those on the corpus are left out where it was not fetched, which a line says, or
/// which is an error where it is required. So are those of `ferr` where no program is named.
fn all(
    corpus: Option<&str>,
    is_required: bool,
    ferr: Option<&str>,
) -> Result<Vec<Benchmark>, String> {
    let corpus = match corpus {
        Some(folder) => projects(Path::new(folder))?,
        None => None,
    };
    if corpus.is_none() {
        let message = "the corpus is not there, and `just corpus` fetches it";
        if is_required {
            return Err(message.into());
        }
        eprintln!("The benchmarks on the corpus are left out: {message}");
    }
    let sizes = [Size::Small, Size::Large];
    let corpus = corpus.unwrap_or_default();
    let mut all = benchmarks(&sizes, &corpus);
    match ferr {
        Some(ferr) => {
            all.extend(ferr_fmt::benchmarks(Path::new(ferr), &corpus));
            all.push(ferr_lsp::benchmark(Path::new(ferr)));
        }
        None => eprintln!("The benchmarks of `ferr` are left out: `--ferr` names no program"),
    }
    Ok(all)
}

/// The files before `--later` and those after it, when there are some of each.
fn sides<'a, 'b>(files: &'b [&'a str]) -> Option<(&'b [&'a str], &'b [&'a str])> {
    let middle = files.iter().position(|file| *file == "--later")?;
    let (earlier, later) = files.split_at_checked(middle)?;
    let (_, later) = later.split_first()?;
    let is_file = |file: &&str| !file.starts_with('-');
    let are_files = |files: &[&str]| !files.is_empty() && files.iter().all(is_file);
    (are_files(earlier) && are_files(later)).then_some((earlier, later))
}

fn print_comparison(earlier: &[&str], later: &[&str]) -> Result<(), String> {
    let read = |files: &[&str]| -> Result<Vec<Results>, String> {
        let results = files.iter().map(|file| {
            let text =
                fs::read_to_string(file).map_err(|error| format!("cannot read {file}: {error}"))?;
            Results::read(&text).map_err(|error| format!("{file}: {error}"))
        });
        results.collect()
    };
    let comparison = compare(&read(earlier)?, &read(later)?)?;
    print!("{}", comparison.text);
    if comparison.compared == 0 {
        return Err("no benchmark is in both builds with the same input".into());
    }
    Ok(())
}

/// What `run` was asked for.
struct Options<'a> {
    header: Header,
    output: Option<&'a str>,
    corpus: Option<&'a str>,
    requires_corpus: bool,
    ferr: Option<&'a str>,
    filter: &'a str,
}

fn read_options<'a>(arguments: &[&'a str]) -> Result<Options<'a>, String> {
    const REQUIRED: [&str; 5] = ["--commit", "--tree", "--rustc", "--target", "--machine"];
    let mut values = [None; REQUIRED.len()];
    let mut output = None;
    let mut corpus = None;
    let mut requires_corpus = false;
    let mut ferr = None;
    let mut filter = None;
    let mut arguments = arguments.iter().copied();
    while let Some(argument) = arguments.next() {
        if argument == "--require-corpus" {
            requires_corpus = true;
            continue;
        }
        let required = REQUIRED.iter().zip(&mut values);
        let mut required =
            required.filter_map(|(name, place)| (*name == argument).then_some(place));
        let (place, value) = if let Some(place) = required.next() {
            (place, arguments.next())
        } else if argument == "--output" {
            (&mut output, arguments.next())
        } else if argument == "--corpus" {
            (&mut corpus, arguments.next())
        } else if argument == "--ferr" {
            (&mut ferr, arguments.next())
        } else if argument.starts_with('-') {
            return Err(format!("`{argument}` is no option of `run`"));
        } else {
            (&mut filter, Some(argument))
        };
        // Each value is a line of the result file, or a part of one.
        let value = value
            .filter(|value| !value.trim().is_empty() && !value.contains(['\n', '\r']))
            .ok_or_else(|| format!("`{argument}` needs a value on one line"))?;
        if place.replace(value).is_some() {
            return Err(format!("`{argument}` is one too many"));
        }
    }
    let [
        Some(commit),
        Some(tree),
        Some(rustc),
        Some(target),
        Some(machine),
    ] = values
    else {
        return Err(format!("`run` needs each of {}", REQUIRED.join(", ")));
    };
    let is_clean = match tree {
        "clean" => true,
        "dirty" => false,
        _ => return Err(format!("`{tree}` is neither clean nor dirty")),
    };
    Ok(Options {
        header: Header {
            commit: commit.into(),
            is_clean,
            rustc: rustc.into(),
            target: target.into(),
            machine: machine.into(),
        },
        output,
        corpus,
        requires_corpus,
        ferr,
        filter: filter.unwrap_or_default(),
    })
}

/// Runs on one thread with the stack that the parser needs, which is started before any clock.
fn on_a_large_stack(run: impl FnOnce() -> Result<(), String> + Send) -> Result<(), String> {
    thread::scope(|scope| {
        let thread = thread::Builder::new().stack_size(STACK_SIZE);
        let thread = thread
            .spawn_scoped(scope, run)
            .map_err(|error| format!("cannot start a thread: {error}"))?;
        thread
            .join()
            .unwrap_or_else(|_| Err("a benchmark stopped with a panic".into()))
    })
}

fn run(options: Options<'_>) -> Result<(), String> {
    check_build(cfg!(debug_assertions))?;
    let mut benchmarks = all(options.corpus, options.requires_corpus, options.ferr)?;
    benchmarks.retain(|benchmark| benchmark.name.contains(options.filter));
    if benchmarks.is_empty() {
        return Err(format!("no benchmark has `{}` in its name", options.filter));
    }
    let start = Instant::now();
    let mut records = Vec::new();
    println!("{TABLE_HEAD}");
    for benchmark in &benchmarks {
        let record = measure(benchmark, Plan::DEFAULT, || start.elapsed())?;
        println!("{}", record.table_line());
        records.push(record);
    }
    if let Some(output) = options.output {
        let results = Results {
            header: options.header,
            records,
        };
        fs::write(output, results.write())
            .map_err(|error| format!("cannot write {output}: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 10] = [
        "--commit",
        "0123",
        "--tree",
        "clean",
        "--rustc",
        "1.2.3 (0123456)",
        "--target",
        "aarch64-apple-darwin",
        "--machine",
        "a laptop",
    ];

    #[test]
    fn the_options_of_a_run_are_read() {
        let options = read_options(&ALL).ok().unwrap();
        assert!(options.header.is_clean);
        assert_eq!(options.header.machine, "a laptop");
        assert_eq!((options.output, options.filter), (None, ""));

        let mut more = ALL.to_vec();
        assert_eq!((options.corpus, options.requires_corpus), (None, false));
        more.extend(["--output", "result.txt", "stage/"]);
        more.extend(["--require-corpus", "--corpus", "a folder"]);
        assert_eq!(options.ferr, None);
        more.extend(["--ferr", "target/release/ferr"]);
        let options = read_options(&more).ok().unwrap();
        assert_eq!(options.output, Some("result.txt"));
        assert_eq!(options.filter, "stage/");
        assert_eq!(options.corpus, Some("a folder"));
        assert!(options.requires_corpus);
        assert_eq!(options.ferr, Some("target/release/ferr"));
    }

    #[test]
    fn a_comparison_needs_files_on_both_sides() {
        let (earlier, later) = (&["a", "b"][..], &["c"][..]);
        assert_eq!(sides(&["a", "b", "--later", "c"]), Some((earlier, later)));
        for files in [
            &[][..],
            &["a"],
            &["--later", "c"],
            &["a", "--later"],
            &["a", "--later", "c", "--later", "d"],
            &["--earlier", "a", "--later", "c"],
        ] {
            assert_eq!(sides(files), None, "{files:?}");
        }
    }

    #[test]
    fn a_run_with_a_mistake_in_its_options_is_refused() {
        let refused = |arguments: &[&str]| {
            assert!(read_options(arguments).is_err(), "{arguments:?}");
        };
        for option in 0..ALL.len() / 2 {
            let mut fewer = ALL.to_vec();
            fewer.drain(option * 2..option * 2 + 2);
            refused(&fewer);
        }
        for more in [
            &["--output"][..],
            &["--output", ""],
            &["--machine", "another"],
            &["--quick"],
            &["one", "two"],
            &["two\nlines"],
        ] {
            refused(&[&ALL, more].concat());
        }
        let mut wrong = ALL;
        wrong[3] = "unknown";
        refused(&wrong);
    }
}
