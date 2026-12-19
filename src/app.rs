//! Keeps the current scene going and draws it.

use crate::clock;
use crate::command::Command;
use crate::grid::Grid;
use crate::loading;
use crate::palette::PALETTES;
use crate::picture::Picture;
use crate::renderer::Renderer;
use crate::scenes::{Frame, Scene, SceneKind};
use crate::settings::Settings;
use macroquad::prelude::Vec2;
use std::sync::Arc;

/// A longer pause than this (a sleeping laptop, a hidden tab) is not replayed.
const LONGEST_STEP: f32 = 0.1;
/// The animation time starts again after this many seconds. A 32 bit number
/// gets less exact as it grows, and the movement would start to stutter.
const TIME_LIMIT: f32 = 3.0 * 60.0 * 60.0;
/// Pictures need more characters than the other scenes to be recognized.
const PICTURE_TEXT: f32 = 0.7;
/// The smallest font size for the mirror. It converts every camera frame, and
/// with more characters than this it could not keep up.
const MIRROR_TEXT: f32 = 8.5;
/// A scene appears out of the dark in this many seconds.
const FADE_SECONDS: f32 = 0.6;

/// The area to fill.
pub struct View {
    /// The size in the units that macroquad draws with.
    pub size: Vec2,
    /// The size in real pixels.
    pub pixels: Vec2,
    /// How much larger than normal the text should be.
    pub scale: f32,
}

pub struct App {
    pub settings: Settings,
    picture: Option<Arc<Picture>>,
    scene: Box<dyn Scene>,
    grid: Grid,
    renderer: Renderer,
    time: f32,
    /// True while a picture file is being opened.
    opening: bool,
    /// The picture that the model is looking at.
    searching: Option<u32>,
    /// How long the scene, or the loading screen, has been visible.
    age: f32,
}

impl App {
    pub fn new(settings: Settings, picture: Option<Picture>) -> Self {
        let picture = picture.map(Arc::new);
        Self {
            searching: look_for_subject(picture.as_ref()),
            scene: settings.scene.create(picture.clone(), settings.cut_out),
            picture,
            settings,
            grid: Grid::new(1, 1),
            renderer: Renderer::new(),
            time: 0.0,
            opening: false,
            age: 0.0,
        }
    }

    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Scene(scene) => self.show(scene),
            Command::Palette(palette) => self.settings.palette = palette % PALETTES.len(),
            Command::Size(size) => self.settings.size = size,
            Command::Clock(clock) => self.settings.clock = clock,
            Command::Mouse(mouse) => self.settings.mouse = mouse,
            Command::Loading(opening) => {
                self.opening = opening;
                self.age = 0.0;
            }
            Command::Picture(picture, path) => {
                self.opening = false;
                self.picture = Some(Arc::new(picture));
                self.searching = look_for_subject(self.picture.as_ref());
                self.settings.picture = path;
                self.show(SceneKind::Picture);
            }
            Command::Subject(id, mask) => {
                // The user may have chosen another picture in the meantime.
                if let Some(picture) = self.picture.as_ref().filter(|picture| picture.id == id) {
                    let mut picture = Picture::clone(picture);
                    picture.set_subject(mask);
                    self.picture = Some(Arc::new(picture));
                    self.searching = None;
                    self.refresh_picture();
                }
            }
            Command::CutOut(cut_out) => {
                self.settings.cut_out = cut_out;
                self.refresh_picture();
            }
            // The main loop ends the program before it gets here.
            #[cfg(windows)]
            Command::Quit => {}
        }
    }

    /// What the loading screen says, while there is something to wait for.
    fn loading_text(&self) -> Option<&'static str> {
        let needs_subject = self.settings.scene == SceneKind::Picture && self.settings.cut_out;
        if self.opening {
            Some("OPENING THE PICTURE")
        } else if needs_subject && self.searching.is_some() {
            Some("FINDING THE SUBJECT")
        } else {
            None
        }
    }

    /// True when nothing moves, so a few frames a second are enough.
    #[cfg(windows)]
    pub fn is_still(&self) -> bool {
        self.settings.scene == SceneKind::None
            && self.loading_text().is_none()
            && self.age > FADE_SECONDS
    }

    /// Draws the next frame. `pointer` is in real pixels.
    pub fn frame(
        &mut self,
        step: f32,
        pointer: Option<(f32, f32)>,
        time_of_day: (u32, u32),
        view: &View,
    ) {
        let step = step.clamp(0.0, LONGEST_STEP);
        self.time = (self.time + step) % TIME_LIMIT;
        self.age += step;

        let loading = self.loading_text();
        let is_picture = self.settings.scene == SceneKind::Picture
            && self.picture.is_some()
            && loading.is_none();
        let is_mirror = self.settings.scene == SceneKind::Mirror;
        let is_detailed = is_picture || is_mirror;
        let part = if is_detailed { PICTURE_TEXT } else { 1.0 };
        let smallest = if is_mirror { MIRROR_TEXT } else { 0.0 };
        let font_size = (self.settings.size.font_size() * part).max(smallest) * view.scale;
        let (cols, rows) = self.renderer.fit(font_size, view.pixels.x, view.pixels.y);
        if (self.grid.cols, self.grid.rows) != (cols, rows) {
            self.grid = Grid::new(cols, rows);
        }

        let cell = self.renderer.cell();
        let palette = &PALETTES[self.settings.palette];
        self.grid.clear();
        if let Some(text) = loading {
            loading::draw(&mut self.grid, palette, self.age, text);
        } else {
            let pointer = pointer.filter(|_| self.settings.mouse);
            self.scene.draw(
                &mut self.grid,
                &Frame {
                    time: self.time,
                    step,
                    pointer: pointer.map(|(x, y)| (x / cell.0, y / cell.1)),
                    palette,
                },
            );
            if self.age < FADE_SECONDS {
                self.grid.fade(self.age / FADE_SECONDS);
            }
            // After the fade, so the clock does not blink between scenes.
            if self.settings.clock {
                let alone = self.settings.scene == SceneKind::None;
                clock::draw(&mut self.grid, palette, time_of_day, alone);
            }
        }
        self.renderer
            .draw(&self.grid, palette, view.size, view.pixels);
    }

    fn show(&mut self, scene: SceneKind) {
        self.settings.choose_scene(scene);
        self.age = 0.0;
        self.scene = scene.create(self.picture.clone(), self.settings.cut_out);
    }

    fn refresh_picture(&mut self) {
        if self.settings.scene == SceneKind::Picture {
            self.show(SceneKind::Picture);
        }
    }
}

/// Asks the model about a photo, and returns the id to wait for. The answer is
/// a command. On the web the page asks its own worker.
fn look_for_subject(picture: Option<&Arc<Picture>>) -> Option<u32> {
    let picture = picture.filter(|picture| picture.needs_model())?;
    #[cfg(not(target_arch = "wasm32"))]
    crate::model::find_subject_later(picture);
    Some(picture.id)
}
