//! Installs a model: the shipped graph and, built from the original weights file as the
//! recipe shipped with the graph says, `weights.bin` beside it. The original is read as a zip
//! archive of raw numbers; nothing in it is run.

use crate::AnalyzerError;
use half::f16;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Write},
    path::Path,
};
use zip::ZipArchive;

/// The shipped graph.
pub const GRAPH_FILE: &str = "graph.onnx";
/// The weights file as it is downloaded from its source.
pub const ORIGINAL_FILE: &str = veltrunox_core::MODEL_FILE;
const RECIPE_FILE: &str = "recipe.json";
const CONSTANTS_FILE: &str = "constants.bin";
const WEIGHTS_FILE: &str = "weights.bin";

#[derive(Deserialize)]
struct Recipe {
    original_sha256: String,
    pieces: Vec<Piece>,
}

/// One stretch of `weights.bin`.
#[derive(Deserialize)]
struct Piece {
    bytes: usize,
    /// Taken from this entry of the original, in half precision …
    entry: Option<String>,
    /// … or, with this, in single precision …
    #[serde(default)]
    single: bool,
    /// … transposed if it is a matrix of these `[rows, columns]` …
    transpose: Option<[usize; 2]>,
    /// … or else from this offset of the shipped constants.
    constant: Option<usize>,
}

fn broken(detail: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Model(detail.to_string())
}

