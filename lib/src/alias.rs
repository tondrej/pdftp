//! Object aliases, e.g. `catalog` in `{{object catalog}}`.

use std::borrow::Borrow;
use std::fmt::{Debug, Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// A name for an object, numbered automatically when first used: an ASCII letter followed by
/// ASCII letters, digits, `_` or `-`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Alias(String);

#[derive(Error, Debug)]
/// The string isn't a valid alias.
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

impl Alias {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Alias {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut chars = s.chars();
        match chars.next() {
            Some(c)
                if c.is_ascii_alphabetic()
                    && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') =>
            {
                Ok(Alias(s.to_string()))
            }
            _ => Err(Error::ParsingError),
        }
    }
}

/// Lets a map keyed by aliases be searched with a `&str`.
impl Borrow<str> for Alias {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// Formats like the string, e.g. `"catalog"`.
impl Debug for Alias {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.0, f)
    }
}

impl Display for Alias {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::Alias;
    use std::collections::HashMap;

    #[test]
    fn parse() {
        for s in ["a", "Z", "page1", "page_1-contents", "a-", "b_", "A1b2"] {
            assert_eq!(s.parse::<Alias>().unwrap().as_str(), s);
        }
        for s in [
            "", "5", "1a", "_a", "-a", "a.b", "a b", "a/b", "ä", "aä", "a\u{0}",
        ] {
            assert!(s.parse::<Alias>().is_err(), "{s:?}");
        }
    }

    #[test]
    fn lookup_by_str() {
        let mut map = HashMap::new();
        map.insert("catalog".parse::<Alias>().unwrap(), 1);
        assert_eq!(map.get("catalog"), Some(&1));
        assert_eq!(map.get("pages"), None);
    }

    #[test]
    fn format() {
        let alias = "pages".parse::<Alias>().unwrap();
        assert_eq!(alias.to_string(), "pages");
        assert_eq!(format!("{alias:?}"), "\"pages\"");
    }
}
