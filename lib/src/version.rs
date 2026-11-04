//! PDF versions, as in `{{header 1.7}}`.

use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Clone)]
/// A PDF version, `major.minor`.
pub struct Version {
    pub major: u8,
    pub minor: u8,
}

#[derive(Error, Debug)]
/// The text isn't `major.minor` with numbers from 0 to 255.
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

/// Version 1.7.
impl Default for Version {
    fn default() -> Self {
        Version { major: 1, minor: 7 }
    }
}

impl FromStr for Version {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts = s.split('.').collect::<Vec<_>>();
        match parts.len() {
            2 if let Ok(major) = parts[0].parse::<u8>()
                && let Ok(minor) = parts[1].parse::<u8>() =>
            {
                Ok(Version { major, minor })
            }
            _ => Err(Error::ParsingError),
        }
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
