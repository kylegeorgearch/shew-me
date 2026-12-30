//! PES, the Brother and Babylock format.
//!
//! A PES file holds the design twice: once as editable shapes, and once as a
//! "PEC" section with the exact stitches for the machine. Every version has the
//! PEC section, so stitches come from there. Its colours are numbers in a fixed
//! palette. Version 5 onwards also lists the real threads in the header, which
//! we prefer when they can be read. The machine's stitches may be turned on their
//! side, which `orientation` puts right.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

mod orientation;
mod writer;

pub use writer::{CannotConvert, write_pes};

use crate::reader::{Reader, clean_text};
use crate::{Block, Design, Error, Point, Rgb, Thread, brother};

const NAME: usize = 3;
const NAME_LENGTH: usize = 16;
const COLOUR_COUNT: usize = 48;
const SIZE: usize = 520;
const STITCHES: usize = 528;

const PHC_COLOURS: usize = 0x4D;

const LONG: u8 = 0x80;
const TRIM: u8 = 0x20;
const JUMP: u8 = 0x10;

pub(crate) fn matches(data: &[u8]) -> bool {
    data.starts_with(b"#PES") || data.starts_with(b"#PEC")
}

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    let version = data
        .get(4..8)
        .and_then(|digits| std::str::from_utf8(digits).ok())
        .and_then(|digits| digits.parse::<u16>().ok())
        .ok_or(Error::Damaged("the version is missing"))?;

    if data.starts_with(b"#PEC") {
        return read_pec(data, 8, "PEC".to_owned(), Header::default());
    }

    let start = Reader::at(data, 8)
        .u32()
        .and_then(|start| usize::try_from(start).ok())
        .ok_or(Error::Damaged("the header is incomplete"))?;
    let format = match (version / 10, version % 10) {
        // The first version is written 0001, not 0010.
        (0, _) => "PES 1".to_owned(),
        (major, 0) => format!("PES {major}"),
        (major, minor) => format!("PES {major}.{minor}"),
    };
    read_pec(data, start, format, read_header(data, version))
}

#[derive(Default)]
struct Header {
    name: Option<String>,
    threads: Vec<Thread>,
}

/// Reads the optional details in newer headers. Anything unreadable is left
/// out, because the design can still be shown without it.
fn read_header(data: &[u8], version: u16) -> Header {
    let mut header = Header::default();
    if version >= 40 {
        let mut reader = Reader::at(data, 16);
        header.name = reader.text().flatten();
        // Category, author, keywords and comments.
        let details = (0..4).try_for_each(|_| reader.text().map(|_| ()));
        if details.is_some() {
            header.threads = read_threads(&mut reader, version).unwrap_or_default();
        }
    }
    header
}

fn read_threads(reader: &mut Reader, version: u16) -> Option<Vec<Thread>> {
    let (before_image, after_image) = match version {
        50..=59 => (24, 24),
        60..=79 => (36, 24),
        80..=89 => (38, 26),
        90..=99 => (30, 34),
        100..=109 => (38, 34),
        _ => return None,
    };
    if version >= 90 {
        reader.skip(14)?;
        reader.text()?; // Hoop name
    }
    reader.skip(before_image)?;
    reader.text()?; // Image file
    reader.skip(after_image)?;

    // Custom fills, motifs and feather patterns come before the threads, and
    // their layout is not known. Without them the threads come next.
    for _ in 0..3 {
        if reader.u16()? != 0 {
            return None;
        }
    }

    let count = reader.u16()?;
    // Not `with_capacity(count)`: the count cannot be trusted.
    let mut threads = Vec::new();
    for _ in 0..count {
        let code = reader.text()?;
        let rgb = reader.bytes(3)?;
        let colour = Rgb {
            r: rgb[0],
            g: rgb[1],
            b: rgb[2],
        };
        reader.skip(5)?;
        threads.push(Thread {
            colour,
            code,
            name: reader.text()?,
            brand: reader.text()?,
        });
        reader.text()?; // Chart
    }
    Some(threads)
}

