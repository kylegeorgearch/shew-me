//! Moves and renames files without ever overwriting or losing one. Folders can
//! be renamed, but not moved.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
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
        .filter_map(|file| {
            Some(Move {
                from: file.clone(),
                to: folder.join(file.file_name()?),
            })
        })
        .collect()
}

/// The names that are already taken at the destination, or wanted by more than
/// one of the files being moved.
pub fn clashes(moves: &[Move]) -> Vec<String> {
    let mut wanted = std::collections::HashSet::new();
    moves
        .iter()
        .filter(|item| {
            // Windows treats "Rose.pes" and "rose.PES" as the same name.
            let is_repeated = !wanted.insert(item.to.to_string_lossy().to_lowercase());
            is_repeated || is_taken(&item.to)
        })
        .filter_map(|item| Some(item.to.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

/// Moves each file. One failure doesn't stop the rest. `on_moved` is called
/// after each success.
pub fn move_files(
    moves: Vec<Move>,
    on_clash: OnClash,
    mut on_moved: impl FnMut(&Move),
) -> MoveReport {
    let mut report = MoveReport::default();
    for item in moves {
        match move_file(&item.from, &item.to, on_clash) {
            Ok(Some(to)) => {
                let item = Move {
                    from: item.from,
                    to,
                };
                on_moved(&item);
                report.moved.push(item);
            }
            Ok(None) => {}
            Err(error) => report.failed.push(Failure {
                path: item.from,
                message: explain(&error),
            }),
        }
    }
    report
}

/// Returns where the file went, or `None` if it was skipped.
fn move_file(from: &Path, to: &Path, on_clash: OnClash) -> io::Result<Option<PathBuf>> {
    let kind = fs::symlink_metadata(from)?.file_type();
    let is_rename = from.parent() == to.parent();
    if !kind.is_file() && !(kind.is_dir() && is_rename) {
        return Err(io::Error::other("only files can be moved"));
    }
    // Changing only the capitals in a name finds the file itself in the way.
    if from != to && is_same_file(from, to) {
        fs::rename(from, to)?;
        return Ok(Some(to.to_owned()));
    }
    if kind.is_dir() {
        // Unlike a file, a folder never replaces anything with contents.
        if is_taken(to) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(from, to)?;
        return Ok(Some(to.to_owned()));
    }
    let mut target = to.to_owned();
    let mut number = 2;
    let place = loop {
        match Placeholder::new(&target) {
            Ok(place) => break place,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => match on_clash {
                OnClash::Refuse => return Err(error),
                OnClash::Skip => return Ok(None),
                OnClash::KeepBoth => {
                    target = numbered(to, number);
                    number += 1;
                }
            },
            Err(error) => return Err(error),
        }
    };
    match fs::rename(from, &target) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            move_between_drives(from, &target)?;
        }
        result => result?,
    }
    place.keep();
    Ok(Some(target))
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

    /// The real file is now in its place.
    fn keep(mut self) {
        self.is_ours = false;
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
    // Copied under another name, so that a half-finished copy, such as when a
    // drive is unplugged, can never be mistaken for the design.
    let mut name = OsString::from(".");
    name.push(to.file_name().unwrap_or_default());
    name.push(".shewme-part");
    let part = to.with_file_name(name);

    let copied = copy_and_check(from, &part).and_then(|()| fs::rename(&part, to));
    if let Err(error) = copied {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    if let Err(error) = fs::remove_file(from) {
        // Don't leave the design in two places. The original is still there.
        let _ = fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

fn copy_and_check(from: &Path, to: &Path) -> io::Result<()> {
    let modified = fs::metadata(from)?.modified()?;
    fs::copy(from, to)?;
    let copy = OpenOptions::new().read(true).write(true).open(to)?;
    copy.set_modified(modified)?;
    // Make sure it's really on the drive before the original goes.
    copy.sync_all()?;
    drop(copy);
    if !has_same_contents(from, to)? {
        return Err(io::Error::other("the copy didn't match the original"));
    }
    Ok(())
}

fn has_same_contents(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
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

pub(crate) fn explain(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::AlreadyExists => "there is already something with this name".to_owned(),
        io::ErrorKind::NotFound => {
            "it can't be found. It may have been moved, or its drive unplugged".to_owned()
        }
        io::ErrorKind::PermissionDenied => "it's protected, or open in another program".to_owned(),
        io::ErrorKind::StorageFull => "the drive is full".to_owned(),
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
        let report = move_files(plan(&files, &b), OnClash::Refuse, |_| {});
        assert!(report.failed.is_empty());
        assert_eq!((names(&a).len(), names(&b).len()), (0, 2));
        assert_eq!(read(&b.join("1.pes")), "one");

        let back = report
            .moved
            .into_iter()
            .map(|item| Move {
                from: item.to,
                to: item.from,
            })
            .collect();
        move_files(back, OnClash::Refuse, |_| {});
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

            let report = move_files(moves, on_clash, |_| {});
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
        let report = move_files(plan(&[file], &b), OnClash::KeepBoth, |_| {});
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
        let folder = a.join("folder.pes");
        fs::create_dir(&folder).unwrap();
        let files = [a.join("gone.pes"), folder, write(&a, "1.pes", "one")];
        let report = move_files(plan(&files, &b), OnClash::Refuse, |_| {});
        assert_eq!(report.failed.len(), 2);
        assert_eq!(names(&b), ["1.pes"]);

        let file = b.join("1.pes");
        let missing = b.join("no such folder");
        let report = move_files(plan(&[file], &missing), OnClash::Refuse, |_| {});
        assert_eq!(report.failed.len(), 1);
        assert_eq!(names(&b), ["1.pes"]);
    }

    #[test]
    fn can_change_only_the_capitals_in_a_name() {
        let (_root, a, _b) = folders();
        let from = write(&a, "rose.pes", "one");
        let to = a.join("Rose.pes");
        let moves = vec![Move { from, to }];
        assert!(move_files(moves, OnClash::Refuse, |_| {}).failed.is_empty());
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
    fn spots_copies_that_differ() {
        let (_root, a, b) = folders();
        let one = write(&a, "1", "same length!");
        assert!(has_same_contents(&one, &write(&b, "2", "same length!")).unwrap());
        assert!(!has_same_contents(&one, &write(&b, "3", "same length?")).unwrap());
        assert!(!has_same_contents(&one, &write(&b, "4", "shorter")).unwrap());
    }
}
