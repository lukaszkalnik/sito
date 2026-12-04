//! The analysis results in the photo cache: one row per file identity
//! (file name, size, modification time), so a moved or renamed photo keeps
//! its results and a changed file is measured again.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use super::measurement::Measurement;
use super::sharpness::EdgeWidth;
use crate::photo_cache::{CacheError, PhotoCache, to_nanos};
use crate::timeline::Photo;

/// Changes whenever a measure changes what it gives: a cache written by
/// another version has its analysis results emptied (the photos stay).
pub const ANALYSIS_VERSION: i64 = 1;

/// The key of a photo's row: its file name, size and modification time in
/// nanoseconds since the Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct AnalysisKey {
    name: String,
    size: i64,
    mtime_ns: i64,
}

impl AnalysisKey {
    /// The key of `photo`; `None` without a modification time or a file name
    /// that is valid Unicode: such a photo is measured but not stored.
    fn of(photo: &Photo) -> Option<Self> {
        Some(Self {
            name: photo.path.file_name()?.to_str()?.to_owned(),
            size: i64::try_from(photo.size).ok()?,
            mtime_ns: photo.modified.and_then(to_nanos)?,
        })
    }
}

/// Whether the results of `photo` can be stored (see [`PhotoCache::store_measurements`]).
#[must_use]
pub fn is_storable(photo: &Photo) -> bool {
    AnalysisKey::of(photo).is_some()
}

/// Sets up the `analysis` table on `conn`, emptying it if it was written by
/// another [`ANALYSIS_VERSION`]. Expects the `meta` table.
pub(crate) fn init(conn: &Connection) -> rusqlite::Result<()> {
    let version: Option<i64> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'analysis_version'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if version != Some(ANALYSIS_VERSION) {
        conn.execute("DROP TABLE IF EXISTS analysis", [])?;
        conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('analysis_version', ?1)",
            params![ANALYSIS_VERSION],
        )?;
    }
    conn.execute(
        "CREATE TABLE IF NOT EXISTS analysis (
             name       TEXT NOT NULL,
             size       INTEGER NOT NULL,
             mtime_ns   INTEGER NOT NULL,
             edge_width INTEGER,
             PRIMARY KEY (name, size, mtime_ns)
         )",
        [],
    )?;
    Ok(())
}

impl PhotoCache {
    /// The stored measurement of each of `photos` (same order), `None` for a
    /// photo not measured yet (or measured as another file: changed since,
    /// or without a modification time).
    ///
    /// # Errors
    ///
    /// Returns an error if the cache cannot be read.
    pub fn measurements(&self, photos: &[&Photo]) -> Result<Vec<Option<Measurement>>, CacheError> {
        let mut select = self.connection().prepare_cached(
            "SELECT edge_width FROM analysis WHERE name = ?1 AND size = ?2 AND mtime_ns = ?3",
        )?;
        photos
            .iter()
            .map(|photo| {
                let Some(key) = AnalysisKey::of(photo) else {
                    return Ok(None);
                };
                let width: Option<Option<i64>> = select
                    .query_row(params![key.name, key.size, key.mtime_ns], |row| row.get(0))
                    .optional()?;
                Ok(width.map(measurement_of))
            })
            .collect()
    }

