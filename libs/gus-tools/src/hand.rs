//! A hand with its wrist and its forearm, as bones with flesh round them, seen from above. Every bone is a rod with a
//! round end, thicker at one end than at the other; near each other they flow together as skin does. A ray for each pixel
//! finds the skin, and the light on it has the shade of one finger on the next, the red that shines through where skin
//! turns away from the light, the folds over the joints, the sinews, and the nails.
//!
//! The measures are those of a hand, in millimeters: x to the side of the little finger, y to the tips, z out of its back.
use super::clay::{bell, blend, ease, linear, mix, noise, pow, tint, Picture, LIGHT, V};

/// How a finger bends: at the knuckle, to the side, and at its two joints, in degrees.
type Bend = [f32; 4];
/// How the thumb lies: how far its palm bone is spread away from the fingers and how far it goes down before the palm, how far its
/// nail is turned from the back of the hand to the side away from the fingers, and how far it bends at its knuckle and at its joint, in
/// degrees. Less than 0 is outward.
type Thumb = [f32; 5];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// From the index finger to the little one.
    pub fingers: [Bend; 4],
    pub thumb: Thumb,
    /// How far the hand is turned about the arm, with its thumb up, its fingertips toward the eye, and to the side of the
    /// little finger from the way of the arm, in degrees.
    pub roll: f32,
    pub pitch: f32,
    pub side: f32,
    pub at: At,
}
/// The point that a hand works at: between the thumb and the index finger, or before the tip of the index finger or of
/// the middle one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At { Grip, Index, Middle }

/// How far the arm falls away from the eye toward the elbow, to its length.
/// How far up the arm from the wrist the sleeve begins.
pub const CUFF: f32 = 78.0;
const ARM_DROP: f32 = 0.10;

impl Pose {
    /// This pose, with `part` of the way to another done.
    pub fn toward(&self, to: &Self, part: f32) -> Self {
        fn each<const N: usize>(a: &[f32; N], b: &[f32; N], part: f32) -> [f32; N] { core::array::from_fn(|i| mix(a[i], b[i], part)) }
        Self {
            fingers: core::array::from_fn(|i| each(&self.fingers[i], &to.fingers[i], part)), thumb: each(&self.thumb, &to.thumb, part),
            roll: mix(self.roll, to.roll, part), pitch: mix(self.pitch, to.pitch, part), side: mix(self.side, to.side, part), at: self.at,
        }
    }
}

/// `flat` goes to the side that it is wider to than it is thick, with a length from 0 for a round one (`Bone::wide`). `along` is
/// from one end to the other, divided by the square of its length.
struct Bone { a: V, b: V, ra: f32, rb: f32, flat: V, along: V }
/// A bone with its own directions, for what lies on it: along, out of its back, and to the side.
struct Limb { bones: Vec<Bone>, backs: Vec<V> }
/// `shut` is 1 where the thumb lies beside the hand, and 0 where it is spread away.
struct Bones { limbs: Vec<Limb>, body: Vec<Bone>, arm: Vec<Bone>, sinews: Vec<[Bone; 2]>, bent: [[f32; 3]; 5], at: V, shut: f32 }

const KNUCKLES: [V; 4] = [V(-27.0, 88.0, -1.0), V(-5.0, 92.0, 3.0), V(16.0, 86.0, 1.5), V(34.0, 75.0, -4.0)];
const LONG: [[f32; 3]; 4] = [[44.0, 25.0, 17.0], [49.0, 29.5, 18.0], [45.0, 27.5, 18.0], [35.0, 20.0, 16.0]];
const THICK: [[f32; 4]; 4] = [[10.4, 9.2, 8.3, 7.3], [10.6, 9.4, 8.5, 7.5], [10.0, 8.8, 8.0, 7.1], [8.8, 7.7, 7.0, 6.2]];
/// How much wider than thick the end of a finger is.
const BROAD: f32 = 1.10;
/// The thumb: where its palm bone begins beside the wrist, how long that and its two others are, how thick it is at its knuckle, at its
/// joint, and at its end, and how much wider than thick those two bones are.
const ROOT: V = V(-17.0, 19.0, -9.0);
const THUMB: [f32; 3] = [44.0, 30.0, 20.0];
const STOUT: [f32; 3] = [11.4, 9.9, 9.2];
const SPREAD: [f32; 2] = [1.06, 1.20];

