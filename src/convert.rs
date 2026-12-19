//! Turns a picture into characters.
//!
//! Choosing a character by brightness alone breaks every outline. Here each
//! cell is split into twelve zones, and the character whose own twelve zones
//! look most like it wins. A slanted edge becomes a slash, a flat bright area
//! becomes something solid, and a dark one stays almost empty.

use crate::font::Sheet;
use crate::grid::Rgb;
use crate::picture::{Area, Kind, Picture, smooth};
use crate::scenes::CELL_ASPECT;
use std::sync::LazyLock;

/// Zones across and down one cell.
const ACROSS: usize = 3;
const DOWN: usize = 4;
const ZONES: usize = ACROSS * DOWN;
/// Characters that read well as shapes. Most letters only add noise.
const USABLE: &[u8] = b" .'`,:;-_~=+*^\"/\\|()[]{}<>!i1tfLTJYVvxcCoO0GU8X#%&$@";
/// The font size the characters are measured at.
const MEASURE_SIZE: f32 = 40.0;
/// Empty space around a cut out subject, as a part of the screen.
const MARGIN: f32 = 0.06;
/// How much of a new camera frame counts. The rest comes from the frames
/// before it, which hides the noise of the camera.
const NEW_FRAME: f32 = 0.6;
/// How fast the darkest and brightest places may change in a camera picture.
/// Otherwise the whole picture pumps when something bright passes.
const NEW_RANGE: f32 = 0.08;

type Zones = [f32; ZONES];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub glyph: u8,
    pub color: Rgb,
    /// How much ink it needs, from 0 to 1.
    pub light: f32,
    /// False where the background shows.
    pub covered: bool,
}

/// Measuring the characters takes a moment, so it happens only once.
pub static CONVERTER: LazyLock<Converter> = LazyLock::new(Converter::new);

/// The usable characters and how much ink each of their zones has.
pub struct Converter {
    shapes: Vec<(u8, Zones)>,
}

/// One zone of the picture.
#[derive(Clone, Copy, Default)]
struct Sample {
    color: [f32; 3],
    /// How much of it belongs to the subject.
    cover: f32,
    light: f32,
}

impl Converter {
    fn new() -> Self {
        let sheet = Sheet::new(MEASURE_SIZE);
        let mut shapes: Vec<(u8, Zones)> = USABLE
            .iter()
            .map(|&glyph| (glyph, measure(&sheet, glyph)))
            .collect();
        // Even "@" leaves gaps, so full ink means "as full as it gets".
        let fullest: Zones = std::array::from_fn(|zone| {
            shapes
                .iter()
                .map(|(_, zones)| zones[zone])
                .fold(0.01, f32::max)
        });
        for (_, zones) in &mut shapes {
            for (value, most) in zones.iter_mut().zip(fullest) {
                *value /= most;
            }
        }
        Self { shapes }
    }

    /// Converts the picture into `cols` by `rows` cells.
    pub fn convert(&self, picture: &Picture, cut_out: bool, cols: usize, rows: usize) -> Vec<Cell> {
        let subject = picture.subject(cut_out);
        let area = frame(picture, subject, aspect(cols, rows));
        let size = (picture.width, picture.height);
        let mut samples = sample(size, area, (cols, rows), |x, y| {
            let weight = subject.map_or(1.0, |mask| f32::from(mask[y * size.0 + x]) / 255.0);
            (picture.pixel(x, y), weight)
        });
        let ink = match picture.kind {
            Kind::Graphic => graphic_ink(&mut samples),
            Kind::Photo => {
                // The darkest part of a cut out subject still has to stand out.
                let least = if subject.is_some() { 0.16 } else { 0.0 };
                photo_ink(&samples, cols * ACROSS, light_range(&samples), least)
            }
        };
        self.cells(&samples, &ink, cols, &[])
    }

    /// Chooses a character and a color for every cell. `before` holds the
    /// cells of the previous camera frame, or nothing.
    fn cells(&self, samples: &[Sample], ink: &[f32], cols: usize, before: &[Cell]) -> Vec<Cell> {
        let width = cols * ACROSS;
        let count = samples.len() / ZONES;
        (0..count)
            .map(|index| {
                let (row, column) = (index / cols, index % cols);
                let place = |zone: usize| {
                    (row * DOWN + zone / ACROSS) * width + column * ACROSS + zone % ACROSS
                };
                let zones: Zones = std::array::from_fn(|zone| ink[place(zone)]);

                let (mut color, mut total, mut cover) = ([0.0; 3], 0.001, 0.0);
                for (zone, ink) in zones.iter().enumerate() {
                    let sample = samples[place(zone)];
                    let weight = sample.cover * (0.1 + ink);
                    total += weight;
                    cover += sample.cover;
                    for (sum, channel) in color.iter_mut().zip(sample.color) {
                        *sum += channel * weight;
                    }
                }
                Cell {
                    glyph: self.closest(zones, before.get(index).map(|cell| cell.glyph)),
                    color: vivid(color.map(|sum| sum / total)),
                    light: zones.iter().sum::<f32>() / ZONES as f32,
                    covered: cover / ZONES as f32 > 0.3,
                }
            })
            .collect()
    }

