//! Glyphwall: a live wallpaper made of ASCII characters.
//!
//! The same scenes run in three places: behind the desktop icons on Windows,
//! in a normal window, and in the browser.

// A wallpaper should not open a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod clock;
mod command;
mod convert;
mod font;
mod grid;
mod loading;
#[cfg(not(target_arch = "wasm32"))]
mod model;
#[cfg(not(target_arch = "wasm32"))]
mod options;
mod palette;
mod picture;
mod renderer;
mod rng;
mod scenes;
// The web page keeps its own settings, so part of this file is unused there.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod settings;
#[cfg(not(target_arch = "wasm32"))]
mod subject;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(windows)]
mod windows;

use app::{App, View};
use macroquad::prelude::*;

fn window_settings(width: i32, height: i32) -> Conf {
    Conf {
        window_title: "Glyphwall".to_string(),
        window_width: width,
        window_height: height,
        high_dpi: true,
        ..Default::default()
    }
}

/// The whole window.
fn screen_view() -> View {
    let size = vec2(screen_width(), screen_height());
    let scale = screen_dpi_scale();
    View {
        size,
        pixels: (size * scale).round(),
        scale,
    }
}

/// The mouse in real pixels, once it has moved.
fn window_pointer() -> Option<(f32, f32)> {
    let (x, y) = mouse_position();
    let inside = x > 0.0 && y > 0.0 && x < screen_width() && y < screen_height();
    inside.then_some((x * screen_dpi_scale(), y * screen_dpi_scale()))
}

/// Number keys pick a scene, C the colors, S the size, T the clock, M the mouse.
/// On the web the page reads the keys, so that its buttons always show the
/// right choice.
#[cfg(not(target_arch = "wasm32"))]
fn read_keys(app: &mut App) {
    use palette::PALETTES;
    use scenes::SceneKind;
    use settings::GlyphSize;

    const NUMBERS: [KeyCode; 8] = [
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
        KeyCode::Key6,
        KeyCode::Key7,
        KeyCode::Key8,
    ];
    for (key, scene) in NUMBERS.into_iter().zip(SceneKind::ALL.iter().copied()) {
        if is_key_pressed(key) {
            app.apply(command::Command::Scene(scene));
        }
    }
    if is_key_pressed(KeyCode::C) {
        app.settings.palette = (app.settings.palette + 1) % PALETTES.len();
    }
    if is_key_pressed(KeyCode::S) {
        let next = app.settings.size as usize + 1;
        app.settings.size = GlyphSize::ALL[next % GlyphSize::ALL.len()];
    }
    if is_key_pressed(KeyCode::T) {
        app.settings.clock = !app.settings.clock;
    }
    if is_key_pressed(KeyCode::M) {
        app.settings.mouse = !app.settings.mouse;
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    macroquad::Window::from_config(window_settings(1280, 720), async {
        let mut app = App::new(settings::Settings::default(), None);
        loop {
            for command in command::take_all() {
                app.apply(command);
            }
            app.frame(
                get_frame_time(),
                window_pointer(),
                web::time_of_day(),
                &screen_view(),
            );
            next_frame().await;
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    native::main()
}

#[cfg(not(target_arch = "wasm32"))]
mod native;
