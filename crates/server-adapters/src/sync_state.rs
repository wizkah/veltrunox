//! What a library sync remembers (ADR-019), kept in the same SQLite file as the library.
//! The `uid` of labels and regions, the change time of the playback settings and the
//! tombstones of deletions are written by triggers of the schema (see `sqlite.rs`); this
//! file reads them and keeps the counterparts and the state after the last sync.

use crate::sqlite::{SqliteStore, sql_int, storage, unsigned};
use rusqlite::{OptionalExtension, params};
use veltrunox_core::{BookmarkId, RecordingId, Uid};
use veltrunox_server_app::{
    BookmarkTimes, Counterpart, PeerConfig, StorageError, SyncStateRepository, Tombstone,
    TombstoneKind,
};

const INSTANCE_KEY: &str = "sync_instance_id";
const PEER_KEY: &str = "sync_peer";

fn parse_kind(name: &str) -> Result<TombstoneKind, StorageError> {
    match name {
        "recording" => Ok(TombstoneKind::Recording),
        "label" => Ok(TombstoneKind::Label),
        "region" => Ok(TombstoneKind::Region),
        "stem_set" => Ok(TombstoneKind::StemSet),
        other => Err(crate::sqlite::corrupt("tombstone kind", other)),
    }
}

/// Removes what every known counterpart has covered; with no counterpart nothing is needed.
const PURGE: &str = "DELETE FROM tombstones WHERE deleted_ms <= COALESCE(\
    (SELECT MIN(synced_until_ms) FROM sync_counterparts), 9223372036854775807)";

