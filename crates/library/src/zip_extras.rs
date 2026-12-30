//! Tidies away designs that there are several of, into zip files.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, PrimitiveDateTime};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::archive::{Archive, is_in_archive};
use crate::convert::save_and_check;
use crate::examine::{MAX_FILE_SIZE, read_file};
use crate::failure::explain;
use crate::moving::places::{Transfer, claim, fill};
use crate::recycling::{move_to_bin, recycle_design, recycle_with};
use crate::{Failure, Library, Move, OnClash, colour_lists, leftovers, modified, naming};

/// Where the zip files go, inside the folder that was looked through.
const FOLDER: &str = "duplicates";

/// Fewer letters and numbers than this say nothing about a design.
const SHORTEST_NAME: usize = 3;

/// Matching designs, and which of them to zip.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct SetToZip {
    /// Those that stay where they are. Can be empty.
    pub kept: Vec<PathBuf>,
    pub designs: Vec<PathBuf>,
}

/// A file that is now in a zip file instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ZippedFile {
    pub from: PathBuf,
    /// Its path in the zip file.
    pub inside: PathBuf,
    /// Milliseconds since 1970.
    pub modified: i64,
}

/// Matching designs that are now in a zip file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ZippedSet {
    pub zip: PathBuf,
    pub designs: Vec<ZippedFile>,
    /// Colour lists that went with them.
    pub lists: Vec<ZippedFile>,
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ZipReport {
    pub zipped: Vec<ZippedSet>,
    /// The folder for the zip files, if it wasn't there before.
    pub new_folder: Option<PathBuf>,
    pub failed: Vec<Failure>,
    /// The user stopped it. The rest of the sets haven't been touched.
    pub cancelled: bool,
}

#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ZipsUndone {
    /// Designs that are back where they were.
    pub put_back: Vec<PathBuf>,
    pub failed: Vec<Failure>,
    pub cancelled: bool,
    /// What can still be undone.
    pub left: Vec<ZippedSet>,
}

impl Library {
    /// Puts designs from each set into a zip file, in a folder called
    /// "duplicates" inside `root`. Once a zip file has been checked, the
    /// originals in it go to the Recycle Bin, along with their colour lists.
    pub fn zip_extras(&self, root: &Path, sets: &[SetToZip]) -> io::Result<ZipReport> {
        self.zip_extras_with(root, sets, move_to_bin)
    }

    fn zip_extras_with(
        &self,
        root: &Path,
        sets: &[SetToZip],
        move_to_bin: impl Fn(&Path) -> Result<(), String>,
    ) -> io::Result<ZipReport> {
        if is_in_archive(root) {
            return Err(io::Error::other("nothing inside a zip file can be changed"));
        }
        let _job = self.start_job();
        let folder = root.join(FOLDER);
        let mut report = ZipReport::default();
        match fs::create_dir(&folder) {
            Ok(()) => report.new_folder = Some(folder.clone()),
            Err(_) if folder.is_dir() => {}
            Err(error) => return Err(error),
        }
        self.task
            .expect(sets.iter().map(|set| set.designs.len()).sum());
        let mut names = Names {
            folder: &folder,
            unnamed: 0,
        };
        for set in sets {
            if set.designs.is_empty() {
                continue;
            }
            if self.task.check().is_err() {
                report.cancelled = true;
                break;
            }
            match zip_set(root, set, &mut names) {
                Ok((zip, found)) => {
                    let zipped = remove_originals(zip, found, &mut report.failed, &move_to_bin);
                    report.zipped.extend(zipped);
                }
                Err(error) => report.failed.extend(set.designs.iter().map(|path| Failure {
                    path: path.clone(),
                    message: explain(&error),
                })),
            }
            for _ in &set.designs {
                self.task.finished_file();
            }
        }
        // This only ever removes an empty folder.
        if let Some(folder) = &report.new_folder
            && fs::remove_dir(folder).is_ok()
        {
            report.new_folder = None;
        }
        Ok(report)
    }