/// How softly one of a finger's bones grows out of the other, and two fingers at their knuckles into one another.
const JOINT: [f32; 5] = [1.2, 1.2, 1.2, 1.2, 3.0];
const VALLEY: f32 = 10.5;

/// How many of the hand's bones, the last ones, are the web of the thumb.
const WEB: usize = 3;

fn rod(a: V, b: V, ra: f32, rb: f32) -> Bone { let way = b - a; Bone { a, b, ra, rb, flat: V::default(), along: way * (1.0 / way.dot(way).max(1e-6)) } }
impl Bone {
    /// So many times as wide to that side and to the other as it is thick.
    fn wide(self, side: V, times: f32) -> Self { Self { flat: side.unit() * (1.0 - 1.0 / (times * times)).sqrt(), ..self } }
    /// How far a place is from its skin, and how far along it that is. Beside a wide one it is somewhat farther than this says.
    fn far(&self, p: V) -> (f32, f32) {
        let from = p - self.a;
        let h = from.dot(self.along).clamp(0.0, 1.0);
        let out = from - (self.b - self.a) * h;
        let side = out.dot(self.flat);
        ((out.dot(out) - side * side).sqrt() - mix(self.ra, self.rb, h), h)
    }
}
/// The lesser of two, with a round hollow where they are nearly the same.
fn join(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.min(b) - h * h * k * 0.25 }

