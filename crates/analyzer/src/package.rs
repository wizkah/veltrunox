//! Writes a stem package (ADR-015): `manifest.json` and one Ogg Vorbis file per stem, at the
//! sample rate of the recording.

use crate::AnalyzerError;
use crate::audio::{CHANNELS, Stereo};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Write},
    num::{NonZeroU8, NonZeroU32},
    path::Path,
};
use veltrunox_protocol::{
    MANIFEST_FILE, PACKAGE_FORMAT, PackageManifestDto, PackageRecordingDto, PackageStemDto,
};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// About 190 kbit/s for stereo.
const QUALITY: f32 = 0.6;
const BLOCK: usize = 4096;
/// The order in which a package lists the stems.
const ORDER: [&str; 6] = ["drums", "bass", "vocals", "other", "guitar", "piano"];

/// The name of a stem a package can hold.
pub fn stem_name(name: &str) -> Option<&'static str> {
    ORDER.into_iter().find(|&known| known == name)
}

pub struct Stem {
    pub name: &'static str,
    pub signal: Stereo,
}

fn failed(error: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Package(error.to_string())
}

fn ogg(signal: &Stereo, rate: u32) -> Result<Vec<u8>, AnalyzerError> {
    let rate = NonZeroU32::new(rate).ok_or_else(|| failed("no sample rate"))?;
    let channels = NonZeroU8::new(CHANNELS as u8).ok_or_else(|| failed("no channels"))?;
    let mut builder = VorbisEncoderBuilder::new(rate, channels, Vec::new()).map_err(failed)?;
    builder.bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
        target_quality: QUALITY,
    });
    let mut encoder = builder.build().map_err(failed)?;
    // Louder than full scale cannot be stored.
    let clipped: Stereo =
        std::array::from_fn(|channel| signal[channel].iter().map(|v| v.clamp(-1.0, 1.0)).collect());
    for start in (0..clipped[0].len()).step_by(BLOCK) {
        let end = (start + BLOCK).min(clipped[0].len());
        encoder
            .encode_audio_block([&clipped[0][start..end], &clipped[1][start..end]])
            .map_err(failed)?;
    }
    encoder.finish().map_err(failed)
}

/// The SHA-256 of the file, hex encoded, by which a package knows its recording.
fn content_hash(path: &Path) -> Result<String, AnalyzerError> {
    let mut hash = Sha256::new();
    let mut file = File::open(path)?;
    let mut block = vec![0u8; 1 << 16];
    loop {
        let read = io::Read::read(&mut file, &mut block)?;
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

fn position(name: &str) -> usize {
    ORDER
        .iter()
        .position(|known| *known == name)
        .unwrap_or(ORDER.len())
}

/// `report` is told which fraction of the stems is written.
pub fn write(
    target: &Path,
    recording: &Path,
    title: &str,
    model: &str,
    mut stems: Vec<Stem>,
    rate: u32,
    report: &dyn Fn(f32),
) -> Result<(), AnalyzerError> {
    stems.sort_by_key(|stem| position(stem.name));
    let mut writer = ZipWriter::new(File::create(target)?);
    // The audio is compressed already.
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut entries = Vec::new();
    let count = stems.len();
    for (index, stem) in stems.into_iter().enumerate() {
        let file = format!("stems/{}.ogg", stem.name);
        writer.start_file(file.as_str(), options).map_err(failed)?;
        writer.write_all(&ogg(&stem.signal, rate)?)?;
        entries.push(PackageStemDto {
            name: stem.name.to_owned(),
            file,
        });
        report((index + 1) as f32 / count as f32);
    }
    let manifest = PackageManifestDto {
        format_version: PACKAGE_FORMAT,
        recording: PackageRecordingDto {
            content_hash: content_hash(recording)?,
            title: title.to_owned(),
        },
        model: Some(model.to_owned()),
        stems: entries,
        analysis: None,
    };
    writer.start_file(MANIFEST_FILE, options).map_err(failed)?;
    writer.write_all(&serde_json::to_vec(&manifest).map_err(failed)?)?;
    writer.finish().map_err(failed)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use veltrunox_server_adapters::decode_file;
    use zip::ZipArchive;

    #[test]
    fn the_package_names_recording_model_and_stems_in_their_order() {
        let directory = tempfile::tempdir().unwrap();
        let recording = directory.path().join("recording");
        std::fs::write(&recording, b"abc").unwrap();
        let target = directory.path().join("package.zip");
        let wave: Vec<f32> = (0..22_050).map(|n| (n as f32 * 0.05).sin() * 0.4).collect();
        let stems = ["other", "drums", "vocals", "bass"]
            .map(|name| Stem {
                name,
                signal: [wave.clone(), wave.clone()],
            })
            .into();

        write(
            &target,
            &recording,
            "Song",
            "demucs4",
            stems,
            22_050,
            &|_| {},
        )
        .unwrap();

        let mut archive = ZipArchive::new(File::open(&target).unwrap()).unwrap();
        let manifest: PackageManifestDto =
            serde_json::from_reader(archive.by_name(MANIFEST_FILE).unwrap()).unwrap();
        assert_eq!(manifest.format_version, PACKAGE_FORMAT);
        assert_eq!(
            manifest.recording.content_hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(manifest.model.as_deref(), Some("demucs4"));
        let names: Vec<&str> = manifest
            .stems
            .iter()
            .map(|stem| stem.name.as_str())
            .collect();
        assert_eq!(names, ["drums", "bass", "vocals", "other"]);

        // Ogg Vorbis keeps the length, so the stems stay aligned with the recording.
        let mut bytes = Vec::new();
        archive
            .by_name("stems/drums.ogg")
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        let stem = directory.path().join("drums.ogg");
        std::fs::write(&stem, bytes).unwrap();
        let decoded = decode_file(&stem).unwrap();
        assert_eq!((decoded.frames(), decoded.sample_rate()), (22_050, 22_050));
    }
}
