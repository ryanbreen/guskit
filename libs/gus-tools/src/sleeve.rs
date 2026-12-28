//! The sleeve of a hand's arm, in the color of its person, and the small round hole over the paper that the arm comes
//! from: a ribbed cuff, cloth with folds that gets a little wider toward the elbow, and then the dark. The hole lies
//! across the arm. Its far rim is behind the arm and its near rim before it, and the light that bends round it has the
//! color of the sleeve.
use super::clay::{angle, blend, cos, ease, linear, mix, noise, sin, tint, Picture, LIGHT, SHADE, V};
use super::hand::CUFF;
use super::Side;

/// Half of its width behind the cuff and at the hole, the length of its cuff, and how far the middle of the hole is from
/// the wrist, in millimeters. A hand is about 180 long.
const WIDE: [f32; 2] = [41.0, 47.0];
const RIBS: f32 = 26.0;
const LONG: f32 = 226.0;
/// How far the hole can be from there, for an arm that reaches: its picture is so much longer.
const MORE: f32 = 16.0;
/// Half of the hole's length across the arm, and along it.
const HOLE: [f32; 2] = [59.0, 31.0];
/// What is round the hole in its pictures: the light, and the shade on the paper, which lies far below.
const ROUND: f32 = 9.0;
const BELOW: (f32, f32, f32) = (11.0, 17.0, 9.0);

/// Where the hole is on the screen: a way across the paper, in pixels, and the way back there.
#[derive(Clone, Copy)]
pub struct Hole { way: (f32, f32), scale: f32 }
impl Hole {
    /// For a screen with `s` pixels to a unit.
    pub fn new(side: Side, s: i32) -> Self {
        let (x, y) = side.step(s);
        let long = (x as f32).hypot(y as f32);
        Self { way: (x as f32 / long, y as f32 / long), scale: super::own(s) }
    }
    /// How far its middle is from the wrist, `reach` farther than at rest, which is from 0 for one at the cuff to 1, and a
    /// little more for an arm that reaches.
    pub fn from_wrist(&self, reach: f32) -> (i32, i32) {
        let long = mix(CUFF + RIBS + 4.0, LONG, reach.min((LONG + MORE - CUFF - RIBS - 4.0) / (LONG - CUFF - RIBS - 4.0))) * self.scale;
        ((self.way.0 * long).round() as i32, (self.way.1 * long).round() as i32)
    }
    /// How far down from its middle the arm shows in the column that is `x` to the right of it: what is beyond is in the
    /// hole. `wide` is how far the hole is open. A `hand` is wider than that, and what of it is beside the hole goes in like
    /// through a funnel.
    pub fn edge(&self, x: f32, wide: f32, hand: bool) -> f32 {
        let ((a, b), (m, n)) = (self.way, (HOLE[1] * self.scale * wide, HOLE[0] * self.scale * wide));
        let line = -x * a / b;
        let steep = (0.9 * b / a).min(1.6);
        let funnel = if hand { ((steep * n - x * (a - steep * b)) / (b + steep * a)).min((steep * n - x * (a + steep * b)) / (b - steep * a)) } else { f32::MAX };
        let (m, n) = (1.0 / (m * m).max(1.0), 1.0 / (n * n).max(1.0));
        let (k, l, c) = (b * b * m + a * a * n, 2.0 * x * a * b * (m - n), x * x * (a * a * m + b * b * n) - 1.0);
        let root = l * l - 4.0 * k * c;
        (if root <= 0.0 { line } else { line.max((root.sqrt() - l) / (2.0 * k)) }).min(funnel)
    }
    /// How far an arm and its hand go to be in it, in pixels.
    pub fn depth(&self) -> f32 { (LONG + 180.0) * self.scale }
    /// So many pixels of the way.
    pub fn along(&self, pixels: f32) -> (i32, i32) { ((self.way.0 * pixels).round() as i32, (self.way.1 * pixels).round() as i32) }
    /// How much of a movement goes away from the hole, in parts of its distance.
    pub fn reaches(&self, (x, y): (f32, f32)) -> f32 { -(x * self.way.0 + y * self.way.1) / ((LONG - CUFF) * self.scale) }
}

