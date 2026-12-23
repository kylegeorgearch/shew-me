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
