//! Saves copies of designs as PES files.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::failure::explain;
use crate::moving::files::is_taken;
use crate::moving::places::{Transfer, claim, fill};
use crate::moving::{Outcome, report};
use crate::recycling::{move_to_bin, undo_new_with};
use crate::task::{THREADS, Task, each};
use crate::{DeleteReport, Failure, Library, Move, MoveReport, OnClash};
use crate::{archive, examine, leftovers, naming};

/// Where the converted copy of each design goes.
fn plan(designs: &[PathBuf], folder: &Path) -> Vec<Move> {
    designs
        .iter()
        .map(|design| {
            let mut name = design.file_stem().unwrap_or_default().to_owned();
            name.push(".pes");
            Move::alone(design, folder.join(name))
        })
        .collect()
}

/// The names that are already taken where converted designs would go.
pub fn conversion_clashes(designs: &[PathBuf], folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = plan(designs, folder)
        .iter()
        .filter(|item| is_taken(&item.to))
        .filter_map(|item| Some(item.to.file_name()?.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    names.dedup();
    names
}

impl Library {
    /// Saves a copy of each design as a PES file. The originals never change,
    /// and can be inside zip files. In the report, each copy counts as having
    /// moved from its original.
    pub fn convert(&self, designs: &[PathBuf], folder: &Path, on_clash: OnClash) -> MoveReport {
        let _job = self.start_job();
        self.convert_now(designs, folder, on_clash)
    }

    fn convert_now(&self, designs: &[PathBuf], folder: &Path, on_clash: OnClash) -> MoveReport {
        self.task.expect(designs.len());
        let items = plan(designs, folder);

        // "Rose.dst" and "Rose.hus" both want to be "Rose.pes". Those that come
        // second wait for the rest, then get a number.
        let mut names = HashSet::new();
        let (first, mut second): (Vec<Move>, Vec<Move>) = items
            .into_iter()
            .partition(|item| names.insert(lowercase_name(item)));
        let task = &self.task;
        let mut outcomes = each(THREADS, &first, |item| {
            task.check().and_then(|()| convert(item, on_clash, task))
        });
        // If the name was already taken, the user's choice is for all of them.
        let skipped: HashSet<String> = first
            .iter()
            .zip(&outcomes)
            .filter(|(_, outcome)| matches!(outcome, Ok(Outcome::Skipped)))
            .map(|(item, _)| lowercase_name(item))
            .collect();
        second.retain(|item| !skipped.contains(&lowercase_name(item)));
        outcomes.extend(second.iter().map(|item| {
            task.check()
                .and_then(|()| convert(item, OnClash::KeepBoth, task))
        }));

        report(first.into_iter().chain(second).collect(), outcomes, |_| {})
    }
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Conversion {
    /// Each copy counts as having moved from its original.
    #[serde(flatten)]
    #[cfg_attr(feature = "typescript", ts(flatten))]
    pub made: MoveReport,
    /// What happened to the originals of those copies.
    pub originals: MoveReport,
    /// Folders that weren't there before.
    pub new_folders: Vec<PathBuf>,
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ConversionUndone {
    /// The originals.
    pub put_back: MoveReport,
    /// The copies.
    pub removed: DeleteReport,
}

impl Library {
    /// Like `convert`, then moves each original that worked into a folder called
    /// `name`, beside where it was. Any in a zip file stay there.
    pub fn convert_and_move(
        &self,
        designs: &[PathBuf],
        folder: &Path,
        on_clash: OnClash,
        name: &str,
    ) -> Result<Conversion, String> {
        let name = naming::check(name)?;
        let _job = self.start_job();
        let made = self.convert_now(designs, folder, on_clash);
        let mut conversion = Conversion {
            made,
            ..Conversion::default()
        };
        if conversion.made.cancelled {
            return Ok(conversion);
        }

        let mut folders: HashMap<PathBuf, io::Result<()>> = HashMap::new();
        let mut moves = Vec::new();
        for Move { from, .. } in &conversion.made.moved {
            let (Some(parent), Some(file)) = (from.parent(), from.file_name()) else {
                continue;
            };
            if archive::is_in_archive(from) {
                continue;
            }
            let folder = parent.join(name);
            let ready = folders.entry(folder.clone()).or_insert_with(|| {
                match fs::create_dir(&folder) {
                    Ok(()) => conversion.new_folders.push(folder.clone()),
                    Err(_) if folder.is_dir() => {}
                    Err(error) => return Err(error),
                }
                Ok(())
            });
            match ready {
                Ok(()) => moves.push(Move::new(from, folder.join(file))),
                Err(error) => conversion.originals.failed.push(Failure {
                    path: from.clone(),
                    message: explain(error),
                }),
            }
        }
        // There may be something with the same name from last time.
        let report = self.move_now(moves, OnClash::KeepBoth);
        conversion.originals.moved = report.moved;
        conversion.originals.failed.extend(report.failed);
        conversion.originals.cancelled = report.cancelled;
        // Not if nothing could be moved there.
        conversion
            .new_folders
            .retain(|folder| fs::remove_dir(folder).is_err());
        Ok(conversion)
    }

    /// Puts the originals back, then moves the copies to the Recycle Bin. A copy
    /// stays if its original couldn't be put back, as it may be the only one
    /// left. Folders that were made for the originals go too, once empty.
    pub fn undo_conversion(
        &self,
        made: Vec<Move>,
        originals: Vec<Move>,
        new_folders: &[PathBuf],
    ) -> ConversionUndone {
        self.undo_conversion_with(made, originals, new_folders, move_to_bin)
    }

    fn undo_conversion_with(
        &self,
        made: Vec<Move>,
        originals: Vec<Move>,
        new_folders: &[PathBuf],
        move_to_bin: impl Fn(&Path) -> Result<(), String>,
    ) -> ConversionUndone {
        let _job = self.start_job();
        let mut away: HashSet<PathBuf> = originals.iter().map(|item| item.from.clone()).collect();
        let back = originals.into_iter().rev().map(Move::reversed).collect();
        let put_back = self.move_now(back, OnClash::Refuse);
        for item in &put_back.moved {
            away.remove(&item.to);
        }
        for folder in new_folders {
            // This only ever removes an empty folder.
            let _ = fs::remove_dir(folder);
        }
        let made = made
            .into_iter()
            .filter(|item| !away.contains(&item.from))
            .collect();
        ConversionUndone {
            put_back,
            removed: undo_new_with(made, &self.task, move_to_bin),
        }
    }
}

fn lowercase_name(item: &Move) -> String {
    item.to.to_string_lossy().to_lowercase()
}

fn convert(item: &Move, on_clash: OnClash, task: &Task) -> io::Result<Outcome> {
    let data = examine::as_pes(&item.from)?;
    let Some(places) = claim(item, on_clash)? else {
        return Ok(Outcome::Skipped);
    };
    let finished = fill(item, places, Transfer::Copy, |_, to| {
        leftovers::write_whole(to, |part| save_and_check(&data, part))
    })?;
    task.finished_file();
    Ok(Outcome::Done(finished))
}

pub(crate) fn save_and_check(data: &[u8], to: &Path) -> io::Result<()> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(true);
    let mut file = options.open(to)?;
    file.write_all(data)?;
    file.sync_all()?;
    file.rewind()?;
    let mut saved = Vec::with_capacity(data.len());
    file.read_to_end(&mut saved)?;
    if saved != data {
        return Err(io::Error::other("the new file wasn't saved correctly"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cache;

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn undoing_puts_originals_back_and_removes_the_copies() {
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        fs::create_dir(path("originals")).unwrap();
        for name in ["originals/1.dst", "1.pes", "2.pes"] {
            fs::write(path(name), name).unwrap();
        }
        let made = vec![
            Move::alone(path("1.dst"), path("1.pes")),
            Move::alone(path("2.dst"), path("2.pes")),
        ];
        let originals = vec![
            Move::alone(path("1.dst"), path("originals").join("1.dst")),
            // Someone has deleted this one, so its copy is all that's left.
            Move::alone(path("2.dst"), path("originals").join("2.dst")),
        ];
        let undone = Library::new(Cache::in_memory()).undo_conversion_with(
            made,
            originals,
            &[path("originals")],
            |path| fs::remove_file(path).map_err(|error| error.to_string()),
        );
        assert_eq!(undone.put_back.moved.len(), 1);
        assert_eq!(undone.put_back.failed.len(), 1);
        assert_eq!(undone.removed.deleted, [path("1.pes")]);
        assert_eq!(names(root.path()), ["1.dst", "2.pes"]);
    }

    #[test]
    fn undoing_leaves_a_folder_with_something_in_it() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("mine.txt"), "").unwrap();
        let folders = [root.path().to_owned()];
        Library::new(Cache::in_memory()).undo_conversion(Vec::new(), Vec::new(), &folders);
        assert_eq!(names(root.path()), ["mine.txt"]);
    }
}
