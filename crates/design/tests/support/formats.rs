//! Writes the same design in many formats, so no real designs are needed.
#![allow(dead_code)]

#[derive(Debug, Clone, Copy)]
pub enum Step {
    /// `y` increases down the design.
    Stitch(i8, i8),
    Jump(i8, i8),
    Trim,
    Change,
}

/// Colours are numbers in the palette.
pub fn jef(colours: &[i32], steps: &[Step]) -> Vec<u8> {
    let mut data = vec![0; 116];
    data[0..4].copy_from_slice(&(116 + colours.len() as u32 * 4).to_le_bytes());
    data[24..28].copy_from_slice(&(colours.len() as u32).to_le_bytes());
    data.extend(colours.iter().flat_map(|colour| colour.to_le_bytes()));
    data.extend(janome(steps));
    data.extend([0x80, 0x10]);
    data
}

pub fn jpx(steps: &[Step]) -> Vec<u8> {
    let mut data = vec![0; 60];
    data[0] = 64;
    data[32] = 1;
    data.extend([5, 0, 0, 0]);
    data.extend(janome(steps));
    data.extend([0x80, 0x10, 0, 0]);
    data
}

pub fn sew(colours: &[u16], steps: &[Step]) -> Vec<u8> {
    let mut data = (colours.len() as u16).to_le_bytes().to_vec();
    data.extend(colours.iter().flat_map(|colour| colour.to_le_bytes()));
    data.resize(0x1D78, 0);
    data.extend(janome(steps));
    data.extend([0x80, 0x10]);
    data
}

/// There's no command to trim, so it's three jumps that end up back here.
fn janome(steps: &[Step]) -> Vec<u8> {
    let jump = |dx: i8, dy: i8| vec![0x80, 0x02, dx as u8, -dy as u8];
    let write = |step: &Step| match *step {
        Step::Stitch(dx, dy) => vec![dx as u8, -dy as u8],
        Step::Jump(dx, dy) => jump(dx, dy),
        Step::Trim => [jump(9, 0), jump(-9, 0), jump(0, 0)].concat(),
        Step::Change => vec![0x80, 0x01, 0, 0],
    };
    steps.iter().flat_map(write).collect()
}

pub fn exp(steps: &[Step]) -> Vec<u8> {
    let write = |step: &Step| match *step {
        Step::Stitch(dx, dy) => vec![dx as u8, -dy as u8],
        Step::Jump(dx, dy) => vec![0x80, 0x04, dx as u8, -dy as u8],
        Step::Trim => vec![0x80, 0x80, 7, 0],
        Step::Change => vec![0x80, 0x01, 0, 0],
    };
    steps.iter().flat_map(write).collect()
}

pub fn xxx(colours: &[[u8; 3]], steps: &[Step]) -> Vec<u8> {
    let mut data = vec![0; 0x100];
    data[0x27] = colours.len() as u8;
    for step in steps {
        match *step {
            Step::Stitch(dx, dy) => data.extend([dx as u8, -dy as u8]),
            Step::Jump(dx, dy) => {
                data.push(0x7D);
                data.extend(i16::from(dx).to_le_bytes());
                data.extend((-i16::from(dy)).to_le_bytes());
            }
            Step::Trim => data.extend([0x7F, 0x03, 0, 0]),
            Step::Change => data.extend([0x7F, 0x08, 0, 0]),
        }
    }
    data.extend([0x7F, 0x7F, 0x02, 0x14, 0, 0]);
    data.extend(colours.iter().flat_map(|&[r, g, b]| [0, r, g, b]));
    data
}

