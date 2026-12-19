//! Color themes. Each one is a short gradient from dark to bright.

use crate::grid::Rgb;

pub struct Palette {
    pub name: &'static str,
    /// The color behind the characters.
    pub paper: Rgb,
    stops: [Rgb; 5],
}

impl Palette {
    /// The color at a position between 0 (dark) and 1 (bright).
    pub fn at(&self, position: f32) -> Rgb {
        let scaled = position.clamp(0.0, 1.0) * (self.stops.len() - 1) as f32;
        let index = (scaled as usize).min(self.stops.len() - 2);
        let part = scaled - index as f32;
        let (low, high) = (self.stops[index], self.stops[index + 1]);
        std::array::from_fn(|i| {
            (f32::from(low[i]) + (f32::from(high[i]) - f32::from(low[i])) * part) as u8
        })
    }
}

pub const PALETTES: [Palette; 6] = [
    Palette {
        name: "neon",
        paper: [7, 5, 18],
        stops: [
            [38, 20, 92],
            [122, 34, 190],
            [255, 42, 160],
            [60, 214, 255],
            [236, 252, 255],
        ],
    },
    Palette {
        name: "matrix",
        paper: [1, 8, 4],
        stops: [
            [0, 44, 20],
            [0, 104, 46],
            [10, 180, 78],
            [84, 246, 130],
            [226, 255, 232],
        ],
    },
    Palette {
        name: "ice",
        paper: [4, 9, 18],
        stops: [
            [16, 38, 78],
            [28, 88, 158],
            [64, 158, 232],
            [142, 218, 255],
            [244, 252, 255],
        ],
    },
    Palette {
        name: "ember",
        paper: [12, 5, 3],
        stops: [
            [74, 14, 6],
            [174, 34, 8],
            [246, 102, 12],
            [255, 190, 56],
            [255, 248, 214],
        ],
    },
    Palette {
        name: "racing",
        paper: [10, 8, 10],
        stops: [
            [58, 18, 26],
            [140, 14, 32],
            [232, 20, 44],
            [240, 138, 142],
            [255, 246, 246],
        ],
    },
    Palette {
        name: "mono",
        paper: [12, 12, 13],
        stops: [
            [46, 46, 50],
            [98, 98, 102],
            [158, 158, 160],
            [212, 212, 210],
            [255, 255, 250],
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_a_palette_are_its_first_and_last_stop() {
        for palette in &PALETTES {
            assert_eq!(palette.at(-1.0), palette.stops[0]);
            assert_eq!(palette.at(2.0), palette.stops[4]);
        }
    }
}
