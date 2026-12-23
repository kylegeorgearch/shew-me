//! EXP, the Melco format, which Bernina machines use too.
//!
//! Each step is two signed bytes, across then up. If the first is 0x80, the
//! second is a command, and two more bytes follow. There is no header and there
//! are no colours, so it's only recognised by its file extension.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::Reader;
use crate::sewing::{Sewing, Trims};
use crate::{Design, Error};

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    // Text looks like stitches that only ever go up and across.
    let is_text = |byte: &u8| byte.is_ascii_graphic() || byte.is_ascii_whitespace();
    if data.iter().take(512).all(is_text) {
        return Err(Error::UnknownFormat);
    }
    let mut sewing = Sewing::new(Trims::Marked);
    let mut reader = Reader::at(data, 0);
    let mut has_stitches = false;
    let signed = |byte: u8| i32::from(byte as i8);
    while let Some((first, second)) = reader.pair() {
        if first != 0x80 {
            sewing.stitch(signed(first), -signed(second));
            has_stitches = true;
            continue;
        }
        let Some((dx, up)) = reader.pair() else { break };
        let (dx, dy) = (signed(dx), -signed(up));
        match second {
            0x80 => sewing.trim(),
            0x02 => sewing.stitch(dx, dy),
            0x04 => sewing.jump(dx, dy),
            0x01 => {
                sewing.change_thread();
                if (dx, dy) != (0, 0) {
                    sewing.jump(dx, dy);
                }
            }
            // Many other programs use this extension. Without a header, a
            // command that makes no sense is the only sign.
            _ => return Err(Error::UnknownFormat),
        }
    }
    if !has_stitches {
        return Err(Error::UnknownFormat);
    }
    // The stitches just stop at the end, so missing ones can't be noticed.
    sewing.into_design("EXP", &[], false)
}
