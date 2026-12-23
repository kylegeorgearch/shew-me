//! SHV, the format of Husqvarna Viking's floppy disks.
//!
//! A small picture, then a colour and a number of steps for each thread. Each
//! step is two signed bytes, across then down, with 0x80 starting a command.
//! Colours are numbers in a fixed palette.
//!
//! The layout follows pyembroidery's reader (see THIRD_PARTY.md).

use crate::reader::{Reader, clean_text};
use crate::sewing::{Sewing, Trims};
use crate::{Design, Error, Rgb, Thread};

/// Disks also have menu files that start with this.
const START: &[u8] = b"Embroidery disk created using software licensed from Viking";
const HEADER: usize = 0x56;

const COLOURS: [(u32, &str, &str); 43] = [
    (0x000000, "Black", "0"),
    (0x0000FF, "Blue", "1"),
    (0x33CC66, "Green", "2"),
    (0xFF0000, "Red", "3"),
    (0xFF00FF, "Purple", "4"),
    (0xFFFF00, "Yellow", "5"),
    (0x7F7F7F, "Gray", "6"),
    (0x339AFF, "Light Blue", "7"),
    (0x00FF00, "Light Green", "8"),
    (0xFF7F00, "Orange", "9"),
    (0xFFA0B4, "Pink", "10"),
    (0x994B00, "Brown", "11"),
    (0xFFFFFF, "White", "12"),
    (0x000000, "Black", "13"),
    (0x000000, "Black", "14"),
    (0x000000, "Black", "15"),
    (0x000000, "Black", "16"),
    (0x000000, "Black", "17"),
    (0x000000, "Black", "18"),
    (0xFF7F7F, "Light Red", "19"),
    (0xFF7FFF, "Light Purple", "20"),
    (0xFFFF99, "Light Yellow", "21"),
    (0xC0C0C0, "Light Gray", "22"),
    (0x000000, "Black", "23"),
    (0x000000, "Black", "24"),
    (0xFFA541, "Light Orange", "25"),
    (0xFFCCCC, "Light Pink", "26"),
    (0xAF5A0A, "Light Brown", "27"),
    (0x000000, "Black", "28"),
    (0x000000, "Black", "29"),
    (0x000000, "Black", "30"),
    (0x000000, "Black", "31"),
    (0x000000, "Black", "32"),
    (0x00007F, "Dark Blue", "33"),
    (0x007F00, "Dark Green", "34"),
    (0x7F0000, "Dark Red", "35"),
    (0x7F007F, "Dark Purple", "36"),
    (0xC8C800, "Dark Yellow", "37"),
    (0x3C3C3C, "Dark Gray", "38"),
    (0x000000, "Black", "39"),
    (0x000000, "Black", "40"),
    (0xE83F00, "Dark Orange", "41"),
    (0xFF667A, "Dark Pink", "42"),
];

pub(crate) fn read(data: &[u8]) -> Result<Design, Error> {
    if !data.starts_with(START) {
        return Err(Error::UnknownFormat);
    }
    let mut reader = Reader::at(data, HEADER);
    let header = read_header(&mut reader).ok_or(Error::Damaged("the header is incomplete"))?;

    let mut sewing = Sewing::new(Trims::Marked);
    let mut lengths = header.lengths.iter().copied();
    let mut left = lengths.next().unwrap_or(u32::MAX);
    let mut changes = 0;
    let mut is_jumping = false;
    while let Some((first, second)) = reader.pair() {
        if left == 0 {
            sewing.change_thread();
            changes += 1;
            left = lengths.next().unwrap_or(u32::MAX);
        }
        left = left.saturating_sub(1);
        match (first, second) {
            (0x80, 0x01) => {
                let (Some(dx), Some(dy)) = (reader.i16_be(), reader.i16_be()) else {
                    break;
                };
                // These four bytes count as two more steps.
                left = left.saturating_sub(2);
                is_jumping = true;
                sewing.jump(i32::from(dx), i32::from(dy));
            }
            (0x80, 0x02) => is_jumping = false,
            (0x80, 0x03) => {}
            _ => {
                let (dx, dy) = (i32::from(first as i8), i32::from(second as i8));
                if is_jumping {
                    sewing.jump(dx, dy);
                } else {
                    sewing.stitch(dx, dy);
                }
            }
        }
    }
    let is_whole = changes + 1 >= header.lengths.len();
    let mut design = sewing.into_design("SHV", &header.threads, !is_whole)?;
    design.name = header.name;
    Ok(design)
}

struct Header {
    name: Option<String>,
    threads: Vec<Thread>,
    /// How many steps each thread has.
    lengths: Vec<u32>,
}

fn read_header(reader: &mut Reader) -> Option<Header> {
    let length = reader.u8()?;
    let name = clean_text(reader.bytes(usize::from(length))?);
    let (width, height) = (usize::from(reader.u8()?), usize::from(reader.u8()?));
    // The picture has two dots in each byte.
    reader.skip(height.div_ceil(2) * width + 4)?;
    let count = reader.u8()?;
    reader.skip(18)?;
    let (mut threads, mut lengths) = (Vec::new(), Vec::new());
    for index in 0..count {
        lengths.push(reader.u32_be()?);
        let number = usize::from(reader.u8()?);
        let (colour, name, code) = COLOURS[number % COLOURS.len()];
        threads.push(Thread {
            colour: Rgb::from_hex(colour),
            name: Some(name.to_owned()),
            brand: Some("Husqvarna Viking".to_owned()),
            code: Some(code.to_owned()),
        });
        // The last one is two bytes shorter.
        reader.skip(if index + 1 < count { 9 } else { 7 })?;
    }
    Some(Header {
        name,
        threads,
        lengths,
    })
}
