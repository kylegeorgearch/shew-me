//! Copes with drives that are unplugged, or come back somewhere else.

use std::path::{Path, PathBuf};

use crate::Folder;

/// Leaves out the drive letter, because Windows can give a USB drive a different
/// one each time. "E:\Roses" becomes "\Roses".
pub(crate) fn without_letter(path: &str) -> &str {
    match path.as_bytes() {
        [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic() => &path[2..],
        _ => path,
    }
}

/// The top of the drive that a path is on, such as "E:\". On a Mac, only drives
/// other than the main one are known.
fn top(path: &Path) -> Option<PathBuf> {
    let parts = if cfg!(windows) { 2 } else { 3 };
    if !cfg!(windows) && !path.starts_with("/Volumes") {
        return None;
    }
    let top: PathBuf = path.components().take(parts).collect();
    (top.components().count() == parts).then_some(top)
}

/// Whether a path is on a drive that isn't connected.
pub fn is_unplugged(path: &Path) -> bool {
    top(path).is_some_and(|top| !top.is_dir())
}

/// Finds a missing folder on other drives, in case its drive has come back with
/// a different letter. It has the drive's name, not its own.
pub fn find_elsewhere(path: &Path, drives: &[Folder]) -> Vec<Folder> {
    let Some(top) = top(path).filter(|_| !path.is_dir()) else {
        return Vec::new();
    };
    find_below(path, &top, drives)
}

fn find_below(path: &Path, top: &Path, drives: &[Folder]) -> Vec<Folder> {
    let Ok(rest) = path.strip_prefix(top) else {
        return Vec::new();
    };
    // The top of a drive is on every drive, so finding it means nothing.
    if rest.as_os_str().is_empty() {
        return Vec::new();
    }
    drives
        .iter()
        .filter(|drive| drive.path != top)
        .map(|drive| Folder {
            name: drive.name.clone(),
            path: drive.path.join(rest),
        })
        .filter(|folder| folder.path.is_dir())
        .collect()
}

/// How much the drive that a folder is on can hold.
pub fn drive_size(folder: &Path) -> Option<u64> {
    fs4::total_space(folder).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_only_drive_letters() {
        for (path, expected) in [
            (r"E:\Roses\Red", r"\Roses\Red"),
            (r"f:\", r"\"),
            (r"\\server\share\Roses", r"\\server\share\Roses"),
            ("/Volumes/USB/Roses", "/Volumes/USB/Roses"),
            ("", ""),
        ] {
            assert_eq!(without_letter(path), expected);
        }
    }

    #[test]
    fn finds_the_same_folder_on_another_drive() {
        let root = tempfile::tempdir().unwrap();
        let drive = |name: &str, folder: &str| {
            let path = root.path().join(name);
            std::fs::create_dir_all(path.join(folder)).unwrap();
            Folder {
                name: name.to_owned(),
                path,
            }
        };
        let drives = [drive("C", "Other"), drive("F", "Roses/Red")];
        let old = root.path().join("E");
        let found = find_below(&old.join("Roses/Red"), &old, &drives);
        assert_eq!(
            found,
            [Folder {
                name: "F".to_owned(),
                path: root.path().join("F/Roses/Red"),
            }]
        );
        assert!(find_below(&old, &old, &drives).is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn notices_a_missing_drive() {
        let missing = Path::new("/Volumes/not a real drive/Roses");
        assert!(is_unplugged(missing));
        assert!(!is_unplugged(Path::new("/not a real folder")));
        assert!(find_elsewhere(missing, &[]).is_empty());
    }
}
