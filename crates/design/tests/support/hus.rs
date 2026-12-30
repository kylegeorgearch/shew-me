//! Builds HUS and VIP files for tests, so no real designs are needed.
#![allow(dead_code)]

#[path = "pack.rs"]
mod pack;

/// The start of the table that scrambles VIP colours.
const SCRAMBLE: [u8; 12] = [
    0x2E, 0x82, 0xE4, 0x6F, 0x38, 0xA9, 0xDC, 0xC6, 0x7B, 0xB6, 0x28, 0xAC,
];

#[derive(Clone)]
pub struct HusBuilder {
    header: Vec<u8>,
    colours: Vec<u8>,
    count: u32,
    kinds: Vec<u8>,
    across: Vec<u8>,
    up: Vec<u8>,
}

impl HusBuilder {
    /// Colours are numbers in the palette.
    pub fn hus(colours: &[u16]) -> Self {
        let bytes = colours.iter().flat_map(|n| n.to_le_bytes()).collect();
        Self::new(0x00C8_AF5B, colours.len(), bytes)
    }

    /// Up to three colours.
    pub fn vip(colours: &[[u8; 3]]) -> Self {
        let mut bytes = (colours.len() as u32 * 4).to_le_bytes().to_vec();
        let mut previous = 0;
        for (byte, mix) in colours
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 1])
            .zip(SCRAMBLE)
        {
            previous ^= byte ^ mix;
            bytes.push(previous);
        }
        Self::new(0x0190_FC5D, colours.len(), bytes)
    }

    fn new(kind: u32, count: usize, colours: Vec<u8>) -> Self {
        Self {
            header: kind.to_le_bytes().to_vec(),
            colours,
            count: count as u32,
            kinds: Vec::new(),
            across: Vec::new(),
            up: Vec::new(),
        }
    }

    /// `y` increases down the design.
    pub fn stitch(self, dx: i8, dy: i8) -> Self {
        self.step(0x80, dx, dy)
    }

    pub fn jump(self, dx: i8, dy: i8) -> Self {
        self.step(0x81, dx, dy)
    }

    pub fn colour_change(self) -> Self {
        self.step(0x84, 0, 0)
    }

    pub fn trim(self) -> Self {
        self.step(0x88, 0, 0)
    }

    pub fn step(mut self, kind: u8, dx: i8, dy: i8) -> Self {
        self.kinds.push(kind);
        self.across.push(dx as u8);
        self.up.push(-dy as u8);
        self
    }

    pub fn build(self) -> Vec<u8> {
        self.step(0x90, 0, 0).without_end()
    }

    pub fn without_end(self) -> Vec<u8> {
        let lists = [&self.kinds, &self.across, &self.up].map(|list| pack::pack(list));
        let mut data = self.header;
        data.extend((self.kinds.len() as u32).to_le_bytes());
        data.extend(self.count.to_le_bytes());
        data.extend([0; 8]);
        let mut place = 42 + self.colours.len();
        for list in &lists {
            data.extend((place as u32).to_le_bytes());
            place += list.len();
        }
        data.extend([0; 10]);
        data.extend(self.colours);
        data.extend(lists.concat());
        data
    }
}
