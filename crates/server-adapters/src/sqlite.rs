//! Persistence in one SQLite file (ADR-004): recordings, their playback settings
//! and bookmarks.

use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use veltrunox_core::{
    BookmarkId, BookmarkName, Bookmarks, Bpm, Confidence, InvalidValue, KeyMode, KeyShift, Label,
    Millis, MusicalKey, NewBookmarks, Peak, PitchClass, PlaybackSettings, Recording,
    RecordingAnalysis, RecordingId, RecordingTitle, Region, Speed, StemChannel, StemMix, TimeRange,
    TuningHz, Uid, Version, Volume, Waveform, WaveformLevel, check_version,
};
use veltrunox_server_app::{
    AnalysisRepository, BookmarkError, BookmarkRepository, MediaCatalog, Owned,
    RecordingRepository, StorageError, WaveformRepository,
};

/// Versioned schema changes; entry `n` upgrades from `user_version` `n` to `n + 1`.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE recordings (
        id INTEGER PRIMARY KEY,
        title TEXT NOT NULL,
        speed REAL NOT NULL DEFAULT 1.0,
        tuning_hz REAL NOT NULL DEFAULT 440.0,
        key_shift INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE labels (
        id INTEGER PRIMARY KEY,
        recording_id INTEGER NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        position_ms INTEGER NOT NULL,
        version INTEGER NOT NULL
    );
    CREATE TABLE regions (
        id INTEGER PRIMARY KEY,
        recording_id INTEGER NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        start_ms INTEGER NOT NULL,
        end_ms INTEGER NOT NULL,
        version INTEGER NOT NULL
    );
    CREATE INDEX labels_by_recording ON labels(recording_id);
    CREATE INDEX regions_by_recording ON regions(recording_id);
",
    "
    ALTER TABLE recordings ADD COLUMN media_path TEXT;
    ALTER TABLE recordings ADD COLUMN content_hash TEXT;
    CREATE UNIQUE INDEX recordings_by_hash ON recordings(content_hash);
",
    "
    ALTER TABLE recordings ADD COLUMN analysis_tuning_hz REAL;
    ALTER TABLE recordings ADD COLUMN analysis_tuning_confidence REAL;
    ALTER TABLE recordings ADD COLUMN analysis_key_tonic INTEGER;
    ALTER TABLE recordings ADD COLUMN analysis_key_minor INTEGER;
    ALTER TABLE recordings ADD COLUMN analysis_key_confidence REAL;
    ALTER TABLE recordings ADD COLUMN analysis_tempo_bpm REAL;
    ALTER TABLE recordings ADD COLUMN analysis_tempo_confidence REAL;
",
    "
    ALTER TABLE recordings ADD COLUMN length_ms INTEGER;
    ALTER TABLE recordings ADD COLUMN waveform_sample_rate INTEGER;
    CREATE TABLE waveform_levels (
        recording_id INTEGER NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
        level INTEGER NOT NULL,
        frames_per_block INTEGER NOT NULL,
        peaks BLOB NOT NULL,
        PRIMARY KEY (recording_id, level)
    );
