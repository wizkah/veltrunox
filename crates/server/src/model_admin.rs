//! Models of the analysis on the command line (ADR-018), on the machine that holds the data
//! and without a running server.
//!
//! Whoever may run this has the data directory in reach, so it acts as an admin.

use crate::cli::ModelCommand;
use std::{
    io::{self, BufRead, Write},
    sync::Arc,
    sync::atomic::AtomicBool,
    thread,
};
use veltrunox_core::{CatalogueModel, ModelEntry, ModelTerms};
use veltrunox_server_adapters::ModelFiles;
use veltrunox_server_app::{Download, DownloadFailure, ModelError, ModelService, ModelState};

/// How often the progress of a download is written, in percent.
const PROGRESS_STEP: u64 = 10;

#[derive(Debug, thiserror::Error)]
pub enum AdminError {
    #[error("this installation has no analysis program that uses downloaded models")]
    Unavailable,
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("the download failed: {0}")]
    Download(&'static str),
    #[error("cannot write the output: {0}")]
    Output(#[from] io::Error),
}

/// What one command works with.
pub struct Context<'a> {
    /// The models that can be downloaded; none where no program could use them.
    pub entries: Vec<ModelEntry>,
    pub files: Arc<ModelFiles>,
    /// Answers the question before a download.
    pub input: &'a mut dyn BufRead,
    pub output: &'a mut dyn Write,
    /// Called when a download starts; the flag it returns is set to give the download up.
    pub interrupt: &'a dyn Fn() -> Arc<AtomicBool>,
}

/// Executes one command and reports what it did.
pub fn run(context: Context<'_>, command: &ModelCommand) -> Result<(), AdminError> {
    if context.entries.is_empty() {
        return Err(AdminError::Unavailable);
    }
    let service = ModelService::new(context.entries.clone(), context.files.clone());
    match command {
        ModelCommand::List => list(&service, context.output),
        ModelCommand::Download { model, confirmed } => {
            download(&service, context, *model, *confirmed)
        }
        ModelCommand::Delete { model } => {
            // A running server is not asked; it notices the deletion when it next looks.
            service.delete(*model, false)?;
            writeln!(context.output, "deleted {}", model.id())?;
            Ok(())
        }
    }
}

fn list(service: &ModelService, output: &mut dyn Write) -> Result<(), AdminError> {
    for status in service.list() {
        let state = if status.state == ModelState::Installed {
            "installed"
        } else {
            "not installed"
        };
        writeln!(
            output,
            "{:<10}{:>10}  {state}\n          source: {}\n          terms:  {}",
            status.entry.model.id(),
            megabytes(status.entry.bytes()),
            status.entry.url,
            terms(status.entry.terms),
        )?;
    }
    Ok(())
}

fn download(
    service: &ModelService,
    context: Context<'_>,
    model: CatalogueModel,
    confirmed: bool,
) -> Result<(), AdminError> {
    let Context {
        files,
        input,
        output,
        interrupt,
        ..
    } = context;
    let download = service.start(model)?;
    let entry = &download.entry;
    writeln!(
        output,
        "{}: {} from {}\nterms: {}\nObserving them is your matter.",
        model.id(),
        megabytes(entry.bytes()),
        entry.url,
        terms(entry.terms),
    )?;
    if !confirmed && !agreed(input, output)? {
        writeln!(output, "nothing downloaded")?;
        return Ok(());
    }
    let download = Download {
        cancelled: interrupt(),
        ..download
    };
    fetch(&files, &download, output)?;
    writeln!(output, "installed {}", model.id())?;
    Ok(())
}

fn agreed(input: &mut dyn BufRead, output: &mut dyn Write) -> io::Result<bool> {
    write!(output, "Download? [y/N] ")?;
    output.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

/// Fetches on a thread of its own and writes how far it is.
fn fetch(
    files: &ModelFiles,
    download: &Download,
    output: &mut dyn Write,
) -> Result<(), AdminError> {
    let (sender, progress) = std::sync::mpsc::channel();
    let total = download.entry.bytes().max(1);
    let outcome = thread::scope(|scope| {
        let fetching = scope.spawn(move || {
            files.fetch(download, &|received| {
                // Nobody listens only if writing the output failed.
                let _ = sender.send(received);
            })
        });
        let mut next = PROGRESS_STEP;
        for received in progress {
            let percent = received.saturating_mul(100) / total;
            if percent >= next {
                let _ = writeln!(output, "{percent} %");
                next = percent - percent % PROGRESS_STEP + PROGRESS_STEP;
            }
        }
        fetching.join()
    });
    match outcome {
        Ok(Ok(())) => Ok(()),
        Ok(Err(failure)) => Err(AdminError::Download(failure_text(failure))),
        Err(_) => Err(AdminError::Download("it ended unexpectedly")),
    }
}

fn failure_text(failure: DownloadFailure) -> &'static str {
    match failure {
        DownloadFailure::Network => "the source could not be reached or broke off",
        DownloadFailure::Checksum => "what arrived is not the expected file",
        DownloadFailure::Storage => "it could not be written",
        DownloadFailure::Cancelled => "cancelled",
    }
}

