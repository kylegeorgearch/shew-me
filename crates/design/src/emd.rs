//! EMD, the Elna Xpressive format.
//!
//! Each step is two signed bytes, across then up, with 0x80 starting a command.
//! It has no colours, and is only recognised by its file extension.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::Reader;
use crate::sewing::{Sewing, Trims};
use crate::{Design, Error};

const STITCHES: usize = 0x30;

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    if data.len() <= STITCHES {
        return Err(Error::Damaged("the stitches are missing"));
    }
    let mut reader = Reader::at(data, STITCHES);
    let mut sewing = Sewing::new(Trims::Marked);
    let has_end = read_steps(&mut reader, &mut sewing).is_some();
    sewing.into_design("EMD", &[], !has_end)
}

/// `None` means the end is missing.
fn read_steps(reader: &mut Reader, sewing: &mut Sewing) -> Option<()> {
    let signed = |byte: u8| i32::from(byte as i8);
    loop {
        let (first, second) = reader.pair()?;
        if first != 0x80 {
            sewing.stitch(signed(first), -signed(second));
            continue;
        }
        match second {
            0x80 => {
                let (dx, up) = reader.pair()?;
                sewing.jump(signed(dx), -signed(up));
            }
            0x2A => sewing.change_thread(),
            0xAD => sewing.trim(),
            // The start, and the last step before the machine goes back there.
            0x7D | 0x90 => {}
            0xFD => return Some(()),
            _ => return None,
        }
    }
}
