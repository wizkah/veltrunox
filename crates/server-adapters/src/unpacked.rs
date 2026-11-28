//! The unpacked cache (ADR-016): every track that is played, as raw interleaved stereo
//! `i16` (little endian) in a file named by content hash and sample rate, so that any
//! position can be read without a decoder. Derived data, limited in size.

use crate::audio::{decode_blocks, too_large_for_memory};
use crate::paced::{CardUse, PacedFile};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread,
    time::SystemTime,
};
use veltrunox_core::RecordingId;
use veltrunox_server_app::{MediaCatalog, StemRepository, StorageError};

const EXTENSION: &str = "pcm16";
const TEMPORARY_PREFIX: &str = ".unpack-";

/// An audio file to unpack, with the hash of its content.
#[derive(Debug, Clone)]
pub struct Source {
    pub hash: String,
    pub path: PathBuf,
}

/// A track in the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    pub path: PathBuf,
    pub sample_rate: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum UnpackError {
    #[error("the tracks do not fit into the cache limit of {0} MB")]
    DoesNotFit(u64),
    #[error("cannot decode {0}: {1}")]
    Decode(PathBuf, String),
    #[error("cannot write the cache: {0}")]
    Io(#[from] io::Error),
}

impl UnpackError {
    /// The reason code for the interface.
    pub fn code(&self) -> &'static str {
        match self {
            Self::DoesNotFit(_) => "cache_full",
            Self::Io(error) if error.kind() == io::ErrorKind::StorageFull => "cache_full",
            Self::Io(_) | Self::Decode(..) => "audio_unpack_failed",
        }
    }
}

pub struct UnpackedCache {
    directory: PathBuf,
    limit: u64,
    writing: Mutex<()>,
    /// Tracks in use by playback.
    pinned: Mutex<Vec<String>>,
    card: CardUse,
}

impl UnpackedCache {
    /// Creates the directory if needed and removes what an interrupted run left behind.
    pub fn open(directory: &Path, limit: u64) -> Result<Self, StorageError> {
        let failed = |error: io::Error| StorageError(error.to_string());
        fs::create_dir_all(directory).map_err(failed)?;
        for entry in fs::read_dir(directory).map_err(failed)?.flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(TEMPORARY_PREFIX)
            {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(Self {
            directory: directory.to_owned(),
            limit,
            writing: Mutex::new(()),
            pinned: Mutex::default(),
            card: CardUse::default(),
        })
    }

    /// The cached track with this content, if it is there.
    pub fn find(&self, hash: &str) -> Option<Unpacked> {
        self.entries().into_iter().find_map(|entry| {
            let (found, sample_rate) = parse_name(&entry.path)?;
            (found == hash).then_some(Unpacked {
                path: entry.path,
                sample_rate,
            })
        })
    }

    /// Whether playback reads from the card; everything that writes audio paces itself then.
    pub fn card(&self) -> CardUse {
        self.card.clone()
    }

    /// Names the tracks in use, which are not removed to make room; replaces the last ones.
    pub fn pin(&self, hashes: Vec<String>) {
        *self.pinned.lock().unwrap_or_else(PoisonError::into_inner) = hashes;
    }

    /// Unpacks what is missing of the tracks of one recording, which belong together: they
    /// are marked as used, and making room removes other tracks, never one of these.
    pub fn ensure(&self, sources: &[Source]) -> Result<Vec<Unpacked>, UnpackError> {
        self.ensure_reporting(sources, &|_| {})
    }

    /// Like `ensure`; `report` is told how far the unpacking of what is missing has come,
    /// in percent.
    pub fn ensure_reporting(
        &self,
        sources: &[Source],
        report: &dyn Fn(u8),
    ) -> Result<Vec<Unpacked>, UnpackError> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let group: HashSet<&str> = sources.iter().map(|source| source.hash.as_str()).collect();
        let mut tracks = Vec::new();
        let mut used = 0;
        let missing = sources
            .iter()
            .filter(|source| self.find(&source.hash).is_none())
            .count()
            .max(1);
        let mut unpacked = 0;
        for source in sources {
            let track = match self.find(&source.hash) {
                Some(track) => track,
                None => {
                    let overall = |percent: u8| {
                        report(((unpacked * 100 + usize::from(percent)) / missing).min(99) as u8);
                    };
                    let track = self.unpack(source, self.limit.saturating_sub(used), &overall)?;
                    unpacked += 1;
                    track
                }
            };
            used += fs::metadata(&track.path)?.len();
            if used > self.limit {
                return Err(self.does_not_fit());
            }
            File::options()
                .write(true)
                .open(&track.path)?
                .set_modified(SystemTime::now())?;
            self.make_room(&group);
            tracks.push(track);
        }
        Ok(tracks)
    }

