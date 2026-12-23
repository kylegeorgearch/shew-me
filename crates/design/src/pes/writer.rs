//! Writes PES files.
//!
//! These are version 1, which every machine and program that knows PES can
//! read. It has no room for real thread colours, only numbers from the Brother
//! palette. Like other PES files, each has the design twice: once for editing,
//! and once as exact stitches for the machine.
//!
//! The layout follows pyembroidery's writer (see THIRD_PARTY.md), and has been
//! compared with real files.

use super::{JUMP, LONG, TRIM};
use crate::{Block, Bounds, Design, Point, brother};

/// Lengths are stored in 12 bits, with a sign.
const LONGEST: i32 = 2047;

/// Positions in the editable copy are stored in 16 bits, with a sign.
const LARGEST: i64 = 30_000;

/// The number of blocks is stored in a byte, and 255 means none.
const MAX_BLOCKS: usize = 254;

/// The editable copy stores the length of each piece in 16 bits.
const MAX_PIECE: usize = 60_000;

const ICON_WIDTH: usize = 48;
const ICON_HEIGHT: usize = 38;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CannotConvert {
    Incomplete,
    Empty,
    TooManyChanges,
    TooLarge,
    StitchTooLong,
    /// It was written, but reading it back gave something different.
    Different,
}

impl std::fmt::Display for CannotConvert {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::Incomplete => "part of the design is missing from the file",
            Self::Empty => "it has no stitches",
            Self::TooManyChanges => "it has more thread changes than a PES file can hold",
            Self::TooLarge => "it's too large for a PES file",
            Self::StitchTooLong => "it has a stitch that's too long for a PES file",
            Self::Different => "the new file didn't match the original",
        })
    }
}

impl std::error::Error for CannotConvert {}

/// Turns a design into a PES file. The result has been read back, and has the
/// same stitches, size and number of colours. `label` is shown on some machines.
///
/// The colours themselves become the closest ones in the Brother palette.
pub fn write_pes(design: &Design, label: &str) -> Result<Vec<u8>, CannotConvert> {
    if design.truncated {
        return Err(CannotConvert::Incomplete);
    }
    let (blocks, size) = prepare(design)?;
    let colours = brother::closest(&blocks.iter().map(|b| &b.thread).collect::<Vec<_>>());

    let mut file = b"#PES0001".to_vec();
    let start_place = file.len();
    file.extend([0; 4]);
    shorts(&mut file, [1, 1, 1]); // Scale to fit, large hoop, one object.
    shorts(&mut file, [-1, 0]); // More follows.
    write_editable(&mut file, &blocks, &colours, size);
    let start = file.len() as u32;
    file[start_place..start_place + 4].copy_from_slice(&start.to_le_bytes());
    write_machine_part(&mut file, &blocks, &colours, size, label)?;

    match super::read(&file) {
        Ok(copy) if is_same(&copy, &blocks, design) => Ok(file),
        _ => Err(CannotConvert::Different),
    }
}

/// Moves the design so its top left is at zero, and leaves out anything that
/// doesn't sew.
fn prepare(design: &Design) -> Result<(Vec<Block>, Point), CannotConvert> {
    let Bounds { min, max } = design.bounds().ok_or(CannotConvert::Empty)?;
    let bounds = Bounds { min, max };
    if bounds.width() > LARGEST || bounds.height() > LARGEST {
        return Err(CannotConvert::TooLarge);
    }
    let mut blocks = design.blocks.clone();
    for point in blocks.iter_mut().flat_map(|b| &mut b.runs).flatten() {
        *point = Point {
            x: point.x - min.x,
            y: point.y - min.y,
        };
    }
    blocks.retain(|block| !block.runs.is_empty());
    if blocks.is_empty() {
        return Err(CannotConvert::Empty);
    }
    if blocks.len() > MAX_BLOCKS {
        return Err(CannotConvert::TooManyChanges);
    }
    let size = Point {
        x: max.x - min.x,
        y: max.y - min.y,
    };
    Ok((blocks, size))
}

