//! Where the engine reads its audio (ADR-016): frames of all tracks of one recording, which
//! may not all be there yet. Reading never waits, allocates or locks.

use std::sync::Arc;
use veltrunox_core::MAX_STEMS;

pub(super) const CHANNELS: usize = 2;

/// What the engine is about to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hints {
    /// The next frame to play.
    pub playhead: usize,
    /// The range that wraps, as start and end frame.
    pub looping: Option<(usize, usize)>,
    /// Where the last scrub piece starts.
    pub scrub: Option<usize>,
}

/// One recording and its stems, aligned frame by frame.
pub trait FrameSource: Send {
    fn sample_rate(&self) -> u32;

    /// Length of the original recording.
    fn frames(&self) -> usize;

    fn stem_count(&self) -> usize;

    /// Whether all tracks of the frame can be read now. Beyond the end there is nothing
    /// to wait for, so it holds.
    fn holds(&self, index: usize) -> bool;

    /// A frame that is held, of a stem (`Some`) or the original; silence beyond the end.
    fn frame(&self, stem: Option<usize>, index: usize) -> [f32; CHANNELS];

    /// Takes in what has arrived and learns what is read next.
    fn refresh(&mut self, _hints: Hints) {}

    /// Playback had to wait in the middle of the audio.
    fn ran_dry(&mut self) {}
}

/// A decoded recording: interleaved stereo `f32`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    samples: Vec<f32>,
    sample_rate: u32,
}

impl Pcm {
    /// `samples` is interleaved stereo; a trailing odd sample is dropped.
    pub fn new(mut samples: Vec<f32>, sample_rate: u32) -> Self {
        samples.truncate(samples.len() / CHANNELS * CHANNELS);
        Self {
            samples,
            sample_rate,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / CHANNELS
    }

    /// Interleaved stereo.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Both channels averaged into one.
    pub fn mono(&self) -> Vec<f32> {
        self.samples
            .as_chunks::<CHANNELS>()
            .0
            .iter()
            .map(|frame| frame.iter().sum::<f32>() / CHANNELS as f32)
            .collect()
    }

    /// Length in milliseconds.
    pub fn duration_ms(&self) -> u64 {
        self.frames() as u64 * 1_000 / u64::from(self.sample_rate)
    }
}

/// The whole audio in memory.
pub struct MemorySource {
    original: Arc<Pcm>,
    stems: Vec<Arc<Pcm>>,
}

impl MemorySource {
    pub fn new(original: Arc<Pcm>) -> Self {
        Self {
            original,
            stems: Vec::new(),
        }
    }

    /// Adds the stems of the recording. Those beyond `MAX_STEMS` are ignored; stems of
    /// another sample rate would play at the wrong speed and are dropped.
    pub fn with_stems(mut self, mut stems: Vec<Arc<Pcm>>) -> Self {
        let rate = self.original.sample_rate();
        if stems.iter().any(|stem| stem.sample_rate() != rate) {
            stems.clear();
        }
        stems.truncate(MAX_STEMS);
        self.stems = stems;
        self
    }
}

impl FrameSource for MemorySource {
    fn sample_rate(&self) -> u32 {
        self.original.sample_rate()
    }

    fn frames(&self) -> usize {
        self.original.frames()
    }

    fn stem_count(&self) -> usize {
        self.stems.len()
    }

    fn holds(&self, _index: usize) -> bool {
        true
    }

    fn frame(&self, stem: Option<usize>, index: usize) -> [f32; CHANNELS] {
        let track = match stem {
            Some(stem) => self.stems.get(stem),
            None => Some(&self.original),
        };
        let at = index * CHANNELS;
        match track.and_then(|pcm| pcm.samples.get(at..at + CHANNELS)) {
            Some(samples) => [samples[0], samples[1]],
            None => [0.0; CHANNELS],
        }
    }
}

impl From<MemorySource> for Box<dyn FrameSource> {
    fn from(source: MemorySource) -> Self {
        Box::new(source)
    }
}

impl From<Arc<Pcm>> for Box<dyn FrameSource> {
    fn from(original: Arc<Pcm>) -> Self {
        Box::new(MemorySource::new(original))
    }
}
