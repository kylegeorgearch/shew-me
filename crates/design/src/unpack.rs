//! Unpacks the compressed parts of HUS and VIP files.
//!
//! Like a zip file, repeated parts are stored as "go back this far and copy this
//! much", with short codes for whatever is used most. The layout follows
//! pyembroidery's reader (see THIRD_PARTY.md).

/// No code can be longer than this.
const MAX_LENGTH: usize = 16;

/// The first symbol that means "copy from earlier" instead of a plain byte.
const COPY: usize = 256;
const END: usize = 510;
const SHORTEST_COPY: usize = 3;

/// Unpacks up to `limit` bytes. Fewer means that the data is damaged, or was
/// marked as ending early.
pub(crate) fn unpack(data: &[u8], limit: usize) -> Vec<u8> {
    let mut output = Vec::new();
    // Stops at the first thing that makes no sense, and keeps what came before.
    let _ = unpack_into(&mut output, &mut Bits { data, position: 0 }, limit);
    output.truncate(limit);
    output
}

fn unpack_into(output: &mut Vec<u8>, bits: &mut Bits, limit: usize) -> Option<()> {
    while !bits.is_finished() && output.len() < limit {
        let symbols = bits.take(16);
        let lengths = read_length_codes(bits)?;
        let symbol_codes = read_symbol_codes(bits, &lengths)?;
        let distances = read_distance_codes(bits)?;
        for _ in 0..symbols {
            if output.len() >= limit {
                break;
            }
            // Not `is_finished`, as some symbols take no space.
            let symbol = symbol_codes.read(bits).filter(|_| !bits.is_overrun())?;
            if symbol < COPY {
                output.push(symbol as u8);
                continue;
            }
            if symbol == END {
                return None;
            }
            let length = symbol - COPY + SHORTEST_COPY;
            let back = 1 + match distances.read(bits)? {
                0 => 0,
                size => (1 << (size - 1)) + bits.take(size - 1),
            };
            let start = output.len().checked_sub(back)?;
            // One at a time, as it may copy what it has just added.
            for index in start..start + length {
                output.push(output[index]);
            }
        }
    }
    Some(())
}

/// The codes used to write the lengths of the symbol codes.
fn read_length_codes(bits: &mut Bits) -> Option<Codes> {
    let count = bits.take(5);
    if count == 0 {
        return Some(Codes::only(bits.take(5)));
    }
    let mut lengths = vec![0; count];
    let mut index = 0;
    while index < count {
        if index == 3 {
            index += bits.take(2);
        }
        *lengths.get_mut(index)? = bits.length();
        index += 1;
    }
    Codes::new(&lengths)
}

fn read_symbol_codes(bits: &mut Bits, length_codes: &Codes) -> Option<Codes> {
    let count = bits.take(9);
    if count == 0 {
        return Some(Codes::only(bits.take(9)));
    }
    let mut lengths = vec![0; count];
    let mut index = 0;
    while index < count {
        // Most symbols aren't used, so there are short ways to skip them.
        index += match length_codes.read(bits)? {
            0 => 1,
            1 => 3 + bits.take(4),
            2 => 20 + bits.take(9),
            length => {
                lengths[index] = length - 2;
                1
            }
        };
    }
    Codes::new(&lengths)
}

fn read_distance_codes(bits: &mut Bits) -> Option<Codes> {
    let count = bits.take(5);
    if count == 0 {
        // Bigger distances than this can't be real.
        return Some(bits.take(5))
            .filter(|&size| size <= MAX_LENGTH)
            .map(Codes::only);
    }
    let lengths: Vec<usize> = (0..count).map(|_| bits.length()).collect();
    Codes::new(&lengths)
}

/// Reads from the top bit of each byte down. Anything past the end is zero.
struct Bits<'a> {
    data: &'a [u8],
    position: usize,
}

impl Bits<'_> {
    fn is_finished(&self) -> bool {
        self.position >= self.data.len() * 8
    }

    /// Something was read that isn't there.
    fn is_overrun(&self) -> bool {
        self.position > self.data.len() * 8
    }

    /// The next `count` bits, as a number.
    fn take(&mut self, count: usize) -> usize {
        (0..count).fold(0, |value, _| value << 1 | self.bit())
    }

    fn bit(&mut self) -> usize {
        let byte = self.data.get(self.position / 8).copied().unwrap_or(0);
        let bit = byte >> (7 - self.position % 8) & 1;
        self.position += 1;
        usize::from(bit)
    }

    /// Three bits, or more if they are all ones.
    fn length(&mut self) -> usize {
        let mut length = self.take(3);
        if length == 7 {
            while length < 20 && self.bit() == 1 {
                length += 1;
            }
        }
        length
    }
}

/// Codes of different lengths (canonical Huffman codes). Only the lengths are
/// stored. Shorter codes come first, then lower symbols.
struct Codes {
    /// How many codes there are of each length.
    counts: [usize; MAX_LENGTH + 1],
    /// In the order of their codes.
    symbols: Vec<usize>,
}

impl Codes {
    /// There's only one symbol, so it takes no space.
    fn only(symbol: usize) -> Self {
        let mut counts = [0; MAX_LENGTH + 1];
        counts[0] = 1;
        Self {
            counts,
            symbols: vec![symbol],
        }
    }

    /// A length of zero means a symbol isn't used.
    fn new(lengths: &[usize]) -> Option<Self> {
        let mut counts = [0; MAX_LENGTH + 1];
        for &length in lengths.iter().filter(|&&length| length > 0) {
            *counts.get_mut(length)? += 1;
        }
        let mut symbols: Vec<usize> = (0..lengths.len())
            .filter(|&symbol| lengths[symbol] > 0)
            .collect();
        symbols.sort_by_key(|&symbol| lengths[symbol]);
        Some(Self { counts, symbols })
    }

    fn read(&self, bits: &mut Bits) -> Option<usize> {
        let mut code = 0;
        // The first code of this length, and where its symbol is.
        let (mut first, mut start) = (0, 0);
        for (length, &count) in self.counts.iter().enumerate() {
            if length > 0 {
                code = code << 1 | bits.bit();
                first <<= 1;
            }
            if code < first + count {
                return self.symbols.get(start + code.checked_sub(first)?).copied();
            }
            first += count;
            start += count;
        }
        None
    }
}
