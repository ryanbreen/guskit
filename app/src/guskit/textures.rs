//! The textures that a tool can paint with in place of a plain color. A still texture's pixel is an
//! integer function of the texture, the color chosen, and the place on the canvas, and of nothing
//! else: every side of a shared drawing computes the same bytes, and strokes side by side join
//! without a seam. What moves (`Texture::material`) is painted in its base color, and
//! `super::materials` says how it looks from one moment to the next.
use super::{brew, materials, Color, Vec};
use core::ops::Range;
use std::sync::Mutex;

/// The textures in the order the panel shows them. A texture's number, which a session and a saved
/// drawing carry, is its place here: a new one goes at the end.
pub const TEXTURES: [Texture; 12] = [
    Texture { name: "Plain", look: Look::Still(|_, _, c| c) },
    Texture { name: "Crayon", look: Look::Grain(crayon) },
    Texture { name: "Chalk", look: Look::Grain(chalk) },
    Texture { name: "Spray paint", look: Look::Spray(spray) },
    Texture { name: "Bricks", look: Look::Still(bricks) },
    Texture { name: "Stripes", look: Look::Still(stripes) },
    Texture { name: "Dots", look: Look::Still(dots) },
    Texture { name: "Grass", look: Look::Still(grass) },
    Texture { name: "Wood", look: Look::Still(wood) },
    Texture { name: "Lava", look: Look::Moves(materials::LAVA) },
    Texture { name: "Slime", look: Look::Moves(materials::SLIME) },
    Texture { name: "Night sky", look: Look::Night },
];
/// The numbers of slime and the night sky.
pub const SLIME: u8 = 10;
pub const NIGHT: u8 = 11;
const PLAIN: u8 = 0;