fn is_same(copy: &Design, blocks: &[Block], original: &Design) -> bool {
    let is_sewn_the_same = copy.blocks.len() == blocks.len()
        && copy
            .blocks
            .iter()
            .zip(blocks)
            .all(|(a, b)| a.runs == b.runs && a.cuts == b.cuts);
    let colours = original.colours().len();
    let has_colours = copy.colours().len() == colours || colours > brother::USUAL;
    is_sewn_the_same && has_colours && !copy.truncated
}

fn write_editable(file: &mut Vec<u8>, blocks: &[Block], colours: &[u8], size: Point) {
    name(file, "CEmbOne");
    // In the middle of a 130 by 180 mm hoop, with a margin around it.
    let left = 350 + (1300 - size.x) / 2;
    let top = 100 + (1800 - size.y) / 2;
    let edges = [left, top, left + size.x, top + size.y];
    shorts(file, edges);
    shorts(file, edges);
    let bottom_left = [left as f32, (top + size.y) as f32];
    for number in [1.0, 0.0, 0.0, 1.0].into_iter().chain(bottom_left) {
        file.extend(f32::to_le_bytes(number));
    }
    shorts(file, [1, 0, 0, size.x, size.y, 0, 0, 0, 0]);
    let count_place = file.len();
    shorts(file, [0]);
    shorts(file, [-1, 0]); // More follows.

    name(file, "CSewSeg");
    let mut count = 0;
    let mut changes = Vec::new();
    let mut needle = Point::default();
    let mut write = |file: &mut Vec<u8>, is_jump: bool, colour: u8, points: &[Point]| {
        if count > 0 {
            file.extend(0x8003_u16.to_le_bytes());
        }
        if changes.last().is_none_or(|&(_, last)| last != colour) {
            changes.push((count, colour));
        }
        shorts(file, [i32::from(is_jump), i32::from(colour)]);
        file.extend((points.len() as u16).to_le_bytes());
        for point in points {
            // Heights are measured up from the bottom, as negative numbers.
            shorts(file, [point.x, point.y - size.y]);
        }
        count += 1;
    };
    for (block, &colour) in blocks.iter().zip(colours) {
        for run in &block.runs {
            write(file, true, colour, &[needle, run[0]]);
            for piece in run.chunks(MAX_PIECE) {
                write(file, false, colour, piece);
            }
            needle = run[run.len() - 1];
        }
    }
    // Only a guide, so it doesn't matter if a huge design has too many to fit.
    file[count_place..count_place + 2].copy_from_slice(&(count as u16).to_le_bytes());
    file.extend((changes.len() as u16).to_le_bytes());
    for (place, colour) in changes {
        file.extend((place as u16).to_le_bytes());
        shorts(file, [i32::from(colour)]);
    }
    shorts(file, [0, 0]); // Nothing follows.
}

fn write_machine_part(
    file: &mut Vec<u8>,
    blocks: &[Block],
    colours: &[u8],
    size: Point,
    label: &str,
) -> Result<(), CannotConvert> {
    let start = file.len();
    let label: String = label
        .chars()
        .map(|c| if (' '..='~').contains(&c) { c } else { '_' })
        .take(super::NAME_LENGTH)
        .collect();
    file.extend(format!("LA:{label:<16}\r").bytes());
    file.resize(start + 32, b' ');
    file.extend([0xFF, 0x00, (ICON_WIDTH / 8) as u8, ICON_HEIGHT as u8]);
    file.resize(start + super::COLOUR_COUNT, b' ');
    file.push((colours.len() - 1) as u8);
    file.extend(colours);
    file.resize(start + 512, b' ');

    let stitches = file.len();
    file.extend([0, 0]);
    file.extend([0; 3]); // The length, once it's known.
    file.extend([0x31, 0xFF, 0xF0]);
    shorts(file, [size.x, size.y, 0x1E0, 0x1B0]);
    write_stitches(file, blocks, size)?;
    let length = (file.len() - stitches) as u32;
    file[stitches + 2..stitches + 5].copy_from_slice(&length.to_le_bytes()[..3]);

    // Small pictures for the machine's screen: everything, then each colour.
    file.extend(icon(blocks, size));
    for block in blocks {
        file.extend(icon(std::slice::from_ref(block), size));
    }
    Ok(())
}

