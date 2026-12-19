//! What is on screen while a picture is not ready yet.

use crate::grid::Grid;
use crate::palette::Palette;

const BAR_WIDTH: i32 = 28;
const BLOCK_WIDTH: i32 = 8;

/// `age` is how long the wait has lasted, in seconds.
pub fn draw(grid: &mut Grid, palette: &Palette, age: f32, text: &str) {
    let middle = (grid.cols as i32 / 2, grid.rows as i32 / 2);
    grid.write(
        middle.0 - text.len() as i32 / 2,
        middle.1 - 1,
        text,
        palette.at(0.85),
    );

    // Nobody knows how long it takes, so a block runs back and forth.
    let left = middle.0 - BAR_WIDTH / 2;
    let room = (BAR_WIDTH - BLOCK_WIDTH) as f32;
    let place = ((age * 2.4).sin() * 0.5 + 0.5) * room;
    let block = place.round() as i32..place.round() as i32 + BLOCK_WIDTH;
    for column in 0..BAR_WIDTH {
        let (glyph, light) = if block.contains(&column) {
            (b'#', 0.6)
        } else {
            (b'-', 0.15)
        };
        grid.put(left + column, middle.1 + 1, glyph, palette.at(light));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::PALETTES;

    fn inked(age: f32, cols: usize, rows: usize) -> usize {
        let mut grid = Grid::new(cols, rows);
        draw(&mut grid, &PALETTES[0], age, "FINDING THE SUBJECT");
        let empty = |cell: &&[u8]| cell[0] != b' ';
        grid.bytes().chunks(4).filter(empty).count()
    }

    #[test]
    fn the_text_and_the_bar_are_there_from_the_first_moment() {
        assert_eq!(inked(0.0, 80, 20), BAR_WIDTH as usize + 17);
        assert_eq!(inked(1.0, 80, 20), BAR_WIDTH as usize + 17);
    }

    #[test]
    fn a_tiny_grid_does_not_panic() {
        inked(1.0, 1, 1);
    }
}
