//! Stem analysis jobs (ADR-015): the external program and the queue that runs one job at a
//! time and imports what it wrote.

use crate::model_files::graphics_card_folder;
use crate::stem_package::{StemStore, read_structure};
use crate::unpacked::UnpackQueue;
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{ChildStderr, ChildStdout, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread,
    time::Duration,
};
use veltrunox_core::GRAPHICS_CARD_VARIABLE;
use veltrunox_core::{CatalogueModel, RecordingId, SplitModel};
use veltrunox_server_app::{
    MediaCatalog, PlaybackBroadcast, PlaybackService, RecordingRepository, SeparationError,
    StemRepository, StemSeparator, StemService, StemSet, Structure,
};

/// The configured program: `PROGRAM INPUT OUTPUT.zip TITLE` splits with its
/// default model, `demucs4`; `--model NAME` after it names another; `PROGRAM --structure OUTPUT.json --stem NAME=FILE ...` finds the structure; `progress N` lines on its standard
/// output.
pub struct ProgramSeparator {
    program: PathBuf,
    /// Goes before all other arguments: the script the program is to run.
    script: Option<PathBuf>,
    /// Where the program is to look for its models, if it has to be told.
    models: Option<PathBuf>,
    /// The folder of an installation of `tools/analysis`, whose models can be seen.
    installation: Option<PathBuf>,
}

impl ProgramSeparator {
    pub fn new(program: &Path) -> Self {
        Self {
            program: program.to_owned(),
            script: None,
            models: None,
            installation: None,
        }
    }

    /// For the program installed by `tools/analysis` in `directory`: it splits only with
    /// the models whose files lie there. Any other program is taken to have all of them.
    pub fn with_installation(mut self, directory: &Path) -> Self {
        self.installation = Some(directory.to_owned());
        self
    }

    fn has_model(&self, model: SplitModel) -> bool {
        let Some(installation) = &self.installation else {
            return true;
        };
        let files: Vec<PathBuf> = match model {
            SplitModel::DemucsFour => vec!["models/htdemucs_v4/htdemucs_fwd.xml".into()],
            SplitModel::DemucsSix => vec!["models/htdemucs_v4_6s/htdemucs_fwd.xml".into()],
            _ => ["model.ckpt", "config.yaml"]
                .map(|file| Path::new("roformer").join(model.id()).join(file))
                .into(),
        };
        files.iter().all(|file| installation.join(file).is_file())
    }

    /// For a program that takes the directory of its models.
    pub fn with_models(mut self, directory: &Path) -> Self {
        self.models = Some(directory.to_owned());
        self
    }

    /// For a program that is an interpreter.
    pub fn with_script(mut self, script: Option<&Path>) -> Self {
        self.script = script.map(Path::to_owned);
        self
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.script);
        without_console_window(&mut command);
        command
    }
}

/// An application without a console would otherwise get a window for every run.
#[cfg(windows)]
fn without_console_window(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn without_console_window(_command: &mut Command) {}

impl StemSeparator for ProgramSeparator {
    fn splittable(&self) -> Vec<SplitModel> {
        SplitModel::ALL
            .into_iter()
            .filter(|model| self.has_model(*model))
            .collect()
    }

    fn finds_structure(&self) -> bool {
        true
    }

    fn separate(
        &self,
        audio: &Path,
        title: &str,
        model: SplitModel,
        package: &Path,
        report: &dyn Fn(u8),
    ) -> Result<(), SeparationError> {
        let mut command = self.command();
        command.arg(audio).arg(package).arg(title);
        // The default is what a program does without being told.
        if model != SplitModel::default() {
            command.arg("--model").arg(model.id());
        }
        if let Some(models) = &self.models {
            command.arg("--models").arg(models);
            if let Some(folder) = graphics_card_folder(models) {
                command.env(GRAPHICS_CARD_VARIABLE, folder);
            }
        }
        self.run(command, report)
    }

    fn find_structure(
        &self,
        stems: &[(&str, &Path)],
        output: &Path,
        report: &dyn Fn(u8),
    ) -> Result<(), SeparationError> {
        let mut command = self.command();
        command.arg("--structure").arg(output);
        for (name, path) in stems {
            let mut stem = OsString::from(format!("{name}="));
            stem.push(path);
            command.arg("--stem").arg(stem);
        }
        if let Some(models) = &self.models {
            command.arg("--models").arg(models);
        }
        self.run(command, report)
    }
}

impl ProgramSeparator {
    fn run(&self, mut command: Command, report: &dyn Fn(u8)) -> Result<(), SeparationError> {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("cannot start {}: {error}", self.program.display()))?;
        let progress = child.stdout.take().map(progress_of);
        let stop = child.stderr.take().map(stop_reason_of);
        // The program's end decides, not the end of its output: that can stay open after it,
        // held by something the program started.
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                break status;
            }
            match progress.as_ref().map(|lines| lines.recv_timeout(POLL)) {
                Some(Ok(percent)) => report(percent),
                Some(Err(mpsc::RecvTimeoutError::Timeout)) => {}
                Some(Err(mpsc::RecvTimeoutError::Disconnected)) | None => thread::sleep(POLL),
            }
        };
        if status.success() {
            return Ok(());
        }
        // The reason is written just before the end; wait briefly for it.
        let reason = stop.and_then(|reason| reason.recv_timeout(STOP_REASON_WAIT).ok());
        Err(failure(status, reason.as_deref()))
    }
}

