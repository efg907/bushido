//! bushido's own semantic version (ADR 0019), and the versions recorded in the files it keeps.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A release version, `MAJOR.MINOR.PATCH`. bushido releases carry no pre-release or build part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

const fn digits(text: &str) -> u64 {
    let bytes = text.as_bytes();
    assert!(!bytes.is_empty(), "a version part is empty");
    let mut value = 0;
    let mut at = 0;
    while at < bytes.len() {
        assert!(bytes[at].is_ascii_digit(), "a version part is not a number");
        value = value * 10 + (bytes[at] - b'0') as u64;
        at += 1;
    }
    value
}

const _: () = assert!(
    env!("CARGO_PKG_VERSION_PRE").is_empty(),
    "bushido releases carry no pre-release part (ADR 0019)"
);

impl Version {
    /// `major.minor.patch`.
    #[must_use]
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

/// The version of this binary, checked when it is compiled.
pub const CURRENT: Version = Version {
    major: digits(env!("CARGO_PKG_VERSION_MAJOR")),
    minor: digits(env!("CARGO_PKG_VERSION_MINOR")),
    patch: digits(env!("CARGO_PKG_VERSION_PATCH")),
};

/// Text that is not a `MAJOR.MINOR.PATCH` version.
#[derive(Debug, thiserror::Error)]
#[error("`{0}` is not a MAJOR.MINOR.PATCH version")]
pub struct VersionError(String);

impl FromStr for Version {
    type Err = VersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let part = |part: Option<&str>| {
            part.filter(|p| {
                !p.is_empty()
                    && p.bytes().all(|b| b.is_ascii_digit())
                    && (p.len() == 1 || !p.starts_with('0'))
            })
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| VersionError(text.to_owned()))
        };
        let mut parts = text.split('.');
        let version = Self {
            major: part(parts.next())?,
            minor: part(parts.next())?,
            patch: part(parts.next())?,
        };
        match parts.next() {
            None => Ok(version),
            Some(_) => Err(VersionError(text.to_owned())),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn the_current_version_is_the_crate_version() {
        assert_eq!(CURRENT.to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn only_a_plain_three_part_version_parses() {
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.-2.3",
            "1.2.3-rc.1",
            "v1.2.3",
            "1..3",
            "+1.2.3",
            "01.2.3",
            "1.02.3",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad:?}");
        }
        assert_eq!(
            "10.0.2".parse::<Version>().expect("parses"),
            Version {
                major: 10,
                minor: 0,
                patch: 2
            }
        );
    }

    #[test]
    fn the_compile_time_parser_reads_every_digit() {
        assert_eq!(digits("0"), 0);
        assert_eq!(digits("10"), 10);
        assert_eq!(digits("907"), 907);
    }

    #[test]
    fn versions_order_numerically_by_part() {
        let v = |text: &str| text.parse::<Version>().expect("parses");
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("0.10.0") > v("0.9.0"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(
            serde_json::to_string(&v("0.3.1")).expect("serialises"),
            r#""0.3.1""#
        );
        assert!(serde_json::from_str::<Version>(r#""0.3""#).is_err());
    }

    proptest! {
        #[test]
        fn a_version_round_trips_through_its_text(major in 0u64..1000, minor in 0u64..1000, patch in 0u64..1000) {
            let version = Version { major, minor, patch };
            prop_assert_eq!(version.to_string().parse::<Version>().expect("parses"), version);
        }
    }
}
