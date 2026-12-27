//! Remembers what was in each design, so folders open quickly next time.
//!
//! Everything here can be worked out again from the designs, so problems with
//! the cache are never shown to the user. The worst outcome is a slower visit.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

use shew_design::Fingerprint;

use crate::drives::without_letter;
use crate::{Examined, FileStamp, Outcome};

/// Increase this whenever designs would be read or drawn differently, or the
/// table changes. Older caches are then thrown away.
const VERSION: i32 = 6;

/// The last version without `viewed`. Everything else is the same.
const VERSION_WITHOUT_VIEWED: i32 = 5;

/// Which thumbnails go when there are too many. They're drawn again when needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum RemoveFirst {
    LeastRecentlyViewed,
    /// Those drawn longest ago.
    Oldest,
}

pub struct Cache {
    connection: Connection,
}

/// What is remembered about a design.
pub(crate) type Known = (Outcome, Option<Fingerprint>);

struct Row {
    size: i64,
    modified: i64,
    colours: String,
    outcome: String,
    fingerprint: Option<Vec<u8>>,
}

impl Cache {
    /// Opens the cache, starting again if it is damaged or out of date. If the
    /// disk can't be used at all, the cache only lasts until the app closes.
    pub fn open(path: &Path) -> Self {
        let cache = Self::try_open(path)
            .or_else(|_| {
                remove(path);
                Self::try_open(path)
            })
            .unwrap_or_else(|_| Self::in_memory());
        // `tidy` can take longer than anyone should wait. Whatever couldn't be
        // saved is worked out again.
        let _ = cache.connection.busy_timeout(Duration::from_millis(100));
        cache
    }

    pub fn in_memory() -> Self {
        Connection::open_in_memory()
            .and_then(Self::prepare)
            .expect("SQLite can always make a database in memory")
    }

