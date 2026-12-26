//! Folders that the clean-up tool must never touch.

use std::path::{Path, PathBuf};

/// Whether a folder has parts of the computer in it, or is one.
pub(super) fn is_off_limits(folder: &Path) -> bool {
    let Ok(folder) = folder.canonicalize() else {
        return true;
    };
    protected()
        .iter()
        // Some may not exist on this computer.
        .filter_map(|path| path.canonicalize().ok())
        .any(|path| overlap(&folder, &path))
}

#[cfg(windows)]
fn protected() -> Vec<PathBuf> {
    // The last two are where programs keep their settings.
    [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
        "APPDATA",
        "LOCALAPPDATA",
    ]
    .iter()
    .filter_map(|name| std::env::var_os(name).map(PathBuf::from))
    .collect()
}

#[cfg(not(windows))]
fn protected() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = [
        "/Applications",
        "/Library",
        "/System",
        "/bin",
        "/etc",
        "/usr",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    paths.extend(std::env::home_dir().map(|home| home.join("Library")));
    paths
}

/// Whether one is the other, or inside it.
fn overlap(a: &Path, b: &Path) -> bool {
    let parts = |path: &Path| {
        path.components()
            .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
    };
    parts(a).iter().zip(&parts(b)).all(|(a, b)| a == b)
}

/// Makes a folder that can be cleaned up. The usual place for temporary files
/// can't be on Windows, as it's among the settings, so this is with the tests.
#[cfg(test)]
pub(super) fn allowed_tempdir() -> tempfile::TempDir {
    let tests = std::env::current_exe().unwrap();
    tempfile::tempdir_in(tests.parent().unwrap()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_the_computer_and_everything_around_it() {
        let is_near = |path: &str| overlap(Path::new(path), Path::new("/Users/Mum/Library"));
        for path in ["/", "/Users", "/users/mum", "/Users/Mum/Library/Fonts"] {
            assert!(is_near(path), "{path}");
        }
        for path in ["/Users/Mum/Documents", "/Users/Mum/Library designs", "/E"] {
            assert!(!is_near(path), "{path}");
        }
        assert!(is_off_limits(Path::new("/")));
        assert!(!is_off_limits(allowed_tempdir().path()));
    }
}
