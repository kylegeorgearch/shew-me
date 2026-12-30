//! Reads machine embroidery designs into a format-independent model.
//!
//! This library must not depend on Tauri or on the app.

mod brother;
mod colour_list;
mod dst;
mod emd;
mod exp;
mod fingerprint;
mod hus;
mod industrial;
mod janome;
mod look;
mod pcs;
mod pes;
mod reader;
mod render;
mod sewing;
mod shv;
mod unpack;
mod vp3;
mod xxx;

use std::fmt;

pub use colour_list::{COLOUR_LISTS, read_colour_list};
pub use fingerprint::Fingerprint;
pub use look::Look;
pub use pes::{CannotConvert, write_pes};
pub use render::{Image, render};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Such as 0xFF0000 for red.
    pub(crate) fn from_hex(value: u32) -> Self {
        let [_, r, g, b] = value.to_be_bytes();
        Self { r, g, b }
    }
}

/// A position in tenths of a millimetre. `y` increases down the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub(crate) fn moved(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x.saturating_add(dx),
            y: self.y.saturating_add(dy),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Thread {
    pub colour: Rgb,
    pub name: Option<String>,
    pub brand: Option<String>,
    /// The number the brand gives this thread.
    pub code: Option<String>,
}

/// Everything sewn before the machine next stops for a thread change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub thread: Thread,
    /// Continuous lines of sewing. Jumps and trims separate one run from the
    /// next. The first point of a run is where the needle starts, and each
    /// point after it is one stitch.
    pub runs: Vec<Vec<Point>>,
    /// Which runs the thread is cut before, by their place in the list. In
    /// order.
    pub cuts: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Design {
    /// The file format and version, such as "PES 2".
    pub format: String,
    pub name: Option<String>,
    pub blocks: Vec<Block>,
    pub jumps: usize,
    pub trims: usize,
    /// The file ended before the design did, so some of it is missing.
    pub truncated: bool,
    /// False when the file doesn't say what the colours are, so the threads are
    /// only stand-ins.
    pub has_colours: bool,
}

/// The smallest box that contains every stitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    /// Width in tenths of a millimetre.
    pub fn width(&self) -> i64 {
        i64::from(self.max.x) - i64::from(self.min.x)
    }

    /// Height in tenths of a millimetre.
    pub fn height(&self) -> i64 {
        i64::from(self.max.y) - i64::from(self.min.y)
    }
}

impl Design {
    pub fn stitch_count(&self) -> usize {
        self.runs().map(|run| run.len().saturating_sub(1)).sum()
    }

    /// The different threads used, in the order they are first sewn.
    pub fn colours(&self) -> Vec<&Thread> {
        let mut colours: Vec<&Thread> = Vec::new();
        for block in &self.blocks {
            if !colours.contains(&&block.thread) {
                colours.push(&block.thread);
            }
        }
        colours
    }

    /// Replaces stand-in colours with real ones, in the order they are sewn. If
    /// there are too few, the rest stay as stand-ins.
    pub fn use_colours(&mut self, threads: &[Thread]) {
        for (block, thread) in self.blocks.iter_mut().zip(threads) {
            block.thread = thread.clone();
        }
        self.has_colours = threads.len() >= self.blocks.len();
    }

    /// How many times the thread is swapped for a different one. This can be
    /// more than the number of colours, when a design returns to a colour.
    pub fn thread_changes(&self) -> usize {
        self.blocks
            .windows(2)
            .filter(|pair| pair[0].thread != pair[1].thread)
            .count()
    }

    /// `None` when the design has no stitches.
    pub fn bounds(&self) -> Option<Bounds> {
        let mut points = self.runs().flatten();
        let first = *points.next()?;
        let start = Bounds {
            min: first,
            max: first,
        };
        Some(points.fold(start, |bounds, point| Bounds {
            min: Point {
                x: bounds.min.x.min(point.x),
                y: bounds.min.y.min(point.y),
            },
            max: Point {
                x: bounds.max.x.max(point.x),
                y: bounds.max.y.max(point.y),
            },
        }))
    }

    fn runs(&self) -> impl Iterator<Item = &Vec<Point>> {
        self.blocks.iter().flat_map(|block| &block.runs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Not a kind of design file this library can read.
    UnknownFormat,
    /// There's nothing in it, or only zeros.
    Blank,
    /// Recognised, but too damaged to read.
    Damaged(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownFormat => write!(f, "this is not a design file we can read"),
            Error::Blank => write!(f, "the file is blank, so you'll need another copy of it"),
            Error::Damaged(what) => write!(f, "this design file is damaged: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// The file extensions this library can read, in lower case.
pub const EXTENSIONS: [&str; 20] = [
    "pes", "pec", "dst", "hus", "vip", "jef", "jef+", "jpx", "sew", "exp", "vp3", "xxx", "pcs",
    "shv", "emd", "phc", "tap", "t01", "10o", "fxy",
];

/// Those that don't normally store colours, so may have a colour list beside
/// them.
pub const WITHOUT_COLOURS: [&str; 8] = ["dst", "exp", "jpx", "emd", "tap", "t01", "10o", "fxy"];

/// Reads a design, using its file extension if there's nothing inside to say
/// what kind it is.
pub fn read_as(extension: &str, data: &[u8]) -> Result<Design, Error> {
    // Often left behind when copying went wrong.
    if data.iter().all(|&byte| byte == 0) {
        return Err(Error::Blank);
    }
    if pes::matches(data) {
        return pes::read(data);
    }
    if hus::matches(data) {
        return hus::read(data);
    }
    if vp3::matches(data) {
        return vp3::read(data);
    }
    match extension.to_ascii_lowercase().as_str() {
        "jef" | "jef+" => janome::read_jef(data),
        "jpx" => janome::read_jpx(data),
        "sew" => janome::read_sew(data),
        "exp" => exp::read(data),
        "xxx" => xxx::read(data),
        "pcs" => pcs::read(data),
        "shv" => shv::read(data),
        "emd" => emd::read(data),
        "phc" => pes::read_phc(data),
        "tap" => dst::read_without_header("TAP", data),
        "t01" => dst::read_t01(data),
        "10o" => industrial::read_10o(data),
        "fxy" => industrial::read_fxy(data),
        _ if dst::matches(data) => dst::read(data),
        _ => Err(Error::UnknownFormat),
    }
}

/// Reads a design, if its contents are enough to tell what kind it is.
pub fn read(data: &[u8]) -> Result<Design, Error> {
    read_as("", data)
}