    fn try_open(path: &Path) -> rusqlite::Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    fn prepare(connection: Connection) -> rusqlite::Result<Self> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // Losing the last few entries in a power cut does no harm.
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        let version: i32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version == VERSION_WITHOUT_VIEWED {
            connection.execute_batch("ALTER TABLE design ADD COLUMN viewed INTEGER;")?;
        } else if version != VERSION {
            connection.execute_batch(
                "DROP TABLE IF EXISTS design;
                 CREATE TABLE design (
                     folder TEXT NOT NULL,
                     file TEXT NOT NULL,
                     size INTEGER NOT NULL,
                     modified INTEGER NOT NULL,
                     colours TEXT NOT NULL,
                     outcome TEXT NOT NULL,
                     fingerprint BLOB,
                     thumbnail_size INTEGER NOT NULL,
                     thumbnail BLOB,
                     viewed INTEGER,
                     UNIQUE (folder, file)
                 );",
            )?;
        }
        if version != VERSION {
            // The date comes after the thumbnail, so finding it without this
            // would mean reading them all.
            connection.execute_batch(
                "CREATE INDEX IF NOT EXISTS design_viewed ON design (viewed, thumbnail_size);",
            )?;
            connection.pragma_update(None, "user_version", VERSION)?;
        }
        // Fails here, not later, if the table is missing or damaged at the start.
        connection
            .query_row("SELECT rowid FROM design LIMIT 1", [], |_| Ok(()))
            .optional()?;
        Ok(Self { connection })
    }

    /// Finds the designs that are remembered and haven't changed. All of them
    /// must be in `folder`. The results are in the same order as `files`.
    pub fn outcomes(&self, folder: &Path, files: &[FileStamp]) -> Vec<Option<Outcome>> {
        self.find(folder, files, false)
            .into_iter()
            .map(|known| Some(known?.0))
            .collect()
    }

    /// Like `outcomes`, with fingerprints as well.
    pub(crate) fn known(&self, folder: &Path, files: &[FileStamp]) -> Vec<Option<Known>> {
        self.find(folder, files, true)
    }

    fn find(
        &self,
        folder: &Path,
        files: &[FileStamp],
        with_fingerprints: bool,
    ) -> Vec<Option<Known>> {
        let known = self.folder(folder, with_fingerprints).unwrap_or_default();
        files
            .iter()
            .map(|file| {
                let row = known.get(file.path.file_name()?.to_str()?)?;
                if (row.size, row.modified, &row.colours)
                    != (file.size as i64, file.modified, &file.colours)
                {
                    return None;
                }
                let fingerprint = row.fingerprint.as_deref();
                Some((
                    serde_json::from_str(&row.outcome).ok()?,
                    fingerprint.and_then(Fingerprint::from_bytes),
                ))
            })
            .collect()
    }

    fn folder(
        &self,
        folder: &Path,
        with_fingerprints: bool,
    ) -> rusqlite::Result<HashMap<String, Row>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT file, size, modified, colours, outcome, iif(?2, fingerprint, NULL)
             FROM design WHERE folder = ?1",
        )?;
        let rows = statement.query_map(
            params![folder.to_str().map(without_letter), with_fingerprints],
            |row| {
                Ok((
                    row.get(0)?,
                    Row {
                        size: row.get(1)?,
                        modified: row.get(2)?,
                        colours: row.get(3)?,
                        outcome: row.get(4)?,
                        fingerprint: row.get(5)?,
                    },
                ))
            },
        )?;
        rows.collect()
    }

    pub fn thumbnail(&self, file: &FileStamp) -> Option<Vec<u8>> {
        let (folder, name) = split(&file.path)?;
        self.connection
            .prepare_cached(
                "SELECT thumbnail FROM design
                 WHERE folder = ?1 AND file = ?2 AND size = ?3 AND modified = ?4
                     AND colours = ?5",
            )
            .and_then(|mut statement| {
                statement
                    .query_row(
                        params![folder, name, file.size as i64, file.modified, file.colours],
                        |row| row.get(0),
                    )
                    .optional()
            })
            .ok()
            .flatten()
            .flatten()
    }

    pub fn remember(&self, file: &FileStamp, examined: &Examined) {
        let Some((folder, name)) = split(&file.path) else {
            return;
        };
        let Ok(outcome) = serde_json::to_string(&examined.outcome) else {
            return;
        };
        // If this fails, the design is simply read again next time.
        let _ = self
            .connection
            .prepare_cached(
                "INSERT OR REPLACE INTO design
                 (folder, file, size, modified, colours, outcome, fingerprint, thumbnail_size,
                     thumbnail, viewed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )
            .and_then(|mut statement| {
                statement.execute(params![
                    folder,
                    name,
                    file.size as i64,
                    file.modified,
                    file.colours,
                    outcome,
                    examined.fingerprint.as_ref().map(|f| f.as_bytes()),
                    examined.thumbnail.as_ref().map_or(0, Vec::len) as i64,
                    examined.thumbnail,
                    today(),
                ])
            });
    }

    /// Keeps what is known about a design when its file moves.
    pub fn file_moved(&self, from: &Path, to: &Path) {
        if let (Some(from), Some(to)) = (split(from), split(to)) {
            // If this fails, the design is simply read again.
            let _ = self.connection.execute(
                "UPDATE OR REPLACE design SET folder = ?3, file = ?4
                 WHERE folder = ?1 AND file = ?2",
                [from.0, from.1, to.0, to.1],
            );
        }
    }

    /// Uses what is known about a design for a copy of it.
    pub fn file_copied(&self, from: &Path, to: &Path) {
        if let (Some(from), Some(to)) = (split(from), split(to)) {
            let _ = self.connection.execute(
                "INSERT OR REPLACE INTO design
                 SELECT ?3, ?4, size, modified, colours, outcome, fingerprint, thumbnail_size,
                     thumbnail, viewed
                 FROM design WHERE folder = ?1 AND file = ?2",
                [from.0, from.1, to.0, to.1],
            );
        }
    }

    /// Keeps what is known about the designs in a folder, and in any folders
    /// inside it, when it is moved or renamed.
    pub fn folder_moved(&self, from: &Path, to: &Path) {
        if let (Some(from), Some(to)) = (from.to_str(), to.to_str()) {
            let (from, to) = (without_letter(from), without_letter(to));
            let _ = self.connection.execute(
                "UPDATE OR REPLACE design SET folder = ?2 || substr(folder, length(?1) + 1)
                 WHERE folder = ?1 OR substr(folder, 1, length(?1) + 1) = ?1 || ?3",
                [from, to, std::path::MAIN_SEPARATOR_STR],
            );
        }
    }

    /// Uses what is known about the designs in a folder for a copy of it.
    pub fn folder_copied(&self, from: &Path, to: &Path) {
        if let (Some(from), Some(to)) = (from.to_str(), to.to_str()) {
            let (from, to) = (without_letter(from), without_letter(to));
            let _ = self.connection.execute(
                "INSERT OR REPLACE INTO design
                 SELECT ?2 || substr(folder, length(?1) + 1), file, size, modified, colours, outcome,
                     fingerprint, thumbnail_size, thumbnail, viewed
                 FROM design
                 WHERE folder = ?1 OR substr(folder, 1, length(?1) + 1) = ?1 || ?3",
                [from, to, std::path::MAIN_SEPARATOR_STR],
            );
        }
    }

    /// Notes which designs' thumbnails have just been on screen. `day` is
    /// usually today, and each design is only saved once for it.
    pub(crate) fn viewed(&self, paths: &[PathBuf], day: i64) {
        // If this fails, they may be removed sooner than they should be.
        let _ = self.try_viewed(paths, day);
    }

    fn try_viewed(&self, paths: &[PathBuf], day: i64) -> rusqlite::Result<()> {
        let transaction = self.connection.unchecked_transaction()?;
        for path in paths {
            if let Some((folder, name)) = split(path) {
                transaction
                    .prepare_cached(
                        "UPDATE design SET viewed = ?3
                         WHERE folder = ?1 AND file = ?2 AND viewed IS NOT ?3",
                    )?
                    .execute(params![folder, name, day])?;
            }
        }
        transaction.commit()
    }

    /// How many bytes the thumbnails take up.
    pub fn thumbnail_bytes(path: &Path) -> u64 {
        Self::try_open(path)
            .and_then(|cache| {
                let sum = "SELECT coalesce(sum(thumbnail_size), 0) FROM design";
                cache.connection.query_row(sum, [], |row| row.get(0))
            })
            .map_or(0, |bytes: i64| bytes.max(0) as u64)
    }

    /// Checks the whole cache, then removes thumbnails until the rest take up no
    /// more than `limit` bytes, and makes the file smaller. This can take a
    /// while, so it's for a background thread. It has its own connection, so
    /// that the cache can still be used.
    pub fn tidy(path: &Path, limit: u64, first: RemoveFirst) {
        let Ok(cache) = Self::try_open(path) else {
            return;
        };
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let tidied = cache
            .check()
            .and_then(|()| cache.trim_thumbnails(limit, first))
            .and_then(|()| cache.shrink());
        if let Err(rusqlite::Error::SqliteFailure(error, _)) = tidied
            && error.code == rusqlite::ErrorCode::DatabaseCorrupt
        {
            // It may be in use, so start again next time the app opens.
            let _ = cache.connection.pragma_update(None, "user_version", 0);
        }
    }

    /// Fails if the table is damaged anywhere.
    fn check(&self) -> rusqlite::Result<()> {
        // An index could answer this without looking at the table.
        let all = "SELECT total(thumbnail_size) FROM design NOT INDEXED";
        self.connection.query_row(all, [], |_| Ok(()))
    }

    fn trim_thumbnails(&self, limit: i64, first: RemoveFirst) -> rusqlite::Result<()> {
        // Later rows were added later. Those with no date were there before dates
        // were kept, so they were viewed before any others.
        let best_first = match first {
            RemoveFirst::LeastRecentlyViewed => "viewed DESC, rowid DESC",
            RemoveFirst::Oldest => "rowid DESC",
        };
        // Work out what to drop first, because that doesn't hold up anything
        // else. Then drop a few at a time, because each time does.
        let unwanted: Vec<i64> = self
            .connection
            .prepare(&format!(
                "SELECT rowid FROM (
                     SELECT rowid, thumbnail_size,
                         sum(thumbnail_size) OVER (ORDER BY {best_first}) AS total
                     FROM design
                 ) WHERE total > ?1 AND thumbnail_size > 0"
            ))?
            .query_map([limit], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        for some in unwanted.chunks(200) {
            let transaction = self.connection.unchecked_transaction()?;
            for row in some {
                transaction
                    .prepare_cached(
                        "UPDATE design SET thumbnail = NULL, thumbnail_size = 0 WHERE rowid = ?1",
                    )?
                    .execute([row])?;
            }
            transaction.commit()?;
        }
        Ok(())
    }

    /// Gives back the space that removed thumbnails took up. Until then, it's
    /// only kept for new ones.
    fn shrink(&self) -> rusqlite::Result<()> {
        let number = |name| {
            self.connection
                .pragma_query_value(None, name, |row| row.get::<_, i64>(0))
        };
        // It means writing out everything that's left, so a little isn't worth
        // it, and would soon be used again anyway.
        if number("freelist_count")? * 8 < number("page_count")? {
            return Ok(());
        }
        // SQLite can also do this a bit at a time, but that takes hours for a
        // big file.
        self.connection.execute_batch("VACUUM")?;
        // The file itself only changes now.
        self.connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
    }
}

