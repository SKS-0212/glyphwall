//! Runs the subject finder on its own thread. Not used on the web, where the
//! page does the same with a worker.

use crate::command::{Command, send};
use crate::picture::Picture;
use crate::subject;
use std::sync::Arc;

/// U2-Netp, under the Apache License 2.0 (see assets/model).
const MODEL: &[u8] = include_bytes!("../assets/model/u2netp.onnx");

/// Returns an empty mask when the model fails. The picture then keeps its
/// background, which still looks fine.
pub fn find_subject(picture: &Picture) -> Vec<u8> {
    subject::find(MODEL, picture.rgb(), picture.width, picture.height)
        .inspect_err(|error| eprintln!("Could not look for the subject: {error}"))
        .unwrap_or_default()
}

/// Starts looking, and always sends an answer: the loading screen waits for it.
pub fn find_subject_later(picture: &Arc<Picture>) {
    let picture = Arc::clone(picture);
    std::thread::spawn(move || {
        let mask = find_subject(&picture);
        send(Command::Subject(picture.id, mask));
    });
}
