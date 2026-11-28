//! Gives playback the audio of a recording (ADR-016): from memory, or for stems and for very
//! large recordings from the unpacked cache. What is not there yet is unpacked on a thread of
//! its own; stems are prepared while the original already plays from memory.

use super::decode::decode_within;
use super::memory;
use super::output::AudioFiles;
use super::player::Audio;
use super::source::{MemorySource, Pcm};
use super::stream::StreamSource;
use crate::hooks::AudioHooks;
use crate::hub::{Preparation, PreparationState};
use crate::paced::CardUse;
use crate::unpacked::{Source, Unpacked, sources_of};
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use veltrunox_core::{Millis, RecordingId};

struct Request {
    id: RecordingId,
    sources: Vec<Source>,
}

pub(super) struct Loader {
    files: AudioFiles,
    hooks: AudioHooks,
    requests: mpsc::Sender<Request>,
    /// Per request the recording, and the tracks asked for if they could not be unpacked.
    finished: mpsc::Receiver<(RecordingId, Option<Vec<String>>)>,
    /// Being unpacked, and what could not be: neither is asked for again. A failure is
    /// forgotten once another recording is loaded.
    waiting: HashSet<RecordingId>,
    failed: HashSet<(RecordingId, Vec<String>)>,
    /// The recording asked for last; clients only hear about its preparation.
    current: Arc<AtomicU64>,
    /// The recording whose audio is incomplete until something is unpacked.
    awaited: Option<RecordingId>,
    /// Bytes of the audio last given from memory.
    held: u64,
    streaming: bool,
    /// The bytes a recording may take in memory, given what is held already.
    budget: fn(u64) -> u64,
}

impl Loader {
    /// `ready` is called when something requested has been unpacked or has failed.
    pub(super) fn start(
        files: AudioFiles,
        hooks: AudioHooks,
        ready: impl Fn(RecordingId) + Send + 'static,
    ) -> Self {
        let (requests, incoming) = mpsc::channel::<Request>();
        let (done, finished) = mpsc::channel();
        let current = Arc::new(AtomicU64::new(0));
        let unpacking = files.cache.clone();
        let progress = hooks.clone();
        let shown = current.clone();
        thread::spawn(move || {
            for request in incoming {
                let tell = |state| {
                    if shown.load(Ordering::Relaxed) == request.id.value() {
                        progress.preparation(Preparation {
                            recording: request.id,
                            state,
                        });
                    }
                };
                tell(PreparationState::Running(0));
                let outcome = unpacking.ensure_reporting(&request.sources, &|percent| {
                    tell(PreparationState::Running(percent));
                });
                tell(match &outcome {
                    Ok(_) => PreparationState::Done,
                    Err(error) => PreparationState::Failed(error.code()),
                });
                if let Err(error) = &outcome {
                    eprintln!("recording {}: {error}", request.id);
                }
                let failed = outcome.is_err().then(|| hashes_of(&request.sources));
                let _ = done.send((request.id, failed));
                ready(request.id);
            }
        });
        Self {
            files,
            hooks,
            requests,
            finished,
            waiting: HashSet::new(),
            failed: HashSet::new(),
            current,
            awaited: None,
            held: 0,
            streaming: false,
            budget: memory::budget,
        }
    }

    /// Whether the audio last given should be loaded again now that something is unpacked.
    pub(super) fn awaits(&self, id: RecordingId) -> bool {
        self.awaited == Some(id)
    }

    pub(super) fn card(&self) -> CardUse {
        self.files.cache.card()
    }

    /// Whether the audio last given is read from the card.
    pub(super) fn streaming(&self) -> bool {
        self.streaming
    }

    /// The audio as far as it is ready; `None` while even the original is not.
    pub(super) fn load(&mut self, id: RecordingId, with_stems: bool) -> Option<Audio> {
        self.streaming = false;
        self.awaited = None;
        self.current.store(id.value(), Ordering::Relaxed);
        let sources = sources_of(&*self.files.media, &*self.files.stems, id)
            .map_err(|error| eprintln!("recording {id}: {error}"))
            .ok()?;
        let original = sources.first()?;
        let hashes = hashes_of(&sources);
        self.note_finished();
        self.failed.retain(|(failed, _)| *failed == id);
        // What is played is not removed to make room.
        self.files.cache.pin(hashes.clone());
        let found: Vec<Option<Unpacked>> = hashes
            .iter()
            .map(|hash| self.files.cache.find(hash))
            .collect();
        let has_stems = sources.len() > 1;
        let complete = found.iter().all(Option::is_some);
        if complete {
            // Clears what an earlier try may have left.
            self.tell(id, PreparationState::Done);
        } else if has_stems && !self.failed.contains(&(id, hashes)) {
            // Said before decoding, so that stems are not offered meanwhile.
            self.tell(id, PreparationState::Running(0));
        }
        if !(with_stems && has_stems && complete)
            && let Some(audio) = self.decode(id, &original.path)?
        {
            if !has_stems {
                // Nothing is missing to play it.
                self.tell(id, PreparationState::Done);
            } else if !complete {
                self.request(id, &sources);
                self.awaited = with_stems.then_some(id);
            }
            return Some(audio);
        }
        self.held = 0;
        let original_there = found.first().is_some_and(Option::is_some);
        let wanted = if with_stems { found.len() } else { 1 };
        if !original_there {
            // The original first: it is what is waited for.
            self.request(id, &sources[..1]);
        } else if !complete {
            self.request(id, &sources);
        }
        if found[..wanted].iter().any(Option::is_none) {
            self.awaited = Some(id);
        }
        let audio = self.open(id, &found[..wanted]);
        self.streaming = audio.is_some();
        audio
    }

