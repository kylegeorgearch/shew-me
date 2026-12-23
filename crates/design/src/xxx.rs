//! XXX, the Singer and Compucon format.
//!
//! Each step is two signed bytes, across then up. 0x7F starts a command, and
//! 0x7D a long jump. The real colours come after the end of the stitches. It's
//! only recognised by its file extension.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::Reader;
use crate::sewing::{MAX_THREADS, Sewing, Trims};
use crate::{Design, Error, Rgb, Thread};

const COLOUR_COUNT: usize = 0x27;
const STITCHES: usize = 0x100;

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    if data.len() <= STITCHES {
        return Err(Error::Damaged("the stitches are missing"));
    }
    let count = Reader::at(data, COLOUR_COUNT).u16().unwrap_or(0);
    let mut reader = Reader::at(data, STITCHES);
    let mut sewing = Sewing::new(Trims::Marked);
    let has_end = read_steps(&mut reader, &mut sewing).is_some();

    let mut threads = Vec::new();
    if has_end && reader.skip(2).is_some() {
        threads.extend(
            (0..usize::from(count).min(MAX_THREADS))
                .map_while(|_| reader.bytes(4))
                .map(|bytes| Thread {
                    colour: Rgb {
                        r: bytes[1],
                        g: bytes[2],
                        b: bytes[3],
                    },
                    name: None,
                    brand: None,
                    code: None,
                }),
        );
    }
    sewing.into_design("XXX", &threads, !has_end)
}

/// `None` means the end is missing.
fn read_steps(reader: &mut Reader, sewing: &mut Sewing) -> Option<()> {
    let signed = |byte: u8| i32::from(byte as i8);
    loop {
        let first = reader.u8()?;
        if matches!(first, 0x7D | 0x7E) {
            let (dx, up) = (reader.i16()?, reader.i16()?);
            sewing.jump(i32::from(dx), -i32::from(up));
            continue;
        }
        let second = reader.u8()?;
        if first != 0x7F {
            sewing.stitch(signed(first), -signed(second));
            continue;
        }
        let (dx, up) = reader.pair()?;
        let (dx, dy) = (signed(dx), -signed(up));
        match second {
            0x01 => sewing.jump(dx, dy),
            0x03 => {
                sewing.trim();
                if (dx, dy) != (0, 0) {
                    sewing.jump(dx, dy);
                }
            }
            0x08 | 0x0A..=0x17 => sewing.change_thread(),
            0x7F | 0x18 => return Some(()),
            _ => {}
        }
    }
}
