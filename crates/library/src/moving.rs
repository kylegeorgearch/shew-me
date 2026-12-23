//! Moves, copies and renames files and folders without ever overwriting or
//! losing one.

mod convert;
mod extract;
mod folders;
mod task;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{colour_lists, leftovers};
pub use convert::conversion_clashes;
pub use extract::{Extraction, extraction_clashes};
pub(crate) use folders::is_system_file;
use task::THREADS;
pub(crate) use task::each;
pub use task::{Progress, Task};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Files that go along with a design, such as a list of its colours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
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

#[derive(Debug, Serialize)]
pub struct Failure {
    pub path: PathBuf,
    pub message: String,
}

/// Works out where files would go in a folder. Any already there are left out.
pub fn plan(files: &[PathBuf], folder: &Path) -> Vec<Move> {
    files
        .iter()
        .filter(|file| file.parent() != Some(folder))
        .filter_map(|file| Some(Move::new(file, folder.join(file.file_name()?))))
        .collect()
}

/// Works out where copies would go in a folder. Copying into the same folder is
/// allowed, and gives the copy a new name.
pub fn plan_copy(files: &[PathBuf], folder: &Path) -> Vec<Move> {
    files
        .iter()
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
enum Outcome {
    Done(Finished),
    /// The user chose to leave it out.
    Skipped,
    /// It has to be copied instead, because it's going to another drive.
    OtherDrive,
}

struct Finished {
    /// Where it is now.
    to: PathBuf,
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

fn report(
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

fn remove_copy(original: &Path, copy: &Path, task: &Task) -> io::Result<()> {
    let kind = fs::symlink_metadata(copy)?.file_type();
    if !(kind.is_file() || kind.is_dir()) || is_same_file(original, copy) {
        return Err(io::Error::other("it isn't a copy any more"));
    }
    let is_same = if kind.is_dir() {
        original.is_dir() && folders::is_same(original, copy, task)?
    } else {
        let is_same = original.is_file() && has_same_contents(original, copy)?;
        task.finished_file();
        is_same
    };
    if !is_same {
        return Err(io::Error::other(
            "it's no longer the same as the original, so it was kept",
        ));
    }
    if kind.is_dir() {
        fs::remove_dir_all(copy)
    } else {
        fs::remove_file(copy)
    }
}

/// Finds a name for a folder, or another like it if both are being kept. `None`
/// means the folder should be skipped.
fn folder_name(from: &Path, to: &Path, on_clash: OnClash) -> io::Result<Option<PathBuf>> {
    if folders::is_inside(from, to) {
        return Err(io::Error::other("a folder can't go inside itself"));
    }
    if !is_taken(to) {
        return Ok(Some(to.to_owned()));
    }
    match on_clash {
        OnClash::Refuse => Err(io::ErrorKind::AlreadyExists.into()),
        OnClash::Skip => Ok(None),
        OnClash::KeepBoth => Ok((2..)
            .map(|number| {
                // Unlike a file, "Dr. Rose" has no extension.
                let mut name = to.file_name().unwrap_or_default().to_owned();
                name.push(format!(" ({number})"));
                to.with_file_name(name)
            })
            .find(|path| !is_taken(path))),
    }
}

/// Claims names for a file and everything that goes with it, or others like them
/// if both are being kept. They all get the same number, so they still match.
/// `None` means the file should be skipped.
fn claim(item: &Move, on_clash: OnClash) -> io::Result<Option<Places>> {
    let mut number = 1;
    loop {
        // If one is taken, the rest are given up again.
        let name = |item: &Move| match number {
            1 => item.to.clone(),
            _ => numbered(&item.to, number),
        };
        let places = Placeholder::new(&name(item)).and_then(|design| {
            let lists = item.with.iter().map(|list| {
                let to = name(list);
                if is_already_there(list, &to) {
                    return Ok(Place::Filled(to));
                }
                Placeholder::new(&to).map(Place::Claimed)
            });
            Ok(Places {
                design,
                lists: lists.collect::<io::Result<_>>()?,
            })
        });
        match places {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => match on_clash {
                OnClash::Refuse => return Err(error),
                OnClash::Skip => return Ok(None),
                OnClash::KeepBoth => number += 1,
            },
            result => return result.map(Some),
        }
    }
}

/// Whether a colour list is already where it's going, because another design
/// there uses the same one.
fn is_already_there(list: &Move, to: &Path) -> bool {
    to.is_file()
        && !is_same_file(&list.from, to)
        && has_same_contents(&list.from, to).unwrap_or(false)
}

/// Where a file and everything that goes with it will be put.
struct Places {
    design: Placeholder,
    lists: Vec<Place>,
}

enum Place {
    Claimed(Placeholder),
    /// The same colour list is already there.
    Filled(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Transfer {
    Copy,
    Move,
}

/// Puts a design in the place claimed for it, then its colour lists. Only the
/// design has to work. A list stays behind too if another design there needs it.
fn fill(
    item: &Move,
    places: Places,
    kind: Transfer,
    put: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<Finished> {
    put(&item.from, &places.design.path)?;
    let mut finished = Finished::alone(places.design.keep());
    let is_leaving = kind == Transfer::Move && !colour_lists::is_shared(&item.from);
    for (list, place) in item.with.iter().zip(places.lists) {
        let result = match place {
            Place::Claimed(place) => {
                let result = if is_leaving {
                    put(&list.from, &place.path)
                } else {
                    copy_into_place(&list.from, &place.path)
                };
                result.map(|()| place.keep())
            }
            // Only removed once checked against the one that's staying.
            Place::Filled(to) if is_leaving => {
                remove_copy(&to, &list.from, &Task::default()).map(|()| to)
            }
            // Not ours, so undoing a copy must leave it there.
            Place::Filled(_) if kind == Transfer::Copy => continue,
            Place::Filled(to) => Ok(to),
        };
        match result {
            Ok(to) => finished.with.push(Move::alone(&list.from, to)),
            Err(error) => finished.left_behind.push((list.from.clone(), error)),
        }
    }
    Ok(finished)
}

/// Claims a name by creating an empty file, which fails if the name is taken.
/// Renaming a file replaces whatever is there, so checking first isn't enough:
/// another program could take the name in between. Removed again on failure.
struct Placeholder {
    path: PathBuf,
    is_ours: bool,
}

impl Placeholder {
    fn new(path: &Path) -> io::Result<Self> {
        OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Self {
            path: path.to_owned(),
            is_ours: true,
        })
    }

    /// The real file is now in its place. Returns where.
    fn keep(mut self) -> PathBuf {
        self.is_ours = false;
        self.path.clone()
    }
}

impl Drop for Placeholder {
    fn drop(&mut self) {
        // Only ever remove an empty file, in case something else is there now.
        if self.is_ours && fs::metadata(&self.path).is_ok_and(|file| file.len() == 0) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Copies the file, checks the copy, and only then removes the original. `to`
/// must be a placeholder.
fn move_between_drives(from: &Path, to: &Path) -> io::Result<()> {
    copy_into_place(from, to)?;
    if let Err(error) = fs::remove_file(from) {
        // Don't leave the design in two places. The original is still there.
        let _ = fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

/// Copies the file and checks the copy. `to` must be a placeholder.
fn copy_into_place(from: &Path, to: &Path) -> io::Result<()> {
    // Copied under another name, so that a half-finished copy, such as when a
    // drive is unplugged, can never be mistaken for the design.
    let part = leftovers::part_of_file(to);

    let copied = copy_and_check(from, &part).and_then(|()| fs::rename(&part, to));
    if copied.is_err() {
        let _ = fs::remove_file(&part);
    }
    copied
}

/// Each file is only opened once. Antivirus programs check a file every time
/// it's opened, which can take far longer than copying it.
fn copy_and_check(from: &Path, to: &Path) -> io::Result<()> {
    let mut original = File::open(from)?;
    let metadata = original.metadata()?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        // Read-only, hidden, system and archive.
        options.attributes(metadata.file_attributes() & 0x27);
    }
    let mut copy = options.open(to)?;

    let mut buffer = vec![0; BUFFER];
    loop {
        let count = original.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        copy.write_all(&buffer[..count])?;
    }
    copy.set_modified(metadata.modified()?)?;
    // Some drives can't store permissions, which doesn't matter for designs.
    #[cfg(unix)]
    let _ = copy.set_permissions(metadata.permissions());
    // Make sure it's really on the drive before the original goes.
    copy.sync_all()?;

    original.rewind()?;
    copy.rewind()?;
    if !are_same(&mut original, &mut copy)? {
        return Err(io::Error::other("the copy didn't match the original"));
    }
    Ok(())
}

const BUFFER: usize = 128 * 1024;

fn has_same_contents(a: &Path, b: &Path) -> io::Result<bool> {
    are_same(&mut File::open(a)?, &mut File::open(b)?)
}

/// Compares two files that are at their start.
fn are_same(a: &mut File, b: &mut File) -> io::Result<bool> {
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (vec![0; BUFFER], vec![0; BUFFER]);
    loop {
        let count = a.read(&mut left)?;
        if count == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
    }
}

fn is_same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Includes broken links, which `exists` would miss.
fn is_taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// "Rose.pes" becomes "Rose (2).pes".
fn numbered(path: &Path, number: u32) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!(" ({number})"));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    path.with_file_name(name)
}

/// Says what went wrong in plain words.
pub fn explain(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::AlreadyExists => "there is already something with this name".to_owned(),
        io::ErrorKind::NotFound => {
            "it can't be found. It may have been moved, or its drive unplugged".to_owned()
        }
        io::ErrorKind::PermissionDenied => "it's protected, or open in another program".to_owned(),
        io::ErrorKind::StorageFull => "there isn't enough space on the drive".to_owned(),
        io::ErrorKind::ReadOnlyFilesystem => "the drive can't be written to".to_owned(),
        _ => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Two folders, "a" and "b".
    fn folders() -> (TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let (a, b) = (root.path().join("a"), root.path().join("b"));
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        (root, a, b)
    }

    fn write(folder: &Path, name: &str, contents: &str) -> PathBuf {
        let path = folder.join(name);
        fs::write(&path, contents).unwrap();
        path
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn moves_files_and_back_again() {
        let (_root, a, b) = folders();
        let files = [write(&a, "1.pes", "one"), write(&a, "2.pes", "two")];
        let report = move_files(plan(&files, &b), OnClash::Refuse, &Task::default(), |_| {});
        assert!(report.failed.is_empty());
        assert_eq!((names(&a).len(), names(&b).len()), (0, 2));
        assert_eq!(read(&b.join("1.pes")), "one");

        let back = report.moved.into_iter().map(Move::reversed).collect();
        move_files(back, OnClash::Refuse, &Task::default(), |_| {});
        assert_eq!((names(&a).len(), names(&b).len()), (2, 0));
    }

    #[test]
    fn never_overwrites() {
        for (on_clash, failures, expected) in [
            (OnClash::Refuse, 1, vec!["1.pes"]),
            (OnClash::Skip, 0, vec!["1.pes"]),
            (OnClash::KeepBoth, 0, vec!["1 (2).pes", "1.pes"]),
        ] {
            let (_root, a, b) = folders();
            let file = write(&a, "1.pes", "new");
            write(&b, "1.pes", "old");
            let moves = plan(&[file], &b);
            assert_eq!(clashes(&moves), ["1.pes"]);

            let report = move_files(moves, on_clash, &Task::default(), |_| {});
            assert_eq!(report.failed.len(), failures);
            assert_eq!(names(&b), expected);
            assert_eq!(read(&b.join("1.pes")), "old");
            let kept = if on_clash == OnClash::KeepBoth {
                b.join("1 (2).pes")
            } else {
                a.join("1.pes")
            };
            assert_eq!(read(&kept), "new");
        }
    }

    #[test]
    fn finds_the_next_free_number() {
        let (_root, a, b) = folders();
        for name in ["1.pes", "1 (2).pes", "1 (3).pes"] {
            write(&b, name, "old");
        }
        let file = write(&a, "1.pes", "new");
        let report = move_files(
            plan(&[file], &b),
            OnClash::KeepBoth,
            &Task::default(),
            |_| {},
        );
        assert_eq!(report.moved[0].to, b.join("1 (4).pes"));
    }

    #[test]
    fn notices_files_that_want_the_same_name() {
        let (_root, a, b) = folders();
        let root = a.parent().unwrap();
        let files = [write(&a, "x.pes", "1"), write(root, "X.pes", "2")];
        assert_eq!(clashes(&plan(&files, &b)), ["X.pes"]);
    }

    #[test]
    fn leaves_out_files_already_in_the_folder() {
        let (_root, a, _b) = folders();
        let file = write(&a, "1.pes", "one");
        assert_eq!(plan(&[file], &a), []);
    }

    #[test]
    fn a_failure_leaves_nothing_behind_and_does_not_stop_the_rest() {
        let (_root, a, b) = folders();
        let files = [a.join("gone.pes"), write(&a, "1.pes", "one")];
        let report = move_files(plan(&files, &b), OnClash::Refuse, &Task::default(), |_| {});
        assert_eq!(report.failed.len(), 1);
        assert_eq!(names(&b), ["1.pes"]);

        let file = b.join("1.pes");
        let missing = b.join("no such folder");
        let report = move_files(
            plan(&[file], &missing),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        );
        assert_eq!(report.failed.len(), 1);
        assert_eq!(names(&b), ["1.pes"]);
    }

    #[test]
    fn can_change_only_the_capitals_in_a_name() {
        let (_root, a, _b) = folders();
        let from = write(&a, "rose.pes", "one");
        let to = a.join("Rose.pes");
        let moves = vec![Move::new(from, to)];
        assert!(
            move_files(moves, OnClash::Refuse, &Task::default(), |_| {})
                .failed
                .is_empty()
        );
        assert_eq!(names(&a), ["Rose.pes"]);
        assert_eq!(read(&a.join("Rose.pes")), "one");
    }

    #[test]
    fn moving_between_drives_keeps_the_contents_and_date() {
        let (_root, a, b) = folders();
        let from = write(&a, "1.pes", &"stitches".repeat(50_000));
        let modified = fs::metadata(&from).unwrap().modified().unwrap();
        let to = write(&b, "1.pes", "");
        std::thread::sleep(std::time::Duration::from_millis(20));

        move_between_drives(&from, &to).unwrap();
        assert_eq!((names(&a).len(), names(&b)), (0, vec!["1.pes".to_owned()]));
        assert_eq!(read(&to).len(), 400_000);
        assert_eq!(fs::metadata(&to).unwrap().modified().unwrap(), modified);
    }

    #[test]
    fn a_failed_move_between_drives_keeps_the_original() {
        let (_root, a, b) = folders();
        let from = write(&a, "1.pes", "one");
        assert!(move_between_drives(&from, &b.join("missing/1.pes")).is_err());
        assert_eq!(read(&from), "one");
        assert_eq!(names(&b), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn if_the_original_cannot_be_removed_the_copy_is() {
        use std::os::unix::fs::PermissionsExt;
        let (_root, a, b) = folders();
        let from = write(&a, "1.pes", "one");
        let to = write(&b, "1.pes", "");
        fs::set_permissions(&a, fs::Permissions::from_mode(0o555)).unwrap();
        let result = move_between_drives(&from, &to);
        fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert_eq!((names(&a).len(), names(&b).len()), (1, 0));
    }

    #[test]
    fn copies_and_undoes_it() {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "one");
        let report = copy_files(
            plan_copy(&[file], &b),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        );
        assert_eq!(
            (read(&a.join("1.pes")), read(&b.join("1.pes"))),
            ("one".into(), "one".into())
        );

        let undone = undo_copies(report.moved, &Task::default());
        assert!(undone.failed.is_empty());
        assert_eq!((names(&a), names(&b)), (vec!["1.pes".to_owned()], vec![]));
    }

    /// A design with two colour lists, and a list that isn't its own.
    fn rose(folder: &Path) -> PathBuf {
        write(folder, "Rose.RGB", "colours");
        write(folder, "Rose.col", "more colours");
        write(folder, "Tulip.rgb", "other colours");
        write(folder, "Rose.dst", "design")
    }

    const ROSE: [&str; 3] = ["Rose.RGB", "Rose.col", "Rose.dst"];

    #[test]
    fn colour_lists_move_with_their_design_and_back_again() {
        let (_root, a, b) = folders();
        let design = rose(&a);
        // Not part of the move, so undo must leave it there.
        write(&b, "Rose.edr", "somebody else's");
        let report = move_files(
            plan(&[design], &b),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        );
        assert!(report.failed.is_empty());
        assert_eq!(report.moved.len(), 1);
        assert_eq!(names(&a), ["Tulip.rgb"]);
        assert_eq!(names(&b), ["Rose.RGB", "Rose.col", "Rose.dst", "Rose.edr"]);

        let back = report.moved.into_iter().map(Move::reversed).collect();
        let report = move_files(back, OnClash::Refuse, &Task::default(), |_| {});
        assert!(report.failed.is_empty());
        assert_eq!(names(&a), [&ROSE[..], &["Tulip.rgb"]].concat());
        assert_eq!(names(&b), ["Rose.edr"]);
        assert_eq!(read(&a.join("Rose.RGB")), "colours");
    }

    #[test]
    fn colour_lists_are_copied_with_their_design() {
        let (_root, a, b) = folders();
        let design = rose(&a);
        let copies = plan_copy(&[design], &b);
        let report = copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
        assert_eq!(names(&b), ROSE);
        assert_eq!(names(&a).len(), 4);

        // Kept if it has changed since.
        write(&b, "Rose.col", "edited");
        let undone = undo_copies(report.moved, &Task::default());
        assert_eq!((undone.moved.len(), undone.failed.len()), (1, 1));
        assert_eq!(names(&b), ["Rose.col"]);
        assert_eq!(names(&a).len(), 4);
    }

    #[test]
    fn a_taken_colour_list_name_counts_as_a_clash() {
        for on_clash in [OnClash::Refuse, OnClash::Skip, OnClash::KeepBoth] {
            let (_root, a, b) = folders();
            let design = rose(&a);
            write(&b, "Rose.rgb", "old");
            let moves = plan(&[design], &b);
            assert_eq!(clashes(&moves), ["Rose.RGB"]);

            let report = move_files(moves, on_clash, &Task::default(), |_| {});
            assert_eq!(read(&b.join("Rose.rgb")), "old");
            if on_clash == OnClash::KeepBoth {
                // Still a matching set.
                let new = ["Rose (2).RGB", "Rose (2).col", "Rose (2).dst"];
                assert_eq!(names(&b), [&new[..], &["Rose.rgb"]].concat());
                assert_eq!(report.moved[0].with.len(), 2);
            } else {
                assert_eq!((names(&a).len(), names(&b).len()), (4, 1));
            }
        }
    }

    #[test]
    fn colour_lists_move_between_drives_too() {
        let (_root, a, b) = folders();
        let item = Move::new(rose(&a), b.join("Rose.dst"));
        let outcome = move_to_other_drive(&item, OnClash::Refuse, &Task::default()).unwrap();
        assert!(matches!(outcome, Outcome::Done(done) if done.with.len() == 2));
        assert_eq!(names(&a), ["Tulip.rgb"]);
        assert_eq!(names(&b), ROSE);
    }

    #[test]
    fn designs_can_share_a_colour_list() {
        let (_root, a, b) = folders();
        let designs = [write(&a, "Rose.dst", "one"), write(&a, "Rose.exp", "two")];
        write(&a, "Rose.rgb", "colours");
        let all = ["Rose.dst", "Rose.exp", "Rose.rgb"];
        let go = |moves| {
            let report = move_files(moves, OnClash::Refuse, &Task::default(), |_| {});
            assert!(report.failed.is_empty());
            report.moved
        };
        let back = |moved: Vec<Move>| moved.into_iter().rev().map(Move::reversed).collect();

        // One at a time. The first leaves the colours for the other.
        let first = go(plan(&designs[..1], &b));
        assert_eq!(names(&a), ["Rose.exp", "Rose.rgb"]);
        assert_eq!(names(&b), ["Rose.dst", "Rose.rgb"]);
        let moves = plan(&designs[1..], &b);
        assert!(clashes(&moves).is_empty());
        let second = go(moves);
        assert_eq!(
            (names(&a), names(&b).as_slice()),
            (vec![], &all.map(String::from)[..])
        );
        go(back(second));
        assert_eq!(names(&a), ["Rose.exp", "Rose.rgb"]);
        assert_eq!(names(&b), ["Rose.dst", "Rose.rgb"]);
        go(back(first));
        assert_eq!(
            (names(&a).as_slice(), names(&b)),
            (&all.map(String::from)[..], vec![])
        );

        // Both together.
        let moves = plan(&designs, &b);
        assert!(clashes(&moves).is_empty());
        let both = go(moves);
        assert_eq!((names(&a).len(), names(&b).len()), (0, 3));
        go(back(both));
        assert_eq!((names(&a).len(), names(&b).len()), (3, 0));
        assert_eq!(read(&a.join("Rose.rgb")), "colours");

        // Copies, including into the same folder.
        for (folder, expected) in [(&b, 3), (&a, 6)] {
            let copies = plan_copy(&designs, folder);
            assert!(clashes(&copies).is_empty());
            let report = copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
            assert!(report.failed.is_empty());
            assert_eq!(names(folder).len(), expected);
            assert!(
                undo_copies(report.moved, &Task::default())
                    .failed
                    .is_empty()
            );
            assert_eq!((names(&a).len(), names(&b).len()), (3, 0));
        }
    }

    #[test]
    fn undoing_a_copy_leaves_a_colour_list_that_was_already_there() {
        let (_root, a, b) = folders();
        let design = write(&a, "Rose.dst", "design");
        write(&a, "Rose.rgb", "colours");
        write(&b, "Rose.rgb", "colours");
        let copies = plan_copy(&[design], &b);
        let report = copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
        assert!(report.failed.is_empty());
        undo_copies(report.moved, &Task::default());
        assert_eq!(names(&b), ["Rose.rgb"]);
    }

    #[test]
    fn only_designs_without_colours_take_a_list_with_them() {
        let (_root, a, b) = folders();
        write(&a, "Rose.rgb", "colours");
        let folder = a.join("Rose.dst");
        fs::create_dir(&folder).unwrap();
        for item in [write(&a, "Rose.pes", "design"), folder] {
            assert!(Move::new(item, b.join("Rose.dst")).with.is_empty());
        }
    }

    #[test]
    fn copying_into_the_same_folder_adds_a_number() {
        let (_root, a, _b) = folders();
        let file = write(&a, "1.pes", "one");
        let copies = plan_copy(&[file], &a);
        assert!(clashes(&copies).is_empty());
        copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
        assert_eq!(names(&a), ["1 (2).pes", "1.pes"]);
    }

    #[test]
    fn copying_never_overwrites() {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "new");
        write(&b, "1.pes", "old");
        let copies = plan_copy(&[file], &b);
        assert_eq!(clashes(&copies), ["1.pes"]);
        let report = copy_files(copies.clone(), OnClash::Refuse, &Task::default(), |_| {});
        assert_eq!(report.failed.len(), 1);
        assert_eq!(read(&b.join("1.pes")), "old");
        copy_files(copies, OnClash::KeepBoth, &Task::default(), |_| {});
        assert_eq!(read(&b.join("1 (2).pes")), "new");
        assert_eq!(read(&b.join("1.pes")), "old");
    }

    #[test]
    fn undoing_a_copy_never_removes_the_only_version() {
        let (_root, a, b) = folders();
        let original = write(&a, "1.pes", "one");
        let copy = |to: &str| Move::new(&original, b.join(to));
        write(&b, "changed.pes", "two");
        write(&b, "same.pes", "one");
        let itself = Move::new(&original, &original);
        let report = undo_copies(vec![copy("changed.pes"), itself], &Task::default());
        assert_eq!(report.failed.len(), 2);
        assert_eq!(read(&original), "one");

        fs::remove_file(&original).unwrap();
        assert_eq!(
            undo_copies(vec![copy("same.pes")], &Task::default())
                .failed
                .len(),
            1
        );
        assert_eq!(names(&b), ["changed.pes", "same.pes"]);
    }

    #[test]
    fn spots_copies_that_differ() {
        let (_root, a, b) = folders();
        let one = write(&a, "1", "same length!");
        assert!(has_same_contents(&one, &write(&b, "2", "same length!")).unwrap());
        assert!(!has_same_contents(&one, &write(&b, "3", "same length?")).unwrap());
        assert!(!has_same_contents(&one, &write(&b, "4", "shorter")).unwrap());
    }

    /// "Animals" in folder "a", with a design, a folder and other files.
    fn animals(a: &Path) -> PathBuf {
        let animals = a.join("Animals");
        fs::create_dir_all(animals.join("Cats/Empty")).unwrap();
        write(&animals, "hare.pes", "hare");
        write(&animals, ".hidden", "secret");
        write(&animals.join("Cats"), "notes.txt", "notes");
        animals
    }

    fn assert_animals(folder: &Path) {
        assert_eq!(names(folder), [".hidden", "Cats", "hare.pes"]);
        assert_eq!(names(&folder.join("Cats")), ["Empty", "notes.txt"]);
        assert_eq!(read(&folder.join("hare.pes")), "hare");
        assert_eq!(read(&folder.join(".hidden")), "secret");
        assert_eq!(read(&folder.join("Cats/notes.txt")), "notes");
    }

    #[test]
    fn moves_a_folder_and_back_again() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        let moves = plan(std::slice::from_ref(&from), &b);
        let report = move_files(moves, OnClash::Refuse, &Task::default(), |_| {});
        assert_eq!(report.moved[0].to, b.join("Animals"));
        assert!(names(&a).is_empty());
        assert_animals(&b.join("Animals"));

        let back = plan(&[b.join("Animals")], &a);
        move_files(back, OnClash::Refuse, &Task::default(), |_| {});
        assert!(names(&b).is_empty());
        assert_animals(&from);
    }

    #[test]
    fn moves_a_folder_between_drives() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        folders::move_between_drives(&from, &b.join("Animals"), &Task::default()).unwrap();
        assert!(names(&a).is_empty());
        assert_eq!(names(&b), ["Animals"]);
        assert_animals(&b.join("Animals"));
    }

    #[test]
    fn copies_a_folder_and_undoes_it() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        let report = copy_files(
            plan_copy(std::slice::from_ref(&from), &b),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        );
        assert_animals(&from);
        assert_animals(&b.join("Animals"));
        assert_eq!(names(&b), ["Animals"]);

        assert!(
            undo_copies(report.moved, &Task::default())
                .failed
                .is_empty()
        );
        assert_animals(&from);
        assert!(names(&b).is_empty());
    }

    #[test]
    fn undo_keeps_a_copied_folder_that_has_changed() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        let copied = copy_files(
            plan_copy(std::slice::from_ref(&from), &b),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        )
        .moved;
        let extra = write(&b.join("Animals/Cats"), "new.pes", "new");
        assert_eq!(
            undo_copies(copied.clone(), &Task::default()).failed.len(),
            1
        );
        assert_eq!(read(&extra), "new");

        fs::remove_file(&extra).unwrap();
        write(&b.join("Animals"), "hare.pes", "HARE");
        assert_eq!(undo_copies(copied, &Task::default()).failed.len(), 1);
        assert_eq!(read(&b.join("Animals/hare.pes")), "HARE");
    }

    #[test]
    fn never_merges_folders() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        fs::create_dir(b.join("Animals")).unwrap();
        let moves = plan(std::slice::from_ref(&from), &b);
        assert_eq!(clashes(&moves), ["Animals"]);
        assert_eq!(
            move_files(moves.clone(), OnClash::Refuse, &Task::default(), |_| {})
                .failed
                .len(),
            1
        );
        assert!(
            move_files(moves.clone(), OnClash::Skip, &Task::default(), |_| {})
                .moved
                .is_empty()
        );
        assert_animals(&from);

        move_files(moves, OnClash::KeepBoth, &Task::default(), |_| {});
        assert!(names(&b.join("Animals")).is_empty());
        assert_animals(&b.join("Animals (2)"));
    }

    #[test]
    fn copying_a_folder_beside_itself_adds_a_number() {
        let (_root, a, _b) = folders();
        let folder = a.join("Dr. Rose");
        fs::create_dir(&folder).unwrap();
        copy_files(
            plan_copy(&[folder], &a),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        );
        assert_eq!(names(&a), ["Dr. Rose", "Dr. Rose (2)"]);
    }

    #[test]
    fn a_folder_cannot_go_inside_itself() {
        let (_root, a, _b) = folders();
        let from = animals(&a);
        for target in [from.clone(), from.join("Cats")] {
            let paths = [from.clone()];
            let moved = move_files(
                plan(&paths, &target),
                OnClash::KeepBoth,
                &Task::default(),
                |_| {},
            );
            let copied = copy_files(
                plan_copy(&paths, &target),
                OnClash::KeepBoth,
                &Task::default(),
                |_| {},
            );
            for report in [moved, copied] {
                assert_eq!(report.failed[0].message, "a folder can't go inside itself");
            }
        }
        assert_animals(&from);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_copied_whole_is_left_alone() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (_root, a, b) = folders();
        let from = animals(&a);
        let to = b.join("Animals");
        let link = from.join("Cats/link");
        symlink("/", &link).unwrap();
        assert!(folders::move_between_drives(&from, &to, &Task::default()).is_err());
        fs::remove_file(&link).unwrap();

        // Can't be read.
        let hare = from.join("hare.pes");
        fs::set_permissions(&hare, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(folders::move_between_drives(&from, &to, &Task::default()).is_err());
        fs::set_permissions(&hare, fs::Permissions::from_mode(0o644)).unwrap();

        // Can be copied, but not removed.
        fs::set_permissions(&a, fs::Permissions::from_mode(0o555)).unwrap();
        assert!(folders::move_between_drives(&from, &to, &Task::default()).is_err());
        fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(names(&b).is_empty());
        assert_eq!(names(&a), ["Animals"]);
        assert_animals(&from);
    }

    #[test]
    fn copies_protected_files() {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "one");
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();
        let report = copy_files(
            plan_copy(&[file], &b),
            OnClash::Refuse,
            &Task::default(),
            |_| {},
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        let copy = fs::metadata(b.join("1.pes")).unwrap();
        assert!(copy.permissions().readonly());
    }

    #[test]
    fn counts_files_and_copies_many_at_once() {
        let (_root, a, b) = folders();
        let mut paths: Vec<_> = (0..100)
            .map(|number| write(&a, &format!("{number}.pes"), &number.to_string()))
            .collect();
        paths.push(animals(&a));
        let task = Task::default();
        let report = copy_files(plan_copy(&paths, &b), OnClash::Refuse, &task, |_| {});
        // In the order they were asked for.
        assert_eq!(
            report
                .moved
                .iter()
                .map(|item| &item.from)
                .collect::<Vec<_>>(),
            paths.iter().collect::<Vec<_>>()
        );
        for number in 0..100 {
            assert_eq!(read(&b.join(format!("{number}.pes"))), number.to_string());
        }
        // Three of them are in the folder.
        let (done, total) = (103, 103);
        assert_eq!(task.progress(), Progress { done, total });
        assert_eq!(names(&b).len(), 101);
    }

    #[test]
    fn cancelling_leaves_no_part_of_a_folder() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        for number in 0..500 {
            write(&from.join("Cats/Empty"), &format!("{number}.pes"), "x");
        }
        let task = Task::default();
        let report = std::thread::scope(|scope| {
            scope.spawn(|| {
                while task.progress().done < 5 {
                    std::thread::yield_now();
                }
                task.cancel();
            });
            folders::move_between_drives(&from, &b.join("Animals"), &task)
        });
        assert_eq!(report.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert!(task.progress().done < 503);
        assert!(names(&b).is_empty());
        assert_eq!(names(&a), ["Animals"]);
        assert_eq!(names(&from.join("Cats/Empty")).len(), 500);

        // Nothing starts once it's cancelled.
        let report = copy_files(plan_copy(&[from], &b), OnClash::Refuse, &task, |_| {});
        assert!(report.cancelled && report.moved.is_empty() && report.failed.is_empty());
        assert!(names(&b).is_empty());
    }
}
