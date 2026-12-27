//! Hand-written argument parsing.

use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Open(OpenArgs),
}

#[derive(Debug, PartialEq, Eq)]
pub struct OpenArgs {
    pub path: PathBuf,
    pub target: Option<String>,
    pub reset_base: bool,
}

#[derive(Default)]
struct Parsed {
    path: Option<PathBuf>,
    target: Option<String>,
    reset_base: bool,
}

pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let arguments: Vec<OsString> = arguments.collect();
    match arguments.as_slice() {
        [] => Ok(Command::Help),
        [only] if only == "--help" || only == "-h" => Ok(Command::Help),
        [only] if only == "--version" || only == "-V" => Ok(Command::Version),
        _ => parse_open(arguments.into_iter()),
    }
}

fn parse_open(mut arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut parsed = Parsed::default();
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--reset-base") => parsed.reset_base = true,
            Some("--target") => {
                let value = arguments.next().ok_or("--target needs a ref")?;
                parsed.set_target(value)?;
            }
            Some(text) if text.starts_with("--target=") => {
                parsed.set_target(text["--target=".len()..].into())?;
            }
            // Everything after `--` is a path, even if it starts with `-`.
            Some("--") => arguments
                .by_ref()
                .try_for_each(|path| parsed.set_path(path))?,
            _ if argument.as_encoded_bytes().starts_with(b"-") => {
                return Err(format!("unsupported option {argument:?}"));
            }
            _ => parsed.set_path(argument)?,
        }
    }
    Ok(Command::Open(parsed.into()))
}

impl Parsed {
    fn set_target(&mut self, value: OsString) -> Result<(), String> {
        let value = value
            .into_string()
            .map_err(|value| format!("the target {value:?} is not UTF-8"))?;
        match self.target.replace(value) {
            Some(_) => Err("--target was given twice".to_owned()),
            None => Ok(()),
        }
    }

    fn set_path(&mut self, value: OsString) -> Result<(), String> {
        match self.path.replace(value.into()) {
            Some(_) => Err("expected at most one PATH".to_owned()),
            None => Ok(()),
        }
    }
}

impl From<Parsed> for OpenArgs {
    fn from(parsed: Parsed) -> Self {
        Self {
            path: parsed.path.unwrap_or_else(|| ".".into()),
            target: parsed.target,
            reset_base: parsed.reset_base,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(arguments: &[&str]) -> Result<Command, String> {
        parse(arguments.iter().map(OsString::from))
    }

    fn expected(path: &str, target: Option<&str>, reset_base: bool) -> Command {
        Command::Open(OpenArgs {
            path: path.into(),
            target: target.map(str::to_owned),
            reset_base,
        })
    }

    #[test]
    fn open_arguments_are_accepted_in_any_order() {
        let cases = [
            (
                &["--target", "main"][..],
                expected(".", Some("main"), false),
            ),
            (
                &["dir", "--target=main"],
                expected("dir", Some("main"), false),
            ),
            (&["--reset-base", "dir"], expected("dir", None, true)),
            (&["--target", "-x"], expected(".", Some("-x"), false)),
            (&["--", "-dir"], expected("-dir", None, false)),
        ];
        for (arguments, command) in cases {
            assert_eq!(open(arguments), Ok(command), "{arguments:?}");
        }
    }

    #[test]
    fn ambiguous_argument_lists_are_refused() {
        for arguments in [
            &["--target"][..],
            &["--target", "a", "--target", "b"],
            &["one", "two"],
            &["--help", "extra"],
            &["--json"],
        ] {
            assert!(open(arguments).is_err(), "{arguments:?}");
        }
    }
}
