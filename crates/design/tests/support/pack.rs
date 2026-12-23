//! Compresses data the way HUS and VIP files do.

use std::collections::BTreeSet;

const END: usize = 510;

enum Token {
    Byte(u8),
    Copy { length: usize, back: usize },
}

pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    // More than one block, to test going from one to the next.
    let tokens = tokens(data);
    for block in tokens.chunks(300) {
        write_block(&mut bits, block);
    }
    bits.bytes
}

fn tokens(data: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let same = |back: usize| {
            (0..256.min(data.len() - at))
                .take_while(|&index| data[at + index] == data[at + index - back])
                .count()
        };
        let best = (1..=at.min(600)).map(|back| (same(back), back)).max();
        match best {
            Some((length, back)) if length >= 3 => {
                tokens.push(Token::Copy { length, back });
                at += length;
            }
            _ => {
                tokens.push(Token::Byte(data[at]));
                at += 1;
            }
        }
    }
    tokens
}

fn write_block(bits: &mut Bits, tokens: &[Token]) {
    let symbol = |token: &Token| match token {
        Token::Byte(byte) => usize::from(*byte),
        Token::Copy { length, .. } => length + 253,
    };
    let used: BTreeSet<usize> = tokens.iter().map(symbol).chain([END]).collect();
    // The first three get short codes, and the rest share what's left.
    let rest = 1 + usize::BITS as usize - used.len().leading_zeros() as usize;
    let mut lengths = vec![0; END + 1];
    for (index, &symbol) in used.iter().enumerate() {
        lengths[symbol] = [2, 3, 4].get(index).copied().unwrap_or(rest.max(4));
    }

    bits.put(tokens.len(), 16);
    // The codes for the lengths. All 19 are five bits long.
    bits.put(19, 5);
    for index in 0..19 {
        if index == 3 {
            bits.put(0, 2);
        }
        bits.put(5, 3);
    }
    bits.put(lengths.len(), 9);
    let mut index = 0;
    while index < lengths.len() {
        let unused = lengths[index..].iter().take_while(|&&n| n == 0).count();
        match unused {
            0 => {
                bits.put(lengths[index] + 2, 5);
                index += 1;
            }
            1..3 => {
                bits.put(0, 5);
                index += 1;
            }
            3..20 => {
                let skipped = unused.min(18);
                bits.put(1, 5);
                bits.put(skipped - 3, 4);
                index += skipped;
            }
            _ => {
                bits.put(2, 5);
                bits.put(unused - 20, 9);
                index += unused;
            }
        }
    }
    // The first two distances have shorter and longer codes than the others.
    let distances = [1, 8, 4, 4, 4, 4, 4, 4, 5, 6, 7];
    bits.put(distances.len(), 5);
    for length in distances {
        if length < 7 {
            bits.put(length, 3);
        } else {
            // Three ones, then one more for each extra, then a zero.
            bits.put(7, 3);
            bits.put((1 << (length - 7)) - 1, length - 7);
            bits.put(0, 1);
        }
    }

    for token in tokens {
        bits.code(&lengths, symbol(token));
        if let Token::Copy { back, .. } = token {
            let distance = back - 1;
            let size = (usize::BITS - distance.leading_zeros()) as usize;
            bits.code(&distances, size);
            if size > 1 {
                bits.put(distance - (1 << (size - 1)), size - 1);
            }
        }
    }
}

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    count: usize,
}

impl Bits {
    fn put(&mut self, value: usize, count: usize) {
        for place in (0..count).rev() {
            if self.count.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let bit = (value >> place & 1) as u8;
            *self.bytes.last_mut().unwrap() |= bit << (7 - self.count % 8);
            self.count += 1;
        }
    }

    /// Works out a symbol's code from all the lengths, then writes it.
    fn code(&mut self, lengths: &[usize], symbol: usize) {
        let length = lengths[symbol];
        assert!(length > 0);
        // How much of all the codes comes before this one, in units of its size.
        let before: usize = (0..lengths.len())
            .filter(|&other| {
                let other = (lengths[other], other);
                other.0 > 0 && other < (length, symbol)
            })
            .map(|other| 1 << (32 - lengths[other]))
            .sum();
        self.put(before >> (32 - length), length);
    }
}
