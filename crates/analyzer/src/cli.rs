//! The call interface of the analysis program (ADR-015):
//!
//!     veltrunox-analyzer INPUT OUTPUT.zip TITLE [--model NAME] [--models DIRECTORY]

use crate::AnalyzerError;
use std::{ffi::OsString, path::PathBuf};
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

fn usage(detail: &str) -> AnalyzerError {
    AnalyzerError::Usage(format!(
        "{detail}\nusage: veltrunox-analyzer INPUT OUTPUT.zip TITLE [--model NAME] [--models DIRECTORY]"
    ))
}

pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Request, AnalyzerError> {
    let mut arguments = arguments;
    let mut positional = Vec::new();
    let mut model = SplitModel::default();
    let mut models = None;
    while let Some(argument) = arguments.next() {
        // The three come first, so that a title may look like an option.
        match argument.to_str() {
            Some("--model") if positional.len() == 3 => {
                let name = arguments
                    .next()
                    .ok_or_else(|| usage("--model needs a name"))?;
                model = name
                    .to_str()
                    .and_then(SplitModel::from_id)
                    .ok_or_else(|| usage("this program does not split with that model"))?;
            }
            Some("--models") if positional.len() == 3 => {
                let directory = arguments
                    .next()
                    .ok_or_else(|| usage("--models needs a directory"))?;
                models = Some(PathBuf::from(directory));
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

    fn parsed(arguments: &[&str]) -> Result<Request, AnalyzerError> {
        parse(arguments.iter().map(OsString::from))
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
        assert!(parsed(&["--structure", "out.json"]).is_err());
    }
}