fn terms(terms: ModelTerms) -> &'static str {
    match terms {
        ModelTerms::ResearchOnly => {
            "the author states the weights to be for scientific purposes only"
        }
        ModelTerms::NotStated => "the source states none",
        ModelTerms::Unknown => "unknown; the source is a copy of an original that is gone",
        ModelTerms::Mit => "MIT License",
        ModelTerms::Apache => "Apache License 2.0",
        ModelTerms::Nvidia => "NVIDIA's own terms for its libraries; ONNX Runtime: MIT",
        ModelTerms::CcByNcSa => "CC BY-NC-SA 4.0, no commercial use",
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use veltrunox_core::{SplitModel, model_catalogue};

    fn run_in(
        directory: &std::path::Path,
        entries: Vec<ModelEntry>,
        command: &ModelCommand,
        answer: &str,
    ) -> (Result<(), AdminError>, String) {
        let mut output = Vec::new();
        let result = run(
            Context {
                entries,
                files: Arc::new(ModelFiles::new(directory)),
                input: &mut answer.as_bytes(),
                output: &mut output,
                interrupt: &Arc::default,
            },
            command,
        );
        (result, String::from_utf8(output).unwrap())
    }

    fn install(directory: &std::path::Path) {
        let folder = directory.join("demucs4");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(veltrunox_server_adapters::MODEL_FILE), b"x").unwrap();
    }

    #[test]
    fn the_list_names_size_state_and_terms() {
        let directory = tempfile::tempdir().unwrap();
        install(directory.path());

        let (result, output) = run_in(directory.path(), model_catalogue(), &ModelCommand::List, "");

        result.unwrap();
        assert!(output.contains("demucs4      84.1 MB  installed"));
        assert!(output.contains("demucs6      55.0 MB  not installed"));
        assert!(output.contains("scientific purposes only"));
    }

    #[test]
    fn nothing_is_downloaded_without_agreement() {
        let directory = tempfile::tempdir().unwrap();
        let command = ModelCommand::Download {
            model: CatalogueModel::Split(SplitModel::DemucsFour),
            confirmed: false,
        };

        let (result, output) = run_in(directory.path(), model_catalogue(), &command, "\n");

        result.unwrap();
        assert!(output.contains("84.1 MB"));
        assert!(output.contains("nothing downloaded"));
        assert!(!directory.path().join("demucs4").exists());
    }

    #[test]
    fn a_model_is_deleted_with_its_folder() {
        let directory = tempfile::tempdir().unwrap();
        install(directory.path());
        let command = ModelCommand::Delete {
            model: CatalogueModel::Split(SplitModel::DemucsFour),
        };

        let (result, _) = run_in(directory.path(), model_catalogue(), &command, "");

        result.unwrap();
        assert!(!directory.path().join("demucs4").exists());
    }

    /// A source with one file, and the catalogue entry that points to it.
    async fn source(file: &str) -> Vec<ModelEntry> {
        const CONTENT: &[u8] = b"stands for weights";
        let routes = axum::Router::new().route("/model", axum::routing::get(|| async { CONTENT }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        let mut entry = model_catalogue().remove(0);
        entry.url = format!("http://{address}/{file}");
        entry.files[0].url = entry.url.clone();
        entry.files[0].bytes = CONTENT.len() as u64;
        entry.files[0].sha256 =
            "e9316ef7f253a7858736a2a2f2b1d77820f89fae2edaac12f9e9323b039d73a3".to_owned();
        vec![entry]
    }

    const DOWNLOAD: ModelCommand = ModelCommand::Download {
        model: CatalogueModel::Split(SplitModel::DemucsFour),
        confirmed: false,
    };

    #[tokio::test(flavor = "multi_thread")]
    async fn an_agreed_download_shows_its_progress_and_installs_the_model() {
        let directory = tempfile::tempdir().unwrap();
        let entries = source("model").await;
        let path = directory.path().to_owned();

        let (result, output) =
            tokio::task::spawn_blocking(move || run_in(&path, entries, &DOWNLOAD, "y\n"))
                .await
                .unwrap();

        result.unwrap();
        assert!(output.contains("100 %"), "{output}");
        assert!(output.contains("installed demucs4"));
        assert!(
            directory
                .path()
                .join("demucs4")
                .join(veltrunox_server_adapters::MODEL_FILE)
                .is_file()
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_download_that_fails_says_why_and_leaves_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let entries = source("nothing").await;
        let path = directory.path().to_owned();

        let (result, _) =
            tokio::task::spawn_blocking(move || run_in(&path, entries, &DOWNLOAD, "yes\n"))
                .await
                .unwrap();

        let refused = result.unwrap_err().to_string();
        assert!(refused.contains("could not be reached"), "{refused}");
        assert!(!directory.path().join("demucs4").exists());
    }

    #[test]
    fn every_failure_is_told_in_words() {
        for failure in [
            DownloadFailure::Network,
            DownloadFailure::Checksum,
            DownloadFailure::Storage,
            DownloadFailure::Cancelled,
        ] {
            assert!(!failure_text(failure).is_empty());
        }
    }

    #[test]
    fn without_a_program_that_uses_them_there_are_no_models() {
        let directory = tempfile::tempdir().unwrap();
        let (result, _) = run_in(directory.path(), Vec::new(), &ModelCommand::List, "");
        assert!(matches!(result, Err(AdminError::Unavailable)));
    }
}
