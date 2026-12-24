//! Clears up after a copy or move that was cut short, such as by a power cut or
//! an unplugged drive.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Part of the hidden name of a copy that isn't finished.
const PART: &str = "part";

/// Part of the hidden name of an original, put aside once its copy is finished.
const OLD: &str = "old";

/// Has `write` make a file under a hidden name, then gives it its real one. Half
/// a file, such as when a drive is unplugged, is never mistaken for a design.
pub(crate) fn write_whole(
    to: &Path,
    write: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let part = part_of_file(to);
    let written = write(&part).and_then(|()| fs::rename(&part, to));
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written
}

/// The hidden name for a copy of a file until it's finished.
fn part_of_file(to: &Path) -> PathBuf {
    hidden(to, PART, "")
}

/// An unused hidden name for a copy of a folder until it's finished.
pub(crate) fn part_of_folder(to: &Path) -> PathBuf {
    unused(to, PART)
}

/// An unused hidden name for a folder that is about to be removed.
pub(crate) fn aside(folder: &Path) -> PathBuf {
    unused(folder, OLD)
}

fn unused(folder: &Path, purpose: &str) -> PathBuf {
    (1..)
        .map(|number: u32| hidden(folder, purpose, &number.to_string()))
        .find(|path| fs::symlink_metadata(path).is_err())
        .expect("there is always another number")
}

/// "Rose.pes" becomes ".Rose.pes.shewme-part".
fn hidden(path: &Path, purpose: &str, number: &str) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".shewme-{purpose}{number}"));
    path.with_file_name(name)
}

/// The visible name, and what the hidden one was for.
fn parse(name: &str) -> Option<(&str, &str)> {
    let (visible, purpose) = name.strip_prefix('.')?.rsplit_once(".shewme-")?;
    let purpose = purpose.trim_end_matches(|c: char| c.is_ascii_digit());
    ([PART, OLD].contains(&purpose) && !visible.is_empty()).then_some((visible, purpose))
}

/// Whether a name is one that only this app gives, while copying or moving.
pub(crate) fn is_leftover(name: &str) -> bool {
    parse(name).is_some()
}

/// Removes an unfinished copy, whose original was never touched. An original
/// that was put aside gets its name back instead, even though it was copied,
/// because only the user should decide that it can go.
///
/// Nothing may be copying or moving at the time.
pub(crate) fn clear(path: &Path) {
    let Some((visible, purpose)) = path.file_name().and_then(|name| parse(name.to_str()?)) else {
        return;
    };
    let visible = path.with_file_name(visible);
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    // If anything fails, it's tried again the next time the folder is opened.
    if purpose == OLD {
        if fs::symlink_metadata(&visible).is_err() {
            let _ = fs::rename(path, &visible);
        }
    } else if metadata.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else if fs::remove_file(path).is_ok() {
        // An empty file was holding the name for the copy.
        if fs::symlink_metadata(&visible).is_ok_and(|file| file.is_file() && file.len() == 0) {
            let _ = fs::remove_file(&visible);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn recognises_only_its_own_names() {
        for path in [
            part_of_file(Path::new("/a/Rose.pes")),
            part_of_folder(Path::new("/a/Dr. Rose")),
            aside(Path::new("/a/Roses")),
        ] {
            assert!(is_leftover(path.file_name().unwrap().to_str().unwrap()));
        }
        for name in [
            "Rose.pes",
            ".Rose.pes",
            "Rose.pes.shewme-part",
            ".Rose.shewme-parts",
            ".Rose.shewme-",
            "..shewme-other1",
            ".shewme-part",
        ] {
            assert!(!is_leftover(name), "{name}");
        }
    }

    #[test]
    fn clears_up_without_touching_anything_else() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path();
        let write = |name: &str, data: &str| fs::write(folder.join(name), data).unwrap();
        // A file whose copy was cut short, and one that was there already.
        write("Rose.pes", "");
        write(".Rose.pes.shewme-part", "half");
        write("Tulip.pes", "whole");
        write(".Tulip.pes.shewme-part", "half");
        write("Empty.pes", "");
        write(".hidden", "mine");
        // An unfinished folder, and two that were put aside.
        for name in [
            ".New.shewme-part1",
            ".Old.shewme-old1",
            ".Taken.shewme-old2",
            "Taken",
        ] {
            fs::create_dir(folder.join(name)).unwrap();
            write(&format!("{name}/1.pes"), "one");
        }

        for name in names(folder).iter().filter(|name| is_leftover(name)) {
            clear(&folder.join(name));
        }
        assert_eq!(
            names(folder),
            [
                ".Taken.shewme-old2",
                ".hidden",
                "Empty.pes",
                "Old",
                "Taken",
                "Tulip.pes"
            ]
        );
        assert!(folder.join("Old/1.pes").is_file());
        assert_eq!(fs::read(folder.join("Tulip.pes")).unwrap(), b"whole");
    }
}
