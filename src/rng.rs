//! A tiny random number generator (xorshift) and a hash for fixed patterns.

pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        // Xorshift never leaves zero, so zero is not a usable seed.
        Self(seed.max(1))
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// A number from 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + self.unit() * (high - low)
    }

    pub fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }

    /// A random visible ASCII character.
    pub fn glyph(&mut self) -> u8 {
        b'!' + (self.next() % 94) as u8
    }
}

/// The same inputs always give the same number between 0 and 1. Used for
/// details that must stay in place, such as which windows are lit.
pub fn hash(a: u32, b: u32, c: u32) -> f32 {
    let mut value = a
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(b.wrapping_mul(0x85EB_CA77))
        .wrapping_add(c.wrapping_mul(0xC2B2_AE3D));
    value = (value ^ (value >> 15)).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ (value >> 12)).wrapping_mul(0x297A_2D39);
    value ^= value >> 15;
    (value >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_range() {
        let mut rng = Rng::new(7);
        for step in 0..10_000 {
            let value = rng.unit();
            assert!((0.0..1.0).contains(&value));
            assert!(rng.glyph().is_ascii_graphic());
            assert!((0.0..1.0).contains(&hash(step, 3, 9)));
        }
    }
}