pub struct Texture { pub name: &'static str, look: Look }
type Shade = fn(i32, i32, Color) -> Color;
enum Look {
    /// It covers what it paints.
    Still(Shade),
    /// A stroke of it leaves specks of the paper bare; an area filled with it has none.
    Grain(Shade),
    /// Grain that also thins out toward the edge of a wider brush.
    Spray(Shade),
    /// A number in `materials::MATERIALS`.
    Moves(u8),
    /// Stars, which show from far off, too (`night`).
    Night,
}

/// What a tool paints with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint { pub texture: u8, pub color: Color }
impl Paint {
    pub fn plain(color: Color) -> Self { Self { texture: PLAIN, color } }
    /// The paint that leaves such a material in such a color.
    pub fn moving(material: u8, color: Color) -> Option<Self> {
        if brew::is_own(material) { return Some(Self { texture: material, color }); }
        (0..TEXTURES.len() as u8).map(|texture| Self { texture, color }).find(|paint| material != 0 && paint.material() == material)
    }
    pub fn is_plain(&self) -> bool { self.texture == PLAIN }
    /// Whether somebody made the texture (`super::recipe`). Its color is then a part of its name.
    pub fn is_own(&self) -> bool { brew::is_own(self.texture) }
    /// Whether another color would show: lava has its own, and one that somebody made has those of its recipe.
    pub fn takes_color(&self) -> bool { !self.is_own() && (self.material() == 0 || materials::held(self.material(), [0; 3]) == [0; 3]) }
    /// Its color for the eye.
    pub fn color(&self) -> Color { materials::base(self.material(), self.color) }
    fn look(&self) -> &'static Look { &TEXTURES[usize::from(self.texture).min(TEXTURES.len() - 1)].look }
    /// The material it leaves on the canvas; 0 for one that does not move.
    pub fn material(&self) -> u8 { if self.is_own() { self.texture } else if let Look::Moves(material) = self.look() { *material } else { 0 } }
    /// An area filled with it as `Canvas::seen` finds it.
    pub fn seen(&self) -> (Self, u8) { let material = self.material(); (if material == 0 { *self } else { Self::plain(self.fill(0, 0)) }, material) }
    /// The one color of an area filled with it, unless that differs from place to place.
    pub fn solid(&self) -> Option<Color> { if self.is_own() { return Some(self.color); } (self.is_plain() || self.material() != 0).then(|| self.fill(0, 0)) }
    /// Whether a line of it thins out toward its edge, so that a pixel shows by its distance (`shows`).
    pub fn thins(&self) -> bool { !self.is_own() && matches!(self.look(), Look::Spray(_)) }
    /// How far from its path a line of that width reaches, doubled.
    pub fn reach(&self, width: i32) -> i32 { if self.thins() { 2 * width + 2 } else { width } }
    /// Whether a line of it leaves specks of the paper bare.
    pub fn leaves_specks(&self) -> bool { !self.is_own() && matches!(self.look(), Look::Grain(_) | Look::Spray(_)) }
    /// Whether it leaves the paper bare at `(x, y)`, however wide the line is.
    pub fn leaves(&self, x: i32, y: i32) -> bool { self.leaves_specks() && bare(x, y) }
    /// The pixel at `(x, y)` of an area filled with it.
    pub fn fill(&self, x: i32, y: i32) -> Color {
        if self.is_own() { return self.color; }
        match self.look() {
            Look::Still(shade) => shade(x, y, self.color),
            Look::Grain(shade) | Look::Spray(shade) => if bare(x, y) { tint(self.color, 150) } else { shade(x, y, self.color) },
            Look::Moves(material) => materials::held(*material, self.color),
            Look::Night => night((x, y), 0, self.color, FULL),
        }
    }
    /// The pixel for the square of 2 to the power of `far` pixels a side whose first one is at `(x, y)`. All but the stars are
    /// looked at there alone.
    pub fn from_afar(&self, x: i32, y: i32, far: u8) -> Color { if self.goes_far() { night((x, y), far, self.color, FULL) } else { self.fill(x, y) } }
    /// Whether it is more than one color from however far off.
    pub fn goes_far(&self) -> bool { !self.is_own() && matches!(self.look(), Look::Night) }
    /// The color of an area filled with it that is seen from so far off that no pattern shows: the mean of it all.
    pub fn mean(&self) -> Color {
        /// Of the paints that were asked for, which are a few.
        static KNOWN: Mutex<Vec<(Paint, Color)>> = Mutex::new(Vec::new());
        if self.is_own() { return self.color(); }
        if let Some(color) = self.solid() { return color; }
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, color)) = known.iter().find(|(paint, _)| paint == self) { return *color; }
        const SIDE: i32 = 120;
        let mut sum = [0u32; 3];
        for y in 0..SIDE { for x in 0..SIDE { for (all, one) in sum.iter_mut().zip(self.fill(x, y)) { *all += u32::from(one); } } }
        let color = sum.map(|all| (all / (SIDE * SIDE) as u32) as u8);
        if known.len() >= 256 { known.clear(); }
        known.push((*self, color));
        color
    }
    /// Whether a line of that width that thins out shows at `(x, y)`, `far` the square of its distance
    /// from the path, doubled: it is solid in the middle, and down to a stray drop at the edge.
    pub fn shows(&self, x: i32, y: i32, far: i64, width: i32) -> bool {
        let (core, reach) = (i64::from(width).pow(2), i64::from(self.reach(width)).pow(2));
        if far <= core { return !bare(x, y); }
        let part = (reach - far) * 256 / (reach - core).max(1);
        i64::from(hash(x, y, 31) & 255) * 256 < part * part
    }
}
/// The color of the outline round an area filled with `paint`: a darker shade of it, or on a color
/// with no room below it a lighter one.
pub fn edge(paint: Paint) -> Color {
    deep(materials::base(paint.material(), paint.color), 116)
}

/// A well-mixed number for a place.
pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}
/// Smooth noise of 0 to 255 whose bumps are about `w` by `h` pixels.
fn noise(x: i32, y: i32, size: (i32, i32), seed: u32) -> i32 { noise_on(x, y, size, seed, |i, j| (i, j)) }
/// The same on a tile that repeats: `fold` finds the cell on it that lies at another one's place.
pub fn noise_on(x: i32, y: i32, (w, h): (i32, i32), seed: u32, fold: impl Fn(i32, i32) -> (i32, i32)) -> i32 {
    let (cx, cy) = (x.div_euclid(w), y.div_euclid(h));
    let ease = |part: i32, of: i32| { let t = part * 256 / of; t * t / 256 * (768 - 2 * t) / 256 };
    let (tx, ty) = (ease(x.rem_euclid(w), w), ease(y.rem_euclid(h), h));
    let at = |i: i32, j: i32| {
        let (i, j) = fold(cx + i, cy + j);
        (hash(i, j, seed) & 255) as i32
    };
    let row = |j: i32| at(0, j) * (256 - tx) + at(1, j) * tx;
    (row(0) * (256 - ty) + row(1) * ty) >> 16
}