fn checksum(path: &Path) -> Result<String, AnalyzerError> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut hash = Sha256::new();
    let mut block = vec![0u8; 1 << 20];
    loop {
        let read = reader.read(&mut block)?;
        if read == 0 {
            break;
        }
        hash.update(&block[..read]);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// The numbers as the original stores them, in half or single precision, to single
/// precision, row by row or transposed.
fn converted(
    stored: &[u8],
    single: bool,
    transpose: Option<[usize; 2]>,
) -> Result<Vec<u8>, AnalyzerError> {
    let values: Vec<f32> = if single {
        let numbers = stored.as_chunks::<4>().0.iter();
        numbers.map(|&bytes| f32::from_le_bytes(bytes)).collect()
    } else {
        let numbers = stored.as_chunks::<2>().0.iter();
        numbers
            .map(|&bytes| f16::from_le_bytes(bytes).to_f32())
            .collect()
    };
    let ordered = match transpose {
        None => values,
        Some([rows, columns]) if rows.checked_mul(columns) == Some(values.len()) => (0..columns)
            .flat_map(|column| (0..rows).map(move |row| row * columns + column))
            .map(|at| values[at])
            .collect(),
        Some(_) => return Err(broken("the recipe transposes a matrix of another size")),
    };
    Ok(ordered
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect())
}

fn missing(file: &str) -> AnalyzerError {
    broken(format!("the model is not installed: {file} is missing"))
}

/// Makes the model in `installed` ready to run: it holds the original weights file, and
/// gets the graph of `shipped` and the weights for it. Does nothing if that graph is there
/// with its weights already; another graph, as of a newer program, is installed anew.
pub fn install(shipped: &Path, installed: &Path) -> Result<(), AnalyzerError> {
    install_with(shipped, RECIPE_FILE, installed)
}

/// As `install`, with the recipe of that name among those shipped for one graph.
pub fn install_with(shipped: &Path, recipe: &str, installed: &Path) -> Result<(), AnalyzerError> {
    let original = installed.join(ORIGINAL_FILE);
    if !original.is_file() {
        return Err(missing(ORIGINAL_FILE));
    }
    let graph = std::fs::read(shipped.join(GRAPH_FILE)).map_err(|_| missing(GRAPH_FILE))?;
    let target = installed.join(GRAPH_FILE);
    let weights = installed.join(WEIGHTS_FILE);
    if weights.is_file() && std::fs::read(&target).is_ok_and(|found| found == graph) {
        return Ok(());
    }
    // Until the weights fit it again, no graph is there.
    if target.is_file() {
        std::fs::remove_file(&target)?;
    }
    assemble(shipped, recipe, &original, &weights)?;
    std::fs::write(target, graph)?;
    Ok(())
}

fn assemble(
    shipped: &Path,
    recipe: &str,
    original: &Path,
    target: &Path,
) -> Result<(), AnalyzerError> {
    let recipe = File::open(shipped.join(recipe)).map_err(|_| missing(recipe))?;
    let recipe: Recipe = serde_json::from_reader(BufReader::new(recipe)).map_err(broken)?;
    if checksum(original)? != recipe.original_sha256 {
        return Err(broken(
            "the weights file is not the one the graph was made from",
        ));
    }
    let constants =
        std::fs::read(shipped.join(CONSTANTS_FILE)).map_err(|_| missing(CONSTANTS_FILE))?;
    let mut archive = ZipArchive::new(BufReader::new(File::open(original)?)).map_err(broken)?;
    // Under another name until it is complete.
    let partial = target.with_extension("part");
    let mut output = BufWriter::new(File::create(&partial)?);
    for piece in &recipe.pieces {
        let bytes = match (&piece.entry, piece.constant) {
            (Some(entry), _) => {
                let mut stored = Vec::new();
                archive
                    .by_name(entry)
                    .map_err(broken)?
                    .read_to_end(&mut stored)?;
                converted(&stored, piece.single, piece.transpose)?
            }
            (None, Some(at)) => at
                .checked_add(piece.bytes)
                .and_then(|end| constants.get(at..end))
                .ok_or_else(|| broken("the recipe names a constant out of range"))?
                .to_vec(),
            (None, None) => return Err(broken("the recipe has a piece without a source")),
        };
        if bytes.len() != piece.bytes {
            return Err(broken(
                "a piece of the weights has another size than the recipe says",
            ));
        }
        output.write_all(&bytes)?;
    }
    output
        .into_inner()
        .map_err(|error| error.into_error())?
        .sync_all()?;
    std::fs::rename(partial, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn model(directory: &Path, sum: Option<&str>) {
        std::fs::write(directory.join(GRAPH_FILE), b"graph").unwrap();
        let mut archive = ZipWriter::new(File::create(directory.join(ORIGINAL_FILE)).unwrap());
        archive
            .start_file("m/data/0", SimpleFileOptions::default())
            .unwrap();
        // A 2 × 2 matrix.
        for value in [1.0f32, 2.0, 3.0, 4.0] {
            archive
                .write_all(&f16::from_f32(value).to_le_bytes())
                .unwrap();
        }
        archive.finish().unwrap();
        let sum = sum.map_or_else(
            || checksum(&directory.join(ORIGINAL_FILE)).unwrap(),
            str::to_owned,
        );
        std::fs::write(directory.join(CONSTANTS_FILE), 9.0f32.to_le_bytes()).unwrap();
        let recipe = format!(
            r#"{{"original_sha256":"{sum}","pieces":[
                {{"entry":"m/data/0","transpose":[2,2],"bytes":16}},
                {{"constant":0,"bytes":4}}]}}"#
        );
        std::fs::write(directory.join(RECIPE_FILE), recipe).unwrap();
    }

    #[test]
    fn a_model_gets_the_graph_and_weights_from_the_original_and_the_constants() {
        let shipped = tempfile::tempdir().unwrap();
        let installed = tempfile::tempdir().unwrap();
        model(shipped.path(), None);
        std::fs::rename(
            shipped.path().join(ORIGINAL_FILE),
            installed.path().join(ORIGINAL_FILE),
        )
        .unwrap();

        install(shipped.path(), installed.path()).unwrap();

        let written = std::fs::read(installed.path().join(WEIGHTS_FILE)).unwrap();
        let values: Vec<f32> = written
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| f32::from_le_bytes(bytes))
            .collect();
        assert_eq!(values, [1.0, 3.0, 2.0, 4.0, 9.0]);
        assert_eq!(
            std::fs::read(installed.path().join(GRAPH_FILE)).unwrap(),
            b"graph"
        );

        // A newer graph brings new weights; the same graph leaves them.
        std::fs::write(installed.path().join(WEIGHTS_FILE), b"old").unwrap();
        install(shipped.path(), installed.path()).unwrap();
        assert_eq!(
            std::fs::read(installed.path().join(WEIGHTS_FILE)).unwrap(),
            b"old"
        );
        std::fs::write(shipped.path().join(GRAPH_FILE), b"newer").unwrap();
        install(shipped.path(), installed.path()).unwrap();
        assert_ne!(
            std::fs::read(installed.path().join(WEIGHTS_FILE)).unwrap(),
            b"old"
        );
    }

    #[test]
    fn single_precision_is_taken_as_it_is_or_transposed() {
        let stored: Vec<u8> = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();

        assert_eq!(converted(&stored, true, None).unwrap(), stored);
        let turned: Vec<f32> = converted(&stored, true, Some([2, 3]))
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| f32::from_le_bytes(bytes))
            .collect();
        assert_eq!(turned, [1.0, 4.0, 2.0, 5.0, 3.0, 6.0]);
        assert!(converted(&stored, true, Some([2, 2])).is_err());
    }

    #[test]
    fn another_original_is_refused_and_leaves_no_weights() {
        let directory = tempfile::tempdir().unwrap();
        model(directory.path(), Some("0000"));

        assert!(install(directory.path(), directory.path()).is_err());
        assert!(!directory.path().join(WEIGHTS_FILE).exists());
    }

    #[test]
    fn the_catalogue_offers_the_files_the_recipes_were_made_from() {
        let graphs = Path::new(env!("CARGO_MANIFEST_DIR")).join("graphs");
        let networks = veltrunox_core::model_catalogue()
            .into_iter()
            .filter(|entry| entry.model != veltrunox_core::CatalogueModel::GraphicsCard);
        for entry in networks {
            for (fold, file) in entry.files.iter().enumerate() {
                // One recipe per file; a model of one file has one of the plain name.
                let name = if entry.files.len() == 1 {
                    RECIPE_FILE.to_owned()
                } else {
                    format!("fold{fold}.json")
                };
                let recipe = std::fs::read(graphs.join(entry.model.id()).join(name)).unwrap();
                let recipe: Recipe = serde_json::from_slice(&recipe).unwrap();
                assert_eq!(file.sha256, recipe.original_sha256);
            }
        }
    }

    #[test]
    fn an_empty_directory_is_a_missing_model() {
        let directory = tempfile::tempdir().unwrap();
        let refused = install(directory.path(), directory.path()).unwrap_err();
        assert!(refused.to_string().contains("not installed"));
    }
}
