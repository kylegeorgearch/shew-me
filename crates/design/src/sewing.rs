//! Follows a machine's steps and builds a design from them.

use crate::{Block, Design, Error, Point, Rgb, Thread};

/// Fewer jumps than this in a row don't cut the thread.
const JUMPS_TO_TRIM: usize = 3;

/// Real designs have far fewer. Stops a damaged file using a lot of memory.
const MAX_BLOCKS: usize = 10_000;

/// More threads than any real design lists. Readers stop there.
pub(crate) const MAX_THREADS: usize = 1000;

/// Easy to tell apart, and in an order where neighbours contrast.
const STAND_INS: [u32; 12] = [
    0x1F5AA6, 0xD64541, 0x2E8B57, 0xF0B232, 0x7D499D, 0x20A1AA, 0xE57A2E, 0xC94F8C, 0x7AA339,
    0x79553D, 0x5C6BC0, 0x546069,
];

/// How a format says that the thread is cut.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trims {
    /// It has a command for it.
    Marked,
    /// It doesn't, so machines trim when they see several jumps in a row.
    FromJumps,
}

pub(crate) struct Sewing {
    marked_trims: Trims,
    /// Which thread each block uses, its runs and its cuts. Those with no sewing
    /// are left out.
    blocks: Vec<(usize, Vec<Vec<Point>>, Vec<usize>)>,
    runs: Vec<Vec<Point>>,
    run: Vec<Point>,
    cuts: Vec<usize>,
    /// The thread has been cut since the last stitch.
    is_cut: bool,
    needle: Point,
    thread: usize,
    jumps: usize,
    trims: usize,
    /// A long jump is several steps, so each group of them counts once.
    jumps_in_a_row: usize,
}

impl Sewing {
    pub fn new(trims: Trims) -> Self {
        Self {
            marked_trims: trims,
            blocks: Vec::new(),
            runs: Vec::new(),
            run: Vec::new(),
            cuts: Vec::new(),
            is_cut: false,
            needle: Point::default(),
            thread: 0,
            jumps: 0,
            trims: 0,
            jumps_in_a_row: 0,
        }
    }

    pub fn stitch(&mut self, dx: i32, dy: i32) {
        self.stitch_at(self.needle.moved(dx, dy));
    }

    pub fn stitch_at(&mut self, place: Point) {
        self.count_jumps();
        self.needle = place;
        if self.run.is_empty() {
            if std::mem::take(&mut self.is_cut) {
                self.cuts.push(self.runs.len());
            }
            // The thread starts where the needle first goes in, not where the
            // machine was before it.
            self.run.push(place);
        }
        self.run.push(place);
    }

    pub fn jump(&mut self, dx: i32, dy: i32) {
        self.jump_to(self.needle.moved(dx, dy));
    }

    pub fn jump_to(&mut self, place: Point) {
        self.move_unseen(place);
        self.jumps_in_a_row += 1;
    }

    /// Moves without sewing or counting it as a jump.
    pub fn move_unseen(&mut self, place: Point) {
        self.needle = place;
        self.finish_run();
    }

    pub fn trim(&mut self) {
        self.finish_run();
        self.trims += 1;
        self.is_cut = true;
    }

    pub fn change_thread(&mut self) {
        self.count_jumps();
        self.finish_block();
        self.thread += 1;
    }

    pub fn needle(&self) -> Point {
        self.needle
    }

    fn count_jumps(&mut self) {
        match std::mem::take(&mut self.jumps_in_a_row) {
            0 => {}
            JUMPS_TO_TRIM.. if self.marked_trims == Trims::FromJumps => {
                self.trims += 1;
                self.is_cut = true;
            }
            _ => self.jumps += 1,
        }
    }

    fn finish_run(&mut self) {
        if !self.run.is_empty() {
            self.runs.push(std::mem::take(&mut self.run));
        }
    }

    fn finish_block(&mut self) {
        self.finish_run();
        // Changing the thread cuts it anyway.
        self.is_cut = false;
        let cuts = std::mem::take(&mut self.cuts);
        // One more than the most allowed is enough to notice.
        if !self.runs.is_empty() && self.blocks.len() <= MAX_BLOCKS {
            self.blocks
                .push((self.thread, std::mem::take(&mut self.runs), cuts));
        }
    }

    /// `threads` are in the order they are used, or empty if the file doesn't
    /// say. Any that are missing get a stand-in colour.
    pub fn into_design(
        mut self,
        format: impl Into<String>,
        threads: &[Thread],
        truncated: bool,
    ) -> Result<Design, Error> {
        self.count_jumps();
        self.finish_block();
        if self.blocks.len() > MAX_BLOCKS {
            return Err(Error::Damaged("it has too many thread changes"));
        }
        let blocks = self
            .blocks
            .into_iter()
            .enumerate()
            .map(|(position, (thread, runs, cuts))| Block {
                thread: threads
                    .get(thread)
                    .cloned()
                    .unwrap_or_else(|| stand_in(position)),
                runs,
                cuts,
            })
            .collect();
        Ok(Design {
            format: format.into(),
            name: None,
            blocks,
            jumps: self.jumps,
            trims: self.trims,
            truncated,
            has_colours: !threads.is_empty(),
        })
    }
}

/// Named, so that every thread change counts as a new colour. Whether the design
/// goes back to an earlier colour isn't known.
fn stand_in(position: usize) -> Thread {
    Thread {
        colour: Rgb::from_hex(STAND_INS[position % STAND_INS.len()]),
        name: Some(format!("Thread {}", position + 1)),
        brand: None,
        code: None,
    }
}
