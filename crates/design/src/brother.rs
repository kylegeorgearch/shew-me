//! The standard 64-colour Brother palette that PES files refer to by number.
//!
//! Colour values come from pyembroidery (see THIRD_PARTY.md).

use crate::{Rgb, Thread};

const COLOURS: [(u8, u8, u8, &str); 64] = [
    (14, 31, 124, "Prussian Blue"),
    (10, 85, 163, "Blue"),
    (0, 135, 119, "Teal Green"),
    (75, 107, 175, "Cornflower Blue"),
    (237, 23, 31, "Red"),
    (209, 92, 0, "Reddish Brown"),
    (145, 54, 151, "Magenta"),
    (228, 154, 203, "Light Lilac"),
    (145, 95, 172, "Lilac"),
    (158, 214, 125, "Mint Green"),
    (232, 169, 0, "Deep Gold"),
    (254, 186, 53, "Orange"),
    (255, 255, 0, "Yellow"),
    (112, 188, 31, "Lime Green"),
    (186, 152, 0, "Brass"),
    (168, 168, 168, "Silver"),
    (125, 111, 0, "Russet Brown"),
    (255, 255, 179, "Cream Brown"),
    (79, 85, 86, "Pewter"),
    (0, 0, 0, "Black"),
    (11, 61, 145, "Ultramarine"),
    (119, 1, 118, "Royal Purple"),
    (41, 49, 51, "Dark Gray"),
    (42, 19, 1, "Dark Brown"),
    (246, 74, 138, "Deep Rose"),
    (178, 118, 36, "Light Brown"),
    (252, 187, 197, "Salmon Pink"),
    (254, 55, 15, "Vermilion"),
    (240, 240, 240, "White"),
    (106, 28, 138, "Violet"),
    (168, 221, 196, "Seacrest"),
    (37, 132, 187, "Sky Blue"),
    (254, 179, 67, "Pumpkin"),
    (255, 243, 107, "Cream Yellow"),
    (208, 166, 96, "Khaki"),
    (209, 84, 0, "Clay Brown"),
    (102, 186, 73, "Leaf Green"),
    (19, 74, 70, "Peacock Blue"),
    (135, 135, 135, "Gray"),
    (216, 204, 198, "Warm Gray"),
    (67, 86, 7, "Dark Olive"),
    (253, 217, 222, "Flesh Pink"),
    (249, 147, 188, "Pink"),
    (0, 56, 34, "Deep Green"),
    (178, 175, 212, "Lavender"),
    (104, 106, 176, "Wisteria Violet"),
    (239, 227, 185, "Beige"),
    (247, 56, 102, "Carmine"),
    (181, 75, 100, "Amber Red"),
    (19, 43, 26, "Olive Green"),
    (199, 1, 86, "Dark Fuchsia"),
    (254, 158, 50, "Tangerine"),
    (168, 222, 235, "Light Blue"),
    (0, 103, 62, "Emerald Green"),
    (78, 41, 144, "Purple"),
    (47, 126, 32, "Moss Green"),
    (255, 204, 204, "Flesh Pink"),
    (255, 217, 17, "Harvest Gold"),
    (9, 91, 166, "Electric Blue"),
    (240, 249, 112, "Lemon Yellow"),
    (227, 243, 91, "Fresh Green"),
    (255, 153, 0, "Orange"),
    (255, 240, 141, "Cream Yellow"),
    (255, 200, 200, "Applique"),
];

/// How many of the colours are ordinary ones. The last marks where to sew
/// around cut-out fabric.
pub(crate) const USUAL: usize = COLOURS.len() - 1;

/// The palette numbers closest to some threads. Different threads get different
/// numbers, unless there are too many, so that a machine still stops between
/// them and shows how many are needed.
pub(crate) fn closest(threads: &[&Thread]) -> Vec<u8> {
    let mut chosen: Vec<(&Thread, usize)> = Vec::new();
    for only_exact in [true, false] {
        for &thread in threads {
            if chosen.iter().any(|(known, _)| *known == thread) {
                continue;
            }
            let is_used = |index: usize| chosen.iter().any(|&(_, other)| other == index);
            let is_full = chosen.len() >= USUAL;
            let best = (0..USUAL)
                .filter(|&index| is_full || !is_used(index))
                .min_by_key(|&index| difference(thread.colour, COLOURS[index]));
            if let Some(index) = best
                && (!only_exact || difference(thread.colour, COLOURS[index]) == 0)
            {
                chosen.push((thread, index));
            }
        }
    }
    threads
        .iter()
        .map(|thread| {
            let found = chosen.iter().find(|(known, _)| known == thread);
            found.map_or(1, |&(_, index)| index as u8 + 1)
        })
        .collect()
}

/// How different two colours look. Eyes notice green most, and how much red and
/// blue matter depends on how red the colours are.
fn difference(a: Rgb, (r, g, b, _): (u8, u8, u8, &str)) -> i32 {
    let mean = (i32::from(a.r) + i32::from(r)) / 2;
    let square = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
    (((512 + mean) * square(a.r, r)) >> 8)
        + 4 * square(a.g, g)
        + (((767 - mean) * square(a.b, b)) >> 8)
}

/// The thread for a palette number. Numbers outside 1 to 64 give a grey
/// "Unknown" thread, because the design can still be shown.
pub(crate) fn thread(number: u8) -> Thread {
    let colour = usize::from(number)
        .checked_sub(1)
        .and_then(|index| COLOURS.get(index));
    match colour {
        Some(&(r, g, b, name)) => Thread {
            colour: Rgb { r, g, b },
            name: Some(name.to_owned()),
            brand: Some("Brother".to_owned()),
            code: Some(number.to_string()),
        },
        None => Thread {
            colour: Rgb {
                r: 128,
                g: 128,
                b: 128,
            },
            name: Some("Unknown".to_owned()),
            brand: None,
            code: Some(number.to_string()),
        },
    }
}
