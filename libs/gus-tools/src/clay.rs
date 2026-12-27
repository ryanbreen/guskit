//! What the pictures of the tools are made with: places and ways in space, the light, and a picture that takes colors
//! with how much of a pixel they cover. It needs no Breenix, so a host can look at the pictures too.
//!
//! In a picture x goes to the right and y down, as on the screen, and z comes out of it. The light is that of the slime:
//! from the upper left.
use core::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1, self.2 + o.2) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1, self.2 - o.2) } }
impl Mul<f32> for V { type Output = V; fn mul(self, k: f32) -> V { V(self.0 * k, self.1 * k, self.2 * k) } }
impl Neg for V { type Output = V; fn neg(self) -> V { V(-self.0, -self.1, -self.2) } }
impl V {
    pub fn dot(self, o: V) -> f32 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    pub fn cross(self, o: V) -> V { V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0) }
    pub fn long(self) -> f32 { self.dot(self).sqrt() }
    pub fn unit(self) -> V { self * (1.0 / self.long().max(1e-6)) }
    /// Turned about an axis of length 1.
    pub fn turned(self, axis: V, by: f32) -> V { let (s, c) = by.sin_cos(); self * c + axis.cross(self) * s + axis * (axis.dot(self) * (1.0 - c)) }
}
pub fn mix(a: f32, b: f32, part: f32) -> f32 { a + (b - a) * part }
/// From 0 at `from` to 1 at `to`, softly at both ends.
pub fn ease(from: f32, to: f32, x: f32) -> f32 { let t = ((x - from) / (to - from)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Where the light comes from, and halfway between that and the eye.
pub const LIGHT: V = V(-0.46, -0.56, 0.69);
/// A color as light adds up, and not as the screen counts it.
pub fn linear(c: [u8; 3]) -> V { let of = |v: u8| pow(f32::from(v) / 255.0, 2.2); V(of(c[0]), of(c[1]), of(c[2])) }
fn screen(v: f32) -> f32 { pow(v, 1.0 / 2.2) }
pub fn tint(a: V, b: V) -> V { V(a.0 * b.0, a.1 * b.1, a.2 * b.2) }
pub fn blend(a: V, b: V, part: f32) -> V { a + (b - a) * part }

// A picture asks for some of these a million times, and an exact answer takes many times as long. These are off by less than a
// thousandth, which no eye sees.
pub fn floor(x: f32) -> f32 { let whole = x as i32 as f32; if whole > x { whole - 1.0 } else { whole } }
/// The binary logarithm, and 2 to the power of `x`, by the exponent's bits and a short polynomial for the rest.
fn log2(x: f32) -> f32 {
    let bits = x.to_bits();
    let m = f32::from_bits(bits & 0x007F_FFFF | 0x3F80_0000);
    // The series of the area tangent, of the part from 1 to 2 as it lies about the root of 2.
    let t = (m - core::f32::consts::SQRT_2) / (m + core::f32::consts::SQRT_2);
    let u = t * t;
    (bits >> 23) as f32 - 127.0 + 0.5 + t * (2.885_390_1 + u * (0.961_796_7 + u * 0.577_078))
}
fn exp2(x: f32) -> f32 {
    let x = x.clamp(-120.0, 120.0);
    let whole = floor(x);
    let f = x - whole;
    f32::from_bits(((whole as i32 + 127) as u32) << 23) * (1.0 + f * (0.693_147 + f * (0.240_227 + f * (0.055_504 + f * (0.009_618 + f * 0.001_5)))))
}
/// `x` to the power of `to`; 0 for what is not above 0.
pub fn pow(x: f32, to: f32) -> f32 { if x <= 0.0 { 0.0 } else { exp2(to * log2(x)) } }
/// The bell curve: 1 at 0, and nearly nothing from 3 on.
pub fn bell(x: f32) -> f32 { let x = x * x; if x > 12.0 { 0.0 } else { exp2(-core::f32::consts::LOG2_E * x) } }
pub fn sin(x: f32) -> f32 {
    let turn = x / core::f32::consts::TAU;
    let t = turn - floor(turn + 0.5);
    let y = 8.0 * t - 16.0 * t * t.abs();
    0.225 * (y * y.abs() - y) + y
}
pub fn cos(x: f32) -> f32 { sin(x + core::f32::consts::FRAC_PI_2) }
/// The angle of a place, as `atan2` gives it.
pub fn angle(y: f32, x: f32) -> f32 {
    let (a, b) = (x.abs(), y.abs());
    let t = a.min(b) / a.max(b).max(1e-9);
    let u = t * t;
    let to = t * (0.999_866 + u * (-0.330_299_5 + u * (0.180_141 + u * (-0.085_156 + u * 0.020_845))));
    let to = if b > a { core::f32::consts::FRAC_PI_2 - to } else { to };
    let to = if x < 0.0 { core::f32::consts::PI - to } else { to };
    if y < 0.0 { -to } else { to }
}

/// Noise that is the same at a place each time: from -1 to 1, soft from one whole number to the next.
pub fn noise(x: f32, y: f32) -> f32 { noise_round(x, y, i32::MAX) }
/// The same, which begins again after `round` whole numbers of x.
pub fn noise_round(x: f32, y: f32, round: i32) -> f32 {
    let at = |i: i32, j: i32| {
        let i = i.rem_euclid(round);
        let mut n = (i.wrapping_mul(0x1F35_7A2D) ^ j.wrapping_mul(0x5F2C_1E95)) as u32;
        n ^= n >> 15;
        n = n.wrapping_mul(0x9E37_79B1);
        n ^= n >> 13;
        (n & 0xFFFF) as f32 / 32767.5 - 1.0
    };
    let (i, j) = (floor(x), floor(y));
    let (u, v) = (ease(0.0, 1.0, x - i), ease(0.0, 1.0, y - j));
    let (i, j) = (i as i32, j as i32);
    mix(mix(at(i, j), at(i + 1, j), u), mix(at(i, j + 1), at(i + 1, j + 1), u), v)
}

/// A picture: colors times their coverage, in the screen's own measure, and the place of the point that the tool works
/// at in it.
#[derive(Clone)]
pub struct Picture { pub w: i32, pub h: i32, pub at: (i32, i32), pub pixels: Vec<u8> }
impl Picture {
    pub fn new(w: i32, h: i32, at: (i32, i32)) -> Self { Self { w, h, at, pixels: vec![0; (w * h * 4) as usize] } }
    /// Lay a color over a pixel, as light adds up, with how much of it that covers.
    pub fn lay(&mut self, x: i32, y: i32, color: V, cover: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || cover <= 0.0 { return; }
        let i = ((y * self.w + x) * 4) as usize;
        let cover = cover.min(1.0);
        for (k, v) in [color.2, color.1, color.0, 1.0].into_iter().enumerate() {
            let over = if k == 3 { 255.0 } else { screen(v).min(1.0) * 255.0 } * cover;
            self.pixels[i + k] = (over + f32::from(self.pixels[i + k]) * (1.0 - cover) + 0.5).min(255.0) as u8;
        }
        let a = self.pixels[i + 3];
        for k in 0..3 { self.pixels[i + k] = self.pixels[i + k].min(a); }
    }
    /// The part of it that shows something.
    pub fn trimmed(self) -> Self {
        let shows = |x: i32, y: i32| self.pixels[((y * self.w + x) * 4 + 3) as usize] > 1;
        let (mut left, mut top, mut right, mut bottom) = (self.w, self.h, 0, 0);
        for (x, y) in (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).filter(|(x, y)| shows(*x, *y)) {
            (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1));
        }
        if left >= right { return Self::new(1, 1, (0, 0)); }
        let row = |y: i32| ((y * self.w + left) * 4) as usize..((y * self.w + right) * 4) as usize;
        Self { w: right - left, h: bottom - top, at: (self.at.0 - left, self.at.1 - top), pixels: (top..bottom).flat_map(|y| self.pixels[row(y)].iter().copied()).collect() }
    }
    /// Put the soft shade of what it shows under it, as on paper a little below. `part` is how much of the shade a place
    /// beside the point of work has.
    pub fn shadow(&mut self, scale: f32, part: impl Fn(f32, f32) -> f32) {
        let (w, h) = (self.w as usize, self.h as usize);
        let (dx, dy) = ((SHADE.0 * scale) as usize, (SHADE.1 * scale) as usize);
        let mut shade = vec![0u8; w * h];
        for y in dy..h { for x in dx..w { shade[y * w + x] = self.pixels[((y - dy) * w + x - dx) * 4 + 3]; } }
        // Two passes of a mean each way are soft enough.
        let half = (SHADE.2 * scale * 0.5).max(1.0) as usize;
        for _ in 0..2 { mean(&mut shade, w, h, 1, w, half); mean(&mut shade, h, w, w, 1, half); }
        for y in 0..h { for x in 0..w {
            let i = y * w + x;
            let a = f32::from(self.pixels[i * 4 + 3]);
            let dark = f32::from(shade[i]) * SHADE.3 * part(x as f32 - self.at.0 as f32, y as f32 - self.at.1 as f32);
            self.pixels[i * 4 + 3] = (a + dark * (1.0 - a / 255.0) + 0.5) as u8;
        } }
    }
}
/// The shade on the paper: how far to the right and down it falls and how soft it is, in millimeters, and how dark.
pub const SHADE: (f32, f32, f32, f32) = (5.0, 8.0, 7.0, 0.27);
/// The mean of each value and `half` to both sides of it, along lines of `long` values that lie `step` apart.
fn mean(of: &mut [u8], long: usize, lines: usize, step: usize, next: usize, half: usize) {
    let mut line = vec![0u8; long];
    for n in 0..lines {
        for (i, v) in line.iter_mut().enumerate() { *v = of[n * next + i * step]; }
        let mut sum: usize = line[..half.min(long)].iter().map(|v| usize::from(*v)).sum();
        for i in 0..long {
            if i + half < long { sum += usize::from(line[i + half]); }
            if i > half { sum -= usize::from(line[i - half - 1]); }
            of[n * next + i * step] = (sum / (2 * half + 1)) as u8;
        }
    }
}
