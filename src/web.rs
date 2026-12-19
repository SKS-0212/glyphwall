//! Functions the web page calls from JavaScript.

use crate::command::{Command, send};
use crate::picture::Picture;
use crate::scenes::{SceneKind, mirror};
use crate::settings::GlyphSize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

/// Minutes since midnight. WebAssembly has no clock of its own.
static MINUTES: AtomicU32 = AtomicU32::new(0);
/// Where JavaScript writes the pixels of a chosen picture, or the mask that
/// belongs to it.
static PIXELS: Mutex<Vec<u8>> = Mutex::new(Vec::new());

pub fn time_of_day() -> (u32, u32) {
    let minutes = MINUTES.load(Ordering::Relaxed);
    (minutes / 60, minutes % 60)
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_time(hours: u32, minutes: u32) {
    MINUTES.store(hours * 60 + minutes, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_scene(index: u32) {
    if let Some(&scene) = SceneKind::ALL.get(index as usize) {
        send(Command::Scene(scene));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_palette(index: u32) {
    send(Command::Palette(index as usize));
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_size(index: u32) {
    if let Some(&size) = GlyphSize::ALL.get(index as usize) {
        send(Command::Size(size));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_clock(on: u32) {
    send(Command::Clock(on != 0));
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_cutout(on: u32) {
    send(Command::CutOut(on != 0));
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_mouse(on: u32) {
    send(Command::Mouse(on != 0));
}

/// Shows the loading screen while the page reads a picture.
#[unsafe(no_mangle)]
pub extern "C" fn wall_loading(on: u32) {
    send(Command::Loading(on != 0));
}

/// Makes room for this many bytes and returns the address.
#[unsafe(no_mangle)]
pub extern "C" fn wall_buffer(length: usize) -> *mut u8 {
    let mut pixels = PIXELS.lock().unwrap_or_else(PoisonError::into_inner);
    *pixels = vec![0; length];
    pixels.as_mut_ptr()
}

/// Shows the picture in the buffer: red, green, blue and alpha. Returns its id
/// when the page should look for the subject, and zero when there is no need.
#[unsafe(no_mangle)]
pub extern "C" fn wall_picture_show(width: usize, height: usize) -> u32 {
    let pixels = std::mem::take(&mut *PIXELS.lock().unwrap_or_else(PoisonError::into_inner));
    let Some(picture) = Picture::new(width, height, &pixels) else {
        return 0;
    };
    let id = if picture.needs_model() { picture.id } else { 0 };
    send(Command::Picture(picture, None));
    id
}

/// Shows the camera frame in the buffer: red, green, blue and alpha.
#[unsafe(no_mangle)]
pub extern "C" fn wall_camera_show(width: usize, height: usize) {
    let pixels = std::mem::take(&mut *PIXELS.lock().unwrap_or_else(PoisonError::into_inner));
    mirror::show(width, height, pixels);
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_camera_stop() {
    mirror::stop();
}

#[unsafe(no_mangle)]
pub extern "C" fn wall_realcolors(on: u32) {
    mirror::use_real_colors(on != 0);
}

/// Uses the mask in the buffer for the picture with this id.
#[unsafe(no_mangle)]
pub extern "C" fn wall_subject_show(id: u32) {
    let mask = std::mem::take(&mut *PIXELS.lock().unwrap_or_else(PoisonError::into_inner));
    send(Command::Subject(id, mask));
}
