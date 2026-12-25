//! The Java versions Ferrocup knows: Java 8 through the newest release that is generally available.
//!
//! A file is read as one Java version, and the version decides what the file may hold. A version is
//! a feature release, so Java 8 is 8 and never 1.8, and an update such as 17.0.2 is still 17. A
//! preview feature belongs to no version, because Ferrocup does not support preview features.

use std::fmt;

/// A Java version Ferrocup knows, from [`JavaVersion::OLDEST`] to [`JavaVersion::NEWEST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JavaVersion(u8);

impl JavaVersion {
    /// Java 8.
    pub const JAVA_8: Self = Self(8);
    /// Java 9.
    pub const JAVA_9: Self = Self(9);
    /// Java 10.
    pub const JAVA_10: Self = Self(10);
    /// Java 11.
    pub const JAVA_11: Self = Self(11);
    /// Java 12.
    pub const JAVA_12: Self = Self(12);
    /// Java 13.
    pub const JAVA_13: Self = Self(13);
    /// Java 14.
    pub const JAVA_14: Self = Self(14);
    /// Java 15.
    pub const JAVA_15: Self = Self(15);
    /// Java 16.
    pub const JAVA_16: Self = Self(16);
    /// Java 17.
    pub const JAVA_17: Self = Self(17);
    /// Java 18.
    pub const JAVA_18: Self = Self(18);
    /// Java 19.
    pub const JAVA_19: Self = Self(19);
    /// Java 20.
    pub const JAVA_20: Self = Self(20);
    /// Java 21.
    pub const JAVA_21: Self = Self(21);
    /// Java 22.
    pub const JAVA_22: Self = Self(22);
    /// Java 23.
    pub const JAVA_23: Self = Self(23);
    /// Java 24.
    pub const JAVA_24: Self = Self(24);
    /// Java 25.
    pub const JAVA_25: Self = Self(25);
    /// Java 26.
    pub const JAVA_26: Self = Self(26);
    /// Java 27.
    pub const JAVA_27: Self = Self(27);

    /// The oldest version Ferrocup knows.
    pub const OLDEST: Self = Self::JAVA_8;
    /// The newest version Ferrocup knows. A new release of Java gets a constant of its own, and
    /// this one moves to it.
    pub const NEWEST: Self = Self::JAVA_27;

    /// The version with this number, or `None` when Ferrocup does not know it.
    pub const fn new(number: u8) -> Option<Self> {
        if number >= Self::OLDEST.0 && number <= Self::NEWEST.0 {
            Some(Self(number))
        } else {
            None
        }
    }

    /// The version's number, such as 17.
    pub const fn number(self) -> u8 {
        self.0
    }

    /// Every version Ferrocup knows, oldest first.
    pub fn all() -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        (Self::OLDEST.0..=Self::NEWEST.0).map(Self)
    }
}

/// Shows the number alone, such as `17`.
impl fmt::Display for JavaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::JavaVersion;

    #[test]
    fn a_number_outside_the_known_versions_is_refused() {
        assert_eq!(JavaVersion::new(0), None);
        assert_eq!(JavaVersion::new(7), None);
        assert_eq!(JavaVersion::new(8), Some(JavaVersion::JAVA_8));
        assert_eq!(JavaVersion::new(27), Some(JavaVersion::JAVA_27));
        assert_eq!(JavaVersion::new(28), None);
        assert_eq!(JavaVersion::new(u8::MAX), None);
    }

    #[test]
    fn there_is_a_constant_for_every_version() {
        let constants = [
            JavaVersion::JAVA_8,
            JavaVersion::JAVA_9,
            JavaVersion::JAVA_10,
            JavaVersion::JAVA_11,
            JavaVersion::JAVA_12,
            JavaVersion::JAVA_13,
            JavaVersion::JAVA_14,
            JavaVersion::JAVA_15,
            JavaVersion::JAVA_16,
            JavaVersion::JAVA_17,
            JavaVersion::JAVA_18,
            JavaVersion::JAVA_19,
            JavaVersion::JAVA_20,
            JavaVersion::JAVA_21,
            JavaVersion::JAVA_22,
            JavaVersion::JAVA_23,
            JavaVersion::JAVA_24,
            JavaVersion::JAVA_25,
            JavaVersion::JAVA_26,
            JavaVersion::JAVA_27,
        ];
        assert_eq!(JavaVersion::all().collect::<Vec<_>>(), constants);
        assert_eq!(
            constants.map(JavaVersion::number).to_vec(),
            (8..=27).collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_version_is_made_from_its_number() {
        for version in JavaVersion::all() {
            assert_eq!(JavaVersion::new(version.number()), Some(version));
        }
    }

    #[test]
    fn the_versions_run_from_the_oldest_to_the_newest() {
        let mut versions = JavaVersion::all();
        assert_eq!(versions.next(), Some(JavaVersion::OLDEST));
        assert_eq!(versions.next_back(), Some(JavaVersion::NEWEST));
        assert!(JavaVersion::all().is_sorted());
    }

    #[test]
    fn a_version_shows_as_its_number() {
        assert_eq!(JavaVersion::JAVA_8.to_string(), "8");
        assert_eq!(format!("Java {}", JavaVersion::JAVA_17), "Java 17");
    }
}
