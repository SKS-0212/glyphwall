//! Fire: heat rises from the bottom row, drifts sideways and cools.

use super::{Frame, Scene};
use crate::grid::{Grid, shade};
use crate::rng::Rng;

/// The simulation always runs at this speed, whatever the frame rate is.
const STEPS_PER_SECOND: f32 = 30.0;

pub struct Fire {
    rng: Rng,
    size: (usize, usize),
    /// Heat from 0 to 1, one row taller than the grid: the hidden last row is
    /// the burning fuel.
    heat: Vec<f32>,
    waiting: f32,
}

impl Default for Fire {
    fn default() -> Self {
        Self {
            rng: Rng::new(0xF1AE),
            size: (0, 0),
            heat: Vec::new(),
            waiting: 0.0,
        }
    }
}

impl Fire {
    fn rebuild(&mut self, cols: usize, rows: usize, time: f32) {
        self.size = (cols, rows);
        self.heat = vec![0.0; cols * (rows + 1)];
        // Start with a fire that is already burning.
        for _ in 0..rows * 2 {
            self.burn(time);
        }
    }

    fn burn(&mut self, time: f32) {
        let (cols, rows) = self.size;
        for x in 0..cols {
            // Slow waves make some parts of the fire taller than others.
            let place = x as f32;
            let wave = (place * 0.045 + time * 0.5).sin() + (place * 0.11 - time * 0.83).sin();
            self.heat[rows * cols + x] = (0.8 + wave * 0.14 + self.rng.unit() * 0.12).min(1.0);
        }

        let cooling = 2.5 / rows as f32;
        for y in 0..rows {
            for x in 0..cols {
                let drift = (self.rng.unit() * 3.0) as usize;
                let source = (x + drift).saturating_sub(1).min(cols - 1);
                let below = self.heat[(y + 1) * cols + source];
                self.heat[y * cols + x] = (below - self.rng.unit() * cooling).max(0.0);
            }
        }
    }

    /// The mouse is a torch.
    fn light(&mut self, (px, py): (f32, f32)) {
        let (cols, rows) = self.size;
        for y in py as i32 - 1..=py as i32 + 1 {
            for x in px as i32 - 3..=px as i32 + 3 {
                if (0..cols as i32).contains(&x) && (0..rows as i32).contains(&y) {
                    self.heat[y as usize * cols + x as usize] = 0.95;
                }
            }
        }
    }
}

impl Scene for Fire {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        if self.size != (grid.cols, grid.rows) {
            self.rebuild(grid.cols, grid.rows, frame.time);
        }

        self.waiting = (self.waiting + frame.step * STEPS_PER_SECOND).min(4.0);
        while self.waiting >= 1.0 {
            self.waiting -= 1.0;
            self.burn(frame.time);
            if let Some(pointer) = frame.pointer {
                self.light(pointer);
            }
        }

        for y in 0..grid.rows {
            for x in 0..grid.cols {
                let heat = self.heat[y * grid.cols + x];
                if heat > 0.05 {
                    let color = frame.palette.at(heat * 1.05);
                    grid.put(x as i32, y as i32, shade(heat * 1.1), color);
                }
            }
        }
    }
}
