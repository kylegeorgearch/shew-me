//! Works out which way up a PES design belongs.
//!
//! The stitches for the machine may be turned to fit the hoop. The editable
//! copy earlier in the file is always the right way up, so comparing the two
//! shows how far to turn the machine's stitches back.

use std::collections::HashSet;

use crate::reader::Reader;
use crate::{Block, Point};

/// Checking more stitches than this is slower and no more certain.
const SAMPLE: usize = 300;

/// How many of the sampled stitches must be in the same place, out of 100.
const ENOUGH: usize = 90;

/// How far apart two sizes can be and still count as equal, in tenths of a
/// millimetre.
const TOLERANCE: i32 = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    fn is_close_to(self, other: Size) -> bool {
        (self.width - other.width).abs() <= TOLERANCE
            && (self.height - other.height).abs() <= TOLERANCE
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    None,
    Anticlockwise,
    Clockwise,
    UpsideDown,
}

impl Turn {
    const ALL: [Turn; 4] = [
        Turn::None,
        Turn::Anticlockwise,
        Turn::Clockwise,
        Turn::UpsideDown,
    ];

    /// Turns a point in a design of this size, keeping the top left at zero.
    fn apply(self, point: Point, size: Size) -> Point {
        let Point { x, y } = point;
        let (right, bottom) = (size.width.saturating_sub(x), size.height.saturating_sub(y));
        match self {
            Turn::None => point,
            Turn::Anticlockwise => Point { x: y, y: right },
            Turn::Clockwise => Point { x: bottom, y: x },
            Turn::UpsideDown => Point {
                x: right,
                y: bottom,
            },
        }
    }
}

/// Turns the machine's stitches the right way up. `editable` is the part of the
/// file before them, and `size` is the size the machine is told.
pub(super) fn make_upright(blocks: &mut [Block], editable: &[u8], size: Size) {
    let turn = find_turn(blocks, editable, size).unwrap_or(Turn::None);
    if turn != Turn::None {
        for point in blocks.iter_mut().flat_map(|b| &mut b.runs).flatten() {
            *point = turn.apply(*point, size);
        }
    }
}

fn find_turn(blocks: &[Block], editable: &[u8], size: Size) -> Option<Turn> {
    let (upright, after_size) = read_size(editable)?;

    let places = read_places(editable, after_size, upright.height);
    let total = blocks.iter().flat_map(|b| &b.runs).flatten().count();
    let sample: Vec<Point> = blocks
        .iter()
        .flat_map(|b| &b.runs)
        .flatten()
        .step_by((total / SAMPLE).max(1))
        .copied()
        .collect();
    let matches = |turn: Turn| {
        let is_match = |point: &&Point| {
            let Point { x, y } = turn.apply(**point, size);
            // The two copies can be rounded differently.
            (-1..=1).any(|dx| {
                (-1..=1).any(|dy| places.contains(&(x.saturating_add(dx), y.saturating_add(dy))))
            })
        };
        sample.iter().filter(is_match).count()
    };
    // `None` comes first and wins ties, so symmetrical designs stay as they are.
    let mut best = (Turn::None, 0);
    for turn in Turn::ALL {
        let count = matches(turn);
        if count > best.1 {
            best = (turn, count);
        }
    }
    if best.1 > 0 && best.1 * 100 >= sample.len() * ENOUGH {
        return Some(best.0);
    }

    // The stitches can't be compared, so go by the shape. In the files we have
    // seen, turning back is always anticlockwise.
    let sideways = Size {
        width: size.height,
        height: size.width,
    };
    let is_turned = sideways.is_close_to(upright) && !size.is_close_to(upright);
    is_turned.then_some(Turn::Anticlockwise)
}

/// The size of the editable copy, and where in the data its details carry on.
fn read_size(editable: &[u8]) -> Option<(Size, usize)> {
    let start = find(editable, b"CEmbOne", 0)?;
    let mut reader = Reader::at(editable, start);
    let mut edge = || reader.i16().map(i32::from);
    let (left, top, right, bottom) = (edge()?, edge()?, edge()?, edge()?);
    let size = Size {
        width: right - left,
        height: bottom - top,
    };
    (size.width > 0 && size.height > 0).then_some((size, start))
}

/// Everywhere the needle goes in the editable copy, measured from its top left.
fn read_places(editable: &[u8], from: usize, height: i32) -> HashSet<(i32, i32)> {
    let mut places = HashSet::new();
    if let Some(start) = find(editable, b"CSewSeg", from) {
        let mut reader = Reader::at(editable, start);
        // Stops at the first thing that doesn't make sense.
        while let Some(()) = read_segment(&mut reader, height, &mut places) {}
    }
    places
}

/// Returns `None` after the last segment.
fn read_segment(reader: &mut Reader, height: i32, places: &mut HashSet<(i32, i32)>) -> Option<()> {
    const ANOTHER_FOLLOWS: u16 = 0x8003;

    reader.skip(4)?; // Kind and colour
    let count = reader.u16()?;
    for _ in 0..count {
        let (x, y) = (reader.i16()?, reader.i16()?);
        // Heights are measured up from the bottom, as negative numbers.
        places.insert((i32::from(x), i32::from(y) + height));
    }
    (reader.u16()? == ANOTHER_FOLLOWS).then_some(())
}

/// The position just after the first match.
fn find(data: &[u8], name: &[u8], from: usize) -> Option<usize> {
    let position = data
        .get(from..)?
        .windows(name.len())
        .position(|w| w == name)?;
    Some(from + position + name.len())
}