/// How far the hole is open in its pictures: the first is only for a hole without an arm, and the last is how it stays.
pub const OPENS: [f32; 3] = [0.42, 0.78, 1.0];
/// The hole in two pictures side by side: what is behind the arm, and what is before it. The point `at` of each is its middle.
pub fn hole(color: [u8; 3], side: Side, s: i32, open: f32) -> Picture {
    let Hole { way, scale } = Hole::new(side, s);
    let (across, along) = (HOLE[0] * open, HOLE[1] * open);
    // The sides of an oval that lies aslant.
    let half = |a: f32, b: f32| ((across * a).hypot(along * b) + ROUND) * scale;
    let (x, y) = (half(way.1, way.0).ceil() as i32, half(way.0, way.1).ceil() as i32);
    let fall = ((BELOW.0 * scale) as i32, (BELOW.1 * scale) as i32);
    let (w, h) = (2 * x + fall.0, 2 * y + fall.1);
    let mut picture = Picture::new(2 * w, h, (x, y));
    let color = linear(color);
    let light = blend(color, V(1.0, 1.0, 1.0), 0.72);
    for (py, px) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
        let (dx, dy) = ((px - x) as f32 / scale, (py - y) as f32 / scale);
        let of = |dx: f32, dy: f32| {
            let (a, b) = (dx * way.0 + dy * way.1, dy * way.0 - dx * way.1);
            // About how far it is from the rim, in millimeters, and how far round.
            let round = (a / along).hypot(b / across);
            let steep = (a / (along * along)).hypot(b / (across * across)) / round.max(1e-4);
            ((round - 1.0) / steep.max(1.0 / across), a, b)
        };
        let (far, a, b) = of(dx, dy);
        let (below, ..) = of(dx - BELOW.0, dy - BELOW.1);
        picture.lay(px, py, V::default(), 0.30 * (1.0 - ease(-BELOW.2, BELOW.2, below)));
        if far > ROUND { continue; }
        // The light goes round once more close by, and is brightest where it comes toward the eye.
        let turn = angle(a / along, b / across);
        let bright = 0.72 + 0.28 * cos(turn + 2.4);
        let glow = 0.62 * (1.0 - ease(0.0, ROUND, far.abs())) * bright;
        let line = |at: f32, thick: f32| (1.0 - ((far - at).abs() - thick) * scale).clamp(0.0, 1.0);
        let rim = |picture: &mut Picture, px: i32, part: f32| {
            if far > -1.0 { picture.lay(px, py, color, glow * part); }
            picture.lay(px, py, color, line(0.2, 1.5) * part);
            picture.lay(px, py, light, line(0.0, 0.55) * bright * part);
        };
        picture.lay(px, py, V::default(), (0.5 - far * scale).clamp(0.0, 1.0));
        let stars = if far < 0.0 { stars(a / along, b / across, (along * scale, across * scale)) } else { 0.0 };
        picture.lay(px, py, light, stars);
        rim(&mut picture, px, 1.0);
        // Within it the arm goes into the dark, until the near rim ends it.
        let near = ease(-2.0, 2.0, a);
        if far < 1.0 {
            let ends = along * (1.0 - (b / across).powi(2)).max(0.0).sqrt();
            let dark = ease(-0.55, 0.62, a / ends.max(1.0)) * (0.5 - far * scale).clamp(0.0, 1.0);
            picture.lay(w + px, py, V::default(), dark);
            picture.lay(w + px, py, blend(color, light, 0.3), line(-3.4, 0.35) * 0.45 * bright * near);
            picture.lay(w + px, py, light, stars * near);
        }
        rim(&mut picture, w + px, near);
    }
    picture
}

/// Some stars far below in the hole, one of them with four points. The place is in parts of the hole, which has `long` and
/// `wide` pixels from its middle to its rim.
fn stars(a: f32, b: f32, (long, wide): (f32, f32)) -> f32 {
    const STARS: [(f32, f32, f32, f32); 6] = [(-0.12, 0.85, 1.5, 0.9), (0.04, -0.86, 1.1, 0.8), (0.66, 0.50, 1.0, 0.7), (0.70, -0.46, 1.4, 0.9), (0.80, 0.10, 0.8, 0.6), (-0.42, 0.74, 0.8, 0.6)];
    let unit = wide / 59.0;
    STARS.iter().enumerate().map(|(n, &(x, y, large, bright))| {
        let (x, y) = ((a - x).abs() * long / unit, (b - y).abs() * wide / unit);
        let round = (large - x.hypot(y)) * unit + 0.5;
        let points = if n == 0 { (1.1 * (1.0 - x.max(y) / 5.0) - x.min(y)) * unit + 0.5 } else { 0.0 };
        round.max(points).clamp(0.0, 1.0) * bright
    }).fold(0.0, f32::max)
}