    fn unpack(
        &self,
        source: &Source,
        room: u64,
        report: &dyn Fn(u8),
    ) -> Result<Unpacked, UnpackError> {
        let temporary = Temporary(
            self.directory
                .join(format!("{TEMPORARY_PREFIX}{}", source.hash)),
        );
        let mut file = PacedFile::create(&temporary.0, self.card())?;
        let mut bytes = Vec::new();
        let mut written = 0_u64;
        // The decoder cannot be stopped from here; after a failure nothing more is written.
        let mut failure = None;
        let sample_rate = decode_blocks(&source.path, report, &mut |_, interleaved, channels| {
            if failure.is_some() {
                return;
            }
            bytes.clear();
            append_i16_stereo(&mut bytes, interleaved, channels);
            written += bytes.len() as u64;
            failure = if written > room {
                Some(self.does_not_fit())
            } else {
                file.write_all(&bytes).err().map(UnpackError::Io)
            };
        })
        .map_err(|error| UnpackError::Decode(source.path.clone(), error.to_string()))?;
        if let Some(failure) = failure {
            return Err(failure);
        }
        file.finish()?;
        let path = self
            .directory
            .join(format!("{}.{sample_rate}.{EXTENSION}", source.hash));
        fs::rename(&temporary.0, &path)?;
        Ok(Unpacked { path, sample_rate })
    }

    /// Removes the least recently used tracks until the limit is kept.
    fn make_room(&self, keep: &HashSet<&str>) {
        let mut entries = self.entries();
        let mut total: u64 = entries.iter().map(|entry| entry.bytes).sum();
        entries.sort_by_key(|entry| entry.used);
        let pinned = self.pinned.lock().unwrap_or_else(PoisonError::into_inner);
        for entry in entries {
            if total <= self.limit {
                break;
            }
            let kept = parse_name(&entry.path).is_some_and(|(hash, _)| {
                keep.contains(hash) || pinned.iter().any(|used| used == hash)
            });
            if !kept && fs::remove_file(&entry.path).is_ok() {
                total -= entry.bytes;
            }
        }
    }

    fn entries(&self) -> Vec<Entry> {
        let Ok(directory) = fs::read_dir(&self.directory) else {
            return Vec::new();
        };
        directory
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                parse_name(&path)?;
                let metadata = entry.metadata().ok()?;
                Some(Entry {
                    path,
                    bytes: metadata.len(),
                    used: metadata.modified().ok()?,
                })
            })
            .collect()
    }

    fn does_not_fit(&self) -> UnpackError {
        UnpackError::DoesNotFit(self.limit >> 20)
    }
}

struct Entry {
    path: PathBuf,
    bytes: u64,
    used: SystemTime,
}

/// Removes the file when dropped; after the rename there is nothing to remove.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Hash and sample rate from `<hash>.<rate>.pcm16`.
fn parse_name(path: &Path) -> Option<(&str, u32)> {
    let name = path.file_name()?.to_str()?;
    let (hash, rate) = name
        .strip_suffix(EXTENSION)?
        .strip_suffix('.')?
        .rsplit_once('.')?;
    Some((hash, rate.parse().ok()?))
}

/// Mono is doubled, channels beyond the second are dropped; beyond full scale is clipped.
fn append_i16_stereo(bytes: &mut Vec<u8>, interleaved: &[f32], channels: usize) {
    for frame in interleaved.chunks_exact(channels.max(1)) {
        let left = frame[0];
        let right = if channels > 1 { frame[1] } else { left };
        for sample in [left, right] {
            let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            bytes.extend(value.to_le_bytes());
        }
    }
}

/// Unpacks recordings one after the other on a background thread.
pub struct UnpackQueue {
    jobs: mpsc::Sender<RecordingId>,
    card: CardUse,
}

impl UnpackQueue {
    pub(crate) fn card(&self) -> CardUse {
        self.card.clone()
    }

    pub(crate) fn start(
        cache: Arc<UnpackedCache>,
        media: Arc<dyn MediaCatalog>,
        stems: Arc<dyn StemRepository>,
    ) -> Self {
        let (jobs, incoming) = mpsc::channel();
        let card = cache.card();
        thread::spawn(move || {
            for id in incoming {
                let unpacked = sources_of(&*media, &*stems, id)
                    .map_err(|error| error.to_string())
                    // A recording without stems plays from memory unless it is too large.
                    .and_then(|sources| match sources.as_slice() {
                        [] => Ok(Vec::new()),
                        [original] if !too_large_for_memory(&original.path) => Ok(Vec::new()),
                        _ => cache.ensure(&sources).map_err(|error| error.to_string()),
                    });
                if let Err(error) = unpacked {
                    eprintln!("recording {id}: {error}");
                }
            }
        });
        Self { jobs, card }
    }

