//! Reads a design file into what the app needs to show.

use std::io::{self, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use serde::{Deserialize, Serialize};
use shew_design::{Design, Fingerprint, Look, read_colour_list, render, write_pes};

use crate::{archive, colour_lists};

/// Real designs are far smaller than this.
pub(crate) const MAX_FILE_SIZE: u64 = 64 * 1024 * 1024;

/// A thousand colours fit easily, even with long names.
const MAX_COLOUR_LIST_SIZE: u64 = 256 * 1024;

const THUMBNAIL_SIDE: u32 = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub format: String,
    pub name: Option<String>,
    /// Tenths of a millimetre.
    pub width: i64,
    /// Tenths of a millimetre.
    pub height: i64,
    pub stitches: usize,
    pub jumps: usize,
    pub trims: usize,
    pub thread_changes: usize,
    pub colours: Vec<Colour>,
    /// False when the colours are only stand-ins, because the file has none.
    pub has_colours: bool,
    /// The name of the colour list used, if the colours came from one.
    pub colours_from: Option<String>,
    /// Part of the design is missing from the file.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Colour {
    /// Such as "#ff0000".
    pub hex: String,
    pub name: Option<String>,
    pub brand: Option<String>,
    pub code: Option<String>,
}

/// What came of reading a design.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Outcome {
    Ready { summary: Summary },
    Failed { message: String },
}

impl Outcome {
    /// This may be temporary, so it isn't remembered.
    pub(crate) fn unopened() -> Self {
        Self::Failed {
            message: "this file could not be opened".to_owned(),
        }
    }
}

pub struct Examined {
    pub outcome: Outcome,
    /// A PNG, unless there was nothing to draw.
    pub thumbnail: Option<Vec<u8>>,
    pub fingerprint: Option<Fingerprint>,
}

impl Examined {
    fn failed(message: String) -> Self {
        Self {
            outcome: Outcome::Failed { message },
            thumbnail: None,
            fingerprint: None,
        }
    }
}

/// Reads a design and draws its thumbnail.
///
/// An `Err` means the file could not be opened, which may be temporary. A file
/// that opens but makes no sense is an `Outcome::Failed`.
pub fn examine(path: &Path) -> io::Result<Examined> {
    examine_and(path, |design| {
        render(design, THUMBNAIL_SIDE).and_then(|image| image.to_png())
    })
}

/// Like `examine`, but without the thumbnail, so it's several times faster.
pub(crate) fn look(path: &Path) -> io::Result<Examined> {
    examine_and(path, |_| None)
}

fn examine_and(path: &Path, draw: impl FnOnce(&Design) -> Option<Vec<u8>>) -> io::Result<Examined> {
    let data = match read_file(path, MAX_FILE_SIZE) {
        // Something is wrong with its zip file, which won't change by itself.
        Err(error) if error.kind() == io::ErrorKind::Other && archive::split(path).is_some() => {
            return Ok(Examined::failed(error.to_string()));
        }
        data => data?,
    };
    let examined = protect(|| {
        let (design, colours_from) = parse(path, &data)?;
        Ok(Examined {
            thumbnail: draw(&design),
            fingerprint: Fingerprint::of(&design),
            outcome: Outcome::Ready {
                summary: summarise(&design, colours_from),
            },
        })
    });
    Ok(examined.unwrap_or_else(Examined::failed))
}

/// Draws a design as a PNG with its longest side `side` pixels long. `None`
/// means it can't be read or has nothing to draw.
pub fn picture(path: &Path, side: u32) -> io::Result<Option<Vec<u8>>> {
    let data = read_file(path, MAX_FILE_SIZE)?;
    let picture =
        protect(|| Ok(render(&parse(path, &data)?.0, side).and_then(|image| image.to_png())));
    Ok(picture.ok().flatten())
}

/// What a design looks like without its colours. `None` means it can't be read
/// or has nothing to see.
pub(crate) fn appearance(path: &Path) -> Option<Look> {
    let data = read_file(path, MAX_FILE_SIZE).ok()?;
    protect(|| Ok(Look::of(&parse(path, &data)?.0))).ok()?
}

/// Returns `None` if the file is bigger than `limit`.
pub(crate) fn read_file(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    if let Some((zip, inside)) = archive::split(path) {
        return archive::read(zip, inside, limit);
    }
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    Ok((data.len() as u64 <= limit).then_some(data))
}

/// The design as a PES file, with colours from any list beside it.
pub(crate) fn as_pes(path: &Path) -> io::Result<Vec<u8>> {
    let data = read_file(path, MAX_FILE_SIZE)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    protect(|| {
        let (design, _) = parse(path, &data)?;
        write_pes(&design, &name).map_err(|error| error.to_string())
    })
    .map_err(io::Error::other)
}

/// Also returns the name of the colour list used, if there was one.
fn parse(path: &Path, data: &Option<Vec<u8>>) -> Result<(Design, Option<String>), String> {
    let data = data.as_ref().ok_or("this file is too big to be a design")?;
    let extension = path.extension().and_then(|name| name.to_str());
    let extension = extension.unwrap_or_default();
    let mut design = shew_design::read_as(extension, data).map_err(|error| error.to_string())?;
    let mut colours_from = None;
    if !design.has_colours {
        // Skips any that turn out to be something else.
        let list = colour_lists::beside(path).into_iter().find_map(|list| {
            let path = list.path;
            let data = read_file(&path, MAX_COLOUR_LIST_SIZE).ok()??;
            let threads = read_colour_list(path.extension()?.to_str()?, &data)?;
            Some((path.file_name()?.to_string_lossy().into_owned(), threads))
        });
        if let Some((name, threads)) = list {
            design.use_colours(&threads);
            colours_from = Some(name);
        }
    }
    Ok((design, colours_from))
}

/// The parser should never panic, but if it does, only this design is lost.
fn protect<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("something went wrong reading this design".to_owned()))
}

fn summarise(design: &Design, colours_from: Option<String>) -> Summary {
    let (width, height) = design
        .bounds()
        .map_or((0, 0), |bounds| (bounds.width(), bounds.height()));
    let colours = design
        .colours()
        .into_iter()
        .map(|thread| Colour {
            hex: format!(
                "#{:02x}{:02x}{:02x}",
                thread.colour.r, thread.colour.g, thread.colour.b
            ),
            name: thread.name.clone(),
            brand: thread.brand.clone(),
            code: thread.code.clone(),
        })
        .collect();
    Summary {
        format: design.format.clone(),
        name: design.name.clone(),
        width,
        height,
        stitches: design.stitch_count(),
        jumps: design.jumps,
        trims: design.trims,
        thread_changes: design.thread_changes(),
        colours,
        has_colours: design.has_colours,
        colours_from,
        truncated: design.truncated,
    }
}
