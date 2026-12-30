//! Moves and copies files and folders without ever overwriting or losing one.

pub(crate) mod files;
pub(crate) mod folders;
pub(crate) mod places;
#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::colour_lists;
use crate::failure::{Failure, explain};
use crate::task::{THREADS, Task, each};
use files::{copy_into_place, is_same_file, is_taken, move_between_drives, remove_copy};
use places::{Transfer, claim, fill, folder_name, is_already_there};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Files that go along with a design, such as a list of its colours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<Move>>", optional))]
    pub with: Vec<Move>,
}

impl Move {
    /// Moves something on its own.
    pub fn alone(from: impl Into<PathBuf>, to: impl Into<PathBuf>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            with: Vec::new(),
        }
    }

    /// Moves a design along with any colour lists beside it, which are given
    /// the same name as the design.
    pub fn new(from: impl Into<PathBuf>, to: impl Into<PathBuf>) -> Self {
        let mut item = Self::alone(from, to);
        item.with = colour_lists::files_beside(&item.from)
            .into_iter()
            .filter_map(|list| {
                let to = item.to.with_extension(list.extension()?);
                Some(Self::alone(list, to))
            })
            .collect();
        item
    }

    /// Puts everything back where it was.
    pub fn reversed(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            with: self.with.into_iter().map(Self::reversed).collect(),
        }
    }

    /// The design, then everything that goes with it.
    fn all(&self) -> impl Iterator<Item = &Self> {
        std::iter::once(self).chain(&self.with)
    }
}

/// What to do when there is already a file with the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum OnClash {
    /// Leave the file where it is, and say so.
    Refuse,
    /// Leave the file where it is, because the user chose to.
    Skip,
    /// Add a number to the name, such as "Rose (2).pes".
    KeepBoth,
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct MoveReport {
    /// Where each file came from and ended up.
    pub moved: Vec<Move>,
    pub failed: Vec<Failure>,
    /// The user stopped it. Anything in neither list hasn't been touched.
    pub cancelled: bool,
}

impl MoveReport {
    fn fail(&mut self, path: PathBuf, error: &io::Error) {
        if error.kind() == io::ErrorKind::Interrupted {
            self.cancelled = true;
        } else {
            self.failed.push(Failure {
                path,
                message: explain(error),
            });
        }
    }
}

/// Leaves out colour lists that will go along with one of the designs anyway.
fn without_companions(files: &[PathBuf]) -> impl Iterator<Item = &PathBuf> {
    let companions = colour_lists::beside_any(files);
    files.iter().filter(move |file| !companions.contains(*file))
}

/// Works out where files would go in a folder. Any already there are left out.
pub fn plan(files: &[PathBuf], folder: &Path) -> Vec<Move> {
    without_companions(files)
        .filter(|file| file.parent() != Some(folder))
        .filter_map(|file| Some(Move::new(file, folder.join(file.file_name()?))))
        .collect()
}

/// Works out where copies would go in a folder. Copying into the same folder is
/// allowed, and gives the copy a new name.
pub fn plan_copy(files: &[PathBuf], folder: &Path) -> Vec<Move> {
    without_companions(files)
        .filter_map(|file| Some(Move::new(file, folder.join(file.file_name()?))))
        .collect()
}

