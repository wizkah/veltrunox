//! Server configuration: one TOML file replaces all start-up settings.

use serde::Deserialize;
use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

/// Files looked up, in this order, when no path is given: first in the working directory,
/// then where the installer puts it.
pub const DEFAULT_CONFIG_FILES: [&str; 2] = ["veltrunox.toml", "/etc/veltrunox/veltrunox.toml"];

/// Settings of the server; every key is optional and has a default.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Address and port the server listens on.
    pub address: String,
    /// Directory for the database.
    pub data_dir: PathBuf,
    /// Directory whose audio files are imported as recordings at start-up.
    pub media_dir: Option<PathBuf>,
    /// Audio output device by name; the default device if unset.
    pub audio_device: Option<String>,
    /// Browser origin allowed to call the API (for example a Flutter dev server).
    pub allowed_origin: Option<String>,
    /// Directory with a built web app; replaces the one baked into the binary.
    pub web_dir: Option<PathBuf>,
    /// Directory for uploaded audio files; `<data_dir>/media` if unset.
    pub upload_dir: Option<PathBuf>,
    /// Program that analyses recordings into stems; if unset, the one installed in
    /// `<data_dir>/analysis`, if there is one.
    pub analysis_program: Option<PathBuf>,
    /// Largest accepted upload in bytes.
    pub max_upload_bytes: u64,
    /// Largest size of the unpacked cache in `<data_dir>/cache`, in bytes.
    pub cache_limit_bytes: u64,
    /// Transport security of the endpoint.
    pub tls: TlsMode,
    /// Certificate chain (PEM) for `tls = "files"`.
    pub tls_cert_file: Option<PathBuf>,
    /// Private key (PEM) for `tls = "files"`.
    pub tls_key_file: Option<PathBuf>,
}

/// How connections are secured.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TlsMode {
    /// Plain HTTP, for a trusted local network only.
    #[default]
    Off,
    /// A certificate authority the server creates itself.
    LocalCa,
    /// Certificate and key files kept by the operator.
    Files,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            address: "127.0.0.1:8080".to_owned(),
            data_dir: PathBuf::from("data"),
            media_dir: None,
            audio_device: None,
            allowed_origin: None,
            web_dir: None,
            upload_dir: None,
            analysis_program: None,
            max_upload_bytes: 512 << 20,
            cache_limit_bytes: 2 << 30,
            tls: TlsMode::Off,
            tls_cert_file: None,
            tls_key_file: None,
        }
    }
}

/// The analysis program that comes with the server.
const ANALYZER_PROGRAM: &str = if cfg!(windows) {
    "veltrunox-analyzer.exe"
} else {
    "veltrunox-analyzer"
};

/// How the analysis program is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisProgram {
    pub program: PathBuf,
    /// Set if the program is an interpreter.
    pub script: Option<PathBuf>,
}

/// The installer writes `run` last, so it stands for a complete installation.
#[cfg(not(windows))]
fn installed_analysis(directory: &Path) -> Option<AnalysisProgram> {
    let program = directory.join("run");
    program.is_file().then_some(AnalysisProgram {
        program,
        script: None,
    })
}

/// No wrapper on Windows: a batch file would pass the title of a recording through
/// `cmd.exe`. The installer writes the script last, so it stands for a complete installation.
#[cfg(windows)]
fn installed_analysis(directory: &Path) -> Option<AnalysisProgram> {
    let program = directory.join("venv").join("Scripts").join("python.exe");
    let script = directory.join("analyze.py");
    (program.is_file() && script.is_file()).then_some(AnalysisProgram {
        program,
        script: Some(script),
    })
}

#[derive(Debug)]
pub enum ConfigError {
    Read(PathBuf, std::io::Error),
    Parse(PathBuf, toml::de::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, error) => write!(formatter, "cannot read {}: {error}", path.display()),
            Self::Parse(path, error) => write!(formatter, "invalid {}: {error}", path.display()),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Where the stem files of the recordings are kept.
    pub fn stem_directory(&self) -> PathBuf {
        self.data_dir.join("stems")
    }

    /// Where the unpacked tracks are kept; derived data that needs no backup.
    pub fn cache_directory(&self) -> PathBuf {
        self.data_dir.join("cache")
    }

    /// The analysis program to use, if there is one.
    pub fn stem_analysis_program(&self) -> Option<AnalysisProgram> {
        let configured = self.analysis_program.clone();
        configured
            .map(|program| AnalysisProgram {
                program,
                script: None,
            })
            .or_else(|| installed_analysis(&self.analysis_directory()))
    }

    /// Where `tools/analysis` installs its program and models.
    pub fn analysis_directory(&self) -> PathBuf {
        self.data_dir.join("analysis")
    }

    /// Where the models of the delivered analysis program are kept.
    pub fn model_directory(&self) -> PathBuf {
        self.data_dir.join("models")
    }

    /// The analysis program delivered in `program_directory`, if it is there and no other
    /// program was configured to do all the work.
    pub fn delivered_analyzer(&self, program_directory: &Path) -> Option<PathBuf> {
        let program = program_directory.join(ANALYZER_PROGRAM);
        (self.analysis_program.is_none() && program.is_file()).then_some(program)
    }

    pub fn upload_directory(&self) -> PathBuf {
        self.upload_dir
            .clone()
            .unwrap_or_else(|| self.data_dir.join("media"))
    }