/// The middle is at (30, 40), in tenths of a millimetre.
pub fn vp3(colours: &[[u8; 3]], steps: &[Step]) -> Vec<u8> {
    let text = |text: &str| {
        let mut data = (text.len() as u16).to_be_bytes().to_vec();
        data.extend(text.bytes());
        data
    };
    let place = |x: i32, y: i32| {
        let (x, y) = (x * 100, -y * 100);
        [x.to_be_bytes(), y.to_be_bytes()].concat()
    };
    let (middle_x, middle_y) = (30, 40);
    let mut data = b"%vsm%\0".to_vec();
    data.extend(text("Program"));
    data.extend([0; 7]);
    data.extend(text("Notes"));
    data.extend([0; 32]);
    data.extend(place(middle_x, middle_y));
    data.extend([0; 27]);
    data.extend(text(""));
    data.extend([0; 24]);
    data.extend(text("Program"));
    data.extend((colours.len() as u16).to_be_bytes());

    let mut needle = (0, 0);
    let sections = steps.split(|step| matches!(step, Step::Change));
    for (&[r, g, b], steps) in colours.iter().zip(sections) {
        // A jump at the start is stored as where the section starts.
        let (start, steps) = match steps {
            [Step::Jump(dx, dy), rest @ ..] => ((i32::from(*dx), i32::from(*dy)), rest),
            _ => ((0, 0), steps),
        };
        needle = (needle.0 + start.0, needle.1 + start.1);
        let mut section = place(needle.0 - middle_x, needle.1 - middle_y);
        section.extend([1, 0, r, g, b, 0, 0, 0, 5, 40]);
        section.extend([text("1234"), text("Red"), text("Isacord")].concat());
        section.extend([0; 18]);
        for step in steps {
            match *step {
                Step::Stitch(dx, dy) => {
                    needle = (needle.0 + i32::from(dx), needle.1 + i32::from(dy));
                    if dx == 100 {
                        section.extend([0x80, 0x01, 0, 100, 0, dy as u8, 0x80, 0x02]);
                    } else {
                        section.extend([dx as u8, dy as u8]);
                    }
                }
                Step::Trim => section.extend([0x80, 0x03]),
                Step::Jump(..) | Step::Change => panic!("VP3 can't do this here"),
            }
        }
        data.extend([0, 5, 0]);
        data.extend((section.len() as u32).to_be_bytes());
        data.extend(section);
    }
    data
}

/// Distances must be multiples of 5, as positions are in sixths of a millimetre.
pub fn pcs(colours: &[[u8; 3]], steps: &[Step]) -> Vec<u8> {
    let mut data = vec![b'2', 3];
    data.extend((colours.len() as u16).to_le_bytes());
    // Stored backwards, as changes say which colour is next.
    data.extend(colours.iter().rev().flat_map(|&[r, g, b]| [r, g, b, 0]));
    let mut needle = (0, 0);
    let mut write = |(dx, dy): (i8, i8), kind: u8| {
        needle = (needle.0 + i32::from(dx), needle.1 + i32::from(dy));
        let mut step = Vec::new();
        for value in [needle.0, -needle.1] {
            assert_eq!(value % 5, 0);
            step.push(0);
            step.extend(&(value * 3 / 5).to_le_bytes()[..3]);
        }
        step.push(kind);
        step
    };
    let mut colour = colours.len() as u8;
    let mut change = || {
        colour -= 1;
        vec![colour, 0, 0, 0, 0, 0, 0, 0, 3]
    };
    let mut written = change();
    for step in steps {
        written.extend(match *step {
            Step::Stitch(dx, dy) => write((dx, dy), 0),
            Step::Jump(dx, dy) => write((dx, dy), 4),
            Step::Trim => (0..3).flat_map(|_| write((0, 0), 4)).collect(),
            Step::Change => change(),
        });
    }
    let count = written.len() / 9 - colours.len();
    data.extend((count as u16).to_le_bytes());
    data.extend(written);
    // Real files end with something that looks like a stitch at 0, 0.
    data.extend([0; 14]);
    data
}

pub fn emd(steps: &[Step]) -> Vec<u8> {
    let mut data = vec![0; 0x30];
    data.extend([0x80, 0x7D]);
    for step in steps {
        match *step {
            Step::Stitch(dx, dy) => data.extend([dx as u8, -dy as u8]),
            Step::Jump(dx, dy) => data.extend([0x80, 0x80, dx as u8, -dy as u8]),
            Step::Trim => data.extend([0x80, 0xAD]),
            Step::Change => data.extend([0x80, 0x2A]),
        }
    }
    data.extend([0x80, 0x90, 0x80, 0xFD]);
    data
}

pub const SHV_START: &[u8; 0x56] =
    b"Embroidery disk created using software licensed from Viking Sewing Machines AB, Sweden";

/// There's no command to trim. Colours are numbers in the palette.
pub fn shv(name: &str, colours: &[u8], steps: &[Step]) -> Vec<u8> {
    shv_with(SHV_START, (4, 5), name, colours, steps)
}

