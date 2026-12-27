//! The file a result is written to, the fingerprint of an input, and the table that a person reads.
//!
//! A result file is plain text with one record on a line. `docs/design/benchmarks.md`, "How a result
//! is recorded", has the format.

use std::fmt::Write as _;

use crate::statistics::{Tenths, Times};

/// The first line of a result file. The number is the version of the format.
const FIRST_LINE: &str = "ferrocup-bench 1";

/// What was measured, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The full hash of the commit that was built.
    pub commit: String,
    /// Whether the files were those of the commit, and no other.
    pub is_clean: bool,
    /// The compiler, as it names itself.
    pub rustc: String,
    /// What the program was built for.
    pub target: String,
    /// A person's name for the machine, or the CI job.
    pub machine: String,
}

/// What an input was, in numbers. Two results compare only when theirs are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    /// How many files it has.
    pub files: u64,
    /// How many bytes they have together.
    pub bytes: u64,
    /// The FNV-1a hash of the length and the bytes of each file, in order. A length is eight bytes,
    /// the lowest first.
    pub hash: u64,
}

impl Fingerprint {
    /// The fingerprint of these files.
    pub fn of<'a>(files: impl IntoIterator<Item = &'a str>) -> Self {
        let mut print = Self {
            files: 0,
            bytes: 0,
            hash: HASH_OF_NOTHING,
        };
        for file in files {
            let length = file.len() as u64;
            print.files += 1;
            print.bytes += length;
            print.hash = hash(print.hash, &length.to_le_bytes());
            print.hash = hash(print.hash, file.as_bytes());
        }
        print
    }
}

/// Where the FNV-1a hash of 64 bits starts.
const HASH_OF_NOTHING: u64 = 0xcbf2_9ce4_8422_2325;

/// Goes on with an FNV-1a hash.
fn hash(start: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(start, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The count of the bytes that a benchmark reads, where they are not all the bytes of its input.
pub const COMMENT_BYTES: &str = "comment-bytes";

/// The result of one benchmark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The name of the benchmark.
    pub name: String,
    /// The fingerprint of its input.
    pub input: Fingerprint,
    /// How long an iteration took.
    pub times: Times,
    /// What was counted, by name.
    pub counts: Vec<(String, u64)>,
}

/// What a result file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Results {
    /// What was measured, and where.
    pub header: Header,
    /// A record for each benchmark that ran.
    pub records: Vec<Record>,
}

impl Results {
    /// The text of the result file.
    pub fn write(&self) -> String {
        let header = &self.header;
        let state = if header.is_clean { "clean" } else { "dirty" };
        let mut lines = vec![
            FIRST_LINE.to_owned(),
            format!("commit {} {state}", header.commit),
            format!("rustc {}", header.rustc),
            format!("target {}", header.target),
            format!("machine {}", header.machine),
        ];
        for record in &self.records {
            let Fingerprint { files, bytes, hash } = record.input;
            let times = record.times;
            lines.push(format!("B {}", record.name));
            lines.push(format!("I {files} {bytes} {hash:016x}"));
            lines.push(format!(
                "T {} {} {} {} {}",
                times.samples,
                times.median,
                times.lowest,
                times.first_quartile,
                times.third_quartile
            ));
            let counts = record.counts.iter();
            lines.extend(counts.map(|(name, count)| format!("C {name} {count}")));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    /// Reads the text of a result file.
    ///
    /// # Errors
    ///
    /// Says which line is not one of this version of the format, or what is missing.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().zip(1_usize..);
        match lines.next() {
            Some((FIRST_LINE, _)) => {}
            Some((line, _)) if line.starts_with("ferrocup-bench ") => {
                return Err(format!(
                    "the file is `{line}`, and this program reads `{FIRST_LINE}`"
                ));
            }
            _ => return Err("the file is no result of the benchmarks".into()),
        }
        let mut header = |key: &str| {
            let line = lines.next().map(|(line, _)| line);
            line.and_then(|line| line.strip_prefix(key)?.strip_prefix(' '))
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| format!("the file has no `{key}` in its place"))
        };
        let commit = header("commit")?;
        let (commit, state) = commit.split_once(' ').unwrap_or((commit, ""));
        let is_clean = match state {
            "clean" => true,
            "dirty" => false,
            _ => return Err("the commit is neither clean nor dirty".into()),
        };
        let header = Header {
            commit: commit.into(),
            is_clean,
            rustc: header("rustc")?.into(),
            target: header("target")?.into(),
            machine: header("machine")?.into(),
        };

        let mut records = Vec::new();
        let mut lines = lines.peekable();
        while let Some((line, number)) = lines.next() {
            let wrong = || format!("line {number}: `{line}` does not start a benchmark");
            let name = line.strip_prefix("B ").ok_or_else(wrong)?;
            let missing = |what: &str| format!("line {number}: {name} has no {what}");
            let input = lines.next().and_then(|(line, _)| read_input(line));
            let times = lines.next().and_then(|(line, _)| read_times(line));
            let mut counts = Vec::new();
            while let Some((line, number)) = lines.next_if(|(line, _)| line.starts_with("C ")) {
                let count = fields(line)
                    .and_then(|[_, name, count]| Some((name.into(), number_of(count)?)));
                counts.push(count.ok_or_else(|| format!("line {number}: `{line}` is no count"))?);
            }
            records.push(Record {
                name: name.into(),
                input: input.ok_or_else(|| missing("fingerprint"))?,
                times: times.ok_or_else(|| missing("times"))?,
                counts,
            });
        }
        Ok(Self { header, records })
    }
}

