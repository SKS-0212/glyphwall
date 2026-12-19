//! Finds the subject of a picture with U2-Netp, a small neural network.
//!
//! The network looks at the picture and answers one question for every pixel:
//! does this belong to the main subject? It runs on the processor, so no
//! picture ever leaves the computer.

use tract_onnx::prelude::*;

/// The network always looks at a square of this many pixels.
const SIDE: usize = 320;
/// The average color and spread of the pictures it learned from. The input
/// must be shifted the same way.
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const SPREAD: [f32; 3] = [0.229, 0.224, 0.225];

/// Returns how likely each pixel is part of the subject, from 0 to 255.
/// `pixels` holds red, green and blue bytes.
pub fn find(model: &[u8], pixels: &[u8], width: usize, height: usize) -> TractResult<Vec<u8>> {
    let mut reader = model;
    let network = tract_onnx::onnx()
        .model_for_read(&mut reader)?
        .with_input_fact(0, f32::fact([1, 3, SIDE, SIDE]).into())?
        .into_optimized()?
        .into_runnable()?;

    let input = prepare(pixels, width, height);
    let input = Tensor::from_shape(&[1, 3, SIDE, SIDE], &input)?;
    let answers = network.run(tvec!(input.into()))?;
    let answer: Vec<f32> = answers[0]
        .cast_to::<f32>()?
        .to_plain_array_view::<f32>()?
        .iter()
        .copied()
        .collect();

    let mut mask = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            mask.push((smooth_at(&answer, x, y, width, height) * 255.0) as u8);
        }
    }
    Ok(mask)
}

/// Shrinks the picture to the square, averaging so that no detail is skipped.
fn prepare(pixels: &[u8], width: usize, height: usize) -> Vec<f32> {
    let strongest = f32::from(pixels.iter().copied().max().unwrap_or(0).max(1));
    let mut input = vec![0.0; 3 * SIDE * SIDE];
    for y in 0..SIDE {
        let top = y * height / SIDE;
        let bottom = ((y + 1) * height / SIDE).max(top + 1);
        for x in 0..SIDE {
            let left = x * width / SIDE;
            let right = ((x + 1) * width / SIDE).max(left + 1);
            let count = ((bottom - top) * (right - left)) as f32;
            for channel in 0..3 {
                let mut sum = 0.0;
                for row in top..bottom {
                    for column in left..right {
                        sum += f32::from(pixels[(row * width + column) * 3 + channel]);
                    }
                }
                let value = sum / count / strongest;
                input[(channel * SIDE + y) * SIDE + x] = (value - MEAN[channel]) / SPREAD[channel];
            }
        }
    }
    input
}

/// Reads the square answer at a place in the original picture, blending the
/// four closest values.
fn smooth_at(answer: &[f32], x: usize, y: usize, width: usize, height: usize) -> f32 {
    let last = (SIDE - 1) as f32;
    let place = |value: usize, size: usize| {
        ((value as f32 + 0.5) * SIDE as f32 / size as f32 - 0.5).clamp(0.0, last)
    };
    let (fx, fy) = (place(x, width), place(y, height));
    let (left, top) = (fx as usize, fy as usize);
    let (right, bottom) = ((left + 1).min(SIDE - 1), (top + 1).min(SIDE - 1));
    let (px, py) = (fx - left as f32, fy - top as f32);
    let at = |column: usize, row: usize| answer[row * SIDE + column];
    let upper = at(left, top) * (1.0 - px) + at(right, top) * px;
    let lower = at(left, bottom) * (1.0 - px) + at(right, bottom) * px;
    (upper * (1.0 - py) + lower * py).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &[u8] = include_bytes!("../assets/model/u2netp.onnx");

    #[test]
    fn a_ball_on_a_field_is_the_subject() {
        // A shaded red ball in front of a gray gradient.
        let (width, height) = (240, 160);
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (dx, dy) = (x as f32 - 120.0, y as f32 - 80.0);
                let distance = (dx * dx + dy * dy).sqrt();
                if distance < 45.0 {
                    let light = 1.0 - (dx + dy + 60.0).max(0.0) / 200.0;
                    pixels.extend([(230.0 * light) as u8, (40.0 * light) as u8, 30]);
                } else {
                    pixels.extend([150 + (y / 4) as u8; 3]);
                }
            }
        }

        let start = std::time::Instant::now();
        let mask = find(MODEL, &pixels, width, height).unwrap();
        println!("the model took {:?}", start.elapsed());

        assert_eq!(mask.len(), width * height);
        assert!(
            mask[80 * width + 120] > 200,
            "center {}",
            mask[80 * width + 120]
        );
        assert!(mask[5 * width + 5] < 50, "corner {}", mask[5 * width + 5]);
    }
}
