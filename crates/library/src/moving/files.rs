//! Copies, compares and removes single files.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::Path;

use super::folders;
use crate::leftovers;
use crate::task::Task;

/// Copies the file, checks the copy, and only then removes the original. `to`
/// must be a placeholder.
pub(crate) fn move_between_drives(from: &Path, to: &Path) -> io::Result<()> {
    copy_into_place(from, to)?;
    if let Err(error) = fs::remove_file(from) {
        // Don't leave the design in two places. The original is still there.
        let _ = fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

/// Copies the file and checks the copy. `to` must be a placeholder.
pub(crate) fn copy_into_place(from: &Path, to: &Path) -> io::Result<()> {
    leftovers::write_whole(to, |part| copy_and_check(from, part))
}

/// Each file is only opened once. Antivirus programs check a file every time
/// it's opened, which can take far longer than copying it.
pub(crate) fn copy_and_check(from: &Path, to: &Path) -> io::Result<()> {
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

pub(crate) const BUFFER: usize = 128 * 1024;

pub(crate) fn has_same_contents(a: &Path, b: &Path) -> io::Result<bool> {
    are_same(&mut File::open(a)?, &mut File::open(b)?)
}

/// Compares two files that are at their start.
pub(crate) fn are_same(a: &mut File, b: &mut File) -> io::Result<bool> {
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

pub(crate) fn remove_copy(original: &Path, copy: &Path, task: &Task) -> io::Result<()> {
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

pub(crate) fn is_same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Includes broken links, which `exists` would miss.
pub(crate) fn is_taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}