fn mix(c: Color, to: u8, part: i32) -> Color {
    c.map(|v| (i32::from(v) + (i32::from(to) - i32::from(v)) * part / 256) as u8)
}
/// Lighter by `part` of 256 of the way to white.
pub fn tint(c: Color, part: i32) -> Color { mix(c, 255, part) }
/// Darker by `part` of 256 of the way to black.
pub fn shadow(c: Color, part: i32) -> Color { mix(c, 0, part) }
fn luma([r, g, b]: Color) -> i32 { (i32::from(r) * 77 + i32::from(g) * 150 + i32::from(b) * 29) / 256 }
/// A darker shade, or on a color with no room below it a lighter one.
fn deep(c: Color, part: i32) -> Color { if luma(c) < 56 { tint(c, part * 3 / 4) } else { shadow(c, part) } }
/// A lighter shade, or on a color with no room above it a darker one.
fn pale(c: Color, part: i32) -> Color { if luma(c) > 224 { shadow(c, part * 2 / 5) } else { tint(c, part) } }

/// The specks that a stroke leaves bare: never two side by side, so that a fill beside a stroke
/// cannot leak through it.
fn bare(x: i32, y: i32) -> bool {
    let h = hash(x, y, 7);
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(dx, dy)| hash(x + dx, y + dy, 7) < h) && noise(x + y, y - x, (17, 3), 11) + noise(x, y, (3, 3), 12) / 2 < 170
}

/// Wax over rough paper, in strokes that lean.
fn crayon(x: i32, y: i32, c: Color) -> Color {
    let streak = noise(x + y, y - x, (19, 3), 13);
    let tooth = noise(x, y, (3, 2), 17);
    match streak * 3 + tooth {
        ..=230 => pale(c, 78),
        231..=330 => pale(c, 36),
        690.. => deep(c, 44),
        _ => c,
    }
}
/// Soft and dusty: grains of three strengths of the color.
fn chalk(x: i32, y: i32, c: Color) -> Color {
    let cloud = noise(x, y, (13, 6), 19);
    let grain = (hash(x, y, 23) & 255) as i32;
    match cloud * 2 + grain {
        ..=240 => pale(c, 150),
        241..=330 => pale(c, 104),
        331..=430 => pale(c, 54),
        _ => c,
    }
}
/// Fine drops, some of them darker.
fn spray(x: i32, y: i32, c: Color) -> Color {
    match hash(x, y, 29) & 255 {
        0..=43 => pale(c, 70),
        44..=66 => deep(c, 48),
        _ => c,
    }
}
/// Courses of bricks, each half a brick on from the one below it, in pale mortar.
fn bricks(x: i32, y: i32, c: Color) -> Color {
    const W: i32 = 20;
    const H: i32 = 10;
    let (course, v) = (y.div_euclid(H), y.rem_euclid(H));
    let along = x + course.rem_euclid(2) * W / 2;
    let (brick, u) = (along.div_euclid(W), along.rem_euclid(W));
    if v >= H - 2 || u >= W - 2 { return pale(c, 168); }
    let face = match hash(brick, course, 37) % 5 { 0 => deep(c, 40), 1 => pale(c, 34), _ => c };
    if v == H - 3 || u == W - 3 { deep(face, 60) }
    else if v == 0 { pale(face, 56) }
    else if hash(x, y, 41) % 11 == 0 { deep(face, 26) }
    else { face }
}
/// Slanted bands, as on a candy cane.
fn stripes(x: i32, y: i32, c: Color) -> Color { if (x + y).rem_euclid(16) < 8 { c } else { pale(c, 150) } }
/// Round spots in staggered rows.
fn dots(x: i32, y: i32, c: Color) -> Color {
    let row = y.div_euclid(8);
    let (u, v) = ((x + row.rem_euclid(2) * 8).rem_euclid(16) * 2 - 15, y.rem_euclid(8) * 2 - 7);
    if u * u + v * v <= 46 { pale(c, 176) } else { c }
}
/// Blades that lean each their own way, the near ones over the far ones.
fn grass(x: i32, y: i32, c: Color) -> Color {
    // A blade stands on every fourth column of every sixth row, give or take, and is at most 17 high.
    let row = y.div_euclid(6);
    for j in (row..=row + 3).rev() {
        let column = x.div_euclid(4);
        for i in column - 2..=column + 2 {
            let h = hash(i, j, 43) as i32;
            let (root, foot) = (i * 4 + (h & 3), j * 6 + (h >> 2 & 7));
            let (tall, lean) = (9 + (h >> 5 & 7), (h >> 8 & 15) - 7);
            let up = foot - y;
            if !(0..=tall).contains(&up) { continue; }
            // It bends more toward its tip, where it is one pixel wide.
            let at = root + lean * up * up / (tall * tall);
            let wide = if up * 3 < tall * 2 { 2 } else { 1 };
            if !(at..at + wide).contains(&x) { continue; }
            let tone = (h >> 12 & 3) * 14;
            return if up * 4 > tall * 3 { pale(c, 92 + tone) } else if up * 2 > tall { pale(c, 28 + tone) } else if up * 5 > tall { c } else { deep(c, 44) };
        }
    }
    deep(c, 92)
}
/// Boards with a grain that runs along them and parts round a knot.
fn wood(x: i32, y: i32, c: Color) -> Color {
    const BOARD: i32 = 24;
    let (board, v) = (y.div_euclid(BOARD), y.rem_euclid(BOARD));
    let along = x + (hash(board, 0, 47) & 127) as i32;
    // Each board ends somewhere along its row.
    let (length, end) = (120, along.rem_euclid(120));
    if v == BOARD - 1 || end == length - 1 { return deep(c, 132); }
    if v == 0 { return pale(c, 48); }
    let plank = hash(board, along.div_euclid(length), 53) as i32;
    // The grain lies round the knot as rings, far longer than they are wide.
    let (kx, ky) = (24 + (plank & 63), 6 + (plank >> 6 & 7));
    let (dx, dy) = ((end - kx) * 3 / 8, v - ky);
    let away = isqrt(dx * dx + dy * dy);
    if away <= 1 { return deep(c, 128); }
    let ring = (away * 11 + v * 7 + noise(along, y, (26, 9), 59) / 4 + noise(along, y, (7, 2), 61) / 12).rem_euclid(44);
    // One board in two is a little darker.
    match ring { 0..=7 => deep(c, 74), 8..=15 => deep(c, 34), 26..=32 => pale(c, 26), 33.. if plank >> 9 & 1 == 1 => deep(c, 16), _ => c }
}

