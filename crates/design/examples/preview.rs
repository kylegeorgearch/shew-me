//! Saves a PNG preview of a design and says how long each step took.
//!
//! `cargo run --release -p shew-design --example preview -- <file> <side> <output.png>`

use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, side, output] = args.as_slice() else {
        return Err("usage: preview <file> <side> <output.png>".into());
    };
    let data = std::fs::read(input)?;
    let start = Instant::now();
    let design = shew_design::read(&data)?;
    let read = start.elapsed();
    let image = shew_design::render(&design, side.parse()?).ok_or("there are no stitches")?;
    let drawn = start.elapsed();
    let png = image.to_png().ok_or("could not make the PNG")?;
    println!(
        "read {read:.1?}, draw {:.1?}, PNG {:.1?} ({} bytes)",
        drawn - read,
        start.elapsed() - drawn,
        png.len()
    );
    std::fs::write(output, png)?;
    Ok(())
}
