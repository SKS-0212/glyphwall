//! A picture, and what we know about it: which part is the subject, and
//! whether it is a photo or a simple graphic such as a logo.

use std::sync::atomic::{AtomicU32, Ordering};

/// Pictures are shrunk to this. It is still more detail than the smallest
/// text size can show.
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_SIDE: u32 = 1280;

/// A color channel may differ this much and still count as the background.
const SAME_COLOR: u8 = 24;
/// From this difference on, a pixel is certainly not background.
const OTHER_COLOR: u8 = 64;
/// A graphic is mostly made of this many colors, or fewer.
const GRAPHIC_COLORS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A logo, text or icon: a few flat colors on a plain background.
    Graphic,
    Photo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone)]
pub struct Picture {
    /// Lets a slow answer from the model find the picture it belongs to.
    pub id: u32,
    pub width: usize,
    pub height: usize,
    pub kind: Kind,
    /// Red, green and blue of every pixel.
    pixels: Vec<[u8; 3]>,
    /// How much each pixel belongs to the subject, from 0 to 255.
    subject: Option<Vec<u8>>,
    /// True when the background was plain or transparent. Then the subject is
    /// known exactly, and there is no background worth keeping.
    exact: bool,
    /// True when the model has looked, also when it found nothing.
    searched: bool,
}

impl Picture {
    /// `bytes` holds red, green, blue and alpha. Returns nothing when there
    /// are too few or too many of them.
    pub fn new(width: usize, height: usize, bytes: &[u8]) -> Option<Self> {
        static NEXT_ID: AtomicU32 = AtomicU32::new(1);

        if width == 0 || height == 0 || bytes.len() != width * height * 4 {
            return None;
        }
        let (colors, _) = bytes.as_chunks::<4>();
        let pixels: Vec<[u8; 3]> = colors.iter().map(|&[r, g, b, _]| [r, g, b]).collect();
        let alpha: Vec<u8> = colors.iter().map(|&[_, _, _, a]| a).collect();

        let clear = alpha.iter().filter(|&&a| a < 128).count();
        let (subject, kind) = if clear * 50 > alpha.len() {
            let kind = kind_of(&pixels, &alpha);
            (Some(alpha), kind)
        } else {
            plain_background(&pixels, width, height)
                .and_then(|background| separate(&pixels, width, height, background))
                .map_or((None, Kind::Photo), |(mask, kind)| (Some(mask), kind))
        };
        Some(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            kind,
            pixels,
            exact: subject.is_some(),
            searched: false,
            subject,
        })
    }

    /// True for a photo, until the model has looked at it.
    pub fn needs_model(&self) -> bool {
        !self.exact && !self.searched
    }

    pub fn is_exact(&self) -> bool {
        self.exact
    }

    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        self.pixels[y * self.width + x]
    }

    /// Red, green and blue bytes, the way the model wants them.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn rgb(&self) -> &[u8] {
        self.pixels.as_flattened()
    }

    /// Keeps the answer of the model, unless it found no clear subject.
    /// An empty mask means that the model did not work.
    pub fn set_subject(&mut self, mask: Vec<u8>) {
        self.searched = true;
        let inside = mask.iter().filter(|&&value| value > 127).count();
        let part = inside as f32 / self.pixels.len() as f32;
        if mask.len() == self.pixels.len() && (0.02..0.85).contains(&part) {
            // The model is unsure near the outline. This makes it decide.
            let sure = |value: u8| smooth(f32::from(value) / 255.0, 0.3, 0.7);
            self.subject = Some(mask.into_iter().map(|v| (sure(v) * 255.0) as u8).collect());
        }
    }

    /// The subject, if there is one to show on its own.
    pub fn subject(&self, cut_out: bool) -> Option<&[u8]> {
        self.subject.as_deref().filter(|_| cut_out || self.exact)
    }

    /// The box around a subject, without the last few stray pixels.
    pub fn bounds(&self, mask: &[u8]) -> Area {
        let mut columns = vec![0u32; self.width];
        let mut rows = vec![0u32; self.height];
        for (index, &value) in mask.iter().enumerate() {
            if value > 127 {
                columns[index % self.width] += 1;
                rows[index / self.width] += 1;
            }
        }
        let (left, right) = ends(&columns);
        let (top, bottom) = ends(&rows);
        Area {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// 0 below `low`, 1 above `high`, and a soft step in between.
pub fn smooth(value: f32, low: f32, high: f32) -> f32 {
    let part = ((value - low) / (high - low)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Where the counted pixels start and end, ignoring a thousandth at each end.
fn ends(counts: &[u32]) -> (f32, f32) {
    let ignore = counts.iter().sum::<u32>() / 1000;
    let passes = |seen: &mut u32, count: u32| {
        *seen += count;
        *seen > ignore
    };
    let (mut before, mut after) = (0, 0);
    let first = counts.iter().position(|&count| passes(&mut before, count));
    let last = counts.iter().rposition(|&count| passes(&mut after, count));
    match (first, last) {
        (Some(first), Some(last)) if first <= last => (first as f32, last as f32 + 1.0),
        _ => (0.0, counts.len() as f32),
    }
}

fn difference(a: [u8; 3], b: [u8; 3]) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0)
}

/// The color around the edge of the picture, if it is the same almost
/// everywhere.
fn plain_background(pixels: &[[u8; 3]], width: usize, height: usize) -> Option<[u8; 3]> {
    let edge: Vec<[u8; 3]> = pixels
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            let (x, y) = (index % width, index / width);
            x == 0 || y == 0 || x == width - 1 || y == height - 1
        })
        .map(|(_, &pixel)| pixel)
        .collect();
    let middle = std::array::from_fn(|channel| {
        let mut values: Vec<u8> = edge.iter().map(|pixel| pixel[channel]).collect();
        values.sort_unstable();
        values[values.len() / 2]
    });
    let same = edge
        .iter()
        .filter(|&&pixel| difference(pixel, middle) <= SAME_COLOR)
        .count();
    (same * 100 >= edge.len() * 94).then_some(middle)
}

