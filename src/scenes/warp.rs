//! Flying through stars. The mouse steers.

use super::{CELL_ASPECT, Frame, Scene};
use crate::grid::{Grid, scale};
use crate::rng::Rng;

const STARS: usize = 900;
const FAR: f32 = 1.0;
const NEAR: f32 = 0.02;
const SPEED: f32 = 0.22;

struct Star {
    x: f32,
    y: f32,
    z: f32,
}

impl Star {
    fn new(rng: &mut Rng, z: f32) -> Self {
        Self {
            x: rng.range(-1.0, 1.0),
            y: rng.range(-1.0, 1.0),
            z,
        }
    }
}

pub struct Warp {
    rng: Rng,
    stars: Vec<Star>,
    center: Option<(f32, f32)>,
}

impl Default for Warp {
    fn default() -> Self {
        let mut rng = Rng::new(0x57A2);
        let stars = (0..STARS)
            .map(|_| {
                let z = rng.range(NEAR, FAR);
                Star::new(&mut rng, z)
            })
            .collect();
        Self {
            rng,
            stars,
            center: None,
        }
    }
}

impl Scene for Warp {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        let (cols, rows) = (grid.cols as f32, grid.rows as f32);
        let middle = (cols / 2.0, rows / 2.0);
        let target = frame.pointer.map_or(middle, |(x, y)| {
            (
                middle.0 + (x - middle.0) * 0.4,
                middle.1 + (y - middle.1) * 0.4,
            )
        });
        let ease = (frame.step * 2.0).min(1.0);
        let old = self.center.unwrap_or(middle);
        let center = (
            old.0 + (target.0 - old.0) * ease,
            old.1 + (target.1 - old.1) * ease,
        );
        self.center = Some(center);

        let place = |star: &Star, z: f32| {
            let size = cols * 0.25 / z;
            (
                center.0 + star.x * size,
                center.1 + star.y * size / CELL_ASPECT,
            )
        };

        for star in &mut self.stars {
            star.z -= SPEED * frame.step;
            let head = place(star, star.z.max(NEAR));
            let outside = !(-20.0..=cols + 20.0).contains(&head.0)
                || !(-20.0..=rows + 20.0).contains(&head.1);
            if star.z <= NEAR || outside {
                *star = Star::new(&mut self.rng, FAR);
                continue;
            }

            // A trail from where the star was a moment ago.
            let near = 1.0 - star.z / FAR;
            let tail = place(star, star.z + 0.01 + near * 0.035);
            let (dx, dy) = (head.0 - tail.0, head.1 - tail.1);
            let length = dx.abs().max(dy.abs() * CELL_ASPECT).ceil().clamp(1.0, 60.0);
            let glyph = trail_glyph(dx, dy);
            let color = frame.palette.at(0.15 + near * 0.85);
            for step in 0..length as i32 {
                let part = step as f32 / length;
                let (x, y) = (tail.0 + dx * part, tail.1 + dy * part);
                let fade = 0.2 + part * 0.6;
                grid.put(
                    x.floor() as i32,
                    y.floor() as i32,
                    glyph,
                    scale(color, fade),
                );
            }
            let tip = match near {
                n if n > 0.75 => b'@',
                n if n > 0.5 => b'*',
                n if n > 0.25 => b'+',
                _ => b'.',
            };
            grid.put(head.0.floor() as i32, head.1.floor() as i32, tip, color);
        }
    }
}

/// The character that points the same way as the trail.
fn trail_glyph(dx: f32, dy: f32) -> u8 {
    if dx.abs() < 1.0 && dy.abs() < 0.5 {
        return b'.';
    }
    let slope = dy * CELL_ASPECT / if dx == 0.0 { 0.001 } else { dx };
    match slope.abs() {
        s if s < 0.4 => b'-',
        s if s > 2.4 => b'|',
        _ if slope > 0.0 => b'\\',
        _ => b'/',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trails_point_along_their_direction() {
        assert_eq!(trail_glyph(10.0, 0.0), b'-');
        assert_eq!(trail_glyph(0.0, 10.0), b'|');
        assert_eq!(trail_glyph(10.0, 5.0), b'\\');
        assert_eq!(trail_glyph(10.0, -5.0), b'/');
        assert_eq!(trail_glyph(0.1, 0.1), b'.');
    }
}
