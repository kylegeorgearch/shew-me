//! Looks inside zip files, which can be browsed as if they were folders.
//!
//! A design inside a zip file has a path like "/designs/Roses.zip/Red/1.pes".
//! Zip files come from the internet, so nothing in them can be trusted: not
//! names, sizes or how many files they say they hold.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use shew_design::COLOUR_LISTS;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::browse::{Contents, attach_colour_lists, is_design, natural_order, sort};
use crate::moving::is_system_file;
use crate::{FileStamp, Folder, colour_lists};

/// Far more than any real collection of designs has.
const MAX_FILES: usize = 100_000;

/// Windows can't use longer names, and a name inside can be up to 64 KB.
const MAX_NAME: usize = 200;

const MAX_DEPTH: usize = 20;

/// A file inside a zip file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Where the zip file keeps it.
    index: usize,
    /// Safe to use on any computer. It never leads outside the zip file.
    pub path: PathBuf,
    /// What the zip file claims, so it still has to be checked.
    pub size: u64,
    is_locked: bool,
}

impl Entry {
    pub fn is_locked(&self) -> bool {
        self.is_locked
    }
}

pub(crate) struct Archive {
    path: PathBuf,
    zip: ZipArchive<BufReader<File>>,
    pub entries: Vec<Entry>,
}

/// Whether a file's name says it's a zip file.
pub fn is_archive(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

/// Splits a path into a zip file and the path inside it, which is empty for the
/// zip file itself. `None` if it isn't in one.
pub(crate) fn split(path: &Path) -> Option<(&Path, &Path)> {
    // A folder can have a name ending in ".zip" as well.
    let zip = path
        .ancestors()
        .find(|part| is_archive(part) && part.is_file())?;
    Some((zip, path.strip_prefix(zip).ok()?))
}

/// The zip file that a path leads to, or inside.
pub fn archive_of(path: &Path) -> Option<&Path> {
    split(path).map(|(zip, _)| zip)
}

/// Whether a path is a zip file, or something inside one.
pub fn is_in_archive(path: &Path) -> bool {
    split(path).is_some()
}

impl Archive {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = BufReader::new(File::open(path)?);
        protect(|| {
            let zip = ZipArchive::new(file).map_err(explain)?;
            if zip.len() > MAX_FILES {
                return Err(io::Error::other("this zip file has too many files in it"));
            }
            let entries = (0..zip.len())
                .filter_map(|index| {
                    let entry = zip.by_index_data(index).ok()?;
                    if !entry.is_file() || entry.is_symlink() {
                        return None;
                    }
                    Some(Entry {
                        index,
                        path: safe_path(&entry.name().ok()?)?,
                        size: entry.size(),
                        is_locked: entry.encrypted(),
                    })
                })
                .collect();
            Ok(Self {
                path: path.to_owned(),
                zip,
                entries,
            })
        })
    }

    /// Another one for the same file, to read two things at once.
    pub fn reopen(&self) -> io::Result<Self> {
        let again = Self::open(&self.path)?;
        if again.entries != self.entries {
            return Err(io::Error::other(
                "the zip file changed while it was being unpacked",
            ));
        }
        Ok(again)
    }

    /// Unpacks a file, passing on a little at a time. Fails if it's damaged, or
    /// bigger than it claims to be.
    pub fn unpack(&mut self, entry: &Entry, to: &mut impl io::Write) -> io::Result<()> {
        if entry.is_locked {
            return Err(io::Error::other(LOCKED));
        }
        protect(|| {
            let mut file = self.zip.by_index(entry.index).map_err(explain)?;
            // Reading to the end is what checks that it isn't damaged.
            let mut limited = (&mut file).take(entry.size.saturating_add(1));
            let written = io::copy(&mut limited, to).map_err(explain_reading)?;
            if written != entry.size {
                return Err(io::Error::other(DAMAGED));
            }
            Ok(())
        })
    }
}

pub(crate) const LOCKED: &str = "it needs a password, which this app can't unlock yet";

const DAMAGED: &str = "the zip file is damaged. Try downloading it again";

/// Reads a file inside a zip file into memory. `None` if it's over the limit.
pub(crate) fn read(zip: &Path, inside: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut archive = Archive::open(zip)?;
    let entry = archive
        .entries
        .iter()
        .find(|entry| entry.path == inside)
        .cloned()
        .ok_or(io::ErrorKind::NotFound)?;
    if entry.size > limit {
        return Ok(None);
    }
    // The size could be a lie, so the space for it isn't set aside first.
    let mut data = Vec::new();
    archive.unpack(&entry, &mut data)?;
    Ok(Some(data))
}

