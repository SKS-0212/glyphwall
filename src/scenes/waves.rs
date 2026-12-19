//! Slow liquid waves, with rings spreading out from the mouse.

use super::{CELL_ASPECT, Frame, Scene};
use crate::grid::{Grid, scale, shade};

pub struct Waves;

impl Scene for Waves {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        let time = frame.time * 0.5;
        for row in 0..grid.rows {
            for column in 0..grid.cols {
                let x = column as f32 * 0.052;
                let y = row as f32 * 0.052 * CELL_ASPECT;

                // Bend the space first, then draw stripes in it.
                let bent_x = x + (y * 0.7 + time).sin() * 1.1 + (y * 0.31 - time * 0.6).cos();
                let bent_y = y + (x * 0.6 - time * 0.8).sin() * 1.1;
                let mut value = (bent_x + time * 0.4).sin() + (bent_y * 1.2 - time).cos();
                value += (bent_x * 0.6 + bent_y * 0.9 + time * 0.7).sin();

                if let Some((px, py)) = frame.pointer {
                    let dx = column as f32 - px;
                    let dy = (row as f32 - py) * CELL_ASPECT;
                    let distance = (dx * dx + dy * dy).sqrt();
                    let strength = (1.0 - distance / 60.0).max(0.0);
                    value += (distance * 0.4 - frame.time * 7.0).sin() * strength * 1.4;
                }

                // Bright crests with empty space between them.
                let level = (value / 3.0 * 0.5 + 0.5).clamp(0.0, 1.0);
                let crest = (1.0 - (level * 4.0).fract() * 2.0).abs();
                let light = (crest * 0.75 + level * 0.25).powf(1.5);
                let color = scale(frame.palette.at(level), 0.35 + light * 0.65);
                grid.put(column as i32, row as i32, shade(light), color);
            }
        }
    }
}