impl Bones {
    fn new(pose: &Pose) -> Self {
        let mut limbs = Vec::new();
        for (i, [knuckle, side, middle, last]) in pose.fingers.into_iter().enumerate() {
            let (mut at, mut turn) = (KNUCKLES[i], 0.0f32);
            let aside = side.to_radians();
            let of = |turn: f32| { let (s, c) = turn.sin_cos(); (V(c * aside.sin(), c * aside.cos(), -s), V(s * aside.sin(), s * aside.cos(), c)) };
            let (mut bones, mut backs) = (Vec::new(), Vec::new());
            for (n, more) in [knuckle, middle, last].into_iter().enumerate() {
                turn += more.to_radians();
                let (way, back) = of(turn);
                let to = at + way * LONG[i][n];
                let bone = rod(at, to, THICK[i][n], THICK[i][n + 1]);
                bones.push(if n == 2 { bone.wide(way.cross(back), BROAD) } else { bone });
                backs.push(back);
                at = to;
            }
            limbs.push(Limb { bones, backs });
        }
        // The thumb: its palm bone goes to the side and down, and it bends about an axis that is turned with its nail.
        let index = limbs[0].bones[2].b;
        let [away, down, turn, knuckle, end] = pose.thumb.map(f32::to_radians);
        let way = V(-away.sin() * down.cos(), away.cos() * down.cos(), -down.sin());
        let joint = ROOT + way * THUMB[0];
        let up = (V(0.0, 0.0, 1.0) - way * way.2).unit();
        let mut back = up * turn.cos() + up.cross(way) * turn.sin();
        let (mut at, mut way, mut bones, mut backs) = (joint, way, Vec::new(), Vec::new());
        for (n, bend) in [knuckle, end].into_iter().enumerate() {
            let (s, c) = bend.sin_cos();
            (way, back) = (way * c - back * s, back * c + way * s);
            let to = at + way * THUMB[n + 1];
            bones.push(rod(at, to, STOUT[n], STOUT[n + 1]).wide(way.cross(back), SPREAD[n]));
            backs.push(back);
            at = to;
        }
        let tip = at;
        limbs.push(Limb { bones, backs });
        let before = |finger: usize| { let last = &limbs[finger].bones[2]; last.b + (last.b - last.a).unit() * (THICK[finger][3] + 2.0) };
        let at = match pose.at { At::Grip => (index + tip) * 0.5, At::Index => before(0), At::Middle => before(1) };

        let mut body: Vec<Bone> = KNUCKLES.iter().enumerate().map(|(i, k)| rod(V(k.0 * 0.45 + 1.0, 10.0, -2.0), *k, 13.0, THICK[i][0])).collect();
        body.push(rod(ROOT, joint, 14.0, 11.6));
        body.push(rod(V(-14.0, 30.0, -10.0), V(-18.0, 72.0, -9.0), 13.0, 11.0));
        body.push(rod(V(20.0, 12.0, -10.0), V(31.0, 60.0, -11.0), 13.0, 10.0));
        // The web between the thumb and the index finger: its rim hangs in a low curve, and it is thicker toward the palm.
        let (low, high) = (blend(ROOT, joint, 0.70), blend(V(-11.0, 10.0, -5.0), KNUCKLES[0] + V(0.0, 0.0, -5.0), 0.66));
        // Where the thumb lies beside the hand, the web sinks in, and the skin between them is a fold that runs on toward the wrist.
        let shut = 1.0 - ease(18.0, 34.0, (joint - ROOT).unit().dot((KNUCKLES[0] - V(-11.0, 10.0, -2.0)).unit()).acos().to_degrees());
        let sag = blend(low, high, 0.5) + (ROOT - blend(low, high, 0.5)).unit() * 6.0;
        let [low, sag, high] = [low, sag, high].map(|p| p + V(0.0, 0.0, -5.0) * shut);
        body.extend([rod(low, sag, 9.0, 8.5), rod(sag, high, 8.5, 9.0), rod(blend(ROOT, joint, 0.5), blend(ROOT, high, 0.55), 10.0, 10.0)]);
        // The sinews go on over the knuckles and sink into the fingers.
        let sinews = KNUCKLES.iter().enumerate().map(|(i, k)| {
            let (first, back) = (&limbs[i].bones[0], limbs[i].backs[0]);
            let over = *k + (V(0.0, 0.0, 1.0) + back).unit() * (THICK[i][0] - 2.0);
            [rod(V(k.0 * 0.3 + 2.0, 6.0, 9.4), over, 2.0, 2.7), rod(over, blend(first.a, first.b, 0.45) + back * (THICK[i][0] - 4.5), 2.6, 2.0)]
        }).collect();
        let mut bent = [[0.0; 3]; 5];
        for (bent, f) in bent.iter_mut().zip(&pose.fingers) { *bent = [f[0], f[2], f[3]]; }
        bent[4] = [pose.thumb[3], pose.thumb[4], 0.0];
        Self { limbs, body, arm: Vec::new(), sinews, bent, at, shut }
    }
    /// The same as the eye sees it: turned about its arm and up, turned in the picture, with so many pixels to a
    /// millimeter, and with the point that it works at in the middle.
    fn seen(mut self, pose: &Pose, turn: f32, scale: f32) -> Self {
        let (roll, pitch, (s, c)) = (pose.roll.to_radians(), pose.pitch.to_radians(), turn.to_radians().sin_cos());
        let (hand, arm) = ((turn + pose.side).to_radians().sin_cos(), (s, c));
        let turned = |v: V, (s, c): (f32, f32)| V(v.0 * c + v.1 * s, v.0 * s - v.1 * c, v.2);
        let way = |v: V| turned(v.turned(V(0.0, 1.0, 0.0), roll).turned(V(1.0, 0.0, 0.0), pitch), hand);
        let middle = self.at;
        let limbs = self.limbs.iter_mut().flat_map(|limb| &mut limb.bones);
        for bone in limbs.chain(&mut self.body).chain(self.sinews.iter_mut().flatten()) {
            *bone = Bone { flat: way(bone.flat), ..rod(way(bone.a - middle) * scale, way(bone.b - middle) * scale, bone.ra * scale, bone.rb * scale) };
        }
        for back in self.limbs.iter_mut().flat_map(|limb| &mut limb.backs) { *back = way(*back); }
        // The arm lies as it does whatever the hand does. Its two bones turn from the way that the hand lies to its own.
        let start = way(V(1.0, 14.0, -5.0) - middle) * scale;
        let (down, near) = (turned(V(0.0, -1.0, -ARM_DROP), arm).unit(), way(V(1.0, 0.0, 0.0)));
        let (near, far) = ((near - down * near.dot(down)).unit(), turned(V(0.94, 0.0, -0.34), arm));
        for side in [-9.5, 9.5] {
            let at = |along: f32, part: f32, wide: f32| start + (down * along + blend(near, far, part).unit() * (side * wide)) * scale;
            self.arm.push(rod(at(0.0, 0.0, 0.90), at(34.0, 0.4, 0.98), 15.6 * scale, 17.4 * scale));
            self.arm.push(rod(at(34.0, 0.4, 0.98), at(210.0, 0.9, 1.5), 17.4 * scale, 27.0 * scale));
        }
        // The knob of the arm's bone above the wrist.
        let up = down.cross(near) * if down.cross(near).2 < 0.0 { -1.0 } else { 1.0 };
        self.arm.push(rod(start + (down * 20.0 + near * 17.0 + up * 11.0) * scale, start + (down * 30.0 + near * 16.0 + up * 10.0) * scale, 8.0 * scale, 7.0 * scale));
        self.at = start;
        self
    }
    /// The bones that a ray into a part of the picture can meet: a square with that middle, `half` pixels to each side.
    fn near(&self, x: f32, y: f32, half: f32, k: f32) -> Near<'_> {
        let close = |bone: &&Bone, more: f32| {
            let (along, from) = (V(bone.b.0 - bone.a.0, bone.b.1 - bone.a.1, 0.0), V(x - bone.a.0, y - bone.a.1, 0.0));
            let h = (from.dot(along) / along.dot(along).max(1e-6)).clamp(0.0, 1.0);
            (from - along * h).long() < bone.ra.max(bone.rb) + half * 1.5 + more * k
        };
        let of = |bones: &'_ [Bone], more: f32| -> Vec<usize> { bones.iter().enumerate().filter(|(_, b)| close(b, more)).map(|(i, _)| i).collect() };
        let limbs: Vec<usize> = self.limbs.iter().enumerate().filter(|(i, limb)| limb.bones.iter().any(|b| close(&b, if *i == 4 { 15.0 } else { VALLEY + 0.5 }))).map(|(i, _)| i).collect();
        Near {
            hand: self, k,
            body: of(&self.body, 22.0), sinews: self.sinews.iter().enumerate().map(|(i, [palm, over])| (i, close(&palm, 8.0), close(&over, 8.0))).filter(|(_, palm, over)| *palm || *over).collect(), arm: of(&self.arm, 22.0),
            rows: (0..4).map(|i| (i, close(&&self.body[i], 22.0), limbs.contains(&i))).filter(|(_, palm, finger)| *palm || *finger).collect(), limbs,
        }
    }
    /// The bones without the flesh between them, for what is dark round a place: how far the nearest is.
    fn bare(&self, p: V) -> f32 {
        self.limbs.iter().flat_map(|limb| &limb.bones).chain(&self.body[..self.body.len() - WEB]).chain(&self.arm).map(|bone| bone.far(p).0).fold(1e9, f32::min)
    }
}
struct Near<'a> { hand: &'a Bones, k: f32, body: Vec<usize>, sinews: Vec<(usize, bool, bool)>, arm: Vec<usize>, limbs: Vec<usize>, rows: Vec<(usize, bool, bool)> }
impl Near<'_> {
    fn is_empty(&self) -> bool { self.body.is_empty() && self.arm.is_empty() && self.limbs.is_empty() }
    /// The highest and the lowest that the skin can be there.
    fn reach(&self) -> (f32, f32) {
        let bones = self.body.iter().map(|i| &self.hand.body[*i]).chain(self.arm.iter().map(|i| &self.hand.arm[*i])).chain(self.limbs.iter().flat_map(|i| &self.hand.limbs[*i].bones));
        let (top, deep) = bones.fold((-1e9f32, 1e9f32), |(top, deep), bone| { let r = bone.ra.max(bone.rb); (top.max(bone.a.2.max(bone.b.2) + r), deep.min(bone.a.2.min(bone.b.2) - r)) });
        // The flesh between them, and the sinews, stand out a little farther.
        (top + 9.0 * self.k, deep - 9.0 * self.k)
    }
    /// How far a place is from the skin.
    fn far(&self, p: V) -> f32 {
        let (hand, k) = (self.hand, self.k);
        let mut all = 1e9f32;
        for i in self.body.iter().filter(|i| **i >= 4) { all = join(all, hand.body[*i].far(p).0, 14.0 * k); }
        // A finger's first bone goes on from its bone in the hand, with no swelling where they meet. These four rows lie side by side in
        // one skin, with hollows between the knuckles, and part a little beyond those.
        let mut firsts = [1e9f32; 4];
        for (i, palm, finger) in &self.rows {
            let (palm, near) = if *palm { hand.body[*i].far(p) } else { (1e9, 1.0) };
            let (first, along) = if *finger { hand.limbs[*i].bones[0].far(p) } else { (1e9, 0.0) };
            firsts[*i] = first;
            // The knuckle's head is a dome under the skin, higher the more the finger bends.
            let from = p - hand.sinews[*i][0].b;
            let from = from.dot(from) / (k * k);
            let dome = if from < 400.0 { mix(2.0, 3.2, (hand.bent[*i][0] / 60.0).min(1.0)) * bell(from.sqrt() / 6.5) } else { 0.0 };
            all = join(all, palm.min(first) - dome * k, (mix(14.0, VALLEY, ease(0.5, 1.0, near)) * (1.0 - ease(0.15, 0.85, along)) + 0.5) * k);
        }
        for i in &self.arm { all = join(all, hand.arm[*i].far(p).0, if all > 1e8 { 1.0 } else { 16.0 * k }); }
        for (i, palm, over) in &self.sinews {
            let of = |n: usize, near: bool| if near { hand.sinews[*i][n].far(p).0 } else { 1e9 };
            all = join(all, of(0, *palm).min(of(1, *over)), 5.0 * k);
        }
        // The thumb grows out of all that, and is by itself from the middle of its first bone on. The other bones may touch the hand.
        let mut rest = 1e9f32;
        for i in &self.limbs {
            let bones = &hand.limbs[*i].bones;
            let mut own = if *i < 4 { firsts[*i] } else {
                let (first, along) = bones[0].far(p);
                all = join(all, first, (mix(15.0, 5.0, hand.shut) * (1.0 - ease(0.40, 1.15, along)) + 0.5) * k);
                first
            };
            for bone in &bones[1..] { own = join(own, bone.far(p).0, JOINT[*i] * k); }
            rest = rest.min(own);
        }
        all.min(rest)
    }
    /// The bone of a finger that a place on the skin lies on, if it is on one: the finger, the bone, and the place on that in millimeters: along,
    /// to the side, and toward its back.
    fn on(&self, p: V) -> Option<Spot> {
        let mut best: Option<(f32, usize, usize)> = None;
        for i in &self.limbs { for (n, bone) in self.hand.limbs[*i].bones.iter().enumerate() { let d = bone.far(p).0; if best.is_none_or(|b| d < b.0) { best = Some((d, *i, n)); } } }
        let (d, limb, n) = best?;
        if d > 3.0 * self.k { return None; }
        let (bone, back) = (&self.hand.limbs[limb].bones[n], self.hand.limbs[limb].backs[n]);
        let (way, from) = ((bone.b - bone.a).unit(), p - bone.a);
        let k = 1.0 / self.k;
        Some(Spot { limb, bone: n, along: from.dot(way) * k, aside: from.dot(way.cross(back)) * k, up: from.dot(back) * k, long: (bone.b - bone.a).long() * k, thick: bone.rb * k })
    }
}
#[derive(Clone, Copy)]
struct Spot { limb: usize, bone: usize, along: f32, aside: f32, up: f32, long: f32, thick: f32 }
impl Spot {
    fn is_last(&self) -> bool { self.bone == if self.limb == 4 { 1 } else { 2 } }
    /// How far out from the middle of the nail it is, 1 at its rim, and how far along that: 0 at its root and 1 at its end.
    fn nail(&self) -> Option<(f32, f32)> {
        if !self.is_last() || self.up < 0.0 { return None; }
        let (to, half) = (self.long + self.thick * 0.80, self.thick * if self.limb == 4 { 0.80 } else { 0.76 });
        let from = to - half * 2.2;
        let part = (self.along - from) / (to - from);
        let across = self.aside / half;
        let u = 2.0 * part - 1.0;
        let u = if u < 0.0 { u } else { u * 0.96 };
        Some((((u * u * u * u) + across * across * across * across).sqrt().sqrt(), part))
    }
    /// How much the skin stands out there, in millimeters: the folds over the joints and the rim of the nail.
    fn out(&self, bent: &[f32; 3]) -> f32 {
        let mut out = 0.0;
        let back = ease(0.1, 0.8, self.up / self.thick.max(1.0));
        // The joints at both ends of the bone.
        for (joint, from) in [(self.bone, self.along), (self.bone + 1, self.along - self.long)] {
            if joint > 2 || from.abs() > 9.0 || self.limb == 4 && joint > 1 { continue; }
            let loose = (1.0 - bent[joint] / 55.0).clamp(0.12, 1.0);
            // Over a knuckle the skin lies in few and shallow folds.
            let (arch, deeper) = if self.limb == 4 { (0.012, 0.6) } else if joint == 0 { (0.02, 0.5) } else { (0.045, 1.0) };
            let curve = from + arch * self.aside * self.aside * from.signum() + 0.5 * noise(self.aside * 0.5, joint as f32 * 7.0 + self.limb as f32 * 3.0);
            for (at, deep) in [(-4.4, 0.08), (-2.4, 0.16), (-0.5, 0.22), (1.4, 0.18), (3.3, 0.09)] { let d = (curve - at) / 0.42; out -= deep * deeper * bell(d) * loose * back; }
        }
        if let Some((far, _)) = self.nail() { out -= 0.26 * bell((far - 1.05) / 0.10) * ease(0.0, 0.4, self.up / self.thick); if far < 1.0 { out += 0.12; } }
        out
    }
}

