//! How a texture that somebody made looks: a `Recipe` as a material (`super::materials`), which is drawn as slime and lava
//! are, by the same tiles and copies on the graphics card.
//!
//! Its tile is a skin that is lit from the upper left. Each place has a height, of soft swells and of what the pattern adds,
//! and a part of the second color; the slope makes it lighter or darker, and a gloss where it faces the light. All of it goes
//! round in small circles that differ from place to place, so that it squirms, comes back after `materials::FRAMES`, and never
//! jumps. A flow moves the whole tile. What comes and goes on it lies on top, each where the canvas's own place says.
//!
//! All of it is whole numbers and the four operations with fractions, which every computer rounds alike.
use super::{alloc::{boxed::Box, collections::BTreeMap, sync::Arc, vec::Vec}, materials::{Bubble, Material, Tile, BLOCK, BUBBLES, FRAMES, LARGEST, LOOP}, recipe::{extra, pattern, Drawn, Knob::*, Recipe, KNOBS, OWN, SIDE as DRAWN}, textures::{hash, Paint}, Color};
use std::sync::RwLock;

pub const SIDE: i32 = 256;
/// How much lower each column of tiles lies, unless a pattern has a number of parts on a side that is no multiple of 4. What is `n`
/// times on a side is half of `n` lower.
pub const SLANT: i32 = 128;
/// The pictures of a loop.
pub const PICTURES: usize = 64;
/// How far to the left and above a place the light comes from, in pixels.
const LIT: i32 = 3;
/// The steps from the first color to the second, and the tones of each from dark to light, of which the last three are gloss.
const MIXES: usize = 5;
const TONES: usize = 12;
const MIDDLE: f32 = 4.5;
/// The tones of each color of a tile that somebody drew.
const FEW: usize = 4;

/// The sine of a part of the whole circle.
fn wave(t: f32) -> f32 {
    let t = (t - t.floor()) * 2.0;
    let (t, way) = if t < 1.0 { (t, 1.0) } else { (t - 1.0, -1.0) };
    let p = t * (1.0 - t);
    way * 16.0 * p / (5.0 - 4.0 * p)
}
fn soft(v: f32) -> f32 { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) }

/// The colors of a recipe, by levels.
fn shades(recipe: &Recipe) -> Vec<Color> {
    let toward = |c: [f32; 3], to: f32, part: f32| c.map(|v| v + (to - v) * part);
    let float = |c: Color| c.map(f32::from);
    let round = |c: [f32; 3]| c.map(|v| (v + 0.5).clamp(0.0, 255.0) as u8);
    if let Some(drawn) = &recipe.drawn {
        return drawn.colors.iter().flat_map(|c| { let c = float(*c); [toward(c, 0.0, 0.2), c, toward(c, 255.0, 0.22), toward(c, 255.0, 0.62)] }).map(round).collect();
    }
    let tone = |c: [f32; 3], other: [f32; 3], n: usize| match n {
        // The dark tones keep more of the strongest part, and so their color, and take on some of the other color: the shade on
        // white goo is not gray.
        0..=4 => {
            let (most, part) = (c[0].max(c[1]).max(c[2]).max(1.0), (4 - n) as f32 * 0.155);
            core::array::from_fn(|i| { let v = c[i] * (1.0 - part * (1.25 - 0.45 * c[i] / most)); v + (other[i] * (1.0 - part) - v) * part * 0.4 })
        }
        5..=8 => toward(c, 255.0, (n - 4) as f32 * 0.115),
        _ => toward(c, 255.0, [0.62, 0.82, 0.97][n - 9]),
    };
    let [a, b] = recipe.colors.map(float);
    (0..MIXES).flat_map(|m| {
        let part = m as f32 / (MIXES - 1) as f32;
        (0..TONES).map(move |n| { let (a, b) = (tone(a, b, n), tone(b, a, n)); core::array::from_fn(|i| a[i] + (b[i] - a[i]) * part) })
    }).map(round).collect()
}