    /// The recording from memory; `Some(None)` if it is too large for that.
    fn decode(&mut self, id: RecordingId, path: &Path) -> Option<Option<Audio>> {
        let decoded = decode_within(path, (self.budget)(self.held))
            .map_err(|error| eprintln!("recording {id} ({}): {error}", path.display()))
            .ok()?;
        Some(decoded.map(|pcm| self.keep(id, pcm)))
    }

    fn keep(&mut self, id: RecordingId, pcm: Pcm) -> Audio {
        self.held = (pcm.frames() * 2 * size_of::<f32>()) as u64;
        self.hooks
            .recording_length(id, Millis::new(pcm.duration_ms()));
        Box::new(MemorySource::new(Arc::new(pcm)))
    }

    fn tell(&self, id: RecordingId, state: PreparationState) {
        self.hooks.preparation(Preparation {
            recording: id,
            state,
        });
    }

    fn request(&mut self, id: RecordingId, sources: &[Source]) {
        if !self.failed.contains(&(id, hashes_of(sources))) && self.waiting.insert(id) {
            let _ = self.requests.send(Request {
                id,
                sources: sources.to_vec(),
            });
        }
    }

    fn note_finished(&mut self) {
        while let Ok((id, failed)) = self.finished.try_recv() {
            self.waiting.remove(&id);
            self.failed.extend(failed.map(|hashes| (id, hashes)));
        }
    }

    /// Opens the original with all stems, or without them as long as one is missing.
    fn open(&self, id: RecordingId, found: &[Option<Unpacked>]) -> Option<Audio> {
        let (original, stems) = found.split_first()?;
        let original = original.as_ref()?;
        // Stems of another rate would play at the wrong speed.
        let stems: Vec<_> = stems
            .iter()
            .map(|stem| {
                stem.as_ref()
                    .filter(|stem| stem.sample_rate == original.sample_rate)
                    .map(|stem| stem.path.clone())
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        let source = StreamSource::open(&original.path, &stems, original.sample_rate)
            .map_err(|error| eprintln!("recording {id}: {error}"))
            .ok()?;
        let frames = std::fs::metadata(&original.path).ok()?.len() / 4;
        let length = Millis::new(frames * 1_000 / u64::from(original.sample_rate));
        self.hooks.recording_length(id, length);
        Some(Box::new(source))
    }
}

fn hashes_of(sources: &[Source]) -> Vec<String> {
    sources.iter().map(|source| source.hash.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::LengthCache;
    use crate::hub::Hub;
    use crate::unpacked::UnpackedCache;
    use crate::{SqliteStore, import_directory};
    use std::sync::Arc;
    use std::time::Duration;
    use veltrunox_core::PlaybackState;
    use veltrunox_server_app::RecordingLengths;

    /// A silent mono WAV file of one second.
    fn write_wav(path: &std::path::Path) {
        let data = vec![0_u8; 16_000];
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + data.len() as u32).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        for value in [16_u32, 0x0001_0001, 8_000, 16_000, 0x0010_0002] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        std::fs::write(path, bytes).unwrap();
    }

    fn loader(limit: u64) -> (Loader, RecordingId, Arc<LengthCache>, mpsc::Receiver<()>) {
        let directory = tempfile::tempdir().unwrap().keep();
        write_wav(&directory.join("take.wav"));
        let store = Arc::new(SqliteStore::in_memory().unwrap());
        let id = import_directory(&directory, &*store).unwrap()[0];
        let lengths = Arc::new(LengthCache::new(store.clone()));
        let hooks = AudioHooks {
            hub: Arc::new(Hub::new(PlaybackState::initial(Millis::ZERO))),
            lengths: lengths.clone(),
        };
        let files = AudioFiles {
            media: store.clone(),
            stems: store,
            cache: Arc::new(UnpackedCache::open(&directory.join("cache"), limit).unwrap()),
        };
        let (done, ready) = mpsc::channel();
        let mut loader = Loader::start(files, hooks, move |_| done.send(()).unwrap());
        // Nothing fits into memory, so everything is streamed.
        loader.budget = |_| 0;
        (loader, id, lengths, ready)
    }

    #[test]
    fn a_recording_plays_from_memory_without_being_unpacked() {
        let (mut loader, id, lengths, ready) = loader(1 << 20);
        loader.budget = |_| 1 << 20;

        let audio = loader.load(id, false).unwrap();

        assert_eq!((audio.sample_rate(), audio.frames()), (8_000, 8_000));
        assert_eq!(lengths.length(id), Some(Millis::new(1_000)));
        assert!(!loader.streaming() && !loader.awaits(id));
        assert!(ready.recv_timeout(Duration::from_millis(300)).is_err());
    }

    #[test]
    fn a_recording_too_large_for_memory_is_unpacked_and_then_streamed() {
        let (mut loader, id, lengths, ready) = loader(1 << 20);

        assert!(loader.load(id, false).is_none());
        ready.recv_timeout(Duration::from_secs(10)).unwrap();

        let audio = loader.load(id, false).unwrap();
        assert_eq!((audio.sample_rate(), audio.frames()), (8_000, 8_000));
        assert_eq!(lengths.length(id), Some(Millis::new(1_000)));
        assert!(loader.streaming());
    }

    #[test]
    fn a_recording_that_does_not_fit_is_not_asked_for_again_and_again() {
        let (mut loader, id, _, ready) = loader(100);
        let preparation = loader.hooks.hub.subscribe_preparation();

        assert!(loader.load(id, false).is_none());
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(loader.load(id, false).is_none());
        assert_eq!(
            preparation.borrow().map(|told| told.state),
            Some(PreparationState::Failed("cache_full"))
        );

        assert!(ready.recv_timeout(Duration::from_millis(300)).is_err());
    }
}