",
    "
    CREATE TABLE users (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        name_key TEXT NOT NULL UNIQUE,
        role TEXT NOT NULL,
        password_hash TEXT NOT NULL,
        active INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE sessions (
        digest TEXT PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        created_at INTEGER NOT NULL,
        last_used INTEGER NOT NULL
    );
    CREATE INDEX sessions_by_user ON sessions(user_id);
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
",
    "
    CREATE TABLE api_tokens (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        digest TEXT NOT NULL UNIQUE,
        scope TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        last_used INTEGER
    );
    CREATE INDEX api_tokens_by_user ON api_tokens(user_id);
",
    // Bookmark ids are never used twice, so that an id in an old export cannot name another
    // bookmark made later. SQLite reuses the rowid of a deleted last row unless AUTOINCREMENT.
    "
    CREATE TABLE labels_next (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        recording_id INTEGER NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        position_ms INTEGER NOT NULL,
        version INTEGER NOT NULL
    );
    INSERT INTO labels_next SELECT id, recording_id, name, position_ms, version FROM labels;
    DROP TABLE labels;
    ALTER TABLE labels_next RENAME TO labels;
    CREATE INDEX labels_by_recording ON labels(recording_id);
    CREATE TABLE regions_next (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        recording_id INTEGER NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        start_ms INTEGER NOT NULL,
        end_ms INTEGER NOT NULL,
        version INTEGER NOT NULL
    );
    INSERT INTO regions_next SELECT id, recording_id, name, start_ms, end_ms, version FROM regions;
    DROP TABLE regions;
    ALTER TABLE regions_next RENAME TO regions;
    CREATE INDEX regions_by_recording ON regions(recording_id);
",
    "
    CREATE TABLE stem_sets (
        recording_id INTEGER PRIMARY KEY REFERENCES recordings(id) ON DELETE CASCADE,
        analysis TEXT
    );
    CREATE TABLE stems (
        recording_id INTEGER NOT NULL REFERENCES stem_sets(recording_id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        name TEXT NOT NULL,
        path TEXT NOT NULL,
        length_ms INTEGER NOT NULL,
        sample_rate INTEGER NOT NULL,
        PRIMARY KEY (recording_id, position)
    );
    CREATE TABLE stem_waveform_levels (
        recording_id INTEGER NOT NULL,
        position INTEGER NOT NULL,
        level INTEGER NOT NULL,
        frames_per_block INTEGER NOT NULL,
        peaks BLOB NOT NULL,
        PRIMARY KEY (recording_id, position, level),
        FOREIGN KEY (recording_id, position) REFERENCES stems(recording_id, position)
            ON DELETE CASCADE
    );
",
    "ALTER TABLE recordings ADD COLUMN stem_mix BLOB;",
    // A stem set per source instead of one per recording; the stored ones are selected.
    "
    CREATE TABLE stem_sets_next (
        recording_id INTEGER NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
        source TEXT NOT NULL,
        selected INTEGER NOT NULL,
        analysis TEXT,
        PRIMARY KEY (recording_id, source)
    );
    CREATE TABLE stems_next (
        recording_id INTEGER NOT NULL,
        source TEXT NOT NULL,
        position INTEGER NOT NULL,
        name TEXT NOT NULL,
        path TEXT NOT NULL,
        length_ms INTEGER NOT NULL,
        sample_rate INTEGER NOT NULL,
        PRIMARY KEY (recording_id, source, position),
        FOREIGN KEY (recording_id, source) REFERENCES stem_sets_next(recording_id, source)
            ON DELETE CASCADE
    );
    CREATE TABLE stem_waveform_levels_next (
        recording_id INTEGER NOT NULL,
        source TEXT NOT NULL,
        position INTEGER NOT NULL,
        level INTEGER NOT NULL,
        frames_per_block INTEGER NOT NULL,
        peaks BLOB NOT NULL,
        PRIMARY KEY (recording_id, source, position, level),
        FOREIGN KEY (recording_id, source, position)
            REFERENCES stems_next(recording_id, source, position) ON DELETE CASCADE
    );
    INSERT INTO stem_sets_next
        SELECT recording_id, 'imported', 1, analysis FROM stem_sets;
    INSERT INTO stems_next
        SELECT recording_id, 'imported', position, name, path, length_ms, sample_rate
        FROM stems;
    INSERT INTO stem_waveform_levels_next
        SELECT recording_id, 'imported', position, level, frames_per_block, peaks
        FROM stem_waveform_levels;
    DROP TABLE stem_waveform_levels;
    DROP TABLE stems;
    DROP TABLE stem_sets;
    ALTER TABLE stem_sets_next RENAME TO stem_sets;
    ALTER TABLE stems_next RENAME TO stems;
    ALTER TABLE stem_waveform_levels_next RENAME TO stem_waveform_levels;
",
    // What a library sync needs to tell items apart and changes from deletions (ADR-019).
    // `now_ms()` and `new_uid()` are functions of the connection (see `register_functions`).
    // Triggers do the bookkeeping, so that no write path of the store can miss it.
    "
    ALTER TABLE labels ADD COLUMN uid TEXT;
    ALTER TABLE regions ADD COLUMN uid TEXT;
    UPDATE labels SET uid = new_uid();
    UPDATE regions SET uid = new_uid();
    CREATE UNIQUE INDEX labels_by_uid ON labels(uid);
    CREATE UNIQUE INDEX regions_by_uid ON regions(uid);
    ALTER TABLE recordings ADD COLUMN settings_changed_ms INTEGER;
    CREATE TABLE tombstones (
        kind TEXT NOT NULL CHECK (kind IN ('recording', 'label', 'region', 'stem_set')),
        recording_hash TEXT NOT NULL,
        item TEXT NOT NULL,
        deleted_ms INTEGER NOT NULL,
        PRIMARY KEY (kind, recording_hash, item)
    );
    CREATE TABLE sync_counterparts (
        instance_id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        synced_until_ms INTEGER NOT NULL
    );
    CREATE TABLE sync_base (
        instance_id TEXT NOT NULL REFERENCES sync_counterparts(instance_id) ON DELETE CASCADE,
        recording_hash TEXT NOT NULL,
        snapshot TEXT NOT NULL,
        PRIMARY KEY (instance_id, recording_hash)
    );

    CREATE TRIGGER labels_uid AFTER INSERT ON labels WHEN NEW.uid IS NULL
    BEGIN
        UPDATE labels SET uid = new_uid() WHERE id = NEW.id;
    END;
    CREATE TRIGGER regions_uid AFTER INSERT ON regions WHEN NEW.uid IS NULL
    BEGIN
        UPDATE regions SET uid = new_uid() WHERE id = NEW.id;
    END;

    CREATE TRIGGER recordings_deleted BEFORE DELETE ON recordings
    WHEN OLD.content_hash IS NOT NULL
    BEGIN
        INSERT OR REPLACE INTO tombstones (kind, recording_hash, item, deleted_ms)
        VALUES ('recording', OLD.content_hash, '', now_ms());
    END;
    CREATE TRIGGER recordings_added AFTER INSERT ON recordings
    WHEN NEW.content_hash IS NOT NULL
    BEGIN
        DELETE FROM tombstones WHERE kind = 'recording' AND recording_hash = NEW.content_hash;
    END;
    CREATE TRIGGER recordings_settings_changed
    AFTER UPDATE OF speed, tuning_hz, key_shift, stem_mix ON recordings
    WHEN OLD.speed IS NOT NEW.speed OR OLD.tuning_hz IS NOT NEW.tuning_hz
        OR OLD.key_shift IS NOT NEW.key_shift OR OLD.stem_mix IS NOT NEW.stem_mix
    BEGIN
        UPDATE recordings SET settings_changed_ms = now_ms() WHERE id = NEW.id;
    END;

    -- A deletion that comes from the removal of the recording leaves no tombstone of its
    -- own: the recording row is gone when its labels, regions and stem sets follow.
    CREATE TRIGGER labels_deleted AFTER DELETE ON labels
    WHEN (SELECT content_hash FROM recordings WHERE id = OLD.recording_id) IS NOT NULL
    BEGIN
        INSERT OR REPLACE INTO tombstones (kind, recording_hash, item, deleted_ms)
        VALUES ('label',
                (SELECT content_hash FROM recordings WHERE id = OLD.recording_id),
                OLD.uid, now_ms());
    END;
    CREATE TRIGGER labels_added AFTER INSERT ON labels
    BEGIN
        DELETE FROM tombstones WHERE kind = 'label' AND item = NEW.uid;
    END;
    CREATE TRIGGER regions_deleted AFTER DELETE ON regions
    WHEN (SELECT content_hash FROM recordings WHERE id = OLD.recording_id) IS NOT NULL
    BEGIN
        INSERT OR REPLACE INTO tombstones (kind, recording_hash, item, deleted_ms)
        VALUES ('region',
                (SELECT content_hash FROM recordings WHERE id = OLD.recording_id),
                OLD.uid, now_ms());
    END;
    CREATE TRIGGER regions_added AFTER INSERT ON regions
    BEGIN
        DELETE FROM tombstones WHERE kind = 'region' AND item = NEW.uid;
    END;
    CREATE TRIGGER stem_sets_deleted AFTER DELETE ON stem_sets
    WHEN (SELECT content_hash FROM recordings WHERE id = OLD.recording_id) IS NOT NULL
    BEGIN
        INSERT OR REPLACE INTO tombstones (kind, recording_hash, item, deleted_ms)
        VALUES ('stem_set',
                (SELECT content_hash FROM recordings WHERE id = OLD.recording_id),
                OLD.source, now_ms());
    END;
    CREATE TRIGGER stem_sets_added AFTER INSERT ON stem_sets
    BEGIN
        DELETE FROM tombstones
        WHERE kind = 'stem_set' AND item = NEW.source
            AND recording_hash = (SELECT content_hash FROM recordings WHERE id = NEW.recording_id);
    END;
    CREATE TRIGGER stem_sets_selected AFTER UPDATE OF selected ON stem_sets
    WHEN OLD.selected IS NOT NEW.selected
    BEGIN
        UPDATE recordings SET settings_changed_ms = now_ms() WHERE id = NEW.recording_id;
    END;
",
    // The time a label or region last changed (ADR-019). Rows from before count as unknown
    // (0); a row inserted without a time gets the time of its insertion.
    "
    ALTER TABLE labels ADD COLUMN changed_ms INTEGER;
    ALTER TABLE regions ADD COLUMN changed_ms INTEGER;
    UPDATE labels SET changed_ms = 0;
    UPDATE regions SET changed_ms = 0;
    CREATE TRIGGER labels_stamped AFTER INSERT ON labels WHEN NEW.changed_ms IS NULL
    BEGIN
        UPDATE labels SET changed_ms = now_ms() WHERE id = NEW.id;
    END;
    CREATE TRIGGER regions_stamped AFTER INSERT ON regions WHEN NEW.changed_ms IS NULL
    BEGIN
        UPDATE regions SET changed_ms = now_ms() WHERE id = NEW.id;
    END;
    CREATE TRIGGER labels_edited AFTER UPDATE OF name, position_ms ON labels
    WHEN OLD.name IS NOT NEW.name OR OLD.position_ms IS NOT NEW.position_ms
    BEGIN
        UPDATE labels SET changed_ms = now_ms() WHERE id = NEW.id;
    END;
    CREATE TRIGGER regions_edited AFTER UPDATE OF name, start_ms, end_ms ON regions
    WHEN OLD.name IS NOT NEW.name OR OLD.start_ms IS NOT NEW.start_ms
        OR OLD.end_ms IS NOT NEW.end_ms
    BEGIN
        UPDATE regions SET changed_ms = now_ms() WHERE id = NEW.id;
    END;
",
    // Several peers (ADR-020). The single peer kept as a setting becomes the first one; its
    // identity is taken from the one counterpart of its name, if there is exactly one, and
    // otherwise learnt at the next contact. A peer over plain HTTP was set up deliberately.
    "
    CREATE TABLE sync_peers (
        id INTEGER PRIMARY KEY,
        instance_id TEXT UNIQUE,
        name TEXT NOT NULL,
        url TEXT NOT NULL,
        token TEXT NOT NULL,
        ca_pem TEXT,
        allow_plain INTEGER NOT NULL
    );
    INSERT INTO sync_peers (instance_id, name, url, token, ca_pem, allow_plain)
    SELECT
        (SELECT MIN(c.instance_id) FROM sync_counterparts c
            WHERE c.name = json_extract(s.value, '$.name')
            HAVING COUNT(*) = 1),
        json_extract(s.value, '$.name'),
        json_extract(s.value, '$.url'),
        json_extract(s.value, '$.token'),
        json_extract(s.value, '$.ca_pem'),
        json_extract(s.value, '$.url') LIKE 'http://%'
    FROM settings s
    WHERE s.key = 'sync_peer';
    DELETE FROM settings WHERE key = 'sync_peer';
",
];

/// Server time in milliseconds since 1970; replaceable in tests.
pub(crate) type UnixMillis = Arc<dyn Fn() -> u64 + Send + Sync>;

fn system_millis() -> UnixMillis {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            })
    })
}

/// The SQL functions the triggers of the schema use: `now_ms()` reads the clock of the
/// store, `new_uid()` makes a random 128-bit identifier as 32 hexadecimal digits.
fn register_functions(connection: &Connection, clock: UnixMillis) -> Result<(), StorageError> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS;
    connection
        .create_scalar_function("now_ms", 0, flags, move |_| {
            i64::try_from(clock()).map_err(|error| rusqlite::Error::UserFunctionError(error.into()))
        })
        .map_err(storage)?;
    connection
        .create_scalar_function("new_uid", 0, flags, |_| {
            let mut bytes = [0u8; 16];
            getrandom::fill(&mut bytes)
                .map_err(|error| rusqlite::Error::UserFunctionError(error.to_string().into()))?;
            Ok(bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>())
        })
        .map_err(storage)?;
    Ok(())
}

