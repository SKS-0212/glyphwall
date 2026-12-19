//! The command line, the settings file and picture files. Not used on the web.

use crate::picture::{MAX_SIDE, Picture};
use crate::settings::Settings;
use std::path::PathBuf;

pub const HELP: &str = "\
Glyphwall draws a live wallpaper with ASCII characters.

Usage: glyphwall [options]

  --scene NAME     city, rain, donut, fire, waves, warp, picture, none
  --palette NAME   neon, matrix, ice, ember, racing, mono
  --size NAME      small, medium, large
  --clock on|off   show a large clock
  --mouse on|off   let the mouse change the scenes (default on)
  --fps NUMBER     from 5 to 144 (default 30)
  --picture FILE   a PNG or JPEG file for the picture scene
  --cutout on|off  show only the subject of a photo (default on)
  --window         run in a normal window, not behind the desktop icons
  --export FILE    save one still image as a PNG and stop
  --export-size WxH  the size of that image (default 3840x2160)
  --help           show this text
";

#[derive(Debug, PartialEq)]
pub struct Export {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, PartialEq)]
pub struct Options {
    pub settings: Settings,
    pub window: bool,
    pub help: bool,
    pub export: Option<Export>,
}

impl Options {
    /// Starts from the saved settings and applies the command line to them.
    pub fn parse(
        settings: Settings,
        arguments: impl Iterator<Item = String>,
    ) -> Result<Self, String> {
        let mut options = Self {
            settings,
            window: false,
            help: false,
            export: None,
        };
        let mut export_path = None;
        let mut export_size = (3840, 2160);

        let mut arguments = arguments;
        while let Some(argument) = arguments.next() {
            let name = argument
                .strip_prefix("--")
                .ok_or_else(|| format!("\"{argument}\" is not an option. Try --help."))?;
            match name {
                "window" => options.window = true,
                "help" => options.help = true,
                _ => {
                    let value = arguments
                        .next()
                        .ok_or_else(|| format!("--{name} needs a value. Try --help."))?;
                    match name {
                        "export" => export_path = Some(PathBuf::from(value)),
                        "export-size" => export_size = parse_size(&value)?,
                        "picture" => {
                            options.settings.set("picture", &value)?;
                            options.settings.set("scene", "picture")?;
                        }
                        _ => options.settings.set(name, &value)?,
                    }
                }
            }
        }

        options.export = export_path.map(|path| Export {
            path,
            width: export_size.0,
            height: export_size.1,
        });
        Ok(options)
    }
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let valid = |side: &str| side.parse().ok().filter(|side| (64..=8192).contains(side));
    text.split_once('x')
        .and_then(|(width, height)| Some((valid(width)?, valid(height)?)))
        .ok_or_else(|| "--export-size must look like 1920x1080, up to 8192x8192.".to_string())
}

fn settings_path() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    Some(folder.join("glyphwall").join("settings.txt"))
}

pub fn load_settings() -> Settings {
    settings_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map_or_else(Settings::default, |text| Settings::from_text(&text))
}

pub fn save_settings(settings: &Settings) -> std::io::Result<()> {
    let Some(path) = settings_path() else {
        return Ok(());
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, settings.to_text())
}

/// Reads a picture file. The error is a sentence for the user.
pub fn load_picture(path: &str) -> Result<Picture, String> {
    let problem = |reason: String| format!("Could not open the picture {path}: {reason}");
    let image = image::io::Reader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|e| problem(e.to_string()))?
        .decode()
        .map_err(|e| problem(e.to_string()))?;
    // Small pictures stay as they are: enlarging them adds nothing.
    let image = if image.width().max(image.height()) > MAX_SIDE {
        image.thumbnail(MAX_SIDE, MAX_SIDE)
    } else {
        image
    }
    .to_rgba8();
    let (width, height) = (image.width() as usize, image.height() as usize);
    Picture::new(width, height, &image).ok_or_else(|| problem("it is empty".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::SceneKind;

    fn parse(text: &str) -> Result<Options, String> {
        Options::parse(
            Settings::default(),
            text.split_whitespace().map(String::from),
        )
    }

    #[test]
    fn options_change_the_settings() {
        let options = parse("--scene fire --fps 60 --window").unwrap();

        assert_eq!(options.settings.scene, SceneKind::Fire);
        assert_eq!(options.settings.fps, 60);
        assert!(options.window);
    }

    #[test]
    fn a_picture_also_selects_its_scene() {
        let options = parse("--picture cat.png").unwrap();

        assert_eq!(options.settings.scene, SceneKind::Picture);
        assert_eq!(options.settings.picture.as_deref(), Some("cat.png"));
    }

    #[test]
    fn export_reads_its_size() {
        let export = parse("--export-size 1920x1080 --export a.png")
            .unwrap()
            .export
            .unwrap();

        assert_eq!((export.width, export.height), (1920, 1080));
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(parse("fire").is_err());
        assert!(parse("--scene").is_err());
        assert!(parse("--speed 3").is_err());
        assert!(parse("--export-size 10x99999").is_err());
    }
}