    /// Unpacks everything to where it was, then moves the zip files to the
    /// Recycle Bin. A zip file stays if anything in it couldn't be put back.
    pub fn undo_zip_extras(&self, zipped: Vec<ZippedSet>, new_folder: Option<&Path>) -> ZipsUndone {
        self.undo_zip_extras_with(zipped, new_folder, move_to_bin)
    }

    fn undo_zip_extras_with(
        &self,
        zipped: Vec<ZippedSet>,
        new_folder: Option<&Path>,
        move_to_bin: impl Fn(&Path) -> Result<(), String>,
    ) -> ZipsUndone {
        let _job = self.start_job();
        self.task
            .expect(zipped.iter().map(|set| set.designs.len()).sum());
        let mut report = ZipsUndone::default();
        for set in zipped {
            report.cancelled = report.cancelled || self.task.check().is_err();
            if report.cancelled {
                report.left.push(set);
                continue;
            }
            let failures = report.failed.len();
            for file in set.designs.iter().chain(&set.lists) {
                if let Err(error) = put_back(&set.zip, file) {
                    report.failed.push(Failure {
                        path: file.from.clone(),
                        message: explain(&error),
                    });
                }
            }
            let is_back = report.failed.len() == failures;
            for design in &set.designs {
                self.task.finished_file();
                let has_failed = |failure: &Failure| failure.path == design.from;
                if !report.failed[failures..].iter().any(has_failed) {
                    report.put_back.push(design.from.clone());
                }
            }
            if is_back {
                report
                    .failed
                    .extend(recycle_with(&set.zip, &move_to_bin).err());
            } else if set.zip.exists() || !set.zip.parent().is_some_and(Path::is_dir) {
                // It can be tried again, unless the zip file itself has gone.
                report.left.push(set);
            }
        }
        if let Some(folder) = new_folder {
            // This only ever removes an empty folder.
            let _ = fs::remove_dir(folder);
        }
        report
    }
}

/// A design to put in a zip file.
struct Extra {
    design: ZippedFile,
    lists: Vec<ZippedFile>,
}

impl Extra {
    fn new(root: &Path, design: &Path) -> io::Result<Self> {
        let file = |path: &Path| {
            let inside = path
                .strip_prefix(root)
                .map_err(|_| io::Error::other("it isn't in the folder that was looked through"))?;
            Ok(ZippedFile {
                from: path.to_owned(),
                inside: inside.to_owned(),
                modified: modified(&fs::metadata(path)?),
            })
        };
        Ok(Self {
            design: file(design)?,
            lists: colour_lists::files_beside(design)
                .iter()
                .map(|list| file(list))
                .collect::<io::Result<_>>()?,
        })
    }
}

/// Makes a zip file of the designs in a set, and checks it. Nothing happens
/// to the originals.
fn zip_set(root: &Path, set: &SetToZip, names: &mut Names) -> io::Result<(PathBuf, Vec<Extra>)> {
    // Two paths can lead to the same file, so a kept one could be a design that
    // is about to go.
    let designs: HashSet<PathBuf> = set.designs.iter().filter_map(|path| real(path)).collect();
    let is_kept = |path: &PathBuf| real(path).is_some_and(|path| !designs.contains(&path));
    if !set.kept.is_empty() && !set.kept.iter().any(is_kept) {
        return Err(io::Error::other(
            "the copy that would be kept has gone. Look for duplicates again",
        ));
    }
    let found = set
        .designs
        .iter()
        .map(|extra| Extra::new(root, extra))
        .collect::<io::Result<Vec<_>>>()?;
    // Two designs can use the same colour list.
    let mut seen = HashSet::new();
    let files: Vec<&ZippedFile> = found
        .iter()
        .flat_map(|extra| std::iter::once(&extra.design).chain(&extra.lists))
        .filter(|file| seen.insert(&file.inside))
        .collect();
    let stems: Vec<_> = (set.kept.iter().chain(&set.designs))
        .map(|path| path.file_stem().unwrap_or_default().to_string_lossy())
        .collect();
    let zip = names.make(shared_part(&stems), |to| {
        leftovers::write_whole(to, |part| {
            write_zip(part, &files)?;
            check_zip(part, &files)
        })
    })?;
    Ok((zip, found))
}

