//! Lists of thread colours saved beside designs that can't store their own.
//!
//! The layouts follow pyembroidery's readers (see THIRD_PARTY.md). Other
//! programs use the same file extensions, so anything unexpected is rejected.

use crate::reader::{Reader, clean_text};
use crate::{Rgb, Thread};

/// More than any real design uses.
const MAX_COLOURS: usize = 1000;

/// The extensions of colour lists, in lower case. When a design has several, the
/// first of these is used.
pub const COLOUR_LISTS: [&str; 4] = ["rgb", "edr", "inf", "col"];

/// Reads a colour list, given its extension. `None` means it isn't one, or is
/// damaged.
pub fn read_colour_list(extension: &str, data: &[u8]) -> Option<Vec<Thread>> {
    let threads = match extension.to_ascii_lowercase().as_str() {
        "rgb" | "edr" => read_plain(data),
        "inf" => read_inf(data),
        "col" => read_col(data),
        _ => None,
    }?;
    (1..=MAX_COLOURS)
        .contains(&threads.len())
        .then_some(threads)
}

/// Red, green, blue and a zero for each colour.
fn read_plain(data: &[u8]) -> Option<Vec<Thread>> {
    let (colours, rest) = data.as_chunks::<4>();
    if !rest.is_empty() || colours.len() > MAX_COLOURS {
        return None;
    }
    colours
        .iter()
        .map(|&[r, g, b, end]| (end == 0).then(|| thread(Rgb { r, g, b })))
        .collect()
}

/// A count, then a length, number, colour, needle, name and chart for each. Its
/// numbers have the biggest part first.
fn read_inf(data: &[u8]) -> Option<Vec<Thread>> {
    let mut reader = Reader::at(data, 12);
    let count = reader.bytes(4)?;
    let count = u32::from_be_bytes([count[0], count[1], count[2], count[3]]);
    if count as usize > MAX_COLOURS {
        return None;
    }
    (0..count)
        .map(|_| {
            let length = reader.bytes(2)?;
            let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
            // The length includes itself.
            let entry = reader.bytes(length.checked_sub(2)?)?;
            let &[_, _, r, g, b, _, _, ref text @ ..] = entry else {
                return None;
            };
            let mut text = text.split(|&byte| byte == 0).map(clean_text);
            Some(Thread {
                name: text.next().flatten(),
                brand: text.next().flatten(),
                ..thread(Rgb { r, g, b })
            })
        })
        .collect()
}

/// Text: a count, then a line for each colour, such as "0,255,0,0".
fn read_col(data: &[u8]) -> Option<Vec<Thread>> {
    let text = std::str::from_utf8(data).ok()?;
    let mut lines = text
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let count: usize = lines.next()?.parse().ok()?;
    if count > MAX_COLOURS {
        return None;
    }
    let threads: Vec<Thread> = lines
        .take(count)
        .map(|line| {
            let mut parts = line.split(',').map(str::trim);
            parts.next()?.parse::<u32>().ok()?;
            let mut part = || parts.next()?.parse::<u8>().ok();
            Some(thread(Rgb {
                r: part()?,
                g: part()?,
                b: part()?,
            }))
        })
        .collect::<Option<_>>()?;
    (threads.len() == count).then_some(threads)
}

fn thread(colour: Rgb) -> Thread {
    Thread {
        colour,
        name: None,
        brand: None,
        code: None,
    }
}
