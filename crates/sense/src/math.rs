//! Small geometry types and a fixed random generator.
//!
//! Sines and cosines come from `libm`, because the system's versions differ
//! between native code and WebAssembly. Square roots are exact in both.

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

pub const fn vec2(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn dot(self, o: Vec2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn from_angle(a: f64) -> Vec2 {
        vec2(libm::cos(a), libm::sin(a))
    }
    pub fn angle(self) -> f64 {
        libm::atan2(self.y, self.x)
    }
    /// The same direction with length 1, or zero for a zero vector.
    pub fn unit(self) -> Vec2 {
        let l = self.length();
        if l > 1e-9 {
            self * (1.0 / l)
        } else {
            Vec2::default()
        }
    }
    pub fn at_most(self, max: f64) -> Vec2 {
        let l = self.length();
        if l > max {
            self * (max / l)
        } else {
            self
        }
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        vec2(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        vec2(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f64) -> Vec2 {
        vec2(self.x * k, self.y * k)
    }
}

/// The angle folded into -π..π.
pub fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    a - t * ((a + t / 2.0) / t).floor()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { min: vec2(x, y), max: vec2(x + w, y + h) }
    }
    pub fn nearest(&self, p: Vec2) -> Vec2 {
        vec2(p.x.clamp(self.min.x, self.max.x), p.y.clamp(self.min.y, self.max.y))
    }
    pub fn distance(&self, p: Vec2) -> f64 {
        (p - self.nearest(p)).length()
    }
    /// How far along a ray it first enters the box.
    pub fn hit(&self, from: Vec2, dir: Vec2) -> Option<f64> {
        let (mut near, mut far) = (0.0f64, f64::MAX);
        let axes =
            [(from.x, dir.x, self.min.x, self.max.x), (from.y, dir.y, self.min.y, self.max.y)];
        for (o, d, low, high) in axes {
            if d.abs() < 1e-12 {
                if o < low || o > high {
                    return None;
                }
                continue;
            }
            let (a, b) = ((low - o) / d, (high - o) / d);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far).then_some(near)
    }
    pub fn contains(&self, p: Vec2) -> bool {
        self.nearest(p) == p
    }
}

/// PCG32: small, fast and identical everywhere.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// `stream` keeps independent uses of one seed apart.
    pub fn new(seed: u64, stream: u64) -> Rng {
        let mut r = Rng(seed ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        r.bits();
        r.bits();
        r
    }
    pub fn bits(&mut self) -> u32 {
        let s = self.0;
        self.0 = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((((s >> 18) ^ s) >> 27) as u32).rotate_right((s >> 59) as u32)
    }
    /// 0.0 up to but not including 1.0.
    pub fn unit(&mut self) -> f64 {
        self.bits() as f64 / 4_294_967_296.0
    }
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    /// A normal value with mean 0 and deviation 1.
    pub fn normal(&mut self) -> f64 {
        let u = 1.0 - self.unit();
        (-2.0 * libm::log(u)).sqrt() * libm::cos(std::f64::consts::TAU * self.unit())
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// Cosine and sine that give the same bits in native code and WebAssembly.
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_fold_into_half_turns() {
        for (a, want) in
            [(0.0, 0.0), (4.0, 4.0 - std::f64::consts::TAU), (-4.0, std::f64::consts::TAU - 4.0)]
        {
            assert!((wrap(a) - want).abs() < 1e-12, "{a}");
        }
    }

    #[test]
    fn random_values_are_spread_evenly() {
        let mut r = Rng::new(1, 2);
        let n = 100_000;
        let mean = (0..n).map(|_| r.unit()).sum::<f64>() / n as f64;
        let spread = (0..n).map(|_| r.normal()).map(|x| x * x).sum::<f64>() / n as f64;
        assert!((mean - 0.5).abs() < 0.01 && (spread - 1.0).abs() < 0.03, "{mean} {spread}");
        assert_ne!(Rng::new(1, 2).bits(), Rng::new(1, 3).bits());
    }
}