fn read_pec(data: &[u8], start: usize, format: String, header: Header) -> Result<Design, Error> {
    let pec = data
        .get(start..)
        .filter(|pec| pec.len() > STITCHES)
        .ok_or(Error::Damaged("the stitches are missing"))?;

    let palette = read_palette(pec);
    let threads = assign_threads(palette, header.threads);
    let stitches = read_stitches(&pec[STITCHES..]);

    let mut blocks = colour_blocks(stitches.blocks, &threads);

    let mut size = Reader::at(pec, SIZE);
    if let (Some(width), Some(height)) = (size.u16(), size.u16()) {
        let size = orientation::Size {
            width: i32::from(width),
            height: i32::from(height),
        };
        orientation::make_upright(&mut blocks, &data[..start], size);
    }

    Ok(Design {
        format,
        name: header
            .name
            .or_else(|| clean_text(&pec[NAME..NAME + NAME_LENGTH])),
        blocks,
        jumps: stitches.jumps,
        trims: stitches.trims,
        truncated: stitches.end != End::Whole,
        has_colours: true,
    })
}

fn colour_blocks(blocks: Vec<Sewn>, threads: &[Thread]) -> Vec<Block> {
    blocks
        .into_iter()
        .enumerate()
        .map(|(index, sewn)| Block {
            // Blocks can outnumber the listed colours in a damaged file.
            thread: threads
                .get(index)
                .cloned()
                .unwrap_or_else(|| brother::thread(0)),
            runs: sewn.runs,
            cuts: sewn.cuts,
        })
        .filter(|block| !block.runs.is_empty())
        .collect()
}

/// PHC, another Brother format, with the same stitches in a different wrapper.
/// It's only recognised by its file extension.
pub(crate) fn read_phc(data: &[u8]) -> Result<Design, Error> {
    let mut reader = Reader::at(data, PHC_COLOURS);
    let threads: Vec<Thread> = reader
        .u16()
        .filter(|&count| count <= 256)
        .and_then(|count| reader.bytes(usize::from(count)))
        .ok_or(Error::UnknownFormat)?
        .iter()
        .map(|&number| brother::thread(number))
        .collect();
    let start = find_phc_stitches(data).ok_or(Error::Damaged("the stitches are missing"))?;
    let stitches = read_stitches(data.get(start..).unwrap_or_default());
    Ok(Design {
        format: "PHC".to_owned(),
        name: None,
        blocks: colour_blocks(stitches.blocks, &threads),
        jumps: stitches.jumps,
        trims: stitches.trims,
        // Some whole files have only half of the end marker.
        truncated: stitches.end == End::Missing,
        has_colours: true,
    })
}

/// Several sections come first, each starting with its length.
fn find_phc_stitches(data: &[u8]) -> Option<usize> {
    let extra = Reader::at(data, 0x2B).u8()?;
    let offset = Reader::at(data, 0x30).u16()?;
    let mut place = usize::from(offset) + usize::from(extra);
    place += 2 + usize::from(Reader::at(data, place).u16()?);
    let length = usize::try_from(Reader::at(data, place).u32()?).ok()?;
    place = place.checked_add(4)?.checked_add(length)?.checked_add(10)?;
    let colours = usize::from(Reader::at(data, place).u8()?);
    Some(place + 1 + colours + 0x1D)
}

/// The palette number of each block. The count is stored as one less than the
/// real number, so 255 means none.
fn read_palette(pec: &[u8]) -> &[u8] {
    let count = usize::from(pec[COLOUR_COUNT].wrapping_add(1));
    &pec[COLOUR_COUNT + 1..COLOUR_COUNT + 1 + count]
}

/// Works out the thread for each block. The header lists either one thread for
/// each block, or one for each different colour.
fn assign_threads(palette: &[u8], listed: Vec<Thread>) -> Vec<Thread> {
    if listed.is_empty() {
        return palette.iter().map(|&n| brother::thread(n)).collect();
    }
    if listed.len() >= palette.len() {
        return listed;
    }
    let mut listed = listed.into_iter();
    let mut known: Vec<(u8, Thread)> = Vec::new();
    palette
        .iter()
        .map(|&number| {
            if let Some((_, thread)) = known.iter().find(|(n, _)| *n == number) {
                return thread.clone();
            }
            let thread = listed.next().unwrap_or_else(|| brother::thread(number));
            known.push((number, thread.clone()));
            thread
        })
        .collect()
}

