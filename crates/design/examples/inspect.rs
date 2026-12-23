//! Prints what the library reads from each design file.
//!
//! `cargo run -p shew-design --example inspect -- <files>`

fn main() {
    for path in std::env::args().skip(1) {
        let design = std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|data| shew_design::read(&data).map_err(|error| error.to_string()));
        match design {
            Err(error) => println!("{path}: {error}"),
            Ok(design) => {
                let (width, height) = design.bounds().map_or((0, 0), |b| (b.width(), b.height()));
                let colours: Vec<_> = design
                    .colours()
                    .iter()
                    .map(|t| t.name.as_deref().unwrap_or("?"))
                    .collect();
                println!(
                    "{path}: {} {:?} {:.1} x {:.1} mm, {} stitches, {} jumps, {} trims, {} thread changes, {} colours {colours:?}{}",
                    design.format,
                    design.name,
                    width as f64 / 10.0,
                    height as f64 / 10.0,
                    design.stitch_count(),
                    design.jumps,
                    design.trims,
                    design.thread_changes(),
                    colours.len(),
                    if design.truncated { " TRUNCATED" } else { "" },
                );
            }
        }
    }
}
