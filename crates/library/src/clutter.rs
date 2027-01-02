//! Finds files that aren't designs, and clears them out.
//!
//! What was found is kept here, not in the window, so only something that has
//! been listed can ever be removed. Each file is checked again just before.

mod kinds;
mod off_limits;

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;

pub use kinds::Group;
use kinds::{Designs, is_junk, kind_of};

use crate::library::lock;
use crate::recycling::recycle;
use crate::{Failure, Library, browse::natural_order, is_in_archive, is_unplugged};

const REPORT_EVERY: Duration = Duration::from_millis(150);

/// If this many in a row can't be removed, none of them can.
const GIVE_UP_AFTER: usize = 20;

const EMPTY_FOLDERS: &str = "empty folders";

#[derive(Debug, Default, Clone)]
pub(crate) struct Found {
    /// The folder that was looked through.
    root: PathBuf,
    /// Everything found, by kind.
    kinds: BTreeMap<String, Kind>,
}

#[derive(Debug, Clone)]
pub(crate) struct Kind {
    group: Group,
    items: Vec<Item>,
}

#[derive(Debug, Clone)]
struct Item {
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
}

/// One kind of file, such as every PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ClutterKind {
    /// A file extension, or one of a few special names.
    pub kind: String,
    pub group: Group,
    pub count: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ClutterFile {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ClutterProgress {
    pub folders: usize,
    pub files: usize,
    /// Folders that couldn't be opened.
    pub unopened: usize,
    /// Folders left alone because a program is installed there.
    pub programs: usize,
    /// The folder being looked through turned out to have nothing useful in it.
    /// It's never listed, as it's the one that's open.
    #[serde(rename = "isEmpty")]
    pub is_empty: bool,
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct CleanReport {
    pub count: usize,
    pub bytes: u64,
    pub failed: Vec<Failure>,
    pub cancelled: bool,
    /// What's still there.
    pub left: Vec<ClutterKind>,
}

struct Folder {
    path: PathBuf,
    parent: Option<usize>,
    is_empty: bool,
}

impl Library {
    /// Looks for anything that isn't a design, in a folder and all the folders
    /// inside it. Ends early if `report` returns false, or once anything with a
    /// later `visit` is opened, and then returns `None`.
    pub fn find_clutter(
        &self,
        root: &Path,
        visit: u64,
        mut report: impl FnMut(ClutterProgress) -> bool,
    ) -> io::Result<Option<Vec<ClutterKind>>> {
        if !self.start_visit(visit) {
            return Ok(None);
        }
        // Until this finishes, there is nothing that can be removed.
        *lock(&self.clutter) = Found::default();
        if is_in_archive(root) {
            return Err(io::Error::other(
                "This is a zip file. Unzip it first to clean up what's inside.",
            ));
        }
        // So that a missing folder is an error, not an empty result.
        fs::read_dir(root)?;
        if off_limits::is_off_limits(root) {
            return Err(io::Error::other(
                "This folder has parts of the computer in it, so it can't be cleaned up. \
                 Choose a folder that only has designs.",
            ));
        }

        let mut found = Found {
            root: root.to_owned(),
            ..Found::default()
        };
        let mut progress = ClutterProgress::default();
        let mut reported = Instant::now();
        let mut folders = vec![Folder {
            path: root.to_owned(),
            parent: None,
            is_empty: true,
        }];
        // More are added on the way, always after the folder they are in.
        let mut next = 0;
        while next < folders.len() {
            if !self.is_visiting(visit) {
                return Ok(None);
            }
            if reported.elapsed() >= REPORT_EVERY {
                if !report(progress) {
                    return Ok(None);
                }
                reported = Instant::now();
            }
            look_in(&mut folders, next, &mut found, &mut progress);
            next += 1;
        }
        if is_unplugged(root) {
            return Err(io::ErrorKind::NotFound.into());
        }
        add_empty(&mut folders, &mut found);
        progress.is_empty = folders[0].is_empty;
        for kind in found.kinds.values_mut() {
            kind.sort();
        }
        report(progress);
        let kinds = summarise(&found);
        *lock(&self.clutter) = found;
        Ok(Some(kinds))
    }

    /// The first files of one kind that were found.
    pub fn clutter_files(&self, kind: &str, limit: usize) -> Vec<ClutterFile> {
        let found = lock(&self.clutter);
        let items = found.kinds.get(kind).map(|kind| kind.items.as_slice());
        items
            .unwrap_or_default()
            .iter()
            .take(limit)
            .map(|item| ClutterFile {
                path: item.path.clone(),
                size: item.size,
            })
            .collect()
    }

    /// Moves everything of these kinds to the Recycle Bin, apart from `keep`.
    /// Leaves anything that has changed since it was found.
    pub fn clean_up(&self, kinds: &[String], keep: &HashSet<PathBuf>) -> CleanReport {
        self.clean_up_with(kinds, keep, recycle)
    }

    fn clean_up_with(
        &self,
        kinds: &[String],
        keep: &HashSet<PathBuf>,
        remove: impl Fn(&Path) -> Result<(), Failure>,
    ) -> CleanReport {
        let _job = self.start_job();
        let mut found = lock(&self.clutter).clone();
        let is_kept = |name: &str, item: &Item| {
            keep.contains(&item.path)
                // Taking the folder would take what's in it too.
                || (name == EMPTY_FOLDERS && keep.iter().any(|path| path.starts_with(&item.path)))
        };
        let total = found
            .kinds
            .iter()
            .filter(|(name, _)| kinds.contains(name))
            .map(|(name, kind)| {
                let items = kind.items.iter();
                items.filter(|item| !is_kept(name, item)).count()
            })
            .sum();
        self.task.expect(total);

        let mut report = CleanReport::default();
        let mut failed_in_a_row = 0;
        let mut emptier = HashSet::new();
        let mut gone = HashSet::new();
        for (name, kind) in found
            .kinds
            .iter_mut()
            .filter(|(name, _)| kinds.contains(name))
        {
            kind.items.retain(|item| {
                if is_kept(name, item) || failed_in_a_row >= GIVE_UP_AFTER {
                    return true;
                }
                if self.task.check().is_err() {
                    report.cancelled = true;
                    return true;
                }
                let removed = match item.check(name) {
                    Check::Gone => return false,
                    Check::Changed => Err(Failure {
                        path: item.path.clone(),
                        message: "it has changed since it was found".to_owned(),
                    }),
                    Check::Same => remove(&item.path),
                };
                self.task.finished_file();
                if let Err(failure) = removed {
                    failed_in_a_row += 1;
                    report.failed.push(failure);
                    return true;
                }
                failed_in_a_row = 0;
                report.count += 1;
                report.bytes += item.size;
                emptier.extend(item.path.parent().map(Path::to_owned));
                if name == EMPTY_FOLDERS {
                    gone.insert(item.path.clone());
                }
                false
            });
        }
        found.leave_out(&gone);
        found.add_emptied(emptier);
        report.left = summarise(&found);
        *lock(&self.clutter) = found;
        report
    }
}

enum Check {
    Same,
    Changed,
    Gone,
}

impl Item {
    fn new(path: PathBuf, metadata: &Metadata) -> Self {
        Self {
            path,
            size: metadata.len(),
            modified: metadata.modified().ok(),
        }
    }

    fn folder(path: PathBuf) -> Self {
        Self {
            path,
            size: 0,
            modified: None,
        }
    }

    fn check(&self, kind: &str) -> Check {
        let Ok(metadata) = fs::symlink_metadata(&self.path) else {
            return Check::Gone;
        };
        let is_same = if kind == EMPTY_FOLDERS {
            metadata.is_dir() && is_empty(&self.path)
        } else {
            metadata.is_file()
                && metadata.len() == self.size
                && metadata.modified().ok() == self.modified
                // A colour list's design may have come back.
                && Designs::beside(&self.path)
                    .and_then(|designs| kind_of(&self.path, &designs))
                    .is_some_and(|(now, _)| now == kind)
        };
        if is_same { Check::Same } else { Check::Changed }
    }
}

impl Kind {
    /// Forgets these folders, and everything inside them.
    fn leave_out(&mut self, folders: &HashSet<PathBuf>) {
        self.items.retain(|item| {
            let mut around = item.path.ancestors();
            !around.any(|folder| folders.contains(folder))
        });
    }

    fn sort(&mut self) {
        self.items
            .sort_by(|a, b| natural_order(&a.path.to_string_lossy(), &b.path.to_string_lossy()));
    }
}

impl Found {
    fn leave_out(&mut self, folders: &HashSet<PathBuf>) {
        if !folders.is_empty() {
            self.kinds
                .values_mut()
                .for_each(|kind| kind.leave_out(folders));
        }
    }

    /// Lists any of these folders that have nothing useful left in them, or the
    /// outermost folder around them that doesn't.
    fn add_emptied(&mut self, folders: HashSet<PathBuf>) {
        let mut emptied = HashSet::new();
        for folder in folders {
            let around = folder
                .ancestors()
                .take_while(|folder| *folder != self.root && folder.starts_with(&self.root));
            if let Some(outermost) = around.take_while(|folder| is_empty(folder)).last() {
                emptied.insert(outermost.to_owned());
            }
        }
        if emptied.is_empty() {
            return;
        }
        let kind = self.empty_folders();
        // Those inside one of the new ones go with it.
        kind.leave_out(&emptied);
        kind.items.extend(emptied.into_iter().map(Item::folder));
        kind.sort();
    }

    fn empty_folders(&mut self) -> &mut Kind {
        let kind = self.kinds.entry(EMPTY_FOLDERS.to_owned());
        kind.or_insert_with(|| Kind {
            group: Group::Safe,
            items: Vec::new(),
        })
    }
}

fn look_in(
    folders: &mut Vec<Folder>,
    index: usize,
    found: &mut Found,
    progress: &mut ClutterProgress,
) {
    let entries = fs::read_dir(&folders[index].path)
        .and_then(|entries| entries.collect::<io::Result<Vec<_>>>());
    let Ok(entries) = entries else {
        folders[index].is_empty = false;
        progress.unopened += 1;
        return;
    };
    if !entries.is_empty() {
        let has_library = |path: PathBuf| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("dll"))
        };
        if entries.iter().any(|entry| has_library(entry.path())) {
            folders[index].is_empty = false;
            progress.programs += 1;
            return;
        }
    }
    progress.folders += 1;
    let designs = Designs::among(entries.iter().map(fs::DirEntry::path));
    for entry in entries {
        let path = entry.path();
        // Doesn't follow links, which could lead anywhere.
        let Ok(metadata) = entry.metadata() else {
            folders[index].is_empty = false;
            continue;
        };
        if metadata.is_dir() && !is_private(&path) {
            folders.push(Folder {
                path,
                parent: Some(index),
                is_empty: true,
            });
            continue;
        }
        if !metadata.is_file() {
            folders[index].is_empty = false;
            continue;
        }
        if !is_junk(&path) {
            folders[index].is_empty = false;
        }
        progress.files += 1;
        if let Some((name, group)) = kind_of(&path, &designs) {
            let kind = found.kinds.entry(name).or_insert_with(|| Kind {
                group,
                items: Vec::new(),
            });
            kind.items.push(Item::new(path, &metadata));
        }
    }
}

