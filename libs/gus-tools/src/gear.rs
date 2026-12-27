//! The tools that are things: a pencil, which writes with one end and rubs out with the other, a brush, a bucket, and the
//! bar of a typewriter. Each is a shape in space on or over the paper, in millimeters, with the point of work in the
//! middle, and a ray for each pixel finds it. The shade that it throws on the paper is that of the same shape.
use super::clay::{angle, bell, blend, cos, ease, linear, mix, noise, pow, sin, tint, Picture, LIGHT, V};

/// What a place on a thing looks like: its color, how much of a metal it is, and how much it shines and how sharply.
#[derive(Clone, Copy)]
struct Look { color: V, metal: f32, shine: f32, sharp: f32 }
/// What a tool carries: a color, or the pixels of a texture, as blue, green, red, and coverage.
#[derive(Clone, Copy)]
pub struct Paint<'a> { pub color: [u8; 3], pub cloth: Option<(&'a [u8], i32, i32)> }
impl Paint<'_> {
    fn at(&self, x: f32, y: f32) -> V {
        let Some((pixels, w, h)) = self.cloth else { return linear(self.color) };
        let i = (((y as i32).rem_euclid(h) * w + (x as i32).rem_euclid(w)) * 4) as usize;
        linear([pixels[i + 2], pixels[i + 1], pixels[i]])
    }
}

/// What a bright room with a window at the upper left looks like in a mirror that looks that way.
fn room(way: V) -> V {
    let window = ease(0.80, 0.90, way.dot(LIGHT.unit()));
    let above = mix(0.10, 0.62, ease(-0.35, 0.75, way.2 - way.1 * 0.45));
    V(0.94, 0.97, 1.0) * above + V(1.0, 0.98, 0.94) * (window * 1.5)
}