const MIX_MUTED: u8 = 1;
const MIX_SOLO: u8 = 2;

/// One byte for the switch, then volume and flags per channel.
pub(crate) fn encode_mix(mix: &StemMix) -> Vec<u8> {
    let mut bytes = vec![u8::from(mix.enabled)];
    for channel in mix.channels {
        let flags =
            if channel.muted { MIX_MUTED } else { 0 } | if channel.solo { MIX_SOLO } else { 0 };
        bytes.extend([channel.volume.percent(), flags]);
    }
    bytes
}

fn decode_mix(bytes: &[u8]) -> Result<StemMix, StorageError> {
    let Some((enabled, channels)) = bytes.split_first() else {
        return Err(corrupt("stem mix", "empty"));
    };
    let mut mix = StemMix {
        enabled: *enabled != 0,
        ..StemMix::default()
    };
    for (channel, stored) in mix.channels.iter_mut().zip(channels.as_chunks::<2>().0) {
        *channel = StemChannel {
            volume: Volume::new(stored[0]).map_err(|error| corrupt("stem volume", error))?,
            muted: stored[1] & MIX_MUTED != 0,
            solo: stored[1] & MIX_SOLO != 0,
        };
    }
    Ok(mix)
}

/// Blocking store; callers on an async runtime run it off the runtime threads.
pub struct SqliteStore {
    connection: Mutex<Connection>,
}

impl SqliteStore {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        Self::prepare(Connection::open(path).map_err(storage)?, system_millis())
    }

    pub fn in_memory() -> Result<Self, StorageError> {
        Self::prepare(
            Connection::open_in_memory().map_err(storage)?,
            system_millis(),
        )
    }

    /// An in-memory store whose change times come from `clock`.
    #[cfg(test)]
    pub(crate) fn in_memory_with_clock(clock: UnixMillis) -> Result<Self, StorageError> {
        Self::prepare(Connection::open_in_memory().map_err(storage)?, clock)
    }

    fn prepare(mut connection: Connection, clock: UnixMillis) -> Result<Self, StorageError> {
        register_functions(&connection, clock)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(storage)?;
        // WAL is not available for in-memory databases; the answer is not needed.
        connection
            .query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
            .map_err(storage)?;
        migrate(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) fn storage(error: rusqlite::Error) -> StorageError {
    StorageError(error.to_string())
}

pub(crate) fn corrupt(what: &str, detail: impl std::fmt::Display) -> StorageError {
    StorageError(format!("stored {what} is invalid: {detail}"))
}

fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
    let applied: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(storage)?;
    let applied = usize::try_from(applied).map_err(|_| corrupt("schema version", "negative"))?;
    for (index, script) in MIGRATIONS.iter().enumerate().skip(applied) {
        let transaction = connection.transaction().map_err(storage)?;
        transaction.execute_batch(script).map_err(storage)?;
        transaction
            .pragma_update(None, "user_version", index as i64 + 1)
            .map_err(storage)?;
        transaction.commit().map_err(storage)?;
    }
    Ok(())
}

pub(crate) fn sql_int(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError("value exceeds the storable range".into()))
}

pub(crate) fn unsigned(value: i64) -> Result<u64, StorageError> {
    u64::try_from(value).map_err(|_| corrupt("number", "negative"))
}

