//! Columns of falling characters.

use super::{Frame, Scene};
use crate::grid::{Grid, Rgb, scale};
use crate::rng::Rng;

const DROPS_PER_COLUMN: usize = 2;

struct Drop {
    head: f32,
    speed: f32,
    length: f32,
}

impl Drop {
    fn new(rng: &mut Rng, rows: usize) -> Self {
        let rows = rows as f32;
        Self {
            head: -rng.range(0.0, 0.9) * rows,
            speed: rows * rng.range(0.14, 0.5),
            length: rows * rng.range(0.2, 0.75),
        }
    }
}

pub struct Rain {
    rng: Rng,
    size: (usize, usize),
    drops: Vec<Drop>,
    /// The character that sits in each cell until it changes.
    glyphs: Vec<u8>,
}

impl Default for Rain {
    fn default() -> Self {
        Self {
            rng: Rng::new(0xA5C1_1001),
            size: (0, 0),
            drops: Vec::new(),
            glyphs: Vec::new(),
        }
    }
}

impl Rain {
    fn rebuild(&mut self, cols: usize, rows: usize) {
        self.size = (cols, rows);
        self.glyphs = (0..cols * rows).map(|_| self.rng.glyph()).collect();
        self.drops.clear();
        for _ in 0..cols * DROPS_PER_COLUMN {
            let mut drop = Drop::new(&mut self.rng, rows);
            // Spread the first drops out, so the screen does not start empty.
            drop.head = self.rng.range(-0.5, 1.4) * rows as f32;
            self.drops.push(drop);
        }
    }
}

impl Scene for Rain {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        if self.size != (grid.cols, grid.rows) {
            self.rebuild(grid.cols, grid.rows);
        }

        // A few characters flicker into new ones every frame.
        let changes = (self.glyphs.len() as f32 * frame.step * 0.6) as usize + 1;
        for _ in 0..changes {
            let index = (self.rng.unit() * self.glyphs.len() as f32) as usize;
            self.glyphs[index] = self.rng.glyph();
        }

        for (index, drop) in self.drops.iter_mut().enumerate() {
            let column = index / DROPS_PER_COLUMN;
            // Drops under the mouse fall faster.
            let near = frame.pointer.map_or(0.0, |(x, _)| {
                (1.0 - (x - column as f32).abs() / 12.0).max(0.0)
            });
            drop.head += drop.speed * (1.0 + near * 2.0) * frame.step;
            if drop.head - drop.length > grid.rows as f32 {
                *drop = Drop::new(&mut self.rng, grid.rows);
            }

            let head = drop.head.floor() as i32;
            for offset in 0..drop.length as i32 {
                let row = head - offset;
                if row < 0 || row >= grid.rows as i32 {
                    continue;
                }
                let fade = 1.0 - offset as f32 / drop.length;
                let color = if offset == 0 {
                    frame.palette.at(1.0)
                } else {
                    scale(frame.palette.at(0.25 + fade * 0.5), 0.25 + fade * 0.75)
                };
                // Where two drops overlap, the brighter one wins.
                let (_, current) = grid.get(column as i32, row);
                if brightness(color) > brightness(current) {
                    let glyph = self.glyphs[row as usize * grid.cols + column];
                    grid.put(column as i32, row, glyph, color);
                }
            }
        }
    }
}

fn brightness(color: Rgb) -> u32 {
    color.iter().map(|&channel| u32::from(channel)).sum()
}
