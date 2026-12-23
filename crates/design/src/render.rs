//! Draws a design the way it looks when sewn.

use tiny_skia::{Color, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Shader, Stroke, Transform};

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
        self.0.encode_png().ok()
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
    let stroke = Stroke {
        width: line_width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };

    for block in &design.blocks {
        let paints: [Paint; SHADES] =
            std::array::from_fn(|shade| paint(block.thread.colour, shade));
        for run in &block.runs {
            // Neighbouring stitches in the same shade are drawn as one line,
            // which is much faster than drawing each stitch.
            let mut stitches = run.windows(2).peekable();
            while let Some(stitch) = stitches.next() {
                let shade = shade(stitch[0], stitch[1]);
                let mut path = PathBuilder::new();
                let (x, y) = position(stitch[0]);
                path.move_to(x, y);
                let (x, y) = position(stitch[1]);
                path.line_to(x, y);
                while let Some(next) =
                    stitches.next_if(|next| self::shade(next[0], next[1]) == shade)
                {
                    let (x, y) = position(next[1]);
                    path.line_to(x, y);
                }
                if let Some(path) = path.finish() {
                    pixmap.stroke_path(&path, &paints[shade], &stroke, Transform::identity(), None);
                }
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

fn paint(colour: Rgb, shade: usize) -> Paint<'static> {
    let brightness = 0.78 + 0.22 * shade as f32 / (SHADES - 1) as f32;
    let channel = |value: u8| (f32::from(value) * brightness).round() as u8;
    Paint {
        shader: Shader::SolidColor(Color::from_rgba8(
            channel(colour.r),
            channel(colour.g),
            channel(colour.b),
            255,
        )),
        anti_alias: true,
        ..Paint::default()
    }
}
