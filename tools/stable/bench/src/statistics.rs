//! What a list of samples comes to. The statistics are plain: they take no sample out, and give no
//! interval.

use std::fmt;
use std::time::Duration;

/// A time, in tenths of a nanosecond, so that a short iteration still has a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tenths(pub u64);

impl Tenths {
    /// The time of one iteration, when this many of them took a time.
    pub fn each(total: Duration, iterations: u64) -> Self {
        let tenths = total.as_nanos() * 10 / u128::from(iterations.max(1));
        Self(u64::try_from(tenths).unwrap_or(u64::MAX))
    }

    /// The time that a record holds, such as `12.5`.
    pub fn read(text: &str) -> Option<Self> {
        let (whole, tenth) = text.split_once('.')?;
        let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        if tenth.len() != 1 || !is_number(whole) || !is_number(tenth) {
            return None;
        }
        let whole: u64 = whole.parse().ok()?;
        let tenth: u64 = tenth.parse().ok()?;
        Some(Self(whole.checked_mul(10)?.checked_add(tenth)?))
    }
}

/// Shows nanoseconds, as a record holds them.
impl fmt::Display for Tenths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.0 / 10, self.0 % 10)
    }
}

/// The times of one iteration that the samples gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Times {
    /// How many samples there are.
    pub samples: u64,
    /// The middle one.
    pub median: Tenths,
    /// The lowest one.
    pub lowest: Tenths,
    /// The middle of the lower half.
    pub first_quartile: Tenths,
    /// The middle of the upper half.
    pub third_quartile: Tenths,
}

impl Times {
    /// What the samples come to, or `None` when there is none.
    ///
    /// Of an odd number of samples, the middle one is in neither half. One sample is its own
    /// quartiles.
    pub fn of(mut samples: Vec<Tenths>) -> Option<Self> {
        samples.sort_unstable();
        let half = samples.len() / 2;
        let median = median(&samples)?;
        let (lower, _) = samples.split_at(half);
        let (_, upper) = samples.split_at(samples.len() - half);
        Some(Self {
            samples: samples.len() as u64,
            median,
            lowest: *samples.first()?,
            first_quartile: self::median(lower).unwrap_or(median),
            third_quartile: self::median(upper).unwrap_or(median),
        })
    }
}

/// The middle of a sorted list, or halfway between its two middle ones.
pub fn median(sorted: &[Tenths]) -> Option<Tenths> {
    let upper = sorted.get(sorted.len() / 2)?;
    if !sorted.len().is_multiple_of(2) {
        return Some(*upper);
    }
    let lower = sorted.get(sorted.len() / 2 - 1)?;
    Some(Tenths(lower.0.midpoint(upper.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(samples: &[u64]) -> [u64; 5] {
        let times = Times::of(samples.iter().copied().map(Tenths).collect()).unwrap();
        let of = |time: Tenths| time.0;
        [
            times.samples,
            of(times.lowest),
            of(times.first_quartile),
            of(times.median),
            of(times.third_quartile),
        ]
    }

    #[test]
    fn the_median_and_the_quartiles_are_the_ones_worked_out_by_hand() {
        assert_eq!(times(&[7]), [1, 7, 7, 7, 7]);
        assert_eq!(times(&[8, 2]), [2, 2, 2, 5, 8]);
        assert_eq!(times(&[9, 1, 5]), [3, 1, 1, 5, 9]);
        assert_eq!(times(&[40, 10, 30, 20]), [4, 10, 15, 25, 35]);
        assert_eq!(times(&[50, 10, 40, 20, 30]), [5, 10, 15, 30, 45]);
        assert_eq!(times(&[6, 5, 4, 3, 2, 1]), [6, 1, 2, 3, 5]);
        assert_eq!(times(&[7, 6, 5, 4, 3, 2, 1]), [7, 1, 2, 4, 6]);
        // One sample that was interrupted moves none of them.
        assert_eq!(times(&[1, 2, 3, 4, 5, 6, 9_000]), [7, 1, 2, 4, 6]);
        assert_eq!(Times::of(Vec::new()), None);
    }

    #[test]
    fn the_time_of_one_iteration_is_the_share_it_has_of_a_sample() {
        assert_eq!(Tenths::each(Duration::from_nanos(100), 8), Tenths(125));
        assert_eq!(
            Tenths::each(Duration::from_millis(10), 1),
            Tenths(100_000_000)
        );
        assert_eq!(Tenths::each(Duration::MAX, 1), Tenths(u64::MAX));
    }

    #[test]
    fn a_time_is_read_back_as_it_was_written() {
        for tenths in [0, 9, 10, 125, u64::MAX] {
            let text = Tenths(tenths).to_string();
            assert_eq!(Tenths::read(&text), Some(Tenths(tenths)), "{text}");
        }
        for text in [
            "",
            "1",
            "1.",
            ".5",
            "1.25",
            "-1.0",
            "+1.0",
            "1.0.0",
            "1844674407370955161.6",
        ] {
            assert_eq!(Tenths::read(text), None, "{text}");
        }
    }
}