/// Folders that a computer keeps for itself on a drive, such as its bin.
fn is_private(folder: &Path) -> bool {
    folder.file_name().is_none_or(|name| {
        let name = name.to_string_lossy();
        name.starts_with(['.', '$']) || name.eq_ignore_ascii_case("System Volume Information")
    })
}

/// Lists folders with nothing in them but other empty folders, and files that a
/// computer made for itself. Only the outermost, as the rest go with it.
fn add_empty(folders: &mut [Folder], found: &mut Found) {
    for index in (0..folders.len()).rev() {
        if !folders[index].is_empty
            && let Some(parent) = folders[index].parent
        {
            folders[parent].is_empty = false;
        }
    }
    let items: Vec<Item> = folders
        .iter()
        .filter(|folder| {
            // The folder that was looked in always stays.
            let Some(parent) = folder.parent else {
                return false;
            };
            let is_outermost = !folders[parent].is_empty || folders[parent].parent.is_none();
            folder.is_empty && is_outermost
        })
        .map(|folder| Item::folder(folder.path.clone()))
        .collect();
    if !items.is_empty() {
        found.empty_folders().items = items;
    }
}

/// Whether `add_empty` would count this folder as empty, as it is now.
fn is_empty(folder: &Path) -> bool {
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder) else {
            return false;
        };
        for entry in entries {
            match entry.and_then(|entry| Ok((entry.file_type()?, entry.path()))) {
                Ok((kind, path)) if kind.is_dir() && !is_private(&path) => folders.push(path),
                Ok((kind, path)) if kind.is_file() && is_junk(&path) => {}
                _ => return false,
            }
        }
    }
    true
}

