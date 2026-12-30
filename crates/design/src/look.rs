//! A small picture of a design without its colours, for telling whether two
//! designs look the same.

use crate::Design;

const SIDE: usize = 48;

/// Thread seen from above, on the top layer: how much of each place it covers,
/// then which way it runs. Directions are doubled, so that sewing back and forth
/// is the same.
const PARTS: usize = 3;

/// Longer stitches than this, in tenths of a millimetre, are really jumps. Some
/// types of file don't say which is which.
const LONGEST_STITCH: f32 = 120.0;

/// Pictures are compared an area at a time, with sides this long. One letter in
/// a big design hardly changes the whole picture, but does change its own area.
const AREA: usize = 8;

/// What a design looks like, whatever its colours. Takes about 7 KB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look(Vec<[i8; PARTS]>);

impl Look {
    /// `None` when there is nothing to see.
    pub fn of(design: &Design) -> Option<Self> {
        let bounds = design.bounds()?;
        let (width, height) = (bounds.width() as f32, bounds.height() as f32);
        let longest = width.max(height).max(1.0);
        let scale = (SIDE - 1) as f32 / longest;
        // Centred, so that designs of different shapes don't line up by chance.
        let place = |value: i32, min: i32, length: f32| {
            let offset = (i64::from(value) - i64::from(min)) as f32;
            (offset + (longest - length) / 2.0) * scale
        };
        let mut picture = vec![[0.0; PARTS]; SIDE * SIDE];
        let mut is_empty = true;
        for stitch in design.runs().flat_map(|run| run.windows(2)) {
            let [from, to] = [stitch[0], stitch[1]].map(|point| {
                (
                    place(point.x, bounds.min.x, width),
                    place(point.y, bounds.min.y, height),
                )
            });
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let length = dx.hypot(dy);
            if length == 0.0 || length > LONGEST_STITCH * scale {
                continue;
            }
            is_empty = false;
            let square = length * length;
            let thread = [1.0, (dx * dx - dy * dy) / square, 2.0 * dx * dy / square];
            // Two or more steps for each pixel it crosses.
            let steps = (length * 2.0).ceil();
            // Later stitches cover up earlier ones, a little at a time.
            let cover = length / steps * 0.9;
            for step in 0..steps as usize {
                let along = (step as f32 + 0.5) / steps;
                let x = (from.0 + dx * along).round() as usize;
                let y = (from.1 + dy * along).round() as usize;
                let pixel = &mut picture[y.min(SIDE - 1) * SIDE + x.min(SIDE - 1)];
                for (old, new) in pixel.iter_mut().zip(thread) {
                    *old += (new - *old) * cover;
                }
            }
        }
        (!is_empty).then(|| Self(blurred(&picture)))
    }

    /// How different the least similar areas are: 0 when they look the same,
    /// and about 1 when one has thread where the other doesn't.
    pub fn difference(&self, other: &Self) -> f32 {
        let apart: Vec<f32> = (self.0.iter().zip(&other.0))
            .map(|(a, b)| {
                let square = |(a, b): (&i8, &i8)| (i32::from(*a) - i32::from(*b)).pow(2);
                (a.iter().zip(b).map(square).sum::<i32>() as f32).sqrt()
            })
            .collect();
        let mut most = 0.0_f32;
        for top in 0..=SIDE - AREA {
            for left in 0..=SIDE - AREA {
                let rows = (top..top + AREA).map(|y| y * SIDE + left);
                let sum = rows.map(|start| apart[start..start + AREA].iter().sum::<f32>());
                most = most.max(sum.sum());
            }
        }
        most / (AREA * AREA) as f32 / f32::from(i8::MAX)
    }
}

/// So that thread lying slightly to one side makes little difference.
fn blurred(picture: &[[f32; PARTS]]) -> Vec<[i8; PARTS]> {
    const WEIGHTS: [f32; 3] = [0.25, 0.5, 0.25];
    let mut result = Vec::with_capacity(picture.len());
    for y in 0..SIDE {
        for x in 0..SIDE {
            let mut sum = [0.0; PARTS];
            for (row, down) in (y..).zip(WEIGHTS) {
                for (column, across) in (x..).zip(WEIGHTS) {
                    // One less, as these start a pixel early.
                    let inside = (1..=SIDE).contains(&row) && (1..=SIDE).contains(&column);
                    if inside {
                        let pixel = picture[(row - 1) * SIDE + column - 1];
                        for (sum, part) in sum.iter_mut().zip(pixel) {
                            *sum += part * down * across;
                        }
                    }
                }
            }
            result.push(sum.map(|part| (part * f32::from(i8::MAX)).round() as i8));
        }
    }
    result
}
