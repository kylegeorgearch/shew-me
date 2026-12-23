//! DST, the Tajima format, which most embroidery machines understand.
//!
//! A 512-byte text header, then three bytes for each step the machine takes. It
//! says when to change thread, but not normally to which colour, so stand-in
//! colours are used. It has no command for trimming either. Machines trim when
//! they see several jumps in a row.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::clean_text;
use crate::{Block, Design, Error, Point, Rgb, Thread};

const HEADER: usize = 512;

/// Fewer jumps than this in a row don't cut the thread.
const JUMPS_TO_TRIM: usize = 3;

/// Real designs have far fewer. Stops a damaged file using a lot of memory.
const MAX_BLOCKS: usize = 10_000;

/// Without the usual header, this many steps must look right.
const STEPS_TO_RECOGNISE: usize = 16;

/// Easy to tell apart, and in an order where neighbours contrast.
const STAND_INS: [(u8, u8, u8); 12] = [
    (31, 90, 166),
    (214, 69, 65),
    (46, 139, 87),
    (240, 178, 50),
    (125, 73, 157),
    (32, 161, 170),
    (229, 122, 46),
    (201, 79, 140),
    (122, 163, 57),
    (121, 85, 61),
    (92, 107, 192),
    (84, 96, 105),
];

/// There is nothing in a DST file that says what it is. But every step ends with
/// the same two bits, which is unlikely to happen by chance.
pub(crate) fn matches(data: &[u8]) -> bool {
    let (steps, _) = data.get(HEADER..).unwrap_or_default().as_chunks::<3>();
    let wanted = if data.starts_with(b"LA:") {
        1
    } else {
        STEPS_TO_RECOGNISE
    };
    steps.len() >= wanted
        && steps
            .iter()
            .take(STEPS_TO_RECOGNISE)
            .take_while(|step| !is_end(step[2]))
            .all(|step| step[2] & 0b11 == 0b11)
}

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    let (header, steps) = data
        .split_at_checked(HEADER)
        .ok_or(Error::Damaged("the stitches are missing"))?;
    let header = read_header(header);
    let sewing = read_steps(steps)?;
    // Some programs leave out the end marker, so trust the header's count.
    let truncated = !sewing.has_end && header.steps.is_none_or(|steps| sewing.steps < steps);

    let has_colours = !header.threads.is_empty();
    let blocks = sewing
        .blocks
        .into_iter()
        .enumerate()
        .map(|(index, runs)| Block {
            thread: header
                .threads
                .get(index)
                .cloned()
                .unwrap_or_else(|| stand_in(index)),
            runs,
        })
        .collect();
    Ok(Design {
        format: "DST".to_owned(),
        name: header.name,
        blocks,
        jumps: sewing.jumps,
        trims: sewing.trims,
        truncated,
        has_colours,
    })
}

/// Named, so that every thread change counts as a new colour. Whether the design
/// goes back to an earlier colour isn't known.
fn stand_in(index: usize) -> Thread {
    let (r, g, b) = STAND_INS[index % STAND_INS.len()];
    Thread {
        colour: Rgb { r, g, b },
        name: Some(format!("Thread {}", index + 1)),
        brand: None,
        code: None,
    }
}

#[derive(Default)]
struct Header {
    name: Option<String>,
    steps: Option<usize>,
    /// Only a few programs add these.
    threads: Vec<Thread>,
}

fn read_header(data: &[u8]) -> Header {
    let mut header = Header::default();
    for line in data.split(|&byte| byte == b'\r' || byte == b'\n') {
        let Some((label, value)) = line.split_at_checked(3) else {
            continue;
        };
        let value = clean_text(value);
        match label {
            b"LA:" => header.name = value,
            b"ST:" => header.steps = value.and_then(|value| value.parse().ok()),
            b"TC:" => header
                .threads
                .extend(value.as_deref().and_then(read_thread)),
            _ => {}
        }
    }
    header
}