/// The number of days since 1970.
pub(crate) fn today() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |time| (time.as_secs() / (24 * 60 * 60)) as i64)
}

/// The folder, as it's stored in the cache, and the file name.
fn split(path: &Path) -> Option<(&str, &str)> {
    let folder = without_letter(path.parent()?.to_str()?);
    Some((folder, path.file_name()?.to_str()?))
}

fn remove(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        let _ = std::fs::remove_file(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(name: &str) -> FileStamp {
        FileStamp {
            path: Path::new("/designs").join(name),
            size: 10,
            modified: 20,
            colours: String::new(),
        }
    }

    fn examined(thumbnail: Option<Vec<u8>>) -> Examined {
        Examined {
            outcome: Outcome::Failed {
                message: "example".into(),
            },
            thumbnail,
            fingerprint: None,
        }
    }

    /// Stands in for Windows paths, which only Windows can split up.
    #[test]
    fn a_changed_drive_letter_makes_no_difference() {
        let cache = Cache::in_memory();
        let on = |drive: &str| {
            let mut file = stamp("a.pes");
            file.path = Path::new(&format!(r"{drive}:\Roses")).join("a.pes");
            file
        };
        cache.remember(&on("E"), &examined(Some(vec![1])));
        let known = |drive: &str| {
            let folder = format!(r"{drive}:\Roses");
            cache.outcomes(Path::new(&folder), &[on(drive)])[0].is_some()
        };
        assert!(known("E") && known("F"));
        assert_eq!(cache.thumbnail(&on("F")), Some(vec![1]));

        // The same place on another drive, but a different file.
        let other = FileStamp {
            size: 11,
            ..on("C")
        };
        assert_eq!(cache.thumbnail(&other), None);

        let (from, to) = (Path::new(r"F:\Roses"), Path::new(r"C:\Tulips"));
        cache.folder_moved(from, to);
        assert!(!known("E"));
        let mut moved = on("G");
        moved.path = Path::new(r"G:\Tulips").join("a.pes");
        assert!(cache.thumbnail(&moved).is_some());
    }

    #[test]
    fn drops_the_oldest_thumbnails_but_keeps_their_details() {
        let cache = Cache::in_memory();
        for name in ["old.pes", "middle.pes", "new.pes"] {
            cache.remember(&stamp(name), &examined(Some(vec![0; 100])));
        }
        cache.trim_thumbnails(250, RemoveFirst::Oldest).unwrap();

        assert_eq!(cache.thumbnail(&stamp("old.pes")), None);
        assert!(cache.thumbnail(&stamp("middle.pes")).is_some());
        assert!(cache.thumbnail(&stamp("new.pes")).is_some());
        let outcomes = cache.outcomes(Path::new("/designs"), &[stamp("old.pes")]);
        assert!(outcomes[0].is_some());
    }

    #[test]
    fn keeps_what_was_viewed_most_recently() {
        let cache = Cache::in_memory();
        let names = ["1.pes", "2.pes", "3.pes", "4.pes"];
        for name in names {
            cache.remember(&stamp(name), &examined(Some(vec![0; 100])));
        }
        // As if they were all there before dates were kept.
        cache
            .connection
            .execute("UPDATE design SET viewed = NULL", [])
            .unwrap();
        cache.viewed(&[stamp("1.pes").path], 500);
        cache.viewed(&[stamp("2.pes").path], 400);
        cache.viewed(&[stamp("2.pes").path, stamp("missing.pes").path], 501);
        let left = |limit| {
            cache
                .trim_thumbnails(limit, RemoveFirst::LeastRecentlyViewed)
                .unwrap();
            names.map(|name| cache.thumbnail(&stamp(name)).is_some())
        };
        assert_eq!(left(300), [true, true, false, true]);
        assert_eq!(left(200), [true, true, false, false]);
        assert_eq!(left(100), [false, true, false, false]);
        assert_eq!(left(0), [false; 4]);
    }

    #[test]
    fn makes_the_file_smaller_and_keeps_the_details() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("cache.db");
        let cache = Cache::open(&path);
        let files: Vec<_> = (0..200).map(|i| stamp(&format!("{i}.pes"))).collect();
        for file in &files {
            cache.remember(file, &examined(Some(vec![7; 50_000])));
        }
        assert_eq!(Cache::thumbnail_bytes(&path), 10_000_000);
        // The app is still using it.
        Cache::tidy(&path, 1_000_000, RemoveFirst::Oldest);
        assert_eq!(Cache::thumbnail_bytes(&path), 1_000_000);
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size < 2_000_000, "{size}");
        let known = cache.outcomes(Path::new("/designs"), &files);
        assert_eq!(known.iter().flatten().count(), 200);
        assert!(cache.thumbnail(&files[199]).is_some());
    }

    #[test]
    fn keeps_a_cache_from_before_dates_were_kept() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("cache.db");
        let cache = Cache::open(&path);
        cache.remember(&stamp("a.pes"), &examined(Some(vec![1])));
        cache
            .connection
            .execute_batch(
                "DROP INDEX design_viewed;
                 ALTER TABLE design DROP COLUMN viewed;
                 PRAGMA user_version = 5;",
            )
            .unwrap();
        drop(cache);

        let cache = Cache::open(&path);
        assert_eq!(cache.thumbnail(&stamp("a.pes")), Some(vec![1]));
        cache.viewed(&[stamp("a.pes").path], 3);
        let copy = Path::new("/designs/b.pes");
        cache.file_copied(&stamp("a.pes").path, copy);
        let days = "SELECT count(*) FROM design WHERE viewed = 3";
        let count: i64 = cache
            .connection
            .query_row(days, [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn starts_again_after_finding_damage_in_the_middle() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("cache.db");
        let files: Vec<_> = (0..300).map(|i| stamp(&format!("{i}.pes"))).collect();
        let known = |cache: &Cache| {
            let outcomes = cache.outcomes(Path::new("/designs"), &files);
            outcomes.iter().flatten().count()
        };
        let cache = Cache::open(&path);
        for file in &files {
            cache.remember(file, &examined(Some(vec![7; 2000])));
        }
        drop(cache);
        Cache::tidy(&path, u64::MAX, RemoveFirst::Oldest);
        assert_eq!(known(&Cache::open(&path)), 300);

        let mut data = std::fs::read(&path).unwrap();
        let middle = data.len() / 2;
        data[middle..middle + 100_000].fill(0xff);
        std::fs::write(&path, data).unwrap();
        Cache::tidy(&path, u64::MAX, RemoveFirst::Oldest);

        let cache = Cache::open(&path);
        assert_eq!(known(&cache), 0);
        cache.remember(&files[0], &examined(None));
        assert_eq!(known(&cache), 1);
    }

    #[test]
    fn ignores_caches_from_other_versions() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("cache.db");
        let cache = Cache::open(&path);
        cache.remember(&stamp("a.pes"), &examined(None));
        cache
            .connection
            .pragma_update(None, "user_version", VERSION + 1)
            .unwrap();
        drop(cache);

        let outcomes = Cache::open(&path).outcomes(Path::new("/designs"), &[stamp("a.pes")]);
        assert_eq!(outcomes, [None]);
    }
}
