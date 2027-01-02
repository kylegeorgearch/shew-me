//! What the interface can ask the app to do.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use shew_library::{
    Cache, CleanReport, ClutterFile, ClutterKind, ClutterProgress, Conversion, ConversionUndone,
    DeleteReport, DuplicatesProgress, Extraction, FileStamp, Folder, FolderCount, Library, Move,
    MoveReport, OnClash, Outcome, PlaceFinder, Places, Progress, Query, RemoveFirst, Sameness,
    ScanProgress, SetToZip, Totals, ZipReport, ZippedSet, ZipsUndone,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenFolder {
    path: PathBuf,
    /// This folder and everything above it, from the top down.
    trail: Vec<Folder>,
    folders: Vec<Folder>,
    /// Zip files, which can be opened too.
    archives: Vec<Folder>,
    /// Files that aren't designs. Missing unless they were asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    others: Option<Vec<OtherFile>>,
    designs: Vec<DesignFile>,
    /// The zip file this is, or is inside. Nothing in one can change.
    archive: Option<PathBuf>,
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DesignFile {
    name: String,
    path: PathBuf,
    size: u64,
    /// In milliseconds since 1970, or 0 if it isn't known.
    modified: i64,
    /// Changes when the design's colour lists do.
    colours: String,
    /// Missing until the design has been read.
    outcome: Option<Outcome>,
}

impl DesignFile {
    fn new(file: FileStamp, outcome: Option<Outcome>) -> Self {
        Self {
            name: name_of(&file.path),
            path: file.path,
            size: file.size,
            modified: file.modified,
            colours: file.colours,
            outcome,
        }
    }
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OtherFile {
    name: String,
    path: PathBuf,
    size: u64,
}

impl OtherFile {
    fn new(file: FileStamp) -> Self {
        Self {
            name: name_of(&file.path),
            path: file.path,
            size: file.size,
        }
    }
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DesignRead {
    path: PathBuf,
    outcome: Outcome,
}

// `async` keeps slow disks from freezing the window.
#[tauri::command(async)]
pub fn open_folder(
    path: PathBuf,
    with_others: bool,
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
        .map_err(|error| explain(&path, &error))?;
    let designs = contents
        .designs
        .into_iter()
        .zip(outcomes)
        .map(|(file, outcome)| DesignFile::new(file, outcome))
        .collect();
    Ok(OpenFolder {
        trail: shew_library::trail(&path),
        folders: contents.folders,
        archives: contents.archives,
        others: with_others.then(|| contents.others.into_iter().map(OtherFile::new).collect()),
        archive: shew_library::archive_of(&path).map(Path::to_owned),
        designs,
        path,
    })
}

/// Nobody looks through more than this, and too many would slow the window down.
const MAX_FOUND: usize = 5000;

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SearchFound {
    designs: Vec<DesignFile>,
    progress: ScanProgress,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SearchReport {
    /// There were too many, so it stopped looking.
    has_more: bool,
}

/// Finds designs in a folder and every folder inside it. Opening or searching
/// anything else with a later `visit` stops it.
#[tauri::command(async)]
pub fn search(
    path: PathBuf,
    query: Query,
    visit: u64,
    on_found: Channel<SearchFound>,
    library: State<Library>,
) -> Result<SearchReport, String> {
    let mut count = 0;
    let mut has_more = false;
    library
        .scan(
            &path,
            visit,
            |file| query.matches_name(file),
            |found, progress| {
                let mut designs: Vec<_> = found
                    .into_iter()
                    .filter(|found| query.matches_design(&found.outcome))
                    .map(|found| DesignFile::new(found.file, Some(found.outcome)))
                    .collect();
                has_more = count + designs.len() > MAX_FOUND;
                designs.truncate(MAX_FOUND - count);
                count += designs.len();
                // This only fails when the window has closed.
                on_found.send(SearchFound { designs, progress }).is_ok() && !has_more
            },
        )
        .map_err(|error| explain(&path, &error))?;
    Ok(SearchReport { has_more })
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DuplicatesReport {
    /// It was stopped before the end, so nothing was compared.
    stopped: bool,
    sets: Vec<Vec<DesignFile>>,
    totals: Totals,
}

/// Finds designs that are the same, in a folder and every folder inside it.
/// Opening or searching anything else with a later `visit` stops it.
#[tauri::command(async)]
pub fn find_duplicates(
    path: PathBuf,
    sameness: Sameness,
    visit: u64,
    on_progress: Channel<DuplicatesProgress>,
    library: State<Library>,
) -> Result<DuplicatesReport, String> {
    let duplicates = library
        .find_duplicates(&path, visit, sameness, MAX_FOUND, |progress| {
            // This only fails when the window has closed.
            on_progress.send(progress).is_ok()
        })
        .map_err(|error| explain(&path, &error))?;
    let stopped = duplicates.is_none();
    let duplicates = duplicates.unwrap_or_default();
    Ok(DuplicatesReport {
        stopped,
        totals: duplicates.totals,
        sets: duplicates
            .sets
            .into_iter()
            .map(|set| {
                set.into_iter()
                    .map(|(file, outcome)| DesignFile::new(file, Some(outcome)))
                    .collect()
            })
            .collect(),
    })
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ClutterReport {
    /// It was stopped before it had looked everywhere, so nothing is listed.
    stopped: bool,
    kinds: Vec<ClutterKind>,
    /// The size of the drive, which limits the size of its Recycle Bin.
    drive_bytes: Option<u64>,
}

/// Finds files that aren't designs, in a folder and every folder inside it.
#[tauri::command(async)]
pub fn find_clutter(
    path: PathBuf,
    visit: u64,
    on_progress: Channel<ClutterProgress>,
    library: State<Library>,
) -> Result<ClutterReport, String> {
    let kinds = library
        .find_clutter(&path, visit, |progress| on_progress.send(progress).is_ok())
        .map_err(|error| match error.kind() {
            // It already says why.
            io::ErrorKind::Other => error.to_string(),
            _ => explain(&path, &error),
        })?;
    Ok(ClutterReport {
        stopped: kinds.is_none(),
        kinds: kinds.unwrap_or_default(),
        drive_bytes: shew_library::drive_size(&path),
    })
}

/// The first files of one kind that `find_clutter` found.
#[tauri::command(async)]
pub fn clutter_files(kind: String, library: State<Library>) -> Vec<ClutterFile> {
    const MOST: usize = 500;
    library.clutter_files(&kind, MOST)
}

/// Moves everything of some kinds to the Recycle Bin, apart from `keep`. Only
/// what `find_clutter` found can go.
#[tauri::command(async)]
pub fn clean_up(
    kinds: Vec<String>,
    keep: HashSet<PathBuf>,
    library: State<Library>,
) -> CleanReport {
    library.clean_up(&kinds, &keep)
}

/// Which of these files are still where they were.
#[tauri::command(async)]
pub fn which_exist(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.retain(|path| path.is_file());
    paths
}

/// Stops a search, keeping what it has found.
#[tauri::command(async)]
pub fn stop_search(visit: u64, library: State<Library>) {
    library.stop_scan(visit);
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum MoveResult {
    /// Nothing has happened yet. The user needs to choose what to do about files
    /// with these names.
    Clash {
        names: Vec<String>,
    },
    Done(MoveReport),
}

/// Starts a job that needs names for files. If the user hasn't said what to do
/// about any that are `taken`, it only says which they are.
fn unless_taken<T, E>(
    job: T,
    on_clash: Option<OnClash>,
    taken: impl FnOnce(&T) -> Result<Vec<String>, E>,
    start: impl FnOnce(T, OnClash) -> Result<MoveReport, E>,
) -> Result<MoveResult, E> {
    if on_clash.is_none() {
        let names = taken(&job)?;
        if !names.is_empty() {
            return Ok(MoveResult::Clash { names });
        }
    }
    // Another program could still take one first.
    start(job, on_clash.unwrap_or(OnClash::Refuse)).map(MoveResult::Done)
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TransferKind {
    Copy,
    Move,
}

/// Copies or moves designs and folders into a folder. Without `on_clash`, nothing happens
/// if any names are already taken.
#[tauri::command(async)]
pub fn transfer(
    kind: TransferKind,
    paths: Vec<PathBuf>,
    folder: PathBuf,
    on_clash: Option<OnClash>,
    library: State<Library>,
) -> Result<MoveResult, String> {
    let moves = match kind {
        TransferKind::Copy => shew_library::plan_copy(&paths, &folder),
        TransferKind::Move => shew_library::plan(&paths, &folder),
    };
    unless_taken(
        moves,
        on_clash,
        |moves| Ok(shew_library::clashes(moves)),
        |moves, on_clash| {
            Ok(match kind {
                TransferKind::Copy => library.copy_files(moves, on_clash),
                TransferKind::Move => library.move_files(moves, on_clash),
            })
        },
    )
}

/// Checks that a folder can have this name, without making one.
#[tauri::command]
pub fn check_name(name: &str) -> Result<(), String> {
    shew_library::check_name(name).map(|_| ())
}

/// Returns where the new folder is.
#[tauri::command(async)]
pub fn create_folder(parent: PathBuf, name: String) -> Result<PathBuf, String> {
    shew_library::create_folder(&parent, &name)
}

/// Renames a folder or design. Designs keep their extension.
#[tauri::command(async)]
pub fn rename(path: PathBuf, name: String, library: State<Library>) -> Result<Move, String> {
    library.rename(&path, &name)
}

/// Puts files back where they came from, or gives them back their old names.
#[tauri::command(async)]
pub fn undo_move(moved: Vec<Move>, library: State<Library>) -> MoveReport {
    let back = moved.into_iter().rev().map(Move::reversed).collect();
    library.move_files(back, OnClash::Refuse)
}

/// Opens a file in whichever program normally opens files of its kind.
#[tauri::command(async)]
pub fn open_file(path: PathBuf) -> Result<(), String> {
    // Never run a program, whatever the interface asks for.
    if !shew_library::is_safe_to_open(&path) {
        return Err("this app doesn't open files of this kind, to be safe".to_owned());
    }
    if shew_library::is_in_archive(&path) {
        return Err("it's inside a zip file, so unpack it first".to_owned());
    }
    if !path.is_file() {
        return Err("it can't be found. It may have been moved, or its drive unplugged".to_owned());
    }
    opener::open(&path).map_err(|error| {
        /// What Windows says when no program is set up for a kind of file.
        const NO_ASSOCIATION: i32 = 1155;
        match error {
            opener::OpenError::Io(error) if error.raw_os_error() != Some(NO_ASSOCIATION) => {
                error.to_string()
            }
            _ => "this computer has no program set up to open this kind of file".to_owned(),
        }
    })
}

/// Counts the designs in some folders, and every folder inside them. `None` means
/// it was stopped by something with a later `turn`.
#[tauri::command(async)]
pub fn count_designs(
    folders: Vec<PathBuf>,
    turn: u64,
    on_progress: Channel<FolderCount>,
    library: State<Library>,
) -> Option<FolderCount> {
    library.count_designs(folders, turn, |count| on_progress.send(count).is_ok())
}

#[tauri::command(async)]
pub fn stop_counting(turn: u64, library: State<Library>) {
    library.stop_counting(turn);
}

/// Moves designs and folders to the Recycle Bin.
#[tauri::command(async)]
pub fn delete(paths: Vec<PathBuf>, library: State<Library>) -> DeleteReport {
    library.delete(paths)
}

/// Moves files made by unzipping or converting to the Recycle Bin.
#[tauri::command(async)]
pub fn undo_new(made: Vec<Move>, library: State<Library>) -> DeleteReport {
    library.undo_new(made)
}

/// Removes copies that are still the same as their originals.
#[tauri::command(async)]
pub fn undo_copy(copied: Vec<Move>, library: State<Library>) -> MoveReport {
    library.undo_copies(copied)
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExtractRequest {
    zip: PathBuf,
    /// Paths inside the zip file. Empty for everything.
    chosen: Vec<PathBuf>,
    folder: PathBuf,
    /// Puts everything in a new folder with this name.
    new_folder: Option<String>,
    /// Moves the zip file to the Recycle Bin, if everything was unpacked.
    delete_zip: bool,
}

/// Unpacks a zip file. Without `on_clash`, nothing happens if any names are
/// already taken.
#[tauri::command(async)]
pub fn extract(
    request: ExtractRequest,
    on_clash: Option<OnClash>,
    library: State<Library>,
) -> Result<MoveResult, String> {
    let new_folder = request
        .new_folder
        .map(|name| shew_library::check_name(&name))
        .transpose()?;
    let extraction = Extraction {
        zip: request.zip,
        chosen: request.chosen,
        to: request.folder,
        new_folder,
        delete_zip: request.delete_zip,
    };
    unless_taken(
        extraction,
        on_clash,
        shew_library::extraction_clashes,
        |extraction, on_clash| library.extract(&extraction, on_clash),
    )
    .map_err(|error| shew_library::explain(&error))
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum ConvertResult {
    /// Nothing has happened yet, because these names are already taken.
    Clash {
        names: Vec<String>,
    },
    Done(Conversion),
}

/// Saves copies of designs as PES files. If `originals` is the name of a folder,
/// the designs are then moved into one with that name. Without `on_clash`,
/// nothing happens if any names are already taken.
#[tauri::command(async)]
pub fn convert(
    designs: Vec<PathBuf>,
    folder: PathBuf,
    originals: Option<String>,
    on_clash: Option<OnClash>,
    library: State<Library>,
) -> Result<ConvertResult, String> {
    if let Some(name) = &originals {
        shew_library::check_name(name)?;
    }
    if on_clash.is_none() {
        let names = shew_library::conversion_clashes(&designs, &folder);
        if !names.is_empty() {
            return Ok(ConvertResult::Clash { names });
        }
    }
    // Another program could still take one first.
    let on_clash = on_clash.unwrap_or(OnClash::Refuse);
    let conversion = match originals {
        Some(name) => library.convert_and_move(&designs, &folder, on_clash, &name)?,
        None => Conversion {
            made: library.convert(&designs, &folder, on_clash),
            ..Conversion::default()
        },
    };
    Ok(ConvertResult::Done(conversion))
}

/// Puts back originals that were moved after converting, and moves the new
/// files to the Recycle Bin.
#[tauri::command(async)]
pub fn undo_conversion(
    made: Vec<Move>,
    originals: Vec<Move>,
    new_folders: Vec<PathBuf>,
    library: State<Library>,
) -> ConversionUndone {
    library.undo_conversion(made, originals, &new_folders)
}

/// Zips up chosen designs from sets that match, one zip file for each set. `root`
/// is the folder they were found in.
#[tauri::command(async)]
pub fn zip_extras(
    root: PathBuf,
    sets: Vec<SetToZip>,
    library: State<Library>,
) -> Result<ZipReport, String> {
    library
        .zip_extras(&root, &sets)
        .map_err(|error| shew_library::explain(&error))
}

/// Puts designs back where they were before they were zipped up.
#[tauri::command(async)]
pub fn undo_zip_extras(
    zipped: Vec<ZippedSet>,
    new_folder: Option<PathBuf>,
    library: State<Library>,
) -> ZipsUndone {
    library.undo_zip_extras(zipped, new_folder.as_deref())
}

/// How the current job is getting on.
#[tauri::command]
pub fn progress(library: State<Library>) -> Progress {
    library.progress()
}

/// Stops the current job, which then reports what it had finished.
#[tauri::command]
pub fn cancel(library: State<Library>) {
    library.cancel();
}

/// Tells the interface that the window wasn't closed, because files are being
/// changed.
pub const CLOSE_BLOCKED: &str = "close-blocked";

/// Stops the current job, waits for it to tidy up, and closes.
#[tauri::command(async)]
pub fn stop_and_close(window: WebviewWindow, library: State<Library>) -> Result<(), String> {
    library.cancel();
    while library.is_busy() {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    window.destroy().map_err(|error| error.to_string())
}

/// Reads the designs on screen before the rest of the folder.
#[tauri::command(async)]
pub fn prioritise(paths: HashSet<PathBuf>, library: State<Library>) {
    library.prioritise(&paths);
}

#[tauri::command(async)]
pub fn subfolders(path: PathBuf) -> Result<Vec<Folder>, String> {
    shew_library::subfolders(&path).map_err(|error| explain(&path, &error))
}

/// Whether a folder can be reached at the moment.
#[tauri::command(async)]
pub fn is_there(path: PathBuf) -> bool {
    path.is_dir() || shew_library::is_in_archive(&path)
}

/// Finds a missing folder on other drives. Each has its drive's name.
#[tauri::command(async)]
pub fn find_elsewhere(path: PathBuf, finder: State<PlaceFinder>) -> Vec<Folder> {
    shew_library::find_elsewhere(&path, &finder.find(drives()).folders)
}

/// Which of these folders have no folders inside.
#[tauri::command(async)]
pub fn without_subfolders(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.retain(|path| !shew_library::has_subfolders(path));
    paths
}

/// Where the folder tree starts: the user's own folders, then each drive.
#[tauri::command(async)]
pub fn places(app: AppHandle, finder: State<PlaceFinder>) -> Places {
    let paths = app.path();
    let own = [
        ("Desktop", paths.desktop_dir()),
        ("Documents", paths.document_dir()),
        ("Downloads", paths.download_dir()),
        ("Pictures", paths.picture_dir()),
        ("Home", paths.home_dir()),
    ];
    let own = own.into_iter().filter_map(|(name, path)| {
        Some(Folder {
            name: name.to_owned(),
            path: path.ok()?,
        })
    });
    finder.find(own.chain(drives()).collect())
}

/// Every drive there could be.
#[cfg(windows)]
fn drives() -> Vec<Folder> {
    // A and B are floppy drives, which are slow to check.
    ('C'..='Z')
        .map(|letter| Folder {
            name: format!("Drive {letter}:"),
            path: PathBuf::from(format!("{letter}:\\")),
        })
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

fn explain(path: &Path, error: &io::Error) -> String {
    if shew_library::is_unplugged(path) {
        return "This folder's drive isn't connected. Plug it in, and the folder will open again."
            .to_owned();
    }
    match error.kind() {
        io::ErrorKind::NotFound => {
            "This folder can't be found. It may have been moved, renamed or deleted.".to_owned()
        }
        io::ErrorKind::PermissionDenied => "You don't have permission to open this.".to_owned(),
        _ => format!("Something went wrong opening this folder ({error})."),
    }
}

/// Where thumbnails are kept, or `None` if they only last until the app closes.
pub struct ThumbnailStore {
    pub path: Option<PathBuf>,
    /// Held while some are being removed.
    pub job: Mutex<()>,
}

/// Removes thumbnails until the rest take up no more than `limit` bytes. None of
/// the designs are touched.
#[tauri::command(async)]
pub fn trim_thumbnails(limit: u64, first: RemoveFirst, store: State<ThumbnailStore>) {
    if let Some(path) = &store.path {
        let _job = store.job.lock().unwrap_or_else(PoisonError::into_inner);
        Cache::tidy(path, limit, first);
    }
}

/// How many bytes the thumbnails take up.
#[tauri::command(async)]
pub fn thumbnail_space(store: State<ThumbnailStore>) -> u64 {
    store.path.as_deref().map_or(0, Cache::thumbnail_bytes)
}

/// Notes which designs have just been on screen, so their thumbnails stay.
#[tauri::command(async)]
pub fn viewed(paths: Vec<PathBuf>, library: State<Library>) {
    library.viewed(&paths);
}
