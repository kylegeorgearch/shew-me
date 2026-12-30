//! PCS, the older Pfaff format.
//!
//! Real colours, the number of steps, then nine bytes for each: where it is, not
//! how far it moves, and what it does. A small picture can come after them. It's
//! only recognised by its file extension.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md), apart from the
//! number of steps and which colour each change is to. Those are from comparing
//! real files with PES versions of the same designs.

use crate::reader::Reader;
use crate::sewing::{MAX_THREADS, Sewing, Trims};
use crate::{Design, Error, Point, Rgb, Thread};

const LARGEST_HOOP: u8 = 3;

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    let mut reader = Reader::at(data, 1);
    let (Some(hoop), Some(count)) = (reader.u8(), reader.u16()) else {
        return Err(Error::Damaged("the header is incomplete"));
    };
    let count = usize::from(count);
    if hoop > LARGEST_HOOP || count > MAX_THREADS {
        return Err(Error::UnknownFormat);
    }
    let threads: Vec<Thread> = (0..count)
        .map_while(|_| reader.bytes(4))
        .map(|bytes| Thread {
            colour: Rgb {
                r: bytes[0],
                g: bytes[1],
                b: bytes[2],
            },
            name: None,
            brand: None,
            code: None,
        })
        .collect();
    let steps = reader.u16().filter(|_| threads.len() == count);
    let mut left = steps.ok_or(Error::Damaged("the stitches are missing"))?;

    let mut sewing = Sewing::new(Trims::FromJumps);
    // The threads in the order they are used. Anything sewn before the first
    // change uses the first one.
    let mut used: Vec<Thread> = threads.first().cloned().into_iter().collect();
    // What comes after the last step isn't sewing, but can look like it.
    while left > 0 {
        let Some(step) = reader.bytes(9) else {
            break;
        };
        let place = Point {
            x: tenths(&step[1..4]),
            y: -tenths(&step[5..8]),
        };
        match step[8] {
            0 | 2 => sewing.stitch_at(place),
            4..=7 => sewing.jump_to(place),
            1 | 3 => {
                sewing.change_thread();
                if used.len() > MAX_THREADS {
                    return Err(Error::Damaged("it has too many thread changes"));
                }
                if !threads.is_empty() {
                    used.push(threads[usize::from(step[0]) % threads.len()].clone());
                }
                // These aren't included in the number of steps.
                continue;
            }
            _ => break,
        }
        left -= 1;
    }
    sewing.into_design("PCS", &used, left > 0)
}

/// A signed 24-bit number, in sixths of a millimetre.
fn tenths(bytes: &[u8]) -> i32 {
    // The top byte carries the sign.
    let value = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;
    (f64::from(value) * 5.0 / 3.0).round() as i32
}