impl MediaCatalog for SqliteStore {
    fn media_path(&self, id: RecordingId) -> Result<Option<PathBuf>, StorageError> {
        let path = self
            .connection()
            .query_row(
                "SELECT media_path FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(storage)?;
        Ok(path.flatten().map(PathBuf::from))
    }

    fn add_media(
        &self,
        title: RecordingTitle,
        path: &Path,
        content_hash: &str,
    ) -> Result<Option<Recording>, StorageError> {
        let connection = self.connection();
        let path_text = path
            .to_str()
            .ok_or_else(|| StorageError("file path is not valid text".into()))?;
        let added = connection
            .execute(
                "INSERT OR IGNORE INTO recordings (title, media_path, content_hash) VALUES (?1, ?2, ?3)",
                params![title.as_str(), path_text, content_hash],
            )
            .map_err(storage)?;
        if added == 0 {
            return Ok(None);
        }
        Ok(Some(Recording {
            id: RecordingId::new(unsigned(connection.last_insert_rowid())?),
            title,
        }))
    }

    fn recording_by_hash(&self, content_hash: &str) -> Result<Option<Recording>, StorageError> {
        let found = self
            .connection()
            .query_row(
                "SELECT id, title FROM recordings WHERE content_hash = ?1",
                params![content_hash],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(storage)?;
        found
            .map(|(id, title)| {
                Ok(Recording {
                    id: RecordingId::new(unsigned(id)?),
                    title: RecordingTitle::new(&title).map_err(|error| corrupt("title", error))?,
                })
            })
            .transpose()
    }

    fn content_hash(&self, id: RecordingId) -> Result<Option<String>, StorageError> {
        let hash = self
            .connection()
            .query_row(
                "SELECT content_hash FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(storage)?;
        Ok(hash.flatten())
    }

    fn media_paths(&self) -> Result<Vec<PathBuf>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT media_path FROM recordings WHERE media_path IS NOT NULL")
            .map_err(storage)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(storage)?;
        rows.map(|row| row.map(PathBuf::from).map_err(storage))
            .collect()
    }
}

impl RecordingRepository for SqliteStore {
    fn list(&self) -> Result<Vec<Recording>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT id, title FROM recordings ORDER BY id")
            .map_err(storage)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(storage)?;
        rows.map(|row| {
            let (id, title) = row.map_err(storage)?;
            Ok(Recording {
                id: RecordingId::new(unsigned(id)?),
                title: RecordingTitle::new(&title).map_err(|error| corrupt("title", error))?,
            })
        })
        .collect()
    }

    fn add(&self, title: RecordingTitle) -> Result<Recording, StorageError> {
        let connection = self.connection();
        connection
            .execute(
                "INSERT INTO recordings (title) VALUES (?1)",
                params![title.as_str()],
            )
            .map_err(storage)?;
        Ok(Recording {
            id: RecordingId::new(unsigned(connection.last_insert_rowid())?),
            title,
        })
    }

    fn settings(&self, id: RecordingId) -> Result<Option<PlaybackSettings>, StorageError> {
        let row = self
            .connection()
            .query_row(
                "SELECT speed, tuning_hz, key_shift, stem_mix FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
                |row| {
                    Ok((
                        row.get::<_, f64>(0)?,
                        row.get::<_, f64>(1)?,
                        row.get::<_, i8>(2)?,
                        row.get::<_, Option<Vec<u8>>>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(storage)?;
        row.map(|(speed, tuning, key, mix)| {
            Ok(PlaybackSettings {
                speed: Speed::new(speed).map_err(|error| corrupt("speed", error))?,
                tuning: TuningHz::new(tuning).map_err(|error| corrupt("tuning", error))?,
                key: KeyShift::new(key).map_err(|error| corrupt("key", error))?,
                mix: mix
                    .as_deref()
                    .map(decode_mix)
                    .transpose()?
                    .unwrap_or_default(),
            })
        })
        .transpose()
    }

    fn save_settings(
        &self,
        id: RecordingId,
        settings: PlaybackSettings,
    ) -> Result<(), StorageError> {
        // Saving what is stored changes nothing, in particular not the change time that a
        // library sync compares (a recording that never had a mix stores none).
        if self.settings(id)? == Some(settings) {
            return Ok(());
        }
        self.connection()
            .execute(
                "UPDATE recordings SET speed = ?2, tuning_hz = ?3, key_shift = ?4, stem_mix = ?5 \
                 WHERE id = ?1",
                params![
                    sql_int(id.value())?,
                    settings.speed.factor(),
                    settings.tuning.hertz(),
                    settings.key.semitones(),
                    encode_mix(&settings.mix)
                ],
            )
            .map_err(storage)?;
        Ok(())
    }

    fn rename(&self, id: RecordingId, title: RecordingTitle) -> Result<bool, StorageError> {
        let changed = self
            .connection()
            .execute(
                "UPDATE recordings SET title = ?2 WHERE id = ?1",
                params![sql_int(id.value())?, title.as_str()],
            )
            .map_err(storage)?;
        Ok(changed > 0)
    }

    fn delete(&self, id: RecordingId) -> Result<bool, StorageError> {
        // Bookmarks and waveform levels follow through `ON DELETE CASCADE`.
        let removed = self
            .connection()
            .execute(
                "DELETE FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
            )
            .map_err(storage)?;
        Ok(removed > 0)
    }
}

const ANALYSIS_COLUMNS: &str = "id, analysis_tuning_hz, analysis_tuning_confidence, \
    analysis_key_tonic, analysis_key_minor, analysis_key_confidence, \
    analysis_tempo_bpm, analysis_tempo_confidence";

/// One row of `ANALYSIS_COLUMNS`; `None` while the recording has no result.
fn read_analysis(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<Result<Option<(RecordingId, RecordingAnalysis)>, StorageError>> {
    let id: i64 = row.get(0)?;
    let Some(tuning) = row.get::<_, Option<f64>>(1)? else {
        return Ok(Ok(None));
    };
    let (tuning_confidence, tonic, minor, key_confidence, tempo, tempo_confidence): (
        f64,
        i32,
        bool,
        f64,
        f64,
        f64,
    ) = (
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
    );
    Ok((|| {
        Ok(Some((
            RecordingId::new(unsigned(id)?),
            RecordingAnalysis {
                tuning: TuningHz::new(tuning).map_err(|error| corrupt("analysed tuning", error))?,
                tuning_confidence: Confidence::new(tuning_confidence),
                key: MusicalKey {
                    tonic: PitchClass::from_semitones(tonic),
                    mode: if minor {
                        KeyMode::Minor
                    } else {
                        KeyMode::Major
                    },
                },
                key_confidence: Confidence::new(key_confidence),
                tempo: Bpm::new(tempo).map_err(|error| corrupt("analysed tempo", error))?,
                tempo_confidence: Confidence::new(tempo_confidence),
            },
        )))
    })())
}

impl AnalysisRepository for SqliteStore {
    fn analysis(&self, id: RecordingId) -> Result<Option<RecordingAnalysis>, StorageError> {
        let row = self
            .connection()
            .query_row(
                &format!("SELECT {ANALYSIS_COLUMNS} FROM recordings WHERE id = ?1"),
                params![sql_int(id.value())?],
                read_analysis,
            )
            .optional()
            .map_err(storage)?;
        Ok(row.transpose()?.flatten().map(|(_, analysis)| analysis))
    }

    fn analyses(&self) -> Result<Vec<(RecordingId, RecordingAnalysis)>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(&format!(
                "SELECT {ANALYSIS_COLUMNS} FROM recordings ORDER BY id"
            ))
            .map_err(storage)?;
        let rows = statement.query_map([], read_analysis).map_err(storage)?;
        let mut found = Vec::new();
        for row in rows {
            if let Some(entry) = row.map_err(storage)?? {
                found.push(entry);
            }
        }
        Ok(found)
    }

    fn save_analysis(
        &self,
        id: RecordingId,
        analysis: RecordingAnalysis,
    ) -> Result<(), StorageError> {
        let changed = self
            .connection()
            .execute(
                "UPDATE recordings SET analysis_tuning_hz = ?2, analysis_tuning_confidence = ?3, \
                 analysis_key_tonic = ?4, analysis_key_minor = ?5, analysis_key_confidence = ?6, \
                 analysis_tempo_bpm = ?7, analysis_tempo_confidence = ?8 WHERE id = ?1",
                params![
                    sql_int(id.value())?,
                    analysis.tuning.hertz(),
                    analysis.tuning_confidence.ratio(),
                    analysis.key.tonic.index(),
                    analysis.key.mode == KeyMode::Minor,
                    analysis.key_confidence.ratio(),
                    analysis.tempo.value(),
                    analysis.tempo_confidence.ratio(),
                ],
            )
            .map_err(storage)?;
        if changed == 0 {
            return Err(StorageError("recording does not exist".into()));
        }
        Ok(())
    }

    fn unanalysed(&self) -> Result<Vec<RecordingId>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT id FROM recordings \
                 WHERE media_path IS NOT NULL \
                 AND (analysis_tuning_hz IS NULL OR length_ms IS NULL) ORDER BY id",
            )
            .map_err(storage)?;
        let ids = statement
            .query_map([], |row| row.get::<_, i64>(0))
            .map_err(storage)?;
        ids.map(|id| Ok(RecordingId::new(unsigned(id.map_err(storage)?)?)))
            .collect()
    }
}

impl WaveformRepository for SqliteStore {
    fn save_waveform(
        &self,
        id: RecordingId,
        length: Millis,
        waveform: &Waveform,
    ) -> Result<(), StorageError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        let changed = transaction
            .execute(
                "UPDATE recordings SET length_ms = ?2, waveform_sample_rate = ?3 WHERE id = ?1",
                params![
                    sql_int(id.value())?,
                    sql_int(length.value())?,
                    waveform.sample_rate
                ],
            )
            .map_err(storage)?;
        if changed == 0 {
            return Err(StorageError("recording does not exist".into()));
        }
        transaction
            .execute(
                "DELETE FROM waveform_levels WHERE recording_id = ?1",
                params![sql_int(id.value())?],
            )
            .map_err(storage)?;
        for (index, level) in waveform.levels.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO waveform_levels (recording_id, level, frames_per_block, peaks) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        sql_int(id.value())?,
                        index as i64,
                        level.frames_per_block,
                        encode_peaks(&level.peaks)
                    ],
                )
                .map_err(storage)?;
        }
        transaction.commit().map_err(storage)
    }

    fn waveform(&self, id: RecordingId) -> Result<Option<Waveform>, StorageError> {
        let connection = self.connection();
        let rate = connection
            .query_row(
                "SELECT waveform_sample_rate FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
                |row| row.get::<_, Option<u32>>(0),
            )
            .optional()
            .map_err(storage)?
            .flatten();
        let Some(sample_rate) = rate else {
            return Ok(None);
        };
        let mut statement = connection
            .prepare(
                "SELECT frames_per_block, peaks FROM waveform_levels \
                 WHERE recording_id = ?1 ORDER BY level",
            )
            .map_err(storage)?;
        let rows = statement
            .query_map(params![sql_int(id.value())?], |row| {
                Ok((row.get::<_, u32>(0)?, row.get::<_, Vec<u8>>(1)?))
            })
            .map_err(storage)?;
        let mut levels = Vec::new();
        for row in rows {
            let (frames_per_block, bytes) = row.map_err(storage)?;
            levels.push(WaveformLevel {
                frames_per_block,
                peaks: decode_peaks(&bytes)?,
            });
        }
        Ok(Some(Waveform {
            sample_rate,
            levels,
        }))
    }

    fn stored_length(&self, id: RecordingId) -> Result<Option<Millis>, StorageError> {
        let length = self
            .connection()
            .query_row(
                "SELECT length_ms FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
                |row| row.get::<_, Option<i64>>(0),
            )
            .optional()
            .map_err(storage)?
            .flatten();
        length.map(|ms| Ok(Millis::new(unsigned(ms)?))).transpose()
    }
}

/// Minimum and maximum of each block as consecutive signed bytes.
pub(crate) fn encode_peaks(peaks: &[Peak]) -> Vec<u8> {
    peaks
        .iter()
        .flat_map(|peak| [peak.min.to_le_bytes()[0], peak.max.to_le_bytes()[0]])
        .collect()
}

pub(crate) fn decode_peaks(bytes: &[u8]) -> Result<Vec<Peak>, StorageError> {
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(corrupt("waveform", "odd number of bytes"));
    }
    Ok(pairs
        .iter()
        .map(|[min, max]| Peak {
            min: i8::from_le_bytes([*min]),
            max: i8::from_le_bytes([*max]),
        })
        .collect())
}

/// The two kinds of bookmark differ only in the table and in what they locate.
#[derive(Clone, Copy)]
enum Table {
    Labels,
    Regions,
}

impl Table {
    fn name(self) -> &'static str {
        match self {
            Self::Labels => "labels",
            Self::Regions => "regions",
        }
    }
}

/// Reads the owner and version of a record, or `NotFound`.
fn stored_version(
    transaction: &Transaction<'_>,
    table: Table,
    id: BookmarkId,
) -> Result<(RecordingId, Version), BookmarkError> {
    let sql = format!(
        "SELECT recording_id, version FROM {} WHERE id = ?1",
        table.name()
    );
    let row = transaction
        .query_row(&sql, params![sql_int(id.value())?], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })
        .optional()
        .map_err(storage)?
        .ok_or(BookmarkError::NotFound)?;
    Ok((
        RecordingId::new(unsigned(row.0)?),
        Version::new(unsigned(row.1)?),
    ))
}