/// The skin's own color, and what shines through it.
const SKIN: [u8; 3] = [232, 182, 152];
const RED: [u8; 3] = [222, 128, 106];
const NAIL: [u8; 3] = [234, 174, 156];

/// A picture of the hand with its arm going `way` in the picture, `scale` pixels to a millimeter, as far as its sleeve
/// hides it, and the place of its wrist beside the point that it works at, which is `at` in it.
pub fn picture(pose: &Pose, way: V, scale: f32, (w, h): (i32, i32), at: (i32, i32)) -> (Picture, (i32, i32)) {
    const TILE: i32 = 16;
    let hand = Bones::new(pose).seen(pose, (-way.0).atan2(way.1).to_degrees(), scale);
    let wrist = (hand.at.0.round(), hand.at.1.round());
    let mut picture = Picture::new(w, h, at);
    let light = LIGHT.unit();
    let half = (light + V(0.0, 0.0, 1.0)).unit();
    let (skin, red, nail) = (linear(SKIN), linear(RED), linear(NAIL));
    for (left, up) in (0..h).step_by(TILE as usize).flat_map(|y| (0..w).step_by(TILE as usize).map(move |x| (x, y))) {
        let near = hand.near((left - at.0) as f32 + 8.0, (up - at.1) as f32 + 8.0, 8.0, scale);
        if near.is_empty() { continue; }
        let (top, deep) = near.reach();
        for (x, y) in (up..(up + TILE).min(h)).flat_map(|y| (left..(left + TILE).min(w)).map(move |x| (x, y))) {
            let (px, py) = ((x - at.0) as f32 + 0.5, (y - at.1) as f32 + 0.5);
            if (px - wrist.0) * way.0 + (py - wrist.1) * way.1 > (CUFF + 14.0) * scale { continue; }
            let (mut z, mut least, mut hit) = (top, 1e9f32, false);
            let mut edge = top;
            for step in 0..120 {
                let d = near.far(V(px, py, z));
                if d < least { (least, edge) = (d, z); }
                if d < 0.1 { hit = true; break; }
                // A ray that grazes the side of a finger goes on past it, faster and faster, and does not use up its steps there.
                z -= (d * 0.92).max(0.02 * step as f32);
                if z < deep { break; }
            }
            if !hit && least > 0.6 { continue; }
            let cover = if hit { 1.0 } else { (0.6 - least) / 0.6 };
            let p = V(px, py, if hit { z } else { edge });
            let spot = near.on(p);
            let bend = spot.map_or([0.0; 3], |s| hand.bent[s.limb]);
            // The skin with what stands out of it, and the fine grain of it all.
            let f = |v: V| {
                let p = p + v * 0.5;
                let fine = 0.045 * noise(p.0 / scale * 1.4 + p.2 / scale * 0.4, p.1 / scale * 1.4 - p.2 / scale * 0.4);
                let spot = near.on(p);
                let fine = fine * spot.and_then(|s| s.nail()).map_or(1.0, |(far, _)| ease(1.0, 1.6, far));
                near.far(p) - (fine + spot.map_or(0.0, |s| s.out(&bend))) * scale
            };
            let corners = [V(1.0, -1.0, -1.0), V(-1.0, -1.0, 1.0), V(-1.0, 1.0, -1.0), V(1.0, 1.0, 1.0)];
            let mut n = corners.into_iter().fold(V::default(), |n, c| n + c * f(c)).unit();
            // A nail is a plate that is evenly round from side to side, and nearly straight along the finger, whatever the flesh does under it.
            if let Some((s, (far, part))) = spot.and_then(|s| Some((s, s.nail()?))) {
                let (bone, back) = (&hand.limbs[s.limb].bones[s.bone], hand.limbs[s.limb].backs[s.bone]);
                let way = (bone.b - bone.a).unit();
                n = blend(n, (back + way.cross(back) * (0.72 * s.aside / s.thick) + way * (0.45 * part + if s.limb == 4 { 0.16 } else { -0.10 })).unit(), 1.0 - ease(0.88, 0.99, far)).unit();
            }
            let mut open = 0.0;
            for d in [2.5, 6.0, 13.0] { open += (hand.bare(p + n * (d * scale)) / (d * scale)).clamp(0.0, 1.0) / 3.0; }
            let (mut shade, mut t) = (1.0f32, 3.0 * scale);
            for _ in 0..14 {
                let d = hand.bare(p + light * t);
                shade = shade.min(0.35 + 3.2 * d / t);
                t += d.max(1.5 * scale);
                if t > 75.0 * scale { break; }
            }
            let shade = ease(0.0, 1.0, shade);
            let raw = n.dot(light);
            let sun = |wrap: f32| ((raw + wrap) / (1.0 + wrap)).max(0.0);
            // Red light goes farther under the skin, so the edge of the shade is red.
            let direct = V(sun(0.42) * mix(0.34, 1.0, shade), sun(0.22) * mix(0.22, 1.0, shade), sun(0.15) * mix(0.19, 1.0, shade));
            let sky = V(0.88, 0.92, 1.0) * (0.36 * open * (0.72 - 0.28 * n.1));
            let bounce = V(1.0, 0.84, 0.74) * (0.13 * (1.0 - n.2.max(0.0)) * (0.4 + 0.6 * open));
            // Blood shows over the joints and in the tips.
            let mut flush = 0.16 + 0.10 * noise(p.0 / scale * 0.06 + 3.0, p.1 / scale * 0.06 + 9.0) + 0.30 * (1.0 - open);
            let mut shine = 0.055 * pow(n.dot(half), 14.0) + 0.05 * pow(n.dot(half), 60.0);
            // Round the knuckles it fades into the back of the hand, whatever bone a place is nearest to.
            for (limb, bent) in hand.limbs[..4].iter().zip(&hand.bent) { let from = p - limb.bones[0].a; flush += (0.10 + 0.10 * (bent[0] / 60.0).min(1.0)) * bell((from.dot(from).sqrt() / scale - 10.0).max(0.0) / 5.0); }
            if let Some(s) = spot {
                let joint = |d: f32| bell(d / 5.0) * ease(-0.2, 0.8, s.up / s.thick);
                flush += 0.26 * (joint(s.along - s.long) + if s.bone > 0 || s.limb == 4 { joint(s.along) } else { 0.0 }).min(1.0);
                if s.is_last() { flush += 0.24 * ease(0.3, 1.2, s.along / s.long); }
            }
            let mut own = blend(skin, red, flush.clamp(0.0, 0.85));
            if let Some((s, (far, part))) = spot.and_then(|s| Some((s, s.nail()?))) {
                let on = 1.0 - ease(0.96, 1.02, far);
                let plate = blend(nail, linear([250, 236, 226]), (0.18 * (1.0 - ease(0.10, 0.28, part))).max((if s.limb == 4 { 0.26 } else { 0.42 }) * ease(0.91, 0.95, part)));
                own = blend(own, plate, on);
                shine = mix(shine, 0.10 * pow(n.dot(half), 16.0) + 0.35 * pow(n.dot(half), 90.0), on);
            }
            let color = tint(own, direct * 0.86 + sky + bounce) + V(1.0, 1.0, 1.0) * (shine * mix(0.3, 1.0, shade));
            picture.lay(x, y, color, cover);
        }
    }
    let gone = |x: f32, y: f32| 1.0 - ease(CUFF, CUFF + 13.0, ((x - wrist.0) * way.0 + (y - wrist.1) * way.1) / scale);
    picture.shadow(scale, gone);
    (picture, (wrist.0 as i32, wrist.1 as i32))
}

/// How far the thumb is from each finger, in millimeters, less than 0 where it goes into that, and where its tip is.
#[cfg(test)]
pub fn thumb(pose: &Pose) -> ([f32; 4], V) {
    let hand = Bones::new(pose);
    let own: Vec<(V, f32)> = hand.limbs[4].bones.iter().flat_map(|bone| (0..=20).map(move |i| { let part = i as f32 / 20.0; (blend(bone.a, bone.b, part), mix(bone.ra, bone.rb, part)) })).collect();
    let gap = |finger: usize| own.iter().flat_map(|(p, r)| hand.limbs[finger].bones.iter().map(move |bone| bone.far(*p).0 - r)).fold(1e9, f32::min);
    (core::array::from_fn(gap), hand.limbs[4].bones[1].b)
}
