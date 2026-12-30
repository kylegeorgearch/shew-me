//! DST, the Tajima format, which most embroidery machines understand.
//!
//! A 512-byte text header, then three bytes for each step the machine takes. It
//! says when to change thread, but not normally to which colour, so stand-in
//! colours are used. It has no command for trimming either. Machines trim when
//! they see several jumps in a row.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::clean_text;
use crate::sewing::{Sewing, Trims};
use crate::{Design, Error, Rgb, Thread};

const HEADER: usize = 512;

/// Without the usual header, this many steps must look right.
const STEPS_TO_RECOGNISE: usize = 16;

/// There is nothing in a DST file that says what it is. But every step ends with
/// the same two bits, which is unlikely to happen by chance.
pub(crate) fn matches(data: &[u8]) -> bool {
    let steps = data.get(HEADER..).unwrap_or_default();
    let wanted = if data.starts_with(b"LA:") {
        1
    } else {
        STEPS_TO_RECOGNISE
    };
    are_steps(steps, wanted)
}

fn are_steps(data: &[u8], wanted: usize) -> bool {
    let (steps, _) = data.as_chunks::<3>();
    steps.len() >= wanted
        && steps
            .iter()
            .take(STEPS_TO_RECOGNISE)
            .take_while(|step| !is_end(step[2]))
            .all(|step| step[2] & 0b11 == 0b11)
}

/// Some T01 files start with their own size, in lots of 12 bytes, and then eight
/// empty bytes. Only one has been seen, so its steps have to look right too.
const T01_HEADER: usize = 12;

pub(crate) fn read_t01(data: &[u8]) -> Result<Design, Error> {
    let steps = data
        .split_at_checked(T01_HEADER)
        .filter(|(header, steps)| header[4..] == [0; 8] && are_steps(steps, STEPS_TO_RECOGNISE))
        .map_or(data, |(_, steps)| steps);
    read_without_header("T01", steps)
}

/// TAP, the Happy format, and T01, an older Tajima one. They have the same steps
/// as DST, but no header.
pub(crate) fn read_without_header(format: &str, data: &[u8]) -> Result<Design, Error> {
    if matches(data) {
        let mut design = read(data)?;
        design.format = format.to_owned();
        return Ok(design);
    }
    if !are_steps(data, 1) {
        return Err(Error::UnknownFormat);
    }
    let steps = read_steps(data);
    steps.sewing.into_design(format, &[], !steps.has_end)
}

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    let (header, steps) = data
        .split_at_checked(HEADER)
        .ok_or(Error::Damaged("the stitches are missing"))?;
    let header = read_header(header);
    let steps = read_steps(steps);
    // Some programs leave out the end marker, so trust the header's count.
    let truncated = !steps.has_end && header.steps.is_none_or(|count| steps.count < count);
    let mut design = steps
        .sewing
        .into_design("DST", &header.threads, truncated)?;
    design.name = header.name;
    Ok(design)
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
    let mut text = || parts.next().and_then(|text| clean_text(text.as_bytes()));
    Some(Thread {
        colour: Rgb::from_hex(value),
        name: text(),
        code: text(),
        brand: None,
    })
}

struct Steps {
    sewing: Sewing,
    count: usize,
    has_end: bool,
}

fn read_steps(data: &[u8]) -> Steps {
    let mut sewing = Sewing::new(Trims::FromJumps);
    let mut count = 0;
    let mut has_end = false;
    let mut is_placing_sequins = false;

    for step in data.as_chunks::<3>().0 {
        let kind = step[2];
        if is_end(kind) {
            has_end = true;
            break;
        }
        count += 1;
        let (dx, dy) = distance(step);
        match kind & 0b1100_0000 {
            0 => sewing.stitch(dx, dy),
            0b1100_0000 => {
                sewing.move_unseen(sewing.needle().moved(dx, dy));
                sewing.change_thread();
            }
            0b0100_0000 => {
                sewing.move_unseen(sewing.needle().moved(dx, dy));
                is_placing_sequins = !is_placing_sequins;
            }
            // Dropping a sequin looks like a jump.
            _ if is_placing_sequins => sewing.move_unseen(sewing.needle().moved(dx, dy)),
            _ => sewing.jump(dx, dy),
        }
    }
    Steps {
        sewing,
        count,
        has_end,
    }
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
