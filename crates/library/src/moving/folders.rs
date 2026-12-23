//! Copies and moves whole folders, including files the app doesn't show.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{copy_and_check, has_same_contents, is_taken};

/// Something inside a folder.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    /// Relative to the folder.
    path: PathBuf,
    /// The size and date of a file, or `None` for a folder.
    file: Option<(u64, SystemTime)>,
}

/// Everything inside a folder, with each folder before what's in it. Fails if
/// anything can't be read, so that nothing is left behind by mistake.
fn contents(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut waiting = vec![PathBuf::new()];
    while let Some(parent) = waiting.pop() {
        for entry in fs::read_dir(folder.join(&parent))? {
            let entry = entry?;
            if is_system_file(&entry.file_name()) {
                continue;
            }
            let path = parent.join(entry.file_name());
            let metadata = entry.metadata()?;
            let file = if metadata.is_dir() {
                waiting.push(path.clone());
                None
            } else if metadata.is_file() {
                Some((metadata.len(), metadata.modified()?))
            } else {
                // Following a link could copy a whole drive, or never end.
                return Err(io::Error::other(
                    "it contains a link to somewhere else, which can't be copied",
                ));
            };
            entries.push(Entry { path, file });
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// Files the computer makes for itself, and makes again when needed. They come
/// and go, so they would make identical folders look different.
fn is_system_file(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with("._") || name == ".DS_Store" || name.eq_ignore_ascii_case("thumbs.db")
}

/// Copies a folder and checks every file. Nothing is at `to` until it's all there.
pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    copy_contents(from, to).map(|_| ())
}

fn copy_contents(from: &Path, to: &Path) -> io::Result<Vec<Entry>> {
    let entries = contents(from)?;
    let part = hidden_name(to, "part");
    fs::create_dir(&part)?;
    let copied = entries
        .iter()
        .try_for_each(|entry| {
            let (source, target) = (from.join(&entry.path), part.join(&entry.path));
            if entry.file.is_some() {
                copy_and_check(&source, &target)
            } else {
                fs::create_dir(target)
            }
        })
        .and_then(|()| rename(&part, to));
    if let Err(error) = copied {
        let _ = fs::remove_dir_all(&part);
        return Err(error);
    }
    Ok(entries)
}

/// Copies a folder, checks it, and only then removes the original.
pub fn move_between_drives(from: &Path, to: &Path) -> io::Result<()> {
    let entries = copy_contents(from, to)?;
    // Moving it aside first shows that nothing in it is in use or protected,
    // while it can still be put back whole.
    let aside = hidden_name(from, "old");
    let removable = fs::rename(from, &aside).and_then(|()| {
        if contents(&aside).is_ok_and(|now| now == entries) {
            return Ok(());
        }
        fs::rename(&aside, from)?;
        Err(io::Error::other(
            "something in it changed while it was being moved",
        ))
    });
    if let Err(error) = removable {
        // Don't leave it in two places. The original is still there.
        let _ = fs::remove_dir_all(to);
        return Err(error);
    }
    if fs::remove_dir_all(&aside).is_err() && aside.exists() {
        // The copy is complete, but don't hide whatever is left.
        let _ = rename(&aside, from);
    }
    Ok(())
}

/// Whether two folders hold the same things, comparing every file.
pub fn is_same(a: &Path, b: &Path) -> io::Result<bool> {
    let (left, right) = (contents(a)?, contents(b)?);
    if left.len() != right.len() {
        return Ok(false);
    }
    for (x, y) in left.iter().zip(&right) {
        if x.path != y.path || x.file.is_some() != y.file.is_some() {
            return Ok(false);
        }
        if x.file.is_some() && !has_same_contents(&a.join(&x.path), &b.join(&y.path))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether something at `to` would be inside the folder `from`.
pub fn is_inside(from: &Path, to: &Path) -> bool {
    match (from.canonicalize(), to.parent().map(Path::canonicalize)) {
        (Ok(from), Some(Ok(parent))) => parent.starts_with(from),
        _ => false,
    }
}

/// Renames a folder, unless the name is taken. If another program takes it just
/// after the check, a folder with anything in it still can't be replaced.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    if is_taken(to) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

/// An unused name beside a folder, for one that's not ready to be seen.
fn hidden_name(folder: &Path, purpose: &str) -> PathBuf {
    let mut number = 1;
    loop {
        let mut name = OsString::from(".");
        name.push(folder.file_name().unwrap_or_default());
        name.push(format!(".shewme-{purpose}{number}"));
        let path = folder.with_file_name(name);
        if !is_taken(&path) {
            return path;
        }
        number += 1;
    }
}
