//! Moves, copies and renames files and folders without ever overwriting or
//! losing one.

mod folders;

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

/// Works out where copies would go in a folder. Copying into the same folder is
/// allowed, and gives the copy a new name.
pub fn plan_copy(files: &[PathBuf], folder: &Path) -> Vec<Move> {
    files
        .iter()
        .filter_map(|file| {
            Some(Move {
                from: file.clone(),
                to: folder.join(file.file_name()?),
            })
        })
        .collect()
}

/// The names that are already taken at the destination, or wanted by more than
/// one of the files. Copies of files that are already there don't count.
pub fn clashes(moves: &[Move]) -> Vec<String> {
    let mut wanted = std::collections::HashSet::new();
    moves
        .iter()
        .filter(|item| item.from != item.to)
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
    if !kind.is_file() && !kind.is_dir() {
        return Err(io::Error::other("it's a link, which can't be moved"));
    }
    // Changing only the capitals in a name finds the file itself in the way.
    if from != to && is_same_file(from, to) {
        fs::rename(from, to)?;
        return Ok(Some(to.to_owned()));
    }
    if kind.is_dir() {
        let Some(to) = folder_name(from, to, on_clash)? else {
            return Ok(None);
        };
        match folders::rename(from, &to) {
            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                folders::move_between_drives(from, &to)?;
            }
            result => result?,
        }
        return Ok(Some(to));
    }
    let Some(place) = claim(to, on_clash)? else {
        return Ok(None);
    };
    match fs::rename(from, &place.path) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            move_between_drives(from, &place.path)?;
        }
        result => result?,
    }
    Ok(Some(place.keep()))
}

