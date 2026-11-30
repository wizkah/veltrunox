//! The analysis program (ADR-015, ADR-018): splits a recording into stems and writes a stem
//! package. Prints `progress N` lines. The work runs in a second process that is watched.
//! For now it splits with Demucs only.

mod audio;
mod cli;
mod demucs;
mod guard;
mod network;
mod package;
mod spectrum;
mod weights;

use audio::MODEL_RATE;
use cli::Request;
use std::{env, io::Write, path::PathBuf, process::ExitCode};

#[derive(Debug, thiserror::Error)]
pub enum AnalyzerError {
    #[error("{0}")]
    Usage(String),
    #[error("cannot read the recording: {0}")]
    Audio(String),
    #[error("{0}")]
    Model(String),
    #[error("the network cannot be run: {0}")]
    Runtime(String),
    #[error("cannot write the package: {0}")]
    Package(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Percent of the whole at which decoding, separating and writing end.
const DECODED: f32 = 5.0;
const SEPARATED: f32 = 85.0;
const WRITTEN: f32 = 98.0;

fn progress(percent: f32) {
    let mut output = std::io::stdout().lock();
    // Nobody listening is no reason to stop.
    let _ = writeln!(output, "progress {}", percent as u8).and_then(|()| output.flush());
}

fn between(from: f32, to: f32) -> impl Fn(f32) {
    move |fraction| progress(from + (to - from) * fraction.clamp(0.0, 1.0))
}

fn models_beside_the_program() -> Result<PathBuf, AnalyzerError> {
    let program = env::current_exe()?;
    Ok(program.with_file_name("models"))
}

fn split(request: &Request) -> Result<(), AnalyzerError> {
    let directory = match &request.models {
        Some(models) => models.clone(),
        None => models_beside_the_program()?,
    }
    .join(request.model.id());
    weights::assemble(&directory)?;

    let recording = audio::decoded(&request.input)?;
    let rate = recording.rate;
    let frames = recording.signal[0].len();
    let mix = audio::resampled(
        &recording.signal,
        rate,
        MODEL_RATE,
        audio::frames_at(frames, rate, MODEL_RATE),
    )?;
    drop(recording);
    progress(DECODED);

    let mut network = network::Network::load(&directory.join(weights::GRAPH_FILE), request.model)?;
    let separated = demucs::separate(
        &mut network,
        &mix,
        request.model,
        &between(DECODED, SEPARATED),
    )?;
    drop((network, mix));

    let stems = request
        .model
        .sources()
        .iter()
        .zip(separated)
        .map(|(&name, signal)| {
            Ok(package::Stem {
                name,
                // Frame by frame beside the recording.
                signal: audio::resampled(&signal, MODEL_RATE, rate, frames)?,
            })
        })
        .collect::<Result<Vec<_>, AnalyzerError>>()?;
    package::write(
        &request.output,
        &request.input,
        &request.title,
        request.model.id(),
        stems,
        rate,
        &between(SEPARATED, WRITTEN),
    )?;
    progress(99.0);
    Ok(())
}

fn run() -> Result<ExitCode, AnalyzerError> {
    // Wrong arguments are told before anything is started.
    let request = cli::parse(env::args_os().skip(1))?;
    if !guard::is_the_work() {
        return guard::run();
    }
    guard::end_with_the_watcher();
    split(&request)?;
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("{error}");
        ExitCode::FAILURE
    })
}
