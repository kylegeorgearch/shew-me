//! VP3, used by Pfaff and Husqvarna Viking.
//!
//! One section for each thread, with its real colour and where it starts. Then
//! each step is two signed bytes, across then down, with 0x80 starting a
//! command. Numbers have the biggest part first.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::{Reader, clean_text};
use crate::sewing::{MAX_THREADS, Sewing, Trims};
use crate::{Design, Error, Point, Rgb, Thread};

pub(crate) fn matches(data: &[u8]) -> bool {
    data.starts_with(b"%vsm%\0")
}

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    let mut reader = Reader::at(data, 6);
    let (centre, count) =
        read_header(&mut reader).ok_or(Error::Damaged("the header is incomplete"))?;
    let mut sewing = Sewing::new(Trims::Marked);
    let mut threads = Vec::new();
    let mut is_whole = true;
    for index in 0..count.min(MAX_THREADS) {
        if index > 0 {
            sewing.change_thread();
        }
        if read_section(&mut reader, centre, &mut sewing, &mut threads).is_none() {
            is_whole = false;
            break;
        }
    }
    sewing.into_design("VP3", &threads, !is_whole)
}

/// The middle of the design, and how many sections there are.
fn read_header(reader: &mut Reader) -> Option<(Point, usize)> {
    skip_text(reader)?; // Program
    reader.skip(7)?;
    skip_text(reader)?; // Notes
    reader.skip(32)?;
    let centre = read_place(reader)?;
    reader.skip(27)?;
    skip_text(reader)?;
    reader.skip(24)?;
    skip_text(reader)?; // Program again
    Some((centre, usize::from(reader.u16_be()?)))
}

/// `None` means part of it is missing.
fn read_section(
    reader: &mut Reader,
    centre: Point,
    sewing: &mut Sewing,
    threads: &mut Vec<Thread>,
) -> Option<()> {
    reader.skip(3)?;
    let length = usize::try_from(reader.u32_be()?).ok()?;
    let (section, is_whole) = reader.up_to(length);
    let mut section = Reader::at(section, 0);

    let start = read_place(&mut section)?;
    let start = centre.moved(start.x, start.y);
    // Zero means it carries on from the last section.
    if start != Point::default() && start != sewing.needle() {
        sewing.jump_to(start);
    }
    threads.push(read_thread(&mut section)?);
    section.skip(18)?;

    while let Some((first, second)) = section.pair() {
        if first != 0x80 {
            sewing.stitch(i32::from(first as i8), i32::from(second as i8));
            continue;
        }
        match second {
            // Too far for one byte each way.
            0x01 => {
                let (dx, dy) = (section.i16_be()?, section.i16_be()?);
                sewing.stitch(i32::from(dx), i32::from(dy));
                section.skip(2); // Back to short distances
            }
            0x03 => sewing.trim(),
            _ => {}
        }
    }
    is_whole.then_some(())
}

/// Stored in thousandths of a millimetre, going up instead of down.
fn read_place(reader: &mut Reader) -> Option<Point> {
    let mut tenths = || {
        let value = f64::from(reader.u32_be()? as i32) / 100.0;
        Some(value.round() as i32)
    };
    Some(Point {
        x: tenths()?,
        y: -tenths()?,
    })
}

fn read_thread(reader: &mut Reader) -> Option<Thread> {
    let count = reader.u8()?;
    reader.skip(1)?;
    let mut colour = Rgb { r: 0, g: 0, b: 0 };
    // Threads that change colour along their length have several.
    for _ in 0..count {
        let bytes = reader.bytes(6)?;
        colour = Rgb {
            r: bytes[0],
            g: bytes[1],
            b: bytes[2],
        };
    }
    reader.skip(2)?; // Type and thickness
    Some(Thread {
        colour,
        code: read_text(reader)?,
        name: read_text(reader)?,
        brand: read_text(reader)?,
    })
}

fn read_text(reader: &mut Reader) -> Option<Option<String>> {
    let length = reader.u16_be()?;
    reader.bytes(usize::from(length)).map(clean_text)
}

fn skip_text(reader: &mut Reader) -> Option<()> {
    let length = reader.u16_be()?;
    reader.skip(usize::from(length))
}