/// A recipe, ready to be drawn.
pub struct Brew { pub recipe: Recipe, shades: Vec<Color>, mean: Color }
impl Brew {
    fn new(recipe: Recipe) -> Self {
        let mean = match &recipe.drawn {
            Some(drawn) => { let mut sum = [0u32; 3]; for cell in &drawn.cells { for (all, one) in sum.iter_mut().zip(drawn.colors[usize::from(*cell)]) { *all += u32::from(one); } } sum.map(|all| (all / drawn.cells.len().max(1) as u32) as u8) }
            None => { let [a, b] = recipe.colors; let part = match recipe.get(Pattern) { pattern::PLAIN => 0, pattern::WAVES | pattern::STRIPES => 2, _ => 1 }; core::array::from_fn(|i| ((u32::from(a[i]) * (4 - part) + u32::from(b[i]) * part) / 4) as u8) }
        };
        Self { shades: shades(&recipe), recipe, mean }
    }
    /// The color it has for the eye, all in all.
    pub fn mean(&self) -> Color { self.mean }
    pub fn levels(&self) -> usize { self.shades.len() }
    pub fn shade(&self, level: u8) -> Color { self.shades[usize::from(level).min(self.shades.len() - 1)] }
    /// The picture of a moment, and how far to the right and below on it a place's pixel lies.
    pub fn shows(&self, frame: u32) -> (usize, (i32, i32)) {
        let moment = (frame % LOOP) as i32;
        let (right, down) = self.recipe.flows();
        let by = |n: i32| (-n * moment).div_euclid(128).rem_euclid(2 * SIDE);
        (if self.recipe.is_still() { 0 } else { (frame % FRAMES) as usize / (FRAMES as usize / PICTURES) }, (by(right), by(down)))
    }
    pub fn slant(&self) -> i32 { if self.recipe.drawn.is_some() || self.recipe.across() % 4 != 0 { 0 } else { SLANT } }
    pub fn tile(self: Arc<Self>) -> Tile { Box::new(move |picture, block| Skin::new(&self, picture as f32 / PICTURES as f32, block).levels()) }

