//! Finds designs by name, and by what is in them.

use std::path::Path;

use serde::Deserialize;

use crate::{Outcome, Summary};

/// What to look for. Anything left out doesn't matter.
#[derive(Debug, Default, Clone, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", ts(optional_fields))]
pub struct Query {
    /// Every word has to be in the design's name, or in the name of a folder
    /// it's in, as designs are often just numbered.
    pub words: String,
    pub min_stitches: Option<usize>,
    pub max_stitches: Option<usize>,
    pub min_colours: Option<usize>,
    pub max_colours: Option<usize>,
    /// The width and height of a hoop in millimetres. Designs can be turned to
    /// fit.
    pub hoop: Option<(i64, i64)>,
    /// The longest a side can be, in millimetres. Anything bigger is broken.
    pub max_size: Option<i64>,
    /// Finds designs that are broken, whatever is in them.
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>"))]
    pub broken_only: bool,
}

impl Query {
    /// Whether the name matches. `path` starts from the folder being searched.
    pub fn matches_name(&self, path: &Path) -> bool {
        let path = path.to_string_lossy().to_lowercase();
        self.words
            .to_lowercase()
            .split_whitespace()
            .all(|word| path.contains(word))
    }

    /// Whether what is in the design matches. A broken one only does when
    /// nothing was asked about that, as what it says can't be trusted.
    pub fn matches_design(&self, outcome: &Outcome) -> bool {
        if self.broken_only {
            // It may be fine once it can be opened.
            return self.is_broken(outcome) && *outcome != Outcome::unopened();
        }
        match outcome {
            Outcome::Ready { summary } if !self.is_broken(outcome) => self.matches_summary(summary),
            _ => {
                let Self {
                    words: _,
                    min_stitches,
                    max_stitches,
                    min_colours,
                    max_colours,
                    hoop,
                    max_size: _,
                    broken_only: _,
                } = self;
                [min_stitches, max_stitches, min_colours, max_colours]
                    .iter()
                    .all(|limit| limit.is_none())
                    && hoop.is_none()
            }
        }
    }

    /// `findFault` in the interface has to agree with this.
    fn is_broken(&self, outcome: &Outcome) -> bool {
        match outcome {
            Outcome::Failed { .. } => true,
            Outcome::Ready { summary } => {
                // Designs are measured in tenths of a millimetre.
                let longest = summary.width.max(summary.height);
                summary.truncated
                    || self
                        .max_size
                        .is_some_and(|size| longest > size.saturating_mul(10))
            }
        }
    }

    fn matches_summary(&self, summary: &Summary) -> bool {
        let is_between = |value: usize, min: Option<usize>, max: Option<usize>| {
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        };
        is_between(summary.stitches, self.min_stitches, self.max_stitches)
            && is_between(summary.colours.len(), self.min_colours, self.max_colours)
            && self.hoop.is_none_or(|(width, height)| {
                // Designs are measured in tenths of a millimetre.
                let fits = |a: i64, b: i64| a <= width * 10 && b <= height * 10;
                fits(summary.width, summary.height) || fits(summary.height, summary.width)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn design(width: i64, height: i64, stitches: usize) -> Outcome {
        Outcome::Ready {
            summary: Summary {
                format: "PES".into(),
                name: None,
                width,
                height,
                stitches,
                jumps: 0,
                trims: 0,
                thread_changes: 0,
                colours: Vec::new(),
                has_colours: true,
                colours_from: None,
                truncated: false,
            },
        }
    }

    #[test]
    fn matches_words_in_any_order_and_in_folder_names() {
        let query = |words: &str| Query {
            words: words.into(),
            ..Query::default()
        };
        let path = Path::new("Roses/Red Border/001.PES");
        for words in ["", "  ", "001", "border rose", "RED 001.pes"] {
            assert!(query(words).matches_name(path), "{words}");
        }
        assert!(!query("rose blue").matches_name(path));
    }

    #[test]
    fn matches_what_is_in_the_design() {
        let hoop = Query {
            hoop: Some((130, 180)),
            ..Query::default()
        };
        assert!(hoop.matches_design(&design(1300, 1800, 5)));
        assert!(hoop.matches_design(&design(1800, 1300, 5)));
        assert!(!hoop.matches_design(&design(1300, 1801, 5)));
        assert!(!hoop.matches_design(&design(1400, 1400, 5)));

        let stitches = Query {
            min_stitches: Some(5),
            max_stitches: Some(10),
            ..Query::default()
        };
        let matches = |count| stitches.matches_design(&design(1, 1, count));
        assert_eq!([4, 5, 10, 11].map(matches), [false, true, true, false]);
    }

    fn broken() -> [Outcome; 3] {
        let failed = Outcome::Failed {
            message: "it's damaged".into(),
        };
        let mut cut_short = design(100, 100, 5);
        if let Outcome::Ready { summary } = &mut cut_short {
            summary.truncated = true;
        }
        [failed, cut_short, design(100, 10_001, 5)]
    }

    #[test]
    fn broken_designs_only_match_by_name() {
        let any = Query {
            max_size: Some(1000),
            ..Query::default()
        };
        let query = Query {
            max_colours: Some(3),
            ..any.clone()
        };
        for outcome in broken().iter().chain([&Outcome::unopened()]) {
            assert!(any.matches_design(outcome));
            assert!(!query.matches_design(outcome), "{outcome:?}");
        }
        assert!(query.matches_design(&design(100, 10_000, 5)));
        let no_limit = Query {
            max_size: None,
            ..query
        };
        assert!(no_limit.matches_design(&design(100, 10_001, 5)));
    }

    #[test]
    fn finds_only_broken_designs() {
        let query = Query {
            max_size: Some(1000),
            broken_only: true,
            ..Query::default()
        };
        for outcome in broken() {
            assert!(query.matches_design(&outcome), "{outcome:?}");
        }
        assert!(!query.matches_design(&design(100, 10_000, 5)));
        assert!(!query.matches_design(&Outcome::unopened()));
    }
}
