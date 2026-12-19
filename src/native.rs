//! Starting the program on a computer: as a wallpaper, in a window, or only
//! long enough to save one image.

use crate::app::{App, View};
use crate::options::{self, Export, HELP, Options};
use crate::picture::Picture;
use crate::{command, model, read_keys, screen_view, window_pointer, window_settings};
use macroquad::prelude::*;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// An exported image shows a scene that has been running for this long.
const EXPORT_SECONDS: f32 = 6.0;

pub fn main() -> ExitCode {
    #[cfg(windows)]
    crate::windows::system::use_parent_console();

    let arguments = std::env::args().skip(1);
    let options = match Options::parse(options::load_settings(), arguments) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if options.help {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }

    let picture = options.settings.picture.as_deref().and_then(|path| {
        options::load_picture(path)
            .inspect_err(|error| eprintln!("{error}"))
            .ok()
    });

    if let Some(export) = options.export {
        let settings = options.settings;
        // A wallpaper can wait for the model in the background. One image
        // needs the answer first.
        let picture = picture.map(|mut picture| {
            if picture.needs_model() {
                picture.set_subject(model::find_subject(&picture));
            }
            picture
        });
        macroquad::Window::from_config(window_settings(320, 180), async move {
            save_image(App::new(settings, picture), export).await;
        });
        return ExitCode::SUCCESS;
    }
    run(options, picture)
}

/// Wallpapers exist only on Windows. Everything else gets the window.
#[cfg(not(windows))]
fn run(options: Options, picture: Option<Picture>) -> ExitCode {
    show_window(options, picture);
    ExitCode::SUCCESS
}

#[cfg(windows)]
fn run(options: Options, picture: Option<Picture>) -> ExitCode {
    use crate::windows::system::{SingleInstance, message_box};

    if options.window {
        show_window(options, picture);
        return ExitCode::SUCCESS;
    }
    let Some(instance) = SingleInstance::claim() else {
        message_box("Glyphwall is already running. Its menu is the @ icon next to the clock.");
        return ExitCode::SUCCESS;
    };
    // Dropped, and so switched off, when this function ends.
    let _hidden = crate::windows::desktop::StartHidden::new();
    macroquad::Window::from_config(window_settings(320, 180), async move {
        if let Err(error) = show_wallpaper(options, picture, instance).await {
            message_box(&error);
        }
    });
    ExitCode::SUCCESS
}

fn show_window(options: Options, picture: Option<Picture>) {
    macroquad::Window::from_config(window_settings(1280, 720), async move {
        let mut app = App::new(options.settings, picture);
        while !is_key_pressed(KeyCode::Escape) {
            let start = Instant::now();
            for command in command::take_all() {
                app.apply(command);
            }
            read_keys(&mut app);
            app.frame(
                get_frame_time(),
                window_pointer(),
                time_of_day(),
                &screen_view(),
            );
            rest(start, app.settings.fps);
            next_frame().await;
        }
    });
}

#[cfg(windows)]
async fn show_wallpaper(
    options: Options,
    picture: Option<Picture>,
    instance: crate::windows::system::SingleInstance,
) -> Result<(), String> {
    use crate::command::{Command, take_all};
    use crate::windows::desktop::{self, Desktop};
    use crate::windows::tray::{self, Tray};

    /// How often to check for a new screen size or a restarted Explorer.
    const CHECK_EVERY: Duration = Duration::from_secs(1);
    /// Enough for a wallpaper that is covered, or that shows only the clock.
    const QUIET_FPS: u32 = 4;
    /// The window is shown after this many frames. The first ones are still
    /// drawn for the small size it was created with.
    const HIDDEN_FRAMES: u32 = 3;

    let desktop = Desktop::attach()?;
    let mut app = App::new(options.settings, picture);
    let _tray = Tray::start(&app.settings)?;
    let mut checked = Instant::now();
    let mut frames = 0;

    loop {
        let start = Instant::now();
        let before = app.settings.clone();
        for command in take_all() {
            if matches!(command, Command::Quit) {
                return Ok(());
            }
            app.apply(command);
        }
        if app.settings != before {
            tray::show_settings(&app.settings);
            if let Err(error) = options::save_settings(&app.settings) {
                eprintln!("Could not save the settings: {error}");
            }
        }

        if checked.elapsed() > CHECK_EVERY {
            checked = start;
            if !desktop.is_alive() {
                // Explorer restarted and took our window with it. A fresh copy
                // of the program waits for the new desktop.
                drop(instance);
                return std::env::current_exe()
                    .and_then(|program| {
                        std::process::Command::new(program)
                            .args(std::env::args_os().skip(1))
                            .spawn()
                    })
                    .map(|_| ())
                    .map_err(|error| format!("Could not start again: {error}"));
            }
            desktop.fit();
        }

        app.frame(
            get_frame_time(),
            desktop::pointer(),
            time_of_day(),
            &screen_view(),
        );
        let quiet = frames > HIDDEN_FRAMES && (app.is_still() || desktop.is_covered());
        rest(start, if quiet { QUIET_FPS } else { app.settings.fps });
        next_frame().await;
        if frames <= HIDDEN_FRAMES {
            frames += 1;
            if frames == HIDDEN_FRAMES {
                desktop.show();
            }
        }
    }
}

/// Runs the scene without showing it, then saves the last frame.
async fn save_image(mut app: App, export: Export) {
    const STEP: f32 = 1.0 / 30.0;

    let pixels = vec2(export.width as f32, export.height as f32);
    let target = render_target(export.width, export.height);
    let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, pixels.x, pixels.y));
    camera.render_target = Some(target.clone());
    let view = View {
        size: pixels,
        pixels,
        // The text has the same size relative to the screen as in 1080p.
        scale: pixels.y / 1080.0,
    };

    for _ in 0..(EXPORT_SECONDS / STEP) as u32 {
        set_camera(&camera);
        app.frame(STEP, None, time_of_day(), &view);
        next_frame().await;
    }

    // The graphics card hands the rows over from bottom to top.
    let image = target.texture.get_texture_data();
    let row = export.width as usize * 4;
    let bytes: Vec<u8> = image.bytes.rchunks(row).flatten().copied().collect();
    let saved = image::save_buffer(
        &export.path,
        &bytes,
        export.width,
        export.height,
        image::ColorType::Rgba8,
    );
    match saved {
        Ok(()) => println!("Saved {}", export.path.display()),
        Err(error) => eprintln!("Could not save {}: {error}", export.path.display()),
    }
}

/// Sleeps until it is time for the next frame.
fn rest(start: Instant, fps: u32) {
    let frame = Duration::from_secs(1) / fps;
    std::thread::sleep(frame.saturating_sub(start.elapsed()));
}

#[cfg(windows)]
fn time_of_day() -> (u32, u32) {
    crate::windows::system::time_of_day()
}

/// Rust's standard library has no local time, so other systems show UTC.
#[cfg(not(windows))]
fn time_of_day() -> (u32, u32) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let minutes = (now.as_secs() / 60 % (24 * 60)) as u32;
    (minutes / 60, minutes % 60)
}
