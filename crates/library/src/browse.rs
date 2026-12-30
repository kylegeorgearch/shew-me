//! Lists what is in a folder.

use std::cmp::Ordering;
use std::fs::{DirEntry, ReadDir};
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::leftovers::is_leftover;
use crate::naming::is_system_file;
use crate::{FileStamp, archive, colour_lists};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Folder {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Default)]
pub struct Contents {
    pub folders: Vec<Folder>,
    pub designs: Vec<FileStamp>,
    /// Zip files, which can be listed too.
    pub archives: Vec<Folder>,
    /// Everything else, such as instructions and photos. Colour lists are here too.
    pub others: Vec<FileStamp>,
    /// What's left of any copies and moves that were cut short.
    pub(crate) leftovers: Vec<PathBuf>,
}

/// Lists the folders and designs directly inside a folder, sorted by name.
/// Hidden items, and names that aren't valid text, are left out. The folder can
/// also be a zip file, or a folder inside one.
pub fn list(folder: &Path) -> io::Result<Contents> {
    if let Some((zip, inside)) = archive::split(folder) {
        return archive::list(zip, inside);
    }
    let mut contents = Contents::default();
    let mut lists = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        // One unreadable item shouldn't hide the rest of the folder.
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = entry.path();
        if is_leftover(&name) {
            contents.leftovers.push(path);
            continue;
        }
        // A hidden colour list still counts.
        let is_colour_list = colour_lists::is_colour_list(&path);
        let is_hidden = is_hidden(&name, &entry);
        if is_hidden && !is_colour_list {
            continue;
        }
        // Follows links, unlike `entry.metadata()`. Only links need it.
        let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
        let metadata = if is_link {
            std::fs::metadata(&path)
        } else {
            entry.metadata()
        };
        let Ok(metadata) = metadata else { continue };
        if is_colour_list && metadata.is_file() {
            let list = FileStamp::new(path, &metadata);
            if !is_hidden {
                contents.others.push(list.clone());
            }
            lists.push(list);
        } else if is_hidden {
            // A folder that only looks like a colour list.
        } else if metadata.is_dir() {
            contents.folders.push(Folder { name, path });
        } else if is_design(&path) {
            contents.designs.push(FileStamp::new(path, &metadata));
        } else if archive::is_archive(&path) {
            contents.archives.push(Folder { name, path });
        } else if metadata.is_file() && !is_system_file(entry.file_name().as_os_str()) {
            contents.others.push(FileStamp::new(path, &metadata));
        }
    }
    colour_lists::attach(&mut contents.designs, lists);
    sort(&mut contents);
    Ok(contents)
}

pub(crate) fn sort(contents: &mut Contents) {
    for folders in [&mut contents.folders, &mut contents.archives] {
        sort_folders(folders);
    }
    for files in [&mut contents.designs, &mut contents.others] {
        files.sort_by(|a, b| natural_order(&file_name(&a.path), &file_name(&b.path)));
    }
}

fn sort_folders(folders: &mut [Folder]) {
    folders.sort_by(|a, b| natural_order(&a.name, &b.name));
}

/// The same folders as `list` finds, without looking at any designs.
pub fn subfolders(folder: &Path) -> io::Result<Vec<Folder>> {
    if archive::is_in_archive(folder) {
        return Ok(list(folder)?.folders);
    }
    let mut folders: Vec<_> = visible_folders(std::fs::read_dir(folder)?).collect();
    sort_folders(&mut folders);
    Ok(folders)
}

/// Whether `list` would find any folders. Stops at the first one. A folder that
/// can't be read counts as having some, so that opening it says what's wrong.
pub fn has_subfolders(folder: &Path) -> bool {
    std::fs::read_dir(folder).map_or(true, |entries| visible_folders(entries).next().is_some())
}

fn visible_folders(entries: ReadDir) -> impl Iterator<Item = Folder> {
    entries.flatten().filter_map(|entry| {
        // Most items are designs, so rule those out before anything slower.
        let kind = entry.file_type().ok()?;
        if !(kind.is_dir() || (kind.is_symlink() && entry.path().is_dir())) {
            return None;
        }
        let name = entry.file_name().into_string().ok()?;
        (!is_hidden(&name, &entry)).then(|| Folder {
            path: entry.path(),
            name,
        })
    })
}

/// The folder and everything above it, from the top down.
pub fn trail(folder: &Path) -> Vec<Folder> {
    let mut trail: Vec<Folder> = folder
        .ancestors()
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| Folder {
            name: file_name(path),
            path: path.to_owned(),
        })
        .collect();
    trail.reverse();
    trail
}