/// Lists a zip file, or a folder inside one, as `browse::list` does for others.
pub(crate) fn list(zip: &Path, inside: &Path) -> io::Result<Contents> {
    let stamp = stamp(zip)?;
    let archive = Archive::open(zip)?;
    let mut contents = Contents::default();
    let mut folders = BTreeSet::new();
    let mut lists = Vec::new();
    for entry in &archive.entries {
        let Ok(rest) = entry.path.strip_prefix(inside) else {
            continue;
        };
        let mut parts = rest.components();
        let Some(first) = parts.next() else { continue };
        let path = zip.join(&entry.path);
        if parts.next().is_some() {
            folders.insert(first.as_os_str().to_owned());
        } else if colour_lists::is_colour_list(&path) {
            lists.push(stamp.for_entry(path, entry.size));
        } else if is_design(&path) {
            contents.designs.push(stamp.for_entry(path, entry.size));
        }
    }
    let is_missing = folders.is_empty() && contents.designs.is_empty();
    if is_missing && !inside.as_os_str().is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    contents.folders = folders
        .into_iter()
        .map(|name| Folder {
            path: zip.join(inside).join(&name),
            name: name.to_string_lossy().into_owned(),
        })
        .collect();
    attach_colour_lists(&mut contents.designs, lists);
    sort(&mut contents);
    Ok(contents)
}

/// The colour lists beside a design in a zip file, best first.
pub(crate) fn colour_lists_beside(zip: &Path, inside: &Path) -> Vec<FileStamp> {
    let (Ok(stamp), Ok(archive)) = (stamp(zip), Archive::open(zip)) else {
        return Vec::new();
    };
    let is_same = |a: Option<&OsStr>, b: Option<&OsStr>| match (a, b) {
        (Some(a), Some(b)) => {
            a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
        }
        _ => false,
    };
    let mut lists: Vec<_> = archive
        .entries
        .iter()
        .filter(|entry| {
            entry.path.parent() == inside.parent()
                && is_same(entry.path.file_stem(), inside.file_stem())
                && COLOUR_LISTS
                    .iter()
                    .any(|known| is_same(entry.path.extension(), Some(OsStr::new(known))))
        })
        .map(|entry| stamp.for_entry(zip.join(&entry.path), entry.size))
        .collect();
    lists.sort_by_key(|list| colour_lists::rank(&list.path));
    lists
}

/// A file inside a zip file, which changes when the zip file does.
pub(crate) fn stamp_of(zip: &Path, inside: &Path) -> io::Result<FileStamp> {
    let archive = Archive::open(zip)?;
    let entry = archive
        .entries
        .iter()
        .find(|entry| entry.path == inside)
        .ok_or(io::ErrorKind::NotFound)?;
    Ok(stamp(zip)?.for_entry(zip.join(inside), entry.size))
}

struct Stamp {
    modified: i64,
}

fn stamp(zip: &Path) -> io::Result<Stamp> {
    let modified = std::fs::metadata(zip)?.modified()?;
    let age = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(Stamp {
        modified: i64::try_from(age.as_millis()).unwrap_or(0),
    })
}

impl Stamp {
    fn for_entry(&self, path: PathBuf, size: u64) -> FileStamp {
        FileStamp {
            path,
            size,
            modified: self.modified,
            colours: String::new(),
        }
    }
}

/// Turns a name in a zip file into a path that can't lead anywhere else, and
/// that Windows allows. `None` for anything that should be left out.
fn safe_path(name: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    // Some programs on Windows use the wrong kind of slash.
    let parts = name
        .split(['/', '\\'])
        .filter(|part| !["", "."].contains(part));
    for (depth, part) in parts.enumerate() {
        if part == ".." || part == "__MACOSX" || depth >= MAX_DEPTH {
            return None;
        }
        path.push(safe_name(part));
    }
    let name = path.file_name()?;
    (!is_system_file(name)).then_some(path)
}

/// Changes a name as little as possible, so that Windows allows it.
fn safe_name(name: &str) -> String {
    let mut safe: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    if safe.chars().count() > MAX_NAME {
        // Keep the end, as it says what kind of file it is.
        let skipped = safe.chars().count() - MAX_NAME;
        safe = safe.chars().skip(skipped).collect();
    }
    // Windows drops these from the end, so two names could become one.
    while safe.ends_with(['.', ' ']) {
        safe.pop();
        safe.push('_');
    }
    if crate::naming::is_reserved(&safe) {
        safe.insert(0, '_');
    }
    safe
}

/// Reading a damaged file should never panic, but if it does, only this one is
/// lost.
fn protect<T>(work: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err(io::Error::other(DAMAGED)))
}

fn explain(error: ZipError) -> io::Error {
    match error {
        ZipError::Io(error) => explain_reading(error),
        ZipError::InvalidPassword => io::Error::other(LOCKED),
        ZipError::CompressionMethodNotSupported(_) | ZipError::UnsupportedArchive(_) => {
            io::Error::other("it was made in a way that this app can't unpack")
        }
        _ => io::Error::other(DAMAGED),
    }
}

fn explain_reading(error: io::Error) -> io::Error {
    match error.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidInput => {
            io::Error::other(DAMAGED)
        }
        _ => error,
    }
}

/// The names at the top of what would be unpacked, sorted.
pub(crate) fn top_names<'a>(entries: impl IntoIterator<Item = &'a Path>) -> Vec<String> {
    let names: BTreeSet<Cow<str>> = entries
        .into_iter()
        .filter_map(|path| Some(path.components().next()?.as_os_str().to_string_lossy()))
        .collect();
    let mut names: Vec<_> = names.into_iter().map(Cow::into_owned).collect();
    names.sort_by(|a, b| natural_order(a, b));
    names
}
