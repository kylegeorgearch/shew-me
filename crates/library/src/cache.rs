//! Remembers what was in each design, so folders open quickly next time.
//!
//! Everything here can be worked out again from the designs, so problems with
//! the cache are never shown to the user. The worst outcome is a slower visit.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::drives::without_letter;
use crate::{Examined, FileStamp, Outcome};

/// Increase this whenever designs would be read or drawn differently, or the
/// table changes. Older caches are then thrown away.
const VERSION: i32 = 4;

/// Past this, the oldest thumbnails are dropped and drawn again when needed.
const MAX_THUMBNAIL_BYTES: i64 = 1024 * 1024 * 1024;

pub struct Cache {
    connection: Connection,
}

impl Cache {
    /// Opens the cache, starting again if it is damaged or out of date. If the
    /// disk can't be used at all, the cache only lasts until the app closes.
    pub fn open(path: &Path) -> Self {
        Self::try_open(path)
            .or_else(|_| {
                remove(path);
                Self::try_open(path)
            })
            .unwrap_or_else(|_| Self::in_memory())
    }

    pub fn in_memory() -> Self {
        Connection::open_in_memory()
            .and_then(Self::prepare)
            .expect("SQLite can always make a database in memory")
    }

    fn try_open(path: &Path) -> rusqlite::Result<Self> {
        let cache = Self::prepare(Connection::open(path)?)?;
        cache.trim_thumbnails(MAX_THUMBNAIL_BYTES)?;
        Ok(cache)
    }

    fn prepare(connection: Connection) -> rusqlite::Result<Self> {
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // Losing the last few entries in a power cut does no harm.
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        let version: i32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != VERSION {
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
                     UNIQUE (folder, file)
                 );",
            )?;
            connection.pragma_update(None, "user_version", VERSION)?;
        }
        // Fails here, not later, if the table is damaged.
        connection.query_row("SELECT count(*) FROM design", [], |_| Ok(()))?;
        Ok(Self { connection })
    }

    /// Finds the designs that are remembered and haven't changed. All of them
    /// must be in `folder`. The results are in the same order as `files`.
    pub fn outcomes(&self, folder: &Path, files: &[FileStamp]) -> Vec<Option<Outcome>> {
        let known = self.folder(folder).unwrap_or_default();
        files
            .iter()
            .map(|file| {
                let (size, modified, colours, outcome) =
                    known.get(file.path.file_name()?.to_str()?)?;
                if (*size, *modified, colours) != (file.size as i64, file.modified, &file.colours) {
                    return None;
                }
                serde_json::from_str(outcome).ok()
            })
            .collect()
    }

    fn folder(
        &self,
        folder: &Path,
    ) -> rusqlite::Result<HashMap<String, (i64, i64, String, String)>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT file, size, modified, colours, outcome FROM design WHERE folder = ?1",
        )?;
        let rows = statement.query_map([folder.to_str().map(without_letter)], |row| {
            Ok((
                row.get(0)?,
                (row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?),
            ))
        })?;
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
                     thumbnail)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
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
                     thumbnail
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
                     fingerprint, thumbnail_size, thumbnail
                 FROM design
                 WHERE folder = ?1 OR substr(folder, 1, length(?1) + 1) = ?1 || ?3",
                [from, to, std::path::MAIN_SEPARATOR_STR],
            );
        }
    }

    fn trim_thumbnails(&self, limit: i64) -> rusqlite::Result<()> {
        self.connection.execute(
            "UPDATE design SET thumbnail = NULL, thumbnail_size = 0 WHERE rowid IN (
                 SELECT rowid FROM (
                     SELECT rowid, sum(thumbnail_size) OVER (ORDER BY rowid DESC) AS newer
                     FROM design
                 ) WHERE newer > ?1
             ) AND thumbnail_size > 0",
            [limit],
        )?;
        Ok(())
    }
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
        cache.trim_thumbnails(250).unwrap();

        assert_eq!(cache.thumbnail(&stamp("old.pes")), None);
        assert!(cache.thumbnail(&stamp("middle.pes")).is_some());
        assert!(cache.thumbnail(&stamp("new.pes")).is_some());
        let outcomes = cache.outcomes(Path::new("/designs"), &[stamp("old.pes")]);
        assert!(outcomes[0].is_some());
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