/// Splits a picture with a plain background into subject and background.
/// Returns nothing when there is no subject at all.
fn separate(
    pixels: &[[u8; 3]],
    width: usize,
    height: usize,
    background: [u8; 3],
) -> Option<(Vec<u8>, Kind)> {
    let mask: Vec<u8> = pixels
        .iter()
        .map(|&pixel| {
            let distance = f32::from(difference(pixel, background));
            (smooth(distance, SAME_COLOR.into(), OTHER_COLOR.into()) * 255.0) as u8
        })
        .collect();
    let inside = mask.iter().filter(|&&value| value > 127).count();
    if inside * 2000 < pixels.len() {
        return None;
    }

    let kind = kind_of(pixels, &mask);
    if kind == Kind::Graphic {
        // The holes in letters are background too.
        return Some((mask, kind));
    }

    // In a drawing, a white shirt on a white background is not a hole. Only
    // what can be reached from the edge is background.
    let mut outside = vec![false; pixels.len()];
    let mut waiting: Vec<usize> = (0..pixels.len())
        .filter(|index| {
            let (x, y) = (index % width, index / width);
            x == 0 || y == 0 || x == width - 1 || y == height - 1
        })
        .collect();
    while let Some(index) = waiting.pop() {
        if outside[index] || mask[index] == 255 {
            continue;
        }
        outside[index] = true;
        // Soft outline pixels belong to the edge, but do not let it spread.
        if mask[index] > 127 {
            continue;
        }
        let (x, y) = (index % width, index / width);
        if x > 0 {
            waiting.push(index - 1);
        }
        if x + 1 < width {
            waiting.push(index + 1);
        }
        if y > 0 {
            waiting.push(index - width);
        }
        if y + 1 < height {
            waiting.push(index + width);
        }
    }
    let filled = mask
        .iter()
        .zip(&outside)
        .map(|(&value, &outside)| if outside { value } else { 255 })
        .collect();
    Some((filled, kind))
}