    /// The character that fits best. One that was there before stays until
    /// another is clearly better, so a camera picture does not flicker.
    fn closest(&self, mut zones: Zones, before: Option<u8>) -> u8 {
        // Make the difference inside the cell clearer, so that edges win from
        // an average gray.
        let most = zones.iter().copied().fold(0.0, f32::max);
        if most < 0.03 {
            return b' ';
        }
        for value in &mut zones {
            let part = *value / most;
            // The same as a power of 1.5, and much faster.
            *value = part * part.sqrt() * most;
        }
        let (mut best, mut kept) = ((b' ', f32::MAX), None);
        for (glyph, shape) in &self.shapes {
            let distance = distance(shape, &zones);
            if distance < best.1 {
                best = (*glyph, distance);
            }
            if Some(*glyph) == before {
                kept = Some((*glyph, distance));
            }
        }
        match kept {
            Some((glyph, distance)) if distance < best.1 * 1.25 + 0.03 => glyph,
            _ => best.0,
        }
    }
}

/// How different two sets of zones are. Four sums side by side let the
/// processor handle four zones at once. This runs millions of times a second.
fn distance(a: &Zones, b: &Zones) -> f32 {
    let mut sums = [0.0f32; 4];
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    for (a, b) in a.iter().zip(b) {
        for lane in 0..4 {
            let difference = a[lane] - b[lane];
            sums[lane] += difference * difference;
        }
    }
    sums.iter().sum()
}

/// Converts the frames of a camera, one after the other.
#[derive(Default)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
pub struct Live {
    ink: Vec<f32>,
    range: Option<(f32, f32)>,
    cells: Vec<Cell>,
}

impl Live {
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// `pixels` holds red, green, blue and alpha. The picture fills the grid,
    /// and what does not fit is cut off on two sides.
    pub fn convert(
        &mut self,
        (width, height): (usize, usize),
        pixels: &[u8],
        (cols, rows): (usize, usize),
    ) {
        let (pixels, _) = pixels.as_chunks::<4>();
        let aspect = aspect(cols, rows);
        let wide = (width as f32).min(height as f32 * aspect);
        let area = around(width as f32 / 2.0, height as f32 / 2.0, wide, wide / aspect);
        let samples = sample((width, height), area, (cols, rows), |x, y| {
            let [r, g, b, _] = pixels[y * width + x];
            ([r, g, b], 1.0)
        });

        let now = light_range(&samples);
        let old = self.range.unwrap_or(now);
        let range = (mix(old.0, now.0, NEW_RANGE), mix(old.1, now.1, NEW_RANGE));
        self.range = Some(range);

        let mut ink = photo_ink(&samples, cols * ACROSS, range, 0.0);
        if self.ink.len() == ink.len() {
            for (new, old) in ink.iter_mut().zip(&self.ink) {
                *new = mix(*old, *new, NEW_FRAME);
            }
        } else {
            self.cells.clear();
        }
        self.cells = CONVERTER.cells(&samples, &ink, cols, &self.cells);
        self.ink = ink;
    }
}

fn mix(old: f32, new: f32, part: f32) -> f32 {
    old + (new - old) * part
}

/// How many times wider than tall the grid looks.
fn aspect(cols: usize, rows: usize) -> f32 {
    cols as f32 / (rows as f32 * CELL_ASPECT)
}

/// The average ink in each zone of one character. Zones overlap a little, so
/// a stroke on a border counts for both sides.
fn measure(sheet: &Sheet, glyph: u8) -> Zones {
    let (width, height) = (sheet.cell.0 as f32, sheet.cell.1 as f32);
    std::array::from_fn(|zone| {
        let range = |index: usize, count: usize, size: f32| {
            let step = size / count as f32;
            let middle = (index as f32 + 0.5) * step;
            let low = (middle - step * 0.75).max(0.0) as usize;
            let high = (middle + step * 0.75).min(size) as usize;
            low..high.max(low + 1)
        };
        let (columns, lines) = (
            range(zone % ACROSS, ACROSS, width),
            range(zone / ACROSS, DOWN, height),
        );
        let count = (columns.len() * lines.len()) as f32;
        let sum: f32 = lines
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .map(|(x, y)| f32::from(sheet.ink(glyph, x, y)))
            .sum();
        sum / count / 255.0
    })
}