/// The exit code of a program that stopped itself before the machine ran out of memory or
/// disk (`EX_TEMPFAIL`); it says why on its error output.
const STOPPED: i32 = 75;
const STOP_PREFIX: &str = "analysis stopped: ";
const STOP_REASON_WAIT: Duration = Duration::from_secs(1);

/// Passes the program's error output on to this one's and hands over the reason it gives
/// when it stops itself.
fn stop_reason_of(output: ChildStderr) -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            eprintln!("{line}");
            if let Some(reason) = line.strip_prefix(STOP_PREFIX) {
                let _ = sender.send(reason.trim().to_owned());
            }
        }
    });
    receiver
}

fn failure(status: ExitStatus, reason: Option<&str>) -> SeparationError {
    match (status.code(), reason) {
        (Some(STOPPED), Some(reason)) if reason.contains("disk") => SeparationError::DiskFull,
        (Some(STOPPED), Some(reason)) if reason.contains("memory") => SeparationError::OutOfMemory,
        _ => SeparationError::Failed(format!("the program ended with {status}")),
    }
}

/// Chooses the program for each job (ADR-018): the delivered one splits with the Demucs
/// models that are installed for it; everything else goes to a separately installed program.
pub struct ChosenSeparator {
    delivered: Option<DeliveredProgram>,
    installed: Option<ProgramSeparator>,
    /// Physical memory of the machine in bytes.
    memory: u64,
}

/// Physical memory of this machine in bytes; none if it cannot be read, so that no model is
/// offered that might not fit.
pub fn physical_memory() -> u64 {
    sysinfo::System::new().map_or(0, |mut system| {
        system.refresh_memory();
        system.total_memory()
    })
}

struct DeliveredProgram {
    program: ProgramSeparator,
    graphs: PathBuf,
    models: PathBuf,
}

impl ChosenSeparator {
    /// `delivered` is the program and the directory of its models.
    pub fn new(delivered: Option<(&Path, &Path)>, installed: Option<ProgramSeparator>) -> Self {
        Self {
            delivered: delivered.map(|(program, models)| DeliveredProgram {
                program: ProgramSeparator::new(program).with_models(models),
                graphs: program.with_file_name("graphs"),
                models: models.to_owned(),
            }),
            installed,
            memory: u64::MAX,
        }
    }

    /// Offers only the models a machine with that much memory is offered.
    pub fn with_memory(mut self, memory_bytes: u64) -> Self {
        self.memory = memory_bytes;
        self
    }

    /// Whether the delivered program comes with the graph of the model: it lies in the
    /// folder `graphs` beside the program.
    pub fn has_graph(program: &Path, model: CatalogueModel) -> bool {
        Self::graph_in(&program.with_file_name("graphs"), model)
    }

    fn graph_in(graphs: &Path, model: CatalogueModel) -> bool {
        graphs.join(model.id()).join("graph.onnx").is_file()
    }

    /// The delivered program splits with a model whose graph it comes with and whose
    /// original weights file is installed.
    fn installed_in(graphs: &Path, models: &Path, model: CatalogueModel) -> bool {
        let folder = models.join(model.id());
        Self::graph_in(graphs, model)
            && model.files().iter().all(|name| folder.join(name).is_file())
    }

