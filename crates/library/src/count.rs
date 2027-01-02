//! Counts the designs in folders, so that the user knows what would be deleted.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::{Library, list};

const REPORT_EVERY: Duration = Duration::from_millis(150);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct FolderCount {
    pub designs: usize,
    /// Zip files, which could have designs in them. They aren't opened.
    pub archives: usize,
    /// Folders that couldn't be opened.
    pub unopened: usize,
}

impl Library {
    /// Counts the designs in these folders and every folder inside them, without
    /// reading any. Whatever else is being read carries on. Ends early if `report`
    /// returns false, or once there's a later `turn`, and then returns `None`.
    pub fn count_designs(
        &self,
        mut folders: Vec<PathBuf>,
        turn: u64,
        mut report: impl FnMut(FolderCount) -> bool,
    ) -> Option<FolderCount> {
        self.counting.fetch_max(turn, Ordering::Relaxed);
        let mut count = FolderCount::default();
        let mut reported = Instant::now();
        while let Some(folder) = folders.pop() {
            if self.counting.load(Ordering::Relaxed) != turn {
                return None;
            }
            let Ok(contents) = list(&folder) else {
                count.unopened += 1;
                continue;
            };
            count.designs += contents.designs.len();
            count.archives += contents.archives.len();
            // What a link leads to would stay, and could go round in circles.
            let inside = contents.folders.into_iter().map(|folder| folder.path);
            folders.extend(inside.filter(|path| {
                std::fs::symlink_metadata(path).is_ok_and(|metadata| !metadata.is_symlink())
            }));
            if reported.elapsed() >= REPORT_EVERY {
                if !report(count) {
                    return None;
                }
                reported = Instant::now();
            }
        }
        Some(count)
    }

    /// Stops counting, if it started before `turn`.
    pub fn stop_counting(&self, turn: u64) {
        self.counting.fetch_max(turn, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cache;

    #[test]
    fn counts_designs_in_every_folder() {
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        for folder in ["a/b/c", "empty/inside", "other"] {
            std::fs::create_dir_all(path(folder)).unwrap();
        }
        for file in [
            "a/1.pes",
            "a/b/c/2.DST",
            "a/b/notes.txt",
            "a/b/more.zip",
            "other/3.pes",
        ] {
            std::fs::write(path(file), "x").unwrap();
        }
        let library = Library::new(Cache::in_memory());
        let count = |folders: &[&str], turn| {
            let folders = folders.iter().map(|name| path(name)).collect();
            library.count_designs(folders, turn, |_| true)
        };
        let expected = |designs, archives, unopened| {
            Some(FolderCount {
                designs,
                archives,
                unopened,
            })
        };
        assert_eq!(count(&["a"], 1), expected(2, 1, 0));
        assert_eq!(count(&["a", "other"], 2), expected(3, 1, 0));
        assert_eq!(count(&["empty"], 3), expected(0, 0, 0));
        assert_eq!(count(&["missing", "other"], 4), expected(1, 0, 1));
        // Something later has already started, or the user has gone.
        assert_eq!(count(&["a"], 3), None);
        library.stop_counting(9);
        assert_eq!(count(&["a"], 8), None);
    }
}