/// Which part of the picture fills the screen. It may be larger than the
/// picture, and then the rest stays empty.
fn frame(picture: &Picture, subject: Option<&[u8]>, aspect: f32) -> Area {
    let (width, height) = (picture.width as f32, picture.height as f32);
    let Some(mask) = subject else {
        // Fill the screen, unless that would cut away too much.
        let cover = width.min(height * aspect);
        let kept = (cover / width).min(cover / aspect / height);
        let wide = if kept >= 0.6 {
            cover
        } else {
            width.max(height * aspect)
        };
        return around(width / 2.0, height / 2.0, wide, wide / aspect);
    };

    let area = picture.bounds(mask);
    let room = 1.0 - MARGIN * 2.0;
    let wide = ((area.right - area.left) / room).max((area.bottom - area.top) / room * aspect);
    let tall = wide / aspect;
    let mut framed = around(
        (area.left + area.right) / 2.0,
        (area.top + area.bottom) / 2.0,
        wide,
        tall,
    );
    // Somebody cut off by the lower edge of a photo must not float.
    if !picture.is_exact() && area.bottom > height * 0.97 {
        framed.bottom = area.bottom;
        framed.top = area.bottom - tall;
    }
    framed
}

fn around(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        left: x - width / 2.0,
        top: y - height / 2.0,
        right: x + width / 2.0,
        bottom: y + height / 2.0,
    }
}

/// Averages the part of a picture behind every zone. `pixel` gives a color and
/// how much it counts.
fn sample(
    size: (usize, usize),
    area: Area,
    (cols, rows): (usize, usize),
    pixel: impl Fn(usize, usize) -> ([u8; 3], f32),
) -> Vec<Sample> {
    let (width, height) = (cols * ACROSS, rows * DOWN);
    let step_x = (area.right - area.left) / width as f32;
    let step_y = (area.bottom - area.top) / height as f32;
    // The pixels behind one zone. Empty when the zone is outside the picture.
    let range = |start: f32, step: f32, index: usize, limit: usize| {
        let low = start + step * index as f32;
        let middle = low + step / 2.0;
        if middle < 0.0 || middle >= limit as f32 {
            return 0..0;
        }
        let first = (low.max(0.0) as usize).min(middle as usize);
        let last = ((low + step).ceil() as usize).clamp(middle as usize + 1, limit);
        first..last
    };

    let all_columns: Vec<_> = (0..width)
        .map(|x| range(area.left, step_x, x, size.0))
        .collect();
    let mut samples = Vec::with_capacity(width * height);
    for y in 0..height {
        let lines = range(area.top, step_y, y, size.1);
        for columns in &all_columns {
            let count = (lines.len() * columns.len()) as f32;
            if count == 0.0 {
                samples.push(Sample::default());
                continue;
            }
            let (mut sum, mut cover) = ([0.0; 3], 0.0);
            for line in lines.clone() {
                for column in columns.clone() {
                    let (color, weight) = pixel(column, line);
                    cover += weight;
                    for (sum, channel) in sum.iter_mut().zip(color) {
                        *sum += f32::from(channel) * weight;
                    }
                }
            }
            let color = sum.map(|channel| channel / f32::max(cover, 0.001));
            samples.push(Sample {
                color,
                cover: cover / count,
                light: light_of(color),
            });
        }
    }
    samples
}

/// How bright a color looks, from 0 to 1.
fn light_of([r, g, b]: [f32; 3]) -> f32 {
    (r * 0.299 + g * 0.587 + b * 0.114) / 255.0
}

/// A graphic is drawn solid. Dark colors are flipped to bright ones, because
/// a black logo would disappear on a dark wallpaper.
fn graphic_ink(samples: &mut [Sample]) -> Vec<f32> {
    for sample in samples.iter_mut().filter(|sample| sample.light < 0.45) {
        let [r, g, b] = sample.color;
        let shift = 255.0 - r.max(g).max(b) - r.min(g).min(b);
        sample.color = sample
            .color
            .map(|channel| (channel + shift).clamp(0.0, 255.0));
        sample.light = light_of(sample.color);
    }
    samples
        .iter()
        .map(|sample| sample.cover * (0.7 + sample.light * 0.3))
        .collect()
}

