//! The sleeve of a hand's arm, in the color of its person: a ribbed cuff, and cloth with folds that reaches the edge of
//! the view however far that is. Its folds begin again after a while, so one picture of a length of it does for all of it.
use super::clay::{angle, cos, ease, linear, mix, noise, noise_round, sin, tint, Picture, LIGHT, SHADE, V};
use super::hand::CUFF;

/// How many pixels to the right and down one length of the cloth goes. The arm goes that way.
pub type Step = (i32, i32);
/// Half of its width, and the length of its cuff, in millimeters.
const WIDE: f32 = 42.0;
const RIBS: f32 = 26.0;

/// The cuff with the beginning of the cloth. The point `at` of it, and of the cloth, is the wrist.
pub fn cuff(color: [u8; 3], step: Step, scale: f32) -> Picture { part(color, step, scale, true) }
/// One length of the cloth.
pub fn cloth(color: [u8; 3], step: Step, scale: f32) -> Picture { part(color, step, scale, false) }
fn part(color: [u8; 3], step: Step, scale: f32, first: bool) -> Picture {
    let long = ((step.0 * step.0 + step.1 * step.1) as f32).sqrt();
    let way = V(step.0 as f32 / long, step.1 as f32 / long, 0.0);
    let cloth = Cloth { color: linear(color), way, scale, round: long / scale };
    let room = ((WIDE + SHADE.0 + SHADE.1 + 8.0) * scale) as i32;
    // It is cut along the rows when the arm comes from below, and along the columns when it comes from the side.
    let below = step.1 > step.0;
    let (along, slant) = if below { (way.1, step.0 as f32 / step.1 as f32) } else { (way.0, step.1 as f32 / step.0 as f32) };
    let begins = ((CUFF + RIBS + 34.0) * scale * along) as i32;
    let (from, to) = if first { (((CUFF - 14.0) * scale * along) as i32 - room / 2, begins) } else { (begins, begins + step.0.max(step.1)) };
    let across = |along: i32| (along as f32 * slant) as i32;
    let (low, high) = (across(from) - room - 12, across(to) + room + 12);
    let ((w, h), at) = if below { ((high - low, to - from), (-low, -from)) } else { ((to - from, high - low), (-from, -low)) };
    let mut picture = Picture::new(w, h, at);
    for y in 0..h { for x in 0..w { cloth.lay(&mut picture, x, y); } }
    picture.trimmed()
}
struct Cloth { color: V, way: V, scale: f32, round: f32 }
impl Cloth {
    /// How far the cloth is from the middle of the arm toward the eye, and how wide it is there. Both in millimeters.
    fn wide(&self, along: f32) -> f32 {
        let past = along - CUFF;
        mix(mix(33.0, 34.5, ease(0.0, 8.0, past)), WIDE, ease(RIBS - 3.0, RIBS + 22.0, past))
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
        let (n, k) = (8, 8.0 / self.round);
        let bent = along * k + 0.55 * about * k + 0.4 * noise_round(along * k * 0.5, about * 0.03, n / 2);
        // A soft ridge, whose top is round.
        let fold = |v: f32| { let v = 1.0 - (v * v + 0.02).sqrt(); v * v };
        let folds = 4.6 * fold(noise_round(bent, about * 0.018 + 3.0, n)) + 1.1 * fold(noise_round(bent * 2.0, about * 0.03 + 11.0, n * 2)) + 2.2 * noise_round(along * k * 0.5, about * 0.03 + 7.0, n / 2);
        // Close to the cuff it is gathered.
        let gathered = 1.5 * fold(noise(about * 0.17, along * 0.02 + 5.0)) * (1.0 - ease(RIBS + 4.0, RIBS + 26.0, past));
        let weave = 0.045 * (sin(along * 4.4) * sin(about * 4.4)) + 0.05 * noise(along * 1.9, about * 1.9);
        round + mix(ribs, folds * (0.35 + 0.65 * ease(RIBS, RIBS + 30.0, past)) + gathered + weave, cloth)
    }
    fn lay(&self, picture: &mut Picture, x: i32, y: i32) {
        let p = V((x - picture.at.0) as f32 + 0.5, (y - picture.at.1) as f32 + 0.5, 0.0) * (1.0 / self.scale);
        let side = V(-self.way.1, self.way.0, 0.0);
        let (along, aside) = (p.dot(self.way), p.dot(side));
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
        let color = tint(self.color, light) * (open * rim) + V(1.0, 1.0, 1.0) * fur * 0.35;
        picture.lay(x, y, color, cover);
    }
}