    /// Stores `results`, replacing earlier ones for the same files; photos
    /// that are not [`is_storable`] are left out.
    ///
    /// # Errors
    ///
    /// Returns an error if the cache cannot be written; then nothing is stored.
    pub fn store_measurements(
        &mut self,
        results: &[(&Photo, Measurement)],
    ) -> Result<(), CacheError> {
        let transaction = self.connection_mut().transaction()?;
        {
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO analysis (name, size, mtime_ns, edge_width)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (photo, measurement) in results {
                let Some(key) = AnalysisKey::of(photo) else {
                    continue;
                };
                let width = measurement
                    .width()
                    .map(|width| i64::from(width.hundredths()));
                insert.execute(params![key.name, key.size, key.mtime_ns, width])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Removes the analysis results no cached photo matches any more (the
    /// photo was deleted or changed); returns how many were removed.
    ///
    /// # Errors
    ///
    /// Returns an error if the cache cannot be read or written; then nothing
    /// is removed.
    pub fn clean_measurements(&mut self) -> Result<usize, CacheError> {
        let known: HashSet<AnalysisKey> = self.all()?.iter().filter_map(AnalysisKey::of).collect();
        let stored = self.stored_keys()?;
        let transaction = self.connection_mut().transaction()?;
        let mut removed = 0;
        for key in stored.iter().filter(|key| !known.contains(key)) {
            removed += transaction.execute(
                "DELETE FROM analysis WHERE name = ?1 AND size = ?2 AND mtime_ns = ?3",
                params![key.name, key.size, key.mtime_ns],
            )?;
        }
        transaction.commit()?;
        Ok(removed)
    }

    fn stored_keys(&self) -> Result<Vec<AnalysisKey>, CacheError> {
        let mut select = self
            .connection()
            .prepare("SELECT name, size, mtime_ns FROM analysis")?;
        let keys = select
            .query_map([], |row| {
                Ok(AnalysisKey {
                    name: row.get(0)?,
                    size: row.get(1)?,
                    mtime_ns: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(keys)
    }
}

/// The measurement stored as `edge_width`: `NULL` for a photo that could
/// not be judged. A width outside the range of [`EdgeWidth`] (never
/// written) counts as not judged.
fn measurement_of(edge_width: Option<i64>) -> Measurement {
    edge_width
        .and_then(|width| u16::try_from(width).ok())
        .map(EdgeWidth::from)
        .into()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    use chrono::NaiveDateTime;

    use super::*;
    use crate::metadata::Orientation;
    use crate::timeline::{ExifInfo, TimeSource};

    fn photo(path: &str, size: u64, mtime_secs: Option<u64>) -> Photo {
        Photo {
            path: PathBuf::from(path),
            size,
            modified: mtime_secs.map(|secs| UNIX_EPOCH + Duration::from_secs(secs)),
            taken_at: NaiveDateTime::default(),
            time_source: TimeSource::Exif,
            exif: ExifInfo::Read {
                orientation: Orientation::NORMAL,
                camera: None,
            },
            sidecar: None,
            companion: None,
        }
    }

    fn judged(hundredths: u16) -> Measurement {
        Measurement::Judged(EdgeWidth::from(hundredths))
    }

    #[test]
    fn measurements_are_stored_and_read_back() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        let (a, b, c) = (
            photo("/g/a.jpg", 10, Some(1)),
            photo("/g/b.jpg", 20, Some(2)),
            photo("/g/c.jpg", 30, Some(3)),
        );

        cache
            .store_measurements(&[(&a, judged(180)), (&b, Measurement::Unjudged)])
            .unwrap();

        assert_eq!(
            cache.measurements(&[&a, &b, &c]).unwrap(),
            [Some(judged(180)), Some(Measurement::Unjudged), None]
        );
    }

    #[test]
    fn a_changed_size_or_modification_time_hides_the_measurement() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        cache
            .store_measurements(&[(&photo("/g/a.jpg", 10, Some(1)), judged(180))])
            .unwrap();

        let resized = photo("/g/a.jpg", 11, Some(1));
        let touched = photo("/g/a.jpg", 10, Some(2));
        assert_eq!(
            cache.measurements(&[&resized, &touched]).unwrap(),
            [None, None]
        );
    }

    #[test]
    fn a_moved_photo_keeps_its_measurement_but_a_renamed_copy_does_not() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        cache
            .store_measurements(&[(&photo("/g/a.jpg", 10, Some(1)), judged(180))])
            .unwrap();

        let moved = photo("/elsewhere/sub/a.jpg", 10, Some(1));
        let renamed = photo("/g/b.jpg", 10, Some(1));
        assert_eq!(
            cache.measurements(&[&moved, &renamed]).unwrap(),
            [Some(judged(180)), None]
        );
    }

    #[test]
    fn a_photo_without_modification_time_is_not_stored() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        let undated = photo("/g/a.jpg", 10, None);
        assert!(!is_storable(&undated));

        cache
            .store_measurements(&[(&undated, judged(180))])
            .unwrap();

        assert_eq!(cache.measurements(&[&undated]).unwrap(), [None]);
    }

    #[test]
    fn non_ascii_names_are_stored() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        let polish = photo("/zdjęcia/źrebię żółte.jpg", 10, Some(1));

        cache.store_measurements(&[(&polish, judged(222))]).unwrap();

        assert_eq!(cache.measurements(&[&polish]).unwrap(), [Some(judged(222))]);
    }

    #[test]
    fn a_new_measurement_replaces_the_old_one() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        let a = photo("/g/a.jpg", 10, Some(1));
        cache
            .store_measurements(&[(&a, Measurement::Unjudged)])
            .unwrap();
        cache.store_measurements(&[(&a, judged(150))]).unwrap();
        assert_eq!(cache.measurements(&[&a]).unwrap(), [Some(judged(150))]);
    }

    #[test]
    fn cleaning_keeps_measurements_of_cached_photos_only() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        let (kept, moved_away, gone) = (
            photo("/g/kept.jpg", 10, Some(1)),
            photo("/g/moved.jpg", 20, Some(2)),
            photo("/g/gone.jpg", 30, Some(3)),
        );
        let moved = photo("/other/moved.jpg", 20, Some(2));
        cache.store(&[kept.clone(), moved.clone()]).unwrap();
        cache
            .store_measurements(&[
                (&kept, judged(100)),
                (&moved_away, judged(200)),
                (&gone, Measurement::Unjudged),
            ])
            .unwrap();

        assert_eq!(cache.clean_measurements().unwrap(), 1);

        assert_eq!(
            cache.measurements(&[&kept, &moved, &gone]).unwrap(),
            [Some(judged(100)), Some(judged(200)), None]
        );
    }

    #[test]
    fn clearing_the_cache_empties_the_measurements() {
        let mut cache = PhotoCache::open_in_memory().unwrap();
        let a = photo("/g/a.jpg", 10, Some(1));
        cache.store(std::slice::from_ref(&a)).unwrap();
        cache.store_measurements(&[(&a, judged(100))]).unwrap();

        cache.clear().unwrap();

        assert_eq!(cache.measurements(&[&a]).unwrap(), [None]);
    }

    #[test]
    fn a_new_analysis_version_empties_only_the_measurements() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("photos.db");
        let a = photo("/g/a.jpg", 10, Some(1));
        {
            let mut cache = PhotoCache::open(&file).unwrap();
            cache.store(std::slice::from_ref(&a)).unwrap();
            cache.store_measurements(&[(&a, judged(100))]).unwrap();
        }
        Connection::open(&file)
            .unwrap()
            .execute(
                "UPDATE meta SET value = ?1 WHERE key = 'analysis_version'",
                params![ANALYSIS_VERSION - 1],
            )
            .unwrap();

        let cache = PhotoCache::open(&file).unwrap();

        assert_eq!(cache.measurements(&[&a]).unwrap(), [None]);
        assert_eq!(cache.all().unwrap().len(), 1);
    }

    #[test]
    fn measurements_outlive_a_new_cache_version() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("photos.db");
        let a = photo("/g/a.jpg", 10, Some(1));
        PhotoCache::open(&file)
            .unwrap()
            .store_measurements(&[(&a, judged(100))])
            .unwrap();
        Connection::open(&file)
            .unwrap()
            .execute("UPDATE meta SET value = 0 WHERE key = 'version'", [])
            .unwrap();

        let cache = PhotoCache::open(&file).unwrap();

        assert_eq!(cache.measurements(&[&a]).unwrap(), [Some(judged(100))]);
    }

    #[test]
    fn a_time_before_the_epoch_is_not_stored() {
        let mut early = photo("/g/a.jpg", 10, None);
        early.modified = UNIX_EPOCH.checked_sub(Duration::from_secs(1));
        assert!(!is_storable(&early));
    }
}