fn read_input(line: &str) -> Option<Fingerprint> {
    let ["I", files, bytes, hash] = fields(line)? else {
        return None;
    };
    Some(Fingerprint {
        files: number_of(files)?,
        bytes: number_of(bytes)?,
        hash: u64::from_str_radix(hash, 16).ok()?,
    })
}

fn read_times(line: &str) -> Option<Times> {
    let ["T", samples, median, lowest, first_quartile, third_quartile] = fields(line)? else {
        return None;
    };
    Some(Times {
        samples: number_of(samples)?,
        median: Tenths::read(median)?,
        lowest: Tenths::read(lowest)?,
        first_quartile: Tenths::read(first_quartile)?,
        third_quartile: Tenths::read(third_quartile)?,
    })
}

/// The fields of a line, when it has exactly this many.
fn fields<const N: usize>(line: &str) -> Option<[&str; N]> {
    line.split(' ').collect::<Vec<_>>().try_into().ok()
}

fn number_of(text: &str) -> Option<u64> {
    text.parse().ok()
}

/// The first two lines of the table, which is Markdown.
pub const TABLE_HEAD: &str = "\
| Benchmark | Files | Bytes | Middle time | Quartiles | Speed | Counts |
| --- | ---: | ---: | ---: | ---: | ---: | --- |";

impl Record {
    /// How many bytes an iteration reads.
    fn read_bytes(&self) -> u64 {
        let mut counts = self.counts.iter();
        let comments = counts.find(|(name, _)| name == COMMENT_BYTES);
        comments.map_or(self.input.bytes, |(_, bytes)| *bytes)
    }

    /// The line of the table for this record.
    pub fn table_line(&self) -> String {
        let times = self.times;
        let mut counts = String::new();
        for (name, count) in &self.counts {
            let comma = if counts.is_empty() { "" } else { ", " };
            _ = write!(counts, "{comma}{count} {name}");
        }
        format!(
            "| {} | {} | {} | {} | {} to {} | {} | {counts} |",
            self.name,
            self.input.files,
            self.input.bytes,
            shown_time(times.median),
            shown_time(times.first_quartile),
            shown_time(times.third_quartile),
            shown_speed(self.read_bytes(), times.median),
        )
    }
}

/// A time in the unit that suits its size, with three digits after the point.
pub fn shown_time(time: Tenths) -> String {
    let picoseconds = u128::from(time.0) * 100;
    let (unit, name) = match picoseconds {
        0..1_000_000 => (1_000, "ns"),
        1_000_000..1_000_000_000 => (1_000_000, "µs"),
        1_000_000_000..1_000_000_000_000 => (1_000_000_000, "ms"),
        _ => (1_000_000_000_000, "s"),
    };
    let thousandths = picoseconds * 1_000 / unit;
    format!("{}.{:03} {name}", thousandths / 1_000, thousandths % 1_000)
}