    /// What comes and goes in the cell `(i, j)` of the canvas, at a moment.
    pub fn bubble(&self, i: i32, j: i32, frame: u32) -> Option<Bubble> {
        let what = self.recipe.get(Extra);
        if what == extra::NOTHING { return None; }
        let begin = hash(i, j, 97) & 255;
        let moment = (frame + begin) % LOOP;
        let (time, age) = ((moment / FRAMES) as i32, (moment % FRAMES) as i32);
        // Each time another place, and in some of the cells none.
        let h = hash(i * 131 + time, j, 101 + u32::from(self.recipe.get(Seed))) as i32;
        if h >> 19 & 15 >= [4, 8, 14][usize::from(self.recipe.get(Many))] { return None; }
        let (right, down) = self.recipe.flows();
        // It goes some of the way with what flows.
        let along = |n: i32| (n * age / 256).clamp(-14, 14);
        let at = |rise: i32| (i * BUBBLES + 9 + (h >> 11 & 15) + along(right), j * BUBBLES + 13 + (h >> 15 & 15) + rise);
        let ((x, y), shape) = match what {
            extra::BUBBLES => {
                let full = 4 + (h >> 8 & 7);
                (at(along(down) - age / 28), match age {
                    ..212 => (full * (24 + age.min(168)) / 192).max(2) * 3,
                    212..226 => (full + (age - 212) / 9) * 3 + 1,
                    226..240 => (full + (age - 212) / 9) * 3 + 2,
                    _ => return None,
                })
            }
            extra::DRIPS => {
                // A drop gathers, runs down, faster and faster, and is gone.
                let full = 7 + (h >> 8 & 7);
                if age >= 236 { return None; }
                let grown = full * age.min(72) / 72;
                let left = if age > 200 { full * (236 - age) / 36 } else { grown };
                let run = (age - 60).max(0);
                ((i * BUBBLES + 9 + (h >> 11 & 15), j * BUBBLES - 4 + (h >> 15 & 7) + run * run / 700), left.max(3) * 3)
            }
            _ => {
                // A glint opens and closes twice, softly.
                let full = 3 + (h >> 8 & 7) % 6;
                let lit = age % 128;
                let size = full * lit.min(127 - lit) / 40;
                if size < 1 { return None; }
                (at(along(down)), size.min(full) * 3 + (h >> 7 & 1))
            }
        };
        Some(Bubble { x, y, shape: shape as usize })
    }
    /// The level of a pixel of such a shape, that far from its middle.
    pub fn shape_at(&self, shape: usize, dx: i32, dy: i32) -> Option<u8> {
        let r = (shape / 3) as i32;
        let far = dx * dx + dy * dy;
        let tone = |mix: usize, tone: usize| if self.recipe.drawn.is_some() { [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3][tone] } else { (mix * TONES + tone) as u8 };
        // On a pattern a bubble is of both colors, so that it stands out from each.
        let mix = if self.recipe.get(Pattern) == pattern::PLAIN { 1 } else { 2 };
        match self.recipe.get(Extra) {
            extra::BUBBLES => {
                if shape % 3 > 0 { return ((far - r * r).abs() <= r).then_some(tone(mix, if shape % 3 == 1 { 9 } else { 7 })); }
                if far > r * r + r { return None; }
                let (sx, sy) = (dx + r * 2 / 5, dy + r * 2 / 5);
                Some(if sx * sx + sy * sy <= r * r / 13 + 1 { tone(mix, 11) }
                    else if far > (r - 1) * (r - 1) { tone(mix, if dx + dy > 0 { 1 } else { 3 }) }
                    else { tone(mix, (6 + (dx + dy) * 2 / r.max(1)).clamp(4, 8) as usize) })
            }
            extra::DRIPS => {
                // A round foot, and a tail that ends in a point above it.
                let (foot, middle) = (r * 9 / 20, r - r * 9 / 20);
                let v = dy - middle;
                let wide = if v >= 0 { foot * foot - v * v } else { let w = foot * (r + dy) / (r + middle).max(1); w * w };
                if shape % 3 > 0 || dy < -r || wide < 0 || dx * dx > wide { return None; }
                let shine = (dx + foot * 2 / 5).pow(2) + (v + foot * 2 / 5).pow(2) <= foot * foot / 10 + 1;
                Some(tone(3, if shine { 11 } else if dx + v > foot * 9 / 10 { 2 } else if dx + v > 0 { 4 } else { 6 }))
            }
            _ => {
                let (a, b) = if shape % 3 == 1 { ((dx - dy) * 7 / 10, (dx + dy) * 7 / 10) } else { (dx, dy) };
                if far > r * r || a.abs() * b.abs() * 6 > (r * r - far) { return None; }
                Some(tone(4, if far * 6 <= r * r { 11 } else { 10 }))
            }
        }
    }
}

