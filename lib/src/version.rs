//! PDF versions, as in `{{header 1.7}}`.

use crate::parse_error::ParseError;
use std::str::FromStr;

#[derive(Debug, Clone)]
/// A PDF version, `major.minor`.
pub struct Version {
    pub major: u8,
    pub minor: u8,
}

/// Version 1.7.
impl Default for Version {
    fn default() -> Self {
        Version { major: 1, minor: 7 }
    }
}

impl FromStr for Version {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (major, minor) = s.split_once('.').ok_or(ParseError)?;
        Ok(Version {
            major: major.parse()?,
            minor: minor.parse()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Version;

    #[test]
    fn parse() {
        for (s, major, minor) in [
            ("1.7", 1, 7),
            ("2.0", 2, 0),
            ("0.0", 0, 0),
            ("255.255", 255, 255),
        ] {
            let version: Version = s.parse().unwrap();
            assert_eq!((version.major, version.minor), (major, minor), "{s}");
        }
        for s in ["", "1", "1.", ".7", "1.7.1", "a.b", "256.0", "1.-1", " 1.7"] {
            assert!(s.parse::<Version>().is_err(), "{s:?}");
        }
    }

    #[test]
    fn default() {
        let version = Version::default();
        assert_eq!((version.major, version.minor), (1, 7));
    }
}
