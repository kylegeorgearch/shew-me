//! Builds DST files for tests, so no real designs are needed.
#![allow(dead_code)]

pub struct DstBuilder {
    header: String,
    steps: Vec<u8>,
}

impl DstBuilder {
    pub fn new(name: &str) -> Self {
        Self {
            header: format!("LA:{name:<16}\r"),
            steps: Vec::new(),
        }
    }

    /// Adds a line to the header, such as "ST:      5".
    pub fn header(mut self, line: &str) -> Self {
        self.header.push_str(line);
        self.header.push('\r');
        self
    }

    /// Leaves out the header, as some files do.
    pub fn without_header(mut self) -> Self {
        self.header.clear();
        self
    }

    /// `y` increases down the design. Up to 121 each way.
    pub fn stitch(self, dx: i32, dy: i32) -> Self {
        self.step(dx, dy, 0b0000_0011)
    }

    pub fn jump(self, dx: i32, dy: i32) -> Self {
        self.step(dx, dy, 0b1000_0011)
    }

    pub fn colour_change(self) -> Self {
        self.step(0, 0, 0b1100_0011)
    }

    pub fn sequins(self) -> Self {
        self.step(0, 0, 0b0100_0011)
    }

    fn step(mut self, dx: i32, dy: i32, kind: u8) -> Self {
        // For each size: the byte, then the bits for more and less.
        const X: [(i32, usize, u8, u8); 5] = [
            (81, 2, 2, 3),
            (27, 1, 2, 3),
            (9, 0, 2, 3),
            (3, 1, 0, 1),
            (1, 0, 0, 1),
        ];
        const Y: [(i32, usize, u8, u8); 5] = [
            (81, 2, 5, 4),
            (27, 1, 5, 4),
            (9, 0, 5, 4),
            (3, 1, 7, 6),
            (1, 0, 7, 6),
        ];
        let mut bytes = [0, 0, kind];
        for (mut left, sizes) in [(dx, X), (-dy, Y)] {
            assert!(left.abs() <= 121, "too far for one step");
            for (size, byte, more, less) in sizes {
                // What the smaller sizes can still make up between them.
                let rest = (size - 1) / 2;
                if left > rest {
                    bytes[byte] |= 1 << more;
                    left -= size;
                } else if left < -rest {
                    bytes[byte] |= 1 << less;
                    left += size;
                }
            }
            assert_eq!(left, 0);
        }
        self.steps.extend(bytes);
        self
    }

    pub fn build(self) -> Vec<u8> {
        let mut data = self.without_end();
        data.extend([0, 0, 0xF3]);
        data
    }

    pub fn without_end(self) -> Vec<u8> {
        let mut data = self.header.into_bytes();
        data.resize(512, b' ');
        data.extend(self.steps);
        data
    }
}