/// Where a file really is, if it's there.
fn real(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().filter(|path| path.is_file())
}

fn write_zip(to: &Path, files: &[&ZippedFile]) -> io::Result<()> {
    let mut zip = ZipWriter::new(File::create(to)?);
    for file in files {
        let name = file
            .inside
            .iter()
            .map(|part| part.to_str())
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| io::Error::other("its name can't be used in a zip file"))?
            .join("/");
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(date(file.modified));
        zip.start_file(name, options)?;
        zip.write_all(&read(&file.from)?)?;
    }
    let mut file = zip.finish()?;
    file.flush()?;
    // Make sure it's really on the drive before the originals go.
    file.sync_all()
}

/// Compares everything in a zip file with the originals.
fn check_zip(zip: &Path, files: &[&ZippedFile]) -> io::Result<()> {
    let mut archive = Archive::open(zip)?;
    for file in files {
        let entry = archive
            .entries
            .iter()
            .find(|entry| entry.path == file.inside)
            .cloned();
        let mut data = Vec::new();
        if let Some(entry) = &entry {
            archive.unpack(entry, &mut data)?;
        }
        if entry.is_none() || data != read(&file.from)? {
            return Err(io::Error::other("the zip file didn't match the original"));
        }
    }
    Ok(())
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    read_file(path, MAX_FILE_SIZE)?.ok_or_else(|| io::Error::other("it's too big"))
}

/// Zip files can't hold dates before 1980, and don't say which time zone.
fn date(modified: i64) -> DateTime {
    let time = OffsetDateTime::from(time_of(modified));
    PrimitiveDateTime::new(time.date(), time.time())
        .try_into()
        .unwrap_or_default()
}

/// Moves originals to the Recycle Bin, now that they are in a zip file. If none
/// of them can go, the zip file is removed again.
fn remove_originals(
    zip: PathBuf,
    found: Vec<Extra>,
    failed: &mut Vec<Failure>,
    move_to_bin: impl Fn(&Path) -> Result<(), String>,
) -> Option<ZippedSet> {
    let mut set = ZippedSet {
        zip,
        designs: Vec::new(),
        lists: Vec::new(),
    };
    for Extra { design, lists } in found {
        let is_shared = colour_lists::is_shared(&design.from);
        let paths: Vec<PathBuf> = lists.iter().map(|list| list.from.clone()).collect();
        match recycle_design(&design.from, &paths, &move_to_bin) {
            Ok(stayed) => {
                set.designs.push(design);
                if !is_shared {
                    let went = |list: &ZippedFile| stayed.iter().all(|item| item.path != list.from);
                    set.lists.extend(lists.into_iter().filter(went));
                }
                failed.extend(stayed);
            }
            Err(failure) => failed.push(failure),
        }
    }
    if set.designs.is_empty() {
        // It only has copies of files that are all still there.
        let _ = fs::remove_file(&set.zip);
        return None;
    }
    Some(set)
}

/// A damaged drive can give a file any date, so this leaves out the far future.
fn time_of(modified: i64) -> SystemTime {
    const YEAR_2096: u64 = 4_000_000_000_000;
    let modified = modified.try_into().unwrap_or(0);
    UNIX_EPOCH + Duration::from_millis(YEAR_2096.min(modified))
}

fn put_back(zip: &Path, file: &ZippedFile) -> io::Result<()> {
    let data = crate::archive::read(zip, &file.inside, MAX_FILE_SIZE)?
        .ok_or_else(|| io::Error::other("it's too big"))?;
    // Such as when trying again.
    if file.from.is_file() && read(&file.from)? == data {
        return Ok(());
    }
    if let Some(folder) = file.from.parent() {
        fs::create_dir_all(folder)?;
    }
    let item = Move::alone(zip, &file.from);
    let Some(places) = claim(&item, OnClash::Refuse)? else {
        return Err(io::ErrorKind::AlreadyExists.into());
    };
    fill(&item, places, Transfer::Copy, |_, to| {
        leftovers::write_whole(to, |part| {
            save_and_check(&data, part)?;
            let part = File::options().write(true).open(part)?;
            part.set_modified(time_of(file.modified))
        })
    })?;
    Ok(())
}

