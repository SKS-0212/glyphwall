//! The animated scenes. Each one only knows how to fill a grid of characters.

mod city;
mod donut;
mod fire;
// Only the browser version has a camera.
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
pub mod mirror;
mod picture;
mod rain;
mod warp;
mod waves;

use crate::grid::Grid;
use crate::palette::Palette;
use crate::picture::Picture;
use std::sync::Arc;

/// Characters are about twice as tall as they are wide. Scenes use this to
/// keep circles round.
pub const CELL_ASPECT: f32 = 2.0;

/// What a scene may use to draw one frame.
pub struct Frame<'a> {
    /// Seconds since the program started.
    pub time: f32,
    /// Seconds since the previous frame.
    pub step: f32,
    /// The cell under the mouse.
    pub pointer: Option<(f32, f32)>,
    pub palette: &'a Palette,
}

pub trait Scene {
    /// Draws one frame. The grid is already clear, and its size may be
    /// different from the previous frame.
    fn draw(&mut self, grid: &mut Grid, frame: &Frame);
}

struct Nothing;

impl Scene for Nothing {
    fn draw(&mut self, _: &mut Grid, _: &Frame) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneKind {
    City,
    Rain,
    Donut,
    Fire,
    Waves,
    Warp,
    Picture,
    /// An empty screen, for a wallpaper with only the clock.
    None,
    /// The camera.
    Mirror,
}

impl SceneKind {
    /// The scenes to choose from. The mirror is last, because only the browser
    /// version offers it.
    pub const ALL: &[SceneKind] = if cfg!(any(test, target_arch = "wasm32")) {
        &Self::EVERY
    } else {
        Self::EVERY.split_last().unwrap().1
    };

    const EVERY: [SceneKind; 9] = [
        SceneKind::City,
        SceneKind::Rain,
        SceneKind::Donut,
        SceneKind::Fire,
        SceneKind::Waves,
        SceneKind::Warp,
        SceneKind::Picture,
        SceneKind::None,
        SceneKind::Mirror,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SceneKind::City => "city",
            SceneKind::Rain => "rain",
            SceneKind::Donut => "donut",
            SceneKind::Fire => "fire",
            SceneKind::Waves => "waves",
            SceneKind::Warp => "warp",
            SceneKind::Picture => "picture",
            SceneKind::None => "none",
            SceneKind::Mirror => "mirror",
        }
    }

    pub fn create(self, picture: Option<Arc<Picture>>, cut_out: bool) -> Box<dyn Scene> {
        match self {
            SceneKind::City => Box::new(city::City::default()),
            SceneKind::Rain => Box::new(rain::Rain::default()),
            SceneKind::Donut => Box::new(donut::Donut::default()),
            SceneKind::Fire => Box::new(fire::Fire::default()),
            SceneKind::Waves => Box::new(waves::Waves),
            SceneKind::Warp => Box::new(warp::Warp::default()),
            SceneKind::Picture => Box::new(picture::PictureScene::new(picture, cut_out)),
            SceneKind::None => Box::new(Nothing),
            SceneKind::Mirror => Box::new(mirror::Mirror::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::PALETTES;

    /// Runs a scene for a few frames and returns how many cells have ink.
    fn run(scene: &mut dyn Scene, cols: usize, rows: usize) -> usize {
        let mut grid = Grid::new(cols, rows);
        for number in 0..60 {
            grid.clear();
            scene.draw(
                &mut grid,
                &Frame {
                    time: number as f32 / 30.0,
                    step: 1.0 / 30.0,
                    pointer: (number % 2 == 0).then_some((cols as f32 / 2.0, 1.0)),
                    palette: &PALETTES[0],
                },
            );
        }
        assert!(
            grid.bytes()
                .chunks(4)
                .all(|cell| (32..127).contains(&cell[0]))
        );
        grid.bytes()
            .chunks(4)
            .filter(|cell| cell[0] != b' ')
            .count()
    }

    #[test]
    fn every_scene_draws_something_except_none() {
        for &kind in SceneKind::ALL {
            let inked = run(kind.create(None, true).as_mut(), 160, 50);
            if kind == SceneKind::None {
                assert_eq!(inked, 0);
            } else {
                assert!(inked > 20, "{} drew {inked} cells", kind.name());
            }
        }
    }

    #[test]
    fn every_scene_survives_any_size_and_resizing() {
        for &kind in SceneKind::ALL {
            let mut scene = kind.create(None, true);
            for (cols, rows) in [(1, 1), (2, 90), (400, 3), (31, 17), (120, 40)] {
                run(scene.as_mut(), cols, rows);
            }
        }
    }

    #[test]
    fn a_white_picture_is_brighter_than_a_black_one() {
        let white = Picture::new(4, 4, &[255; 64]).map(Arc::new);
        let black = Picture::new(4, 4, &[0, 0, 0, 255].repeat(16)).map(Arc::new);

        let inked = run(SceneKind::Picture.create(white, true).as_mut(), 40, 20);
        let empty = run(SceneKind::Picture.create(black, true).as_mut(), 40, 20);

        // The corners of the screen are outside this square picture.
        assert!(inked > empty + 300, "{inked} and {empty}");
    }
}