    /// The program that finds the song structure: the delivered one once its model is
    /// installed, else a separately installed one.
    fn for_structure(&self) -> Option<&ProgramSeparator> {
        self.delivered
            .as_ref()
            .filter(|delivered| {
                Self::installed_in(
                    &delivered.graphs,
                    &delivered.models,
                    CatalogueModel::Structure,
                )
            })
            .map(|delivered| &delivered.program)
            .or(self.installed.as_ref())
    }

    fn for_model(&self, model: SplitModel) -> Result<&ProgramSeparator, String> {
        if !model.fits_in(self.memory) {
            return Err(format!(
                "this machine has too little memory for {}",
                model.id()
            ));
        }
        self.delivered
            .as_ref()
            .filter(|delivered| {
                Self::installed_in(&delivered.graphs, &delivered.models, model.into())
            })
            .map(|delivered| &delivered.program)
            .or_else(|| {
                self.installed
                    .as_ref()
                    .filter(|installed| installed.has_model(model))
            })
            .ok_or_else(|| format!("no program splits with {}", model.id()))
    }
}

impl StemSeparator for ChosenSeparator {
    fn splittable(&self) -> Vec<SplitModel> {
        SplitModel::ALL
            .into_iter()
            .filter(|model| self.for_model(*model).is_ok())
            .collect()
    }

    fn finds_structure(&self) -> bool {
        self.for_structure().is_some()
    }

    fn separate(
        &self,
        audio: &Path,
        title: &str,
        model: SplitModel,
        package: &Path,
        report: &dyn Fn(u8),
    ) -> Result<(), SeparationError> {
        self.for_model(model)?
            .separate(audio, title, model, package, report)
    }

    fn find_structure(
        &self,
        stems: &[(&str, &Path)],
        output: &Path,
        report: &dyn Fn(u8),
    ) -> Result<(), SeparationError> {
        self.for_structure()
            .ok_or("no program finds the song structure")?
            .find_structure(stems, output, report)
    }
}

/// How often the end of the program is looked for.
const POLL: Duration = Duration::from_millis(200);

/// The percentages in the program's output, read by a thread of its own.
fn progress_of(output: ChildStdout) -> mpsc::Receiver<u8> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        BufReader::new(output)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| line.strip_prefix("progress ")?.trim().parse::<u8>().ok())
            // Once nobody listens the job is over.
            .try_for_each(|percent| sender.send(percent.min(100)))
    });
    receiver
}

/// What a job does for its recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemTask {
    /// Splits the recording into stems.
    Split(SplitModel),
    /// Creates regions from the structure found in the stems.
    Regions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub task: StemTask,
    pub state: JobState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running(u8),
    /// The code of the reason, for the interface.
    Failed(&'static str),
}

/// What a job needs from the server.
pub(crate) struct JobContext {
    pub recordings: Arc<dyn RecordingRepository>,
    pub media: Arc<dyn MediaCatalog>,
    pub stem_repository: Arc<dyn StemRepository>,
    pub stems: Arc<StemService>,
    pub store: Arc<StemStore>,
    pub playback: Arc<PlaybackService>,
    pub broadcast: Arc<dyn PlaybackBroadcast>,
    pub unpacker: Option<Arc<UnpackQueue>>,
}

/// The jobs of each recording in the order they were queued, with at most one failure.
type States = Arc<Mutex<HashMap<RecordingId, Vec<Job>>>>;

pub struct StemJobs {
    separator: Arc<dyn StemSeparator>,
    queue: mpsc::Sender<(RecordingId, StemTask)>,
    states: States,
    broadcast: Arc<dyn PlaybackBroadcast>,
}