/// Gives each zip file a name that isn't taken.
struct Names<'a> {
    folder: &'a Path,
    /// How many have had to be called "Design".
    unnamed: u32,
}

impl Names<'_> {
    /// Has `write` make a zip file. Returns where it is.
    fn make(
        &mut self,
        name: Option<String>,
        write: impl Fn(&Path) -> io::Result<()>,
    ) -> io::Result<PathBuf> {
        let zip = |name: &str| Move::alone("", self.folder.join(format!("{name}.zip")));
        let (item, places) = match name {
            Some(name) => {
                let item = zip(&name);
                let places = claim(&item, OnClash::KeepBoth)?;
                (item, places)
            }
            None => loop {
                self.unnamed += 1;
                let item = zip(&format!("Design {}", self.unnamed));
                match claim(&item, OnClash::Refuse) {
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    places => break (item, places?),
                }
            },
        };
        let places = places.ok_or(io::ErrorKind::AlreadyExists)?;
        Ok(fill(&item, places, Transfer::Copy, |_, to| write(to))?.to)
    }
}

/// The longest part that all the names have, ignoring capitals and tidied up.
/// `None` if there's too little of it to be a useful name.
fn shared_part(names: &[impl AsRef<str>]) -> Option<String> {
    let first: Vec<char> = names.first()?.as_ref().chars().collect();
    let wanted: Vec<char> = first.iter().copied().map(lowercase).collect();
    let others: HashSet<Vec<char>> = names[1..]
        .iter()
        .map(|name| name.as_ref().chars().map(lowercase).collect())
        .filter(|name| *name != wanted)
        .collect();
    let find = |length: usize| {
        (0..=wanted.len() - length).find(|&start| {
            let part = &wanted[start..start + length];
            others
                .iter()
                .all(|name| name.windows(length).any(|other| other == part))
        })
    };
    // If they share a part of one length, they share one of every shorter length.
    let (mut length, mut too_long) = (0, wanted.len() + 1);
    while too_long - length > 1 {
        let middle = usize::midpoint(length, too_long);
        if find(middle).is_some() {
            length = middle;
        } else {
            too_long = middle;
        }
    }
    if length == 0 {
        return None;
    }
    let start = find(length)?;
    let part: String = first[start..start + length].iter().collect();
    let part = tidy(&part);
    let useful = part.chars().filter(|c| c.is_alphanumeric()).count();
    // A short name is still the best one if they all have it.
    let is_enough = useful >= SHORTEST_NAME || (others.is_empty() && useful > 0);
    (is_enough && naming::check(part).is_ok()).then(|| part.to_owned())
}

/// Takes off anything left hanging where the names stopped being the same, so
/// "Rose (" from "Rose (1)" and "Rose (2)" becomes "Rose".
fn tidy(part: &str) -> &str {
    let part = part.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '(');
    let part = part.trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')');
    match part.rfind('(') {
        Some(open) if !part[open..].contains(')') => tidy(&part[..open]),
        _ => part,
    }
}

