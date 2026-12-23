//! Reads a design file into what the app needs to show.

use std::io::{self, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use serde::{Deserialize, Serialize};
use shew_design::{Design, Fingerprint, render};

/// Real designs are far smaller than this.
const MAX_FILE_SIZE: u64 = 64 * 1024 * 1024;

const THUMBNAIL_SIDE: u32 = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Part of the design is missing from the file.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colour {
    /// Such as "#ff0000".
    pub hex: String,
    pub name: Option<String>,
    pub brand: Option<String>,
    pub code: Option<String>,
}

/// What came of reading a design.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Outcome {
    Ready { summary: Summary },
    Failed { message: String },
}

pub struct Examined {
    pub outcome: Outcome,
    /// A PNG, unless there was nothing to draw.
    pub thumbnail: Option<Vec<u8>>,
    pub fingerprint: Option<Fingerprint>,
}

/// Reads a design and draws its thumbnail.
///
/// An `Err` means the file could not be opened, which may be temporary. A file
/// that opens but makes no sense is an `Outcome::Failed`.
pub fn examine(path: &Path) -> io::Result<Examined> {
    let data = read_file(path)?;
    let examined = protect(|| {
        let design = parse(&data)?;
        Ok(Examined {
            thumbnail: render(&design, THUMBNAIL_SIDE).and_then(|image| image.to_png()),
            fingerprint: Fingerprint::of(&design),
            outcome: Outcome::Ready {
                summary: summarise(&design),
            },
        })
    });
    Ok(examined.unwrap_or_else(|message| Examined {
        outcome: Outcome::Failed { message },
        thumbnail: None,
        fingerprint: None,
    }))
}

/// Draws a design as a PNG with its longest side `side` pixels long. `None`
/// means it can't be read or has nothing to draw.
pub fn picture(path: &Path, side: u32) -> io::Result<Option<Vec<u8>>> {
    let data = read_file(path)?;
    let picture = protect(|| Ok(render(&parse(&data)?, side).and_then(|image| image.to_png())));
    Ok(picture.ok().flatten())
}

/// Returns `None` if the file is too big to be a design.
fn read_file(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE_SIZE + 1)
        .read_to_end(&mut data)?;
    Ok((data.len() as u64 <= MAX_FILE_SIZE).then_some(data))
}

fn parse(data: &Option<Vec<u8>>) -> Result<Design, String> {
    let data = data.as_ref().ok_or("this file is too big to be a design")?;
    shew_design::read(data).map_err(|error| error.to_string())
}

/// The parser should never panic, but if it does, only this design is lost.
fn protect<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("something went wrong reading this design".to_owned()))
}

fn summarise(design: &Design) -> Summary {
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
        truncated: design.truncated,
    }
}
