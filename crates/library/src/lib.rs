//! Finds designs on disk and remembers what is in them.
//!
//! This library must not depend on Tauri, so it can be tested without the app.

mod archive;
mod browse;
mod cache;
mod clutter;
mod colour_lists;
mod drives;
mod duplicates;
mod examine;
mod leftovers;
mod library;
mod moving;
mod naming;
mod recycling;
mod scan;
mod search;

pub use archive::{archive_of, is_in_archive};
pub use browse::{Contents, Folder, has_subfolders, is_design, list, subfolders, trail};
pub use cache::Cache;
pub use clutter::{CleanReport, ClutterFile, ClutterKind, ClutterProgress, Group};
pub use drives::{drive_size, find_elsewhere, is_unplugged};
pub use duplicates::{Duplicates, Sameness, Totals};
pub use examine::{Colour, Examined, Outcome, Summary, examine, picture};
pub use library::Library;
pub use moving::explain;
pub use moving::{
    Extraction, Failure, Move, MoveReport, OnClash, Progress, clashes, conversion_clashes,
    extraction_clashes, plan, plan_copy,
};
pub use naming::{check_name, create_folder};
pub use recycling::DeleteReport;
pub use scan::{Found, ScanProgress};
pub use search::Query;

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
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .and_then(|age| i64::try_from(age.as_millis()).ok())
            .unwrap_or(0);
        Self {
            path,
            size: metadata.len(),
            modified,
            colours: String::new(),
        }
    }

    pub fn of(path: impl Into<PathBuf>) -> std::io::Result<Self> {
        let path = path.into();
        if let Some((zip, inside)) = archive::split(&path) {
            let mut stamp = archive::stamp_of(zip, inside)?;
            if colour_lists::may_have_one(&path) {
                stamp.colours = colour_lists::stamp(&archive::colour_lists_beside(zip, inside));
            }
            return Ok(stamp);
        }
        let metadata = std::fs::metadata(&path)?;
        let lists: Vec<Self> = colour_lists::beside(&path)
            .into_iter()
            .map(|(path, metadata)| Self::new(path, &metadata))
            .collect();
        Ok(Self {
            colours: colour_lists::stamp(&lists),
            ..Self::new(path, &metadata)
        })
    }
}
