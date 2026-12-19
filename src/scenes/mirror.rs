//! The camera as a live picture. Only the browser version has a camera: the
//! page reads it and leaves every frame here. Nothing is stored or sent.

use super::picture::{Painter, draw_hint};
use super::{Frame, Scene};
use crate::convert::Live;
use crate::grid::Grid;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

const HINT: [&str; 4] = [
    "+----------------------------+",
    "|  START THE CAMERA TO SEE   |",
    "|  YOURSELF IN CHARACTERS    |",
    "+----------------------------+",
];
/// Darker places show the rain instead.
const DARK: f32 = 0.07;

struct CameraFrame {
    /// Counts up, so the scene knows when there is something new.
    number: u32,
    width: usize,
    height: usize,
    /// Red, green, blue and alpha.
    pixels: Vec<u8>,
}

static NEWEST: Mutex<Option<CameraFrame>> = Mutex::new(None);
/// The colors of the camera instead of the colors of the theme.
static REAL_COLORS: AtomicBool = AtomicBool::new(false);

/// Replaces the previous frame. Frames with the wrong size are ignored.
pub fn show(width: usize, height: usize, pixels: Vec<u8>) {
    if width == 0 || height == 0 || pixels.len() != width * height * 4 {
        return;
    }
    let mut newest = NEWEST.lock().unwrap_or_else(PoisonError::into_inner);
    let number = newest.as_ref().map_or(0, |frame| frame.number) + 1;
    *newest = Some(CameraFrame {
        number,
        width,
        height,
        pixels,
    });
}

/// Forgets the last frame, so nobody stays on screen after the camera is off.
pub fn stop() {
    *NEWEST.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

pub fn use_real_colors(on: bool) {
    REAL_COLORS.store(on, Ordering::Relaxed);
}

#[derive(Default)]
pub struct Mirror {
    live: Live,
    painter: Painter,
    /// The frame and the grid size that were converted last.
    done: Option<(u32, usize, usize)>,
}

impl Scene for Mirror {
    fn draw(&mut self, grid: &mut Grid, frame: &Frame) {
        {
            let newest = NEWEST.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(camera) = newest.as_ref() else {
                self.done = None;
                draw_hint(grid, frame, &HINT);
                return;
            };
            let wanted = Some((camera.number, grid.cols, grid.rows));
            if self.done != wanted {
                self.live.convert(
                    (camera.width, camera.height),
                    &camera.pixels,
                    (grid.cols, grid.rows),
                );
                self.done = wanted;
            }
        }

        let real_colors = REAL_COLORS.load(Ordering::Relaxed);
        self.painter.paint(self.live.cells(), grid, frame, |cell| {
            if cell.light < DARK {
                None
            } else if real_colors {
                Some(cell.color)
            } else {
                Some(frame.palette.at(0.2 + cell.light * 0.8))
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::PALETTES;

    /// All in one test, because the camera is shared by the whole program.
    #[test]
    fn the_mirror_shows_the_camera_until_it_stops() {
        let (cols, rows) = (60, 20);
        let mut mirror = Mirror::default();
        let mut draw = || {
            let mut grid = Grid::new(cols, rows);
            let frame = Frame {
                time: 1.0,
                step: 0.03,
                pointer: None,
                palette: &PALETTES[1],
            };
            mirror.draw(&mut grid, &frame);
            // How much green there is on the left and on the right.
            let side = |from: i32| -> u32 {
                (0..rows as i32)
                    .flat_map(|y| (from..from + 25).map(move |x| (x, y)))
                    .map(|(x, y)| u32::from(grid.get(x, y).1[1]))
                    .sum()
            };
            let (hint, _) = grid.get(18, 9);
            let (_, color) = grid.get(5, 10);
            (side(0), side(35), hint, color)
        };

        // White on the left, black on the right.
        let pixels = (0..64 * 48)
            .flat_map(|index| {
                if index % 64 < 32 {
                    [255; 4]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        show(64, 48, pixels);
        let (left, right, ..) = draw();
        assert!(left > right * 2, "{left} and {right}");

        // A frame with missing bytes changes nothing.
        show(64, 48, vec![0; 10]);
        assert!(draw().0 > right * 2);

        // A red picture is green in the matrix theme, unless the user wants the
        // colors of the camera.
        show(64, 48, [200, 20, 20, 255].repeat(64 * 48));
        let [red, green, _] = draw().3;
        assert!(green > red, "{red} and {green}");
        use_real_colors(true);
        let [red, green, _] = draw().3;
        assert!(red > green * 2, "{red} and {green}");
        use_real_colors(false);

        stop();
        assert_eq!(draw().2, b'S', "the hint is back");
    }
}
