//! Claims names for files before anything is put there, so that nothing is ever
//! overwritten.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use super::files::{copy_into_place, has_same_contents, is_same_file, is_taken, remove_copy};
use super::{Finished, Move, OnClash, folders};
use crate::colour_lists;
use crate::task::Task;

/// Finds a name for a folder, or another like it if both are being kept. `None`
/// means the folder should be skipped.
pub(crate) fn folder_name(
    from: &Path,
    to: &Path,
    on_clash: OnClash,
) -> io::Result<Option<PathBuf>> {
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
pub(crate) fn claim(item: &Move, on_clash: OnClash) -> io::Result<Option<Places>> {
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
pub(crate) fn is_already_there(list: &Move, to: &Path) -> bool {
    to.is_file()
        && !is_same_file(&list.from, to)
        && has_same_contents(&list.from, to).unwrap_or(false)
}

/// Where a file and everything that goes with it will be put.
pub(crate) struct Places {
    design: Placeholder,
    lists: Vec<Place>,
}

pub(crate) enum Place {
    Claimed(Placeholder),
    /// The same colour list is already there.
    Filled(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Transfer {
    Copy,
    Move,
}

/// Puts a design in the place claimed for it, then its colour lists. Only the
/// design has to work. A list stays behind too if another design there needs it.
pub(crate) fn fill(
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
pub(crate) struct Placeholder {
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

/// "Rose.pes" becomes "Rose (2).pes".
pub(crate) fn numbered(path: &Path, number: u32) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!(" ({number})"));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    path.with_file_name(name)
}
