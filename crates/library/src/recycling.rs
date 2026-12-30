//! Deletes files and folders by moving them to the Recycle Bin, or the Trash on a Mac.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::failure::explain;
use crate::task::Task;
use crate::{Failure, Library, Move, colour_lists};

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct DeleteReport {
    pub deleted: Vec<PathBuf>,
    /// Can include a colour list whose design did go.
    pub failed: Vec<Failure>,
    /// The user stopped it. Anything in neither list hasn't been touched.
    pub cancelled: bool,
}

impl Library {
    /// Moves files and whole folders to the Recycle Bin. Any that can't go
    /// there, such as on a drive that doesn't have one, are left alone. A
    /// design's colour lists go with it.
    pub fn delete(&self, paths: Vec<PathBuf>) -> DeleteReport {
        let _job = self.start_job();
        delete_with(paths, &self.task, move_to_bin)
    }

    /// Moves new files, from unzipping or converting, to the Recycle Bin. They
    /// aren't deleted for good, as they may have been changed since. Unlike
    /// `delete`, it leaves any colour lists that were already there.
    pub fn undo_new(&self, new: Vec<Move>) -> DeleteReport {
        let _job = self.start_job();
        undo_new_with(new, &self.task, move_to_bin)
    }
}

fn delete_with(
    mut paths: Vec<PathBuf>,
    task: &Task,
    move_to_bin: impl Fn(&Path) -> Result<(), String>,
) -> DeleteReport {
    // Colour lists go last, as they may have gone with their design by then.
    let companions = colour_lists::beside_any(&paths);
    paths.sort_by_key(|path| companions.contains(path));
    delete_each(paths, task, |path| {
        if companions.contains(path) && !path.exists() {
            return Ok(Vec::new());
        }
        recycle_design(path, &colour_lists::files_beside(path), &move_to_bin)
    })
}

pub(crate) fn undo_new_with(
    new: Vec<Move>,
    task: &Task,
    move_to_bin: impl Fn(&Path) -> Result<(), String>,
) -> DeleteReport {
    let lists: HashMap<PathBuf, Vec<PathBuf>> = new
        .into_iter()
        .map(|item| (item.to, item.with.into_iter().map(|list| list.to).collect()))
        .collect();
    let mut paths: Vec<PathBuf> = lists.keys().cloned().collect();
    paths.sort();
    delete_each(paths, task, |path| {
        recycle_design(path, &lists[path], &move_to_bin)
    })
}

fn delete_each(
    paths: Vec<PathBuf>,
    task: &Task,
    delete: impl Fn(&Path) -> Result<Vec<Failure>, Failure>,
) -> DeleteReport {
    task.expect(paths.len());
    let mut report = DeleteReport::default();
    for path in paths {
        if task.check().is_err() {
            report.cancelled = true;
            break;
        }
        match delete(&path) {
            Ok(failed) => {
                report.deleted.push(path);
                report.failed.extend(failed);
            }
            Err(failure) => report.failed.push(failure),
        }
        task.finished_file();
    }
    report
}

/// Moves a file or folder to the Recycle Bin, then its colour lists. Returns any
/// lists that couldn't go, or why the file itself couldn't.
pub(crate) fn recycle_design(
    path: &Path,
    lists: &[PathBuf],
    move_to_bin: impl Fn(&Path) -> Result<(), String>,
) -> Result<Vec<Failure>, Failure> {
    let is_shared = colour_lists::is_shared(path);
    // If it stays, it still needs its colours.
    recycle_with(path, &move_to_bin)?;
    if is_shared {
        return Ok(Vec::new());
    }
    let lists = lists.iter();
    Ok(lists
        .filter_map(|list| recycle_with(list, &move_to_bin).err())
        .collect())
}

/// Moves one file or folder to the Recycle Bin, and nothing else.
pub(crate) fn recycle(path: &Path) -> Result<(), Failure> {
    recycle_with(path, move_to_bin)
}

pub(crate) fn recycle_with(
    path: &Path,
    move_to_bin: impl Fn(&Path) -> Result<(), String>,
) -> Result<(), Failure> {
    let message = match check(path).and_then(|()| move_to_bin(path)) {
        Err(message) => message,
        // Don't say it has gone if it hasn't.
        Ok(()) if path.exists() => "it is still there".to_owned(),
        Ok(()) => return Ok(()),
    };
    Err(Failure {
        path: path.to_owned(),
        message,
    })
}

fn check(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(item) if item.is_file() || item.is_dir() => Ok(()),
        Ok(_) => Err("it's a link, which can't be deleted".to_owned()),
        Err(error) => Err(explain(&error)),
    }
}

