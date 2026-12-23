//! What the interface can ask the app to do.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use shew_library::{Folder, Library, Outcome};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
pub struct OpenFolder {
    path: PathBuf,
    /// This folder and everything above it, from the top down.
    trail: Vec<Folder>,
    folders: Vec<Folder>,
    designs: Vec<DesignFile>,
}

#[derive(Serialize)]
pub struct DesignFile {
    name: String,
    path: PathBuf,
    size: u64,
    modified: i64,
    /// Missing until the design has been read.
    outcome: Option<Outcome>,
}

#[derive(Clone, Serialize)]
pub struct DesignRead {
    path: PathBuf,
    outcome: Outcome,
}

// `async` keeps slow disks from freezing the window.
#[tauri::command(async)]
pub fn open_folder(
    path: PathBuf,
    visit: u64,
    on_read: Channel<DesignRead>,
    library: State<Library>,
) -> Result<OpenFolder, String> {
    let report = move |path, outcome| {
        // This only fails when the window has closed.
        let _ = on_read.send(DesignRead { path, outcome });
    };
    let (contents, outcomes) = library
        .open(&path, visit, report)
        .map_err(|error| explain(&error))?;
    let designs = contents
        .designs
        .into_iter()
        .zip(outcomes)
        .map(|(file, outcome)| DesignFile {
            name: name_of(&file.path),
            path: file.path,
            size: file.size,
            modified: file.modified,
            outcome,
        })
        .collect();
    Ok(OpenFolder {
        trail: shew_library::trail(&path),
        folders: contents.folders,
        designs,
        path,
    })
}

/// Reads the designs on screen before the rest of the folder.
#[tauri::command(async)]
pub fn prioritise(paths: HashSet<PathBuf>, library: State<Library>) {
    library.prioritise(&paths);
}

#[tauri::command(async)]
pub fn subfolders(path: PathBuf) -> Result<Vec<Folder>, String> {
    shew_library::list(&path)
        .map(|contents| contents.folders)
        .map_err(|error| explain(&error))
}

/// Where the folder tree starts: the user's own folders, then each drive.
#[tauri::command(async)]
pub fn places(app: AppHandle) -> Vec<Folder> {
    let paths = app.path();
    let own = [
        ("Desktop", paths.desktop_dir()),
        ("Documents", paths.document_dir()),
        ("Downloads", paths.download_dir()),
        ("Pictures", paths.picture_dir()),
        ("Home", paths.home_dir()),
    ];
    own.into_iter()
        .filter_map(|(name, path)| {
            let path = path.ok().filter(|path| path.is_dir())?;
            Some(Folder {
                name: name.to_owned(),
                path,
            })
        })
        .chain(drives())
        .collect()
}

#[cfg(windows)]
fn drives() -> Vec<Folder> {
    // A and B are floppy drives, which are slow to check.
    ('C'..='Z')
        .map(|letter| Folder {
            name: format!("Drive {letter}:"),
            path: PathBuf::from(format!("{letter}:\\")),
        })
        .filter(|drive| drive.path.is_dir())
        .collect()
}

#[cfg(not(windows))]
fn drives() -> Vec<Folder> {
    shew_library::list(Path::new("/Volumes"))
        .map(|contents| contents.folders)
        .unwrap_or_default()
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn explain(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => {
            "This folder can't be found. It may have been moved, or its drive unplugged.".to_owned()
        }
        io::ErrorKind::PermissionDenied => "You don't have permission to open this.".to_owned(),
        _ => format!("Something went wrong opening this folder ({error})."),
    }
}