impl SqliteStore {
    /// Runs `change` inside a transaction after the version check passed.
    fn write_versioned<T>(
        &self,
        table: Table,
        id: BookmarkId,
        expected: Version,
        change: impl FnOnce(&Transaction<'_>, RecordingId, Version) -> Result<T, BookmarkError>,
    ) -> Result<T, BookmarkError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        let (recording, current) = stored_version(&transaction, table, id)?;
        let next =
            check_version(current, expected).map_err(|c| BookmarkError::Conflict(c.current))?;
        let result = change(&transaction, recording, next)?;
        transaction.commit().map_err(storage)?;
        Ok(result)
    }

    fn require_recording(
        transaction: &Transaction<'_>,
        recording: RecordingId,
    ) -> Result<(), BookmarkError> {
        let found = transaction
            .query_row(
                "SELECT 1 FROM recordings WHERE id = ?1",
                params![sql_int(recording.value())?],
                |_| Ok(()),
            )
            .optional()
            .map_err(storage)?;
        found.ok_or(BookmarkError::NotFound)
    }
}

impl BookmarkRepository for SqliteStore {
    fn counts(&self) -> Result<HashMap<RecordingId, u32>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT recording_id, COUNT(*) FROM                  (SELECT recording_id FROM labels UNION ALL SELECT recording_id FROM regions)                  GROUP BY recording_id",
            )
            .map_err(storage)?;
        let rows = statement
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))
            .map_err(storage)?;
        rows.map(|row| {
            let (recording, count) = row.map_err(storage)?;
            let count = u32::try_from(count).map_err(|_| corrupt("count", "too large"))?;
            Ok((RecordingId::new(unsigned(recording)?), count))
        })
        .collect()
    }

    fn list(&self, recording: RecordingId) -> Result<Bookmarks, BookmarkError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        Self::require_recording(&transaction, recording)?;
        let recording_id = sql_int(recording.value())?;
        let labels = read_labels(&transaction, recording_id)?;
        let regions = read_regions(&transaction, recording_id)?;
        Ok(Bookmarks { labels, regions })
    }

    fn replace_all(
        &self,
        recording: RecordingId,
        bookmarks: &NewBookmarks,
    ) -> Result<Bookmarks, BookmarkError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        Self::require_recording(&transaction, recording)?;
        let recording_id = sql_int(recording.value())?;
        let first_version = sql_int(Version::FIRST.value())?;
        let uids = bookmarks
            .labels
            .iter()
            .filter_map(|label| label.uid.as_ref())
            .chain(
                bookmarks
                    .regions
                    .iter()
                    .filter_map(|region| region.uid.as_ref()),
            );
        for uid in uids {
            if uid_of_another_recording(&transaction, uid, recording_id)? {
                return Err(InvalidValue::UidInUse.into());
            }
        }
        let previous_labels = previous_bookmarks(
            &transaction,
            "SELECT uid, name, position_ms, 0, COALESCE(changed_ms, 0) FROM labels \n             WHERE recording_id = ?1",
            recording_id,
        )?;
        let previous_regions = previous_bookmarks(
            &transaction,
            "SELECT uid, name, start_ms, end_ms, COALESCE(changed_ms, 0) FROM regions \n             WHERE recording_id = ?1",
            recording_id,
        )?;
        for table in ["labels", "regions"] {
            transaction
                .execute(
                    &format!("DELETE FROM {table} WHERE recording_id = ?1"),
                    params![recording_id],
                )
                .map_err(storage)?;
        }
        // Without a `uid` the column stays empty and a trigger of the schema fills it in. A
        // bookmark that comes back as it was keeps its change time; any other gets a new one.
        for label in &bookmarks.labels {
            let position = sql_int(label.position.value())?;
            let kept = unchanged_time(
                &previous_labels,
                label.uid.as_ref(),
                (label.name.as_str(), position, 0),
            );
            transaction
                .execute(
                    "INSERT INTO labels (recording_id, name, position_ms, version, uid, \
                     changed_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        recording_id,
                        label.name.as_str(),
                        position,
                        first_version,
                        label.uid.as_ref().map(Uid::as_str),
                        kept
                    ],
                )
                .map_err(storage)?;
        }
        for region in &bookmarks.regions {
            let start = sql_int(region.range.start().value())?;
            let end = sql_int(region.range.end().value())?;
            let kept = unchanged_time(
                &previous_regions,
                region.uid.as_ref(),
                (region.name.as_str(), start, end),
            );
            transaction
                .execute(
                    "INSERT INTO regions (recording_id, name, start_ms, end_ms, version, uid, \
                     changed_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        recording_id,
                        region.name.as_str(),
                        start,
                        end,
                        first_version,
                        region.uid.as_ref().map(Uid::as_str),
                        kept
                    ],
                )
                .map_err(storage)?;
        }
        let stored = Bookmarks {
            labels: read_labels(&transaction, recording_id)?,
            regions: read_regions(&transaction, recording_id)?,
        };
        transaction.commit().map_err(storage)?;
        Ok(stored)
    }

    fn add_label(
        &self,
        recording: RecordingId,
        name: BookmarkName,
        position: Millis,
    ) -> Result<Label, BookmarkError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        Self::require_recording(&transaction, recording)?;
        let label = insert_label(&transaction, recording, name, position)?;
        transaction.commit().map_err(storage)?;
        Ok(label)
    }

    fn update_label(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        position: Millis,
    ) -> Result<Owned<Label>, BookmarkError> {
        self.write_versioned(
            Table::Labels,
            id,
            expected,
            |transaction, recording, next| {
                transaction
                    .execute(
                        "UPDATE labels SET name = ?2, position_ms = ?3, version = ?4 WHERE id = ?1",
                        params![
                            sql_int(id.value())?,
                            name.as_str(),
                            sql_int(position.value())?,
                            sql_int(next.value())?
                        ],
                    )
                    .map_err(storage)?;
                Ok(Owned {
                    recording,
                    item: Label {
                        id,
                        uid: stored_uid(transaction, Table::Labels, id)?,
                        name,
                        position,
                        version: next,
                    },
                })
            },
        )
    }

    fn delete_label(
        &self,
        id: BookmarkId,
        expected: Version,
    ) -> Result<RecordingId, BookmarkError> {
        self.write_versioned(Table::Labels, id, expected, |transaction, recording, _| {
            delete_row(transaction, Table::Labels, id)?;
            Ok(recording)
        })
    }

    fn add_region(
        &self,
        recording: RecordingId,
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Region, BookmarkError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        Self::require_recording(&transaction, recording)?;
        let region = insert_region(&transaction, recording, name, range)?;
        transaction.commit().map_err(storage)?;
        Ok(region)
    }

    fn update_region(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Owned<Region>, BookmarkError> {
        self.write_versioned(Table::Regions, id, expected, |transaction, recording, next| {
            transaction
                .execute(
                    "UPDATE regions SET name = ?2, start_ms = ?3, end_ms = ?4, version = ?5 WHERE id = ?1",
                    params![
                        sql_int(id.value())?,
                        name.as_str(),
                        sql_int(range.start().value())?,
                        sql_int(range.end().value())?,
                        sql_int(next.value())?
                    ],
                )
                .map_err(storage)?;
            Ok(Owned {
                recording,
                item: Region {
                    id,
                    uid: stored_uid(transaction, Table::Regions, id)?,
                    name,
                    range,
                    version: next,
                },
            })
        })
    }

    fn delete_region(
        &self,
        id: BookmarkId,
        expected: Version,
    ) -> Result<RecordingId, BookmarkError> {
        self.write_versioned(Table::Regions, id, expected, |transaction, recording, _| {
            delete_row(transaction, Table::Regions, id)?;
            Ok(recording)
        })
    }

    fn convert_label_to_region(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Owned<Region>, BookmarkError> {
        self.write_versioned(Table::Labels, id, expected, |transaction, recording, _| {
            delete_row(transaction, Table::Labels, id)?;
            let region = insert_region(transaction, recording, name, range)?;
            Ok(Owned {
                recording,
                item: region,
            })
        })
    }

    fn merge_regions(
        &self,
        recording: RecordingId,
        regions: &[(BookmarkId, Version)],
        name: BookmarkName,
        range: TimeRange,
    ) -> Result<Region, BookmarkError> {
        if regions.is_empty() {
            return Err(BookmarkError::NotFound);
        }
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        for &(id, expected) in regions {
            let (owner, current) = stored_version(&transaction, Table::Regions, id)?;
            if owner != recording {
                return Err(BookmarkError::NotFound);
            }
            check_version(current, expected).map_err(|c| BookmarkError::Conflict(c.current))?;
        }
        for &(id, _) in regions {
            delete_row(&transaction, Table::Regions, id)?;
        }
        let region = insert_region(&transaction, recording, name, range)?;
        transaction.commit().map_err(storage)?;
        Ok(region)
    }

    fn split_region(
        &self,
        id: BookmarkId,
        expected: Version,
        names: [BookmarkName; 2],
        position: Millis,
    ) -> Result<Owned<[Region; 2]>, BookmarkError> {
        self.write_versioned(Table::Regions, id, expected, |transaction, recording, _| {
            let (start, end) = transaction
                .query_row(
                    "SELECT start_ms, end_ms FROM regions WHERE id = ?1",
                    params![sql_int(id.value())?],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
                )
                .map_err(storage)?;
            let before = TimeRange::new(Millis::new(unsigned(start)?), position)?;
            let after = TimeRange::new(position, Millis::new(unsigned(end)?))?;
            let [first, second] = names;
            delete_row(transaction, Table::Regions, id)?;
            Ok(Owned {
                recording,
                item: [
                    insert_region(transaction, recording, first, before)?,
                    insert_region(transaction, recording, second, after)?,
                ],
            })
        })
    }

    fn convert_region_to_label(
        &self,
        id: BookmarkId,
        expected: Version,
        name: BookmarkName,
        position: Millis,
    ) -> Result<Owned<Label>, BookmarkError> {
        self.write_versioned(Table::Regions, id, expected, |transaction, recording, _| {
            delete_row(transaction, Table::Regions, id)?;
            let label = insert_label(transaction, recording, name, position)?;
            Ok(Owned {
                recording,
                item: label,
            })
        })
    }
}

fn insert_label(
    transaction: &Transaction<'_>,
    recording: RecordingId,
    name: BookmarkName,
    position: Millis,
) -> Result<Label, BookmarkError> {
    transaction
        .execute(
            "INSERT INTO labels (recording_id, name, position_ms, version) VALUES (?1, ?2, ?3, ?4)",
            params![
                sql_int(recording.value())?,
                name.as_str(),
                sql_int(position.value())?,
                sql_int(Version::FIRST.value())?
            ],
        )
        .map_err(storage)?;
    let id = BookmarkId::new(unsigned(transaction.last_insert_rowid())?);
    Ok(Label {
        id,
        uid: stored_uid(transaction, Table::Labels, id)?,
        name,
        position,
        version: Version::FIRST,
    })
}

/// What a label or region was before a replacement: name, the two numbers it places it by
/// (a region's start and end; a label's position and 0) and the time it last changed.
type Previous = HashMap<String, (String, i64, i64, i64)>;

fn previous_bookmarks(
    transaction: &Transaction<'_>,
    sql: &str,
    recording_id: i64,
) -> Result<Previous, StorageError> {
    let mut statement = transaction.prepare(sql).map_err(storage)?;
    let rows = statement
        .query_map(params![recording_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ),
            ))
        })
        .map_err(storage)?;
    rows.map(|row| row.map_err(storage)).collect()
}

