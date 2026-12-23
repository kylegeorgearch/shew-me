//! Builds PES files for tests, so no real designs are needed.
#![allow(dead_code)]

pub struct ListedThread {
    pub code: String,
    pub rgb: (u8, u8, u8),
    pub name: String,
    pub brand: String,
}

pub struct PesBuilder {
    version: String,
    label: String,
    header_name: String,
    threads: Vec<ListedThread>,
    colours: Vec<u8>,
    stitches: Vec<u8>,
}

impl PesBuilder {
    pub fn new(version: &str) -> Self {
        Self {
            version: version.into(),
            label: String::new(),
            header_name: String::new(),
            threads: Vec::new(),
            colours: Vec::new(),
            stitches: Vec::new(),
        }
    }

    pub fn label(mut self, label: &str) -> Self {
        self.label = label.into();
        self
    }

    pub fn header_name(mut self, name: &str) -> Self {
        self.header_name = name.into();
        self
    }

    pub fn threads(mut self, threads: Vec<ListedThread>) -> Self {
        self.threads = threads;
        self
    }

    pub fn colours(mut self, colours: &[u8]) -> Self {
        self.colours = colours.to_vec();
        self
    }

    pub fn stitch(mut self, dx: i32, dy: i32) -> Self {
        for distance in [dx, dy] {
            if (-64..64).contains(&distance) {
                self.stitches.push((distance & 0x7F) as u8);
            } else {
                self.long(distance, 0);
            }
        }
        self
    }

    pub fn jump(self, dx: i32, dy: i32) -> Self {
        self.flagged(dx, dy, 0x10)
    }

    pub fn trim(self, dx: i32, dy: i32) -> Self {
        self.flagged(dx, dy, 0x20)
    }

    pub fn colour_change(mut self) -> Self {
        self.stitches.extend([0xFE, 0xB0, 0x01]);
        self
    }

    fn flagged(mut self, dx: i32, dy: i32, flag: u8) -> Self {
        self.long(dx, flag);
        self.long(dy, flag);
        self
    }

    fn long(&mut self, distance: i32, flag: u8) {
        let value = distance & 0xFFF;
        self.stitches
            .extend([0x80 | flag | (value >> 8) as u8, value as u8]);
    }

    pub fn build(self) -> Vec<u8> {
        let mut data = format!("#PES{}", self.version).into_bytes();
        data.extend([0; 4]);
        let version: u16 = self.version.parse().unwrap();
        if version >= 40 {
            data.extend([0; 4]);
            text(&mut data, &self.header_name);
            for _ in 0..4 {
                text(&mut data, "");
            }
        }
        if version >= 50 {
            if version >= 90 {
                data.extend([0; 14]);
                text(&mut data, "Hoop");
            }
            let (before, after) = match version {
                50..=59 => (24, 24),
                60..=79 => (36, 24),
                80..=89 => (38, 26),
                90..=99 => (30, 34),
                _ => (38, 34),
            };
            data.extend(vec![0; before]);
            text(&mut data, "picture.bmp");
            data.extend(vec![0; after]);
            data.extend([0; 6]);
            data.extend((self.threads.len() as u16).to_le_bytes());
            for thread in &self.threads {
                text(&mut data, &thread.code);
                data.extend([thread.rgb.0, thread.rgb.1, thread.rgb.2]);
                data.extend([0; 5]);
                text(&mut data, &thread.name);
                text(&mut data, &thread.brand);
                text(&mut data, "");
            }
        }

        let start = data.len();
        data[8..12].copy_from_slice(&(start as u32).to_le_bytes());
        data.extend(format!("LA:{:<16}\r", self.label).bytes());
        data.resize(start + 48, b' ');
        data.push((self.colours.len() as u8).wrapping_sub(1));
        data.extend(&self.colours);
        data.resize(start + 512, b' ');
        data.extend([0; 16]);
        data.extend(&self.stitches);
        data.extend([0xFF, 0x00]);
        data
    }
}

fn text(data: &mut Vec<u8>, value: &str) {
    data.push(value.len() as u8);
    data.extend(value.bytes());
}