/// Draw a shape that reaches up to `top` over the paper. `far` says how far a place is from it at least, and `look` what a
/// place on it with that way out looks like. `small` parts of its rays' steps keep thin or bent shapes whole.
fn draw(scale: f32, (w, h): (i32, i32), at: (i32, i32), top: f32, small: f32, far: impl Fn(V) -> f32, look: impl Fn(V, V) -> Look) -> Picture {
    let mut picture = Picture::new(w, h, at);
    let light = LIGHT.unit();
    let pixel = 1.0 / scale;
    let half = (light + V(0.0, 0.0, 1.0)).unit();
    // The shade of a place toward the light, softer the farther what stands in it is.
    let shade = |p: V, light: V, soft: f32| {
        let (mut open, mut t) = (1.0f32, 0.25);
        for _ in 0..40 {
            let q = p + light * t;
            if q.2 > top { break; }
            let d = far(q);
            open = open.min(0.5 + d / (soft * t + 0.15));
            if open <= 0.0 { return 0.0; }
            t += (d * small).max(0.35);
        }
        ease(0.0, 1.0, open)
    };
    // The shade on the paper is soft, so every third place of it is enough. It is nearer to the thing than the light would
    // have it, so that it hides less, and gone at the edge of the picture.
    const APART: i32 = 3;
    let place = |x: i32, y: i32| (((x - at.0) as f32 + 0.5) * pixel, ((y - at.1) as f32 + 0.5) * pixel);
    let (across, down) = (w / APART + 2, h / APART + 2);
    let mut darks = Vec::with_capacity((across * down) as usize);
    for (x, y) in (0..down).flat_map(|y| (0..across).map(move |x| (x * APART, y * APART))) {
        let (px, py) = place(x, y);
        let rim = (w - x).min(h - y).min(x + 1).min(y + 1).max(0) as f32 * pixel;
        darks.push(0.30 * (1.0 - shade(V(px, py, 0.0), V(-0.26, -0.36, 0.90), 0.26)) * ease(0.0, 9.0, rim));
    }
    let dark = |x: i32, y: i32| {
        let (i, j) = ((y / APART * across + x / APART) as usize, across as usize);
        let (u, v) = ((x % APART) as f32 / APART as f32, (y % APART) as f32 / APART as f32);
        mix(mix(darks[i], darks[i + 1], u), mix(darks[i + j], darks[i + j + 1], u), v)
    };
    // A square that a ray through its middle passes by far enough shows nothing of the shape.
    const TILE: i32 = 12;
    let free = |x: i32, y: i32| {
        let (px, py) = place(x + TILE / 2, y + TILE / 2);
        let (room, mut z) = (TILE as f32 * 0.75 * pixel + pixel, top);
        for _ in 0..70 {
            let d = far(V(px, py, z)) - room;
            if d <= 0.0 { return false; }
            z -= (d * small).max(0.2 * room);
            if z < 0.0 { return true; }
        }
        false
    };
    let tiles: Vec<bool> = (0..=h / TILE).flat_map(|y| (0..=w / TILE).map(move |x| (x * TILE, y * TILE))).map(|(x, y)| free(x, y)).collect();
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        if tiles[(y / TILE * (w / TILE + 1) + x / TILE) as usize] { picture.lay(x, y, V::default(), dark(x, y)); continue; }
        let (px, py) = place(x, y);
        let (mut z, mut least, mut edge, mut hit) = (top, 1e9f32, top, false);
        for _ in 0..90 {
            let d = far(V(px, py, z));
            if d < least { (least, edge) = (d, z); }
            if d < pixel * 0.05 { hit = true; break; }
            z -= d * small;
            if z < 0.0 { break; }
        }
        let cover = if hit { 1.0 } else { 1.0 - least / (pixel * 0.6) };
        if cover < 1.0 { picture.lay(x, y, V::default(), dark(x, y)); }
        if cover <= 0.0 { continue; }
        let p = V(px, py, if hit { z } else { edge });
        let e = pixel * 0.35;
        let corners = [V(1.0, -1.0, -1.0), V(-1.0, -1.0, 1.0), V(-1.0, 1.0, -1.0), V(1.0, 1.0, 1.0)];
        let n = corners.into_iter().fold(V::default(), |n, c| n + c * far(p + c * e)).unit();
        let Look { color, metal, shine, sharp } = look(p, n);
        let open = [0.8, 2.5].into_iter().map(|d| (far(p + n * d) / d).clamp(0.0, 1.0)).sum::<f32>() / 2.0;
        let lit = shade(p + n * 0.3, light, 0.35);
        let sun = ((n.dot(light) + 0.12) / 1.12).max(0.0) * mix(0.25, 1.0, lit);
        let sky = 0.34 * (0.35 + 0.65 * open) * (0.75 - 0.25 * n.1);
        // The paper below throws light back.
        let bounce = 0.16 * (1.0 - n.2).max(0.0) * open;
        let plain = tint(color, V(1.0, 0.98, 0.95) * (sun * 0.86) + V(0.92, 0.96, 1.0) * sky + V(1.0, 0.98, 0.95) * bounce);
        let back = n * (2.0 * n.2) - V(0.0, 0.0, 1.0);
        let mirror = tint(color, room(back)) * (mix(0.45, 1.0, lit) * (0.5 + 0.5 * open));
        let gloss = shine * pow(n.dot(half), sharp) * mix(0.15, 1.0, lit) + shine * 0.10 * (1.0 - n.2).powi(3);
        picture.lay(x, y, blend(plain, mirror, metal) + V(1.0, 1.0, 1.0) * gloss, cover);
    }
    picture.trimmed()
}

