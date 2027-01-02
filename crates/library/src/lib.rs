//! Finds designs on disk and remembers what is in them.
//!
//! This library must not depend on Tauri, so it can be tested without the app.

mod archive;
mod browse;
mod cache;
mod clutter;
mod colour_lists;
mod convert;
mod count;
mod drives;
mod duplicates;
mod examine;
mod extract;
mod failure;
mod leftovers;
mod library;
mod moving;
mod naming;
mod places;
mod recycling;
mod scan;
mod search;
mod task;
mod zip_extras;

pub use archive::{archive_of, is_in_archive};
pub use browse::{
    Contents, Folder, has_subfolders, is_design, is_safe_to_open, list, subfolders, trail,
};
pub use cache::{Cache, RemoveFirst};
pub use clutter::{CleanReport, ClutterFile, ClutterKind, ClutterProgress, Group};
pub use convert::{Conversion, ConversionUndone, conversion_clashes};
pub use count::FolderCount;
pub use drives::{drive_size, find_elsewhere, is_unplugged};
pub use duplicates::{Duplicates, DuplicatesProgress, Sameness, Totals};
pub use examine::{Colour, Examined, Outcome, Summary, examine, picture};
pub use extract::{Extraction, extraction_clashes};
pub use failure::{Failure, explain};
pub use library::Library;
pub use moving::{Move, MoveReport, OnClash, clashes, plan, plan_copy};
pub use naming::{check_name, create_folder};
pub use places::{PlaceFinder, Places};
pub use recycling::DeleteReport;
pub use scan::{Found, ScanProgress};
pub use search::Query;
pub use task::Progress;
pub use zip_extras::{SetToZip, ZipReport, ZippedSet, ZipsUndone};

use std::fs::Metadata;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

/// A file as it was when we looked. If the size or time differ later, the file
/// has changed and must be read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    pub path: PathBuf,
    pub size: u64,
    /// Milliseconds since 1970.
    pub modified: i64,
    /// Changes when the design's colour lists do. Empty if it has none.
    pub colours: String,
}

impl FileStamp {
    /// Leaves out any colour lists.
    pub(crate) fn new(path: PathBuf, metadata: &Metadata) -> Self {
        Self {
            path,
            size: metadata.len(),
            modified: modified(metadata),
            colours: String::new(),
        }
    }

    pub fn of(path: impl Into<PathBuf>) -> std::io::Result<Self> {
        let path = path.into();
        let colours = colour_lists::stamp(&colour_lists::beside(&path));
        let stamp = match archive::split(&path) {
            Some((zip, inside)) => archive::stamp_of(zip, inside)?,
            None => {
                let metadata = std::fs::metadata(&path)?;
                Self::new(path, &metadata)
            }
        };
        Ok(Self { colours, ..stamp })
    }
}

/// In milliseconds since 1970, or 0 if it isn't known.
pub(crate) fn modified(metadata: &Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|age| i64::try_from(age.as_millis()).ok())
        .unwrap_or(0)
}
