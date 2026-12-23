//! JEF, JPX and SEW, the Janome formats. Elna uses SEW too.
//!
//! Each step is two signed bytes, across then up. If the first is 0x80, the
//! second is a command, and two more bytes follow. Colours are numbers in a fixed
//! palette, which is different for SEW. The palette for JPX isn't known.
//!
//! None of them have anything inside to say what they are, so they are only
//! recognised by their file extension. The layouts follow pyembroidery's readers
//! (see THIRD_PARTY.md).

use crate::reader::Reader;
use crate::sewing::{MAX_THREADS, Sewing, Trims};
use crate::{Design, Error, Rgb, Thread};

const COMMAND: u8 = 0x80;
const SEW_STITCHES: usize = 0x1D78;

/// Colour 0 means "stop here, but don't change thread".
const JEF_COLOURS: [(u32, &str, &str); 78] = [
    (0x000000, "Black", "002"),
    (0xFFFFFF, "White", "001"),
    (0xFFFF17, "Yellow", "204"),
    (0xFF6600, "Orange", "203"),
    (0x2F5933, "Olive Green", "219"),
    (0x237336, "Green", "226"),
    (0x65C2C8, "Sky", "217"),
    (0xAB5A96, "Purple", "208"),
    (0xF669A0, "Pink", "201"),
    (0xFF0000, "Red", "225"),
    (0xB1704E, "Brown", "214"),
    (0x0B2F84, "Blue", "207"),
    (0xE4C35D, "Gold", "003"),
    (0x481A05, "Dark Brown", "205"),
    (0xAC9CC7, "Pale Violet", "209"),
    (0xFCF294, "Pale Yellow", "210"),
    (0xF999B7, "Pale Pink", "211"),
    (0xFAB381, "Peach", "212"),
    (0xC9A480, "Beige", "213"),
    (0x970533, "Wine Red", "215"),
    (0xA0B8CC, "Pale Sky", "216"),
    (0x7FC21C, "Yellow Green", "218"),
    (0xE5E5E5, "Silver Gray", "220"),
    (0x889B9B, "Gray", "221"),
    (0x98D6BD, "Pale Aqua", "227"),
    (0xB2E1E3, "Baby Blue", "228"),
    (0x368BA0, "Powder Blue", "229"),
    (0x4F83AB, "Bright Blue", "230"),
    (0x386A91, "Slate Blue", "231"),
    (0x071650, "Navy Blue", "232"),
    (0xF999A2, "Salmon Pink", "233"),
    (0xF9676B, "Coral", "234"),
    (0xE3311F, "Burnt Orange", "235"),
    (0xE2A188, "Cinnamon", "236"),
    (0xB59474, "Umber", "237"),
    (0xE4CF99, "Blond", "238"),
    (0xFFCB00, "Sunflower", "239"),
    (0xE1ADD4, "Orchid Pink", "240"),
    (0xC3007E, "Peony Purple", "241"),
    (0x80004B, "Burgundy", "242"),
    (0x540571, "Royal Purple", "243"),
    (0xB10525, "Cardinal Red", "244"),
    (0xCAE0C0, "Opal Green", "245"),
    (0x899856, "Moss Green", "246"),
    (0x5C941A, "Meadow Green", "247"),
    (0x003114, "Dark Green", "248"),
    (0x5DAE94, "Aquamarine", "249"),
    (0x4CBF8F, "Emerald Green", "250"),
    (0x007772, "Peacock Green", "251"),
    (0x595B61, "Dark Gray", "252"),
    (0xFFFFF2, "Ivory White", "253"),
    (0xB15818, "Hazel", "254"),
    (0xCB8A07, "Toast", "255"),
    (0x986C80, "Salmon", "256"),
    (0x98692D, "Cocoa Brown", "257"),
    (0x4D3419, "Sienna", "258"),
    (0x4C330B, "Sepia", "259"),
    (0x33200A, "Dark Sepia", "260"),
    (0x523A97, "Violet Blue", "261"),
    (0x0D217E, "Blue Ink", "262"),
    (0x1E77AC, "Sola Blue", "263"),
    (0xB2DD53, "Green Dust", "264"),
    (0xF33689, "Crimson", "265"),
    (0xDE649E, "Floral Pink", "266"),
    (0x984161, "Wine", "267"),
    (0x4C5612, "Olive Drab", "268"),
    (0x4C881F, "Meadow", "269"),
    (0xE4DE79, "Mustard", "270"),
    (0xCB8A1A, "Yellow Ocher", "271"),
    (0xCBA21C, "Old Gold", "272"),
    (0xFF9805, "Honey Dew", "273"),
    (0xFCB257, "Tangerine", "274"),
    (0xFFE505, "Canary Yellow", "275"),
    (0xF0331F, "Vermilion", "202"),
    (0x1A842D, "Bright Green", "206"),
    (0x386CAE, "Ocean Blue", "222"),
    (0xE3C4B4, "Beige Gray", "223"),
    (0xE3AC81, "Bamboo", "224"),
];