/// The directions of a thing that stands on the paper: which way it goes from there, and what is beside and above that.
#[derive(Clone, Copy)]
struct Stand { way: V, side: V, up: V }
impl Stand {
    /// `round` degrees down from the right of the picture, and `rise` up from the paper.
    fn new(round: f32, rise: f32) -> Self {
        let ((s, c), (rs, rc)) = (round.to_radians().sin_cos(), rise.to_radians().sin_cos());
        Self { way: V(c * rc, s * rc, rs), side: V(-s, c, 0.0), up: V(-c * rs, -s * rs, rc) }
    }
    /// A place as the thing itself has it: along it, to its side, and above.
    fn of(&self, p: V) -> V { V(p.dot(self.way), p.dot(self.side), p.dot(self.up)) }
}
/// How far a tool leans to its side, in steps to both sides.
pub const LEANS: i32 = 4;
/// The way that a pencil and a brush go from the paper, in degrees, and how much a step turns it.
const ROUND: f32 = 47.0;
const RISE: f32 = 42.0;

fn six(p: V, r: f32) -> f32 {
    // Three pairs of flat sides, with edges a little round.
    let (a, b) = (p.1.abs(), p.2.abs());
    let d = b.max(b * 0.5 + a * 0.866_025_4) - r * 0.93;
    d.max((p.1 * p.1 + p.2 * p.2).sqrt() - r)
}
/// A pencil of a length of 128, from its point at 0 to the end of its rubber.
const LONG: f32 = 128.0;
const WOOD: f32 = 23.0;
const BAND: f32 = 106.0;
const RUBBER: f32 = 118.5;
fn pencil_far(q: V) -> f32 {
    let about = (q.1 * q.1 + q.2 * q.2).sqrt();
    let cone = (about - (0.30 + q.0.max(0.0) * 0.172)) * 0.985;
    let body = six(q, 4.0).max(q.0 - BAND - 1.0).max(cone).max(-q.0 - 0.1);
    let ridges = 0.16 * (sin((q.0 - BAND) * 1.9).abs() - 0.5) * ease(0.0, 0.5, ((q.0 - BAND - 6.2).abs() - 2.6).min(0.5));
    let band = (about - 4.12 - ridges).max(BAND - q.0).max(q.0 - RUBBER);
    // The rubber is worn round.
    let end = V((q.0 - (LONG - 2.6)).max(0.0), about, 0.0);
    let rubber = if q.0 > LONG - 2.6 { V(end.0, (about - 1.1).max(0.0), 0.0).long() - 2.6 } else { about - 3.7 }.max(RUBBER - 1.0 - q.0);
    body.min(band).min(rubber)
}
fn pencil_look(q: V, n: V, lead: V, lacquer: V) -> Look {
    let turn = angle(q.2, q.1);
    // Where the knife that sharpened it left the lacquer: farther up in the middle of each side.
    let knife = WOOD - 1.6 + 1.9 * cos(3.0 * turn).abs() + 0.25 * noise(turn * 3.0, 4.0);
    if q.0 < 6.2 + 0.25 * noise(turn * 4.0, 1.0) { return Look { color: blend(lead, V(0.02, 0.02, 0.02), 0.12), metal: 0.0, shine: 0.16, sharp: 14.0 }; }
    if q.0 < knife {
        let grain = 0.5 + 0.5 * noise(turn * 9.0 + 0.4 * noise(q.0 * 0.3, 2.0), q.0 * 0.22);
        let color = blend(linear([236, 200, 150]), linear([206, 160, 108]), grain * 0.8);
        return Look { color: color * (0.92 + 0.08 * noise(q.0 * 7.0, turn * 2.0)), metal: 0.0, shine: 0.03, sharp: 8.0 };
    }
    if q.0 < BAND {
        // A ring of the color of the lead near the end, and paint that is worn a little at the edges.
        let ring = ease(BAND - 8.2, BAND - 8.0, q.0) * (1.0 - ease(BAND - 3.2, BAND - 3.0, q.0));
        let color = blend(lacquer, V(0.015, 0.015, 0.018), ring) * (0.96 + 0.04 * noise(q.0 * 0.8, turn * 5.0));
        return Look { color, metal: 0.0, shine: 0.55, sharp: 46.0 };
    }
    if q.0 < RUBBER { return Look { color: V(0.80, 0.79, 0.76) * (0.94 + 0.06 * noise(q.0 * 5.0, turn * 14.0)), metal: 0.86, shine: 0.35, sharp: 40.0 }; }
    let used = ease(LONG - 3.4, LONG - 0.6, q.0 + 0.7 * noise(q.1 * 1.6, q.2 * 1.6 + n.0));
    let color = blend(linear([232, 134, 128]), linear([150, 92, 92]), 0.55 * used) * (0.96 + 0.05 * noise(q.0 * 6.0, turn * 9.0));
    Look { color, metal: 0.0, shine: 0.03, sharp: 6.0 }
}
/// The room of a tool that goes down to the right: how large its picture is, and where the point of work is in it.
fn area(scale: f32, wide: f32, high: f32) -> ((i32, i32), (i32, i32)) {
    let before = (9.0 * scale) as i32;
    ((before + (wide * scale) as i32, before + (high * scale) as i32), (before, before))
}
fn stand(lean: i32, step: f32) -> Stand { Stand::new(ROUND - lean as f32 * step, RISE) }