/// Copies each file. One failure doesn't stop the rest. `on_copied` is called
/// after each success.
pub fn copy_files(
    copies: Vec<Move>,
    on_clash: OnClash,
    mut on_copied: impl FnMut(&Move),
) -> MoveReport {
    let mut report = MoveReport::default();
    for item in copies {
        // A copy in the same folder always needs a new name.
        let on_clash = if item.from == item.to {
            OnClash::KeepBoth
        } else {
            on_clash
        };
        match copy_file(&item.from, &item.to, on_clash) {
            Ok(Some(to)) => {
                let item = Move {
                    from: item.from,
                    to,
                };
                on_copied(&item);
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

/// Returns where the copy is, or `None` if it was skipped.
fn copy_file(from: &Path, to: &Path, on_clash: OnClash) -> io::Result<Option<PathBuf>> {
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_dir() {
        let Some(to) = folder_name(from, to, on_clash)? else {
            return Ok(None);
        };
        folders::copy(from, &to)?;
        return Ok(Some(to));
    }
    if !kind.is_file() {
        return Err(io::Error::other("it's a link, which can't be copied"));
    }
    let Some(place) = claim(to, on_clash)? else {
        return Ok(None);
    };
    copy_into_place(from, &place.path)?;
    Ok(Some(place.keep()))
}

/// Removes copies, but only while the original exists and is identical. The
/// report says which original each copy matched.
pub fn undo_copies(copies: Vec<Move>) -> MoveReport {
    let mut report = MoveReport::default();
    for Move { from, to } in copies {
        match remove_copy(&from, &to) {
            Ok(()) => report.moved.push(Move { from: to, to: from }),
            Err(error) => report.failed.push(Failure {
                path: to,
                message: explain(&error),
            }),
        }
    }
    report
}

fn remove_copy(original: &Path, copy: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(copy)?.file_type();
    if !(kind.is_file() || kind.is_dir()) || is_same_file(original, copy) {
        return Err(io::Error::other("it isn't a copy any more"));
    }
    let is_same = if kind.is_dir() {
        original.is_dir() && folders::is_same(original, copy)?
    } else {
        original.is_file() && has_same_contents(original, copy)?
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

/// Finds a name for a folder, or another like it if both are being kept. `None`
/// means the folder should be skipped.
fn folder_name(from: &Path, to: &Path, on_clash: OnClash) -> io::Result<Option<PathBuf>> {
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

/// Claims a name for a file, or another like it if both are being kept. `None`
/// means the file should be skipped.
fn claim(to: &Path, on_clash: OnClash) -> io::Result<Option<Placeholder>> {
    let mut target = to.to_owned();
    let mut number = 2;
    loop {
        match Placeholder::new(&target) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => match on_clash {
                OnClash::Refuse => return Err(error),
                OnClash::Skip => return Ok(None),
                OnClash::KeepBoth => {
                    target = numbered(to, number);
                    number += 1;
                }
            },
            result => return result.map(Some),
        }
    }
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

/// Copies the file, checks the copy, and only then removes the original. `to`
/// must be a placeholder.
fn move_between_drives(from: &Path, to: &Path) -> io::Result<()> {
    copy_into_place(from, to)?;
    if let Err(error) = fs::remove_file(from) {
        // Don't leave the design in two places. The original is still there.
        let _ = fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

/// Copies the file and checks the copy. `to` must be a placeholder.
fn copy_into_place(from: &Path, to: &Path) -> io::Result<()> {
    // Copied under another name, so that a half-finished copy, such as when a
    // drive is unplugged, can never be mistaken for the design.
    let mut name = OsString::from(".");
    name.push(to.file_name().unwrap_or_default());
    name.push(".shewme-part");
    let part = to.with_file_name(name);

    let copied = copy_and_check(from, &part).and_then(|()| fs::rename(&part, to));
    if copied.is_err() {
        let _ = fs::remove_file(&part);
    }
    copied
}

fn copy_and_check(from: &Path, to: &Path) -> io::Result<()> {
    let metadata = fs::metadata(from)?;
    let modified = metadata.modified()?;
    fs::copy(from, to)?;
    // The copy is protected too, which would stop its date being set.
    let is_protected = metadata.permissions().readonly();
    if is_protected {
        let mut permissions = metadata.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(to, permissions)?;
    }
    let copy = OpenOptions::new().read(true).write(true).open(to)?;
    copy.set_modified(modified)?;
    // Make sure it's really on the drive before the original goes.
    copy.sync_all()?;
    drop(copy);
    if is_protected {
        fs::set_permissions(to, metadata.permissions())?;
    }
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
        let files = [a.join("gone.pes"), write(&a, "1.pes", "one")];
        let report = move_files(plan(&files, &b), OnClash::Refuse, |_| {});
        assert_eq!(report.failed.len(), 1);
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
    fn copies_and_undoes_it() {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "one");
        let report = copy_files(plan_copy(&[file], &b), OnClash::Refuse, |_| {});
        assert_eq!(
            (read(&a.join("1.pes")), read(&b.join("1.pes"))),
            ("one".into(), "one".into())
        );

        let undone = undo_copies(report.moved);
        assert!(undone.failed.is_empty());
        assert_eq!((names(&a), names(&b)), (vec!["1.pes".to_owned()], vec![]));
    }

    #[test]
    fn copying_into_the_same_folder_adds_a_number() {
        let (_root, a, _b) = folders();
        let file = write(&a, "1.pes", "one");
        let copies = plan_copy(&[file], &a);
        assert!(clashes(&copies).is_empty());
        copy_files(copies, OnClash::Refuse, |_| {});
        assert_eq!(names(&a), ["1 (2).pes", "1.pes"]);
    }

    #[test]
    fn copying_never_overwrites() {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "new");
        write(&b, "1.pes", "old");
        let copies = plan_copy(&[file], &b);
        assert_eq!(clashes(&copies), ["1.pes"]);
        let report = copy_files(copies.clone(), OnClash::Refuse, |_| {});
        assert_eq!(report.failed.len(), 1);
        assert_eq!(read(&b.join("1.pes")), "old");
        copy_files(copies, OnClash::KeepBoth, |_| {});
        assert_eq!(read(&b.join("1 (2).pes")), "new");
        assert_eq!(read(&b.join("1.pes")), "old");
    }

    #[test]
    fn undoing_a_copy_never_removes_the_only_version() {
        let (_root, a, b) = folders();
        let original = write(&a, "1.pes", "one");
        let copy = |to: &str| Move {
            from: original.clone(),
            to: b.join(to),
        };
        write(&b, "changed.pes", "two");
        write(&b, "same.pes", "one");
        let itself = Move {
            from: original.clone(),
            to: original.clone(),
        };
        let report = undo_copies(vec![copy("changed.pes"), itself]);
        assert_eq!(report.failed.len(), 2);
        assert_eq!(read(&original), "one");

        fs::remove_file(&original).unwrap();
        assert_eq!(undo_copies(vec![copy("same.pes")]).failed.len(), 1);
        assert_eq!(names(&b), ["changed.pes", "same.pes"]);
    }

    #[test]
    fn spots_copies_that_differ() {
        let (_root, a, b) = folders();
        let one = write(&a, "1", "same length!");
        assert!(has_same_contents(&one, &write(&b, "2", "same length!")).unwrap());
        assert!(!has_same_contents(&one, &write(&b, "3", "same length?")).unwrap());
        assert!(!has_same_contents(&one, &write(&b, "4", "shorter")).unwrap());
    }

    /// "Animals" in folder "a", with a design, a folder and other files.
    fn animals(a: &Path) -> PathBuf {
        let animals = a.join("Animals");
        fs::create_dir_all(animals.join("Cats/Empty")).unwrap();
        write(&animals, "hare.pes", "hare");
        write(&animals, ".hidden", "secret");
        write(&animals.join("Cats"), "notes.txt", "notes");
        animals
    }

    fn assert_animals(folder: &Path) {
        assert_eq!(names(folder), [".hidden", "Cats", "hare.pes"]);
        assert_eq!(names(&folder.join("Cats")), ["Empty", "notes.txt"]);
        assert_eq!(read(&folder.join("hare.pes")), "hare");
        assert_eq!(read(&folder.join(".hidden")), "secret");
        assert_eq!(read(&folder.join("Cats/notes.txt")), "notes");
    }

    #[test]
    fn moves_a_folder_and_back_again() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        let moves = plan(std::slice::from_ref(&from), &b);
        let report = move_files(moves, OnClash::Refuse, |_| {});
        assert_eq!(report.moved[0].to, b.join("Animals"));
        assert!(names(&a).is_empty());
        assert_animals(&b.join("Animals"));

        let back = plan(&[b.join("Animals")], &a);
        move_files(back, OnClash::Refuse, |_| {});
        assert!(names(&b).is_empty());
        assert_animals(&from);
    }

    #[test]
    fn moves_a_folder_between_drives() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        folders::move_between_drives(&from, &b.join("Animals")).unwrap();
        assert!(names(&a).is_empty());
        assert_eq!(names(&b), ["Animals"]);
        assert_animals(&b.join("Animals"));
    }

    #[test]
    fn copies_a_folder_and_undoes_it() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        let report = copy_files(
            plan_copy(std::slice::from_ref(&from), &b),
            OnClash::Refuse,
            |_| {},
        );
        assert_animals(&from);
        assert_animals(&b.join("Animals"));
        assert_eq!(names(&b), ["Animals"]);

        assert!(undo_copies(report.moved).failed.is_empty());
        assert_animals(&from);
        assert!(names(&b).is_empty());
    }

    #[test]
    fn undo_keeps_a_copied_folder_that_has_changed() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        let copied = copy_files(
            plan_copy(std::slice::from_ref(&from), &b),
            OnClash::Refuse,
            |_| {},
        )
        .moved;
        let extra = write(&b.join("Animals/Cats"), "new.pes", "new");
        assert_eq!(undo_copies(copied.clone()).failed.len(), 1);
        assert_eq!(read(&extra), "new");

        fs::remove_file(&extra).unwrap();
        write(&b.join("Animals"), "hare.pes", "HARE");
        assert_eq!(undo_copies(copied).failed.len(), 1);
        assert_eq!(read(&b.join("Animals/hare.pes")), "HARE");
    }

    #[test]
    fn never_merges_folders() {
        let (_root, a, b) = folders();
        let from = animals(&a);
        fs::create_dir(b.join("Animals")).unwrap();
        let moves = plan(std::slice::from_ref(&from), &b);
        assert_eq!(clashes(&moves), ["Animals"]);
        assert_eq!(
            move_files(moves.clone(), OnClash::Refuse, |_| {})
                .failed
                .len(),
            1
        );
        assert!(
            move_files(moves.clone(), OnClash::Skip, |_| {})
                .moved
                .is_empty()
        );
        assert_animals(&from);

        move_files(moves, OnClash::KeepBoth, |_| {});
        assert!(names(&b.join("Animals")).is_empty());
        assert_animals(&b.join("Animals (2)"));
    }

    #[test]
    fn copying_a_folder_beside_itself_adds_a_number() {
        let (_root, a, _b) = folders();
        let folder = a.join("Dr. Rose");
        fs::create_dir(&folder).unwrap();
        copy_files(plan_copy(&[folder], &a), OnClash::Refuse, |_| {});
        assert_eq!(names(&a), ["Dr. Rose", "Dr. Rose (2)"]);
    }

    #[test]
    fn a_folder_cannot_go_inside_itself() {
        let (_root, a, _b) = folders();
        let from = animals(&a);
        for target in [from.clone(), from.join("Cats")] {
            let paths = [from.clone()];
            let moved = move_files(plan(&paths, &target), OnClash::KeepBoth, |_| {});
            let copied = copy_files(plan_copy(&paths, &target), OnClash::KeepBoth, |_| {});
            for report in [moved, copied] {
                assert_eq!(report.failed[0].message, "a folder can't go inside itself");
            }
        }
        assert_animals(&from);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_copied_whole_is_left_alone() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (_root, a, b) = folders();
        let from = animals(&a);
        let to = b.join("Animals");
        let link = from.join("Cats/link");
        symlink("/", &link).unwrap();
        assert!(folders::move_between_drives(&from, &to).is_err());
        fs::remove_file(&link).unwrap();

        // Can't be read.
        let hare = from.join("hare.pes");
        fs::set_permissions(&hare, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(folders::move_between_drives(&from, &to).is_err());
        fs::set_permissions(&hare, fs::Permissions::from_mode(0o644)).unwrap();

        // Can be copied, but not removed.
        fs::set_permissions(&a, fs::Permissions::from_mode(0o555)).unwrap();
        assert!(folders::move_between_drives(&from, &to).is_err());
        fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(names(&b).is_empty());
        assert_eq!(names(&a), ["Animals"]);
        assert_animals(&from);
    }

    #[test]
    fn copies_protected_files() {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "one");
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();
        let report = copy_files(plan_copy(&[file], &b), OnClash::Refuse, |_| {});
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        let copy = fs::metadata(b.join("1.pes")).unwrap();
        assert!(copy.permissions().readonly());
    }
}
