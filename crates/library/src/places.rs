//! Finds which folders and drives are there, without waiting for slow ones.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;

use crate::Folder;
use crate::library::lock;

/// Windows can take 20 seconds to give up on a network drive.
const PATIENCE: Duration = Duration::from_millis(300);

/// Where the folder tree starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub folders: Vec<Folder>,
    /// Some haven't answered yet, so there may be more.
    pub is_looking: bool,
}

/// Remembers the last answer from each place, for when the next one is slow.
#[derive(Default)]
pub struct PlaceFinder {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    checks: Mutex<HashMap<PathBuf, Check>>,
    finished: Condvar,
}

#[derive(Default)]
struct Check {
    /// The last answer, if there has been one.
    is_there: Option<bool>,
    is_running: bool,
}

impl PlaceFinder {
    /// Which of these are there. Any that are slow carry on being checked, so
    /// ask again later.
    pub fn find(&self, folders: Vec<Folder>) -> Places {
        self.find_with(folders, PATIENCE, Path::is_dir)
    }

    fn find_with(
        &self,
        mut folders: Vec<Folder>,
        patience: Duration,
        is_there: impl Fn(&Path) -> bool + Clone + Send + 'static,
    ) -> Places {
        for folder in &folders {
            self.start(&folder.path, is_there.clone());
        }
        let (checks, _) = self
            .shared
            .finished
            .wait_timeout_while(lock(&self.shared.checks), patience, |checks| {
                folders.iter().any(|folder| checks[&folder.path].is_running)
            })
            .unwrap_or_else(PoisonError::into_inner);
        let answer = |folder: &Folder| checks[&folder.path].is_there;
        let is_looking = folders.iter().any(|folder| answer(folder).is_none());
        folders.retain(|folder| answer(folder) == Some(true));
        Places {
            folders,
            is_looking,
        }
    }

    /// Checks a place in the background, unless that's already happening.
    fn start(&self, path: &Path, is_there: impl Fn(&Path) -> bool + Send + 'static) {
        {
            let mut checks = lock(&self.shared.checks);
            let check = checks.entry(path.to_owned()).or_default();
            if check.is_running {
                return;
            }
            check.is_running = true;
        }
        let shared = Arc::clone(&self.shared);
        let path = path.to_owned();
        std::thread::spawn(move || {
            let is_there = Some(is_there(&path));
            let is_running = false;
            let check = Check {
                is_there,
                is_running,
            };
            lock(&shared.checks).insert(path, check);
            shared.finished.notify_all();
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const SOON: Duration = Duration::from_millis(50);
    /// Only reached if something is wrong.
    const LONG: Duration = Duration::from_secs(10);

    fn folders(names: &[&str]) -> Vec<Folder> {
        let folder = |name: &&str| Folder {
            name: (*name).to_owned(),
            path: PathBuf::from(name),
        };
        names.iter().map(folder).collect()
    }

    fn places(names: &[&str], is_looking: bool) -> Places {
        Places {
            folders: folders(names),
            is_looking,
        }
    }

    /// Holds up "slow" for as long as it's locked.
    fn slow_drive(gate: &Arc<Mutex<bool>>) -> impl Fn(&Path) -> bool + Clone + Send + 'static {
        let gate = Arc::clone(gate);
        move |path| match path.to_str() {
            Some("slow") => *lock(&gate),
            Some("missing") => false,
            _ => true,
        }
    }

    #[test]
    fn shows_the_rest_while_a_drive_is_slow() {
        let finder = PlaceFinder::default();
        let all = || folders(&["slow", "missing", "C"]);
        for is_there in [true, false] {
            let finder = PlaceFinder::default();
            let gate = Arc::new(Mutex::new(is_there));
            let check = slow_drive(&gate);
            let held = lock(&gate);
            let found = finder.find_with(all(), SOON, check.clone());
            assert_eq!(found, places(&["C"], true));
            drop(held);
            let expected: &[_] = if is_there { &["slow", "C"] } else { &["C"] };
            let found = finder.find_with(all(), LONG, check);
            assert_eq!(found, places(expected, false));
        }
        // Nothing was slow, so there's nothing to wait for.
        let gate = Arc::new(Mutex::new(true));
        let found = finder.find_with(all(), LONG, slow_drive(&gate));
        assert_eq!(found, places(&["slow", "C"], false));
    }

    #[test]
    fn keeps_the_last_answer_while_a_drive_is_slow() {
        let finder = PlaceFinder::default();
        let gate = Arc::new(Mutex::new(true));
        let check = slow_drive(&gate);
        let find = |patience| finder.find_with(folders(&["slow", "C"]), patience, check.clone());
        assert_eq!(find(LONG), places(&["slow", "C"], false));

        let mut held = lock(&gate);
        assert_eq!(find(SOON), places(&["slow", "C"], false));
        *held = false;
        drop(held);
        assert_eq!(find(LONG), places(&["C"], false));
    }

    #[test]
    fn checks_a_slow_drive_once_at_a_time() {
        let finder = PlaceFinder::default();
        let gate = Arc::new(Mutex::new(true));
        let count = Arc::new(AtomicUsize::new(0));
        let check = {
            let (check, count) = (slow_drive(&gate), Arc::clone(&count));
            move |path: &Path| {
                count.fetch_add(1, Ordering::SeqCst);
                check(path)
            }
        };
        let held = lock(&gate);
        for _ in 0..5 {
            finder.find_with(folders(&["slow"]), SOON, check.clone());
        }
        drop(held);
        let found = finder.find_with(folders(&["slow"]), LONG, check);
        assert_eq!(found.folders.len(), 1);
        // The last look can start another, if the first had just finished.
        assert!(count.load(Ordering::SeqCst) <= 2);
    }

    #[test]
    fn finds_real_folders() {
        let root = tempfile::tempdir().unwrap();
        let folder = |name: &str| Folder {
            name: name.to_owned(),
            path: root.path().join(name),
        };
        std::fs::create_dir(root.path().join("Roses")).unwrap();
        std::fs::write(root.path().join("file"), "x").unwrap();
        let all = ["Roses", "file", "missing"].map(folder).to_vec();
        let found = PlaceFinder::default().find_with(all, LONG, Path::is_dir);
        assert_eq!(found.folders, [folder("Roses")]);
        assert!(!found.is_looking);
    }
}