/// A pencil that writes: its lead has the color in use.
pub fn pencil(scale: f32, lean: i32, lead: [u8; 3], lacquer: [u8; 3]) -> Picture {
    let stand = stand(lean, 3.0);
    let (size, at) = area(scale, 92.0, 92.0);
    let (lead, lacquer) = (linear(lead), linear(lacquer));
    draw(scale, size, at, 98.0, 0.95, |p| pencil_far(stand.of(p)), |p, n| pencil_look(stand.of(p), n, lead, lacquer))
}
/// The other end of it, which rubs. Its rubber gives way to the side when the hand goes.
pub fn eraser(scale: f32, lean: i32, lacquer: [u8; 3]) -> Picture {
    let stand = stand(lean, 4.0);
    let (size, at) = area(scale, 94.0, 94.0);
    let give = lean as f32 * 0.36;
    let of = move |p: V| {
        let q = stand.of(p);
        let soft = 1.0 - ease(0.0, 9.0, q.0);
        // It stands on the edge of its round end.
        V(LONG - q.0 - 0.4, q.1 + give * soft * soft - give, q.2 - 1.3)
    };
    let (lead, lacquer) = (linear([46, 46, 50]), linear(lacquer));
    draw(scale, size, at, 100.0, 0.9, |p| pencil_far(of(p)).max(-p.2), |p, n| pencil_look(of(p), n, lead, lacquer))
}