/// The only use of the `trash` library, which is no longer maintained. Any
/// replacement must fail, not delete permanently, when there is no bin.
pub(crate) fn move_to_bin(path: &Path) -> Result<(), String> {
    #[allow(unused_mut)]
    let mut bin = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // The default controls Finder, which needs the user's permission.
        bin.set_delete_method(DeleteMethod::NsFileManager);
    }
    bin.delete(path).map_err(|_| {
        "it couldn't be moved to the bin, so it was left alone. \
         Its drive may be read-only, or not have a bin"
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delete_with(
        paths: Vec<PathBuf>,
        move_to_bin: impl Fn(&Path) -> Result<(), String>,
    ) -> DeleteReport {
        super::delete_with(paths, &Task::default(), move_to_bin)
    }

    #[test]
    fn a_colour_list_chosen_with_its_design_only_goes_once() {
        let root = tempfile::tempdir().unwrap();
        let files = ["Rose.rgb", "Rose.dst", "Rose.exp", "Lily.rgb"].map(|name| {
            let path = root.path().join(name);
            fs::write(&path, "x").unwrap();
            path
        });
        let report = delete_with(files.to_vec(), |path| {
            fs::remove_file(path).map_err(|error| error.to_string())
        });
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(report.deleted.len(), 4);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn reports_what_could_not_be_deleted_and_carries_on() {
        let root = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let path = root.path().join(name);
            fs::write(&path, "x").unwrap();
            path
        };
        let folder = root.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let files = vec![
            file("protected.pes"),
            root.path().join("missing.pes"),
            folder.clone(),
            file("stays.pes"),
            file("goes.pes"),
        ];

        // Stands in for the real bin, so tests don't fill it up.
        let report = delete_with(files, |path| match path.file_name().unwrap().to_str() {
            Some("protected.pes") => Err("there is no bin".to_owned()),
            Some("folder") => fs::remove_dir(path).map_err(|error| error.to_string()),
            Some("goes.pes") => fs::remove_file(path).map_err(|error| error.to_string()),
            Some("stays.pes") => Ok(()),
            other => panic!("shouldn't try to delete {other:?}"),
        });

        let failed = report.failed;
        assert_eq!(
            report.deleted,
            [folder.clone(), root.path().join("goes.pes")]
        );
        let names: Vec<_> = failed
            .iter()
            .map(|item| item.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, ["protected.pes", "missing.pes", "stays.pes"]);
        assert_eq!(failed[0].message, "there is no bin");
        assert!(!folder.exists());
        assert!(root.path().join("protected.pes").exists());
    }

    #[test]
    fn colour_lists_go_with_their_design() {
        let root = tempfile::tempdir().unwrap();
        let file = |name: &str| root.path().join(name);
        for name in ["Rose.dst", "Rose.rgb", "Tulip.dst", "Tulip.rgb"] {
            fs::write(file(name), "x").unwrap();
        }
        let report = delete_with(vec![file("Rose.dst"), file("Tulip.dst")], |path| {
            if path.ends_with("Tulip.dst") {
                return Err("there is no bin".to_owned());
            }
            fs::remove_file(path).map_err(|error| error.to_string())
        });
        assert_eq!(report.failed.len(), 1);
        // Another design uses these colours, until it goes too.
        for name in ["Fern.dst", "Fern.exp", "Fern.rgb"] {
            fs::write(file(name), "x").unwrap();
        }
        let delete = |name| {
            delete_with(vec![file(name)], |path| {
                fs::remove_file(path).map_err(|error| error.to_string())
            })
            .failed
        };
        assert!(delete("Fern.dst").is_empty() && file("Fern.rgb").exists());
        assert!(delete("Fern.exp").is_empty() && !file("Fern.rgb").exists());
        assert!(!file("Rose.dst").exists() && !file("Rose.rgb").exists());
        assert!(file("Tulip.dst").exists() && file("Tulip.rgb").exists());
    }

    #[test]
    fn undoing_leaves_colour_lists_that_were_already_there() {
        let root = tempfile::tempdir().unwrap();
        let file = |name: &str| root.path().join(name);
        for name in ["Rose.dst", "Rose.rgb", "Tulip.dst", "Tulip.rgb"] {
            fs::write(file(name), "x").unwrap();
        }
        let mut tulip = Move::alone("z", file("Tulip.dst"));
        tulip.with = vec![Move::alone("z", file("Tulip.rgb"))];
        let new = vec![Move::alone("z", file("Rose.dst")), tulip];
        let report = undo_new_with(new, &Task::default(), |path| {
            fs::remove_file(path).map_err(|error| error.to_string())
        });
        assert_eq!(report.deleted.len(), 2);
        assert!(file("Rose.rgb").exists());
        assert!(!file("Rose.dst").exists() && !file("Tulip.rgb").exists());
    }

    #[test]
    fn stops_when_cancelled() {
        let root = tempfile::tempdir().unwrap();
        let files = ["1.pes", "2.pes"].map(|name| root.path().join(name));
        for file in &files {
            fs::write(file, "x").unwrap();
        }
        let task = Task::default();
        let report = delete_each(files.to_vec(), &task, |path| {
            task.cancel();
            fs::remove_file(path).unwrap();
            Ok(Vec::new())
        });
        assert!(report.cancelled && files[1].exists());
        assert_eq!(report.deleted, files[..1]);
    }
}
