//! The colours of regions in the settings table of SQLite.

use crate::sqlite::{SqliteStore, corrupt, storage};
use rusqlite::{OptionalExtension, params};
use veltrunox_core::RegionColors;
use veltrunox_protocol::{RegionColorsDto, region_colors_from_dto, region_colors_to_dto};
use veltrunox_server_app::{RegionColorRepository, StorageError};

const REGION_COLORS_KEY: &str = "region_colors";

impl RegionColorRepository for SqliteStore {
    fn region_colors(&self) -> Result<RegionColors, StorageError> {
        let stored = self
            .connection()
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![REGION_COLORS_KEY],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(storage)?;
        let Some(text) = stored else {
            return Ok(RegionColors::standard());
        };
        let dto: RegionColorsDto =
            serde_json::from_str(&text).map_err(|error| corrupt("region colours", error))?;
        region_colors_from_dto(&dto).map_err(|error| corrupt("region colours", error))
    }

    fn set_region_colors(&self, colors: &RegionColors) -> Result<(), StorageError> {
        let text = serde_json::to_string(&region_colors_to_dto(colors))
            .map_err(|error| StorageError(error.to_string()))?;
        self.connection()
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![REGION_COLORS_KEY, text],
            )
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veltrunox_core::RegionColor;

    #[test]
    fn the_standard_list_until_one_is_stored() {
        let store = SqliteStore::in_memory().unwrap();
        assert_eq!(store.region_colors().unwrap(), RegionColors::standard());
        let own = RegionColors::new(vec![RegionColor::new("Riff", 0x123456).unwrap()]).unwrap();
        store.set_region_colors(&own).unwrap();
        assert_eq!(store.region_colors().unwrap(), own);
    }
}
