//! Deletes files by moving them to the Recycle Bin, or the Trash on a Mac.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Failure;

/// Moves files to the Recycle Bin. Any that can't go there, such as on a drive
/// that doesn't have one, are left alone and returned with the reason.
pub fn recycle(files: Vec<PathBuf>) -> Vec<Failure> {
    recycle_with(files, move_to_bin)
}

fn recycle_with(
    files: Vec<PathBuf>,
    move_to_bin: impl Fn(&Path) -> Result<(), String>,
) -> Vec<Failure> {
    files
        .into_iter()
        .filter_map(|path| {
            let result = check(&path).and_then(|()| move_to_bin(&path));
            let message = match result {
                Err(message) => message,
                // Don't say it has gone if it hasn't.
                Ok(()) if path.exists() => "it is still there".to_owned(),
                Ok(()) => return None,
            };
            Some(Failure { path, message })
        })
        .collect()
}

fn check(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(file) if file.is_file() => Ok(()),
        Ok(_) => Err("only files can be deleted".to_owned()),
        Err(error) => Err(crate::moving::explain(&error)),
    }
}

/// The only use of the `trash` library, which is no longer maintained. Any
/// replacement must fail, not delete permanently, when there is no bin.
fn move_to_bin(path: &Path) -> Result<(), String> {
    #[allow(unused_mut)]
    let mut bin = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // The default controls Finder, which needs the user's permission.
        bin.set_delete_method(DeleteMethod::NsFileManager);
    }
    bin.delete(path).map_err(|_| {
        "it couldn't be moved to the bin, so it was left alone. \
         Its drive may be read-only, or not have a bin"
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_what_could_not_be_deleted_and_carries_on() {
        let root = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let path = root.path().join(name);
            fs::write(&path, "x").unwrap();
            path
        };
        let folder = root.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let files = vec![
            file("protected.pes"),
            root.path().join("missing.pes"),
            folder.clone(),
            file("stays.pes"),
            file("goes.pes"),
        ];

        // Stands in for the real bin, so tests don't fill it up.
        let failed = recycle_with(files, |path| match path.file_name().unwrap().to_str() {
            Some("protected.pes") => Err("there is no bin".to_owned()),
            Some("goes.pes") => fs::remove_file(path).map_err(|error| error.to_string()),
            Some("stays.pes") => Ok(()),
            other => panic!("shouldn't try to delete {other:?}"),
        });

        let names: Vec<_> = failed
            .iter()
            .map(|item| item.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["protected.pes", "missing.pes", "folder", "stays.pes"]
        );
        assert_eq!(failed[0].message, "there is no bin");
        assert!(folder.exists() && root.path().join("protected.pes").exists());
    }
}