    pub fn enqueue(&self, id: RecordingId) {
        // A stopped thread means the server is shutting down.
        let _ = self.jobs.send(id);
    }
}

/// The audio files of a recording: the original first, then its stems.
pub(crate) fn sources_of(
    media: &dyn MediaCatalog,
    stems: &dyn StemRepository,
    id: RecordingId,
) -> Result<Vec<Source>, StorageError> {
    let (Some(path), Some(hash)) = (media.media_path(id)?, media.content_hash(id)?) else {
        return Ok(Vec::new());
    };
    let mut sources = vec![Source { hash, path }];
    for stem in stems.stem_set(id)?.stems {
        // Stem files are named by the hash of their content.
        if let Some(hash) = stem.path.file_stem().and_then(|name| name.to_str()) {
            sources.push(Source {
                hash: hash.to_owned(),
                path: stem.path.clone(),
            });
        }
    }
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A 16-bit WAV file with the given samples.
    fn wav(directory: &Path, name: &str, channels: u16, samples: &[i16]) -> Source {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let rate = 8_000_u32;
        let block = u32::from(channels) * 2;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + data.len() as u32).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16_u32.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes());
        bytes.extend(channels.to_le_bytes());
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * block).to_le_bytes());
        bytes.extend((block as u16).to_le_bytes());
        bytes.extend(16_u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        let path = directory.join(format!("{name}.wav"));
        fs::write(&path, bytes).unwrap();
        Source {
            hash: name.to_owned(),
            path,
        }
    }

    fn samples_of(track: &Unpacked) -> Vec<i16> {
        let bytes = fs::read(&track.path).unwrap();
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect()
    }

    fn age(track: &Unpacked, seconds: u64) {
        File::options()
            .write(true)
            .open(&track.path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(seconds))
            .unwrap();
    }

    #[test]
    fn a_track_is_unpacked_to_stereo_with_its_rate_in_the_name() {
        let directory = tempfile::tempdir().unwrap();
        let source = wav(directory.path(), "mono", 1, &[0, 16_384, -16_384]);
        let cache = UnpackedCache::open(&directory.path().join("cache"), 1 << 20).unwrap();

        let tracks = cache.ensure(std::slice::from_ref(&source)).unwrap();

        assert_eq!(tracks[0].sample_rate, 8_000);
        assert_eq!(cache.find("mono"), Some(tracks[0].clone()));
        let samples = samples_of(&tracks[0]);
        assert_eq!(samples.len(), 6);
        for (found, expected) in samples.iter().zip([0, 0, 16_384, 16_384, -16_384, -16_384]) {
            assert!(i32::from(*found).abs_diff(expected) <= 1, "{samples:?}");
        }
        // A cached track needs its source no longer.
        fs::remove_file(&source.path).unwrap();
        assert_eq!(cache.ensure(&[source]).unwrap(), tracks);
    }

    #[test]
    fn the_least_recently_used_track_makes_room() {
        let directory = tempfile::tempdir().unwrap();
        let audio = [1_i16; 200];
        let [a, b, c] = ["a", "b", "c"].map(|name| wav(directory.path(), name, 2, &audio));
        // Each track takes 400 bytes; two fit.
        let cache = UnpackedCache::open(&directory.path().join("cache"), 900).unwrap();
        age(&cache.ensure(std::slice::from_ref(&a)).unwrap()[0], 20);
        age(&cache.ensure(std::slice::from_ref(&b)).unwrap()[0], 10);
        // Using the older one again keeps it.
        age(&cache.ensure(std::slice::from_ref(&a)).unwrap()[0], 5);

        cache.ensure(&[c]).unwrap();

        assert!(cache.find("a").is_some());
        assert!(cache.find("b").is_none());
        assert!(cache.find("c").is_some());
    }

    #[test]
    fn a_recording_larger_than_the_limit_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let audio = [1_i16; 200];
        let sources = ["a", "b"].map(|name| wav(directory.path(), name, 2, &audio));
        let cache = UnpackedCache::open(&directory.path().join("cache"), 600).unwrap();

        let refused = cache.ensure(&sources);

        assert!(matches!(refused, Err(UnpackError::DoesNotFit(_))));
        assert!(cache.find("b").is_none());
        let left = fs::read_dir(directory.path().join("cache")).unwrap();
        assert_eq!(left.count(), 1, "no temporary file stays");
    }
}
