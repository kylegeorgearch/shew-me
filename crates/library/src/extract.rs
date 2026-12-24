//! Unpacks zip files.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::archive::{Archive, Entry, LOCKED, top_names};
use crate::library::lock;
use crate::moving::files::is_taken;
use crate::moving::places::{folder_name, numbered};
use crate::moving::{folders, move_files, plan};
use crate::recycling::recycle;
use crate::task::{THREADS, Task, try_each};
use crate::{Library, Move, MoveReport, OnClash, leftovers};

/// More than any real zip file of designs. Small zip files can be made that
/// unpack to fill any drive.
const MAX_TOTAL: u64 = 20 * 1024 * 1024 * 1024;

/// What to unpack, and where.
#[derive(Debug, Clone)]
pub struct Extraction {
    pub zip: PathBuf,
    /// Files and folders inside the zip file, all in the same place. Empty for
    /// everything.
    pub chosen: Vec<PathBuf>,
    pub to: PathBuf,
    /// Puts everything in a new folder with this name. If it's taken, a number
    /// is added.
    pub new_folder: Option<String>,
    /// Moves the zip file to the Recycle Bin, if everything was unpacked.
    pub delete_zip: bool,
}

/// A file to unpack, and where it goes.
struct Item {
    entry: Entry,
    to: PathBuf,
}

impl Extraction {
    fn items(&self, archive: &Archive) -> Vec<Item> {
        let chosen: Vec<&Path> = self
            .chosen
            .iter()
            .filter_map(|path| path.strip_prefix(&self.zip).ok())
            .collect();
        let base = chosen.first().and_then(|path| path.parent());
        let base = base.unwrap_or(Path::new(""));
        archive
            .entries
            .iter()
            .filter(|entry| {
                self.chosen.is_empty() || chosen.iter().any(|path| entry.path.starts_with(path))
            })
            .filter_map(|entry| {
                Some(Item {
                    entry: entry.clone(),
                    to: entry.path.strip_prefix(base).ok()?.to_owned(),
                })
            })
            .collect()
    }
}

/// The names that are already taken where the files would go.
pub fn extraction_clashes(request: &Extraction) -> io::Result<Vec<String>> {
    if request.new_folder.is_some() {
        return Ok(Vec::new());
    }
    let archive = Archive::open(&request.zip)?;
    let items = request.items(&archive);
    let mut names = top_names(items.iter().map(|item| item.to.as_path()));
    names.retain(|name| is_taken(&request.to.join(name)));
    Ok(names)
}

impl Library {
    /// Unpacks a zip file, or some of what's in it. Nothing appears until it
    /// has all been unpacked and checked.
    pub fn extract(&self, request: &Extraction, on_clash: OnClash) -> io::Result<MoveReport> {
        let _job = self.start_job();
        let mut report = extract(request, on_clash, &self.task)?;
        let is_complete =
            !report.cancelled && report.failed.is_empty() && on_clash != OnClash::Skip;
        if request.delete_zip
            && is_complete
            && let Err(failure) = recycle(&request.zip)
        {
            report.failed.push(failure);
        }
        Ok(report)
    }
}

fn extract(request: &Extraction, on_clash: OnClash, task: &Task) -> io::Result<MoveReport> {
    let archive = Archive::open(&request.zip)?;
    let mut items = request.items(&archive);
    if items.is_empty() {
        return Err(io::Error::other("there is nothing in it to unpack"));
    }
    if items.iter().any(|item| item.entry.is_locked()) {
        return Err(io::Error::other(LOCKED));
    }
    // A zip file called "Roses" often has everything in a folder called "Roses".
    if let Some(name) = &request.new_folder
        && items.iter().all(|item| {
            let mut parts = item.to.components();
            let first = parts.next().map(|part| part.as_os_str().to_string_lossy());
            first.is_some_and(|first| first.to_lowercase() == name.to_lowercase())
                && parts.next().is_some()
        })
    {
        for item in &mut items {
            item.to = item.to.components().skip(1).collect();
        }
    }
    let total = items
        .iter()
        .map(|item| u128::from(item.entry.size))
        .sum::<u128>();
    if total > u128::from(MAX_TOTAL) {
        return Err(io::Error::other("it would be too big once unpacked"));
    }
    if fs4::available_space(&request.to).is_ok_and(|free| u128::from(free) < total) {
        return Err(io::ErrorKind::StorageFull.into());
    }

    task.expect(items.len());
    let name = request.zip.file_stem().unwrap_or_default();
    let part = leftovers::part_of_folder(&request.to.join(name));
    fs::create_dir(&part)?;
    let result = unpack_all(archive, &items, &part, task)
        .and_then(|()| put_in_place(request, &part, on_clash));
    // Empty by now, unless something failed or was skipped.
    let _ = fs::remove_dir_all(&part);
    match result {
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(MoveReport {
            cancelled: true,
            ..MoveReport::default()
        }),
        result => result,
    }
}

