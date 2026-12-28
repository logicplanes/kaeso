//! Text as SVG outlines, set in Inter Medium: the picture of a link needs a line or two of it, not a
//! text engine with the system's fonts.

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::LazyLock;

use serde::Deserialize;

// Inter 4 at weight 500 and its display size: Latin, its extensions and the signs of currencies, made from
// packages/ui/src/styles/fonts by scripts/picture-font.py. scripts/picture-font.test.mjs holds the two together.
const INTER: &str = include_str!("../../../assets/inter-medium.json");

static LETTERS: LazyLock<Result<Lettering, String>> =
    LazyLock::new(|| serde_json::from_str(INTER).map_err(|e| e.to_string()));

#[derive(Deserialize)]
pub(super) struct Lettering {
    units: f32,
    letters: HashMap<char, Letter>,
    /// What to add between a letter's left class and the next one's right class.
    between: Vec<Vec<f32>>,
}

/// Its class before another letter and after one, how far it leads, and its outline from the baseline, y down.
#[derive(Deserialize)]
struct Letter(usize, usize, f32, String);

/// A line of text at a size, drawn from its left end on the baseline.
pub(super) struct Line {
    pub shapes: String,
    pub width: f32,
}

impl Lettering {
    pub(super) fn get() -> Result<&'static Lettering, String> {
        LETTERS.as_ref().map_err(Clone::clone)
    }

    fn letter(&self, c: char) -> Option<&Letter> {
        self.letters.get(&match c {
            '\u{a0}' | '\u{202f}' => ' ',
            c => c,
        })
    }

    /// Whether it has every character; what it can't write is left out of a picture whole.
    pub(super) fn writes(&self, text: &str) -> bool {
        text.chars().all(|c| self.letter(c).is_some())
    }

    /// `tracking` is the room added between letters, in ems.
    pub(super) fn line(&self, text: &str, size: f32, tracking: f32) -> Line {
        let scale = size / self.units;
        let mut shapes = String::new();
        let mut x = 0.0;
        let mut last: Option<&Letter> = None;
        for letter in text.chars().filter_map(|c| self.letter(c)) {
            let Letter(_, right, advance, outline) = letter;
            if let Some(Letter(left, ..)) = last {
                let lean = self.between.get(*left).and_then(|row| row.get(*right));
                x += lean.copied().unwrap_or(0.0) * scale + tracking * size;
            }
            if !outline.is_empty() {
                let _ = write!(
                    shapes,
                    "<path transform=\"translate({x:.1}) scale({scale:.5})\" d=\"{outline}\"/>"
                );
            }
            x += advance * scale;
            last = Some(letter);
        }
        Line { shapes, width: x }
    }

    /// The text at the largest of `sizes` that fits `width`, cut short with an ellipsis at the smallest.
    pub(super) fn fitting(
        &self,
        text: &str,
        sizes: &[f32],
        tracking: f32,
        width: f32,
    ) -> (Line, f32) {
        for size in sizes {
            let line = self.line(text, *size, tracking);
            if line.width <= width {
                return (line, *size);
            }
        }
        let size = sizes.last().copied().unwrap_or(32.0);
        let mut kept: Vec<char> = text.chars().collect();
        while kept.pop().is_some() {
            let short: String = kept.iter().collect();
            let line = self.line(&format!("{}…", short.trim_end()), size, tracking);
            if line.width <= width {
                return (line, size);
            }
        }
        (self.line("…", size, tracking), size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_writes_european_text_and_nothing_else() {
        let l = Lettering::get().unwrap();
        for text in [
            "€173.79",
            "Größe, Łódź & Çeşme",
            "28 Nov – 27 Dec 2026",
            "a\u{a0}b",
        ] {
            assert!(l.writes(text), "{text}");
        }
        assert!(!l.writes("十二月"));
        assert!(!l.writes("🚀"));
    }

    #[test]
    fn letters_that_lean_to_each_other_stand_closer() {
        let l = Lettering::get().unwrap();
        let apart = l.line("A", 100.0, 0.0).width + l.line("V", 100.0, 0.0).width;
        assert!(l.line("AV", 100.0, 0.0).width < apart);
        assert!(l.line("AV", 100.0, 0.1).width > l.line("AV", 100.0, 0.0).width);
    }

    #[test]
    fn a_long_line_takes_a_smaller_size_and_then_an_ellipsis() {
        let l = Lettering::get().unwrap();
        let (line, size) = l.fitting("Usage in December", &[60.0, 40.0], 0.0, 10_000.0);
        assert_eq!(size, 60.0);
        let (_, smaller) = l.fitting("Usage in December", &[60.0, 40.0], 0.0, line.width - 1.0);
        assert_eq!(smaller, 40.0);
        let (cut, _) = l.fitting("Usage in December", &[60.0, 40.0], 0.0, 200.0);
        assert!(cut.width <= 200.0);
    }
}
