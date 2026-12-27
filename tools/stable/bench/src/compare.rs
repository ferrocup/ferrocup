//! Compares the results of two builds that were run in turn. `docs/design/benchmarks.md`, "How two
//! commits are compared", has the rules.

use std::collections::HashSet;

use crate::record::{Record, Results, shown_time};
use crate::statistics::{Tenths, median};

/// How many runs a side needs before a verdict is given.
const RUNS_FOR_A_VERDICT: usize = 5;

/// What a comparison comes to.
#[derive(Debug)]
pub struct Comparison {
    /// What a person reads. The table in it is Markdown.
    pub text: String,
    /// How many benchmarks could be compared.
    pub compared: usize,
}

/// Compares the result files of an earlier build with those of a later one.
///
/// # Errors
///
/// Says why the files cannot be compared: they are from two machines, two compilers or two targets, or
/// those of one side are not runs of one program.
pub fn compare(earlier: &[Results], later: &[Results]) -> Result<Comparison, String> {
    check_side("earlier", earlier)?;
    check_side("later", later)?;
    let (Some(first), Some(second)) = (earlier.first(), later.first()) else {
        return Err("each side needs a result file".into());
    };
    for other in earlier.iter().chain(later) {
        let (one, other) = (&first.header, &other.header);
        for (what, one, other) in [
            ("machine", &one.machine, &other.machine),
            ("compiler", &one.rustc, &other.rustc),
            ("target", &one.target, &other.target),
        ] {
            if one != other {
                return Err(format!(
                    "the results are not from one {what}: `{one}` and `{other}`"
                ));
            }
        }
    }

    let mut lines = vec![
        side_line("Earlier", earlier.len(), first),
        String::new(),
        side_line("Later", later.len(), second),
        String::new(),
        "| Benchmark | Earlier | Later | Ratio | Verdict | Counts that differ |".into(),
        "| --- | ---: | ---: | ---: | --- | --- |".into(),
    ];
    let mut compared = 0;
    for record in &second.records {
        let name = &record.name;
        let old = runs_of(earlier, name);
        let new = runs_of(later, name);
        lines.push(match old.first() {
            None => format!("| {name} | none | {} | none | new | |", shown_side(&new)),
            Some(old) if old.input != record.input => {
                format!("| {name} | none | none | none | not compared: its inputs differ | |")
            }
            Some(_) => {
                compared += 1;
                line(name, &old, &new)
            }
        });
    }
    for record in &first.records {
        if runs_of(later, &record.name).is_empty() {
            let old = shown_side(&runs_of(earlier, &record.name));
            lines.push(format!(
                "| {} | {old} | none | none | gone | |",
                record.name
            ));
        }
    }
    lines.push(String::new());
    Ok(Comparison {
        text: lines.join("\n"),
        compared,
    })
}

/// Refuses files that are not runs of one program on the same inputs.
fn check_side(side: &str, files: &[Results]) -> Result<(), String> {
    let Some(first) = files.first() else {
        return Err(format!("the {side} side has no result file"));
    };
    let mut names = HashSet::new();
    if let Some(twice) = first.records.iter().find(|r| !names.insert(&r.name)) {
        return Err(format!("{} is in one file twice", twice.name));
    }
    for file in files {
        let (one, other) = (&first.header, &file.header);
        if (&one.commit, one.is_clean) != (&other.commit, other.is_clean) {
            return Err(format!("the {side} side has results of two builds"));
        }
        let inputs = |file: &Results| -> Vec<_> {
            let records = file.records.iter();
            records.map(|r| (r.name.clone(), r.input)).collect()
        };
        if inputs(first) != inputs(file) {
            return Err(format!(
                "the files of the {side} side do not have the same benchmarks and inputs"
            ));
        }
    }
    Ok(())
}

fn side_line(side: &str, runs: usize, results: &Results) -> String {
    let header = &results.header;
    let changed = if header.is_clean {
        ""
    } else {
        ", with changed files"
    };
    format!("{side}: {}{changed}, {runs} runs", header.commit)
}

/// The records of a benchmark, one from each file that has it.
fn runs_of<'a>(files: &'a [Results], name: &str) -> Vec<&'a Record> {
    let records = files.iter().flat_map(|file| &file.records);
    records.filter(|record| record.name == name).collect()
}

/// The medians of the runs, from the lowest to the highest.
fn medians(runs: &[&Record]) -> Vec<Tenths> {
    let mut medians: Vec<_> = runs.iter().map(|run| run.times.median).collect();
    medians.sort_unstable();
    medians
}

/// The middle one of the runs, with the lowest and the highest.
fn shown_side(runs: &[&Record]) -> String {
    let medians = medians(runs);
    match (median(&medians), medians.first(), medians.last()) {
        (Some(middle), Some(lowest), Some(highest)) => format!(
            "{} ({} to {})",
            shown_time(middle),
            shown_time(*lowest),
            shown_time(*highest)
        ),
        _ => "none".into(),
    }
}

