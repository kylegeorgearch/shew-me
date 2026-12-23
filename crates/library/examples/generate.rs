//! Makes a folder of varied designs, for testing speed.
//!
//! `cargo run --release -p shew-library --example generate -- <folder> <count>`

#[path = "../../design/tests/support/mod.rs"]
mod support;

use std::f64::consts::TAU;
use std::path::PathBuf;

use support::{PesBuilder, Turned};

const COLOURS: [u8; 10] = [5, 2, 13, 37, 22, 12, 43, 3, 20, 29];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, count] = args.as_slice() else {
        return Err("usage: generate <folder> <count>".into());
    };
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder)?;
    for number in 0..count.parse()? {
        let path = folder.join(format!("Flower {number}.pes"));
        std::fs::write(path, flower(number))?;
    }
    Ok(())
}

/// Rings of petals, each filled with zigzags in its own colour. Between about
/// 2,000 and 30,000 stitches.
fn flower(number: usize) -> Vec<u8> {
    let petals = (3 + number % 9) as f64;
    let rings = 2 + number % 5;
    let stitches = 1000 + (number * 397) % 5000;
    let radius = 200.0 + ((number * 53) % 600) as f64;

    let colours: Vec<u8> = (0..rings)
        .map(|ring| COLOURS[(number + ring) % COLOURS.len()])
        .collect();
    let mut design = PesBuilder::new("0020").colours(&colours);
    // Start in the middle, then keep every stitch at or after zero.
    let mut needle = (0, 0);
    for ring in 0..rings {
        let outer = radius * (rings - ring) as f64 / rings as f64;
        for stitch in 0..stitches {
            let angle = TAU * stitch as f64 / stitches as f64;
            let edge = outer * (0.7 + 0.3 * (angle * petals).cos());
            let reach = if stitch % 2 == 0 { edge } else { edge * 0.6 };
            let next = (
                (radius + reach * angle.cos()) as i32,
                (radius + reach * angle.sin()) as i32,
            );
            let step = (next.0 - needle.0, next.1 - needle.1);
            design = if stitch == 0 {
                design.jump(step.0, step.1)
            } else {
                design.stitch(step.0, step.1)
            };
            needle = next;
        }
        if ring + 1 < rings {
            design = design.colour_change();
        }
    }
    design.editable(Turned::No).build()
}
