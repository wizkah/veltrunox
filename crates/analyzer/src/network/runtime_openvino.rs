//! Windows and Linux: OpenVINO on the processor reads the exported graph directly. Its
//! libraries, with the ONNX frontend, are found as the system loads libraries.

use super::{WAVE_SHAPE, spectrum_shape};
use crate::AnalyzerError;
use openvino::{CompiledModel, Core, DeviceType, ElementType, InferRequest, Shape, Tensor};
use std::path::Path;

pub struct Runtime {
    request: InferRequest,
    _compiled: CompiledModel,
}

fn failed(error: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Runtime(error.to_string())
}

fn tensor(shape: &[usize], data: &[f32]) -> Result<Tensor, AnalyzerError> {
    let shape: Vec<i64> = shape.iter().map(|&n| n as i64).collect();
    let mut tensor =
        Tensor::new(ElementType::F32, &Shape::new(&shape).map_err(failed)?).map_err(failed)?;
    tensor
        .get_data_mut::<f32>()
        .map_err(failed)?
        .copy_from_slice(data);
    Ok(tensor)
}

impl Runtime {
    pub fn load(graph: &Path) -> Result<Self, AnalyzerError> {
        let graph = graph
            .to_str()
            .ok_or_else(|| AnalyzerError::Model("the path of the model is not text".into()))?;
        let mut core = Core::new().map_err(failed)?;
        // The graph names its weights file itself.
        let model = core.read_model_from_file(graph, "").map_err(failed)?;
        let compiled = core
            .compile_model(&model, DeviceType::CPU)
            .map_err(failed)?;
        Ok(Self {
            request: compiled.create_infer_request().map_err(failed)?,
            _compiled: compiled,
        })
    }

    /// The spectra and the waves the network gives for the normalised inputs.
    pub fn run(
        &mut self,
        x: Vec<f32>,
        xt: Vec<f32>,
    ) -> Result<(Vec<f32>, Vec<f32>), AnalyzerError> {
        let x = tensor(&spectrum_shape(), &x)?;
        let xt = tensor(&WAVE_SHAPE, &xt)?;
        self.request.set_tensor("x", &x).map_err(failed)?;
        self.request.set_tensor("xt", &xt).map_err(failed)?;
        self.request.infer().map_err(failed)?;
        let output = |name: &str| -> Result<Vec<f32>, AnalyzerError> {
            let tensor = self.request.get_tensor(name).map_err(failed)?;
            Ok(tensor.get_data::<f32>().map_err(failed)?.to_vec())
        };
        Ok((output("x_out")?, output("xt_out")?))
    }
}