/// All of a star's light, and all of the stars'.
pub const FULL: i32 = 256;
/// The stars by their kinds, from the small ones to those that shine. In each square of so many pixels a side there is one,
/// or in some of them, of 256, none. The sides are multiples of the largest square that a pixel ever stands for.
const STARS: [(i32, u32); 4] = [(24, 128), (72, 190), (136, 205), (456, 180)];
const TINTS: [Color; 7] = [[200, 216, 255], [220, 230, 255], [255; 3], [255, 246, 232], [255, 230, 200], [255, 208, 176], [228, 220, 255]];
struct Star { at: (i32, i32), kind: usize, tint: Color, light: i32, long: i32 }
impl Star {
    /// The one in a square of its kind.
    fn new(kind: usize, i: i32, j: i32) -> Option<Self> {
        let (side, some) = STARS[kind];
        let (h, more) = (hash(i, j, 71 + kind as u32), hash(i, j, 83 + kind as u32));
        if h & 255 >= some { return None; }
        let long = if kind == 3 { 11 + (more >> 24 & 7) as i32 } else { 2 };
        // All of it is in its square.
        let place = |h: u32| long + (h % (side - 2 * long) as u32) as i32;
        let (one, other) = ((more & 255) as i32, (more >> 8 & 255) as i32);
        // Of the small ones few are bright.
        let light = match kind { 0 => 56 + one * other * 180 / 65_025, 1 => 128 + one * 115 / 255, _ => FULL };
        Some(Self { at: (i * side + place(h >> 8), j * side + place(more >> 12)), kind, tint: TINTS[(h >> 5 & 7) as usize % TINTS.len()], light, long })
    }
    /// How far it reaches to the left and up, and to the right and down.
    fn reach(&self) -> (i32, i32) { match self.kind { 0 => (0, 0), 1 => (0, 1), 2 => (1, 2), _ => (self.long, self.long) } }
    /// How much of its light is that far from its place.
    fn at(&self, dx: i32, dy: i32) -> i32 {
        match self.kind {
            0 | 1 => self.light,
            2 => if (0..2).contains(&dx) && (0..2).contains(&dy) { FULL } else { 66 },
            _ => {
                let (far, along) = (dx * dx + dy * dy, dx.abs() + dy.abs());
                let within = |tenths: i32| far * 100 <= (self.long * tenths).pow(2);
                let arm = if dx != 0 && dy != 0 { 0 } else if along * 10 <= self.long * 4 { 230 } else if along * 10 <= self.long * 7 { 159 } else { 84 };
                let glow = if far <= 5 { FULL } else if within(3) { 49 } else if within(4) { 25 } else if within(6) { 12 } else { 0 };
                arm.max(glow)
            }
        }
    }
}
/// The stars of some kinds that touch an area, which is from the first of two places to before the other.
fn stars(kinds: Range<usize>, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> impl Iterator<Item = Star> {
    kinds.flat_map(move |kind| {
        let side = STARS[kind].0;
        (y0.div_euclid(side)..=(y1 - 1).div_euclid(side)).flat_map(move |j| (x0.div_euclid(side)..=(x1 - 1).div_euclid(side)).filter_map(move |i| Star::new(kind, i, j)))
    })
}
/// The pixels of an area on which there is a star.
pub fn starlit(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let mut all: Vec<(i32, i32)> = stars(0..STARS.len(), from, to).flat_map(|star| {
        let (less, more) = star.reach();
        (-less..=more).flat_map(move |dy| (-less..=more).map(move |dx| (dx, dy))).filter(|(dx, dy)| star.at(*dx, *dy) > 0).map(|(dx, dy)| (star.at.0 + dx, star.at.1 + dy)).collect::<Vec<_>>()
    }).filter(|(x, y)| (from.0..to.0).contains(x) && (from.1..to.1).contains(y)).collect();
    all.sort_unstable();
    all.dedup();
    all
}
/// The mean color of a square of the night, 2 to the power of `far` pixels a side with the first one at `(x, y)`: a color
/// with stars on it, which have so much of their light, of `FULL`.
///
/// A kind whose own squares are smaller than this one is left out: one of its stars is less than half a step of a color here,
/// and so are all of them together. So at most four stars of a kind are looked for, however far off that is.
pub fn night((x, y): (i32, i32), far: u8, c: Color, light: i32) -> Color {
    let side = 1 << far;
    let large = STARS.iter().position(|(apart, _)| *apart >= side).unwrap_or(STARS.len());
    if large == STARS.len() { return c; }
    // On a light color white stars would not show.
    let dark = (luma(c) > 176).then(|| shadow(c, 200));
    let mut more = [0i32; 3];
    for star in stars(large..STARS.len(), (x, y), (x.saturating_add(side), y.saturating_add(side))) {
        let ((less, reach), (sx, sy)) = (star.reach(), star.at);
        let along = |from: i32, at: i32| from.max(at - less)..(from + side).min(at + reach + 1);
        let lit: i32 = along(y, sy).map(|j| along(x, sx).map(|i| star.at(i - sx, j - sy)).sum::<i32>()).sum::<i32>() * light / FULL;
        if lit == 0 { continue; }
        for (k, to) in dark.unwrap_or(star.tint).into_iter().enumerate() { more[k] += (i32::from(to) - i32::from(c[k])) * lit; }
    }
    let all = FULL * side * side;
    core::array::from_fn(|k| (i32::from(c[k]) + (more[k] + all / 2).div_euclid(all)).clamp(0, 255) as u8)
}

pub fn isqrt(n: i32) -> i32 {
    let (mut root, mut bit, mut rest) = (0, 1 << 14, n.max(0));
    while bit > 0 {
        let next = (root << 1 | bit) * bit;
        if next <= rest { rest -= next; root |= bit; }
        bit >>= 1;
    }
    root
}

/// How far round a pixel `guess` looks.
pub const NEAR: i32 = 9;
/// What fills the area round `(x, y)`: the paint of the few that could have left the pixel there
/// that accounts for the most of what is near it. A plain color wins a tie.
pub fn guess((across, down): (Range<i32>, Range<i32>), pixel: impl Fn(i32, i32) -> Color, (x, y): (i32, i32)) -> Paint {
    let near = |at: i32, all: &Range<i32>| (at - NEAR).max(all.start)..(at + NEAR + 1).min(all.end);
    let (columns, rows) = (near(x, &across), near(y, &down));
    let near: Vec<(i32, i32, Color)> = rows.flat_map(|j| columns.clone().map(move |i| (i, j))).map(|(i, j)| (i, j, pixel(i, j))).collect();
    let pressed = pixel(x, y);
    let mut colors: Vec<Color> = near.iter().map(|n| n.2).collect();
    colors.sort_unstable();
    colors.dedup();
    let fits = |paint: &Paint| near.iter().filter(|&&(i, j, c)| paint.fill(i, j) == c).count();
    let mut best = Paint::plain(pressed);
    let mut most = fits(&best);
    for texture in (1..TEXTURES.len() as u8).filter(|&t| Paint { texture: t, color: pressed }.material() == 0) {
        for &color in &colors {
            let paint = Paint { texture, color };
            if paint.fill(x, y) != pressed { continue; }
            let n = fits(&paint);
            if n > most { (best, most) = (paint, n); }
        }
    }
    best
}