/// The change time to keep for an entry that comes back with its `uid` and as it was; `None`
/// for any other, which gets the time of its insertion.
fn unchanged_time(previous: &Previous, uid: Option<&Uid>, now: (&str, i64, i64)) -> Option<i64> {
    let (name, first, second, changed) = previous.get(uid?.as_str())?;
    (name == now.0 && *first == now.1 && *second == now.2).then_some(*changed)
}

/// Whether a label or region of another recording than `recording_id` has this `uid`.
fn uid_of_another_recording(
    transaction: &Transaction<'_>,
    uid: &Uid,
    recording_id: i64,
) -> Result<bool, StorageError> {
    transaction
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM labels WHERE uid = ?1 AND recording_id <> ?2) \
                 OR EXISTS (SELECT 1 FROM regions WHERE uid = ?1 AND recording_id <> ?2)",
            params![uid.as_str(), recording_id],
            |row| row.get(0),
        )
        .map_err(storage)
}

/// The `uid` of a stored label or region, which the store assigns on insertion.
fn stored_uid(
    transaction: &Transaction<'_>,
    table: Table,
    id: BookmarkId,
) -> Result<Uid, StorageError> {
    let text: String = transaction
        .query_row(
            &format!("SELECT uid FROM {} WHERE id = ?1", table.name()),
            params![sql_int(id.value())?],
            |row| row.get(0),
        )
        .map_err(storage)?;
    Uid::new(&text).map_err(|error| corrupt("bookmark uid", error))
}

fn insert_region(
    transaction: &Transaction<'_>,
    recording: RecordingId,
    name: BookmarkName,
    range: TimeRange,
) -> Result<Region, BookmarkError> {
    transaction
        .execute(
            "INSERT INTO regions (recording_id, name, start_ms, end_ms, version) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                sql_int(recording.value())?,
                name.as_str(),
                sql_int(range.start().value())?,
                sql_int(range.end().value())?,
                sql_int(Version::FIRST.value())?
            ],
        )
        .map_err(storage)?;
    let id = BookmarkId::new(unsigned(transaction.last_insert_rowid())?);
    Ok(Region {
        id,
        uid: stored_uid(transaction, Table::Regions, id)?,
        name,
        range,
        version: Version::FIRST,
    })
}

fn delete_row(
    transaction: &Transaction<'_>,
    table: Table,
    id: BookmarkId,
) -> Result<(), BookmarkError> {
    transaction
        .execute(
            &format!("DELETE FROM {} WHERE id = ?1", table.name()),
            params![sql_int(id.value())?],
        )
        .map_err(storage)?;
    Ok(())
}