impl StemJobs {
    pub(crate) fn start(separator: Arc<dyn StemSeparator>, context: JobContext) -> Self {
        let (queue, waiting) = mpsc::channel::<(RecordingId, StemTask)>();
        let states = States::default();
        let broadcast = context.broadcast.clone();
        let shared = states.clone();
        let worker = separator.clone();
        thread::spawn(move || {
            for (id, task) in waiting {
                let report = |percent| {
                    set(
                        &shared,
                        &context,
                        id,
                        task,
                        Some(JobState::Running(percent)),
                    )
                };
                report(0);
                let outcome = match task {
                    StemTask::Split(model) => split(&*worker, &context, id, model, &report),
                    StemTask::Regions => create_regions(&*worker, &context, id, &report),
                };
                set(
                    &shared,
                    &context,
                    id,
                    task,
                    outcome.err().map(JobState::Failed),
                );
            }
        });
        Self {
            separator,
            queue,
            states,
            broadcast,
        }
    }

    /// What the program can do now.
    pub fn separator(&self) -> &dyn StemSeparator {
        &*self.separator
    }

    /// Whether a job that splits with the model waits or runs.
    pub fn uses(&self, model: CatalogueModel) -> bool {
        // Of the networks only Demucs uses the graphics card.
        let needs = |task: StemTask| match model {
            CatalogueModel::Split(model) => task == StemTask::Split(model),
            CatalogueModel::Structure => task == StemTask::Regions,
            CatalogueModel::GraphicsCard => matches!(
                task,
                StemTask::Split(SplitModel::DemucsFour | SplitModel::DemucsSix)
            ),
        };
        lock(&self.states)
            .values()
            .flatten()
            .any(|job| needs(job.task) && !matches!(job.state, JobState::Failed(_)))
    }

    /// Queues the job behind the others of the recording, unless the same one waits or runs
    /// already. A failure reported for the recording before is forgotten.
    pub fn enqueue(&self, id: RecordingId, task: StemTask) {
        {
            let mut states = lock(&self.states);
            let jobs = states.entry(id).or_default();
            if jobs
                .iter()
                .any(|job| job.task == task && !matches!(job.state, JobState::Failed(_)))
            {
                return;
            }
            jobs.retain(|job| !matches!(job.state, JobState::Failed(_)));
            jobs.push(Job {
                task,
                state: JobState::Queued,
            });
        }
        self.broadcast.library_changed();
        // The thread only ends with the server.
        let _ = self.queue.send((id, task));
    }

    /// The job of the recording to show: the running one, else the next waiting one, else
    /// the last failure.
    pub fn state(&self, id: RecordingId) -> Option<Job> {
        self.shown(id, |_| true)
    }

    /// The splitting job of the recording to show, chosen as in [`Self::state`].
    pub fn split_state(&self, id: RecordingId) -> Option<JobState> {
        self.shown(id, |task| matches!(task, StemTask::Split(_)))
            .map(|job| job.state)
    }

    /// The job of the recording that finds its structure, chosen as in [`Self::state`].
    pub fn regions_state(&self, id: RecordingId) -> Option<JobState> {
        self.shown(id, |task| task == StemTask::Regions)
            .map(|job| job.state)
    }

    fn shown(&self, id: RecordingId, of: impl Fn(StemTask) -> bool) -> Option<Job> {
        let states = lock(&self.states);
        let jobs: Vec<&Job> = states.get(&id)?.iter().filter(|job| of(job.task)).collect();
        let first = |wanted: fn(&JobState) -> bool| jobs.iter().find(|job| wanted(&job.state));
        first(|state| matches!(state, JobState::Running(_)))
            .or_else(|| first(|state| matches!(state, JobState::Queued)))
            .or_else(|| first(|state| matches!(state, JobState::Failed(_))))
            .map(|job| (*job).clone())
    }
}

fn lock(states: &States) -> std::sync::MutexGuard<'_, HashMap<RecordingId, Vec<Job>>> {
    states.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives the job its new state, or removes it once it is done.
fn set(
    states: &States,
    context: &JobContext,
    id: RecordingId,
    task: StemTask,
    state: Option<JobState>,
) {
    {
        let mut states = lock(states);
        let jobs = states.entry(id).or_default();
        let current = jobs
            .iter()
            .position(|job| job.task == task && !matches!(job.state, JobState::Failed(_)));
        match (current, state) {
            (Some(index), Some(state)) => jobs[index].state = state,
            (Some(index), None) => {
                jobs.remove(index);
            }
            (None, Some(state)) => jobs.push(Job { task, state }),
            (None, None) => {}
        }
        if jobs.is_empty() {
            states.remove(&id);
        }
    }
    context.broadcast.library_changed();
}