/// The line of a benchmark that both builds have, on the same input.
fn line(name: &str, old: &[&Record], new: &[&Record]) -> String {
    let (earlier, later) = (medians(old), medians(new));
    format!(
        "| {name} | {} | {} | {} | {} | {} |",
        shown_side(old),
        shown_side(new),
        shown_ratio(median(&earlier), median(&later)),
        verdict(&earlier, &later),
        shown_counts(old, new)
    )
}

/// What the sorted medians of two builds say. There is a difference only when no run of one is among
/// those of the other.
fn verdict(earlier: &[Tenths], later: &[Tenths]) -> &'static str {
    if earlier.len().min(later.len()) < RUNS_FOR_A_VERDICT {
        "too few runs"
    } else if earlier.last() < later.first() {
        "slower"
    } else if later.last() < earlier.first() {
        "faster"
    } else {
        "no difference seen"
    }
}

/// How many times the earlier time the later one is, to a thousandth.
fn shown_ratio(earlier: Option<Tenths>, later: Option<Tenths>) -> String {
    match (earlier, later) {
        (Some(Tenths(earlier @ 1..)), Some(Tenths(later))) => {
            let earlier = u128::from(earlier);
            let thousandths = (u128::from(later) * 1_000 + earlier / 2) / earlier;
            format!("{}.{:03}", thousandths / 1_000, thousandths % 1_000)
        }
        _ => "none".into(),
    }
}