/// The darkest and the brightest light, without the extreme 1 percent at each
/// end. Counting in steps is much faster than sorting.
fn light_range(samples: &[Sample]) -> (f32, f32) {
    const STEPS: usize = 512;
    let mut counts = [0usize; STEPS];
    for sample in samples.iter().filter(|sample| sample.cover > 0.5) {
        counts[((sample.light * STEPS as f32) as usize).min(STEPS - 1)] += 1;
    }
    let skip = counts.iter().sum::<usize>() / 100;
    let passes = |seen: &mut usize, count: usize| {
        *seen += count;
        *seen > skip
    };
    let (mut dark, mut bright) = (0, 0);
    let low = counts.iter().position(|&count| passes(&mut dark, count));
    let high = counts.iter().rposition(|&count| passes(&mut bright, count));
    match (low, high) {
        // A picture of one flat color has no range to stretch.
        (Some(low), Some(high)) if high > low + STEPS / 25 => {
            (low as f32 / STEPS as f32, high as f32 / STEPS as f32)
        }
        _ => (0.0, 1.0),
    }
}

/// A photo keeps its light and shadow. The range is stretched, and every part
/// is compared with its surroundings to bring out detail. `least` is the ink of
/// the darkest place.
fn photo_ink(samples: &[Sample], width: usize, (low, high): (f32, f32), least: f32) -> Vec<f32> {
    let height = samples.len() / width;
    let covers: Vec<f32> = samples.iter().map(|sample| sample.cover).collect();
    let values: Vec<f32> = samples
        .iter()
        .map(|sample| ((sample.light - low) / (high - low)).clamp(0.0, 1.0) * sample.cover)
        .collect();
    let radius = (width / 40).max(3);
    let around = blur(&values, width, height, radius);
    // Without a cut out there is nothing to even out.
    let is_whole = covers.iter().all(|&cover| cover == 1.0);
    let weight = if is_whole {
        Vec::new()
    } else {
        blur(&covers, width, height, radius)
    };

    (0..samples.len())
        .map(|index| {
            let cover = covers[index];
            if cover < 0.02 {
                return 0.0;
            }
            let value = values[index] / cover;
            let detail =
                value - around[index] / weight.get(index).map_or(1.0, |weight| weight.max(0.001));
            let light = (value + detail * 0.8).clamp(0.0, 1.0);
            cover * (least + light * (1.0 - least))
        })
        .collect()
}

/// Averages every value with its neighbors, first along rows, then columns.
/// A running sum makes the radius free. Both steps walk through memory in
/// order, which is several times faster than going down one column at a time.
fn blur(values: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut rows = Vec::with_capacity(values.len());
    for row in values.chunks_exact(width) {
        let mut count = radius.min(width);
        let mut sum: f32 = row[..count].iter().sum();
        for index in 0..width {
            if index + radius < width {
                sum += row[index + radius];
                count += 1;
            }
            if index > radius {
                sum -= row[index - radius - 1];
                count -= 1;
            }
            rows.push(sum / count as f32);
        }
    }

    let line = |index: usize| &rows[index * width..(index + 1) * width];
    let mut sums = vec![0.0; width];
    let mut count = radius.min(height);
    for index in 0..count {
        for (sum, value) in sums.iter_mut().zip(line(index)) {
            *sum += value;
        }
    }
    let mut result = Vec::with_capacity(values.len());
    for index in 0..height {
        if index + radius < height {
            for (sum, value) in sums.iter_mut().zip(line(index + radius)) {
                *sum += value;
            }
            count += 1;
        }
        if index > radius {
            for (sum, value) in sums.iter_mut().zip(line(index - radius - 1)) {
                *sum -= value;
            }
            count -= 1;
        }
        let part = 1.0 / count as f32;
        result.extend(sums.iter().map(|sum| sum * part));
    }
    result
}