const SEW_COLOURS: [(u32, &str, &str); 79] = [
    (0x000000, "Unknown", "0"),
    (0x000000, "Black", "1"),
    (0xFFFFFF, "White", "2"),
    (0xFFFF17, "Sunflower", "3"),
    (0xFAA060, "Hazel", "4"),
    (0x5C7649, "Green Dust", "5"),
    (0x40C030, "Green", "6"),
    (0x65C2C8, "Sky", "7"),
    (0xAC80BE, "Purple", "8"),
    (0xF5BCCB, "Pink", "9"),
    (0xFF0000, "Red", "10"),
    (0xC08000, "Brown", "11"),
    (0x0000F0, "Blue", "12"),
    (0xE4C35D, "Gold", "13"),
    (0xA52A2A, "Dark Brown", "14"),
    (0xD5B0D4, "Pale Violet", "15"),
    (0xFCF294, "Pale Yellow", "16"),
    (0xF0D0C0, "Pale Pink", "17"),
    (0xFFC000, "Peach", "18"),
    (0xC9A480, "Beige", "19"),
    (0x9B3D4B, "Wine Red", "20"),
    (0xA0B8CC, "Pale Sky", "21"),
    (0x7FC21C, "Yellow Green", "22"),
    (0xB9B9B9, "Silver Grey", "23"),
    (0xA0A0A0, "Grey", "24"),
    (0x98D6BD, "Pale Aqua", "25"),
    (0xB8F0F0, "Baby Blue", "26"),
    (0x368BA0, "Powder Blue", "27"),
    (0x4F83AB, "Bright Blue", "28"),
    (0x386A91, "Slate Blue", "29"),
    (0x00206B, "Nave Blue", "30"),
    (0xE5C5CA, "Salmon Pink", "31"),
    (0xF9676B, "Coral", "32"),
    (0xE3311F, "Burnt Orange", "33"),
    (0xE2A188, "Cinnamon", "34"),
    (0xB59474, "Umber", "35"),
    (0xE4CF99, "Blonde", "36"),
    (0xE1CB00, "Sunflower", "37"),
    (0xE1ADD4, "Orchid Pink", "38"),
    (0xC3007E, "Peony Purple", "39"),
    (0x80004B, "Burgundy", "40"),
    (0xA060B0, "Royal Purple", "41"),
    (0xC04020, "Cardinal Red", "42"),
    (0xCAE0C0, "Opal Green", "43"),
    (0x899856, "Moss Green", "44"),
    (0x00AA00, "Meadow Green", "45"),
    (0x218A21, "Dark Green", "46"),
    (0x5DAE94, "Aquamarine", "47"),
    (0x4CBF8F, "Emerald Green", "48"),
    (0x007772, "Peacock Green", "49"),
    (0x707070, "Dark Grey", "50"),
    (0xF2FFFF, "Ivory White", "51"),
    (0xB15818, "Hazel", "52"),
    (0xCB8A07, "Toast", "53"),
    (0xF7927B, "Salmon", "54"),
    (0x98692D, "Cocoa Brown", "55"),
    (0xA27148, "Sienna", "56"),
    (0x7B554A, "Sepia", "57"),
    (0x4F3946, "Dark Sepia", "58"),
    (0x523A97, "Violet Blue", "59"),
    (0x0000A0, "Blue Ink", "60"),
    (0x0096DE, "Solar Blue", "61"),
    (0xB2DD53, "Green Dust", "62"),
    (0xFA8FBB, "Crimson", "63"),
    (0xDE649E, "Floral Pink", "64"),
    (0xB55066, "Wine", "65"),
    (0x5E5747, "Olive Drab", "66"),
    (0x4C881F, "Meadow", "67"),
    (0xE4DC79, "Canary Yellow", "68"),
    (0xCB8A1A, "Toast", "69"),
    (0xC6AA42, "Beige", "70"),
    (0xECB02C, "Honey Dew", "71"),
    (0xF88040, "Tangerine", "72"),
    (0xFFE505, "Ocean Blue", "73"),
    (0xFA7A7A, "Sepia", "74"),
    (0x6BE000, "Royal Purple", "75"),
    (0x386CAE, "Yellow Ocher", "76"),
    (0xD0BAB0, "Beige Grey", "77"),
    (0xE3BE81, "Bamboo", "78"),
];

