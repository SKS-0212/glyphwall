//! The classic spinning donut, floating over a field of dust.

use super::{CELL_ASPECT, Frame, Scene};
use crate::grid::{Grid, shade};
use crate::rng::hash;
use std::f32::consts::{SQRT_2, TAU};

/// Points around the tube and around the ring. Fewer points leave holes.
const TUBE_STEPS: usize = 240;
const RING_STEPS: usize = 720;
const TUBE_RADIUS: f32 = 1.0;
const RING_RADIUS: f32 = 2.0;
/// How far the donut is from the eye.
const DISTANCE: f32 = 7.0;

pub struct Donut {
    /// The closest point drawn in each cell, so the back stays hidden.
    depth: Vec<f32>,
    /// Sine and cosine tables. Computing these every frame is the slow part.
    tube: Vec<(f32, f32)>,
    ring: Vec<(f32, f32)>,
    tilt: (f32, f32),
}

impl Default for Donut {
    fn default() -> Self {
        let table = |steps: usize| {
            (0..steps)
                .map(|step| (step as f32 / steps as f32 * TAU).sin_cos())
                .collect()
        };
        Self {
            depth: Vec::new(),
            tube: table(TUBE_STEPS),
            ring: table(RING_STEPS),
            tilt: (0.0, 0.0),
        }
    }
}

impl Scene for Donut {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        let (cols, rows) = (grid.cols as f32, grid.rows as f32);
        let center = (cols / 2.0, rows / 2.0);

        for y in 0..grid.rows as u32 {
            for x in 0..grid.cols as u32 {
                let seed = hash(x, y, 1);
                if seed > 0.985 {
                    let twinkle = (frame.time * (0.5 + seed) + seed * 900.0).sin() * 0.5 + 0.5;
                    let glyph = if twinkle > 0.8 { b'+' } else { b'.' };
                    grid.put(x as i32, y as i32, glyph, frame.palette.at(twinkle * 0.45));
                }
            }
        }

        // The donut leans towards the mouse.
        let target = frame.pointer.map_or((0.0, 0.0), |(x, y)| {
            ((x - center.0) / cols * 1.6, (y - center.1) / rows * 1.6)
        });
        let ease = (frame.step * 3.0).min(1.0);
        self.tilt.0 += (target.0 - self.tilt.0) * ease;
        self.tilt.1 += (target.1 - self.tilt.1) * ease;

        // The 0.9 starts it at an angle that shows the hole.
        let (sin_a, cos_a) = (0.9 + frame.time * 0.55 + self.tilt.1).sin_cos();
        let (sin_b, cos_b) = (frame.time * 0.31 + self.tilt.0).sin_cos();
        // Fit the shorter side of the screen.
        let zoom = rows.min(cols / CELL_ASPECT) * 0.98;

        self.depth.clear();
        self.depth.resize(grid.cols * grid.rows, 0.0);

        for &(sin_t, cos_t) in &self.tube {
            let circle = RING_RADIUS + TUBE_RADIUS * cos_t;
            let height = TUBE_RADIUS * sin_t;
            for &(sin_p, cos_p) in &self.ring {
                let x = circle * (cos_b * cos_p + sin_a * sin_b * sin_p) - height * cos_a * sin_b;
                let y = circle * (sin_b * cos_p - sin_a * cos_b * sin_p) + height * cos_a * cos_b;
                let z = DISTANCE + cos_a * circle * sin_p + height * sin_a;
                let closeness = 1.0 / z;

                let column = center.0 + zoom * CELL_ASPECT * closeness * x;
                let row = center.1 - zoom * closeness * y;
                if column < 0.0 || row < 0.0 || column >= cols || row >= rows {
                    continue;
                }
                let index = row as usize * grid.cols + column as usize;
                if closeness <= self.depth[index] {
                    continue;
                }
                self.depth[index] = closeness;

                // How much the surface faces the light, above and behind us.
                let light = cos_p * cos_t * sin_b - cos_a * cos_t * sin_p - sin_a * sin_t
                    + cos_b * (cos_a * sin_t - cos_t * sin_a * sin_p);
                let level = 0.14 + (light / SQRT_2).max(0.0) * 0.86;
                grid.put(
                    column as i32,
                    row as i32,
                    shade(level),
                    frame.palette.at(level),
                );
            }
        }
    }
}