/// Counts how many colors make up nine tenths of the subject.
fn kind_of(pixels: &[[u8; 3]], mask: &[u8]) -> Kind {
    let mut counts = [0usize; 512];
    for (&[r, g, b], _) in pixels.iter().zip(mask).filter(|&(_, &value)| value > 200) {
        counts[usize::from(r >> 5) << 6 | usize::from(g >> 5) << 3 | usize::from(b >> 5)] += 1;
    }
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let total: usize = counts.iter().sum();
    let main: usize = counts[..GRAPHIC_COLORS].iter().sum();
    if total > 0 && main * 10 >= total * 9 {
        Kind::Graphic
    } else {
        Kind::Photo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a picture from a color for each place.
    fn draw(width: usize, height: usize, color: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
        let bytes: Vec<u8> = (0..width * height)
            .flat_map(|index| color(index % width, index / width))
            .collect();
        Picture::new(width, height, &bytes).unwrap()
    }

    fn is_subject(picture: &Picture, x: usize, y: usize) -> bool {
        picture.subject(false).unwrap()[y * picture.width + x] > 127
    }

    #[test]
    fn a_logo_is_separated_from_its_white_background() {
        // A black frame with a white hole.
        let picture = draw(60, 40, |x, y| {
            let outer = (10..50).contains(&x) && (10..30).contains(&y);
            let hole = (20..40).contains(&x) && (15..25).contains(&y);
            if outer && !hole {
                [0, 0, 0, 255]
            } else {
                [255; 4]
            }
        });

        assert_eq!(picture.kind, Kind::Graphic);
        assert!(!picture.needs_model());
        assert!(is_subject(&picture, 12, 12));
        assert!(!is_subject(&picture, 2, 2));
        assert!(!is_subject(&picture, 30, 20), "the hole is background");
        assert_eq!(
            picture.bounds(picture.subject(false).unwrap()),
            Area {
                left: 10.0,
                top: 10.0,
                right: 50.0,
                bottom: 30.0
            }
        );
    }

    #[test]
    fn white_parts_inside_a_colorful_drawing_stay() {
        let picture = draw(80, 80, |x, y| {
            let outer = (10..70).contains(&x) && (10..70).contains(&y);
            let shirt = (35..45).contains(&x) && (35..45).contains(&y);
            if outer && !shirt {
                [(x * 3) as u8, (y * 3) as u8, (x + y) as u8, 255]
            } else {
                [255; 4]
            }
        });

        assert_eq!(picture.kind, Kind::Photo);
        assert!(
            is_subject(&picture, 40, 40),
            "the shirt belongs to the subject"
        );
        assert!(!is_subject(&picture, 3, 3));
    }

    #[test]
    fn transparency_marks_the_subject() {
        let picture = draw(20, 20, |x, _| [200, 30, 30, if x < 10 { 0 } else { 255 }]);

        assert!(!is_subject(&picture, 2, 5));
        assert!(is_subject(&picture, 15, 5));
    }

    #[test]
    fn a_photo_waits_for_the_model() {
        let mut picture = draw(64, 64, |x, y| [(x * 4) as u8, (y * 4) as u8, 90, 255]);
        assert!(picture.needs_model());
        assert!(picture.subject(true).is_none());

        // An answer that covers nothing is not a subject, but it is an answer.
        picture.set_subject(vec![0; 64 * 64]);
        assert!(picture.subject(true).is_none());
        assert!(!picture.needs_model());
        picture.set_subject(Vec::new());
        assert!(picture.subject(true).is_none());

        picture.set_subject(
            (0..64 * 64)
                .map(|i| if i % 64 < 20 { 255 } else { 0 })
                .collect(),
        );
        assert!(picture.subject(true).is_some());
        assert!(
            picture.subject(false).is_none(),
            "the user kept the background"
        );
    }

    #[test]
    fn the_wrong_number_of_bytes_is_refused() {
        assert!(Picture::new(2, 2, &[0; 15]).is_none());
        assert!(Picture::new(0, 2, &[]).is_none());
    }
}