/// A part of the tile at one moment.
struct Skin<'a> {
    of: &'a Brew,
    time: f32,
    block: (i32, i32),
    /// How far the circles go, in pixels, and how much the swells and the pattern rise.
    round: f32,
    swell: f32,
    rise: f32,
    /// How far into the loop of the circles a place is, and how high its swells are, large and small.
    about: Noise,
    large: Noise,
    small: Noise,
    /// The hairs of a fur, thin and thick.
    hairs: Option<[Noise; 2]>,
    /// The parts of the pattern, row by row.
    cells: Cells<Cell>,
}
/// The middle of a part of the pattern, in cells, and a number that is its own.
#[derive(Clone, Copy)]
struct Cell { x: f32, y: f32, h: u32 }
/// What the cells of a grid have that a part of the tile can show, so that a pixel looks nothing up twice.
struct Cells<T> { from: (i32, i32), across: i32, all: Vec<T> }
impl<T: Copy> Cells<T> {
    /// Those of a grid with so many across the tile and down, `lower` rows lower on the next tile to the right, for the places from
    /// the first to the last. `make` gets a cell and where it lies on the tile.
    fn new((n, m): (i32, i32), lower: i32, ((x0, y0), (x1, y1)): ((f32, f32), (f32, f32)), mut make: impl FnMut((i32, i32), (i32, i32)) -> T) -> Self {
        let (u, v) = (n as f32 / SIDE as f32, m as f32 / SIDE as f32);
        let (from, to) = (((x0 * u).floor() as i32 - 1, (y0 * v).floor() as i32 - 2), ((x1 * u).floor() as i32 + 2, (y1 * v).floor() as i32 + 2));
        let all = (from.1..=to.1).flat_map(|j| (from.0..=to.0).map(move |i| (i, j))).map(|(i, j)| make((i, j), (i.rem_euclid(n), (j + i.div_euclid(n) * lower).rem_euclid(m)))).collect();
        Self { from, across: to.0 - from.0 + 1, all }
    }
    fn at(&self, i: i32, j: i32) -> T { self.all[((j - self.from.1) * self.across + i - self.from.0) as usize] }
}
/// Noise of 0 to 1, with bumps as wide and as high as the cells of a grid.
struct Noise { u: f32, v: f32, cells: Cells<f32> }
impl Noise {
    fn new((n, m): (i32, i32), slant: i32, part: ((f32, f32), (f32, f32)), seed: u32) -> Self {
        Self { u: n as f32 / SIDE as f32, v: m as f32 / SIDE as f32, cells: Cells::new((n, m), m * slant / SIDE, part, |_, (i, j)| (hash(i, j, seed) & 255) as f32 / 255.0) }
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * self.u, y * self.v);
        let (cx, cy) = (x.floor(), y.floor());
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let (tx, ty) = (ease(x - cx), ease(y - cy));
        let (i, j) = (cx as i32, cy as i32);
        let row = |j: i32| { let (a, b) = (self.cells.at(i, j), self.cells.at(i + 1, j)); a + (b - a) * tx };
        let (above, below) = (row(j), row(j + 1));
        above + (below - above) * ty
    }
}
impl<'a> Skin<'a> {
    fn new(of: &'a Brew, time: f32, block: (i32, i32)) -> Self {
        let recipe = &of.recipe;
        let speed = usize::from(recipe.get(Speed));
        let round = if recipe.flows() == (0, 0) { [0.0, 2.0, 4.0, 6.0, 8.0][speed] } else { [0.0, 1.5, 2.5, 3.0, 3.5][speed] };
        let bumps = usize::from(recipe.get(Bumps));
        let (slant, seed, what) = (of.slant(), u32::from(recipe.get(Seed)), recipe.get(Pattern));
        // All that a place of the block can come to, and hairs that bend.
        let part = |more: f32| { let far = round + more; (((block.0 * BLOCK - LIT) as f32 - far, (block.1 * BLOCK - LIT) as f32 - far), (((block.0 + 1) * BLOCK) as f32 + far, ((block.1 + 1) * BLOCK) as f32 + far)) };
        let noise = |n: (i32, i32), more: f32, own: u32| Noise::new(n, slant, part(more), own + seed);
        let n = recipe.across();
        let plain = recipe.drawn.is_some() || !matches!(what, pattern::BUBBLES | pattern::CRACKS | pattern::DOTS | pattern::STARS | pattern::FUR);
        let loose = matches!(what, pattern::BUBBLES | pattern::CRACKS);
        // What crawls does not where nothing moves.
        let crawl = if !loose || speed == 0 { 0.0 } else { 0.06 + 0.03 * speed as f32 };
        let wide = if loose { 0.62 } else { 0.2 };
        let cells = if plain { Cells { from: (0, 0), across: 0, all: Vec::new() } } else {
            Cells::new((n, n), n * slant / SIDE, part(1.0), |(i, j), on| {
                let h = hash(on.0, on.1, 131 + seed);
                let some = |bits: u32| (h >> bits & 63) as f32 / 63.0 - 0.5;
                let turn = time * if h >> 30 & 1 == 0 { 1.0 } else { -1.0 } + some(18);
                Cell { x: i as f32 + 0.5 + some(0) * wide + crawl * wave(turn + 0.25), y: j as f32 + 0.5 + some(6) * wide + crawl * wave(turn), h }
            })
        };
        Self {
            of, time, block, round, swell: [0.0, 5.0, 9.0, 13.0, 17.0][bumps], // What is small is flat, too.
            rise: [0.0, 1.0, 1.7, 2.4, 3.2][bumps] * (recipe.apart() / 40.0).min(1.0),
            about: noise((4, 4), 0.0, 152), large: noise((8, 8), 0.0, 153), small: noise((16, 16), 0.0, 154),
            hairs: (recipe.drawn.is_none() && what == pattern::FUR).then(|| [noise((96, 8), 12.0, 139), noise((48, 8), 12.0, 149)]), cells,
        }
    }
    /// The nearest two of the cells' middles, how far they are, in cells, and the number of the nearest one.
    fn nearest(&self, x: f32, y: f32) -> (f32, f32, u32) {
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let (mut one, mut two, mut h) = (f32::MAX, f32::MAX, 0);
        for j in cy - 1..=cy + 1 { for i in cx - 1..=cx + 1 {
            let cell = self.cells.at(i, j);
            let d = (cell.x - x) * (cell.x - x) + (cell.y - y) * (cell.y - y);
            if d < one { (two, one, h) = (one, d, cell.h); } else if d < two { two = d; }
        } }
        (one.sqrt(), two.sqrt(), h)
    }
    /// The cell of a place, where each row begins half a cell from the one above it, and the place's own column among them.
    fn staggered(&self, u: f32, v: f32) -> (Cell, f32) {
        let row = v.floor() as i32;
        // The grid is made for straight rows: a row that has moved takes the numbers of the cells that are there now.
        let half = (row & 1) as f32 * 0.5;
        (self.cells.at((u - half).floor() as i32, row), u - half)
    }
    /// How much of the second color a place has, from 0 to 1, how high it stands, how much lighter it is than others, and how much of a glow falls on it.
    fn pattern(&self, x: f32, y: f32, about: f32) -> (f32, f32, f32, f32) {
        let recipe = &self.of.recipe;
        let n = recipe.across();
        let (scale, time) = (n as f32 / SIDE as f32, self.time);
        let apart = 1.0 / scale;
        let (u, v) = (x * scale, y * scale);
        let some = |h: u32, bits: u32| (h >> bits & 31) as f32 / 31.0;
        match recipe.get(Pattern) {
            pattern::PLAIN => (0.0, 0.0, 0.0, 0.9),
            pattern::BUBBLES => {
                let (one, two, h) = self.nearest(u, v);
                let rim = 1.0 - (two - one) * 5.0;
                (soft(rim) * 0.9, (1.0 - one * one * 2.6).max(-0.3) * 4.0, some(h, 12) * 1.2 - 0.6, 0.0)
            }
            pattern::CRACKS => {
                let (one, two, h) = self.nearest(u, v);
                let edge = two - one;
                let wide = 0.2 + 0.05 * wave(time + about);
                (soft(1.25 - edge / wide), (edge * 3.0).min(1.0) * 2.2, some(h, 12) * 1.6 - 0.8, (1.0 - edge / (3.2 * wide)).max(0.0))
            }
            pattern::WAVES => {
                let bands = n / 2;
                let t = y * bands as f32 / SIDE as f32 + 0.15 * wave(x * 2.0 / SIDE as f32 + time) + 0.06 * wave(x * 5.0 / SIDE as f32 - time + 0.3);
                let high = wave(t);
                (soft(high * 1.6 + 0.45), high * 2.6, 0.0, high.max(0.0))
            }
            pattern::STRIPES => {
                let t = (x + y) * n as f32 / SIDE as f32 + 0.05 * wave((x - y) / SIDE as f32 * 2.0 + time);
                let high = wave(t);
                (soft(high * apart * 0.16 + 0.5), (high * 1.5).clamp(-1.0, 1.0) * 1.8, 0.0, high.max(0.0))
            }
            pattern::DOTS => {
                let (cell, u) = self.staggered(u, v);
                let r = 0.24 + 0.12 * some(cell.h, 12) + 0.02 * wave(time + some(cell.h, 20));
                let d = ((cell.x - u) * (cell.x - u) + (cell.y - v) * (cell.y - v)).sqrt();
                (soft((r - d) * apart * 0.8 + 0.5), (1.0 - d * d / (r * r)).max(0.0).sqrt() * 3.0, 0.0, (1.0 - (d - r) * 5.0).clamp(0.0, 1.0))
            }
            pattern::STARS => {
                let (cell, u) = self.staggered(u, v);
                let turn = some(cell.h, 12) * 0.2 + 0.02 * wave(time + some(cell.h, 20));
                let (px, py) = (u - cell.x, v - cell.y);
                let (mut along, mut across) = (f32::MIN, 0.0);
                for k in 0..5 {
                    let a = turn + k as f32 * 0.2;
                    let (c, s) = (wave(a + 0.25), wave(a));
                    let d = px * c + py * s;
                    if d > along { (along, across) = (d, (py * c - px * s).abs()); }
                }
                // From a point of the star to the corner beside it.
                let far = 0.34 + 0.08 * some(cell.h, 22);
                let (ex, ey) = (far * 0.52 * 0.809 - far, far * 0.52 * 0.588);
                let inside = (ex * across - ey * (along - far)) / (ex * ex + ey * ey).sqrt();
                (soft(inside * apart * 0.9 + 0.5), (inside * 7.0).clamp(0.0, 1.0) * 2.6, 0.0, (1.0 + inside * 5.0).clamp(0.0, 1.0))
            }
            pattern::SCALES => {
                const WIDE: f32 = 0.64;
                let row = (v * 2.0).floor() as i32;
                let q = |row: i32| {
                    let half = row.rem_euclid(2) as f32 * 0.5;
                    let i = (u - half).floor();
                    let (dx, dy) = (u - half - i - 0.5, v - row as f32 * 0.5);
                    ((dx * dx + dy * dy).sqrt() / WIDE, i as i32, row)
                };
                let above = q(row - 1);
                let (q, i, row) = if above.0 < 1.0 { above } else { q(row) };
                let (i, row) = (i.rem_euclid(n), (row + i.div_euclid(n) * (2 * n * self.of.slant() / SIDE)).rem_euclid(2 * n));
                let h = hash(i, row, 137 + u32::from(recipe.get(Seed)));
                (soft((q.min(1.0) - 0.62) * 3.2) * 0.85, q.min(1.0) * 4.2, some(h, 12) * 1.4 - 0.9 + (0.5 - q) * 1.2, (q - 0.4).max(0.0))
            }
            _ => {
                // Tufts that hang over each other, those above over those below, each of many hairs.
                let [fine, thick] = self.hairs.as_ref().map_or([0.5; 2], |hairs| {
                    let bend = self.round * 0.8 * wave(time + about) * wave(v);
                    hairs.each_ref().map(|hair| hair.at(x + bend, y))
                });
                let (cx, cy) = (u.floor() as i32, v.floor() as i32);
                let mut best = (0.0, 1.0, 0);
                'found: for j in cy - 2..=cy { for i in [cx, cx - 1, cx + 1] {
                    let cell = self.cells.at(i, j);
                    let down = (v - cell.y) / (1.5 + 0.4 * some(cell.h, 12));
                    if !(0.0..1.0).contains(&down) { continue; }
                    let lean = (some(cell.h, 17) - 0.5) * 0.9 + 0.12 * wave(time + some(cell.h, 22));
                    let wide = 0.62 * (1.0 - down * down) * (0.72 + 0.56 * fine);
                    let off = (u - cell.x - lean * down * down).abs();
                    if off < wide { best = (down, off / wide, cell.h); break 'found; }
                } }
                let (down, off, h) = best;
                (soft(down * 1.5 - 0.45) * (0.3 + 0.7 * fine), (1.0 - off) * 1.2 + down * 2.4 + thick, (fine - 0.5) * 3.6 + (thick - 0.5) * 2.4 + (some(h, 12) - 0.5) * 1.2 - off * off * 1.4 + down * 1.6 - 0.7, down)
            }
        }
    }
    fn levels(&self) -> Vec<u8> {
        let recipe = &self.of.recipe;
        let wide = BLOCK + LIT;
        let (x0, y0) = (self.block.0 * BLOCK - LIT, self.block.1 * BLOCK - LIT);
        let glow = f32::from(recipe.get(Glow));
        struct Spot { high: f32, mix: f32, light: f32, at: (f32, f32) }
        let spots: Vec<Spot> = (y0..y0 + wide).flat_map(|y| (x0..x0 + wide).map(move |x| (x as f32, y as f32))).map(|(x, y)| {
            let about = self.about.at(x, y) * 0.6;
            let turn = self.time + about;
            let (x, y) = if self.round == 0.0 { (x, y) } else { (x + self.round * wave(turn + 0.25), y + self.round * wave(turn)) };
            let swell = self.large.at(x, y) * 0.68 + self.small.at(x, y) * 0.32 - 0.5;
            if recipe.drawn.is_some() { return Spot { high: swell * self.swell, mix: 0.0, light: 0.0, at: (x, y) }; }
            let (mix, high, light, lit) = self.pattern(x, y, about);
            let pulse = 0.65 + 0.35 * wave(self.time + about);
            Spot { high: swell * self.swell + high * self.rise, mix: (mix + lit * glow * 0.07 * pulse).min(1.0), light: light + swell * 2.4 + glow * lit * pulse * 0.95, at: (x, y) }
        }).collect();
        let shine = usize::from(recipe.get(Shine));
        let gloss = [f32::MAX, 3.6, 2.7, 2.0, 1.5][shine];
        (LIT..wide).flat_map(|y| (LIT..wide).map(move |x| (x, y))).map(|(x, y)| {
            let spot = &spots[(y * wide + x) as usize];
            let slope = spot.high - spots[((y - LIT) * wide + x - LIT) as usize].high;
            if let Some(drawn) = &recipe.drawn {
                let tone = if slope > gloss && spot.high > 0.0 { 3 } else if slope > 0.9 { 2 } else if slope < -0.9 { 0 } else { 1 };
                return cell(drawn, spot.at, recipe.get(Size)) * FEW as u8 + tone;
            }
            let mix = (spot.mix * (MIXES - 1) as f32 + 0.5) as usize;
            // The gloss is a spot on the side of a swell that faces the light, not all of that side.
            // What glows in a crack has none, and neither has a fur.
            let bright = match recipe.get(Pattern) { pattern::CRACKS if glow > 0.0 && spot.mix > 0.3 => 0.0, pattern::FUR => 0.0, _ => slope - gloss };
            let tone = if bright > 0.0 { 9 + (bright * 1.8) as usize } else { (MIDDLE + spot.light + slope * if recipe.get(Pattern) == pattern::FUR { 0.45 } else { 1.15 }).clamp(0.0, 8.0) as usize };
            (mix.min(MIXES - 1) * TONES + tone.min(TONES - 1)) as u8
        }).collect()
    }
}
/// The color of a drawn tile at a place, a drawn pixel being so many of the canvas.
fn cell(drawn: &Drawn, (x, y): (f32, f32), size: u8) -> u8 {
    let by = [1.0, 1.0, 2.0, 2.0, 4.0][usize::from(size)];
    let at = |v: f32| ((v / by).floor() as i32).rem_euclid(DRAWN as i32) as usize;
    drawn.cells[at(y) * DRAWN + at(x)]
}

