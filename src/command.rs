//! Changes asked for from outside the drawing loop: the tray menu runs on its
//! own thread, and the web page calls in from JavaScript. Both leave a command
//! here, and the loop picks it up before the next frame.

use crate::picture::Picture;
use crate::scenes::SceneKind;
use crate::settings::GlyphSize;
use std::sync::{Mutex, PoisonError};

pub enum Command {
    Scene(SceneKind),
    Palette(usize),
    Size(GlyphSize),
    Clock(bool),
    /// Let the mouse change the scenes.
    Mouse(bool),
    /// A picture file is being opened, or that did not work.
    Loading(bool),
    /// A picture, and its path when it came from a file.
    Picture(Picture, Option<String>),
    /// What the model found in the picture with this id.
    Subject(u32, Vec<u8>),
    /// Show only the subject of a photo, or all of it.
    CutOut(bool),
    #[cfg(windows)]
    Quit,
}

static QUEUE: Mutex<Vec<Command>> = Mutex::new(Vec::new());

pub fn send(command: Command) {
    QUEUE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(command);
}

pub fn take_all() -> Vec<Command> {
    std::mem::take(&mut *QUEUE.lock().unwrap_or_else(PoisonError::into_inner))
}
