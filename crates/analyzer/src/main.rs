//! The analysis program (ADR-015, ADR-018): splits a recording into stems and writes a stem
//! package, or finds the song structure in stems. Prints `progress N` lines. The work runs in a second process that is watched.

mod audio;
mod cli;
mod demucs;
mod guard;
mod network;
mod package;
mod roformer;
mod runtime_path;
mod spectrum;
mod stft;
mod structure;
mod weights;

use audio::{MODEL_RATE, Stereo};
use cli::{Command, Request, StructureRequest};
use std::{
    env,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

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

/// A folder delivered or expected next to the program.
fn beside_the_program(folder: &str) -> Result<PathBuf, AnalyzerError> {
    Ok(env::current_exe()?.with_file_name(folder))
}

/// The stems at the rate of the models.
type Separated = Vec<(&'static str, Stereo)>;

fn with_demucs(
    model: demucs::Model,
    graph: &Path,
    mix: Stereo,
    report: &dyn Fn(f32),
) -> Result<Separated, AnalyzerError> {
    let separated = on_graphics_card(model, graph, &mix, report).map_or_else(
        || {
            let mut network = network::Network::load(graph, model)?;
            demucs::separate(&mut network, &mix, model, report)
        },
        Ok,
    )?;
    Ok(model.sources().iter().copied().zip(separated).collect())
}

/// The sources from the graphics card; `None` if it is not to be used or cannot, which is
/// said and no reason to give up.
#[cfg(not(target_os = "macos"))]
fn on_graphics_card(
    model: demucs::Model,
    graph: &Path,
    mix: &Stereo,
    report: &dyn Fn(f32),
) -> Option<Vec<Stereo>> {
    env::var_os(runtime_path::WITH_CUDA)?;
    network::Network::load_on_graphics_card(graph, model)
        .and_then(|mut network| demucs::separate(&mut network, mix, model, report))
        .inspect_err(|error| {
            eprintln!("the graphics card cannot be used, splitting on the processor: {error}");
        })
        .ok()
}

#[cfg(target_os = "macos")]
fn on_graphics_card(
    _: demucs::Model,
    _: &Path,
    _: &Stereo,
    _: &dyn Fn(f32),
) -> Option<Vec<Stereo>> {
    None
}

fn with_roformer(
    shipped: &Path,
    graph: &Path,
    mix: Stereo,
    report: &dyn Fn(f32),
) -> Result<Separated, AnalyzerError> {
    let settings = roformer::Settings::read(shipped)?;
    let mut network = network::MaskNetwork::load(graph)?;
    roformer::separate(&mut network, &mix, &settings, report)?
        .into_iter()
        .map(|(name, signal)| {
            let known = package::stem_name(&name)
                .ok_or_else(|| AnalyzerError::Model(format!("unknown stem: {name}")))?;
            Ok((known, signal))
        })
        .collect()
}

/// The folder of the model `id` among the installed ones.
fn installed(models: Option<&PathBuf>, id: &str) -> Result<PathBuf, AnalyzerError> {
    Ok(match models {
        Some(models) => models.clone(),
        None => beside_the_program("models")?,
    }
    .join(id))
}

fn find_structure(request: &StructureRequest) -> Result<(), AnalyzerError> {
    let found = structure::find(
        &request.stems,
        &beside_the_program("graphs")?.join(structure::MODEL),
        &installed(request.models.as_ref(), structure::MODEL)?,
        &between(0.0, WRITTEN),
    )?;
    let written =
        serde_json::to_vec(&found).map_err(|error| AnalyzerError::Package(error.to_string()))?;
    std::fs::write(&request.output, written)?;
    progress(99.0);
    Ok(())
}

fn split(request: &Request) -> Result<(), AnalyzerError> {
    let id = request.model.id();
    let directory = installed(request.models.as_ref(), id)?;
    let shipped = beside_the_program("graphs")?.join(id);
    weights::install(&shipped, &directory)?;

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

    let graph = directory.join(weights::GRAPH_FILE);
    let report = between(DECODED, SEPARATED);
    let separated = match demucs::Model::of(request.model) {
        Some(model) => with_demucs(model, &graph, mix, &report)?,
        None => with_roformer(&shipped, &graph, mix, &report)?,
    };

    let stems = separated
        .into_iter()
        .map(|(name, signal)| {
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
        id,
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
        // Of the networks only Demucs uses a graphics card (ADR-018).
        let graphics =
            matches!(&request, Command::Split(split) if demucs::Model::of(split.model).is_some());
        return guard::run(graphics);
    }
    guard::end_with_the_watcher();
    match request {
        Command::Split(request) => split(&request)?,
        Command::Structure(request) => find_structure(&request)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("{error}");
        ExitCode::FAILURE
    })
}
