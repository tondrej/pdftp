use anyhow::Result;
use clap::Parser;
use std::error::Error;

/// Expands a PDF template into a PDF file
#[derive(Parser, Debug)]
pub struct Args {
    /// The template to expand
    #[arg(short, long)]
    pub input_filename: String,
    /// The PDF file to write; it is replaced only if the template is processed without errors
    #[arg(short, long)]
    pub output_filename: String,
    /// A variable for {{var}} and {{if}}; can be given more than once
    #[arg(short, long, value_name = "KEY=VALUE", value_parser = parse_key_val::<String, String>)]
    pub variable: Option<Vec<(String, String)>>,
}

/// Parses a `KEY=VALUE` pair, splitting at the first `=`.
fn parse_key_val<T, U>(s: &str) -> Result<(T, U), Box<dyn Error + Send + Sync + 'static>>
where
    T: std::str::FromStr,
    T::Err: Error + Send + Sync + 'static,
    U: std::str::FromStr,
    U::Err: Error + Send + Sync + 'static,
{
    let pos = s
        .find('=')
        .ok_or_else(|| format!("invalid KEY=VALUE: no `=` found in `{s}`"))?;
    Ok((s[..pos].parse()?, s[pos + 1..].parse()?))
}

#[cfg(test)]
mod tests {
    use super::{Args, parse_key_val};
    use clap::Parser;

    #[test]
    fn key_val() {
        for (s, key, value) in [
            ("a=b", "a", "b"),
            ("a=", "a", ""),
            ("=b", "", "b"),
            ("a=b=c", "a", "b=c"),
            ("title=Hello World", "title", "Hello World"),
        ] {
            let (k, v) = parse_key_val::<String, String>(s).unwrap();
            assert_eq!((k.as_str(), v.as_str()), (key, value), "{s}");
        }
        let error = parse_key_val::<String, String>("ab")
            .unwrap_err()
            .to_string();
        assert_eq!(error, "invalid KEY=VALUE: no `=` found in `ab`");
    }

    #[test]
    fn args() {
        let args = Args::try_parse_from([
            "pdftp",
            "-i",
            "in",
            "-o",
            "out",
            "-v",
            "a=1",
            "--variable",
            "b=2",
        ])
        .unwrap();
        assert_eq!(
            (args.input_filename.as_str(), args.output_filename.as_str()),
            ("in", "out")
        );
        assert_eq!(
            args.variable.unwrap(),
            [
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "2".to_string())
            ]
        );
        let args = Args::try_parse_from([
            "pdftp",
            "--input-filename",
            "in",
            "--output-filename",
            "out",
        ])
        .unwrap();
        assert!(args.variable.is_none());
        for argv in [
            vec!["pdftp", "-i", "in"],
            vec!["pdftp", "-o", "out"],
            vec!["pdftp", "-i", "in", "-o", "out", "-v", "ab"],
        ] {
            assert!(Args::try_parse_from(&argv).is_err(), "{argv:?}");
        }
    }
}