/// The size is that of the picture at the start.
pub fn shv_with(
    start: &[u8; 0x56],
    (width, height): (u16, u16),
    name: &str,
    colours: &[u8],
    steps: &[Step],
) -> Vec<u8> {
    let mut data = start.to_vec();
    data.push(name.len() as u8);
    data.extend(name.bytes());
    if let (Ok(width), Ok(height)) = (u8::try_from(width), u8::try_from(height)) {
        data.extend([width, height]);
        data.extend([width / 2, height / 2].repeat(2));
    } else {
        data.extend([255, 255, 1]);
        let middle = [width / 2, height / 2];
        let places = [[width, height], middle, middle];
        data.extend(places.iter().flatten().flat_map(|n| n.to_be_bytes()));
    }
    let picture = usize::from(width) * usize::from(height).div_ceil(2);
    data.resize(data.len() + picture, 0x77);
    data.push(colours.len() as u8);
    data.extend([0; 18]);
    let sections: Vec<Vec<u8>> = steps
        .split(|step| matches!(step, Step::Change))
        .map(|steps| steps.iter().flat_map(shv_step).collect())
        .collect();
    for (colour, section) in colours.iter().zip(&sections) {
        data.extend((section.len() as u32 / 2).to_be_bytes());
        data.push(*colour);
        data.extend([0; 9]);
    }
    data.truncate(data.len() - 2);
    data.extend(sections.concat());
    data
}

fn shv_step(step: &Step) -> Vec<u8> {
    match *step {
        Step::Stitch(dx, dy) => vec![dx as u8, dy as u8],
        Step::Jump(dx, dy) => {
            let far = |distance: i8| i16::from(distance).to_be_bytes();
            [&[0x80, 1][..], &far(dx), &far(dy), &[0x80, 2]].concat()
        }
        Step::Trim | Step::Change => panic!("SHV can't do this here"),
    }
}

/// `y` is the first distance for 10O and FXY, and goes up.
pub fn toyota(steps: &[Step]) -> Vec<u8> {
    let far = |kind: u8, dx: i8, dy: i8| {
        let across = if dx < 0 { 0x20 } else { 0 };
        let down = if dy > 0 { 0x40 } else { 0 };
        vec![kind | across | down, dy.unsigned_abs(), dx.unsigned_abs()]
    };
    let write = |step: &Step| match *step {
        Step::Stitch(dx, dy) => far(0x80, dx, dy),
        Step::Jump(dx, dy) => far(0x90, dx, dy),
        Step::Trim => vec![0x81, 0, 0],
        Step::Change => vec![0x85, 0, 0],
    };
    let mut data = vec![0x8A, 0, 0];
    data.extend(steps.iter().flat_map(write));
    data.extend([0x87, 0, 0]);
    data
}

pub fn fxy(steps: &[Step]) -> Vec<u8> {
    let far = |kind: u8, dx: i8, dy: i8| {
        let across = if dx < 0 { 0x40 } else { 0 };
        let down = if dy > 0 { 0x20 } else { 0 };
        vec![dy.unsigned_abs(), dx.unsigned_abs(), kind | across | down]
    };
    let write = |step: &Step| match *step {
        Step::Stitch(dx, dy) => far(0x80, dx, dy),
        Step::Jump(dx, dy) => far(0x81, dx, dy),
        Step::Trim => vec![0, 0, 0x9B],
        Step::Change => vec![0, 0, 0x83],
    };
    let mut data = vec![0; 0x100];
    data.extend(steps.iter().flat_map(write));
    data
}

/// Colours are numbers in the Brother palette.
pub fn phc(colours: &[u8], steps: &[Step]) -> Vec<u8> {
    let mut data = vec![0; 0x4D];
    data.extend((colours.len() as u16).to_le_bytes());
    data.extend(colours);
    // The stitches are found by way of two sections before them.
    let sections = data.len() as u16;
    data[0x2B] = 3;
    data[0x30..0x32].copy_from_slice(&(sections - 3).to_le_bytes());
    data.extend([4, 0, 9, 9, 9, 9]);
    data.extend([5, 0, 0, 0, 9, 9, 9, 9, 9]);
    data.extend([0; 10]);
    data.push(colours.len() as u8);
    data.extend(vec![0; colours.len() + 0x1D]);
    let long = |flag: u8, distance: i8| {
        let value = i32::from(distance) & 0xFFF;
        [0x80 | flag | (value >> 8) as u8, value as u8]
    };
    for step in steps {
        match *step {
            Step::Stitch(dx, dy) => data.extend([long(0, dx), long(0, dy)].concat()),
            Step::Jump(dx, dy) => data.extend([long(0x10, dx), long(0x10, dy)].concat()),
            Step::Trim => data.extend([long(0x20, 0), long(0x20, 0)].concat()),
            Step::Change => data.extend([0xFE, 0xB0, 1]),
        }
    }
    data.extend([0xFF, 0]);
    data
}
