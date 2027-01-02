//! Decides what each kind of file is.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use shew_design::{EXTENSIONS, Error};

use crate::{colour_lists, leftovers};

/// How careful to be about removing something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Group {
    /// Made by a computer or a web browser for itself.
    Safe,
    /// Someone may have saved it on purpose, or it came with a design.
    MaybeWanted,
    /// Could be an old way of packing designs, or something harmful.
    Program,
    Unknown,
}

/// Sewing files that can't be read yet, but must never be called clutter.
const OTHER_SEWING: [&str; 41] = [
    "art", "blf", "can", "cnd", "csd", "dgt", "dsb", "dsz", "edt", "emb", "eof", "eox", "esd",
    "fcm", "gnc", "inb", "iqp", "krz", "ksm", "max", "mhv", "mit", "oef", "ofm", "pat", "pel",
    "pem", "phv", "pmf", "pof", "pre", "pxf", "stx", "thr", "u01", "vf3", "vf4", "vp4", "wcn",
    "xpd", "zhs",
];

/// Endings from sewing programs that are often on ordinary pictures.
const OFTEN_PICTURES: [&str; 2] = ["dgt", "wcn"];

/// These may hold designs.
const ARCHIVES: [&str; 12] = [
    "7z", "ace", "arj", "bz2", "cab", "gz", "lha", "lzh", "rar", "tar", "tgz", "zip",
];

const SAFE: [&str; 17] = [
    "crdownload",
    "css",
    "download",
    "ds_store",
    "htm",
    "html",
    "ico",
    "ini",
    "jbf",
    "js",
    "lnk",
    "partial",
    "plist",
    "tmp",
    "url",
    "webloc",
    "xml",
];

const MAYBE_WANTED: [&str; 44] = [
    "avi", "bak", "bmc", "bmp", "cdr", "csv", "doc", "docx", "eml", "eps", "gif", "heic", "jpeg",
    "jpg", "m4v", "mht", "mov", "mp3", "mp4", "mpg", "msg", "odt", "otf", "pdf", "png", "ppt",
    "pptx", "psd", "psp", "pub", "rtf", "svg", "tif", "tiff", "ttf", "txt", "wav", "webp", "wmf",
    "wmv", "wps", "wri", "xls", "xlsx",
];

const PROGRAMS: [&str; 9] = [
    "bat", "cmd", "com", "exe", "jar", "msi", "pif", "scr", "vbs",
];

/// Colour lists whose design isn't beside them.
pub(super) const LOST_COLOURS: &str = "colour list";

/// Hidden files that Macs leave beside others, such as "._Rose.pes".
pub(super) const MAC_NOTES: &str = "mac notes";

pub(super) const NO_EXTENSION: &str = "";

/// What a file is, or `None` if it must never be offered for removal. Files are
/// only opened when the name isn't enough. `designs` are those in the same folder.
pub(super) fn kind_of(path: &Path, designs: &Designs) -> Option<(String, Group)> {
    // A name that isn't valid text can't be shown properly, so leave it.
    let name = path.file_name()?.to_str()?;
    if leftovers::is_leftover(name) {
        return None;
    }
    if name.starts_with("._") {
        // Never go by the name alone, as the rest of it says it's a design.
        let is_note = start_of(path)?.starts_with(&[0x00, 0x05, 0x16, 0x07]);
        return is_note.then(|| (MAC_NOTES.to_owned(), Group::Safe));
    }
    if name.eq_ignore_ascii_case("thumbs.db") {
        return Some(("thumbs.db".to_owned(), Group::Safe));
    }
    if name.eq_ignore_ascii_case(".ds_store") {
        return Some(("ds_store".to_owned(), Group::Safe));
    }
    let extension = Path::new(name).extension().and_then(OsStr::to_str);
    let extension = extension.unwrap_or(NO_EXTENSION).to_lowercase();
    let is_in = |list: &[&str]| list.contains(&extension.as_str());
    if is_in(&OFTEN_PICTURES) {
        return is_picture(path).then_some((extension, Group::MaybeWanted));
    }
    if is_in(&EXTENSIONS) || is_in(&OTHER_SEWING) || is_in(&ARCHIVES) {
        return None;
    }
    if colour_lists::is_colour_list(path) {
        return (!designs.has(path)).then(|| (LOST_COLOURS.to_owned(), Group::MaybeWanted));
    }
    let group = if is_in(&SAFE) {
        Group::Safe
    } else if is_in(&MAYBE_WANTED) {
        Group::MaybeWanted
    } else if is_in(&PROGRAMS) {
        Group::Program
    } else if may_be_wanted_inside(path) {
        return None;
    } else {
        Group::Unknown
    };
    Some((extension, group))
}

