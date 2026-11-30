//! Builds `weights.bin` for a shipped graph from the original weights file, as the recipe
//! beside the graph says. The original is read as a zip archive of raw numbers; nothing in
//! it is run.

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
pub const ORIGINAL_FILE: &str = "original.th";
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

/// Half precision, as the original stores it, to single precision, row by row or transposed.
fn widened(stored: &[u8], transpose: Option<[usize; 2]>) -> Result<Vec<u8>, AnalyzerError> {
    let values: Vec<f32> = stored
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&bytes| f16::from_le_bytes(bytes).to_f32())
        .collect();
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

/// Writes `weights.bin` into `directory` unless it is there already.
pub fn assemble(directory: &Path) -> Result<(), AnalyzerError> {
    let target = directory.join(WEIGHTS_FILE);
    if target.is_file() {
        return Ok(());
    }
    let missing = |file: &str| broken(format!("the model is not installed: {file} is missing"));
    let original = directory.join(ORIGINAL_FILE);
    if !original.is_file() {
        return Err(missing(ORIGINAL_FILE));
    }
    let recipe = File::open(directory.join(RECIPE_FILE)).map_err(|_| missing(RECIPE_FILE))?;
    let recipe: Recipe = serde_json::from_reader(BufReader::new(recipe)).map_err(broken)?;
    if checksum(&original)? != recipe.original_sha256 {
        return Err(broken(
            "the weights file is not the one the graph was made from",
        ));
    }
    let constants =
        std::fs::read(directory.join(CONSTANTS_FILE)).map_err(|_| missing(CONSTANTS_FILE))?;
    let mut archive = ZipArchive::new(BufReader::new(File::open(&original)?)).map_err(broken)?;
    // Under another name until it is complete.
    let partial = directory.join(format!("{WEIGHTS_FILE}.part"));
    let mut output = BufWriter::new(File::create(&partial)?);
    for piece in &recipe.pieces {
        let bytes = match (&piece.entry, piece.constant) {
            (Some(entry), _) => {
                let mut stored = Vec::new();
                archive
                    .by_name(entry)
                    .map_err(broken)?
                    .read_to_end(&mut stored)?;
                widened(&stored, piece.transpose)?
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
    fn weights_come_from_the_original_and_the_constants() {
        let directory = tempfile::tempdir().unwrap();
        model(directory.path(), None);

        assemble(directory.path()).unwrap();

        let written = std::fs::read(directory.path().join(WEIGHTS_FILE)).unwrap();
        let values: Vec<f32> = written
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| f32::from_le_bytes(bytes))
            .collect();
        assert_eq!(values, [1.0, 3.0, 2.0, 4.0, 9.0]);
    }

    #[test]
    fn another_original_is_refused_and_leaves_no_weights() {
        let directory = tempfile::tempdir().unwrap();
        model(directory.path(), Some("0000"));

        assert!(assemble(directory.path()).is_err());
        assert!(!directory.path().join(WEIGHTS_FILE).exists());
    }

    #[test]
    fn an_empty_directory_is_a_missing_model() {
        let directory = tempfile::tempdir().unwrap();
        let refused = assemble(directory.path()).unwrap_err();
        assert!(refused.to_string().contains("not installed"));
    }
}