/// The character already shows how bright a place is. Its color is made
/// brighter and stronger, so that dark places keep their color.
fn vivid(color: [f32; 3]) -> Rgb {
    let gray = light_of(color) * 255.0;
    let strong = color.map(|channel| (gray + (channel - gray) * 1.25).max(0.0));
    let most = strong.iter().copied().fold(1.0, f32::max);
    // Almost black has no color worth saving, only noise.
    let lift = 1.0 + ((240.0 / most).powf(0.7) - 1.0) * smooth(most, 0.0, 40.0);
    strong.map(|channel| (channel * lift).clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(width: usize, height: usize, black: impl Fn(f32, f32) -> bool) -> Picture {
        let bytes: Vec<u8> = (0..width * height)
            .flat_map(|index| {
                let dark = black((index % width) as f32, (index / width) as f32);
                if dark { [0, 0, 0, 255] } else { [255; 4] }
            })
            .collect();
        Picture::new(width, height, &bytes).unwrap()
    }

    #[test]
    fn a_black_ring_on_white_is_drawn_bright_on_nothing() {
        let picture = draw(400, 200, |x, y| {
            let distance = ((x - 200.0).powi(2) + (y - 100.0).powi(2)).sqrt();
            (30.0..45.0).contains(&distance)
        });
        let (cols, rows) = (120, 40);
        let cells = CONVERTER.convert(&picture, true, cols, rows);
        let at = |x: usize, y: usize| cells[y * cols + x];

        assert_eq!(at(0, 0).glyph, b' ', "the white background is empty");
        assert_eq!(at(60, 20).glyph, b' ', "so is the hole");
        let inked: Vec<&Cell> = cells.iter().filter(|cell| cell.glyph != b' ').collect();
        assert!(
            inked.len() > 200,
            "the ring fills the screen: {}",
            inked.len()
        );
        assert!(
            inked.iter().all(|cell| cell.color[0] > 180),
            "and it is bright"
        );
    }

    #[test]
    fn lines_become_characters_that_point_the_same_way() {
        let zones = |filled: [u8; ZONES]| CONVERTER.closest(filled.map(f32::from), None);

        let upright = zones([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0]);
        let slash = zones([0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0]);
        let backslash = zones([1, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1]);

        assert!(b"|!1iTfl".contains(&upright), "{}", char::from(upright));
        assert_eq!(slash, b'/');
        assert_eq!(backslash, b'\\');
        assert_eq!(zones([0; ZONES]), b' ');
        assert!(b"@#8&%$0GX".contains(&zones([1; ZONES])));
    }

    #[test]
    fn noise_does_not_change_the_characters_of_a_camera_picture() {
        // A soft gradient, with a little different noise in every frame.
        let (width, height, grid) = (160, 120, (40, 15));
        let mut rng = crate::rng::Rng::new(5);
        let mut frame = || -> Vec<u8> {
            (0..width * height)
                .flat_map(|index| {
                    let light = 40.0 + (index % width) as f32 + rng.range(-6.0, 6.0);
                    [light as u8, light as u8, light as u8, 255]
                })
                .collect()
        };
        let mut live = Live::default();
        for _ in 0..10 {
            live.convert((width, height), &frame(), grid);
        }
        let before: Vec<u8> = live.cells().iter().map(|cell| cell.glyph).collect();
        live.convert((width, height), &frame(), grid);

        let changed = live
            .cells()
            .iter()
            .zip(&before)
            .filter(|(cell, old)| cell.glyph != **old);
        let changed = changed.count();
        assert!(changed * 50 < before.len(), "{changed} of {}", before.len());
    }

    #[test]
    fn a_camera_picture_works_at_any_size() {
        let mut live = Live::default();
        for grid in [(1, 1), (90, 2), (3, 70), (120, 40)] {
            live.convert((64, 48), &[120; 64 * 48 * 4], grid);
            assert_eq!(live.cells().len(), grid.0 * grid.1);
        }
    }

    #[test]
    fn any_size_works() {
        let picture = draw(50, 300, |x, y| x > 20.0 && y > 40.0 && x + y < 200.0);
        for (cols, rows) in [(1, 1), (300, 2), (3, 90), (200, 60)] {
            let cells = CONVERTER.convert(&picture, true, cols, rows);
            assert_eq!(cells.len(), cols * rows);
        }
    }

    #[test]
    fn blur_averages_the_neighbors_in_both_directions() {
        // One bright value in the middle of 7 by 5 spreads over 3 by 3.
        let mut values = [0.0; 35];
        values[2 * 7 + 3] = 9.0;
        let blurred = blur(&values, 7, 5, 1);

        for (index, value) in blurred.iter().enumerate() {
            let near = (index % 7).abs_diff(3) <= 1 && (index / 7).abs_diff(2) <= 1;
            let wanted = if near { 1.0 } else { 0.0 };
            assert!((value - wanted).abs() < 0.001, "{value} at {index}");
        }
    }

    #[test]
    fn blur_keeps_an_even_area_even() {
        let blurred = blur(&[0.5; 60], 10, 6, 3);
        assert!(blurred.iter().all(|value| (value - 0.5).abs() < 0.001));
    }
}
