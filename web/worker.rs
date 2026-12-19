//! The subject finder as its own small WebAssembly file. The page runs it in a
//! worker, next to the wallpaper, so the animation never stops.
//!
//! This is an example in Cargo's eyes: that way `cargo build` skips it and
//! only `scripts/build-web.ps1` builds it.

#[path = "../src/subject.rs"]
mod subject;

use std::sync::{Mutex, PoisonError};

struct Work {
    model: Vec<u8>,
    pixels: Vec<u8>,
    mask: Vec<u8>,
}

static WORK: Mutex<Work> = Mutex::new(Work {
    model: Vec::new(),
    pixels: Vec::new(),
    mask: Vec::new(),
});

/// Makes room for the model file and returns its address.
#[unsafe(no_mangle)]
pub extern "C" fn model_buffer(length: usize) -> *mut u8 {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    work.model = vec![0; length];
    work.model.as_mut_ptr()
}

/// Makes room for red, green and blue bytes and returns the address.
#[unsafe(no_mangle)]
pub extern "C" fn pixel_buffer(width: usize, height: usize) -> *mut u8 {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    work.pixels = vec![0; width * height * 3];
    work.pixels.as_mut_ptr()
}

/// Returns the address of the mask, one byte for each pixel, or zero when the
/// model could not run.
#[unsafe(no_mangle)]
pub extern "C" fn find_subject(width: usize, height: usize) -> *const u8 {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    if work.pixels.len() != width * height * 3 {
        return std::ptr::null();
    }
    match subject::find(&work.model, &work.pixels, width, height) {
        Ok(mask) => {
            work.mask = mask;
            work.mask.as_ptr()
        }
        Err(_) => std::ptr::null(),
    }
}

/// The AI runtime wants a source of random numbers, and WebAssembly has none.
/// Nothing here depends on them being unpredictable: they only vary the order
/// inside hash tables.
///
/// # Safety
/// `target` must point to `length` writable bytes.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(
    target: *mut u8,
    length: usize,
) -> Result<(), getrandom::Error> {
    // SAFETY: promised by the caller.
    unsafe { std::ptr::write_bytes(target, 0x5A, length) };
    Ok(())
}

/// Only needed because Cargo builds examples as programs.
fn main() {}
