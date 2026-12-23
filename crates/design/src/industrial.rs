//! 10O, the Toyota format, and FXY, the Fortron format.
//!
//! Each step is three bytes: a command, which includes the directions, and how
//! far to go each way. They have no colours, and are only recognised by their
//! file extensions.
//!
//! The layouts follow pyembroidery's readers (see THIRD_PARTY.md).

use crate::sewing::{Sewing, Trims};
use crate::{Design, Error};

const FXY_HEADER: usize = 0x100;

pub(crate) fn read_10o(data: &[u8]) -> Result<Design, Error> {
    let mut sewing = Sewing::new(Trims::Marked);
    let mut has_end = false;
    for &[command, up, across] in data.as_chunks::<3>().0 {
        let dx = signed(across, command & 0x20 != 0);
        let dy = signed(up, command & 0x40 == 0);
        match command {
            _ if command & 0x1F == 0 => sewing.stitch(dx, dy),
            _ if command & 0x1F == 0x10 => sewing.jump(dx, dy),
            0x85 => sewing.change_thread(),
            0x81 => sewing.trim(),
            0x82 | 0x8A => {} // Stop and start
            0x87 => {
                has_end = true;
                break;
            }
            // Without a header, this is the only sign that it's something else.
            _ => return Err(Error::UnknownFormat),
        }
    }
    let design = sewing.into_design("10O", &[], !has_end)?;
    if design.blocks.is_empty() {
        return Err(Error::UnknownFormat);
    }
    Ok(design)
}

pub(crate) fn read_fxy(data: &[u8]) -> Result<Design, Error> {
    let steps = data
        .get(FXY_HEADER..)
        .filter(|steps| !steps.is_empty())
        .ok_or(Error::Damaged("the stitches are missing"))?;
    let mut sewing = Sewing::new(Trims::Marked);
    for (index, &[up, across, command]) in steps.as_chunks::<3>().0.iter().enumerate() {
        let dx = signed(across, command & 0x40 != 0);
        let dy = signed(up, command & 0x20 == 0);
        match command {
            _ if command & 0x1F == 0 => sewing.stitch(dx, dy),
            _ if command & 0x1F == 1 => sewing.jump(dx, dy),
            0x82 => {} // Stop
            0x9B => sewing.trim(),
            0x83..=0x9A => sewing.change_thread(),
            _ if index == 0 => return Err(Error::UnknownFormat),
            _ => break,
        }
    }
    // How the end is marked isn't known, so a missing one can't be noticed.
    sewing.into_design("FXY", &[], false)
}

fn signed(distance: u8, is_negative: bool) -> i32 {
    let distance = i32::from(distance);
    if is_negative { -distance } else { distance }
}
