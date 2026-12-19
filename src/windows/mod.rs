//! Everything that talks to Windows directly.
//!
//! These calls are C functions, so they are `unsafe`: Rust cannot check them.
//! The rule in this folder is that no `unsafe` leaves it. The functions marked
//! `pub` are ordinary safe Rust.

pub mod desktop;
pub mod system;
pub mod tray;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Text the way Windows wants it: UTF-16 with a zero at the end.
fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_text_ends_in_zero() {
        assert_eq!(wide("ab"), [97, 98, 0]);
    }
}
