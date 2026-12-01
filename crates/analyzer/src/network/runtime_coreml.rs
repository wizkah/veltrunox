//! macOS: ONNX Runtime with CoreML restricted to the processor. A Mac on which CoreML cannot
//! be used does not separate; there is no less accurate way instead (ADR-018).
//! `ORT_DYLIB_PATH` names the library of ONNX Runtime.

use super::{WAVE_SHAPE, spectrum_shape};
use crate::AnalyzerError;
use ort::{ep, session::Session, value::Tensor};
use std::path::{Path, PathBuf};

/// Beside the graph: where CoreML keeps the network it compiles.
const COMPILED: &str = "coreml";

/// Hundreds of megabytes. Left to itself CoreML writes them to the temporary directory of
/// the system, where a run that is stopped leaves them for good. Here the next run of the
/// model removes what such a run left.
struct Compiled(PathBuf);

impl Compiled {
    fn beside(graph: &Path) -> Result<Self, AnalyzerError> {
        let compiled = Self(graph.with_file_name(COMPILED));
        compiled.remove()?;
        Ok(compiled)
    }

    fn remove(&self) -> std::io::Result<()> {
        match std::fs::remove_dir_all(&self.0) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

impl Drop for Compiled {
    fn drop(&mut self) {
        // The next run removes it otherwise.
        let _ = self.remove();
    }
}

pub struct Runtime {
    session: Session,
    // After the session, which uses the files.
    _compiled: Compiled,
}

fn failed(error: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Runtime(error.to_string())
}

fn without_core_ml(error: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Runtime(format!(
        "this Mac cannot separate recordings, CoreML is not usable: {error}"
    ))
}

impl Runtime {
    pub fn load(graph: &Path) -> Result<Self, AnalyzerError> {
        let compiled = Compiled::beside(graph)?;
        let core_ml = ep::CoreML::default()
            .with_model_format(ep::coreml::ModelFormat::MLProgram)
            .with_compute_units(ep::coreml::ComputeUnits::CPUOnly)
            .with_model_cache_dir(compiled.0.display())
            .build()
            .error_on_failure();
        let environment = ort::init().build().map_err(failed)?;
        let session = Session::builder(&environment)
            .map_err(failed)?
            .with_execution_providers([core_ml])
            .map_err(without_core_ml)?
            .commit_from_file(graph)
            .map_err(without_core_ml)?;
        Ok(Self {
            session,
            _compiled: compiled,
        })
    }

    /// The spectra and the waves the network gives for the normalised inputs.
    pub fn run(
        &mut self,
        x: Vec<f32>,
        xt: Vec<f32>,
    ) -> Result<(Vec<f32>, Vec<f32>), AnalyzerError> {
        let results = self
            .session
            .run(ort::inputs![
                "x" => Tensor::from_array((spectrum_shape(), x)).map_err(failed)?,
                "xt" => Tensor::from_array((WAVE_SHAPE, xt)).map_err(failed)?,
            ])
            .map_err(failed)?;
        let (_, spectra) = results["x_out"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        let (_, waves) = results["xt_out"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        Ok((spectra.to_vec(), waves.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_stopped_run_compiled_is_removed_before_and_after_the_next() {
        let directory = tempfile::tempdir().unwrap();
        let left = directory.path().join(COMPILED);
        std::fs::create_dir_all(left.join("model")).unwrap();

        let compiled = Compiled::beside(&directory.path().join("graph.onnx")).unwrap();
        assert!(!left.exists());

        std::fs::create_dir(&left).unwrap();
        drop(compiled);
        assert!(!left.exists());
    }
}