/// Whether a file was made by a computer for itself, so that a folder with
/// nothing else in it may as well be empty.
pub(super) fn is_junk(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    match name.to_lowercase().as_str() {
        "thumbs.db" | ".ds_store" => true,
        "desktop.ini" => !marks_special_folder(path),
        name if name.starts_with("._") => {
            kind_of(path, &Designs(HashSet::new())).is_some_and(|(kind, _)| kind == MAC_NOTES)
        }
        _ => false,
    }
}

/// Whether a `desktop.ini` file is from a folder that belongs to Windows, such as
/// Saved Pictures. Assumes so if it can't be opened.
fn marks_special_folder(path: &Path) -> bool {
    let Some(mut start) = start_of(path) else {
        return true;
    };
    // Usually has two bytes for each letter, and one of them is zero.
    start.retain(|&byte| byte != 0);
    let text = String::from_utf8_lossy(&start).to_lowercase();
    text.contains("localizedresourcename") || text.contains("clsid")
}

/// The names of the sewing files in a folder, without their extensions, to match
/// colour lists with. Windows ignores capitals, so these are all lowercase.
pub(super) struct Designs(HashSet<String>);

impl Designs {
    pub fn among(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let is_sewing = |path: &PathBuf| {
            path.extension().is_some_and(|extension| {
                let extension = lowercase(extension);
                EXTENSIONS.contains(&extension.as_str())
                    || OTHER_SEWING.contains(&extension.as_str())
            })
        };
        let designs = paths.into_iter().filter(is_sewing);
        Self(
            designs
                .map(|path| colour_lists::shared_name(&path))
                .collect(),
        )
    }

    /// `None` if the folder can't be read.
    pub fn beside(path: &Path) -> Option<Self> {
        let entries = std::fs::read_dir(path.parent()?).ok()?;
        let paths = entries.map(|entry| Some(entry.ok()?.path()));
        Some(Self::among(paths.collect::<Option<Vec<_>>>()?))
    }

    fn has(&self, list: &Path) -> bool {
        self.0.contains(&colour_lists::shared_name(list))
    }
}

fn lowercase(text: &OsStr) -> String {
    text.to_string_lossy().to_lowercase()
}

/// Whether a file with an unfamiliar name is really a design or an archive,
/// such as "Rose no.7". Assumes so if it can't be opened.
fn may_be_wanted_inside(path: &Path) -> bool {
    let Some(start) = start_of(path) else {
        return true;
    };
    let is_known = [
        &b"PK\x03\x04"[..],
        b"Rar!",
        b"7z\xBC\xAF",
        b"MSCF",
        // The start of a DST file, even a damaged one.
        b"LA:",
    ]
    .iter()
    .any(|mark| start.starts_with(mark));
    // Anything else means that it looked like a design.
    let design = shew_design::read(&start);
    is_known || !matches!(design, Err(Error::UnknownFormat | Error::Blank))
}

/// Whether what's in a file is a PNG or a bitmap, whatever it's called.
fn is_picture(path: &Path) -> bool {
    start_of(path).is_some_and(|start| {
        // "BM" alone could be anything, but then come the size and four zeros.
        let is_bitmap = start.starts_with(b"BM") && start.get(6..10) == Some(&[0; 4]);
        is_bitmap || start.starts_with(b"\x89PNG\r\n\x1A\n")
    })
}

fn start_of(path: &Path) -> Option<Vec<u8>> {
    let mut start = Vec::new();
    let file = File::open(path).ok()?;
    file.take(1024).read_to_end(&mut start).ok()?;
    Some(start)
}
