//! A large clock drawn on top of a scene.

use crate::grid::Grid;
use crate::palette::Palette;

/// Digits 0 to 9, then the colon. Each is five rows of five columns.
const SHAPES: [[&str; 5]; 11] = [
    ["#####", "#   #", "#   #", "#   #", "#####"],
    ["  #  ", " ##  ", "  #  ", "  #  ", " ### "],
    ["#####", "    #", "#####", "#    ", "#####"],
    ["#####", "    #", " ####", "    #", "#####"],
    ["#   #", "#   #", "#####", "    #", "    #"],
    ["#####", "#    ", "#####", "    #", "#####"],
    ["#####", "#    ", "#####", "#   #", "#####"],
    ["#####", "    #", "   # ", "  #  ", "  #  "],
    ["#####", "#   #", "#####", "#   #", "#####"],
    ["#####", "#   #", "#####", "    #", "#####"],
    ["     ", "  #  ", "     ", "  #  ", "     "],
];
const COLON: usize = 10;
/// Five shapes of five columns, with one column between them.
const WIDTH: i32 = 5 * 5 + 4;
const HEIGHT: i32 = 5;

/// `alone` makes the clock larger and puts it in the middle.
pub fn draw(grid: &mut Grid, palette: &Palette, (hours, minutes): (u32, u32), alone: bool) {
    let digit = |value: u32| (value % 10) as usize;
    let shapes = [
        digit(hours / 10),
        digit(hours),
        COLON,
        digit(minutes / 10),
        digit(minutes),
    ];

    // Each dot of a digit is `scale` rows tall and twice as many columns wide,
    // which looks square.
    let (cols, rows) = (grid.cols as i32, grid.rows as i32);
    let scale = if alone {
        (rows / 14).min(cols / 72)
    } else {
        (rows / 32).min(cols / 90)
    }
    .max(1);
    let (dot_width, dot_height) = (scale * 2, scale);
    let left = (cols - WIDTH * dot_width) / 2;
    let top = (rows - HEIGHT * dot_height) / if alone { 2 } else { 3 };

    // Empty space around the digits keeps them readable on busy scenes.
    let (margin_x, margin_y) = (dot_width * 2, dot_height);
    for y in top - margin_y..top + HEIGHT * dot_height + margin_y {
        for x in left - margin_x..left + WIDTH * dot_width + margin_x {
            grid.put(x, y, b' ', [0; 3]);
        }
    }

    for (number, shape) in (0..).zip(shapes) {
        for (line, dots) in (0..).zip(SHAPES[shape]) {
            let color = palette.at(0.95 - line as f32 * 0.09);
            for (column, _) in (0..).zip(dots.bytes()).filter(|&(_, dot)| dot == b'#') {
                let x = left + (number * 6 + column) * dot_width;
                let y = top + line * dot_height;
                for dy in 0..dot_height {
                    for dx in 0..dot_width {
                        grid.put(x + dx, y + dy, b'#', color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::PALETTES;

    #[test]
    fn the_digits_show_the_time() {
        // 90 by 40 gives the smallest clock: dots of two columns by one row.
        let mut grid = Grid::new(90, 40);
        draw(&mut grid, &PALETTES[0], (14, 7), false);

        let left = (90 - WIDTH * 2) / 2;
        let top = (40 - HEIGHT) / 3;
        let row = |line: i32| -> String {
            (0..WIDTH)
                .map(|column| char::from(grid.get(left + column * 2, top + line).0))
                .collect()
        };

        assert_eq!(row(0), "  #   #   #       ##### #####");
        assert_eq!(row(2), "  #   #####       #   #    # ");
    }

    #[test]
    fn a_tiny_grid_does_not_panic() {
        draw(&mut Grid::new(1, 1), &PALETTES[0], (23, 59), false);
        draw(&mut Grid::new(1, 1), &PALETTES[0], (23, 59), true);
    }
}
