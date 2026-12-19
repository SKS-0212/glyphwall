//! Turns the font into one image that holds every printable character.

use crate::scenes::CELL_ASPECT;
use fontdue::{Font, FontSettings};
use std::sync::LazyLock;

/// JetBrains Mono, under the SIL Open Font License (see assets/fonts).
const FONT_FILE: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");

/// Reading the font takes a moment, so it happens only once.
static FONT: LazyLock<Font> = LazyLock::new(|| {
    Font::from_bytes(FONT_FILE, FontSettings::default()).expect("the built-in font is valid")
});

const FIRST: u8 = b' ';
const COUNT: u8 = 95;
pub const SHEET_COLS: usize = 16;
pub const SHEET_ROWS: usize = 6;

/// All characters in a 16 by 6 grid, one coverage byte for each pixel.
pub struct Sheet {
    /// The size of one character in pixels.
    pub cell: (usize, usize),
    pub coverage: Vec<u8>,
}

impl Sheet {
    pub fn width(&self) -> usize {
        self.cell.0 * SHEET_COLS
    }

    pub fn height(&self) -> usize {
        self.cell.1 * SHEET_ROWS
    }

    /// The ink of one character at a pixel inside its cell.
    pub fn ink(&self, character: u8, x: usize, y: usize) -> u8 {
        let slot = usize::from(character.saturating_sub(FIRST).min(COUNT - 1));
        let left = slot % SHEET_COLS * self.cell.0;
        let top = slot / SHEET_COLS * self.cell.1;
        self.coverage[(top + y) * self.width() + left + x]
    }

    pub fn new(size: f32) -> Self {
        let font = &*FONT;
        let width = font.metrics('M', size).advance_width.round().max(2.0) as usize;
        let cell = (width, (width as f32 * CELL_ASPECT) as usize);
        let mut sheet = Self {
            cell,
            coverage: Vec::new(),
        };
        sheet.coverage = vec![0; sheet.width() * sheet.height()];

        // Center the capital letters, which leaves room for tails below.
        let capital = font.metrics('M', size).height as i32;
        let baseline = (cell.1 as i32 + capital) / 2;
        for index in 0..COUNT {
            let (metrics, bitmap) = font.rasterize(char::from(FIRST + index), size);
            let slot = usize::from(index);
            let left = (slot % SHEET_COLS * cell.0) as i32;
            let top = (slot / SHEET_COLS * cell.1) as i32;
            for (pixel, &value) in bitmap.iter().enumerate() {
                let x = (pixel % metrics.width) as i32 + metrics.xmin;
                let y = (pixel / metrics.width) as i32 + baseline
                    - metrics.ymin
                    - metrics.height as i32;
                // Ink outside its own cell would show up in a neighbor.
                if (0..cell.0 as i32).contains(&x) && (0..cell.1 as i32).contains(&y) {
                    let index = (top + y) as usize * sheet.width() + (left + x) as usize;
                    sheet.coverage[index] = value;
                }
            }
        }
        sheet
    }
}

/// A square RGBA icon with one bright character on a dark background.
#[cfg(windows)]
pub fn icon(side: usize) -> Vec<u8> {
    let (metrics, bitmap) = FONT.rasterize('@', side as f32 * 1.05);
    let mut pixels = [12, 8, 30, 255].repeat(side * side);
    let left = (side as i32 - metrics.width as i32) / 2;
    let top = (side as i32 - metrics.height as i32) / 2;
    for (pixel, &value) in bitmap.iter().enumerate() {
        let x = (pixel % metrics.width) as i32 + left;
        let y = (pixel / metrics.width) as i32 + top;
        if (0..side as i32).contains(&x) && (0..side as i32).contains(&y) {
            let start = (y as usize * side + x as usize) * 4;
            let ink = f32::from(value) / 255.0;
            for (channel, color) in [255.0, 42.0, 160.0].into_iter().enumerate() {
                let paper = f32::from(pixels[start + channel]);
                pixels[start + channel] = (paper + (color - paper) * ink) as u8;
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much ink a character has in the sheet.
    fn ink(sheet: &Sheet, character: u8) -> u32 {
        (0..sheet.cell.1)
            .flat_map(|y| (0..sheet.cell.0).map(move |x| (x, y)))
            .map(|(x, y)| u32::from(sheet.ink(character, x, y)))
            .sum()
    }

    #[test]
    fn heavier_characters_have_more_ink() {
        for size in [8.0, 14.0, 33.0] {
            let sheet = Sheet::new(size);
            assert_eq!(ink(&sheet, b' '), 0);
            assert!(ink(&sheet, b'.') > 0);
            assert!(ink(&sheet, b'.') < ink(&sheet, b'+'));
            assert!(ink(&sheet, b'+') < ink(&sheet, b'@'));
        }
    }
}
