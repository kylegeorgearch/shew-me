//! Draws a design the way it looks when sewn.

use tiny_skia::Pixmap;

use crate::{Design, Point, Rgb};

/// Embroidery thread is about 0.4 mm thick. Units are tenths of a millimetre.
const THREAD_WIDTH: f32 = 4.0;

/// Thinner lines than this look patchy in small previews.
const MIN_LINE_WIDTH: f32 = 1.0;

/// Keeps a mistaken size from using a huge amount of memory.
const MAX_SIDE: u32 = 4096;

/// How many brightness levels thread can have, depending on its direction.
const SHADES: usize = 8;

/// A picture with a transparent background.
pub struct Image(Pixmap);

impl Image {
    pub fn width(&self) -> u32 {
        self.0.width()
    }

    pub fn height(&self) -> u32 {
        self.0.height()
    }

    /// The colour and opacity at a position, or `None` outside the picture.
    pub fn pixel(&self, x: u32, y: u32) -> Option<(Rgb, u8)> {
        let pixel = self.0.pixel(x, y)?.demultiply();
        let colour = Rgb {
            r: pixel.red(),
            g: pixel.green(),
            b: pixel.blue(),
        };
        Some((colour, pixel.alpha()))
    }

    pub fn to_png(&self) -> Option<Vec<u8>> {
        let mut pixels = self.0.clone();
        for pixel in pixels.data_mut().as_chunks_mut::<4>().0 {
            let [r, g, b, a] = *pixel;
            let plain = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, a)?.demultiply();
            *pixel = [plain.red(), plain.green(), plain.blue(), a];
        }
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, self.width(), self.height());
        encoder.set_color(png::ColorType::Rgba);
        // Ten times faster than usual, for files that are only slightly bigger.
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(pixels.data()).ok()?;
        writer.finish().ok()?;
        Some(data)
    }
}

/// Draws the design with its longest side `side` pixels long. Returns `None`
/// when there is nothing to draw.
pub fn render(design: &Design, side: u32) -> Option<Image> {
    let side = side.clamp(1, MAX_SIDE);
    let bounds = design.bounds()?;

    // Leave room for half a line around the outermost stitches.
    let (width, height) = (bounds.width() as f32, bounds.height() as f32);
    let longest = width.max(height);
    let mut scale = side as f32 / (longest + THREAD_WIDTH);
    let mut line_width = THREAD_WIDTH * scale;
    if line_width < MIN_LINE_WIDTH {
        line_width = MIN_LINE_WIDTH;
        scale = (side as f32 - line_width) / longest;
    }
    let pixels = |length: f32| ((length * scale + line_width).round() as u32).clamp(1, side);
    let mut pixmap = Pixmap::new(pixels(width), pixels(height))?;

    let position = |point: Point| {
        let x = (i64::from(point.x) - i64::from(bounds.min.x)) as f32;
        let y = (i64::from(point.y) - i64::from(bounds.min.y)) as f32;
        (x * scale + line_width / 2.0, y * scale + line_width / 2.0)
    };
    for block in &design.blocks {
        let colours: [Rgb; SHADES] =
            std::array::from_fn(|shade| shaded(block.thread.colour, shade));
        for run in &block.runs {
            for stitch in run.windows(2) {
                let colour = colours[shade(stitch[0], stitch[1])];
                let (from, to) = (position(stitch[0]), position(stitch[1]));
                draw_line(&mut pixmap, from, to, line_width / 2.0, colour);
            }
        }
    }
    Some(Image(pixmap))
}

/// Thread catches the light differently depending on its direction. Without
/// this, areas filled with one colour look completely flat.
fn shade(from: Point, to: Point) -> usize {
    let dx = (i64::from(to.x) - i64::from(from.x)) as f32;
    let dy = (i64::from(to.y) - i64::from(from.y)) as f32;
    let length = dx.hypot(dy);
    if length == 0.0 {
        return SHADES / 2;
    }
    // 1 along the light, 0 across it. Sewing back and forth looks the same.
    let along = ((dx - dy) / (length * std::f32::consts::SQRT_2)).abs();
    ((along * SHADES as f32) as usize).min(SHADES - 1)
}

fn shaded(colour: Rgb, shade: usize) -> Rgb {
    let brightness = 0.78 + 0.22 * shade as f32 / (SHADES - 1) as f32;
    let channel = |value: u8| (f32::from(value) * brightness).round() as u8;
    Rgb {
        r: channel(colour.r),
        g: channel(colour.g),
        b: channel(colour.b),
    }
}

/// Draws a straight line with round ends. A design has thousands of these, and
/// this is many times faster than a drawing library that can fill any shape.
fn draw_line(pixmap: &mut Pixmap, from: (f32, f32), to: (f32, f32), radius: f32, colour: Rgb) {
    let length = (to.0 - from.0).hypot(to.1 - from.1);
    // The direction of the line. A dot can have any.
    let (dx, dy) = if length > 0.0 {
        ((to.0 - from.0) / length, (to.1 - from.1) / length)
    } else {
        (1.0, 0.0)
    };
    // Pixels whose middle is within this distance are at least partly covered.
    let reach = radius + 0.5;
    let (left, right) = (from.0.min(to.0) - reach, from.0.max(to.0) + reach);
    let (top, bottom) = (from.1.min(to.1) - reach, from.1.max(to.1) + reach);
    let width = pixmap.width() as usize;
    let rows = pixels_between(top, bottom, pixmap.height() as usize);
    let new = [colour.r, colour.g, colour.b, 255];

    let data = pixmap.data_mut().chunks_exact_mut(width * 4);
    for (y, row) in data.enumerate().take(rows.end).skip(rows.start) {
        let py = y as f32 + 0.5 - from.1;
        // Where this row is within reach of the line, if it went on for ever.
        let (mut start, mut end) = (left, right);
        if dy.abs() > 0.001 {
            let middle = from.0 + py * dx / dy;
            let reach = reach / dy.abs();
            (start, end) = (start.max(middle - reach), end.min(middle + reach));
        }
        let columns = pixels_between(start, end, width);
        let first = columns.start;
        let Some(pixels) = row.get_mut(first * 4..columns.end * 4) else {
            continue;
        };
        for (x, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let px = (first + x) as f32 + 0.5 - from.0;
            let along = px * dx + py * dy;
            let aside = (px * dy - py * dx).abs();
            // Past the ends, measure from the end instead.
            let past = (-along).max(along - length);
            let distance = if past > 0.0 {
                (past * past + aside * aside).sqrt()
            } else {
                aside
            };
            let cover = reach - distance;
            if cover >= 1.0 {
                *pixel = new;
            } else if cover > 0.0 {
                // Colours are stored already multiplied by their opacity.
                let cover = (cover * 256.0) as u32;
                for (old, new) in pixel.iter_mut().zip(new) {
                    let sum = u32::from(new) * cover + u32::from(*old) * (256 - cover);
                    *old = (sum >> 8) as u8;
                }
            }
        }
    }
}

/// The pixels with their middle between two positions, and perhaps one more at
/// each end. Conversions stop at zero, so none are outside the picture.
fn pixels_between(low: f32, high: f32, limit: usize) -> std::ops::Range<usize> {
    (low - 0.5) as usize..((high + 0.5) as usize).min(limit)
}