/// The counts that are not the same in every run of both builds.
fn shown_counts(old: &[&Record], new: &[&Record]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for (name, _) in old.iter().chain(new).flat_map(|run| &run.counts) {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    let differing = names.into_iter().filter_map(|name| {
        let (old, new) = (shown_count(old, name), shown_count(new, name));
        (old != new).then(|| format!("{name}: {old} before, {new} now"))
    });
    differing.collect::<Vec<_>>().join("; ")
}

/// A count of the runs of one build: one number, or the lowest and the highest when they differ.
fn shown_count(runs: &[&Record], name: &str) -> String {
    let counts = runs.iter().flat_map(|run| &run.counts);
    let counts = counts.filter(|(other, _)| other == name);
    let counts: Vec<u64> = counts.map(|(_, count)| *count).collect();
    match (counts.iter().min(), counts.iter().max()) {
        (Some(lowest), Some(highest)) if lowest == highest => lowest.to_string(),
        (Some(lowest), Some(highest)) => format!("{lowest} to {highest}"),
        _ => "none".into(),
    }
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;
    use crate::record::{Fingerprint, Header};
    use crate::statistics::Times;

    /// A benchmark in a file: its name, its input, its median and its count of tokens.
    type Row = (&'static str, &'static str, u64, u64);

    fn file(commit: &str, rows: &[Row]) -> Results {
        let record = |(name, input, median, tokens): &Row| Record {
            name: (*name).into(),
            input: Fingerprint::of([*input]),
            times: Times {
                samples: 30,
                median: Tenths(*median),
                lowest: Tenths(1),
                first_quartile: Tenths(1),
                third_quartile: Tenths(1),
            },
            counts: vec![("tokens".into(), *tokens)],
        };
        Results {
            header: Header {
                commit: commit.into(),
                is_clean: true,
                rustc: "1.2.3".into(),
                target: "a-target".into(),
                machine: "a laptop".into(),
            },
            records: rows.iter().map(record).collect(),
        }
    }

    /// A run for each of these medians of one benchmark.
    fn side(commit: &str, medians: &[u64]) -> Vec<Results> {
        let runs = medians.iter();
        runs.map(|median| file(commit, &[("stage/input", "a", *median, 1)]))
            .collect()
    }

    fn verdict_of(earlier: &[u64], later: &[u64]) -> String {
        let comparison = compare(&side("one", earlier), &side("two", later)).unwrap();
        assert_eq!(comparison.compared, 1);
        let line = comparison.text.lines().last().unwrap();
        line.split(" | ").nth(4).unwrap().to_owned()
    }

    #[test]
    fn there_is_a_difference_only_where_no_run_of_one_build_is_among_the_others() {
        let equal = [100, 101, 102, 103, 104];
        assert_eq!(verdict_of(&equal, &equal), "no difference seen");
        // In any order, and by however little.
        assert_eq!(verdict_of(&equal, &[109, 107, 105, 106, 108]), "slower");
        assert_eq!(verdict_of(&[109, 107, 105, 106, 108], &equal), "faster");
        // One run that touches the other side is enough to say nothing.
        assert_eq!(
            verdict_of(&equal, &[104, 107, 105, 106, 108]),
            "no difference seen"
        );
        assert_eq!(
            verdict_of(&equal, &[96, 97, 98, 99, 100]),
            "no difference seen"
        );
        // Both sides need five.
        assert_eq!(verdict_of(&equal, &[105, 106, 107, 108]), "too few runs");
        assert_eq!(verdict_of(&equal[1..], &[105; 5]), "too few runs");
    }

    #[test]
    fn the_table_has_the_middle_run_the_range_the_ratio_and_the_counts_that_differ() {
        let earlier = [10_000, 30_000, 20_000, 50_000, 40_000].map(|time| {
            let rows = [
                ("stage/same", "a", time, 7),
                ("stage/other", "b", time, 7),
                ("stage/gone", "c", time, 7),
            ];
            file("one", &rows)
        });
        let later = [63_000, 61_000, 60_000, 90_000, 60_000].map(|time| {
            let rows = [
                ("stage/new", "d", time, 7),
                ("stage/same", "a", time, time / 10_000),
                ("stage/other", "changed", time, 7),
            ];
            file("two", &rows)
        });
        let comparison = compare(&earlier, &later).unwrap();
        assert_eq!(comparison.compared, 1);
        expect![[r"
            Earlier: one, 5 runs

            Later: two, 5 runs

            | Benchmark | Earlier | Later | Ratio | Verdict | Counts that differ |
            | --- | ---: | ---: | ---: | --- | --- |
            | stage/new | none | 6.100 µs (6.000 µs to 9.000 µs) | none | new | |
            | stage/same | 3.000 µs (1.000 µs to 5.000 µs) | 6.100 µs (6.000 µs to 9.000 µs) | 2.033 | slower | tokens: 7 before, 6 to 9 now |
            | stage/other | none | none | none | not compared: its inputs differ | |
            | stage/gone | 3.000 µs (1.000 µs to 5.000 µs) | none | none | gone | |
        "]].assert_eq(&comparison.text);
    }

    #[test]
    fn a_time_of_nothing_has_no_ratio() {
        assert_eq!(shown_ratio(Some(Tenths(0)), Some(Tenths(5))), "none");
        assert_eq!(shown_ratio(Some(Tenths(3)), Some(Tenths(2))), "0.667");
        assert_eq!(shown_ratio(Some(Tenths(1)), Some(Tenths(12))), "12.000");
    }

    #[test]
    fn files_that_cannot_be_compared_are_refused_and_the_reason_is_named() {
        let refused = |earlier: &[Results], later: &[Results], message: &str| {
            assert_eq!(compare(earlier, later).unwrap_err(), message);
        };
        let (one, two) = (side("one", &[1; 5]), side("two", &[1; 5]));
        refused(&[], &two, "the earlier side has no result file");
        refused(&one, &[], "the later side has no result file");

        // Whichever file it is in, on either side.
        for index in [0, 4] {
            let changed = |change: fn(&mut Header)| {
                let mut files = two.clone();
                change(&mut files[index].header);
                files
            };
            let machine = changed(|header| header.machine = "another".into());
            let message = "the results are not from one machine: `a laptop` and `another`";
            refused(&one, &machine, message);
            let rustc = changed(|header| header.rustc = "1.2.4".into());
            let message = "the results are not from one compiler: `1.2.3` and `1.2.4`";
            refused(&one, &rustc, message);
            let target = changed(|header| header.target = "another".into());
            let message = "the results are not from one target: `a-target` and `another`";
            refused(&one, &target, message);
            let dirty = changed(|header| header.is_clean = false);
            refused(&one, &dirty, "the later side has results of two builds");
        }

        let mut mixed = one.clone();
        mixed[3].header.commit = "two".into();
        refused(&mixed, &two, "the earlier side has results of two builds");
        let mut fewer = one.clone();
        fewer[3].records.clear();
        let message = "the files of the earlier side do not have the same benchmarks and inputs";
        refused(&fewer, &two, message);
        let mut other = one.clone();
        other[3].records[0].input = Fingerprint::of(["b"]);
        refused(&other, &two, message);
        let mut twice = one.clone();
        let again = twice[0].records[0].clone();
        twice[0].records.push(again);
        refused(&twice, &two, "stage/input is in one file twice");
    }

    #[test]
    fn a_build_compares_with_itself() {
        let one = side("one", &[1, 2, 3, 4, 5]);
        assert_eq!(compare(&one, &one).unwrap().compared, 1);
    }

    #[test]
    fn nothing_is_compared_where_no_benchmark_is_on_both_sides() {
        let one = [file("one", &[("stage/one", "a", 1, 1)])];
        let two = [file("two", &[("stage/two", "a", 1, 1)])];
        assert_eq!(compare(&one, &two).unwrap().compared, 0);
    }
}
