//! Paced writing (ADR-016): audio goes to the card in small flushed portions, so that
//! writing does not stall the reading of playback.

use std::{
    fs::File,
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const FLUSH_BYTES: usize = 1 << 20;
const BYTES_PER_SECOND: u64 = 3 << 20;

/// Whether playback is reading from the card at the moment; writing is only paced then.
#[derive(Debug, Clone, Default)]
pub struct CardUse(Arc<AtomicBool>);

impl CardUse {
    pub fn set(&self, playing_from_card: bool) {
        self.0.store(playing_from_card, Ordering::Relaxed);
    }

    pub(crate) fn playing(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Counts what is written and says when to flush and how long to wait then.
pub(crate) struct Pacer {
    card: CardUse,
    unflushed: usize,
    flushed_at: Instant,
}

impl Pacer {
    pub(crate) fn new(card: CardUse, now: Instant) -> Self {
        Self {
            card,
            unflushed: 0,
            flushed_at: now,
        }
    }

    /// Counts the bytes; true once a portion is full and has to be flushed.
    pub(crate) fn wrote(&mut self, bytes: usize) -> bool {
        if !self.card.playing() {
            self.unflushed = 0;
            return false;
        }
        self.unflushed += bytes;
        self.unflushed >= FLUSH_BYTES
    }

    /// Starts the next portion and returns how long to wait before it. Time spent without
    /// writing is not saved up, so a slow source cannot be followed by a burst.
    pub(crate) fn flushed(&mut self, now: Instant) -> Duration {
        let portion = Duration::from_micros(self.unflushed as u64 * 1_000_000 / BYTES_PER_SECOND);
        let pause = portion.saturating_sub(now.saturating_duration_since(self.flushed_at));
        self.unflushed = 0;
        self.flushed_at = now + pause;
        pause
    }
}

/// A file written at the paced rate by the calling thread.
pub(crate) struct PacedFile {
    file: File,
    pacer: Pacer,
}

impl PacedFile {
    pub(crate) fn create(path: &std::path::Path, card: CardUse) -> io::Result<Self> {
        Ok(Self {
            file: File::create(path)?,
            pacer: Pacer::new(card, Instant::now()),
        })
    }

    /// Makes sure everything written is on the card.
    pub(crate) fn finish(self) -> io::Result<()> {
        self.file.sync_all()
    }
}

impl Write for PacedFile {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let portion = &buffer[..buffer.len().min(FLUSH_BYTES)];
        let written = self.file.write(portion)?;
        if self.pacer.wrote(written) {
            self.file.sync_data()?;
            thread::sleep(self.pacer.flushed(Instant::now()));
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> CardUse {
        let card = CardUse::default();
        card.set(true);
        card
    }

    #[test]
    fn nothing_is_paced_while_the_card_is_not_played_from() {
        let mut pacer = Pacer::new(CardUse::default(), Instant::now());
        assert!(!pacer.wrote(4 * FLUSH_BYTES));
    }

    #[test]
    fn a_full_portion_is_flushed_and_waited_for() {
        let start = Instant::now();
        let mut pacer = Pacer::new(playing(), start);
        assert!(!pacer.wrote(FLUSH_BYTES - 1));
        assert!(pacer.wrote(1));
        let pause = pacer.flushed(start + Duration::from_millis(100));
        // A third of a second per portion, of which a tenth has passed.
        assert_eq!(pause.as_millis(), 233);
    }

    #[test]
    fn idle_time_does_not_allow_a_burst() {
        let start = Instant::now();
        let mut pacer = Pacer::new(playing(), start);
        pacer.wrote(FLUSH_BYTES);
        let later = start + Duration::from_secs(60);
        assert_eq!(pacer.flushed(later), Duration::ZERO);
        pacer.wrote(FLUSH_BYTES);
        assert_eq!(pacer.flushed(later).as_millis(), 333);
    }
}