    /// Parses TOML text; unknown keys are rejected so typos do not go unnoticed.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// Loads the named file, which must exist. Without a name, the first of
    /// `DEFAULT_CONFIG_FILES` that exists is used; if none does, the defaults apply.
    /// Relative paths inside the file are relative to the working directory.
    pub fn load(explicit_path: Option<&Path>) -> Result<Self, ConfigError> {
        let defaults = DEFAULT_CONFIG_FILES.map(Path::new);
        Self::load_from(explicit_path, &defaults)
    }

    fn load_from(explicit_path: Option<&Path>, defaults: &[&Path]) -> Result<Self, ConfigError> {
        let explicit = explicit_path.as_slice();
        let candidates = if explicit.is_empty() {
            defaults
        } else {
            explicit
        };
        for &path in candidates {
            match fs::read_to_string(path) {
                Ok(text) => {
                    return Self::parse(&text)
                        .map_err(|error| ConfigError::Parse(path.into(), error));
                }
                Err(error)
                    if explicit_path.is_none() && error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(ConfigError::Read(path.into(), error)),
            }
        }
        Ok(Self::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn keys_override_defaults() {
        let config =
            Config::parse("address = \"0.0.0.0:9000\"\naudio_device = \"alsa:x\"").unwrap();
        assert_eq!(config.address, "0.0.0.0:9000");
        assert_eq!(config.audio_device.as_deref(), Some("alsa:x"));
        assert_eq!(config.data_dir, PathBuf::from("data"));
    }

    #[test]
    fn uploads_go_below_the_data_directory_unless_configured() {
        let config = Config::parse("data_dir = \"/srv/v\"").unwrap();
        assert_eq!(config.upload_directory(), PathBuf::from("/srv/v/media"));
        assert_eq!(config.max_upload_bytes, 512 << 20);
        let config = Config::parse("upload_dir = \"/mnt/audio\"\nmax_upload_bytes = 1000").unwrap();
        assert_eq!(config.upload_directory(), PathBuf::from("/mnt/audio"));
        assert_eq!(config.max_upload_bytes, 1000);
    }

    #[test]
    fn the_delivered_analyzer_is_used_unless_another_is_configured() {
        let directory = tempfile::tempdir().unwrap();
        let mut config = Config::default();
        assert_eq!(config.delivered_analyzer(directory.path()), None);

        let program = directory.path().join(ANALYZER_PROGRAM);
        fs::write(&program, b"").unwrap();
        assert_eq!(config.delivered_analyzer(directory.path()), Some(program));

        config.analysis_program = Some(PathBuf::from("mine"));
        assert_eq!(config.delivered_analyzer(directory.path()), None);
    }

    #[test]
    fn an_installed_analysis_program_is_found_in_the_data_directory() {
        let directory = tempfile::tempdir().unwrap();
        let config = Config {
            data_dir: directory.path().to_owned(),
            ..Config::default()
        };
        assert_eq!(config.stem_analysis_program(), None);

        let analysis = directory.path().join("analysis");
        let interpreter = analysis.join("venv").join("Scripts").join("python.exe");
        fs::create_dir_all(analysis.join("venv").join("Scripts")).unwrap();
        for file in [
            analysis.join("run"),
            analysis.join("analyze.py"),
            interpreter.clone(),
        ] {
            fs::write(file, "").unwrap();
        }
        let expected = if cfg!(windows) {
            AnalysisProgram {
                program: interpreter,
                script: Some(analysis.join("analyze.py")),
            }
        } else {
            AnalysisProgram {
                program: analysis.join("run"),
                script: None,
            }
        };
        assert_eq!(config.stem_analysis_program(), Some(expected));
    }

    #[test]
    fn tls_modes_are_named_and_plain_http_is_the_default() {
        assert_eq!(Config::default().tls, TlsMode::Off);
        for (name, mode) in [
            ("off", TlsMode::Off),
            ("local-ca", TlsMode::LocalCa),
            ("files", TlsMode::Files),
        ] {
            let config = Config::parse(&format!("tls = \"{name}\"")).unwrap();
            assert_eq!(config.tls, mode);
        }
        assert!(Config::parse("tls = \"on\"").is_err());
    }

    #[test]
    fn unknown_key_is_rejected() {
        assert!(Config::parse("adress = \"x\"").is_err());
    }

    #[test]
    fn named_file_must_exist() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("missing.toml");
        assert!(matches!(
            Config::load(Some(&missing)),
            Err(ConfigError::Read(..))
        ));
    }

    #[test]
    fn first_existing_default_file_wins_and_none_gives_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let (first, second) = (
            directory.path().join("a.toml"),
            directory.path().join("b.toml"),
        );
        let candidates = [first.as_path(), second.as_path()];
        assert_eq!(
            Config::load_from(None, &candidates).unwrap(),
            Config::default()
        );
        fs::write(&second, "address = \"b\"").unwrap();
        assert_eq!(Config::load_from(None, &candidates).unwrap().address, "b");
        fs::write(&first, "address = \"a\"").unwrap();
        assert_eq!(Config::load_from(None, &candidates).unwrap().address, "a");
    }

    #[test]
    fn named_file_is_loaded() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("server.toml");
        fs::write(&file, "data_dir = \"/var/lib/veltrunox\"").unwrap();
        let config = Config::load(Some(&file)).unwrap();
        assert_eq!(config.data_dir, PathBuf::from("/var/lib/veltrunox"));
    }
}
