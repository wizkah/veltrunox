//! The recording as the models take it, and back to its own rate: decoded with the decoder
//! of the playback and resampled here (ADR-018).

use crate::AnalyzerError;
use rubato::{
    Fft, FixedSync, Resampler, WindowFunction, audioadapter_buffers::direct::InterleavedSlice,
};
use std::path::Path;
use veltrunox_server_adapters::decode_file;

pub const CHANNELS: usize = 2;
/// The rate of the models.
pub const MODEL_RATE: u32 = 44_100;
/// Frames the resampler works on at once, about. Small blocks keep its filter as close to
/// the one of ffmpeg as the comparison of ADR-018 asks.
const CHUNK: usize = 256;

/// One signal per channel.
pub type Stereo = [Vec<f32>; CHANNELS];

/// A decoded recording at its own rate.
pub struct Recording {
    pub signal: Stereo,
    pub rate: u32,
}

/// Mono is doubled and channels beyond the second are dropped, as for playback.
pub fn decoded(path: &Path) -> Result<Recording, AnalyzerError> {
    let pcm = decode_file(path).map_err(|error| AnalyzerError::Audio(error.to_string()))?;
    let rate = pcm.sample_rate();
    Ok(Recording {
        signal: deinterleaved(pcm.samples()),
        rate,
    })
}

fn deinterleaved(samples: &[f32]) -> Stereo {
    std::array::from_fn(|channel| {
        samples
            .iter()
            .skip(channel)
            .step_by(CHANNELS)
            .copied()
            .collect()
    })
}

/// The signal at another rate, `length` frames long and without a delay.
pub fn resampled(
    signal: &Stereo,
    from: u32,
    to: u32,
    length: usize,
) -> Result<Stereo, AnalyzerError> {
    if from == to {
        return Ok(std::array::from_fn(|channel| {
            exactly(signal[channel].clone(), length)
        }));
    }
    let failed = |error: &dyn std::fmt::Display| AnalyzerError::Audio(error.to_string());
    let frames = signal[0].len();
    let interleaved: Vec<f32> = signal[0]
        .iter()
        .zip(&signal[1])
        .flat_map(|(&left, &right)| [left, right])
        .collect();
    let input = InterleavedSlice::new(&interleaved, CHANNELS, frames).map_err(|e| failed(&e))?;
    let mut resampler = Fft::<f32>::new_custom(
        from as usize,
        to as usize,
        chunk_for(from, to),
        1,
        CHANNELS,
        WindowFunction::BlackmanHarris2,
        FixedSync::Input,
    )
    .map_err(|e| failed(&e))?;
    // Takes the delay of the resampler off.
    let output = resampler
        .process_all(&input, frames, None)
        .map_err(|e| failed(&e))?;
    let found = deinterleaved(&output.take_data());
    Ok(found.map(|channel| exactly(channel, length)))
}

/// An even number of the smallest blocks of the two rates: the delay of the resampler is
/// half of a block of the output and has to be whole frames, or it cannot be taken off.
fn chunk_for(from: u32, to: u32) -> usize {
    let (mut a, mut b) = (from, to);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let smallest = (from / a.max(1)) as usize;
    smallest * 2 * CHUNK.div_ceil(2 * smallest)
}

/// Cut or filled with silence to `length`.
fn exactly(mut signal: Vec<f32>, length: usize) -> Vec<f32> {
    signal.resize(length, 0.0);
    signal
}

/// Frames a recording of `frames` frames at `from` has at `to`.
pub fn frames_at(frames: usize, from: u32, to: u32) -> usize {
    (frames as u64 * u64::from(to)).div_ceil(u64::from(from)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frames: usize) -> Stereo {
        let wave: Vec<f32> = (0..frames)
            .map(|n| (n as f32 / rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5)
            .collect();
        [wave.clone(), wave]
    }

    #[test]
    fn resampling_keeps_length_and_timing() {
        // Down and up, with ratios whose smallest blocks are odd and even.
        for (from, to) in [
            (48_000, 44_100),
            (96_000, 44_100),
            (44_100, 48_000),
            (22_050, 44_100),
        ] {
            let frames = frames_at(from as usize, from, to);
            let found = resampled(&tone(from, from as usize), from, to, frames).unwrap();
            let wanted = tone(to, frames);

            assert_eq!(found[0].len(), to as usize);
            // Away from the ends half a frame of delay would already exceed this.
            let middle = 2_000..to as usize - 2_000;
            let largest = found[0][middle.clone()]
                .iter()
                .zip(&wanted[0][middle])
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(largest < 0.002, "{from} to {to}: {largest}");
        }
    }

    #[test]
    fn the_same_rate_changes_nothing() {
        let signal = tone(MODEL_RATE, 100);
        assert_eq!(
            resampled(&signal, MODEL_RATE, MODEL_RATE, 100).unwrap(),
            signal
        );
    }
}
