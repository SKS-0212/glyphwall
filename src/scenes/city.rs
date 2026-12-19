//! A night city drifting past, mirrored in the water below it.

use super::{CELL_ASPECT, Frame, Scene};
use crate::grid::{Grid, scale, shade};
use crate::rng::{Rng, hash};

struct Building {
    left: f32,
    width: i32,
    height: i32,
    id: u32,
    antenna: i32,
}

struct Layer {
    buildings: Vec<Building>,
    /// The layer repeats after this many columns.
    span: f32,
    /// Columns per second.
    speed: f32,
    /// 0 is the far haze, 1 is right in front.
    depth: f32,
}

#[derive(Default)]
pub struct City {
    size: (usize, usize),
    layers: Vec<Layer>,
}

impl City {
    fn rebuild(&mut self, cols: usize, rows: usize) {
        self.size = (cols, rows);
        let mut rng = Rng::new(0xC17F);
        let mut id = 0;
        // Depth, speed, and the tallest building as a part of the sky.
        self.layers = [(0.0, 0.5, 0.7), (0.5, 1.1, 0.58), (1.0, 2.2, 0.42)]
            .into_iter()
            .map(|(depth, speed, tallest)| {
                let tallest = horizon(rows) as f32 * tallest;
                let mut buildings = Vec::new();
                let mut left = 0.0;
                while left < cols as f32 + 40.0 {
                    let width = rng.range(9.0, 15.0 + depth * 9.0) as i32;
                    let has_antenna = rng.chance(0.35);
                    id += 1;
                    buildings.push(Building {
                        left,
                        width,
                        height: (tallest * rng.range(0.4, 1.0)) as i32,
                        id,
                        antenna: if has_antenna {
                            rng.range(2.0, 6.0) as i32
                        } else {
                            0
                        },
                    });
                    left += width as f32 + rng.range(0.0, 1.0 + depth * 8.0).floor();
                }
                Layer {
                    buildings,
                    span: left,
                    speed,
                    depth,
                }
            })
            .collect();
    }
}

impl Scene for City {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        if self.size != (grid.cols, grid.rows) {
            self.rebuild(grid.cols, grid.rows);
        }
        let shore = horizon(grid.rows);

        draw_sky(grid, frame, shore);
        for layer in &self.layers {
            // Flying cars pass behind the front row of buildings.
            if layer.depth == 1.0 {
                draw_traffic(grid, frame, shore);
            }
            for building in &layer.buildings {
                // Wrap around, starting a little off the left edge.
                let moved = building.left - frame.time * layer.speed;
                let left = moved.rem_euclid(layer.span).floor() as i32 - 30;
                draw_building(grid, frame, building, left, shore, layer.depth);
            }
        }
        draw_water(grid, frame, shore);
    }
}

/// The row where the city meets the water.
fn horizon(rows: usize) -> i32 {
    (rows as f32 * 0.74) as i32
}

fn draw_sky(grid: &mut Grid, frame: &Frame, shore: i32) {
    for y in 0..shore {
        for x in 0..grid.cols as i32 {
            let seed = hash(x as u32, y as u32, 77);
            if seed > 0.982 {
                let twinkle = (frame.time * (0.4 + seed * 1.5) + seed * 5000.0).sin() * 0.5 + 0.5;
                let glyph = if seed > 0.998 { b'*' } else { b'.' };
                grid.put(x, y, glyph, frame.palette.at(0.15 + twinkle * 0.55));
            }
        }
    }

    // The moon, lit from the upper left, with a few dark craters.
    let radius = shore as f32 * 0.2;
    let (cx, cy) = (grid.cols as f32 * 0.76, shore as f32 * 0.26);
    let reach = radius.ceil() as i32;
    for dy in -reach..=reach {
        for dx in -(reach * 2)..=(reach * 2) {
            let (nx, ny) = (dx as f32 / CELL_ASPECT / radius, dy as f32 / radius);
            let distance = nx * nx + ny * ny;
            if distance > 1.0 {
                continue;
            }
            let nz = (1.0 - distance).sqrt();
            let craters = ((nx * 5.0 + 1.0).sin() * (ny * 6.0 + 0.5).cos()).max(0.0) * 0.28;
            let light = (nz * 0.75 - nx * 0.35 - ny * 0.35 - craters).clamp(0.08, 1.0);
            let (x, y) = ((cx + dx as f32) as i32, (cy + dy as f32) as i32);
            grid.put(x, y, shade(light), frame.palette.at(0.35 + light * 0.65));
        }
    }
}

