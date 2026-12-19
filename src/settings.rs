//! What the user chose. The settings file and the command line use the same
//! names, so `scene=rain` in the file is `--scene rain` on the command line.

use crate::palette::PALETTES;
use crate::scenes::SceneKind;

pub const MIN_FPS: u32 = 5;
pub const MAX_FPS: u32 = 144;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphSize {
    Small,
    Medium,
    Large,
}

impl GlyphSize {
    pub const ALL: [GlyphSize; 3] = [GlyphSize::Small, GlyphSize::Medium, GlyphSize::Large];

    pub fn name(self) -> &'static str {
        match self {
            GlyphSize::Small => "small",
            GlyphSize::Medium => "medium",
            GlyphSize::Large => "large",
        }
    }

    /// The font size on a screen without scaling.
    pub fn font_size(self) -> f32 {
        match self {
            GlyphSize::Small => 10.0,
            GlyphSize::Medium => 13.5,
            GlyphSize::Large => 20.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub scene: SceneKind,
    /// A position in `PALETTES`.
    pub palette: usize,
    pub size: GlyphSize,
    pub clock: bool,
    /// Let the mouse change the scenes.
    pub mouse: bool,
    /// Show only the subject of a photo, with rain behind it.
    pub cut_out: bool,
    pub fps: u32,
    /// The path of the picture for the Picture scene.
    pub picture: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scene: SceneKind::City,
            palette: 0,
            size: GlyphSize::Medium,
            clock: false,
            mouse: true,
            cut_out: true,
            fps: 30,
            picture: None,
        }
    }
}

impl Settings {
    /// Without a scene only the clock is left, so it is switched on too.
    pub fn choose_scene(&mut self, scene: SceneKind) {
        self.scene = scene;
        if scene == SceneKind::None {
            self.clock = true;
        }
    }

    /// Changes one setting. The error is a sentence for the user.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let unknown = |choices: Vec<&str>| {
            format!(
                "{name} cannot be \"{value}\". Use one of: {}.",
                choices.join(", ")
            )
        };
        match name {
            "scene" => {
                let scene = SceneKind::ALL
                    .iter()
                    .copied()
                    .find(|scene| scene.name() == value)
                    .ok_or_else(|| unknown(SceneKind::ALL.iter().map(|s| s.name()).collect()))?;
                self.choose_scene(scene);
            }
            "palette" => {
                self.palette = PALETTES
                    .iter()
                    .position(|palette| palette.name == value)
                    .ok_or_else(|| unknown(PALETTES.iter().map(|p| p.name).collect()))?;
            }
            "size" => {
                self.size = GlyphSize::ALL
                    .into_iter()
                    .find(|size| size.name() == value)
                    .ok_or_else(|| unknown(GlyphSize::ALL.map(GlyphSize::name).to_vec()))?;
            }
            "clock" | "cutout" | "mouse" => {
                let on = match value {
                    "on" => true,
                    "off" => false,
                    _ => return Err(unknown(vec!["on", "off"])),
                };
                match name {
                    "clock" => self.clock = on,
                    "cutout" => self.cut_out = on,
                    _ => self.mouse = on,
                }
            }
            "fps" => {
                self.fps = value
                    .parse()
                    .ok()
                    .filter(|fps| (MIN_FPS..=MAX_FPS).contains(fps))
                    .ok_or_else(|| format!("fps must be from {MIN_FPS} to {MAX_FPS}."))?;
            }
            "picture" => self.picture = (!value.is_empty()).then(|| value.to_string()),
            _ => return Err(format!("There is no setting called \"{name}\".")),
        }
        Ok(())
    }

    /// Reads a settings file. Lines that make no sense are skipped, so a
    /// mistake in the file never stops the program from starting.
    pub fn from_text(text: &str) -> Self {
        let mut settings = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let _ = settings.set(name.trim(), value.trim());
        }
        settings
    }

    pub fn to_text(&self) -> String {
        let switch = |on: bool| if on { "on" } else { "off" };
        format!(
            "scene={}\npalette={}\nsize={}\nclock={}\nmouse={}\ncutout={}\nfps={}\npicture={}\n",
            self.scene.name(),
            PALETTES[self.palette].name,
            self.size.name(),
            switch(self.clock),
            switch(self.mouse),
            switch(self.cut_out),
            self.fps,
            self.picture.as_deref().unwrap_or_default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_being_saved_and_read() {
        let settings = Settings {
            scene: SceneKind::Rain,
            palette: 3,
            size: GlyphSize::Large,
            clock: true,
            mouse: false,
            cut_out: false,
            fps: 60,
            picture: Some(r"C:\My Pictures\a=b.png".to_string()),
        };

        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn an_empty_scene_brings_the_clock_unless_it_is_switched_off() {
        assert!(Settings::from_text("scene=none").clock);
        assert!(!Settings::from_text("scene=none\nclock=off").clock);
        assert!(!Settings::from_text("scene=rain").clock);
    }

    #[test]
    fn a_broken_file_gives_the_defaults() {
        let text = "scene=moon\nhello\n=\nfps=100000\nclock=maybe";

        assert_eq!(Settings::from_text(text), Settings::default());
    }

    #[test]
    fn a_wrong_value_names_the_choices() {
        let error = Settings::default().set("size", "huge").unwrap_err();

        assert_eq!(
            error,
            "size cannot be \"huge\". Use one of: small, medium, large."
        );
    }
}