fn write_stitches(file: &mut Vec<u8>, blocks: &[Block], size: Point) -> Result<(), CannotConvert> {
    // Machines start in the middle of the hoop.
    let mut needle = Point {
        x: size.x / 2,
        y: size.y / 2,
    };
    jump(file, needle, JUMP);
    for (index, block) in blocks.iter().enumerate() {
        if index > 0 {
            let stop = if index % 2 == 1 { 2 } else { 1 };
            file.extend([0xFE, 0xB0, stop]);
        }
        for (index, run) in block.runs.iter().enumerate() {
            let is_cut = block.cuts.binary_search(&index).is_ok();
            jump(
                file,
                distance(needle, run[0]),
                if is_cut { TRIM } else { JUMP },
            );
            for pair in run.windows(2) {
                let Point { x, y } = distance(pair[0], pair[1]);
                if x.abs() > LONGEST || y.abs() > LONGEST {
                    return Err(CannotConvert::StitchTooLong);
                }
                for length in [x, y] {
                    if (-63..63).contains(&length) {
                        file.push((length & 0x7F) as u8);
                    } else {
                        long(file, length, 0);
                    }
                }
            }
            needle = run[run.len() - 1];
        }
    }
    file.push(0xFF);
    Ok(())
}

fn distance(from: Point, to: Point) -> Point {
    Point {
        x: to.x - from.x,
        y: to.y - from.y,
    }
}

/// Long jumps take several steps. Only the first cuts the thread.
fn jump(file: &mut Vec<u8>, mut left: Point, mut flag: u8) {
    loop {
        let x = left.x.clamp(-LONGEST, LONGEST);
        let y = left.y.clamp(-LONGEST, LONGEST);
        long(file, x, flag);
        long(file, y, flag);
        left = left.moved(-x, -y);
        if left == Point::default() {
            return;
        }
        flag = JUMP;
    }
}

fn long(file: &mut Vec<u8>, length: i32, flag: u8) {
    let [low, high, ..] = length.to_le_bytes();
    file.extend([LONG | flag | (high & 0x0F), low]);
}

/// A small black and white picture inside a rounded frame.
fn icon(blocks: &[Block], size: Point) -> Vec<u8> {
    const MARGIN: usize = 5;
    let mut icon = vec![0_u8; ICON_WIDTH / 8 * ICON_HEIGHT];
    let mut mark = |x: usize, y: usize| icon[y * ICON_WIDTH / 8 + x / 8] |= 1 << (x % 8);
    let (right, bottom) = (ICON_WIDTH - 2, ICON_HEIGHT - 2);
    for x in 4..=right - 3 {
        mark(x, 1);
        mark(x, bottom);
    }
    for (corner, side) in [(1, 3), (2, 2)] {
        for x in [side, right + 1 - side] {
            mark(x, 1 + corner);
            mark(x, bottom - corner);
        }
    }
    for y in 4..=bottom - 3 {
        mark(1, y);
        mark(right, y);
    }

    let room = |length: usize| (length - 2 * MARGIN - 1) as f32;
    let scale =
        (room(ICON_WIDTH) / size.x.max(1) as f32).min(room(ICON_HEIGHT) / size.y.max(1) as f32);
    let place = |value: i32, size: i32, length: usize| {
        let middle = (length - 1) as f32 / 2.0;
        ((value as f32 - size as f32 / 2.0) * scale + middle).round() as usize
    };
    for pair in blocks
        .iter()
        .flat_map(|b| &b.runs)
        .flat_map(|r| r.windows(2))
    {
        let apart = distance(pair[0], pair[1]);
        let steps = (apart.x.abs().max(apart.y.abs()) as f32 * scale)
            .ceil()
            .max(1.0) as i32;
        for step in 0..=steps {
            let x = pair[0].x + apart.x * step / steps;
            let y = pair[0].y + apart.y * step / steps;
            mark(place(x, size.x, ICON_WIDTH), place(y, size.y, ICON_HEIGHT));
        }
    }
    icon
}

fn name(file: &mut Vec<u8>, name: &str) {
    file.extend((name.len() as u16).to_le_bytes());
    file.extend(name.bytes());
}

fn shorts(file: &mut Vec<u8>, values: impl IntoIterator<Item = i32>) {
    for value in values {
        file.extend((value as i16).to_le_bytes());
    }
}