/// A round brush whose hairs bend away from the way of the hand, with the paint in use on them.
pub fn brush(scale: f32, lean: i32, paint: Paint, lacquer: [u8; 3]) -> Picture {
    const HAIRS: f32 = 25.0;
    const METAL: f32 = 47.0;
    const END: f32 = 142.0;
    let stand = stand(lean, 3.4);
    let (size, at) = area(scale, 100.0, 100.0);
    let bend = lean as f32 * 1.4;
    let of = move |p: V| {
        let q = stand.of(p);
        // The hairs leave the metal straight and bend more and more toward the paper, where their tip stays behind.
        let part = (1.0 - q.0 / HAIRS).clamp(0.0, 1.2);
        V(q.0, q.1 - bend * (1.0 - part * part), q.2 + 1.6 * part * part * (1.0 - part * 0.4) - 0.6)
    };
    let round = |s: f32| -> f32 {
        if s < HAIRS { let t = (s / HAIRS).max(0.0); 0.35 + 5.0 * pow(t, 0.62) * (1.0 - 0.13 * t * t) + 0.35 * sin(t * 3.0).max(0.0) }
        else if s < METAL { mix(5.0, 3.9, (s - HAIRS) / (METAL - HAIRS)) + 0.22 * (((s - 38.0).abs() < 3.0) as i32 as f32) * cos((s - 38.0) * 2.1).abs() }
        else { let t = (s - METAL) / (END - METAL); mix(3.9, 5.6, ease(0.0, 0.26, t)) - 3.7 * ease(0.2, 1.0, t) }
    };
    let far = move |p: V| {
        let q = of(p);
        let about = (q.1 * q.1 + q.2 * q.2).sqrt();
        let turn = angle(q.2, q.1);
        let strands = if q.0 < HAIRS { 0.13 * noise(turn * 7.0, q.0 * 0.05) * ease(0.0, 6.0, q.0) } else { 0.0 };
        let end = (q.0 - END + 1.5).max(0.0);
        let r = round(q.0.min(END));
        (if q.0 > END - 1.5 { V(end, about, 0.0).long() - r } else { about - r - strands }).max(-q.0 - 0.3) * 0.94
    };
    let lacquer = linear(lacquer);
    let look = move |p: V, _: V| {
        let q = of(p);
        let turn = angle(q.2, q.1);
        if q.0 < HAIRS {
            let strand = noise(turn * 15.0, q.0 * 0.06) * 0.6 + noise(turn * 34.0, q.0 * 0.09 + 9.0) * 0.4;
            let hair = blend(linear([150, 92, 48]), linear([84, 46, 22]), 0.5 + 0.5 * strand);
            let wet = 1.0 - ease(12.5, 18.0, q.0 + 2.6 * noise(turn * 5.0, 3.0) + 1.2 * strand);
            let own = paint.at(p.0 * scale, p.1 * scale) * (0.95 + 0.10 * strand);
            return Look { color: blend(hair, own, wet), metal: 0.0, shine: mix(0.10, 0.42, wet), sharp: mix(10.0, 34.0, wet) };
        }
        if q.0 < METAL { return Look { color: V(0.86, 0.85, 0.83) * (0.97 + 0.03 * noise(q.0 * 6.0, turn)), metal: 0.92, shine: 0.4, sharp: 50.0 }; }
        let dipped = ease(END - 17.0, END - 16.7, q.0);
        Look { color: blend(lacquer, linear([240, 236, 226]), dipped), metal: 0.0, shine: 0.6, sharp: 60.0 }
    };
    draw(scale, size, at, 104.0, 0.8, far, look)
}