impl SyncStateRepository for SqliteStore {
    fn peer_config(&self) -> Result<Option<PeerConfig>, StorageError> {
        let stored: Option<String> = self
            .connection()
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![PEER_KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)?;
        let Some(text) = stored else {
            return Ok(None);
        };
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| crate::sqlite::corrupt("sync peer", error))?;
        let field = |name: &str| value[name].as_str().map(str::to_owned);
        let missing = || crate::sqlite::corrupt("sync peer", "a field is missing");
        Ok(Some(PeerConfig {
            name: field("name").ok_or_else(missing)?,
            url: field("url").ok_or_else(missing)?,
            token: field("token").ok_or_else(missing)?,
            ca_pem: field("ca_pem"),
        }))
    }

    fn save_peer_config(&self, config: &PeerConfig) -> Result<(), StorageError> {
        let text = serde_json::json!({
            "name": config.name,
            "url": config.url,
            "token": config.token,
            "ca_pem": config.ca_pem,
        })
        .to_string();
        self.connection()
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) \n                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![PEER_KEY, text],
            )
            .map_err(storage)?;
        Ok(())
    }

    fn clear_peer_config(&self) -> Result<(), StorageError> {
        self.connection()
            .execute("DELETE FROM settings WHERE key = ?1", params![PEER_KEY])
            .map_err(storage)?;
        Ok(())
    }

    fn delete_sync_base(
        &self,
        instance_id: &str,
        recording_hash: &str,
    ) -> Result<(), StorageError> {
        self.connection()
            .execute(
                "DELETE FROM sync_base WHERE instance_id = ?1 AND recording_hash = ?2",
                params![instance_id, recording_hash],
            )
            .map_err(storage)?;
        Ok(())
    }

    fn server_time_ms(&self) -> Result<u64, StorageError> {
        let now: i64 = self
            .connection()
            .query_row("SELECT now_ms()", [], |row| row.get(0))
            .map_err(storage)?;
        unsigned(now)
    }

    fn instance_id(&self) -> Result<String, StorageError> {
        let connection = self.connection();
        connection
            .execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, new_uid())",
                params![INSTANCE_KEY],
            )
            .map_err(storage)?;
        connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![INSTANCE_KEY],
                |row| row.get(0),
            )
            .map_err(storage)
    }

    fn bookmark_uid(
        &self,
        kind: TombstoneKind,
        id: BookmarkId,
    ) -> Result<Option<String>, StorageError> {
        let table = match kind {
            TombstoneKind::Label => "labels",
            TombstoneKind::Region => "regions",
            TombstoneKind::Recording | TombstoneKind::StemSet => return Ok(None),
        };
        self.connection()
            .query_row(
                &format!("SELECT uid FROM {table} WHERE id = ?1"),
                params![sql_int(id.value())?],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)
    }

    fn settings_changed_ms(&self, id: RecordingId) -> Result<Option<u64>, StorageError> {
        let time = self
            .connection()
            .query_row(
                "SELECT settings_changed_ms FROM recordings WHERE id = ?1",
                params![sql_int(id.value())?],
                |row| row.get::<_, Option<i64>>(0),
            )
            .optional()
            .map_err(storage)?
            .flatten();
        time.map(unsigned).transpose()
    }

    fn bookmark_change_times(&self, id: RecordingId) -> Result<BookmarkTimes, StorageError> {
        let connection = self.connection();
        let read = |table: &str| -> Result<std::collections::BTreeMap<Uid, u64>, StorageError> {
            let mut statement = connection
                .prepare(&format!(
                    "SELECT uid, changed_ms FROM {table} WHERE recording_id = ?1 AND changed_ms > 0"
                ))
                .map_err(storage)?;
            let rows = statement
                .query_map(params![sql_int(id.value())?], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(storage)?;
            rows.map(|row| {
                let (uid, changed) = row.map_err(storage)?;
                Ok((
                    Uid::new(&uid)
                        .map_err(|error| crate::sqlite::corrupt("bookmark uid", error))?,
                    unsigned(changed)?,
                ))
            })
            .collect()
        };
        Ok(BookmarkTimes {
            labels: read("labels")?,
            regions: read("regions")?,
        })
    }

    fn tombstones(&self) -> Result<Vec<Tombstone>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT kind, recording_hash, item, deleted_ms FROM tombstones \
                 ORDER BY deleted_ms, kind, recording_hash, item",
            )
            .map_err(storage)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(storage)?;
        rows.map(|row| {
            let (kind, recording_hash, item, deleted_ms) = row.map_err(storage)?;
            Ok(Tombstone {
                kind: parse_kind(&kind)?,
                recording_hash,
                item,
                deleted_ms: unsigned(deleted_ms)?,
            })
        })
        .collect()
    }

    fn counterparts(&self) -> Result<Vec<Counterpart>, StorageError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT instance_id, name, synced_until_ms FROM sync_counterparts \
                 ORDER BY name, instance_id",
            )
            .map_err(storage)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(storage)?;
        rows.map(|row| {
            let (instance_id, name, synced_until) = row.map_err(storage)?;
            Ok(Counterpart {
                instance_id,
                name,
                synced_until_ms: unsigned(synced_until)?,
            })
        })
        .collect()
    }

    fn record_sync(&self, counterpart: &Counterpart) -> Result<(), StorageError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        transaction
            .execute(
                "INSERT INTO sync_counterparts (instance_id, name, synced_until_ms) \
                 VALUES (?1, ?2, ?3) \
                 ON CONFLICT(instance_id) DO UPDATE SET \
                     name = excluded.name, synced_until_ms = excluded.synced_until_ms",
                params![
                    counterpart.instance_id,
                    counterpart.name,
                    sql_int(counterpart.synced_until_ms)?
                ],
            )
            .map_err(storage)?;
        transaction.execute(PURGE, []).map_err(storage)?;
        transaction.commit().map_err(storage)
    }

    fn ensure_counterpart(&self, instance_id: &str, name: &str) -> Result<(), StorageError> {
        self.connection()
            .execute(
                "INSERT OR IGNORE INTO sync_counterparts (instance_id, name, synced_until_ms) \n                 VALUES (?1, ?2, 0)",
                params![instance_id, name],
            )
            .map_err(storage)?;
        Ok(())
    }

    fn forget_counterpart(&self, instance_id: &str) -> Result<bool, StorageError> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(storage)?;
        let removed = transaction
            .execute(
                "DELETE FROM sync_counterparts WHERE instance_id = ?1",
                params![instance_id],
            )
            .map_err(storage)?;
        transaction.execute(PURGE, []).map_err(storage)?;
        transaction.commit().map_err(storage)?;
        Ok(removed > 0)
    }

    fn sync_base(
        &self,
        instance_id: &str,
        recording_hash: &str,
    ) -> Result<Option<String>, StorageError> {
        self.connection()
            .query_row(
                "SELECT snapshot FROM sync_base WHERE instance_id = ?1 AND recording_hash = ?2",
                params![instance_id, recording_hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)
    }

    fn save_sync_base(
        &self,
        instance_id: &str,
        recording_hash: &str,
        snapshot: &str,
    ) -> Result<(), StorageError> {
        self.connection()
            .execute(
                "INSERT INTO sync_base (instance_id, recording_hash, snapshot) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(instance_id, recording_hash) DO UPDATE SET snapshot = excluded.snapshot",
                params![instance_id, recording_hash, snapshot],
            )
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use veltrunox_core::StemSource;
    use veltrunox_core::{
        BookmarkName, KeyShift, Millis, NewBookmarks, NewLabel, NewRegion, RecordingTitle, Speed,
        TimeRange,
    };
    use veltrunox_server_app::{
        BookmarkRepository, MediaCatalog, RecordingRepository, StemRepository, StemSet,
    };

    /// A store whose clock the test moves, with one recording that has audio.
    fn store() -> (SqliteStore, Arc<AtomicU64>, RecordingId) {
        let now = Arc::new(AtomicU64::new(1_000));
        let clock = Arc::clone(&now);
        let store =
            SqliteStore::in_memory_with_clock(Arc::new(move || clock.load(Ordering::SeqCst)))
                .unwrap();
        let recording = store
            .add_media(
                RecordingTitle::new("Song").unwrap(),
                Path::new("song.mp3"),
                "hash-a",
            )
            .unwrap()
            .unwrap();
        (store, now, recording.id)
    }

    fn name(text: &str) -> BookmarkName {
        BookmarkName::new(text).unwrap()
    }

    fn range(start: u64, end: u64) -> TimeRange {
        TimeRange::new(Millis::new(start), Millis::new(end)).unwrap()
    }

    fn tombstone(kind: TombstoneKind, hash: &str, item: &str, at: u64) -> Tombstone {
        Tombstone {
            kind,
            recording_hash: hash.into(),
            item: item.into(),
            deleted_ms: at,
        }
    }

    #[test]
    fn the_instance_id_is_made_once_and_kept() {
        let (store, ..) = store();
        let first = store.instance_id().unwrap();
        assert_eq!(first.len(), 32);
        assert_eq!(store.instance_id().unwrap(), first);
        assert_ne!(
            SqliteStore::in_memory().unwrap().instance_id().unwrap(),
            first
        );
    }

    #[test]
    fn labels_and_regions_get_a_uid_that_stays_when_they_change() {
        let (store, _, id) = store();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        let region = store.add_region(id, name("R"), range(1, 2)).unwrap();
        let other = store.add_label(id, name("B"), Millis::new(2)).unwrap();

        let label_uid = store
            .bookmark_uid(TombstoneKind::Label, label.id)
            .unwrap()
            .unwrap();
        let region_uid = store
            .bookmark_uid(TombstoneKind::Region, region.id)
            .unwrap()
            .unwrap();
        let other_uid = store
            .bookmark_uid(TombstoneKind::Label, other.id)
            .unwrap()
            .unwrap();
        assert_eq!(label_uid.len(), 32);
        assert_ne!(label_uid, other_uid);

        store
            .update_label(label.id, label.version, name("A2"), Millis::new(5))
            .unwrap();
        store
            .update_region(region.id, region.version, name("R2"), range(3, 4))
            .unwrap();
        assert_eq!(
            store.bookmark_uid(TombstoneKind::Label, label.id).unwrap(),
            Some(label_uid)
        );
        assert_eq!(
            store
                .bookmark_uid(TombstoneKind::Region, region.id)
                .unwrap(),
            Some(region_uid)
        );
        assert_eq!(
            store
                .bookmark_uid(TombstoneKind::Label, BookmarkId::new(99))
                .unwrap(),
            None
        );
    }

    #[test]
    fn deleting_a_label_or_region_leaves_a_tombstone_with_its_uid() {
        let (store, now, id) = store();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        let region = store.add_region(id, name("R"), range(1, 2)).unwrap();
        let label_uid = store
            .bookmark_uid(TombstoneKind::Label, label.id)
            .unwrap()
            .unwrap();
        let region_uid = store
            .bookmark_uid(TombstoneKind::Region, region.id)
            .unwrap()
            .unwrap();

        now.store(2_000, Ordering::SeqCst);
        store.delete_label(label.id, label.version).unwrap();
        now.store(3_000, Ordering::SeqCst);
        store.delete_region(region.id, region.version).unwrap();

        assert_eq!(
            store.tombstones().unwrap(),
            vec![
                tombstone(TombstoneKind::Label, "hash-a", &label_uid, 2_000),
                tombstone(TombstoneKind::Region, "hash-a", &region_uid, 3_000),
            ]
        );
    }

    #[test]
    fn replacing_all_bookmarks_leaves_tombstones_for_the_old_ones() {
        let (store, _, id) = store();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        let uid = store
            .bookmark_uid(TombstoneKind::Label, label.id)
            .unwrap()
            .unwrap();
        store.replace_all(id, &Default::default()).unwrap();
        let found = store.tombstones().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].item, uid);
    }

    #[test]
    fn a_label_that_comes_back_with_its_uid_clears_the_tombstone() {
        let (store, _, id) = store();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        let uid = store
            .bookmark_uid(TombstoneKind::Label, label.id)
            .unwrap()
            .unwrap();
        store.delete_label(label.id, label.version).unwrap();
        assert_eq!(store.tombstones().unwrap().len(), 1);
        store
            .connection()
            .execute(
                "INSERT INTO labels (recording_id, name, position_ms, version, uid) \
                 VALUES (?1, 'A', 1, 1, ?2)",
                params![sql_int(id.value()).unwrap(), uid],
            )
            .unwrap();
        assert!(store.tombstones().unwrap().is_empty());
    }

    #[test]
    fn deleting_a_recording_leaves_one_tombstone_and_none_for_what_it_held() {
        let (store, now, id) = store();
        store.add_label(id, name("A"), Millis::new(1)).unwrap();
        store.add_region(id, name("R"), range(1, 2)).unwrap();
        store.put_stem_set(id, &StemSet::default()).unwrap();
        now.store(5_000, Ordering::SeqCst);
        assert!(RecordingRepository::delete(&store, id).unwrap());
        assert_eq!(
            store.tombstones().unwrap(),
            vec![tombstone(TombstoneKind::Recording, "hash-a", "", 5_000)]
        );
    }

    #[test]
    fn adding_the_recording_again_clears_its_tombstone() {
        let (store, _, id) = store();
        RecordingRepository::delete(&store, id).unwrap();
        assert_eq!(store.tombstones().unwrap().len(), 1);
        store
            .add_media(
                RecordingTitle::new("Song").unwrap(),
                Path::new("song.mp3"),
                "hash-a",
            )
            .unwrap()
            .unwrap();
        assert!(store.tombstones().unwrap().is_empty());
    }

    #[test]
    fn a_recording_without_audio_leaves_no_tombstone() {
        let store = SqliteStore::in_memory().unwrap();
        let recording = store.add(RecordingTitle::new("Seed").unwrap()).unwrap();
        RecordingRepository::delete(&store, recording.id).unwrap();
        assert!(store.tombstones().unwrap().is_empty());
    }

    #[test]
    fn stem_sets_leave_a_tombstone_unless_they_are_replaced() {
        let (store, now, id) = store();
        let set = StemSet::default();
        store.put_stem_set(id, &set).unwrap();
        store.put_stem_set(id, &set).unwrap();
        assert!(store.tombstones().unwrap().is_empty());
        now.store(7_000, Ordering::SeqCst);
        store.remove_stem_sets(id, None).unwrap();
        assert_eq!(
            store.tombstones().unwrap(),
            vec![tombstone(
                TombstoneKind::StemSet,
                "hash-a",
                set.source.as_str(),
                7_000
            )]
        );
    }

    #[test]
    fn the_change_time_of_the_settings_moves_only_when_a_setting_changes() {
        let (store, now, id) = store();
        assert_eq!(store.settings_changed_ms(id).unwrap(), None);

        let mut settings = RecordingRepository::settings(&store, id).unwrap().unwrap();
        now.store(2_000, Ordering::SeqCst);
        RecordingRepository::save_settings(&store, id, settings).unwrap();
        assert_eq!(store.settings_changed_ms(id).unwrap(), None);

        settings.speed = Speed::new(0.8).unwrap();
        RecordingRepository::save_settings(&store, id, settings).unwrap();
        assert_eq!(store.settings_changed_ms(id).unwrap(), Some(2_000));

        now.store(3_000, Ordering::SeqCst);
        RecordingRepository::save_settings(&store, id, settings).unwrap();
        assert_eq!(store.settings_changed_ms(id).unwrap(), Some(2_000));

        settings.key = KeyShift::new(2).unwrap();
        RecordingRepository::save_settings(&store, id, settings).unwrap();
        assert_eq!(store.settings_changed_ms(id).unwrap(), Some(3_000));

        let renamed = RecordingTitle::new("New").unwrap();
        now.store(4_000, Ordering::SeqCst);
        RecordingRepository::rename(&store, id, renamed).unwrap();
        assert_eq!(store.settings_changed_ms(id).unwrap(), Some(3_000));
        assert_eq!(
            store.settings_changed_ms(RecordingId::new(99)).unwrap(),
            None
        );
    }

    #[test]
    fn choosing_another_stem_set_counts_as_a_change_of_the_settings() {
        let (store, now, id) = store();
        let first = StemSet::default();
        let second = StemSet {
            source: StemSource::new("demucs").unwrap(),
            ..StemSet::default()
        };
        store.put_stem_set(id, &first).unwrap();
        store.put_stem_set(id, &second).unwrap();
        let after_adding = store.settings_changed_ms(id).unwrap();

        now.store(9_000, Ordering::SeqCst);
        store.select_stem_set(id, &second.source).unwrap();
        assert_eq!(
            store.settings_changed_ms(id).unwrap(),
            after_adding,
            "selecting the selected set changes nothing"
        );
        store.select_stem_set(id, &first.source).unwrap();
        assert_eq!(store.settings_changed_ms(id).unwrap(), Some(9_000));
    }

    #[test]
    fn a_bookmark_gets_the_time_it_was_made_and_the_time_of_each_real_change() {
        let (store, now, id) = store();
        now.store(2_000, Ordering::SeqCst);
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        let region = store.add_region(id, name("R"), range(1, 2)).unwrap();
        let times = store.bookmark_change_times(id).unwrap();
        assert_eq!(times.labels.values().copied().collect::<Vec<_>>(), [2_000]);
        assert_eq!(times.regions.values().copied().collect::<Vec<_>>(), [2_000]);

        now.store(3_000, Ordering::SeqCst);
        // The same content again raises the version but is no change.
        let label = store
            .update_label(label.id, label.version, name("A"), Millis::new(1))
            .unwrap()
            .item;
        assert_eq!(store.bookmark_change_times(id).unwrap(), times);

        store
            .update_label(label.id, label.version, name("A"), Millis::new(9))
            .unwrap();
        store
            .update_region(region.id, region.version, name("R2"), range(1, 2))
            .unwrap();
        let after = store.bookmark_change_times(id).unwrap();
        assert_eq!(after.labels.values().copied().collect::<Vec<_>>(), [3_000]);
        assert_eq!(after.regions.values().copied().collect::<Vec<_>>(), [3_000]);
        assert_eq!(
            after.labels.keys().collect::<Vec<_>>(),
            times.labels.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn replacing_the_bookmarks_keeps_the_time_of_those_that_come_back_unchanged() {
        let (store, now, id) = store();
        now.store(2_000, Ordering::SeqCst);
        let kept = store.add_label(id, name("Kept"), Millis::new(1)).unwrap();
        let moved = store.add_label(id, name("Moved"), Millis::new(2)).unwrap();
        let region = store.add_region(id, name("R"), range(1, 2)).unwrap();
        let uid_of = |kind, id| store.bookmark_uid(kind, id).unwrap().unwrap();
        let kept_uid = uid_of(TombstoneKind::Label, kept.id);
        let moved_uid = uid_of(TombstoneKind::Label, moved.id);
        let region_uid = uid_of(TombstoneKind::Region, region.id);

        now.store(5_000, Ordering::SeqCst);
        let replacement = NewBookmarks {
            labels: vec![
                NewLabel {
                    uid: Some(Uid::new(&kept_uid).unwrap()),
                    name: name("Kept"),
                    position: Millis::new(1),
                },
                NewLabel {
                    uid: Some(Uid::new(&moved_uid).unwrap()),
                    name: name("Moved"),
                    position: Millis::new(7),
                },
                NewLabel {
                    uid: None,
                    name: name("New"),
                    position: Millis::new(3),
                },
            ],
            regions: vec![NewRegion {
                uid: Some(Uid::new(&region_uid).unwrap()),
                name: name("R"),
                range: range(1, 2),
            }],
        };
        store.replace_all(id, &replacement).unwrap();

        let times = store.bookmark_change_times(id).unwrap();
        assert_eq!(times.labels[&Uid::new(&kept_uid).unwrap()], 2_000);
        assert_eq!(times.labels[&Uid::new(&moved_uid).unwrap()], 5_000);
        assert_eq!(times.regions[&Uid::new(&region_uid).unwrap()], 2_000);
        let others: Vec<_> = times.labels.values().copied().collect();
        assert_eq!(others.len(), 3);
        assert_eq!(others.iter().filter(|time| **time == 5_000).count(), 2);
    }

    #[test]
    fn tombstones_stay_until_every_counterpart_has_covered_them() {
        let (store, now, id) = store();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        now.store(2_000, Ordering::SeqCst);
        store.delete_label(label.id, label.version).unwrap();

        let known = |instance: &str, until: u64| Counterpart {
            instance_id: instance.into(),
            name: instance.into(),
            synced_until_ms: until,
        };
        store.record_sync(&known("pi", 1_500)).unwrap();
        assert_eq!(store.tombstones().unwrap().len(), 1);

        store.record_sync(&known("laptop", 2_500)).unwrap();
        assert_eq!(
            store.tombstones().unwrap().len(),
            1,
            "the Pi has not covered it"
        );

        store.record_sync(&known("pi", 2_000)).unwrap();
        assert!(store.tombstones().unwrap().is_empty());
        assert_eq!(store.counterparts().unwrap().len(), 2);
    }

    #[test]
    fn forgetting_the_last_laggard_releases_the_tombstones() {
        let (store, now, id) = store();
        let label = store.add_label(id, name("A"), Millis::new(1)).unwrap();
        now.store(2_000, Ordering::SeqCst);
        store.delete_label(label.id, label.version).unwrap();
        store
            .record_sync(&Counterpart {
                instance_id: "pi".into(),
                name: "Pi".into(),
                synced_until_ms: 100,
            })
            .unwrap();
        assert_eq!(store.tombstones().unwrap().len(), 1);
        assert!(store.forget_counterpart("pi").unwrap());
        assert!(!store.forget_counterpart("pi").unwrap());
        assert!(store.tombstones().unwrap().is_empty());
    }

    #[test]
    fn the_peer_is_kept_replaced_and_cleared_and_never_shown_with_its_token() {
        let (store, ..) = store();
        assert_eq!(store.peer_config().unwrap(), None);
        let config = PeerConfig {
            name: "Pi".into(),
            url: "https://pinsplayer.local".into(),
            token: "vxt_secret".into(),
            ca_pem: Some("-----BEGIN CERTIFICATE-----".into()),
        };
        store.save_peer_config(&config).unwrap();
        assert_eq!(store.peer_config().unwrap(), Some(config.clone()));
        assert!(!format!("{config:?}").contains("vxt_secret"));

        let other = PeerConfig {
            ca_pem: None,
            name: "Other".into(),
            ..config
        };
        store.save_peer_config(&other).unwrap();
        assert_eq!(store.peer_config().unwrap(), Some(other));
        store.clear_peer_config().unwrap();
        assert_eq!(store.peer_config().unwrap(), None);
    }

    #[test]
    fn the_base_of_one_recording_can_be_forgotten() {
        let (store, ..) = store();
        store
            .record_sync(&Counterpart {
                instance_id: "pi".into(),
                name: "Pi".into(),
                synced_until_ms: 1,
            })
            .unwrap();
        store.save_sync_base("pi", "a", "{}").unwrap();
        store.save_sync_base("pi", "b", "{}").unwrap();
        store.delete_sync_base("pi", "a").unwrap();
        assert_eq!(store.sync_base("pi", "a").unwrap(), None);
        assert!(store.sync_base("pi", "b").unwrap().is_some());
    }

    #[test]
    fn the_sync_base_is_kept_per_counterpart_and_recording_and_goes_with_the_counterpart() {
        let (store, ..) = store();
        store
            .record_sync(&Counterpart {
                instance_id: "pi".into(),
                name: "Pi".into(),
                synced_until_ms: 1,
            })
            .unwrap();
        assert_eq!(store.sync_base("pi", "hash-a").unwrap(), None);
        store.save_sync_base("pi", "hash-a", "{\"one\":1}").unwrap();
        store.save_sync_base("pi", "hash-a", "{\"two\":2}").unwrap();
        assert_eq!(
            store.sync_base("pi", "hash-a").unwrap().as_deref(),
            Some("{\"two\":2}")
        );
        assert_eq!(store.sync_base("pi", "hash-b").unwrap(), None);
        assert!(store.save_sync_base("unknown", "hash-a", "{}").is_err());

        store.forget_counterpart("pi").unwrap();
        assert_eq!(store.sync_base("pi", "hash-a").unwrap(), None);
    }

    #[test]
    fn many_labels_all_get_different_uids() {
        let (store, _, id) = store();
        for position in 0..20 {
            store
                .add_label(id, name("L"), Millis::new(position))
                .unwrap();
        }
        let uids: std::collections::HashSet<String> = store
            .connection()
            .prepare("SELECT uid FROM labels")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(uids.len(), 20);
    }
}