/// Always one letter, so that places in a name stay the same.
fn lowercase(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cache;

    struct Example(tempfile::TempDir);

    impl Example {
        /// Each file has its own name in it, unless it's given something else.
        fn new(files: &[&str]) -> Self {
            let example = Self(tempfile::tempdir().unwrap());
            for name in files {
                example.write(name, name);
            }
            example
        }

        fn write(&self, name: &str, data: &str) {
            let path = self.path(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }

        fn path(&self, name: &str) -> PathBuf {
            name.split('/')
                .fold(self.0.path().to_owned(), |path, part| path.join(part))
        }

        /// Every file, with what's in it.
        fn files(&self) -> Vec<(String, String)> {
            let mut files = Vec::new();
            let mut folders = vec![self.0.path().to_owned()];
            while let Some(folder) = folders.pop() {
                for entry in fs::read_dir(folder).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        folders.push(path);
                        continue;
                    }
                    let name = path.strip_prefix(self.0.path()).unwrap();
                    let name = name.to_str().unwrap().replace('\\', "/");
                    let data = fs::read(&path).unwrap();
                    files.push((name, String::from_utf8_lossy(&data).into_owned()));
                }
            }
            files.sort();
            files
        }

        fn names(&self) -> Vec<String> {
            self.files().into_iter().map(|(name, _)| name).collect()
        }

        /// Keeps the first of each set.
        fn zip(&self, sets: &[&[&str]], bin: impl Fn(&Path) -> Result<(), String>) -> ZipReport {
            let sets: Vec<SetToZip> = sets.iter().map(|set| self.set(set, 1)).collect();
            library()
                .zip_extras_with(self.0.path(), &sets, bin)
                .unwrap()
        }

        fn set(&self, names: &[&str], kept: usize) -> SetToZip {
            let mut kept_paths: Vec<_> = names.iter().map(|name| self.path(name)).collect();
            let designs = kept_paths.split_off(kept);
            SetToZip {
                kept: kept_paths,
                designs,
            }
        }

        fn undo(&self, report: ZipReport) -> ZipsUndone {
            library().undo_zip_extras_with(report.zipped, report.new_folder.as_deref(), remove)
        }

        fn inside(&self, zip: &str) -> Vec<String> {
            let archive = Archive::open(&self.path(zip)).unwrap();
            let paths = archive.entries.iter().map(|entry| entry.path.to_str());
            paths.map(|path| path.unwrap().replace('\\', "/")).collect()
        }
    }

    fn library() -> Library {
        Library::new(Cache::in_memory())
    }

    /// Stands in for the real bin, so tests don't fill it up.
    fn remove(path: &Path) -> Result<(), String> {
        fs::remove_file(path).map_err(|error| error.to_string())
    }

    #[test]
    fn names_come_from_what_is_shared() {
        for (names, expected) in [
            (&["Rose", "Rose"][..], Some("Rose")),
            (&["Red rose big", "my red rose"], Some("Red rose")),
            (&["Rose (1)", "Rose (2)"], Some("Rose")),
            (&["Rose (21)", "Rose (22)"], Some("Rose")),
            (&["Rose (2)", "Copy of rose (2)"], Some("Rose (2)")),
            (&["flower_01", "flower_02", "02-flower"], Some("flower")),
            (&["1", "1"], Some("1")),
            (&["ab1", "ab2"], None),
            (&["Rose", "Tulip"], None),
            (&["a - - b", "c - - d"], None),
            (&["--", "--"], None),
            (&["CON", "con"], None),
            (&["Été bleu", "l'été"], Some("Été")),
            (&["", "Rose"], None),
        ] {
            assert_eq!(shared_part(names).as_deref(), expected, "{names:?}");
        }
        assert_eq!(shared_part(&[] as &[&str]), None);
    }

    #[test]
    fn zips_all_but_the_first_and_undoes_it() {
        let example = Example::new(&["Rose.pes", "B/Rose.pes", "C/Red Rose.pes", "Other.pes"]);
        let old = UNIX_EPOCH + Duration::from_secs(1_000_000_001);
        let file = File::options().write(true).open(example.path("B/Rose.pes"));
        file.unwrap().set_modified(old).unwrap();
        let before = example.files();

        let report = example.zip(&[&["Rose.pes", "B/Rose.pes", "C/Red Rose.pes"]], remove);
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(
            example.names(),
            ["Other.pes", "Rose.pes", "duplicates/Rose.zip"]
        );
        assert_eq!(
            example.inside("duplicates/Rose.zip"),
            ["B/Rose.pes", "C/Red Rose.pes"]
        );

        // Its folder may have been tidied away since.
        fs::remove_dir(example.path("C")).unwrap();
        let undone = example.undo(report);
        assert!(undone.failed.is_empty(), "{:?}", undone.failed);
        assert!(undone.left.is_empty());
        assert_eq!(undone.put_back.len(), 2);
        assert_eq!(example.files(), before);
        let metadata = fs::metadata(example.path("B/Rose.pes")).unwrap();
        assert_eq!(metadata.modified().unwrap(), old);
        assert!(!example.path("duplicates").exists());
    }

    #[test]
    fn never_uses_a_name_twice() {
        let example = Example::new(&[
            "duplicates/rose.zip",
            "duplicates/Design 1.zip",
            "1/Rose.pes",
            "2/Rose.pes",
            "1/Rose.dst",
            "2/Rose.dst",
            "abc.pes",
            "xyz.pes",
            "def.pes",
            "uvw.pes",
        ]);
        let report = example.zip(
            &[
                &["1/Rose.pes", "2/Rose.pes"],
                &["abc.pes", "xyz.pes"],
                &["1/Rose.dst", "2/Rose.dst"],
                &["def.pes", "uvw.pes"],
            ],
            remove,
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(report.new_folder, None);
        let zips: Vec<_> = report
            .zipped
            .iter()
            .map(|set| set.zip.file_name().unwrap().to_str().unwrap())
            .collect();
        let rose = |number| format!("Rose ({number}).zip");
        // On some computers, "Rose.zip" and "rose.zip" are different.
        let first = zips[0] == "Rose.zip";
        let expected = if first {
            "Rose.zip".to_owned()
        } else {
            rose(2)
        };
        assert_eq!(zips[0], expected);
        assert_eq!(zips[1], "Design 2.zip");
        assert_eq!(zips[2], rose(if first { 2 } else { 3 }));
        assert_eq!(zips[3], "Design 3.zip");
        // Those that were there before haven't changed.
        for name in ["duplicates/rose.zip", "duplicates/Design 1.zip"] {
            assert_eq!(fs::read_to_string(example.path(name)).unwrap(), name);
        }
        // Undoing leaves them, and the folder.
        assert!(example.undo(report).failed.is_empty());
        assert_eq!(example.names().len(), 10);
    }

    #[test]
    fn colour_lists_go_too_unless_something_else_needs_them() {
        let example = Example::new(&[
            "Rose.dst",
            "B/Rose.dst",
            "B/Rose.rgb",
            "C/Rose.dst",
            "C/Rose.exp",
            "C/Rose.rgb",
        ]);
        let before = example.files();
        let report = example.zip(&[&["Rose.dst", "B/Rose.dst", "C/Rose.dst"]], remove);
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(
            example.names(),
            [
                "C/Rose.exp",
                "C/Rose.rgb",
                "Rose.dst",
                "duplicates/Rose.zip"
            ]
        );
        assert_eq!(
            example.inside("duplicates/Rose.zip"),
            ["B/Rose.dst", "B/Rose.rgb", "C/Rose.dst", "C/Rose.rgb"]
        );
        assert!(example.undo(report).failed.is_empty());
        assert_eq!(example.files(), before);
    }

    #[test]
    fn nothing_is_lost_without_a_bin() {
        let example = Example::new(&["1/Rose.pes", "2/Rose.pes", "3/Rose.pes"]);
        let before = example.files();
        let set: &[&str] = &["1/Rose.pes", "2/Rose.pes", "3/Rose.pes"];
        let report = example.zip(&[set], |_| Err("there is no bin".to_owned()));
        assert_eq!((report.zipped.len(), report.failed.len()), (0, 2));
        assert_eq!(report.new_folder, None);
        assert_eq!(example.files(), before);
        assert!(!example.path("duplicates").exists());

        // If only some can go, the zip file still has them all.
        let report = example.zip(&[set], |path| {
            if path.starts_with(example.path("2")) {
                return Err("it's open".to_owned());
            }
            remove(path)
        });
        assert_eq!((report.zipped.len(), report.failed.len()), (1, 1));
        assert_eq!(report.zipped[0].designs.len(), 1);
        assert_eq!(example.inside("duplicates/Rose.zip").len(), 2);
        assert!(example.undo(report).failed.is_empty());
        assert_eq!(example.files(), before);
    }

    #[test]
    fn leaves_a_set_alone_if_the_one_to_keep_has_gone() {
        let example = Example::new(&["2/Rose.pes", "1/Lily.pes", "2/Lily.pes"]);
        let report = example.zip(
            &[
                &["1/Rose.pes", "2/Rose.pes"],
                &["2/Rose.pes", "2/Rose.pes"],
                &["1/Lily.pes", "2/Lily.pes"],
            ],
            remove,
        );
        assert_eq!((report.zipped.len(), report.failed.len()), (1, 2));
        assert_eq!(
            example.names(),
            ["1/Lily.pes", "2/Rose.pes", "duplicates/Lily.zip"]
        );
    }

    #[test]
    fn can_zip_a_whole_set_or_only_some() {
        let example = Example::new(&["Rose 1.pes", "Rose 2.pes", "Red Rose.pes"]);
        let before = example.files();
        let zip = |names: &[&str], kept| {
            library()
                .zip_extras_with(example.0.path(), &[example.set(names, kept)], remove)
                .unwrap()
        };
        let all = ["Rose 1.pes", "Rose 2.pes", "Red Rose.pes"];
        let report = zip(&all, 0);
        assert_eq!(example.names(), ["duplicates/Rose.zip"]);
        assert_eq!(example.inside("duplicates/Rose.zip"), all);
        assert!(example.undo(report).failed.is_empty());
        assert_eq!(example.files(), before);

        // Those that stay help to name it too.
        let report = zip(&all, 2);
        assert_eq!(
            example.names(),
            ["Rose 1.pes", "Rose 2.pes", "duplicates/Rose.zip"]
        );
        assert!(example.undo(report).failed.is_empty());
    }

    #[test]
    fn undoing_never_replaces_anything() {
        let example = Example::new(&["Rose.pes", "B/Rose.pes", "C/Rose.pes"]);
        let report = example.zip(&[&["Rose.pes", "B/Rose.pes", "C/Rose.pes"]], remove);
        example.write("B/Rose.pes", "new");
        let undone = example.undo(report);
        assert_eq!((undone.put_back.len(), undone.failed.len()), (1, 1));
        assert_eq!(
            example.names(),
            [
                "B/Rose.pes",
                "C/Rose.pes",
                "Rose.pes",
                "duplicates/Rose.zip"
            ]
        );
        assert_eq!(
            fs::read_to_string(example.path("B/Rose.pes")).unwrap(),
            "new"
        );

        // It works once the new one is out of the way.
        fs::remove_file(example.path("B/Rose.pes")).unwrap();
        let undone = library().undo_zip_extras_with(undone.left, None, remove);
        assert_eq!(undone.put_back.len(), 2);
        assert_eq!(example.names(), ["B/Rose.pes", "C/Rose.pes", "Rose.pes"]);
        // With no zip file, trying again would never work.
        let set = ZippedSet {
            zip: example.path("Gone.zip"),
            designs: vec![ZippedFile {
                from: example.path("D/Rose.pes"),
                inside: "D/Rose.pes".into(),
                modified: 0,
            }],
            lists: Vec::new(),
        };
        let undone = library().undo_zip_extras_with(vec![set], None, remove);
        assert_eq!((undone.failed.len(), undone.left.len()), (1, 0));
    }

    #[test]
    fn copes_with_any_date() {
        assert_eq!(date(1_000_000_000_000).to_string(), "2001-09-09 01:46:40");
        for (modified, year) in [(i64::MIN, 1980), (0, 1980), (i64::MAX, 2096)] {
            assert_eq!(date(modified).year(), year);
        }
    }

    #[test]
    fn stops_between_sets() {
        let example = Example::new(&["1/a.pes", "2/a.pes", "1/b.pes", "2/b.pes"]);
        let sets = [["1/a.pes", "2/a.pes"], ["1/b.pes", "2/b.pes"]].map(|set| example.set(&set, 1));
        let library = library();
        let report = library
            .zip_extras_with(example.0.path(), &sets, |path| {
                library.cancel();
                remove(path)
            })
            .unwrap();
        assert!(report.cancelled);
        assert_eq!(report.zipped.len(), 1);
        assert!(example.path("2/b.pes").exists());
    }
}