/// How many pictures a bucket has from upright to tipped.
pub const TIPS: i32 = 7;
/// A bucket of zinc full of the paint in use, seen from above, that tips toward the point of work and pours. `tip` is how
/// far, from 0 to `TIPS`.
pub fn bucket(scale: f32, tip: i32, paint: Paint) -> Picture {
    const HIGH: f32 = 46.0;
    const DROP: f32 = 6.0;
    let part = tip as f32 / TIPS as f32;
    // Its middle stands to the lower right, and its mouth turns to the upper left.
    let lean = mix(20.0, 66.0, ease(0.0, 1.0, part)).to_radians();
    let to = V(-0.80, -0.60, 0.0);
    let (up, out) = (V(0.0, 0.0, 1.0) * lean.cos() + to * lean.sin(), to * lean.cos() - V(0.0, 0.0, 1.0) * lean.sin());
    let side = V(0.60, -0.80, 0.0);
    // The lip stays where the paint leaves it.
    let lip = V(10.0, 8.0, 52.0);
    let foot = lip - up * HIGH - out * 26.0;
    let of = move |p: V| { let q = p - foot; V(q.dot(out), q.dot(side), q.dot(up)) };
    let wide = |h: f32| mix(20.0, 26.0, h / HIGH);
    let level = lip.2 - mix(9.0, -1.2, ease(0.0, 0.55, part));
    let back = 1.46f32.sin_cos();
    let hoop = |q: V| {
        // The wire of its handle lies back against the rim.
        let (s, c) = back;
        let v = V(-q.0 * s + (q.2 - HIGH + 3.0) * c, q.1, q.0 * c + (q.2 - HIGH + 3.0) * s);
        let ring = V((V(v.0.max(0.0), v.1, 0.0).long() - 27.2).abs(), v.2, 0.0).long() - 0.9;
        if v.0 < 0.0 { V(v.0, v.1.abs() - 27.2, v.2).long() - 0.9 } else { ring }
    };
    let pail = move |p: V| {
        let q = of(p);
        let about = (q.0 * q.0 + q.1 * q.1).sqrt();
        let r = wide(q.2);
        let rings = 0.5 * bell((q.2 - 30.0) / 0.9) + 0.5 * bell((q.2 - 14.0) / 0.9);
        let wall = ((about - r - rings).max(r - 1.0 - about) * 0.98).max(q.2 - HIGH).max(-q.2);
        let floor = (about - r).max((q.2 - 1.0).abs() - 1.0);
        let rim = V(about - r, q.2 - HIGH, 0.0).long() - 1.25;
        let ears = (V(q.0, q.1.abs() - 26.2, q.2 - HIGH + 3.0).long() - 2.6).max(r - about);
        wall.min(floor).min(rim).min(ears).min(hoop(q))
    };
    let full = move |p: V| {
        let q = of(p);
        let about = (q.0 * q.0 + q.1 * q.1).sqrt();
        (p.2 - level - 0.12 * noise(p.0 * 0.12, p.1 * 0.12)).max(about - wide(q.2) + 0.5).max(-q.2).max(q.2 - HIGH - 1.0)
    };
    // What pours: a thick thread from the lip to the paper, and what of it lies there.
    let pours = if part < 0.5 { 0.0 } else { mix(0.45, 1.0, ease(0.5, 0.9, part)) };
    let thread = move |p: V| {
        if pours <= 0.0 {
            // Before that, a drop on the paper, whose tip says where it will be poured.
            let q = V(p.0, p.1, p.2 * 1.6);
            let along = (q.dot(V(0.78, 0.62, 0.0)) / DROP).clamp(0.0, 1.0);
            return ((q - V(0.78, 0.62, 0.0) * (along * DROP)).long() - mix(0.35, 2.7, along * along * (3.0 - 2.0 * along))) * 0.5;
        }
        let fallen = (1.0 - p.2 / lip.2).clamp(0.0, 1.0);
        // It leaves the lip as a wide tongue, goes on a little before it falls straight, and gets thinner.
        let past = fallen.sqrt();
        let q = p - (lip - to * 1.5) * (1.0 - past);
        let (wide, thick) = (mix(10.5, 2.3, pow(past, 0.55)) * pours, mix(3.4, 2.2, past) * pours + 0.2 * noise(p.2 * 0.22, 5.0));
        let (a, b) = (q.0 * side.0 + q.1 * side.1, q.0 * to.0 + q.1 * to.1);
        let down = ((V(a / wide, b / thick, 0.0).long() - 1.0) * thick).max(p.2 - lip.2 - 1.0);
        let pool = V(p.0, p.1, p.2 * 3.2).long() - 5.2 * pours;
        down.min(pool) * 0.55
    };
    let far = move |p: V| pail(p).min(full(p)).min(thread(p));
    let look = move |p: V, _: V| {
        if thread(p).min(full(p)) < pail(p) { return Look { color: paint.at(p.0 * scale, p.1 * scale), metal: 0.0, shine: 0.55, sharp: 42.0 }; }
        let q = of(p);
        let turn = angle(q.1, q.0);
        // Zinc has flowers of crystals.
        let flower = noise(turn * 9.0, q.2 * 0.35) * 0.5 + noise(turn * 17.0 + 4.0, q.2 * 0.7) * 0.5;
        // Old paint has run down where it was poured before.
        let reach = 15.0 * ease(-0.2, 0.7, noise(turn * 4.5, 8.0)) * (1.0 - ease(0.5, 1.0, turn.abs()));
        let outside = q.0 * q.0 + q.1 * q.1 > wide(q.2) * wide(q.2) - 8.0 || q.2 > HIGH - 0.4;
        let runs = if outside { 1.0 - ease(reach - 1.2, reach, HIGH + 0.4 - q.2) } else { 0.0 };
        let zinc = V(0.84, 0.87, 0.90) * (0.90 + 0.16 * flower);
        Look { color: blend(zinc, paint.at(p.0 * scale, p.1 * scale), runs), metal: 0.62 * (1.0 - runs), shine: 0.3, sharp: 30.0 }
    };
    // Tipped it throws a longer shadow.
    let (w, h) = ((mix(98.0, 122.0, part) * scale) as i32, (mix(94.0, 118.0, part) * scale) as i32);
    draw(scale, (w, h), ((12.0 * scale) as i32, (14.0 * scale) as i32), 92.0, 0.8, far, look)
}

