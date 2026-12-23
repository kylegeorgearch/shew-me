//! Finds the colour lists saved beside designs, such as "Rose.rgb" for
//! "Rose.dst".

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

use shew_design::{COLOUR_LISTS, WITHOUT_COLOURS};

use crate::FileStamp;

/// Whether a design of this kind may have a colour list beside it.
pub(crate) fn may_have_one(design: &Path) -> bool {
    known_extension(design, &WITHOUT_COLOURS).is_some()
}

pub(crate) fn is_colour_list(path: &Path) -> bool {
    known_extension(path, &COLOUR_LISTS).is_some()
}

/// The colour lists beside a design, best first. There are none for a design
/// that stores its own colours.
pub(crate) fn beside(design: &Path) -> Vec<(PathBuf, Metadata)> {
    if !may_have_one(design) {
        return Vec::new();
    }
    // Windows and Macs ignore capitals, so this finds "Rose.RGB" too.
    COLOUR_LISTS
        .iter()
        .map(|extension| design.with_extension(extension))
        .filter_map(|path| {
            let metadata = fs::metadata(&path).ok()?;
            metadata.is_file().then_some((path, metadata))
        })
        .collect()
}

/// The colour lists to move, copy or delete along with a design.
pub(crate) fn files_beside(design: &Path) -> Vec<PathBuf> {
    // Anything can have a name ending in ".dst", even a folder.
    if !may_have_one(design) || !design.is_file() {
        return Vec::new();
    }
    beside(design)
        .into_iter()
        // A link could lead anywhere, so it's left alone.
        .filter(|(path, _)| fs::symlink_metadata(path).is_ok_and(|file| file.is_file()))
        .map(|(path, _)| with_real_capitals(path))
        .collect()
}

/// Whether a different kind of design uses the same colour lists, such as
/// "Rose.exp" for "Rose.dst".
pub(crate) fn is_shared(design: &Path) -> bool {
    let own = known_extension(design, &WITHOUT_COLOURS);
    WITHOUT_COLOURS
        .iter()
        .filter(|&&extension| Some(extension) != own)
        .any(|extension| design.with_extension(extension).is_file())
}

/// We looked for "Rose.rgb", but the file may be called "ROSE.RGB".
fn with_real_capitals(path: PathBuf) -> PathBuf {
    let real = path.canonicalize().ok();
    match real.as_deref().and_then(Path::file_name) {
        Some(name) if path.file_name() != Some(name) => path.with_file_name(name),
        _ => path,
    }
}

/// Changes whenever the lists do. The best must come first.
pub(crate) fn stamp<'a>(lists: impl IntoIterator<Item = &'a FileStamp>) -> String {
    lists
        .into_iter()
        .map(|list| {
            let extension = known_extension(&list.path, &COLOUR_LISTS).unwrap_or_default();
            format!("{extension} {} {};", list.size, list.modified)
        })
        .collect()
}

/// Where this kind of list comes in the order of preference.
pub(crate) fn rank(list: &Path) -> Option<usize> {
    let extension = known_extension(list, &COLOUR_LISTS)?;
    COLOUR_LISTS.iter().position(|&known| known == extension)
}

fn known_extension(path: &Path, known: &[&'static str]) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?;
    known
        .iter()
        .copied()
        .find(|known| extension.eq_ignore_ascii_case(known))
}
