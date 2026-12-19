//! Any picture, redrawn with characters. Rain falls behind the subject and
//! lights it up as it passes, and the mouse makes ripples.

use super::rain::Rain;
use super::{CELL_ASPECT, Frame, Scene};
use crate::convert::{CONVERTER, Cell};
use crate::grid::{Grid, Rgb, scale};
use crate::picture::Picture;
use std::sync::Arc;

const HINT: [&str; 4] = [
    "+----------------------------+",
    "|  CHOOSE A PICTURE TO SEE   |",
    "|  IT DRAWN IN CHARACTERS    |",
    "+----------------------------+",
];

pub struct PictureScene {
    picture: Option<Arc<Picture>>,
    cut_out: bool,
    /// The converted picture, and the grid size it was made for.
    cells: Vec<Cell>,
    size: (usize, usize),
    painter: Painter,
}

impl PictureScene {
    pub fn new(picture: Option<Arc<Picture>>, cut_out: bool) -> Self {
        Self {
            picture,
            cut_out,
            cells: Vec::new(),
            size: (0, 0),
            painter: Painter::default(),
        }
    }
}

impl Scene for PictureScene {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        let Some(picture) = &self.picture else {
            draw_hint(grid, frame, &HINT);
            return;
        };
        let size = (grid.cols, grid.rows);
        if self.size != size {
            self.cells = CONVERTER.convert(picture, self.cut_out, size.0, size.1);
            self.size = size;
        }
        self.painter.paint(&self.cells, grid, frame, |cell| {
            cell.covered.then_some(cell.color)
        });
    }
}

/// Puts converted cells on the grid, with everything that makes them move.
pub struct Painter {
    rain: Rain,
    rain_grid: Grid,
}

impl Default for Painter {
    fn default() -> Self {
        Self {
            rain: Rain::default(),
            rain_grid: Grid::new(1, 1),
        }
    }
}

impl Painter {
    /// `cells` must fill the grid. Where `color` gives nothing, the rain shows.
    pub fn paint(
        &mut self,
        cells: &[Cell],
        grid: &mut Grid,
        frame: &Frame,
        color: impl Fn(&Cell) -> Option<Rgb>,
    ) {
        let size = (grid.cols, grid.rows);
        if (self.rain_grid.cols, self.rain_grid.rows) != size {
            self.rain_grid = Grid::new(size.0, size.1);
        }
        self.rain_grid.clear();
        self.rain.draw(&mut self.rain_grid, frame);

        for row in 0..size.1 as i32 {
            for column in 0..size.0 as i32 {
                let (drop, drop_color) = self.rain_grid.get(column, row);
                let glow = f32::from(drop_color[1].max(drop_color[0])) / 255.0;

                let (x, y, push) = ripple(column, row, frame);
                let inside = (0..size.0 as i32).contains(&x) && (0..size.1 as i32).contains(&y);
                let cell = inside.then(|| &cells[y as usize * size.0 + x as usize]);
                let Some((cell, color)) = cell.and_then(|cell| Some((cell, color(cell)?))) else {
                    // Quiet enough to keep the subject the brightest thing.
                    grid.put(column, row, drop, scale(drop_color, 0.4));
                    continue;
                };

                // A slow band of light crosses the picture from time to time.
                let band = (column as f32 * 0.02 + row as f32 * 0.04 - frame.time * 0.5).sin();
                let light = 0.8 + glow * 0.45 + band.max(0.0).powi(8) * 0.3 + push * 0.3;
                grid.put(column, row, cell.glyph, scale(color, light));
            }
        }
    }
}

/// Where to take a cell from when rings spread out from the mouse, and how
/// strong the ring is there.
fn ripple(column: i32, row: i32, frame: &Frame) -> (i32, i32, f32) {
    let Some((px, py)) = frame.pointer else {
        return (column, row, 0.0);
    };
    let (dx, dy) = (column as f32 - px, (row as f32 - py) * CELL_ASPECT);
    let distance = (dx * dx + dy * dy).sqrt().max(0.1);
    let strength = (1.0 - distance / 34.0).max(0.0);
    let push = (distance * 0.45 - frame.time * 8.0).sin() * strength;
    let shift = push * 2.5;
    (
        column + (dx / distance * shift).round() as i32,
        row + (dy / distance * shift / CELL_ASPECT).round() as i32,
        push.max(0.0),
    )
}

/// Writes a pulsing message in the middle.
pub fn draw_hint(grid: &mut Grid, frame: &Frame, lines: &[&str; 4]) {
    let top = (grid.rows as i32 - lines.len() as i32) / 2;
    let left = (grid.cols as i32 - lines[0].len() as i32) / 2;
    let pulse = (frame.time * 2.0).sin() * 0.2 + 0.7;
    for (row, line) in (top..).zip(lines) {
        grid.write(left, row, line, frame.palette.at(pulse));
    }
}