pub(crate) fn read_jef(data: &[u8]) -> Result<Design, Error> {
    let (stitches, colours) = read_header(data, 24, 116)?;
    let threads: Vec<Option<Thread>> = colours
        .into_iter()
        .map(|number| {
            // Some programs write these as negative numbers.
            let number = (number as i32).unsigned_abs() as usize;
            let number = number % (JEF_COLOURS.len() + 1);
            Some(thread(JEF_COLOURS[number.checked_sub(1)?]))
        })
        .collect();

    let mut sewing = Sewing::new(Trims::FromJumps);
    let mut change = 0;
    let has_end = read_steps(&mut sewing, stitches, |sewing, command, dx, dy| {
        match command {
            0x01 => {
                change += 1;
                if threads.get(change) != Some(&None) {
                    sewing.change_thread();
                }
            }
            0x02 => sewing.jump(dx, dy),
            0x10 => return Next::End,
            _ => return Next::Unknown,
        }
        Next::Step
    });
    let threads: Vec<Thread> = threads.into_iter().flatten().collect();
    sewing.into_design("JEF", &threads, !has_end)
}

pub(crate) fn read_jpx(data: &[u8]) -> Result<Design, Error> {
    // JPEG 2000 pictures have the same extension.
    if data.get(4..8) == Some(b"jP  ") {
        return Err(Error::UnknownFormat);
    }
    let (stitches, _) = read_header(data, 32, 60)?;
    let mut sewing = Sewing::new(Trims::FromJumps);
    let has_end = read_steps(&mut sewing, stitches, |sewing, command, dx, dy| {
        match command {
            0x01 => {
                sewing.change_thread();
                if (dx, dy) != (0, 0) {
                    sewing.jump(dx, dy);
                }
            }
            0x02 => sewing.jump(dx, dy),
            0x10 => return Next::End,
            _ => return Next::Unknown,
        }
        Next::Step
    });
    sewing.into_design("JPX", &[], !has_end)
}

pub(crate) fn read_sew(data: &[u8]) -> Result<Design, Error> {
    let stitches = data
        .get(SEW_STITCHES..)
        .filter(|stitches| !stitches.is_empty())
        .ok_or(Error::Damaged("the stitches are missing"))?;
    let mut reader = Reader::at(data, 0);
    let count = usize::from(reader.u16().unwrap_or(0));
    if count > MAX_THREADS {
        return Err(Error::UnknownFormat);
    }
    let threads: Vec<Thread> = (0..count)
        .map_while(|_| reader.u16())
        .map(|number| thread(SEW_COLOURS[usize::from(number) % SEW_COLOURS.len()]))
        .collect();

    let mut sewing = Sewing::new(Trims::FromJumps);
    read_steps(&mut sewing, stitches, |sewing, command, dx, dy| {
        match command {
            command if command & 1 != 0 => sewing.change_thread(),
            0x02 | 0x04 => sewing.jump(dx, dy),
            0x10 => sewing.stitch(dx, dy),
            _ => return Next::Unknown,
        }
        Next::Step
    });
    // How the end is marked isn't known, so a missing one can't be noticed.
    sewing.into_design("SEW", &threads, false)
}

/// Finds the stitches and the colour numbers.
fn read_header(
    data: &[u8],
    count_at: usize,
    colours_at: usize,
) -> Result<(&[u8], Vec<u32>), Error> {
    let number = |place| Reader::at(data, place).u32().map(|number| number as usize);
    let (Some(start), Some(count)) = (number(0), number(count_at)) else {
        return Err(Error::Damaged("the header is incomplete"));
    };
    if start < colours_at || count > MAX_THREADS {
        return Err(Error::UnknownFormat);
    }
    let stitches = data
        .get(start..)
        .filter(|stitches| !stitches.is_empty())
        .ok_or(Error::Damaged("the stitches are missing"))?;
    let mut reader = Reader::at(data, colours_at);
    let colours = (0..count).map_while(|_| reader.u32()).collect();
    Ok((stitches, colours))
}

enum Next {
    Step,
    End,
    Unknown,
}

/// Calls `command` for anything that isn't a stitch. Returns whether it found
/// the end.
fn read_steps(
    sewing: &mut Sewing,
    data: &[u8],
    mut command: impl FnMut(&mut Sewing, u8, i32, i32) -> Next,
) -> bool {
    let mut reader = Reader::at(data, 0);
    while let Some((first, second)) = reader.pair() {
        if first != COMMAND {
            sewing.stitch(signed(first), -signed(second));
            continue;
        }
        let Some((dx, up)) = reader.pair() else {
            // The end may leave out the distance.
            return matches!(command(sewing, second, 0, 0), Next::End);
        };
        match command(sewing, second, signed(dx), -signed(up)) {
            Next::Step => {}
            Next::End => return true,
            Next::Unknown => return false,
        }
    }
    false
}

fn signed(byte: u8) -> i32 {
    i32::from(byte as i8)
}

fn thread((colour, name, code): (u32, &str, &str)) -> Thread {
    Thread {
        colour: Rgb::from_hex(colour),
        name: Some(name.to_owned()),
        brand: Some("Janome".to_owned()),
        code: Some(code.to_owned()),
    }
}
