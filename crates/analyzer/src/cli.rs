//! The call interface of the analysis program (ADR-015):
//!
//!     veltrunox-analyzer INPUT OUTPUT.zip TITLE [--model NAME] [--models DIRECTORY]
//!     veltrunox-analyzer --structure OUTPUT.json --stem NAME=FILE ... [--models DIRECTORY]

use crate::AnalyzerError;
use std::{
    ffi::{OsStr, OsString},
    path::PathBuf,
};
use veltrunox_core::SplitModel;

#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub input: PathBuf,
    pub output: PathBuf,
    pub title: String,
    pub model: SplitModel,
    /// Directory with a directory per model; `None` for the one beside the program.
    pub models: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct StructureRequest {
    pub output: PathBuf,
    /// The stems of one recording by their names.
    pub stems: Vec<(String, PathBuf)>,
    pub models: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Split(Request),
    Structure(StructureRequest),
}

fn usage(detail: &str) -> AnalyzerError {
    AnalyzerError::Usage(format!(
        "{detail}\nusage: veltrunox-analyzer INPUT OUTPUT.zip TITLE [--model NAME] [--models DIRECTORY]\n       veltrunox-analyzer --structure OUTPUT.json --stem NAME=FILE ... [--models DIRECTORY]"
    ))
}

fn value_of(
    option: &str,
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<OsString, AnalyzerError> {
    arguments
        .next()
        .ok_or_else(|| usage(&format!("{option} needs a value")))
}

/// `NAME=FILE`; the name is text, the file is whatever the system allows.
fn stem(argument: &OsStr) -> Result<(String, PathBuf), AnalyzerError> {
    let bytes = argument.as_encoded_bytes();
    let at = bytes
        .iter()
        .position(|&byte| byte == b'=')
        .ok_or_else(|| usage("--stem takes NAME=FILE"))?;
    let name = std::str::from_utf8(&bytes[..at]).map_err(|_| usage("--stem takes NAME=FILE"))?;
    // What follows an ASCII character is a string of the system of its own.
    let file = argument
        .to_str()
        .map(|text| PathBuf::from(&text[at + 1..]))
        .ok_or_else(|| usage("the path of a stem is not text"))?;
    Ok((name.to_owned(), file))
}

fn structure(
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<StructureRequest, AnalyzerError> {
    let output = value_of("--structure", &mut arguments)?.into();
    let mut stems = Vec::new();
    let mut models = None;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--stem") => stems.push(stem(&value_of("--stem", &mut arguments)?)?),
            Some("--models") => models = Some(value_of("--models", &mut arguments)?.into()),
            _ => return Err(usage("unknown argument")),
        }
    }
    Ok(StructureRequest {
        output,
        stems,
        models,
    })
}

pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Command, AnalyzerError> {
    let mut arguments = arguments.peekable();
    if arguments.next_if(|first| first == "--structure").is_some() {
        // The option itself was just taken.
        return structure(arguments).map(Command::Structure);
    }
    split(arguments).map(Command::Split)
}

fn split(mut arguments: impl Iterator<Item = OsString>) -> Result<Request, AnalyzerError> {
    let mut positional = Vec::new();
    let mut model = SplitModel::default();
    let mut models = None;
    while let Some(argument) = arguments.next() {
        // The three come first, so that a title may look like an option.
        match argument.to_str() {
            Some("--model") if positional.len() == 3 => {
                model = value_of("--model", &mut arguments)?
                    .to_str()
                    .and_then(SplitModel::from_id)
                    .ok_or_else(|| usage("this program does not split with that model"))?;
            }
            Some("--models") if positional.len() == 3 => {
                models = Some(value_of("--models", &mut arguments)?.into());
            }
            _ => positional.push(argument),
        }
    }
    let [input, output, title]: [OsString; 3] = positional
        .try_into()
        .map_err(|_| usage("INPUT OUTPUT.zip TITLE are required"))?;
    Ok(Request {
        input: input.into(),
        output: output.into(),
        title: title.to_string_lossy().into_owned(),
        model,
        models,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(arguments: &[&str]) -> Result<Command, AnalyzerError> {
        parse(arguments.iter().map(OsString::from))
    }

    fn parsed(arguments: &[&str]) -> Result<Request, AnalyzerError> {
        match command(arguments)? {
            Command::Split(request) => Ok(request),
            other => Err(usage(&format!("{other:?}"))),
        }
    }

    #[test]
    fn the_structure_takes_an_output_and_named_stems() {
        let found = command(&[
            "--structure",
            "out.json",
            "--stem",
            "drums=a=b.ogg",
            "--models",
            "here",
        ])
        .unwrap();

        assert_eq!(
            found,
            Command::Structure(StructureRequest {
                output: "out.json".into(),
                stems: vec![("drums".into(), "a=b.ogg".into())],
                models: Some("here".into()),
            })
        );
        assert!(command(&["--structure"]).is_err());
        assert!(command(&["--structure", "o", "--stem", "drums"]).is_err());
        assert!(command(&["--structure", "o", "surplus"]).is_err());
    }

    #[test]
    fn four_stems_are_the_default() {
        let request = parsed(&["in.mp3", "out.zip", "Song"]).unwrap();
        assert_eq!(request.model, SplitModel::DemucsFour);
        assert_eq!(request.models, None);
    }

    #[test]
    fn model_and_directory_can_be_named() {
        let request = parsed(&[
            "a", "b", "--model", "--model", "demucs6", "--models", "here",
        ])
        .unwrap();
        assert_eq!(request.title, "--model");
        assert_eq!(request.model, SplitModel::DemucsSix);
        assert_eq!(request.models, Some(PathBuf::from("here")));
    }

    #[test]
    fn other_models_and_missing_arguments_are_refused() {
        assert!(parsed(&["a", "b", "c", "--model", "unheard-of"]).is_err());
        assert!(parsed(&["a", "b"]).is_err());
    }
}