/// The last part of a path, or the whole path for the top of a drive.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().trim_end_matches('\\').to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Whether a file's name says that it's a design.
pub fn is_design(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            shew_design::EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// Whether a file is a kind that only ever gets looked at. Opening some others,
/// such as programs and shortcuts, would run them.
pub fn is_safe_to_open(path: &Path) -> bool {
    const SAFE: [&str; 33] = [
        "avi", "bmp", "csv", "dgt", "doc", "docx", "gif", "heic", "jpeg", "jpg", "m4v", "mov",
        "mp3", "mp4", "mpg", "odt", "pdf", "png", "ppt", "pptx", "rtf", "svg", "tif", "tiff",
        "txt", "wav", "wcn", "webp", "wmv", "wps", "wri", "xls", "xlsx",
    ];
    let extension = path.extension().and_then(|extension| extension.to_str());
    is_design(path)
        || colour_lists::is_colour_list(path)
        || extension.is_some_and(|extension| {
            SAFE.iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

#[cfg(windows)]
fn is_hidden(name: &str, entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    name.starts_with('.')
        || entry
            .metadata()
            .is_ok_and(|metadata| metadata.file_attributes() & (HIDDEN | SYSTEM) != 0)
}

#[cfg(not(windows))]
fn is_hidden(name: &str, _entry: &DirEntry) -> bool {
    name.starts_with('.')
}

/// Orders names the way people expect, so "Rose 2" comes before "Rose 10".
pub(crate) fn natural_order(a: &str, b: &str) -> Ordering {
    let (mut left, mut right) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (Some(x), Some(y)) = (left.peek().copied(), right.peek().copied()) else {
            // The shorter name first. Then anything, as long as it's consistent.
            return left
                .peek()
                .is_some()
                .cmp(&right.peek().is_some())
                .then_with(|| a.cmp(b));
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            let (x, y) = (take_number(&mut left), take_number(&mut right));
            // Without leading zeros, a longer number is a bigger one.
            x.len().cmp(&y.len()).then_with(|| x.cmp(&y))
        } else {
            left.next();
            right.next();
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

fn take_number(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
    let mut digits = String::new();
    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
        digits.push(digit);
    }
    digits.trim_start_matches('0').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_names_like_a_person_would() {
        let mut names = [
            "rose 10", "Rose 2", "apple", "Rose", "rose 02b", "Zebra", "rose 1",
        ];
        names.sort_by(|a, b| natural_order(a, b));
        assert_eq!(
            names,
            [
                "apple", "Rose", "rose 1", "Rose 2", "rose 02b", "rose 10", "Zebra"
            ]
        );
    }

    #[test]
    fn lists_only_visible_folders_and_designs() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["b.pes", "A.PES", "notes.txt", ".hidden.pes", "no-extension"] {
            std::fs::write(folder.path().join(name), "x").unwrap();
        }
        for name in ["Flowers", "Animals", ".git"] {
            std::fs::create_dir(folder.path().join(name)).unwrap();
        }
        let contents = list(folder.path()).unwrap();

        let folders: Vec<_> = contents.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(folders, ["Animals", "Flowers"]);
        assert_eq!(subfolders(folder.path()).unwrap(), contents.folders);
        let designs: Vec<_> = contents
            .designs
            .iter()
            .map(|d| file_name(&d.path))
            .collect();
        assert_eq!(designs, ["A.PES", "b.pes"]);
        assert_eq!(contents.designs[0].size, 1);
    }

    #[test]
    fn lists_other_files_but_not_the_computers_own() {
        let folder = tempfile::tempdir().unwrap();
        for name in [
            "Rose 10.pdf",
            "rose 2.jpg",
            "Rose.dst",
            "Rose.rgb",
            "Thumbs.db",
            ".DS_Store",
            "Rose.zip",
            "README",
        ] {
            std::fs::write(folder.path().join(name), "x").unwrap();
        }
        let contents = list(folder.path()).unwrap();
        let names: Vec<_> = contents
            .others
            .iter()
            .map(|file| file_name(&file.path))
            .collect();
        assert_eq!(names, ["README", "rose 2.jpg", "Rose 10.pdf", "Rose.rgb"]);
        assert!(!contents.designs[0].colours.is_empty());
    }

    #[test]
    fn never_opens_anything_that_could_run() {
        for name in ["a.PDF", "a.jpg", "a.dst", "a.rgb"] {
            assert!(is_safe_to_open(Path::new(name)), "{name}");
        }
        for name in [
            "a.exe",
            "a.pdf.exe",
            "a.lnk",
            "a.bat",
            "a.html",
            "a.docm",
            "a.zip",
            "pdf",
            "",
        ] {
            assert!(!is_safe_to_open(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn finds_out_if_there_are_folders_inside() {
        let root = tempfile::tempdir().unwrap();
        assert!(!has_subfolders(root.path()));
        std::fs::write(root.path().join("a.pes"), "x").unwrap();
        std::fs::create_dir(root.path().join(".hidden")).unwrap();
        assert!(!has_subfolders(root.path()));
        std::fs::create_dir(root.path().join("Flowers")).unwrap();
        assert!(has_subfolders(root.path()));
        assert!(has_subfolders(Path::new("/no/such/folder")));
    }

    #[cfg(unix)]
    #[test]
    fn links_to_folders_count_as_folders() {
        use std::os::unix::fs::symlink;
        let (root, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        symlink("/no/such/folder", root.path().join("broken")).unwrap();
        assert!(!has_subfolders(root.path()));
        symlink(other.path(), root.path().join("link")).unwrap();
        assert!(has_subfolders(root.path()));
        assert_eq!(list(root.path()).unwrap().folders.len(), 1);
        assert_eq!(subfolders(root.path()).unwrap().len(), 1);
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        assert!(list(Path::new("/no/such/folder")).is_err());
        assert!(subfolders(Path::new("/no/such/folder")).is_err());
    }

    #[cfg(not(windows))]
    #[test]
    fn trail_starts_at_the_top() {
        let names: Vec<_> = trail(Path::new("/designs/animals"))
            .into_iter()
            .map(|folder| folder.name)
            .collect();
        assert_eq!(names, ["/", "designs", "animals"]);
    }

    #[cfg(windows)]
    #[test]
    fn trail_starts_at_the_drive() {
        let names: Vec<_> = trail(Path::new(r"E:\designs\animals"))
            .into_iter()
            .map(|folder| folder.name)
            .collect();
        assert_eq!(names, ["E:", "designs", "animals"]);
    }
}