fn draw_building(
    grid: &mut Grid,
    frame: &Frame,
    building: &Building,
    left: i32,
    shore: i32,
    depth: f32,
) {
    let top = shore - building.height;
    let right = left + building.width - 1;
    let edge = scale(frame.palette.at(0.2 + depth * 0.35), 0.45 + depth * 0.55);

    for y in top..shore {
        for x in left..=right {
            let (column, row) = (x - left, y - top);
            let glyph = if row == 0 {
                b'_'
            } else if x == left || x == right {
                b'|'
            } else {
                b' '
            };
            grid.put(x, y, glyph, edge);

            // Windows: pairs of characters, on every second row.
            let inside = column >= 2 && x <= right - 2;
            if !inside || row < 2 || row % 2 != 0 || column % 3 == 1 {
                continue;
            }
            let window = (column / 3) as u32;
            let floor = row as u32;
            // Every window thinks about its light switch at its own pace.
            let offset = hash(building.id, window, floor) * 40.0;
            let moment = ((frame.time + offset) / 25.0) as u32;
            let lit = hash(building.id ^ (moment << 12), window, floor);
            if lit < 0.34 + depth * 0.1 {
                let warmth = 0.45 + hash(building.id, floor, window) * 0.5;
                let color = scale(frame.palette.at(warmth), 0.4 + depth * 0.6);
                grid.put(x, y, if depth == 0.0 { b':' } else { b'#' }, color);
            } else if depth > 0.0 {
                grid.put(x, y, b'.', scale(edge, 0.55));
            }
        }
    }

    let middle = left + building.width / 2;
    for step in 1..=building.antenna {
        grid.put(middle, top - step, b'|', edge);
    }
    let blink = (frame.time * 0.8 + building.id as f32 * 0.37).fract() < 0.5;
    if building.antenna > 0 && blink {
        grid.put(middle, top - building.antenna, b'*', [255, 60, 70]);
    }
}

fn draw_traffic(grid: &mut Grid, frame: &Frame, shore: i32) {
    let cols = grid.cols as f32;
    for car in 0..7u32 {
        let lane = shore - 4 - (hash(car, 5, 5) * shore as f32 * 0.5) as i32;
        let speed = 7.0 + hash(car, 8, 1) * 14.0;
        let place = (hash(car, 2, 9) * cols + frame.time * speed).rem_euclid(cols + 40.0) - 20.0;
        let forward = car % 2 == 0;
        let (x, body, behind) = if forward {
            (place as i32, "=>", -1)
        } else {
            ((cols - place) as i32, "<=", 1)
        };
        let color = frame.palette.at(if forward { 0.95 } else { 0.5 });
        for step in 1..=7 {
            let start = if forward { x } else { x + 1 };
            let fade = 0.7 - step as f32 * 0.09;
            grid.put(start + behind * step, lane, b'-', scale(color, fade));
        }
        grid.write(x, lane, body, color);
    }
}

fn draw_water(grid: &mut Grid, frame: &Frame, shore: i32) {
    for y in shore..grid.rows as i32 {
        let below = y - shore;
        let calm = 1.0 - below as f32 / (grid.rows as i32 - shore).max(1) as f32;
        for x in 0..grid.cols as i32 {
            // The reflection sways more the closer it is to us.
            let sway = (below as f32 * 0.9 + frame.time * 1.7).sin()
                + (x as f32 * 0.07 + below as f32 * 0.5 - frame.time).sin();
            let shift = (sway * (0.3 + below as f32 * 0.13)).round() as i32;
            // Two rows of city fit in one row of water.
            let (glyph, color) = grid.get(x + shift, shore - 1 - below * 2);
            if glyph != b' ' {
                let glyph = if glyph == b'|' || glyph == b'_' {
                    b':'
                } else {
                    b'='
                };
                grid.put(x, y, glyph, scale(color, 0.25 + calm * 0.35));
                continue;
            }
            let ripple = (x as f32 * 0.16 + frame.time * 0.9 + below as f32 * 2.3).sin()
                * (x as f32 * 0.043 - frame.time * 0.4 + below as f32).cos();
            if ripple > 0.66 {
                grid.put(x, y, b'~', scale(frame.palette.at(0.3), 0.75));
            }
        }
    }
}