fn failed(code: &'static str) -> impl Fn(String) -> &'static str {
    move |detail| {
        eprintln!("stem job: {detail}");
        code
    }
}

fn separation_failed(error: SeparationError) -> &'static str {
    match error {
        SeparationError::OutOfMemory => "stems_analysis_out_of_memory",
        SeparationError::DiskFull => "stems_analysis_disk_full",
        SeparationError::Failed(detail) => failed("stems_analysis_failed")(detail),
    }
}

fn split(
    separator: &dyn StemSeparator,
    context: &JobContext,
    id: RecordingId,
    model: SplitModel,
    report: &dyn Fn(u8),
) -> Result<(), &'static str> {
    let audio = context
        .media
        .media_path(id)
        .map_err(|error| failed("storage_failed")(error.to_string()))?
        .ok_or("audio_file_missing")?;
    let title = context
        .recordings
        .list()
        .map_err(|error| failed("storage_failed")(error.to_string()))?
        .into_iter()
        .find(|recording| recording.id == id)
        .ok_or("recording_unknown")?
        .title;
    let output = context.store.temporary_file("zip");
    separator
        .separate(&audio, title.as_str(), model, output.path(), report)
        .map_err(separation_failed)?;
    let package = context
        .store
        .read(output.path())
        .map_err(|error| failed("stems_package_invalid")(error.to_string()))?;
    let installed = {
        let _guard = context.store.lock();
        let mut set = context
            .store
            .keep(&package)
            .map_err(|error| failed("storage_failed")(error.to_string()))?;
        // The job knows the model; the program need not say it.
        set.source = model.into();
        context
            .stems
            .install(&package.content_hash, &set, &package.structure)
    };
    let _ = context.store.sweep(context.stem_repository.as_ref());
    let installed =
        installed.map_err(|error| failed("stems_analysis_failed")(error.to_string()))?;
    if let Some(unpacker) = &context.unpacker {
        unpacker.enqueue(installed.recording.id);
    }
    context
        .playback
        .reload_mix(installed.recording.id)
        .map_err(|error| failed("storage_failed")(error.to_string()))
}

fn create_regions(
    separator: &dyn StemSeparator,
    context: &JobContext,
    id: RecordingId,
    report: &dyn Fn(u8),
) -> Result<(), &'static str> {
    let set = context
        .stems
        .structure_set(id)
        .map_err(|error| failed("storage_failed")(error.to_string()))?
        .ok_or("stems_missing")?;
    if let Some((structure, analysis)) = stored_structure(&set) {
        return context
            .stems
            .add_structure(id, &set, &structure, analysis)
            .map(|_| ())
            .map_err(|error| failed("stems_analysis_failed")(error.to_string()));
    }
    let stems: Vec<(&str, &Path)> = set
        .stems
        .iter()
        .map(|stem| (stem.name.as_str(), stem.path.as_path()))
        .collect();
    let output = context.store.temporary_file("json");
    separator
        .find_structure(&stems, output.path(), report)
        .map_err(separation_failed)?;
    let analysis = std::fs::read_to_string(output.path())
        .map_err(|error| failed("stems_analysis_failed")(error.to_string()))?;
    let structure = read_structure(&analysis)
        .map_err(|error| failed("stems_analysis_failed")(error.to_string()))?;
    context
        .stems
        .add_structure(id, &set, &structure, &analysis)
        .map(|_| ())
        .map_err(|error| failed("stems_analysis_failed")(error.to_string()))
}