/// The names that are already taken at the destination, or wanted by more than
/// one of the files. Copies of files that are already there don't count.
pub fn clashes(moves: &[Move]) -> Vec<String> {
    let mut wanted = std::collections::HashMap::new();
    moves
        .iter()
        .filter(|item| item.from != item.to)
        .filter_map(|item| {
            // Only the first, as the user makes one choice for all of them.
            item.all().enumerate().find(|(index, item)| {
                // Windows treats "Rose.pes" and "rose.PES" as the same name.
                let name = item.to.to_string_lossy().to_lowercase();
                let other = wanted.insert(name, &item.from);
                if *index == 0 {
                    return other.is_some() || is_taken(&item.to);
                }
                // Designs can share a colour list.
                other.is_some_and(|other| *other != item.from)
                    || (is_taken(&item.to) && !is_already_there(item, &item.to))
            })
        })
        .filter_map(|(_, item)| Some(item.to.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

/// What happened to one item.
pub(crate) enum Outcome {
    Done(Finished),
    /// The user chose to leave it out.
    Skipped,
    /// It has to be copied instead, because it's going to another drive.
    OtherDrive,
}

pub(crate) struct Finished {
    /// Where it is now.
    pub(crate) to: PathBuf,
    /// The files that went with it.
    with: Vec<Move>,
    /// Those that should have, but couldn't.
    left_behind: Vec<(PathBuf, io::Error)>,
}

impl Finished {
    fn alone(to: PathBuf) -> Self {
        Self {
            to,
            with: Vec::new(),
            left_behind: Vec::new(),
        }
    }
}

/// Moves each file or folder. One failure doesn't stop the rest. `on_moved` is
/// called for each success.
pub fn move_files(
    moves: Vec<Move>,
    on_clash: OnClash,
    task: &Task,
    on_moved: impl FnMut(&Move),
) -> MoveReport {
    let mut outcomes = for_items(&moves, task, |item| move_file(item, on_clash));
    let (places, others): (Vec<_>, Vec<_>) = outcomes
        .iter()
        .zip(&moves)
        .enumerate()
        .filter(|(_, (outcome, _))| matches!(outcome, Ok(Outcome::OtherDrive)))
        .map(|(place, (_, item))| (place, item.clone()))
        .unzip();
    let copied = with_space(&others, on_clash, task, |item| {
        move_to_other_drive(item, on_clash, task)
    });
    for (place, outcome) in places.into_iter().zip(copied) {
        outcomes[place] = outcome;
    }
    report(moves, outcomes, on_moved)
}

/// Copies each file or folder. One failure doesn't stop the rest. `on_copied`
/// is called for each success.
pub fn copy_files(
    copies: Vec<Move>,
    on_clash: OnClash,
    task: &Task,
    on_copied: impl FnMut(&Move),
) -> MoveReport {
    let outcomes = with_space(&copies, on_clash, task, |item| {
        copy_file(item, on_clash, task)
    });
    report(copies, outcomes, on_copied)
}

/// Does something to every item, unless cancelled first. Files are shared
/// between threads. Folders take turns, as each one shares out its own files. So
/// do designs that share a colour list, as the last one to go takes it.
fn for_items<T: Send>(
    items: &[Move],
    task: &Task,
    work: impl Fn(&Move) -> io::Result<T> + Sync,
) -> Vec<io::Result<T>> {
    let work = |item: &Move| task.check().and_then(|()| work(item));
    let mut results: Vec<Option<io::Result<T>>> = items.iter().map(|_| None).collect();
    let (in_turn, files): (Vec<usize>, Vec<usize>) = (0..items.len()).partition(|&index| {
        let item = &items[index];
        (!item.with.is_empty() && colour_lists::is_shared(&item.from))
            || fs::symlink_metadata(&item.from).is_ok_and(|metadata| metadata.is_dir())
    });
    for (&index, result) in files
        .iter()
        .zip(each(THREADS, &files, |&index| work(&items[index])))
    {
        results[index] = Some(result);
    }
    for index in in_turn {
        results[index] = Some(work(&items[index]));
    }
    results.into_iter().flatten().collect()
}

/// Counts what is about to be copied, and only starts if there is room for it.
fn with_space(
    items: &[Move],
    on_clash: OnClash,
    task: &Task,
    work: impl Fn(&Move) -> io::Result<Outcome> + Sync,
) -> Vec<io::Result<Outcome>> {
    // They all go in the same folder.
    let Some(folder) = items.first().and_then(|item| item.to.parent()) else {
        return Vec::new();
    };
    // Even a small file fills a whole block, which can be 128 KB or more.
    let block = fs4::allocation_granularity(folder).unwrap_or(1).max(1);
    let mut needed = 0;
    for item in items {
        if on_clash == OnClash::Skip && item.from != item.to && is_taken(&item.to) {
            continue;
        }
        // Anything that can't be counted is reported when it's copied.
        let sizes = folders::file_sizes(&item.from).unwrap_or_default();
        task.expect(sizes.len());
        let with = item
            .with
            .iter()
            .filter_map(|item| Some(fs::metadata(&item.from).ok()?.len()));
        needed += sizes
            .into_iter()
            .chain(with)
            .map(|size| size.div_ceil(block) * block)
            .sum::<u64>();
    }
    if fs4::available_space(folder).is_ok_and(|free| free < needed) {
        return items
            .iter()
            .map(|_| Err(io::ErrorKind::StorageFull.into()))
            .collect();
    }
    for_items(items, task, work)
}

pub(crate) fn report(
    items: Vec<Move>,
    outcomes: Vec<io::Result<Outcome>>,
    mut on_done: impl FnMut(&Move),
) -> MoveReport {
    let mut report = MoveReport::default();
    for (item, outcome) in items.into_iter().zip(outcomes) {
        match outcome {
            Ok(Outcome::Done(finished)) => {
                let item = Move {
                    from: item.from,
                    to: finished.to,
                    with: finished.with,
                };
                on_done(&item);
                report.moved.push(item);
                for (path, error) in finished.left_behind {
                    report.fail(path, &error);
                }
            }
            Ok(Outcome::Skipped | Outcome::OtherDrive) => {}
            Err(error) => report.fail(item.from, &error),
        }
    }
    report
}

/// Moves a file or folder, if it's staying on the same drive.
fn move_file(item: &Move, on_clash: OnClash) -> io::Result<Outcome> {
    let Move { from, to, .. } = item;
    let kind = fs::symlink_metadata(from)?.file_type();
    if !kind.is_file() && !kind.is_dir() {
        return Err(io::Error::other("it's a link, which can't be moved"));
    }
    // Changing only the capitals in a name finds the file itself in the way.
    if from != to && is_same_file(from, to) {
        fs::rename(from, to)?;
        let mut finished = Finished::alone(to.clone());
        for item in &item.with {
            let renamed = if is_same_file(&item.from, &item.to) {
                fs::rename(&item.from, &item.to)
            } else {
                Err(io::ErrorKind::AlreadyExists.into())
            };
            match renamed {
                Ok(()) => finished.with.push(item.clone()),
                Err(error) => finished.left_behind.push((item.from.clone(), error)),
            }
        }
        return Ok(Outcome::Done(finished));
    }
    let moved = if kind.is_dir() {
        let Some(to) = folder_name(from, to, on_clash)? else {
            return Ok(Outcome::Skipped);
        };
        folders::rename(from, &to).map(|()| Finished::alone(to))
    } else {
        let Some(places) = claim(item, on_clash)? else {
            return Ok(Outcome::Skipped);
        };
        fill(item, places, Transfer::Move, |from, to| {
            fs::rename(from, to)
        })
    };
    match moved {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => Ok(Outcome::OtherDrive),
        result => result.map(Outcome::Done),
    }
}

fn move_to_other_drive(item: &Move, on_clash: OnClash, task: &Task) -> io::Result<Outcome> {
    let Move { from, to, .. } = item;
    if fs::symlink_metadata(from)?.is_dir() {
        let Some(to) = folder_name(from, to, on_clash)? else {
            return Ok(Outcome::Skipped);
        };
        folders::move_between_drives(from, &to, task)?;
        return Ok(Outcome::Done(Finished::alone(to)));
    }
    let Some(places) = claim(item, on_clash)? else {
        return Ok(Outcome::Skipped);
    };
    let finished = fill(item, places, Transfer::Move, move_between_drives)?;
    task.finished_file();
    Ok(Outcome::Done(finished))
}

fn copy_file(item: &Move, on_clash: OnClash, task: &Task) -> io::Result<Outcome> {
    let Move { from, to, .. } = item;
    // A copy in the same folder always needs a new name.
    let on_clash = if from == to {
        OnClash::KeepBoth
    } else {
        on_clash
    };
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_dir() {
        let Some(to) = folder_name(from, to, on_clash)? else {
            return Ok(Outcome::Skipped);
        };
        folders::copy(from, &to, task)?;
        return Ok(Outcome::Done(Finished::alone(to)));
    }
    if !kind.is_file() {
        return Err(io::Error::other("it's a link, which can't be copied"));
    }
    let Some(places) = claim(item, on_clash)? else {
        return Ok(Outcome::Skipped);
    };
    let finished = fill(item, places, Transfer::Copy, copy_into_place)?;
    task.finished_file();
    Ok(Outcome::Done(finished))
}

/// Removes copies, but only while the original exists and is identical. The
/// report says which original each copy matched.
pub fn undo_copies(copies: Vec<Move>, task: &Task) -> MoveReport {
    // Folders count what's in them when they are compared.
    task.expect(copies.iter().filter(|item| item.to.is_file()).count());
    let outcomes = for_items(&copies, task, |item| {
        remove_copy(&item.from, &item.to, task)
    });
    let mut report = MoveReport::default();
    for (item, outcome) in copies.into_iter().zip(outcomes) {
        if let Err(error) = outcome {
            report.fail(item.to, &error);
            continue;
        }
        // Another design that was copied later may still need them.
        let is_shared = colour_lists::is_shared(&item.to);
        for list in item.with.iter().filter(|_| !is_shared) {
            if let Err(error) = remove_copy(&list.from, &list.to, &Task::default()) {
                report.fail(list.to.clone(), &error);
            }
        }
        report.moved.push(item.reversed());
    }
    report
}
