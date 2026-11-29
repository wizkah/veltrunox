//! Streaming from the unpacked cache (ADR-016): a reader thread fills blocks from the track
//! files, the audio callback reads them. The two only meet through bounded channels and
//! atomics, so the callback never waits, allocates or locks. The engine tells its source
//! what it is about to read; which blocks are kept is decided by the reader alone.

use super::source::{CHANNELS, FrameSource, Hints};
use std::{
    cell::Cell,
    fs::File,
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

pub(super) const BLOCK_FRAMES: usize = 8_192;
const BYTES_PER_FRAME: usize = CHANNELS * 2;
/// Blocks in memory: the read-ahead, a loop start and a scrub position, with some to spare.
const POOL: usize = 40;
const NONE: usize = usize::MAX;
const POLL: Duration = Duration::from_millis(5);
const REPORT_EVERY: Duration = Duration::from_secs(5);

/// The frames of all tracks in one stretch of the recording, one track after the other.
struct Block {
    index: usize,
    samples: Box<[i16]>,
}

enum Delivery {
    Keep(Block),
    /// The reader wants the buffer of this block back.
    Release(usize),
}

/// What the callback side tells the reader.
struct Shared {
    playhead: AtomicUsize,
    loop_start: AtomicUsize,
    loop_end: AtomicUsize,
    scrub: AtomicUsize,
    ran_dry: AtomicU64,
}

/// The callback side.
pub struct StreamSource {
    sample_rate: u32,
    frames: usize,
    stems: usize,
    blocks: Vec<Option<Block>>,
    /// Where the last frame was found; frames are mostly read in order.
    recent: Cell<usize>,
    incoming: Receiver<Delivery>,
    returned: SyncSender<Block>,
    shared: Arc<Shared>,
}

impl StreamSource {
    /// Opens the unpacked files of a recording and its stems and starts reading them. The
    /// length is that of the original; shorter stems are silent after their end.
    pub fn open(original: &PathBuf, stems: &[PathBuf], sample_rate: u32) -> io::Result<Self> {
        let tracks = std::iter::once(original)
            .chain(stems)
            .map(File::open)
            .collect::<io::Result<Vec<_>>>()?;
        let frames = tracks[0].metadata()?.len() as usize / BYTES_PER_FRAME;
        let (deliveries, incoming) = sync_channel(POOL * 2);
        let (returned, give_back) = sync_channel(POOL);
        let shared = Arc::new(Shared {
            playhead: AtomicUsize::new(0),
            loop_start: AtomicUsize::new(NONE),
            loop_end: AtomicUsize::new(NONE),
            scrub: AtomicUsize::new(NONE),
            ran_dry: AtomicU64::new(0),
        });
        let samples = BLOCK_FRAMES * CHANNELS * tracks.len();
        let reader = Reader {
            tracks,
            frames,
            sample_rate,
            free: (0..POOL)
                .map(|_| Block {
                    index: NONE,
                    samples: vec![0; samples].into_boxed_slice(),
                })
                .collect(),
            delivered: Vec::with_capacity(POOL),
            deliveries,
            give_back,
            shared: Arc::downgrade(&shared),
            bytes: vec![0; BLOCK_FRAMES * BYTES_PER_FRAME],
        };
        thread::Builder::new()
            .name("audio-reader".to_owned())
            .spawn(move || reader.run())?;
        Ok(Self {
            sample_rate,
            frames,
            stems: stems.len(),
            blocks: (0..POOL).map(|_| None).collect(),
            recent: Cell::new(0),
            incoming,
            returned,
            shared,
        })
    }

    fn slot_of(&self, block: usize) -> Option<usize> {
        let holds = |slot: usize| {
            self.blocks[slot]
                .as_ref()
                .is_some_and(|held| held.index == block)
        };
        if holds(self.recent.get()) {
            return Some(self.recent.get());
        }
        let found = (0..self.blocks.len()).find(|&slot| holds(slot))?;
        self.recent.set(found);
        Some(found)
    }
}

impl FrameSource for StreamSource {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn frames(&self) -> usize {
        self.frames
    }

    fn stem_count(&self) -> usize {
        self.stems
    }

    fn holds(&self, index: usize) -> bool {
        index >= self.frames || self.slot_of(index / BLOCK_FRAMES).is_some()
    }

    fn frame(&self, stem: Option<usize>, index: usize) -> [f32; CHANNELS] {
        let track = stem.map_or(0, |stem| stem + 1);
        let Some(block) = self
            .slot_of(index / BLOCK_FRAMES)
            .and_then(|slot| self.blocks[slot].as_ref())
            .filter(|_| index < self.frames && track <= self.stems)
        else {
            return [0.0; CHANNELS];
        };
        let at = (track * BLOCK_FRAMES + index % BLOCK_FRAMES) * CHANNELS;
        let scale = f32::from(i16::MAX);
        [
            f32::from(block.samples[at]) / scale,
            f32::from(block.samples[at + 1]) / scale,
        ]
    }

    fn refresh(&mut self, hints: Hints) {
        let shared = &self.shared;
        shared.playhead.store(hints.playhead, Ordering::Relaxed);
        let (start, end) = hints.looping.unwrap_or((NONE, NONE));
        shared.loop_start.store(start, Ordering::Relaxed);
        shared.loop_end.store(end, Ordering::Relaxed);
        shared
            .scrub
            .store(hints.scrub.unwrap_or(NONE), Ordering::Relaxed);
        while let Ok(delivery) = self.incoming.try_recv() {
            match delivery {
                Delivery::Keep(block) => {
                    // The reader never has more blocks out than there are slots.
                    if let Some(slot) = self.blocks.iter_mut().find(|slot| slot.is_none()) {
                        *slot = Some(block);
                    }
                }
                Delivery::Release(index) => {
                    if let Some(block) = self
                        .blocks
                        .iter_mut()
                        .find(|slot| slot.as_ref().is_some_and(|held| held.index == index))
                        .and_then(Option::take)
                    {
                        // The channel takes the whole pool.
                        let _ = self.returned.try_send(block);
                    }
                }
            }
        }
    }

    fn ran_dry(&mut self) {
        self.shared.ran_dry.fetch_add(1, Ordering::Relaxed);
    }
}

/// The blocks wanted for what the engine says it reads, the most urgent first.
fn wanted(hints: Hints, frames: usize, sample_rate: u32) -> Vec<usize> {
    let second = sample_rate as usize;
    // More than the stretcher needs before a position to start there.
    let preroll = second / 4;
    let mut blocks = Vec::new();
    let mut add = |from: usize, to: usize| {
        let to = to.min(frames);
        if from >= to {
            return;
        }
        for block in from / BLOCK_FRAMES..=(to - 1) / BLOCK_FRAMES {
            if !blocks.contains(&block) && blocks.len() < POOL {
                blocks.push(block);
            }
        }
    };
    let playhead = hints.playhead;
    add(playhead.saturating_sub(preroll), playhead + BLOCK_FRAMES);
    if let Some(scrub) = hints.scrub {
        add(scrub, scrub + BLOCK_FRAMES);
    }
    // Four seconds ahead, as playback goes: a loop wraps at its end.
    let ahead = 4 * second;
    match hints.looping {
        Some((start, end)) if playhead < end => {
            let before_wrap = ahead.min(end - playhead);
            add(playhead, playhead + before_wrap);
            add(start, (start + ahead - before_wrap).min(end));
            add(start.saturating_sub(preroll), (start + second).min(end));
        }
        _ => add(playhead, playhead + ahead),
    }
    blocks
}

struct Reader {
    tracks: Vec<File>,
    frames: usize,
    sample_rate: u32,
    free: Vec<Block>,
    /// Indexes of the blocks the callback side has, oldest first.
    delivered: Vec<usize>,
    deliveries: SyncSender<Delivery>,
    give_back: Receiver<Block>,
    /// Gone with the source, which ends the thread.
    shared: std::sync::Weak<Shared>,
    bytes: Vec<u8>,
}

impl Reader {
    /// One block per round, so that a jump is seen before the rest of the old read-ahead.
    fn run(mut self) {
        let mut reported = (Instant::now(), 0);
        while let Some(shared) = self.shared.upgrade() {
            loop {
                match self.give_back.try_recv() {
                    Ok(block) => self.free.push(block),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            let wanted = wanted(hints_of(&shared), self.frames, self.sample_rate);
            let ran_dry = shared.ran_dry.load(Ordering::Relaxed);
            drop(shared);
            if ran_dry > reported.1 && reported.0.elapsed() >= REPORT_EVERY {
                eprintln!("audio was read too late {} time(s)", ran_dry - reported.1);
                reported = (Instant::now(), ran_dry);
            }
            let Some(&next) = wanted.iter().find(|block| !self.delivered.contains(block)) else {
                thread::sleep(POLL);
                continue;
            };
            match self.free.pop() {
                Some(block) => {
                    if !self.deliver(block, next) {
                        return;
                    }
                }
                None => {
                    self.reclaim(&wanted);
                    thread::sleep(POLL);
                }
            }
        }
    }

    /// Reads the block and hands it over; false once nobody takes it any more.
    fn deliver(&mut self, mut block: Block, index: usize) -> bool {
        block.index = index;
        for (track, file) in self.tracks.iter().enumerate() {
            let offset = (index * BLOCK_FRAMES * BYTES_PER_FRAME) as u64;
            let read = read_up_to(file, &mut self.bytes, offset).unwrap_or_else(|error| {
                eprintln!("cannot read unpacked audio: {error}");
                0
            });
            self.bytes[read..].fill(0);
            let length = BLOCK_FRAMES * CHANNELS;
            let samples = &mut block.samples[track * length..(track + 1) * length];
            for (sample, pair) in samples.iter_mut().zip(self.bytes.as_chunks::<2>().0) {
                *sample = i16::from_le_bytes(*pair);
            }
        }
        let mut delivery = Delivery::Keep(block);
        loop {
            match self.deliveries.try_send(delivery) {
                Ok(()) => break,
                // Nothing is rendered at the moment; try again unless the source is gone.
                Err(TrySendError::Full(back)) if self.shared.strong_count() > 0 => {
                    delivery = back;
                    thread::sleep(POLL);
                }
                Err(_) => return false,
            }
        }
        self.delivered.push(index);
        true
    }

    /// Asks for the oldest block nobody wants.
    fn reclaim(&mut self, wanted: &[usize]) {
        let Some(at) = self
            .delivered
            .iter()
            .position(|block| !wanted.contains(block))
        else {
            return;
        };
        if self
            .deliveries
            .try_send(Delivery::Release(self.delivered[at]))
            .is_ok()
        {
            self.delivered.remove(at);
        }
    }
}

fn hints_of(shared: &Shared) -> Hints {
    let load = |value: &AtomicUsize| value.load(Ordering::Relaxed);
    let (start, end) = (load(&shared.loop_start), load(&shared.loop_end));
    let scrub = load(&shared.scrub);
    Hints {
        playhead: load(&shared.playhead),
        looping: (start < end && end != NONE).then_some((start, end)),
        scrub: (scrub != NONE).then_some(scrub),
    }
}

/// Fills the buffer from the offset; fewer bytes only at the end of the file.
fn read_up_to(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
    let mut read = 0;
    while read < buffer.len() {
        match read_at(file, &mut buffer[read..], offset + read as u64)? {
            0 => break,
            more => read += more,
        }
    }
    Ok(read)
}

#[cfg(unix)]
fn read_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, buffer, offset)
}

/// Windows also moves the file's cursor with this, which nothing here relies on.
#[cfg(windows)]
fn read_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, buffer, offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::engine::Engine;
    use crate::audio::source::{MemorySource, Pcm};

    const RATE: u32 = 8_000;

    fn hints(playhead: usize) -> Hints {
        Hints {
            playhead,
            looping: None,
            scrub: None,
        }
    }

    /// A sine as the cache stores it, and the same samples as the engine gets them back.
    fn track(directory: &std::path::Path, name: &str, frames: usize) -> (PathBuf, Arc<Pcm>) {
        let samples: Vec<i16> = (0..frames)
            .flat_map(|frame| {
                let value = (frame as f64 * 0.21).sin() * 20_000.0;
                [value as i16; CHANNELS]
            })
            .collect();
        let path = directory.join(name);
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(&path, bytes).unwrap();
        let floats = samples
            .iter()
            .map(|&sample| f32::from(sample) / f32::from(i16::MAX))
            .collect();
        (path, Arc::new(Pcm::new(floats, RATE)))
    }

    fn wait_for(source: &mut StreamSource, playhead: usize, index: usize) {
        let started = Instant::now();
        loop {
            source.refresh(hints(playhead));
            if source.holds(index) {
                return;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "no block");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn frames_come_from_the_files_wherever_the_playhead_goes() {
        let directory = tempfile::tempdir().unwrap();
        let (original, expected) = track(directory.path(), "original", 1_000_000);
        let (stem, short) = track(directory.path(), "stem", 100);
        let mut source = StreamSource::open(&original, &[stem], RATE).unwrap();
        let memory = MemorySource::new(expected).with_stems(vec![short]);
        assert_eq!(source.frames(), 1_000_000);

        // Forwards, far ahead and back again: more blocks than the pool holds.
        let positions = (0..60).map(|n| n * 16_000).chain([999_999, 0, 500_000]);
        for at in positions {
            wait_for(&mut source, at, at);
            assert_eq!(source.frame(None, at), memory.frame(None, at), "{at}");
        }
        wait_for(&mut source, 50, 50);
        assert_eq!(source.frame(Some(0), 50), memory.frame(Some(0), 50));
        wait_for(&mut source, 200, 200);
        assert_eq!(source.frame(Some(0), 200), [0.0; CHANNELS]);
    }

    #[test]
    fn the_engine_sounds_the_same_from_files_as_from_memory() {
        let directory = tempfile::tempdir().unwrap();
        let (path, audio) = track(directory.path(), "original", 80_000);
        let source = StreamSource::open(&path, &[], RATE).unwrap();
        let mut streamed = Engine::new(Box::new(source) as Box<dyn FrameSource>, RATE);
        let mut memory = Engine::new(audio, RATE);
        let render = |engine: &mut Engine| {
            engine.set_loop_ms(Some((1_000, 6_000)));
            engine.seek_ms(2_000);
            engine.set_running(true);
            // The read-ahead arrives while the engine is polled.
            let mut block = vec![0.0; 256 * CHANNELS];
            for _ in 0..40 {
                engine.set_running(false);
                engine.render(&mut block);
                thread::sleep(Duration::from_millis(5));
            }
            engine.set_running(true);
            let mut rendered = Vec::new();
            for _ in 0..200 {
                engine.render(&mut block);
                rendered.extend_from_slice(&block);
                thread::sleep(Duration::from_millis(2));
            }
            rendered
        };
        assert_eq!(render(&mut streamed), render(&mut memory));
    }

    #[test]
    fn the_playhead_comes_first_and_a_loop_wraps_the_read_ahead() {
        let rate = 8_192;
        let frames = 1_000 * BLOCK_FRAMES;
        let at = |block: usize| block * BLOCK_FRAMES;

        let straight = wanted(hints(at(100)), frames, rate);
        // A quarter second of preroll, the block itself, then four seconds.
        assert_eq!(straight, [99, 100, 101, 102, 103]);

        let looping = wanted(
            Hints {
                playhead: at(102),
                looping: Some((at(10), at(104))),
                scrub: Some(at(500)),
            },
            frames,
            rate,
        );
        assert_eq!(looping, [101, 102, 500, 103, 10, 11, 9]);

        assert!(wanted(hints(frames), frames, rate).len() <= 1);
    }

    #[test]
    fn the_wanted_blocks_never_exceed_the_pool() {
        let hints = Hints {
            playhead: 1_000_000,
            looping: Some((0, 5_000_000)),
            scrub: Some(3_000_000),
        };
        assert!(wanted(hints, 10_000_000, 192_000).len() <= POOL);
    }
}