/// The most space first, within each group.
fn summarise(found: &Found) -> Vec<ClutterKind> {
    let mut kinds: Vec<_> = found
        .kinds
        .iter()
        .filter(|(_, kind)| !kind.items.is_empty())
        .map(|(name, kind)| ClutterKind {
            kind: name.clone(),
            group: kind.group,
            count: kind.items.len(),
            bytes: kind.items.iter().map(|item| item.size).sum(),
        })
        .collect();
    kinds.sort_by_key(|kind| (kind.group, std::cmp::Reverse((kind.bytes, kind.count))));
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cache;

    fn example(files: &[(&str, &[u8])], folders: &[&str]) -> tempfile::TempDir {
        let root = off_limits::allowed_tempdir();
        for folder in folders {
            fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        for (name, data) in files {
            let path = root.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        root
    }

    fn library() -> Library {
        Library::new(Cache::in_memory())
    }

    fn find(library: &Library, root: &Path) -> Vec<ClutterKind> {
        library.find_clutter(root, 1, |_| true).unwrap().unwrap()
    }

    fn names(kinds: &[ClutterKind]) -> Vec<(&str, usize)> {
        kinds.iter().map(|k| (k.kind.as_str(), k.count)).collect()
    }

    /// Stands in for the real bin, so tests don't fill it up.
    fn remove(path: &Path) -> Result<(), Failure> {
        if path.is_dir() {
            fs::remove_dir_all(path).unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
        Ok(())
    }

    #[test]
    fn never_offers_anything_to_do_with_sewing() {
        let root = example(
            &[
                ("Rose.pes", b"x"),
                ("Rose.EMB", b"x"),
                ("Rose.zip", b"x"),
                ("fern.dst", b"x"),
                ("Fern.RGB", b"x"),
                // Usually pictures, but not these.
                ("Rose.pes.wcn", b"x"),
                ("Rose.dgt", b"BM, but not a picture"),
                ("empty.wcn", b""),
                ("shape.art", b"x"),
                ("SHAPE.col", b"x"),
                // Named badly, but still a design and an archive.
                ("Rose no.7", b"#PES0020"),
                ("Tulip no.8", b"LA:Tulip           \rST:      5\r"),
                ("more.old", b"PK\x03\x04"),
                // Looks like a Mac's note, but isn't.
                ("._Rose.pes", b"#PES0020"),
                (".Rose.pes.shewme-part", b"x"),
                (".Trashes/old.pdf", b"x"),
                ("$RECYCLE.BIN/old.pdf", b"x"),
                ("Viewer/viewer.exe", b"x"),
                ("Viewer/viewer.DLL", b"x"),
                ("Viewer/help/help.htm", b"x"),
            ],
            &[],
        );
        assert_eq!(names(&find(&library(), root.path())), []);
    }

    #[test]
    fn groups_what_it_finds() {
        let root = example(
            &[
                ("a/Thumbs.db", b"12345"),
                ("a/.DS_Store", b"1"),
                ("a/._Rose.pes", b"\x00\x05\x16\x07"),
                ("Chart.PDF", b"123"),
                ("b/chart.pdf", b"1"),
                ("photo.jpg", b"1234567"),
                ("lost.rgb", b"1"),
                ("setup.exe", b"1"),
                ("other.db", b"1"),
                ("README", b"1"),
            ],
            &["empty/inside", "empty/other", "b/empty"],
        );
        let library = library();
        let kinds = find(&library, root.path());
        assert_eq!(
            names(&kinds),
            [
                ("thumbs.db", 1),
                ("mac notes", 1),
                ("ds_store", 1),
                ("empty folders", 3),
                ("jpg", 1),
                ("pdf", 2),
                ("colour list", 1),
                ("exe", 1),
                ("", 1),
                ("db", 1),
            ]
        );
        assert_eq!(kinds[5].bytes, 4);
        assert_eq!(kinds[7].group, Group::Program);
        assert_eq!(kinds[8].group, Group::Unknown);
        let folders = library.clutter_files(EMPTY_FOLDERS, 10);
        // The first only has hidden files in it.
        let expected = ["a", "b/empty", "empty"].map(|name| root.path().join(name));
        assert!(folders.iter().map(|folder| &folder.path).eq(&expected));
        assert_eq!(library.clutter_files("pdf", 1).len(), 1);
    }

    #[test]
    fn finds_pictures_with_the_endings_of_sewing_files() {
        let root = example(
            &[
                ("Rose.pes.WCN", b"\x89PNG\r\n\x1A\n\0\0\0\x0DIHDR"),
                ("Rose.dgt", b"BM\x8E\x24\0\0\0\0\0\0\x36\x04\0\0"),
                ("Rose.rgb", b"x"),
                ("fern.wcn", b"x"),
            ],
            &[],
        );
        let kinds = find(&library(), root.path());
        // The colour list may belong to something, so it isn't offered.
        assert_eq!(names(&kinds), [("wcn", 1), ("dgt", 1)]);
        assert!(kinds.iter().all(|kind| kind.group == Group::MaybeWanted));
    }

    #[test]
    fn removes_only_what_was_chosen_and_has_not_changed() {
        let root = example(
            &[
                ("1.pdf", b"1"),
                ("2.pdf", b"2"),
                ("3.pdf", b"3"),
                ("4.pdf", b"4"),
                ("a.txt", b"a"),
                ("lost.rgb", b"1"),
            ],
            &["empty", "filled"],
        );
        let path = |name: &str| root.path().join(name);
        let library = library();
        find(&library, root.path());
        fs::write(path("2.pdf"), "changed since").unwrap();
        fs::remove_file(path("3.pdf")).unwrap();
        fs::write(path("filled/new.pes"), "x").unwrap();
        fs::write(path("lost.dst"), "x").unwrap();

        let kinds = ["pdf", EMPTY_FOLDERS, "colour list", "pes"].map(str::to_owned);
        let keep = HashSet::from([path("4.pdf")]);
        let report = library.clean_up_with(&kinds, &keep, remove);
        assert_eq!((report.count, report.bytes), (2, 1));
        assert_eq!(report.failed.len(), 3);
        for (name, is_left) in [
            ("1.pdf", false),
            ("2.pdf", true),
            ("4.pdf", true),
            ("a.txt", true),
            ("lost.rgb", true),
            ("empty", false),
            ("filled/new.pes", true),
        ] {
            assert_eq!(path(name).exists(), is_left, "{name}");
        }
        let left = names(&report.left);
        assert!(left.contains(&("pdf", 2)) && left.contains(&("txt", 1)));
    }

    #[test]
    fn folders_with_only_hidden_system_files_are_empty() {
        let wide =
            |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        let special = wide("[.ShellClassInfo]\r\nLocalizedResourceName=@shell32.dll,-1");
        let root = example(
            &[
                ("junk/inside/Thumbs.db", b"1"),
                ("junk/desktop.ini", b"[ViewState]"),
                ("mac/.DS_Store", b"1"),
                ("mac/._Rose.pes", b"\x00\x05\x16\x07"),
                // Not what its name says.
                ("design/._Rose.pes", b"#PES0020"),
                ("hidden/.git/config", b"x"),
                ("My Pictures/desktop.ini", &special),
                ("notes/settings.ini", b"x"),
            ],
            &["hidden too/.git"],
        );
        let library = library();
        find(&library, root.path());
        let paths = |library: &Library| -> Vec<_> {
            let folders = library.clutter_files(EMPTY_FOLDERS, 10).into_iter();
            folders.map(|folder| folder.path).collect()
        };
        let path = |name: &str| root.path().join(name);
        assert_eq!(paths(&library), [path("junk"), path("mac")]);

        // One file in it is wanted, and the other folder isn't empty any more.
        fs::write(path("mac/new.pes"), "x").unwrap();
        let keep = HashSet::from([path("junk/inside/Thumbs.db")]);
        let report = library.clean_up_with(&[EMPTY_FOLDERS.to_owned()], &keep, remove);
        assert_eq!((report.count, report.failed.len()), (0, 1));
        assert!(path("junk/inside/Thumbs.db").exists() && path("mac/new.pes").exists());

        let report = library.clean_up_with(&[EMPTY_FOLDERS.to_owned()], &HashSet::new(), remove);
        assert_eq!(report.count, 1);
        assert!(!path("junk").exists() && path("My Pictures/desktop.ini").exists());
        // What was inside has gone too.
        assert!(!names(&report.left).contains(&("thumbs.db", 1)));
    }

    #[test]
    fn lists_folders_that_it_empties() {
        let root = example(
            &[
                ("a/b/1.pdf", b"1"),
                ("a/c/2.pdf", b"1"),
                ("d/3.pdf", b"1"),
                ("d/Rose.pes", b"x"),
                ("4.pdf", b"1"),
            ],
            &["a/empty", "other"],
        );
        let library = library();
        find(&library, root.path());
        let report = library.clean_up_with(&["pdf".to_owned()], &HashSet::new(), remove);
        assert_eq!(names(&report.left), [(EMPTY_FOLDERS, 2)]);
        let folders = library.clutter_files(EMPTY_FOLDERS, 10);
        assert_eq!(folders[0].path, root.path().join("a"));
        assert_eq!(folders[1].path, root.path().join("other"));
        // Nothing is removed without being chosen.
        assert!(root.path().join("a/b").exists());
    }

    #[test]
    fn says_if_the_folder_itself_is_empty() {
        let is_empty = |root: &Path| {
            let mut is_empty = false;
            let report = |progress: ClutterProgress| {
                is_empty = progress.is_empty;
                true
            };
            library().find_clutter(root, 1, report).unwrap();
            is_empty
        };
        let root = example(&[("Thumbs.db", b"1")], &["empty"]);
        assert!(is_empty(root.path()));
        fs::write(root.path().join("empty/Rose.pes"), "x").unwrap();
        assert!(!is_empty(root.path()));
    }

    #[test]
    fn gives_up_when_nothing_can_be_removed() {
        let files: Vec<_> = (0..50).map(|index| format!("{index}.pdf")).collect();
        let files: Vec<(&str, &[u8])> = files.iter().map(|f| (f.as_str(), &b"x"[..])).collect();
        let root = example(&files, &[]);
        let library = library();
        find(&library, root.path());
        let report = library.clean_up_with(&["pdf".to_owned()], &HashSet::new(), |path| {
            Err(Failure {
                path: path.to_owned(),
                message: "there is no bin".to_owned(),
            })
        });
        assert_eq!((report.count, report.failed.len()), (0, GIVE_UP_AFTER));
        assert_eq!(report.left[0].count, 50);
    }

    #[test]
    fn forgets_what_it_found_when_it_looks_somewhere_else() {
        let root = example(&[("1.pdf", b"1")], &[]);
        let library = library();
        find(&library, root.path());
        assert!(library.find_clutter(Path::new("/"), 2, |_| true).is_err());
        assert!(library.clutter_files("pdf", 10).is_empty());
        let report = library.clean_up_with(&["pdf".to_owned()], &HashSet::new(), remove);
        assert_eq!(report.count, 0);
        assert!(root.path().join("1.pdf").exists());
    }
}
