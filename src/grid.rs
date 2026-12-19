//! The character grid every scene draws into.

/// A color as red, green, blue.
pub type Rgb = [u8; 3];

/// Characters from empty to solid, used to turn brightness into a shape.
const RAMP: &[u8] = b" .,:;-=+i1tfLCG08#@";

/// Picks the character for a brightness between 0 and 1.
pub fn shade(brightness: f32) -> u8 {
    let last = (RAMP.len() - 1) as f32;
    RAMP[(brightness.clamp(0.0, 1.0) * last).round() as usize]
}

/// Makes a color darker or brighter.
pub fn scale(color: Rgb, factor: f32) -> Rgb {
    color.map(|channel| (f32::from(channel) * factor).clamp(0.0, 255.0) as u8)
}

/// Each cell is four bytes: the character, then its color. That is exactly one
/// RGBA pixel, so the whole grid is sent to the graphics card as a tiny image.
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    cells: Vec<[u8; 4]>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize) -> Self {
        let (cols, rows) = (cols.max(1), rows.max(1));
        Self {
            cols,
            rows,
            cells: vec![[b' ', 0, 0, 0]; cols * rows],
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill([b' ', 0, 0, 0]);
    }

    /// Writes one character. Anything outside the grid is ignored, so scenes
    /// can draw shapes that are partly off screen.
    pub fn put(&mut self, x: i32, y: i32, character: u8, color: Rgb) {
        if let Some(index) = self.index(x, y) {
            // A space has no ink, so it must not leave a colored glow either.
            let [r, g, b] = if character == b' ' { [0; 3] } else { color };
            self.cells[index] = [character, r, g, b];
        }
    }

    pub fn get(&self, x: i32, y: i32) -> (u8, Rgb) {
        match self.index(x, y) {
            Some(index) => {
                let [character, r, g, b] = self.cells[index];
                (character, [r, g, b])
            }
            None => (b' ', [0; 3]),
        }
    }

    pub fn write(&mut self, x: i32, y: i32, text: &str, color: Rgb) {
        for (offset, character) in (0..).zip(text.bytes()) {
            self.put(x + offset, y, character, color);
        }
    }

    /// Makes everything darker: 0 is invisible, 1 changes nothing.
    pub fn fade(&mut self, light: f32) {
        for [_, r, g, b] in &mut self.cells {
            [*r, *g, *b] = scale([*r, *g, *b], light);
        }
    }

    pub fn bytes(&self) -> &[u8] {
        self.cells.as_flattened()
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.cols && y < self.rows).then_some(y * self.cols + x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_outside_the_grid_is_ignored() {
        let mut grid = Grid::new(3, 2);
        grid.put(-1, 0, b'x', [255; 3]);
        grid.put(3, 0, b'x', [255; 3]);
        grid.put(0, 2, b'x', [255; 3]);

        assert!(grid.bytes().chunks(4).all(|cell| cell[0] == b' '));
    }

    #[test]
    fn a_cell_is_read_back_as_written() {
        let mut grid = Grid::new(3, 2);
        grid.put(2, 1, b'@', [1, 2, 3]);

        assert_eq!(grid.get(2, 1), (b'@', [1, 2, 3]));
        assert_eq!(grid.bytes()[20..], [b'@', 1, 2, 3]);
    }

    #[test]
    fn fading_changes_the_light_and_not_the_characters() {
        let mut grid = Grid::new(1, 1);
        grid.put(0, 0, b'@', [200, 100, 0]);
        grid.fade(0.5);

        assert_eq!(grid.get(0, 0), (b'@', [100, 50, 0]));
    }

    #[test]
    fn shade_covers_the_whole_ramp_and_clamps() {
        assert_eq!(shade(-5.0), b' ');
        assert_eq!(shade(0.0), b' ');
        assert_eq!(shade(1.0), b'@');
        assert_eq!(shade(9.0), b'@');
    }
}
