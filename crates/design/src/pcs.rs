//! PCS, the older Pfaff format.
//!
//! Real colours, then nine bytes for each step: where it is, not how far it
//! moves, and what it does. It's only recognised by its file extension.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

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
    if threads.len() < count || reader.skip(2).is_none() {
        return Err(Error::Damaged("the stitches are missing"));
    }

    let mut sewing = Sewing::new(Trims::FromJumps);
    let mut is_whole = true;
    while let Some(step) = reader.bytes(9) {
        let place = Point {
            x: tenths(&step[1..4]),
            y: -tenths(&step[5..8]),
        };
        match step[8] {
            0 => sewing.stitch_at(place),
            kind if kind & 0x01 != 0 => sewing.change_thread(),
            kind if kind & 0x04 != 0 => sewing.jump_to(place),
            _ => {
                is_whole = false;
                break;
            }
        }
    }
    sewing.into_design("PCS", &threads, !is_whole)
}

/// A signed 24-bit number, in sixths of a millimetre.
fn tenths(bytes: &[u8]) -> i32 {
    // The top byte carries the sign.
    let value = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;
    (f64::from(value) * 5.0 / 3.0).round() as i32
}