fn unpack_all(archive: Archive, items: &[Item], part: &Path, task: &Task) -> io::Result<()> {
    // Each thread needs its own place in the zip file.
    let mut archives = vec![archive];
    for _ in 1..THREADS.min(items.len()) {
        archives.push(archives[0].reopen()?);
    }
    let archives = Mutex::new(archives);
    try_each(items, |item| {
        task.check()?;
        let mut archive = lock(&archives).pop().ok_or(io::ErrorKind::Other)?;
        let result = unpack_one(&mut archive, item, part);
        lock(&archives).push(archive);
        result.map_err(|error| {
            // Say which one, but keep what other errors mean.
            if error.kind() == io::ErrorKind::Other {
                let name = item.to.file_name().unwrap_or_default().to_string_lossy();
                io::Error::other(format!("“{name}” couldn't be unpacked: {error}"))
            } else {
                error
            }
        })?;
        task.finished_file();
        Ok(())
    })?;
    task.check()
}

fn unpack_one(archive: &mut Archive, item: &Item, part: &Path) -> io::Result<()> {
    let to = part.join(&item.to);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    // Two names can be the same to Windows, or once they have been made safe.
    let mut number = 1;
    let mut file = loop {
        let path = match number {
            1 => to.clone(),
            _ => numbered(&to, number),
        };
        match File::create_new(path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            result => break result?,
        }
    };
    archive.unpack(&item.entry, &mut file)?;
    file.flush()?;
    // The user may delete the zip file next.
    file.sync_all()
}

fn put_in_place(request: &Extraction, part: &Path, on_clash: OnClash) -> io::Result<MoveReport> {
    if let Some(name) = &request.new_folder {
        let wanted = request.to.join(name);
        let to = folder_name(part, &wanted, OnClash::KeepBoth)?.unwrap_or(wanted);
        folders::rename(part, &to)?;
        return Ok(MoveReport {
            moved: vec![Move::alone(&request.zip, to)],
            ..MoveReport::default()
        });
    }
    let files = fs::read_dir(part)?
        .map(|entry| Ok(entry?.path()))
        .collect::<io::Result<Vec<_>>>()?;
    let mut moves = plan(&files, &request.to);
    // Colour lists go with their designs, so not by themselves as well.
    let along: Vec<PathBuf> = moves
        .iter()
        .flat_map(|item| item.with.iter().map(|list| list.from.clone()))
        .collect();
    moves.retain(|item| !along.contains(&item.from));
    moves.sort_by(|a, b| a.from.cmp(&b.from));
    let before = names_in(&request.to)?;
    let mut report = move_files(moves, on_clash, &Task::default(), |_| {});
    // An identical colour list may have been there already. That one isn't ours,
    // so undoing this must leave it.
    for item in &mut report.moved {
        item.with
            .retain(|list| lowercase_name(&list.to).is_none_or(|name| !before.contains(&name)));
    }
    Ok(report)
}

/// In lowercase, as Windows ignores capitals.
fn names_in(folder: &Path) -> io::Result<HashSet<String>> {
    fs::read_dir(folder)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().to_lowercase()))
        .collect()
}

fn lowercase_name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_string_lossy().to_lowercase())
}
