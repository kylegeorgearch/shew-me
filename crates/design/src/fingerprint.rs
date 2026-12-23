//! A small summary of where a design is stitched, for spotting similar designs.

use crate::Design;

const GRID: usize = 16;

/// How densely each part of the design is stitched, as a grid of rows.
///
/// Colours, size and position make no difference, and changing a few stitches
/// changes it only slightly. That makes it suitable for finding the same design
/// in different colours, by comparing fingerprints with `difference`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint([u8; GRID * GRID]);

impl Fingerprint {
    /// `None` when the design has no stitches.
    pub fn of(design: &Design) -> Option<Self> {
        let bounds = design.bounds()?;
        let longest = bounds.width().max(bounds.height()).max(1);
        // Centred, so that designs of different shapes don't line up by chance.
        let cell = |value: i32, min: i32, length: i64| {
            let offset = i64::from(value) - i64::from(min) + (longest - length) / 2;
            ((offset * GRID as i64 / longest) as usize).min(GRID - 1)
        };
        let mut counts = [0_u64; GRID * GRID];
        for point in design.runs().flatten() {
            let x = cell(point.x, bounds.min.x, bounds.width());
            let y = cell(point.y, bounds.min.y, bounds.height());
            counts[y * GRID + x] += 1;
        }
        let most = counts.iter().copied().max().unwrap_or(1).max(1);
        Some(Self(counts.map(|count| (count * 255 / most) as u8)))
    }

    /// `None` if these didn't come from `as_bytes`.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// 0 for the same stitching, up to 1 for nothing in common.
    pub fn difference(&self, other: &Self) -> f64 {
        let pairs = || self.0.iter().zip(&other.0);
        let apart: u64 = pairs().map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        let total: u64 = pairs().map(|(a, b)| u64::from(*a.max(b))).sum();
        apart as f64 / total.max(1) as f64
    }
}