/// How many megabytes are read in a second, of 1,000,000 bytes each. There is no speed without bytes.
fn shown_speed(bytes: u64, time: Tenths) -> String {
    if bytes == 0 || time.0 == 0 {
        return "none".into();
    }
    // Bytes in 0.1 nanoseconds are 10,000 megabytes in a second, and one more digit is shown.
    let tenths = u128::from(bytes) * 100_000 / u128::from(time.0);
    format!("{}.{} MB/s", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results() -> Results {
        let record = |name: &str, counts: &[(&str, u64)]| Record {
            name: name.into(),
            input: Fingerprint::of(["class A {}", ""]),
            times: Times {
                samples: 30,
                median: Tenths(1_234_567),
                lowest: Tenths(1_000_000),
                first_quartile: Tenths(1_100_000),
                third_quartile: Tenths(1_300_005),
            },
            counts: counts
                .iter()
                .map(|(name, n)| ((*name).into(), *n))
                .collect(),
        };
        Results {
            header: Header {
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
                is_clean: false,
                rustc: "1.2.3 (0123456 2026-01-02)".into(),
                target: "aarch64-apple-darwin".into(),
                machine: "a laptop".into(),
            },
            records: vec![
                record("stage/one", &[("tokens", 6), ("errors", 0)]),
                record("stage/two", &[]),
            ],
        }
    }

    const TEXT: &str = "\
ferrocup-bench 1
commit 0123456789abcdef0123456789abcdef01234567 dirty
rustc 1.2.3 (0123456 2026-01-02)
target aarch64-apple-darwin
machine a laptop
B stage/one
I 2 10 HASH
T 30 123456.7 100000.0 110000.0 130000.5
C tokens 6
C errors 0
B stage/two
I 2 10 HASH
T 30 123456.7 100000.0 110000.0 130000.5
";

    fn text() -> String {
        let hash = Fingerprint::of(["class A {}", ""]).hash;
        TEXT.replace("HASH", &format!("{hash:016x}"))
    }

    #[test]
    fn a_result_is_read_back_as_it_was_written() {
        assert_eq!(results().write(), text());
        assert_eq!(Results::read(&text()), Ok(results()));
    }

    #[test]
    fn a_file_of_another_version_is_refused() {
        let newer = text().replacen("ferrocup-bench 1", "ferrocup-bench 2", 1);
        assert_eq!(
            Results::read(&newer).unwrap_err(),
            "the file is `ferrocup-bench 2`, and this program reads `ferrocup-bench 1`"
        );
        for text in ["", "class A {}"] {
            assert_eq!(
                Results::read(text).unwrap_err(),
                "the file is no result of the benchmarks"
            );
        }
    }

    #[test]
    fn a_file_with_a_line_missing_or_wrong_is_refused() {
        let text = text();
        let lines: Vec<&str> = text.lines().collect();
        // A count may be missing, and so may a benchmark, but no other line.
        for left_out in (0..lines.len()).filter(|index| ![8, 9].contains(index)) {
            let kept = lines.iter().enumerate();
            let kept = kept.filter(|(index, _)| *index != left_out);
            let kept: Vec<&str> = kept.map(|(_, line)| *line).collect();
            assert!(
                Results::read(&kept.join("\n")).is_err(),
                "without {}",
                lines[left_out]
            );
        }
        for (right, wrong) in [
            (" dirty", " unknown"),
            ("machine a laptop", "machine "),
            ("C tokens 6", "C tokens"),
            ("C tokens 6", "C tokens six"),
            ("C tokens 6", "C to kens 6"),
            ("I 2 10 ", "I 2 10 3 "),
            ("T 30 123456.7", "T 30 123456"),
        ] {
            let broken = text.replacen(right, wrong, 1);
            assert_ne!(broken, text);
            assert!(Results::read(&broken).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_fingerprint_tells_two_inputs_apart() {
        // The hash that is published for FNV-1a of one letter.
        assert_eq!(super::hash(HASH_OF_NOTHING, b"a"), 0xaf63_dc4c_8601_ec8c);
        let input = Fingerprint::of(["ab", "c"]);
        assert_eq!((input.files, input.bytes), (2, 3));
        // Where one file ends and the next starts is part of it, and so is their order.
        let hash = |files: &[&str]| Fingerprint::of(files.iter().copied()).hash;
        let all = [
            hash(&["ab"]),
            hash(&["a", "b"]),
            hash(&["b", "a"]),
            hash(&["ab", ""]),
            hash(&["", "ab"]),
            hash(&[]),
        ];
        let distinct: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(distinct.len(), all.len());
    }

    #[test]
    fn a_line_of_the_table_has_the_size_the_time_the_speed_and_the_counts() {
        let [one, two] = &results().records[..] else {
            panic!("two records");
        };
        assert_eq!(
            one.table_line(),
            "| stage/one | 2 | 10 | 123.456 µs | 110.000 µs to 130.000 µs | 0.0 MB/s | 6 tokens, 0 errors |"
        );
        assert!(two.table_line().ends_with(" |  |"));
    }

    #[test]
    fn the_speed_of_reading_comments_is_that_of_their_bytes() {
        let mut record = results().records.remove(0);
        assert_eq!(record.read_bytes(), 10);
        record.counts.push((COMMENT_BYTES.into(), 4));
        assert_eq!(record.read_bytes(), 4);
    }

    #[test]
    fn a_time_and_a_speed_are_shown_in_units_a_person_reads() {
        assert_eq!(shown_time(Tenths(0)), "0.000 ns");
        assert_eq!(shown_time(Tenths(125)), "12.500 ns");
        assert_eq!(shown_time(Tenths(9_999)), "999.900 ns");
        assert_eq!(shown_time(Tenths(10_000)), "1.000 µs");
        assert_eq!(shown_time(Tenths(12_345_678)), "1.234 ms");
        assert_eq!(shown_time(Tenths(25_000_000_000)), "2.500 s");
        // A megabyte in a millisecond is a thousand of them in a second.
        assert_eq!(shown_speed(1_000_000, Tenths(10_000_000)), "1000.0 MB/s");
        assert_eq!(shown_speed(1_500, Tenths(10_000_000)), "1.5 MB/s");
        assert_eq!(shown_speed(0, Tenths(1)), "none");
        assert_eq!(shown_speed(1, Tenths(0)), "none");
    }
}