/// The structure the set came with, with the analysis it was read from, if it has sections
/// that regions can be made from.
pub(crate) fn stored_structure(set: &StemSet) -> Option<(Structure, &str)> {
    let analysis = set.analysis.as_deref()?;
    let structure = read_structure(analysis).ok()?;
    (!structure.sections.is_empty()).then_some((structure, analysis))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_files::MODEL_FILE;
    use std::time::Instant;

    /// What a stand-in program does, as a shell script and as a batch file.
    #[allow(dead_code)] // each platform reads one of the two
    struct Body<'a> {
        unix: &'a str,
        windows: &'a str,
    }

    #[cfg(unix)]
    fn script(name: &str, body: Body) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("veltrunox-{name}-{}", std::process::id()));
        std::fs::write(&path, format!("#!/bin/sh\n{}\n", body.unix)).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(windows)]
    fn script(name: &str, body: Body) -> PathBuf {
        let file = format!("veltrunox-{name}-{}.cmd", std::process::id());
        let path = std::env::temp_dir().join(file);
        std::fs::write(&path, format!("@echo off\r\n{}\r\n", body.windows)).unwrap();
        path
    }

    fn run(program: &Path) -> Result<(), SeparationError> {
        let unused = Path::new("unused");
        ProgramSeparator::new(program).separate(
            unused,
            "title",
            SplitModel::DemucsFour,
            unused,
            &|_| {},
        )
    }

    #[test]
    fn the_end_of_the_program_counts_even_if_its_output_stays_open() {
        let program = script(
            "lingering",
            Body {
                unix: "sleep 20 &\necho progress 95",
                windows: "start /b ping -n 20 127.0.0.1\r\necho progress 95",
            },
        );
        let started = Instant::now();
        let outcome = run(&program);
        std::fs::remove_file(program).unwrap();
        assert_eq!(outcome, Ok(()));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn another_model_is_asked_for_by_an_argument() {
        let program = script(
            "arguments",
            Body {
                unix: r#"test "$4 $5" = "--model sw6""#,
                windows: r#"if not "%~4 %~5"=="--model sw6" exit /b 1"#,
            },
        );
        let unused = Path::new("unused");
        let separator = ProgramSeparator::new(&program);
        let split = |model| separator.separate(unused, "title", model, unused, &|_| {});
        let named = split(SplitModel::RoformerSix);
        let default = split(SplitModel::DemucsFour);
        std::fs::remove_file(program).unwrap();
        assert_eq!(named, Ok(()));
        assert!(default.is_err());
    }

    #[test]
    fn a_failing_program_is_an_error() {
        let program = script(
            "failing",
            Body {
                unix: "exit 3",
                windows: "exit /b 3",
            },
        );
        let outcome = run(&program);
        std::fs::remove_file(program).unwrap();
        assert!(outcome.is_err());
    }

    #[test]
    fn a_program_that_stops_itself_says_why() {
        let stopping = |name, reason: &str| {
            script(
                name,
                Body {
                    unix: &format!("echo 'analysis stopped: {reason}' >&2\nexit 75"),
                    windows: &format!("echo analysis stopped: {reason} 1>&2\r\nexit /b 75"),
                },
            )
        };
        let outcome = |program: PathBuf| {
            let outcome = run(&program);
            std::fs::remove_file(program).unwrap();
            outcome
        };
        assert_eq!(
            outcome(stopping(
                "stopped-memory",
                "it needs more than 6.0 GB of memory"
            )),
            Err(SeparationError::OutOfMemory)
        );
        assert_eq!(
            outcome(stopping(
                "stopped-pressure",
                "the system is running out of memory"
            )),
            Err(SeparationError::OutOfMemory)
        );
        assert_eq!(
            outcome(stopping("stopped-disk", "the system disk is nearly full")),
            Err(SeparationError::DiskFull)
        );
        // Without a reason it is an ordinary failure.
        let silent = script(
            "stopped-silent",
            Body {
                unix: "exit 75",
                windows: "exit /b 75",
            },
        );
        assert!(matches!(outcome(silent), Err(SeparationError::Failed(_))));
    }

    #[test]
    fn only_installed_demucs_models_go_to_the_delivered_program() {
        let directory = tempfile::tempdir().unwrap();
        let models = directory.path().join("models");
        let delivered = directory.path().join("delivered");
        // Graphs come with the program; weights only for those that were fetched.
        for id in ["demucs4", "demucs6"] {
            let graphs = directory.path().join("graphs").join(id);
            std::fs::create_dir_all(&graphs).unwrap();
            std::fs::write(graphs.join("graph.onnx"), b"x").unwrap();
        }
        for id in ["demucs4", "sw6"] {
            std::fs::create_dir_all(models.join(id)).unwrap();
            std::fs::write(models.join(id).join("original.th"), b"x").unwrap();
        }
        let installed = ProgramSeparator::new(Path::new("installed"));
        let chosen = ChosenSeparator::new(
            Some((delivered.as_path(), models.as_path())),
            Some(installed),
        );
        let program = |model| chosen.for_model(model).unwrap().program.clone();

        assert_eq!(program(SplitModel::DemucsFour), delivered);
        assert_eq!(program(SplitModel::DemucsSix), Path::new("installed"));
        assert_eq!(program(SplitModel::RoformerSix), Path::new("installed"));
        let alone = ChosenSeparator::new(Some((delivered.as_path(), models.as_path())), None);
        assert!(alone.for_model(SplitModel::Vocals).is_err());
        assert_eq!(alone.splittable(), [SplitModel::DemucsFour]);
        assert!(!alone.finds_structure());

        // A machine with 8 GiB is not offered RoFormer, by whichever program.
        let small = ChosenSeparator::new(None, Some(ProgramSeparator::new(Path::new("i"))))
            .with_memory(8 << 30);
        assert_eq!(
            small.splittable(),
            [SplitModel::DemucsFour, SplitModel::DemucsSix]
        );
    }

    #[test]
    fn the_chosen_program_gets_the_work_and_says_what_it_can() {
        let directory = tempfile::tempdir().unwrap();
        let written = script(
            "delivered-split",
            Body {
                unix: r#"test "$4" = "--models""#,
                windows: r#"if not "%~4"=="--models" exit /b 1"#,
            },
        );
        let installed = script(
            "installed-work",
            Body {
                unix: "exit 0",
                windows: "exit /b 0",
            },
        );
        // In a folder of its own, since its graphs lie beside it.
        let delivered = directory.path().join(written.file_name().unwrap());
        std::fs::rename(&written, &delivered).unwrap();
        let models = directory.path().join("models");
        std::fs::create_dir_all(models.join("demucs4")).unwrap();
        std::fs::write(models.join("demucs4").join(MODEL_FILE), b"x").unwrap();
        let graphs = delivered.with_file_name("graphs").join("demucs4");
        std::fs::create_dir_all(&graphs).unwrap();
        std::fs::write(graphs.join("graph.onnx"), b"x").unwrap();
        let chosen = ChosenSeparator::new(
            Some((delivered.as_path(), models.as_path())),
            Some(ProgramSeparator::new(&installed)),
        );
        let unused = Path::new("unused");
        let split = |model| chosen.separate(unused, "title", model, unused, &|_| {});

        let by_the_delivered = split(SplitModel::DemucsFour);
        let by_the_installed = split(SplitModel::Vocals);
        let structure = chosen.find_structure(&[("drums", unused)], unused, &|_| {});

        assert!(ChosenSeparator::has_graph(
            &delivered,
            SplitModel::DemucsFour.into()
        ));
        assert!(chosen.finds_structure());
        assert!(ProgramSeparator::new(&installed).finds_structure());
        assert_eq!(chosen.splittable(), SplitModel::ALL);
        std::fs::remove_file(installed).unwrap();
        assert_eq!(by_the_delivered, Ok(()));
        assert_eq!(by_the_installed, Ok(()));
        assert_eq!(structure, Ok(()));
    }

    #[test]
    fn an_installation_splits_with_the_models_that_lie_in_it() {
        let directory = tempfile::tempdir().unwrap();
        let program =
            ProgramSeparator::new(Path::new("installed")).with_installation(directory.path());
        assert!(program.splittable().is_empty());

        for file in [
            "models/htdemucs_v4_6s/htdemucs_fwd.xml",
            "roformer/vocals/model.ckpt",
            "roformer/vocals/config.yaml",
            // Without its configuration a model cannot be loaded.
            "roformer/bs4/model.ckpt",
        ] {
            let path = directory.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }

        assert_eq!(
            program.splittable(),
            [SplitModel::DemucsSix, SplitModel::Vocals]
        );
    }

    #[test]
    fn a_script_goes_before_the_other_arguments() {
        let program = script(
            "interpreter",
            Body {
                unix: r#"test "$1 $2" = "analyze.py unused""#,
                windows: r#"if not "%~1 %~2"=="analyze.py unused" exit /b 1"#,
            },
        );
        let unused = Path::new("unused");
        let outcome = ProgramSeparator::new(&program)
            .with_script(Some(Path::new("analyze.py")))
            .separate(unused, "title", SplitModel::DemucsFour, unused, &|_| {});
        std::fs::remove_file(program).unwrap();
        assert_eq!(outcome, Ok(()));
    }
}