/// The arm from its cuff to where it is in the hole. The point `at` of it is the wrist.
pub fn arm(color: [u8; 3], side: Side, s: i32) -> Picture {
    let Hole { way, scale } = Hole::new(side, s);
    let cloth = Cloth { color: linear(color), way: V(way.0, way.1, 0.0), scale };
    let (from, to, room) = (CUFF - 8.0, LONG + MORE + HOLE[1], WIDE[1] + SHADE.0 + SHADE.1 + SHADE.2);
    let ends = |k: fn(f32, f32) -> f32, one: f32, other: f32| [(from, room), (from, -room), (to, room), (to, -room)].into_iter().map(|(a, b)| (a * one + b * other) * scale).fold(-k(f32::MIN, f32::MAX), k);
    let (left, top) = (ends(f32::min, way.0, -way.1) as i32, ends(f32::min, way.1, way.0) as i32);
    let (w, h) = (ends(f32::max, way.0, -way.1) as i32 - left, ends(f32::max, way.1, way.0) as i32 - top);
    let mut picture = Picture::new(w, h, (-left, -top));
    for y in 0..h { for x in 0..w { cloth.lay(&mut picture, x, y); } }
    picture.trimmed()
}
struct Cloth { color: V, way: V, scale: f32 }
impl Cloth {
    /// How far the cloth is from the middle of the arm toward the eye, and how wide it is there. Both in millimeters.
    fn wide(&self, along: f32) -> f32 {
        let past = along - CUFF;
        mix(mix(33.0, 34.5, ease(0.0, 8.0, past)), mix(WIDE[0], WIDE[1], (past - RIBS) / (LONG - CUFF - RIBS)), ease(RIBS - 3.0, RIBS + 22.0, past))
    }
    fn high(&self, along: f32, aside: f32) -> f32 {
        let past = along - CUFF;
        let wide = self.wide(along);
        let part = (aside / wide).clamp(-0.999, 0.999);
        let round = wide * 0.92 * (1.0 - part * part).sqrt();
        // The way round the arm, so that ribs and folds get narrower toward its sides.
        let about = angle(part, (1.0 - part * part).sqrt()) * wide;
        let cloth = ease(RIBS - 1.0, RIBS + 5.0, past);
        let ribs = 0.55 * cos(about * core::f32::consts::TAU / 4.2) + 0.10 * noise(about * 2.0, along * 1.6);
        let k = 1.0 / 26.0;
        let bent = along * k + 0.55 * about * k + 0.4 * noise(along * k * 0.5, about * 0.03);
        // A soft ridge, whose top is round.
        let fold = |v: f32| { let v = 1.0 - (v * v + 0.02).sqrt(); v * v };
        let folds = 4.6 * fold(noise(bent, about * 0.018 + 3.0)) + 1.1 * fold(noise(bent * 2.0, about * 0.03 + 11.0)) + 2.2 * noise(along * k * 0.5, about * 0.03 + 7.0);
        // Close to the cuff it is gathered.
        let gathered = 1.5 * fold(noise(about * 0.17, along * 0.02 + 5.0)) * (1.0 - ease(RIBS + 4.0, RIBS + 26.0, past));
        let weave = 0.045 * (sin(along * 4.4) * sin(about * 4.4)) + 0.05 * noise(along * 1.9, about * 1.9);
        round + mix(ribs, folds * (0.35 + 0.65 * ease(RIBS, RIBS + 30.0, past)) + gathered + weave, cloth)
    }
    fn lay(&self, picture: &mut Picture, x: i32, y: i32) {
        let p = V((x - picture.at.0) as f32 + 0.5, (y - picture.at.1) as f32 + 0.5, 0.0) * (1.0 / self.scale);
        let side = V(-self.way.1, self.way.0, 0.0);
        let (along, aside) = (p.dot(self.way), p.dot(side));
        if along > LONG + MORE + HOLE[1] { return; }
        let wide = self.wide(along);
        let part = aside / wide;
        let edge = CUFF + 5.0 * part * part;
        // The shade on the paper, and that of the cuff on the arm.
        let fall = V(SHADE.0, SHADE.1, 0.0);
        let q = p - fall;
        let (a, b) = (q.dot(self.way), q.dot(side).abs());
        let shade = (1.0 - ease(-SHADE.2, SHADE.2, b - self.wide(a.max(CUFF)))) * ease(CUFF, CUFF + 13.0, along);
        let on_arm = 0.42 * ease(CUFF - 9.0, CUFF + 1.0, along - 5.0 * part * part) * (1.0 - ease(23.0, 27.0, aside.abs()));
        picture.lay(x, y, V::default(), (shade * SHADE.3).max(on_arm));
        let cover = ((wide - aside.abs()) * self.scale + 0.5).min((along - edge) * self.scale + 0.5).clamp(0.0, 1.0);
        if cover <= 0.0 { return; }
        let d = 0.4;
        let (u, v) = ((self.high(along + d, aside) - self.high(along - d, aside)) / (2.0 * d), (self.high(along, aside + d) - self.high(along, aside - d)) / (2.0 * d));
        let n = (V(0.0, 0.0, 1.0) - self.way * u - side * v).unit();
        let light = LIGHT.unit();
        let sun = ((n.dot(light) + 0.18) / 1.18).max(0.0);
        // Deep places are dark: how far it lies below what is round it.
        let high = self.high(along, aside);
        let near = [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)].into_iter().map(|(a, b)| self.high(along + a, aside + b)).sum::<f32>() / 4.0;
        let open = 1.0 - 0.22 * (near - high).clamp(0.0, 2.6);
        let rim = ease(0.0, 2.2, along - edge) * 0.35 + 0.65;
        let sky = 0.30 * (0.72 - 0.28 * n.1) + 0.06 * (1.0 - n.2);
        // Cloth has a little fur, which is light where it turns away.
        let fur = 0.10 * (1.0 - n.2).powi(3) * sun.max(0.25);
        let light = V(1.0, 0.975, 0.94) * (sun * 0.92) + V(0.9, 0.95, 1.0) * sky;
        // No light comes from the hole.
        let dim = 1.0 - 0.88 * ease(LONG - 62.0, LONG + 4.0, along);
        let color = (tint(self.color, light) * (open * rim) + V(1.0, 1.0, 1.0) * fur * 0.35) * dim;
        picture.lay(x, y, color, cover);
    }
}