/// Such as "#FF0000,Red,1234".
fn read_thread(text: &str) -> Option<Thread> {
    let mut parts = text.split(',').map(str::trim);
    let hex = parts.next()?.trim_start_matches('#');
    let value = u32::from_str_radix(hex, 16)
        .ok()
        .filter(|_| hex.len() == 6)?;
    let [_, r, g, b] = value.to_be_bytes();
    let mut text = || parts.next().and_then(|text| clean_text(text.as_bytes()));
    Some(Thread {
        colour: Rgb { r, g, b },
        name: text(),
        code: text(),
        brand: None,
    })
}

#[derive(Default)]
struct Sewing {
    /// The runs in each block. Blocks where nothing is sewn are left out.
    blocks: Vec<Vec<Vec<Point>>>,
    steps: usize,
    jumps: usize,
    trims: usize,
    has_end: bool,
}

fn read_steps(data: &[u8]) -> Result<Sewing, Error> {
    let mut sewing = Sewing::default();
    let mut runs: Vec<Vec<Point>> = Vec::new();
    let mut run: Vec<Point> = Vec::new();
    let mut needle = Point::default();
    // A long jump is several steps, so count each group of them once.
    let mut jumps_in_a_row = 0;
    let mut is_placing_sequins = false;

    for step in data.as_chunks::<3>().0 {
        let kind = step[2];
        if is_end(kind) {
            sewing.has_end = true;
            break;
        }
        sewing.steps += 1;
        let (dx, dy) = distance(step);
        needle = needle.moved(dx, dy);

        let is_stitch = kind & 0b1100_0000 == 0;
        if is_stitch {
            count_jumps(&mut sewing, &mut jumps_in_a_row);
            if run.is_empty() {
                // The thread starts where the needle first goes in, not where
                // the machine was before it.
                run.push(needle);
            }
            run.push(needle);
            continue;
        }
        if !run.is_empty() {
            runs.push(std::mem::take(&mut run));
        }
        match kind & 0b1100_0000 {
            0b1100_0000 => {
                count_jumps(&mut sewing, &mut jumps_in_a_row);
                finish_block(&mut sewing, &mut runs)?;
            }
            0b0100_0000 => is_placing_sequins = !is_placing_sequins,
            // Dropping a sequin looks like a jump.
            _ if is_placing_sequins => {}
            _ => jumps_in_a_row += 1,
        }
    }
    count_jumps(&mut sewing, &mut jumps_in_a_row);
    if !run.is_empty() {
        runs.push(run);
    }
    finish_block(&mut sewing, &mut runs)?;
    Ok(sewing)
}

fn count_jumps(sewing: &mut Sewing, in_a_row: &mut usize) {
    match std::mem::take(in_a_row) {
        0 => {}
        1..JUMPS_TO_TRIM => sewing.jumps += 1,
        _ => sewing.trims += 1,
    }
}

fn finish_block(sewing: &mut Sewing, runs: &mut Vec<Vec<Point>>) -> Result<(), Error> {
    if !runs.is_empty() {
        sewing.blocks.push(std::mem::take(runs));
    }
    if sewing.blocks.len() > MAX_BLOCKS {
        return Err(Error::Damaged("it has too many thread changes"));
    }
    Ok(())
}

fn is_end(kind: u8) -> bool {
    kind & 0b1111_0011 == 0b1111_0011
}

/// Each bit adds or takes away 1, 3, 9, 27 or 81 tenths of a millimetre.
fn distance(step: &[u8; 3]) -> (i32, i32) {
    let bit = |byte: usize, position: u8| i32::from(step[byte] >> position & 1);
    let dx = 81 * (bit(2, 2) - bit(2, 3))
        + 27 * (bit(1, 2) - bit(1, 3))
        + 9 * (bit(0, 2) - bit(0, 3))
        + 3 * (bit(1, 0) - bit(1, 1))
        + (bit(0, 0) - bit(0, 1));
    let up = 81 * (bit(2, 5) - bit(2, 4))
        + 27 * (bit(1, 5) - bit(1, 4))
        + 9 * (bit(0, 5) - bit(0, 4))
        + 3 * (bit(1, 7) - bit(1, 6))
        + (bit(0, 7) - bit(0, 6));
    (dx, -up)
}
