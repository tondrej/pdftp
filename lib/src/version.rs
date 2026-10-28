use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct Version {
    pub major: u8,
    pub minor: u8,
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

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