/// What a texture is known by: the number and the color of its paint.
type Key = (u8, Color);
/// The recipes that this program knows, and the few that somebody is trying out in the maker. A drawing never waits for one:
/// what has none yet is gray.
struct Known { all: BTreeMap<Key, Arc<Material>>, tried: Vec<(Key, Arc<Material>)>, next: u32 }
static KNOWN: RwLock<Known> = RwLock::new(Known { all: BTreeMap::new(), tried: Vec::new(), next: 0 });
/// The number of those that are only tried out. No file and no message has it.
pub const TRIED: u8 = 252;
const _: () = assert!(*OWN.end() < TRIED);
pub fn is_own(number: u8) -> bool { OWN.contains(&number) || number == TRIED }
/// What a texture nobody told us of yet looks like.
pub const UNKNOWN: Color = [150, 152, 164];

pub fn of(number: u8, color: Color) -> Option<Arc<Material>> {
    let known = KNOWN.read().unwrap_or_else(|e| e.into_inner());
    if number == TRIED { return known.tried.iter().find(|(key, _)| *key == (number, color)).map(|(_, material)| material.clone()); }
    known.all.get(&(number, color)).cloned()
}
/// The recipe behind a paint.
pub fn recipe(paint: Paint) -> Option<Recipe> { of(paint.texture, paint.color).and_then(|material| material.brew().map(|brew| brew.recipe.clone())) }
/// What a recipe looks like, for a picture that no paint is needed for.
pub fn material(recipe: Recipe) -> Arc<Material> { Arc::new(Material::of(Arc::new(Brew::new(recipe)))) }
/// Know a recipe by its paint. Returns whether that stands for it now: not if it is another one's, and not if another recipe
/// has it already. What a paint stands for never changes, for every open drawing, its Undo, and the tiles on the screen go by that.
pub fn learn(paint: Paint, new: Recipe) -> bool {
    if new.paint() != paint { return false; }
    let is = |known: &Material| known.brew().is_some_and(|brew| brew.recipe == new);
    if let Some(known) = of(paint.texture, paint.color) { return is(&known); }
    let made = material(new.clone());
    is(KNOWN.write().unwrap_or_else(|e| e.into_inner()).all.entry((paint.texture, paint.color)).or_insert(made))
}
/// Know a recipe that was made here, and give it a paint that no other one has.
pub fn make(new: Recipe) -> (Recipe, Paint) {
    // As everybody else reads it, who finds its paint from that.
    let mut new = Recipe::from_bytes(&new.to_bytes()).unwrap_or(new);
    loop {
        let paint = new.paint();
        if learn(paint, new.clone()) { return (new, paint); }
        new.salt = new.salt.wrapping_add(1);
    }
}
impl Paint {
    /// What this paint and those that the texture was before and after a change have in common, for one that somebody made.
    pub fn family(&self) -> Option<u32> { of(self.texture, self.color).filter(|_| OWN.contains(&self.texture))?.brew().map(|brew| brew.recipe.family) }
}
/// Whether any recipe of that family is known.
pub fn is_family(family: u32) -> bool {
    KNOWN.read().unwrap_or_else(|e| e.into_inner()).all.values().any(|known| known.brew().is_some_and(|brew| brew.recipe.family == family))
}
/// A paint for a recipe that somebody tries out. The last few of them are known.
pub fn try_out(recipe: Recipe) -> Paint {
    let made = material(recipe);
    let mut known = KNOWN.write().unwrap_or_else(|e| e.into_inner());
    known.next = known.next.wrapping_add(1);
    let [a, b, c, _] = known.next.to_le_bytes();
    if known.tried.len() >= 16 { known.tried.remove(0); }
    known.tried.push(((TRIED, [a, b, c]), made));
    Paint { texture: TRIED, color: [a, b, c] }
}
const _: () = assert!(KNOBS < 32 && LARGEST < BUBBLES);