/// What is sewn in one block. See `Block`.
#[derive(Default)]
struct Sewn {
    runs: Vec<Vec<Point>>,
    cuts: Vec<usize>,
}

struct Stitches {
    /// Includes blocks where nothing is sewn.
    blocks: Vec<Sewn>,
    jumps: usize,
    trims: usize,
    end: End,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Whole,
    /// Every stitch is there, but nothing that should come after them.
    Half,
    Missing,
}

fn read_stitches(data: &[u8]) -> Stitches {
    let mut reader = Reader::at(data, 0);
    let mut result = Stitches {
        blocks: Vec::new(),
        jumps: 0,
        trims: 0,
        end: End::Whole,
    };
    let mut sewn = Sewn::default();
    // The thread has been cut since the last stitch.
    let mut is_cut = false;
    let mut run: Vec<Point> = Vec::new();
    let mut needle = Point::default();

    loop {
        let Some(command) = read_command(&mut reader) else {
            result.end = End::Missing;
            break;
        };
        match command {
            Command::End => break,
            Command::HalfEnd => {
                result.end = End::Half;
                break;
            }
            Command::Stitch(dx, dy) => {
                if run.is_empty() {
                    if std::mem::take(&mut is_cut) {
                        sewn.cuts.push(sewn.runs.len());
                    }
                    run.push(needle);
                }
                needle = needle.moved(dx, dy);
                run.push(needle);
            }
            Command::Jump(dx, dy) | Command::Trim(dx, dy) => {
                if matches!(command, Command::Trim(..)) {
                    result.trims += 1;
                    is_cut = true;
                } else {
                    result.jumps += 1;
                }
                needle = needle.moved(dx, dy);
                if !run.is_empty() {
                    sewn.runs.push(std::mem::take(&mut run));
                }
            }
            Command::ColourChange => {
                if !run.is_empty() {
                    sewn.runs.push(std::mem::take(&mut run));
                }
                result.blocks.push(std::mem::take(&mut sewn));
                // Changing the thread cuts it anyway.
                is_cut = false;
            }
        }
    }
    if !run.is_empty() {
        sewn.runs.push(run);
    }
    result.blocks.push(sewn);
    result
}

enum Command {
    Stitch(i32, i32),
    Jump(i32, i32),
    Trim(i32, i32),
    ColourChange,
    End,
    /// The file stops halfway through the end marker.
    HalfEnd,
}

fn read_command(reader: &mut Reader) -> Option<Command> {
    let first = reader.u8()?;
    let Some(second) = reader.u8() else {
        // No step can start like this, as it would be both a jump and a trim.
        return (first == 0xFF).then_some(Command::HalfEnd);
    };
    match (first, second) {
        (0xFF, 0x00) => return Some(Command::End),
        (0xFE, 0xB0) => {
            reader.skip(1)?;
            return Some(Command::ColourChange);
        }
        _ => {}
    }

    // Each distance is one byte, or two when it is long. Only long distances
    // have room for the jump and trim flags.
    let mut flags = 0;
    let (dx, second) = if first & LONG != 0 {
        flags |= first;
        (long_distance(first, second), reader.u8()?)
    } else {
        (short_distance(first), second)
    };
    let dy = if second & LONG != 0 {
        flags |= second;
        long_distance(second, reader.u8()?)
    } else {
        short_distance(second)
    };

    Some(if flags & JUMP != 0 {
        Command::Jump(dx, dy)
    } else if flags & TRIM != 0 {
        Command::Trim(dx, dy)
    } else {
        Command::Stitch(dx, dy)
    })
}

/// A signed 7-bit number.
fn short_distance(byte: u8) -> i32 {
    let value = i32::from(byte);
    if value > 63 { value - 128 } else { value }
}

/// A signed 12-bit number, with its top four bits in the first byte.
fn long_distance(high: u8, low: u8) -> i32 {
    let value = i32::from(high & 0x0F) << 8 | i32::from(low);
    if value > 0x7FF { value - 0x1000 } else { value }
}