fn read_labels(transaction: &Transaction<'_>, recording: i64) -> Result<Vec<Label>, StorageError> {
    let mut statement = transaction
        .prepare(
            "SELECT id, name, position_ms, version, uid FROM labels \
             WHERE recording_id = ?1 ORDER BY position_ms, id",
        )
        .map_err(storage)?;
    let rows = statement
        .query_map(params![recording], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(storage)?;
    rows.map(|row| {
        let (id, name, position, version, uid) = row.map_err(storage)?;
        Ok(Label {
            id: BookmarkId::new(unsigned(id)?),
            uid: Uid::new(&uid).map_err(|error| corrupt("label uid", error))?,
            name: BookmarkName::new(&name).map_err(|error| corrupt("label name", error))?,
            position: Millis::new(unsigned(position)?),
            version: Version::new(unsigned(version)?),
        })
    })
    .collect()
}

fn read_regions(
    transaction: &Transaction<'_>,
    recording: i64,
) -> Result<Vec<Region>, StorageError> {
    let mut statement = transaction
        .prepare(
            "SELECT id, name, start_ms, end_ms, version, uid FROM regions \
             WHERE recording_id = ?1 ORDER BY start_ms, id",
        )
        .map_err(storage)?;
    let rows = statement
        .query_map(params![recording], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .map_err(storage)?;
    rows.map(|row| {
        let (id, name, start, end, version, uid) = row.map_err(storage)?;
        Ok(Region {
            id: BookmarkId::new(unsigned(id)?),
            uid: Uid::new(&uid).map_err(|error| corrupt("region uid", error))?,
            name: BookmarkName::new(&name).map_err(|error| corrupt("region name", error))?,
            range: TimeRange::new(Millis::new(unsigned(start)?), Millis::new(unsigned(end)?))
                .map_err(|error| corrupt("region range", error))?,
            version: Version::new(unsigned(version)?),
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_recording() -> (SqliteStore, RecordingId) {
        let store = SqliteStore::in_memory().unwrap();
        let recording = store.add(RecordingTitle::new("Intro").unwrap()).unwrap();
        (store, recording.id)
    }

    fn name(text: &str) -> BookmarkName {
        BookmarkName::new(text).unwrap()
    }

    fn range(start: u64, end: u64) -> TimeRange {
        TimeRange::new(Millis::new(start), Millis::new(end)).unwrap()
    }

    #[test]
    fn a_bookmark_id_is_never_used_twice() {
        let (store, id) = store_with_recording();
        let first = BookmarkRepository::add_label(&store, id, name("A"), Millis::new(1)).unwrap();
        BookmarkRepository::replace_all(&store, id, &NewBookmarks::default()).unwrap();
        let second = BookmarkRepository::add_label(&store, id, name("B"), Millis::new(2)).unwrap();
        assert_ne!(first.id, second.id);

        let region = BookmarkRepository::add_region(&store, id, name("R"), range(1, 2)).unwrap();
        BookmarkRepository::delete_region(&store, region.id, region.version).unwrap();
        let next = BookmarkRepository::add_region(&store, id, name("S"), range(3, 4)).unwrap();
        assert_ne!(region.id, next.id);
    }

    /// A connection with the schema as it was after `applied` migrations.
    fn schema_until(applied: usize) -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        register_functions(&connection, system_millis()).unwrap();
        for (index, script) in MIGRATIONS.iter().take(applied).enumerate() {
            connection.execute_batch(script).unwrap();
            connection
                .pragma_update(None, "user_version", index as i64 + 1)
                .unwrap();
        }
        connection
    }

    #[test]
    fn the_single_peer_becomes_the_first_of_the_peers() {
        use veltrunox_server_app::PeerRepository;
        let mut connection = schema_until(12);
        connection
            .execute_batch(
                r#"INSERT INTO settings (key, value) VALUES ('sync_peer',
                    '{"name":"Pi","url":"http://pi:8080","token":"vxt_t","ca_pem":null}');
                 INSERT INTO sync_counterparts (instance_id, name, synced_until_ms)
                    VALUES ('pi-id', 'Pi', 42), ('other', 'Laptop', 7);"#,
            )
            .unwrap();
        migrate(&mut connection).unwrap();
        let store = SqliteStore {
            connection: Mutex::new(connection),
        };
        let peers = store.peers().unwrap();
        assert_eq!(peers.len(), 1);
        let peer = &peers[0];
        assert_eq!(peer.instance_id.as_deref(), Some("pi-id"));
        assert_eq!(peer.config.url, "http://pi:8080");
        assert_eq!(peer.config.token, "vxt_t");
        assert_eq!(peer.config.ca_pem, None);
        assert!(peer.config.allow_plain);
        assert_eq!(peer.last_sync_ms, Some(42));
        let left: i64 = store
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM settings WHERE key = 'sync_peer'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn a_single_peer_whose_identity_is_unclear_is_taken_without_it() {
        use veltrunox_server_app::PeerRepository;
        let mut connection = schema_until(12);
        connection
            .execute_batch(
                r#"INSERT INTO settings (key, value) VALUES ('sync_peer',
                    '{"name":"Pi","url":"https://pi","token":"vxt_t","ca_pem":"pem"}');"#,
            )
            .unwrap();
        migrate(&mut connection).unwrap();
        let store = SqliteStore {
            connection: Mutex::new(connection),
        };
        let peers = store.peers().unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].instance_id, None);
        assert_eq!(peers[0].config.ca_pem.as_deref(), Some("pem"));
        assert!(!peers[0].config.allow_plain);
    }

    #[test]
    fn bookmarks_survive_the_change_to_ids_that_are_not_reused() {
        let mut connection = Connection::open_in_memory().unwrap();
        register_functions(&connection, system_millis()).unwrap();
        // The schema as it was before the migration, with a label and a region in it.
        let before = 6;
        for (index, script) in MIGRATIONS.iter().take(before).enumerate() {
            connection.execute_batch(script).unwrap();
            connection
                .pragma_update(None, "user_version", index as i64 + 1)
                .unwrap();
        }
        connection
            .execute_batch(
                "INSERT INTO recordings (id, title) VALUES (1, 'Old');
                 INSERT INTO labels (id, recording_id, name, position_ms, version) VALUES (7, 1, 'Verse', 10, 3);
                 INSERT INTO regions (id, recording_id, name, start_ms, end_ms, version) VALUES (9, 1, 'Chorus', 20, 30, 2);",
            )
            .unwrap();
        migrate(&mut connection).unwrap();
        let store = SqliteStore {
            connection: Mutex::new(connection),
        };
        let found = BookmarkRepository::list(&store, RecordingId::new(1)).unwrap();
        assert_eq!(found.labels[0].id, BookmarkId::new(7));
        assert_eq!(found.labels[0].version, Version::new(3));
        assert_eq!(found.regions[0].id, BookmarkId::new(9));
        // Rows that existed before get an identifier of their own.
        let uids: Vec<String> = store
            .connection()
            .prepare("SELECT uid FROM labels UNION ALL SELECT uid FROM regions")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(uids.len(), 2);
        assert_ne!(uids[0], uids[1]);
        // Their change time is unknown, which is stored as 0.
        let times: Vec<i64> = store
            .connection()
            .prepare("SELECT changed_ms FROM labels UNION ALL SELECT changed_ms FROM regions")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(times, [0, 0]);
        // New ids continue after the highest one.
        let label =
            BookmarkRepository::add_label(&store, RecordingId::new(1), name("New"), Millis::new(1))
                .unwrap();
        assert!(label.id.value() > 7);
    }

    #[test]
    fn waveform_and_length_are_stored_and_replaced() {
        let (store, id) = store_with_recording();
        assert_eq!(store.waveform(id).unwrap(), None);
        assert_eq!(store.stored_length(id).unwrap(), None);
        let samples: Vec<f32> = (0..300 * 1024).map(|n| (n as f32 * 0.01).sin()).collect();
        let waveform = Waveform::from_mono(&samples, 44_100);
        assert!(waveform.levels.len() > 1);
        store
            .save_waveform(id, Millis::new(6_966), &waveform)
            .unwrap();
        assert_eq!(store.waveform(id).unwrap(), Some(waveform));
        assert_eq!(store.stored_length(id).unwrap(), Some(Millis::new(6_966)));

        let shorter = Waveform::from_mono(&[0.5; 10], 8_000);
        store.save_waveform(id, Millis::new(1), &shorter).unwrap();
        assert_eq!(store.waveform(id).unwrap(), Some(shorter));
    }

    #[test]
    fn a_waveform_of_a_missing_recording_is_refused() {
        let store = SqliteStore::in_memory().unwrap();
        let missing = RecordingId::new(9);
        let waveform = Waveform::from_mono(&[0.5; 10], 8_000);
        assert!(
            store
                .save_waveform(missing, Millis::new(1), &waveform)
                .is_err()
        );
        assert_eq!(store.waveform(missing).unwrap(), None);
        assert_eq!(store.stored_length(missing).unwrap(), None);
    }

    #[test]
    fn new_recordings_start_with_default_settings() {
        let (store, id) = store_with_recording();
        assert_eq!(
            store.settings(id).unwrap(),
            Some(PlaybackSettings::default())
        );
        assert_eq!(store.settings(RecordingId::new(99)).unwrap(), None);
    }

    #[test]
    fn settings_survive_reopening_the_database_file() {
        let directory = std::env::temp_dir().join(format!("veltrunox-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("store.db");
        let settings = PlaybackSettings {
            mix: Default::default(),
            speed: Speed::new(0.7).unwrap(),
            tuning: TuningHz::new(412.0).unwrap(),
            key: KeyShift::new(-3).unwrap(),
        };
        let id = {
            let store = SqliteStore::open(&path).unwrap();
            let id = store.add(RecordingTitle::new("Intro").unwrap()).unwrap().id;
            store.save_settings(id, settings).unwrap();
            BookmarkRepository::add_label(&store, id, name("Verse"), Millis::new(5)).unwrap();
            id
        };

        let reopened = SqliteStore::open(&path).unwrap();
        assert_eq!(reopened.settings(id).unwrap(), Some(settings));
        assert_eq!(
            BookmarkRepository::list(&reopened, id)
                .unwrap()
                .labels
                .len(),
            1
        );
        // Windows does not delete files that are still open.
        drop(reopened);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn a_label_becomes_a_region_in_one_step() {
        let (store, id) = store_with_recording();
        let label =
            BookmarkRepository::add_label(&store, id, name("Verse"), Millis::new(5)).unwrap();
        let converted = BookmarkRepository::convert_label_to_region(
            &store,
            label.id,
            label.version,
            name("Verse"),
            range(5, 20),
        )
        .unwrap();
        assert_eq!(converted.recording, id);
        assert_eq!(converted.item.version, Version::FIRST);
        let listed = BookmarkRepository::list(&store, id).unwrap();
        assert!(listed.labels.is_empty());
        assert_eq!(listed.regions, vec![converted.item]);
    }

    #[test]
    fn a_region_becomes_a_label_in_one_step() {
        let (store, id) = store_with_recording();
        let region =
            BookmarkRepository::add_region(&store, id, name("Solo"), range(10, 30)).unwrap();
        let converted = BookmarkRepository::convert_region_to_label(
            &store,
            region.id,
            region.version,
            name("Solo"),
            Millis::new(10),
        )
        .unwrap();
        let listed = BookmarkRepository::list(&store, id).unwrap();
        assert!(listed.regions.is_empty());
        assert_eq!(listed.labels, vec![converted.item]);
    }

    #[test]
    fn a_stale_conversion_is_a_conflict_and_changes_nothing() {
        let (store, id) = store_with_recording();
        let label =
            BookmarkRepository::add_label(&store, id, name("Verse"), Millis::new(5)).unwrap();
        let result = BookmarkRepository::convert_label_to_region(
            &store,
            label.id,
            Version::new(label.version.value() + 7),
            name("Verse"),
            range(5, 20),
        );
        assert!(matches!(result, Err(BookmarkError::Conflict(_))));
        let listed = BookmarkRepository::list(&store, id).unwrap();
        assert_eq!(listed.labels, vec![label]);
        assert!(listed.regions.is_empty());
    }

    #[test]
    fn labels_are_listed_by_position() {
        let (store, id) = store_with_recording();
        store
            .add_label(id, name("Late"), Millis::new(9_000))
            .unwrap();
        store
            .add_label(id, name("Early"), Millis::new(1_000))
            .unwrap();
        let labels = BookmarkRepository::list(&store, id).unwrap().labels;
        let names: Vec<&str> = labels.iter().map(|label| label.name.as_str()).collect();
        assert_eq!(names, ["Early", "Late"]);
        assert_eq!(labels[0].version, Version::FIRST);
    }

    #[test]
    fn update_with_the_current_version_advances_it() {
        let (store, id) = store_with_recording();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        let updated = store
            .update_label(label.id, label.version, name("B"), Millis::new(2))
            .unwrap();
        assert_eq!(updated.recording, id);
        assert_eq!(updated.item.version, Version::new(2));
        assert_eq!(updated.item.name.as_str(), "B");
    }

    #[test]
    fn update_with_a_stale_version_is_a_conflict_and_changes_nothing() {
        let (store, id) = store_with_recording();
        let region = store
            .add_region(id, name("Chorus"), range(1_000, 2_000))
            .unwrap();
        store
            .update_region(
                region.id,
                region.version,
                name("Chorus 1"),
                range(1_000, 2_500),
            )
            .unwrap();

        let stale = store.update_region(region.id, region.version, name("Other"), range(0, 1));
        assert!(matches!(stale, Err(BookmarkError::Conflict(v)) if v == Version::new(2)));
        let regions = BookmarkRepository::list(&store, id).unwrap().regions;
        assert_eq!(regions[0].name.as_str(), "Chorus 1");
    }

    #[test]
    fn deleting_needs_the_current_version() {
        let (store, id) = store_with_recording();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        assert!(matches!(
            store.delete_label(label.id, Version::new(7)),
            Err(BookmarkError::Conflict(_))
        ));
        assert_eq!(store.delete_label(label.id, label.version).unwrap(), id);
        assert!(matches!(
            store.delete_label(label.id, label.version),
            Err(BookmarkError::NotFound)
        ));
    }

    #[test]
    fn bookmarks_need_an_existing_recording() {
        let store = SqliteStore::in_memory().unwrap();
        assert!(matches!(
            store.add_label(RecordingId::new(1), name("A"), Millis::ZERO),
            Err(BookmarkError::NotFound)
        ));
    }

    #[test]
    fn regions_may_overlap() {
        let (store, id) = store_with_recording();
        store.add_region(id, name("A"), range(0, 5_000)).unwrap();
        store
            .add_region(id, name("B"), range(2_000, 6_000))
            .unwrap();
        assert_eq!(
            BookmarkRepository::list(&store, id).unwrap().regions.len(),
            2
        );
    }

    fn sample_analysis(tempo: f64) -> RecordingAnalysis {
        RecordingAnalysis {
            tuning: TuningHz::new(442.5).unwrap(),
            tuning_confidence: Confidence::new(1.4),
            key: MusicalKey {
                tonic: PitchClass::from_semitones(1),
                mode: KeyMode::Minor,
            },
            key_confidence: Confidence::new(1.02),
            tempo: Bpm::new(tempo).unwrap(),
            tempo_confidence: Confidence::new(1.3),
        }
    }

    #[test]
    fn analysis_results_are_stored_and_replaced() {
        let (store, id) = store_with_recording();
        assert_eq!(store.analysis(id).unwrap(), None);
        store.save_analysis(id, sample_analysis(148.0)).unwrap();
        assert_eq!(store.analysis(id).unwrap(), Some(sample_analysis(148.0)));
        store.save_analysis(id, sample_analysis(120.0)).unwrap();
        assert_eq!(store.analyses().unwrap(), [(id, sample_analysis(120.0))]);
    }

    #[test]
    fn analysis_of_a_missing_recording_is_an_error() {
        let (store, _) = store_with_recording();
        assert!(
            store
                .save_analysis(RecordingId::new(99), sample_analysis(100.0))
                .is_err()
        );
    }

    #[test]
    fn only_recordings_with_audio_and_an_incomplete_scan_are_unanalysed() {
        let store = SqliteStore::in_memory().unwrap();
        let title = |text: &str| RecordingTitle::new(text).unwrap();
        store.add(title("no audio")).unwrap();
        let first = store
            .add_media(title("one"), Path::new("/a.wav"), "h1")
            .unwrap()
            .unwrap();
        let second = store
            .add_media(title("two"), Path::new("/b.wav"), "h2")
            .unwrap()
            .unwrap();
        store
            .save_analysis(first.id, sample_analysis(90.0))
            .unwrap();
        // A result without length and waveform (stored before they existed) is scanned again.
        assert_eq!(store.unanalysed().unwrap(), [first.id, second.id]);
        let waveform = Waveform::from_mono(&[0.5; 10], 8_000);
        store
            .save_waveform(first.id, Millis::new(1), &waveform)
            .unwrap();
        assert_eq!(store.unanalysed().unwrap(), [second.id]);
        // A scan whose analysis found nothing keeps the waveform; the analysis is still open.
        store
            .save_waveform(second.id, Millis::new(1), &waveform)
            .unwrap();
        assert_eq!(store.unanalysed().unwrap(), [second.id]);
    }

    #[test]
    fn renaming_and_deleting_a_recording_keep_the_rest_consistent() {
        let store = SqliteStore::in_memory().unwrap();
        let title = |text: &str| RecordingTitle::new(text).unwrap();
        let kept = store
            .add_media(title("kept"), Path::new("/k.wav"), "hk")
            .unwrap()
            .unwrap();
        let gone = store
            .add_media(title("gone"), Path::new("/g.wav"), "hg")
            .unwrap()
            .unwrap();
        store
            .save_analysis(gone.id, sample_analysis(100.0))
            .unwrap();
        store
            .save_waveform(
                gone.id,
                Millis::new(1),
                &Waveform::from_mono(&[0.5; 10], 8_000),
            )
            .unwrap();

        assert!(store.rename(kept.id, title("renamed")).unwrap());
        assert!(!store.rename(RecordingId::new(99), title("x")).unwrap());
        assert_eq!(
            store.recording_by_hash("hk").unwrap().unwrap().title,
            title("renamed")
        );

        assert!(store.delete(gone.id).unwrap());
        assert!(!store.delete(gone.id).unwrap());
        assert_eq!(store.analysis(gone.id).unwrap(), None);
        assert_eq!(store.waveform(gone.id).unwrap(), None);
        assert_eq!(store.recording_by_hash("hg").unwrap(), None);
        assert_eq!(store.media_paths().unwrap(), [PathBuf::from("/k.wav")]);
        // The hash is free again, so the same audio can be uploaded once more.
        assert!(
            store
                .add_media(title("again"), Path::new("/g2.wav"), "hg")
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn analysis_survives_reopening_the_file() {
        let path =
            std::env::temp_dir().join(format!("veltrunox-analysis-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let id = {
            let store = SqliteStore::open(&path).unwrap();
            let id = store.add(RecordingTitle::new("x").unwrap()).unwrap().id;
            store.save_analysis(id, sample_analysis(97.5)).unwrap();
            id
        };
        let reopened = SqliteStore::open(&path).unwrap();
        assert_eq!(reopened.analysis(id).unwrap(), Some(sample_analysis(97.5)));
        drop(reopened);
        std::fs::remove_file(&path).unwrap();
    }
}