/// How many pictures the bar of a typewriter has from where it is first seen to where it strikes.
pub const SWINGS: i32 = 3;
/// The bar of a typewriter with its type at its end, that comes up from below and strikes the paper: `swing` goes from 0
/// to `SWINGS`, where it strikes.
pub fn typebar(scale: f32, swing: i32) -> Picture {
    let up = mix(52.0, 7.0, (swing as f32 / SWINGS as f32).powf(0.8)).to_radians();
    // It turns about a pin below the line of type, a little to the right.
    let long = 74.0;
    let lean = 0.16f32;
    let pin = V(long * lean.sin(), long * lean.cos(), 0.0);
    let way = V(-lean.sin() * up.cos(), -lean.cos() * up.cos(), up.sin());
    let side = V(lean.cos(), -lean.sin(), 0.0);
    let over = side.cross(way);
    let over = if over.2 < 0.0 { -over } else { over };
    let of = move |p: V| { let q = p - pin - V(0.0, 0.0, 5.0); V(q.dot(side), q.dot(way), q.dot(over)) };
    let slab = |q: V, half: V, round: f32| {
        let d = V(q.0.abs() - half.0 + round, q.1.abs() - half.1 + round, q.2.abs() - half.2 + round);
        V(d.0.max(0.0), d.1.max(0.0), d.2.max(0.0)).long() + d.0.max(d.1).max(d.2).min(0.0) - round
    };
    let far = move |p: V| {
        let q = of(p);
        // A flat bar that gets narrower toward the type, bent before it, and the type across its end.
        let t = (q.1 / long).clamp(0.0, 1.0);
        let bar = slab(V(q.0 - 0.9 * sin(t * 5.0) * (1.0 - t), q.1 - long * 0.45, q.2), V(mix(2.7, 1.25, t), long * 0.49, 1.0), 0.35);
        let head = slab(V(q.0, q.1 - long + 1.0, q.2 + 0.6), V(2.5, 5.2, 2.1), 0.7);
        let neck = slab(V(q.0, q.1 - long + 8.0, q.2), V(1.7, 3.4, 1.3), 0.6);
        bar.min(head).min(neck) * 0.95
    };
    let look = move |p: V, _: V| {
        let q = of(p);
        let brushed = 0.05 * noise(q.0 * 9.0, q.1 * 0.4) + 0.03 * noise(q.0 * 20.0, q.1);
        let head = q.1 > long - 4.4;
        let ink = if head { 0.35 * ease(0.2, 0.9, noise(q.0 * 1.3, q.1 * 1.3) + 0.4) } else { 0.0 };
        Look { color: blend(V(0.86, 0.87, 0.90) * (1.0 + brushed), V(0.03, 0.03, 0.05), ink), metal: 0.85, shine: 0.45, sharp: 44.0 }
    };
    let (w, h) = ((44.0 * scale) as i32, (88.0 * scale) as i32);
    let mut picture = draw(scale, (w, h), ((14.0 * scale) as i32, (12.0 * scale) as i32), 68.0, 0.9, far, look);
    // Its lower end goes away under the page's foot, so to say: it comes from nowhere.
    let end = ((picture.h as f32 * 0.35) as i32).max(1);
    for y in picture.h - end..picture.h {
        let part = (picture.h - y) as f32 / end as f32;
        for v in &mut picture.pixels[(y * picture.w * 4) as usize..((y + 1) * picture.w * 4) as usize] { *v = (f32::from(*v) * part) as u8; }
    }
    picture
}
