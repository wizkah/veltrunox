//! The server inside the desktop app.

use crate::host_api::{LocalHost, SharingChoice, SharingInfo, SharingProblem};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};
use veltrunox_server::embedded::{Embedded, Places, SharingError, SharingSettings, SharingStatus};

static HOST: Mutex<Option<Embedded>> = Mutex::new(None);

fn running() -> MutexGuard<'static, Option<Embedded>> {
    HOST.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start() -> Result<LocalHost, String> {
    let mut host = running();
    if host.is_none() {
        *host = Some(Embedded::start(places()?).map_err(|error| error.to_string())?);
    }
    host.as_ref()
        .map(|host| LocalHost {
            url: host.local_url().to_owned(),
            owner_token: host.owner_token().to_owned(),
        })
        .ok_or_else(|| "the server did not start".to_owned())
}

pub fn info() -> Result<SharingInfo, SharingProblem> {
    running()
        .as_ref()
        .map(|host| info_of(host.status()))
        .ok_or_else(not_started)
}

pub fn apply(choice: SharingChoice) -> Result<SharingInfo, SharingProblem> {
    let mut host = running();
    let host = host.as_mut().ok_or_else(not_started)?;
    host.apply(SharingSettings {
        enabled: choice.enabled,
        port: choice.port,
        https: choice.https,
    })
    .map(info_of)
    .map_err(problem_of)
}

/// The data of the app, and the web app delivered with it. Both can be
/// redirected for development and tests.
fn places() -> Result<Places, String> {
    let data_dir = std::env::var_os("VELTRUNOX_DATA_DIR")
        .map(PathBuf::from)
        .or_else(default_data_directory)
        .ok_or("no directory for the data of the application")?;
    Ok(Places {
        data_dir,
        web_dir: web_directory(),
        network_discovery: true,
    })
}

#[cfg(not(windows))]
fn default_data_directory() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support/Veltrunox"))
}

/// The local, not the roaming profile: the library of recordings is large.
#[cfg(windows)]
fn default_data_directory() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|data| PathBuf::from(data).join("Veltrunox"))
}

fn web_directory() -> Option<PathBuf> {
    let directory = std::env::var_os("VELTRUNOX_WEB_DIR")
        .map(PathBuf::from)
        .or_else(|| bundled_web_directory(&std::env::current_exe().ok()?))?;
    directory.join("index.html").is_file().then_some(directory)
}

/// `<bundle>/Contents/MacOS/<program>` has it in `Contents/Resources`.
#[cfg(not(windows))]
fn bundled_web_directory(program: &Path) -> Option<PathBuf> {
    Some(program.parent()?.parent()?.join("Resources/web"))
}

#[cfg(windows)]
fn bundled_web_directory(program: &Path) -> Option<PathBuf> {
    Some(program.parent()?.join("web"))
}

fn not_started() -> SharingProblem {
    SharingProblem::Failed {
        detail: "the server is not running".to_owned(),
    }
}

fn info_of(status: SharingStatus) -> SharingInfo {
    SharingInfo {
        choice: SharingChoice {
            enabled: status.settings.enabled,
            port: status.settings.port,
            https: status.settings.https,
        },
        urls: status.urls,
        problem: status.failure.map(problem_of),
        has_web_app: status.has_web_app,
    }
}

fn problem_of(error: SharingError) -> SharingProblem {
    match error {
        SharingError::NoAccess => SharingProblem::NoAccess,
        SharingError::PortInUse => SharingProblem::PortInUse,
        SharingError::Failed(detail) => SharingProblem::Failed { detail },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_application_has_a_data_directory_of_its_own() {
        assert!(default_data_directory().unwrap().ends_with("Veltrunox"));
        assert!(places().is_ok());
    }

    #[test]
    fn the_web_app_is_looked_for_where_the_build_puts_it() {
        let bundle = Path::new("bundle");
        let (program, expected) = if cfg!(windows) {
            (bundle.join("Veltrunox.exe"), bundle.join("web"))
        } else {
            let contents = bundle.join("Contents");
            (
                contents.join("MacOS").join("Veltrunox"),
                contents.join("Resources").join("web"),
            )
        };
        assert_eq!(bundled_web_directory(&program), Some(expected));
    }
}
