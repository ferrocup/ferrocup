//! What the fuzz targets of Ferrocup share.
//!
//! A target is `fuzz_targets/<name>.rs`, with a `[[bin]]` of the same name in `Cargo.toml` that has
//! `test`, `doc` and `bench` off.

use ferrocup_java_version::JavaVersion;

/// The Java version that a byte of a fuzz target's input picks.
///
/// Every byte picks one, and the versions share the bytes as evenly as they can. The lowest seven
/// bits are enough to reach every version, so a target may use the highest for a choice of its own.
pub fn java_version(byte: u8) -> JavaVersion {
    let index = usize::from(byte) % JavaVersion::all().len();
    JavaVersion::all().nth(index).unwrap_or(JavaVersion::NEWEST)
}

#[cfg(test)]
mod tests {
    use super::java_version;
    use ferrocup_java_version::JavaVersion;

    #[test]
    fn seven_bits_reach_every_version() {
        for version in JavaVersion::all() {
            assert!((0..0x80).any(|byte| java_version(byte) == version));
        }
    }

    #[test]
    fn every_byte_picks_a_version() {
        assert_eq!(java_version(0), JavaVersion::OLDEST);
        assert_eq!(java_version(19), JavaVersion::NEWEST);
        assert_eq!(java_version(20), JavaVersion::OLDEST);
        assert_eq!(java_version(u8::MAX), JavaVersion::JAVA_23);
    }
}
