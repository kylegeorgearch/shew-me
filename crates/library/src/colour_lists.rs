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
