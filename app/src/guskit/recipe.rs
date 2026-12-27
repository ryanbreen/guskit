//! A texture that somebody made: a short list of numbers, each with its bounds, from which every computer draws the same
//! picture at the same place and time (`super::brew`). There is no text in it that anybody runs, and every list of numbers
//! within the bounds is a texture that is safe to look at and to listen to.
//!
//! A recipe never changes. The texture and the color of a paint name it (`Recipe::paint`), and so do a shape, a pixel, a
//! file, and a message, which all have a texture and a color anyway. A texture that somebody changes is another recipe of the
//! same family, and only `Paint::family` says that the two belong together.
use super::{alloc::{string::String, vec::Vec}, textures::{hash, Paint}, Color};

/// The numbers that the textures people make have in a paint. No built-in texture ever gets one of them.
pub const OWN: core::ops::RangeInclusive<u8> = libcollab::wire::OWN;
/// The version of a recipe's bytes. One with a higher number is for a newer Gus Kit.
pub const VERSION: u8 = 1;
/// How many families there are, and how many recipes one can have that a paint tells apart.
const FAMILIES: u32 = 1 << 20;
const TURNS: u32 = (*OWN.end() - *OWN.start() + 1) as u32 * 16;
/// The most bytes of a recipe, of its name, and of the name of whoever made it.
pub const MOST: usize = libcollab::wire::MAX_RECIPE;
pub const NAME: usize = 48;

/// What the numbers of a recipe say, and how many steps each has, from 0 on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Knob { Pattern, Size, Bumps, Shine, Glow, Way, Speed, Extra, Many, Squish, Sound, Deep, Seed }
use Knob::*;
pub const KNOBS: usize = Seed as usize + 1;
const STEPS: [u8; KNOBS] = [9, 5, 5, 5, 4, 4, 5, 4, 3, 5, 7, 5, 255];
impl Knob {
    pub fn steps(self) -> u8 { STEPS[self as usize] }
}
/// The patterns, by the steps of `Knob::Pattern`.
pub mod pattern { pub const PLAIN: u8 = 0; pub const BUBBLES: u8 = 1; pub const CRACKS: u8 = 2; pub const WAVES: u8 = 3; pub const STRIPES: u8 = 4; pub const DOTS: u8 = 5; pub const STARS: u8 = 6; pub const SCALES: u8 = 7; pub const FUR: u8 = 8; }
/// Where it goes of itself, by the steps of `Knob::Way`: it sways on the spot, or flows down, up, or, the last, to the side.
pub mod way { pub const SWAYS: u8 = 0; pub const DOWN: u8 = 1; pub const UP: u8 = 2; }
/// What comes and goes on it, by the steps of `Knob::Extra`; the last is glitter.
pub mod extra { pub const NOTHING: u8 = 0; pub const BUBBLES: u8 = 1; pub const DRIPS: u8 = 2; }

/// The pixels along a side of a tile that somebody drew, and the most colors in one.
pub const SIDE: usize = 64;
pub const COLORS: usize = 16;
/// A tile that somebody drew: a color of a few for each pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn { pub colors: Vec<Color>, pub cells: Vec<u8> }
impl Drawn {
    /// The tile with these pixels, row by row. Of more colors than there is room for, the rare ones become the nearest of the others.
    pub fn new(pixels: &[Color]) -> Option<Self> {
        if pixels.len() != SIDE * SIDE { return None; }
        let mut many: Vec<(usize, Color)> = Vec::new();
        for c in pixels { match many.iter_mut().find(|(_, of)| of == c) { Some(one) => one.0 += 1, None => many.push((1, *c)) } }
        many.sort_by_key(|(n, c)| (core::cmp::Reverse(*n), *c));
        let colors: Vec<Color> = many.iter().take(COLORS).map(|(_, c)| *c).collect();
        let far = |a: Color, b: Color| (0..3).map(|i| (i32::from(a[i]) - i32::from(b[i])).pow(2)).sum::<i32>();
        let near = |c: &Color| (0..colors.len()).min_by_key(|&i| far(colors[i], *c)).unwrap_or(0) as u8;
        let cells = pixels.iter().map(near).collect();
        Some(Self { colors, cells })
    }
    pub fn color(&self, x: usize, y: usize) -> Color { self.colors[usize::from(self.cells[y % SIDE * SIDE + x % SIDE])] }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub name: String,
    /// Who made it, as that one is called in a session.
    pub maker: String,
    /// What it shares with the recipes that it was changed from and into, below `FAMILIES`.
    pub family: u32,
    /// It makes another paint of a recipe whose own is taken.
    pub salt: u8,
    /// The color of the whole, and that of the pattern on it.
    pub colors: [Color; 2],
    knobs: [u8; KNOBS],
    pub drawn: Option<Drawn>,
}
impl Recipe {
    pub fn new(name: &str, colors: [Color; 2], knobs: [u8; KNOBS]) -> Self {
        Self { name: name.into(), maker: String::new(), family: 0, salt: 0, colors, knobs: core::array::from_fn(|i| knobs[i].min(STEPS[i] - 1)), drawn: None }
    }
    pub fn get(&self, knob: Knob) -> u8 { self.knobs[knob as usize] }
    pub fn set(&mut self, knob: Knob, to: u8) { self.knobs[knob as usize] = to.min(knob.steps() - 1); }
    pub fn with(mut self, knob: Knob, to: u8) -> Self { self.set(knob, to); self }
    /// Whether the two look, move, and sound the same, whatever they are called.
    pub fn is_like(&self, other: &Self) -> bool { (self.colors, self.knobs, &self.drawn) == (other.colors, other.knobs, &other.drawn) }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::from([VERSION]);
        b.extend_from_slice(&self.family.to_le_bytes()[..3]);
        b.push(self.salt);
        for text in [&self.name, &self.maker] { let text = short(text); b.push(text.len() as u8); b.extend_from_slice(text.as_bytes()); }
        for c in self.colors { b.extend_from_slice(&c); }
        b.push(KNOBS as u8);
        b.extend_from_slice(&self.knobs);
        match &self.drawn {
            None => b.push(0),
            Some(drawn) => {
                b.push(drawn.colors.len() as u8);
                for c in &drawn.colors { b.extend_from_slice(c); }
                b.extend(drawn.cells.chunks(2).map(|two| two[0] | two[1] << 4));
            }
        }
        b
    }
    /// The recipe of some bytes from anywhere. A number beyond its bounds is brought inside; bytes that are no recipe of this
    /// version give none.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MOST { return None; }
        let mut rest = bytes;
        let mut take = |n: usize| { let (part, more) = rest.split_at_checked(n)?; rest = more; Some(part) };
        let color = |b: &[u8]| -> Color { [b[0], b[1], b[2]] };
        if take(1)? != [VERSION] { return None; }
        let family = take(3)?;
        let family = u32::from_le_bytes([family[0], family[1], family[2], 0]) % FAMILIES;
        let salt = take(1)?[0];
        let mut texts = [String::new(), String::new()];
        for text in &mut texts {
            let long = usize::from(take(1)?[0]);
            let read = core::str::from_utf8(take(long)?).ok()?;
            *text = short(&read.chars().filter(|c| !c.is_control()).collect::<String>()).into();
        }
        let [name, maker] = texts;
        let two = take(6)?;
        let colors = [color(two), color(&two[3..])];
        if usize::from(take(1)?[0]) != KNOBS { return None; }
        let knobs: [u8; KNOBS] = take(KNOBS)?.try_into().ok()?;
        let many = usize::from(take(1)?[0]);
        let drawn = if many == 0 { None } else {
            if many > COLORS { return None; }
            let colors: Vec<Color> = take(many * 3)?.chunks_exact(3).map(color).collect();
            let cells = take(SIDE * SIDE / 2)?.iter().flat_map(|two| [two & 15, two >> 4]).map(|cell| cell.min(many as u8 - 1)).collect();
            Some(Drawn { colors, cells })
        };
        if !rest.is_empty() { return None; }
        Some(Self { name, maker, family, salt, drawn, ..Self::new("", colors, knobs) })
    }
    /// The paint that names it.
    pub fn paint(&self) -> Paint {
        // FNV-1a: it only has to tell the recipes of one family apart.
        let sum = self.to_bytes().iter().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01B3));
        let turn = ((sum ^ sum >> 32) % u64::from(TURNS)) as u32;
        Paint { texture: OWN.start() + (turn / 16) as u8, color: [(self.family >> 12) as u8, (self.family >> 4) as u8, ((self.family & 15) << 4 | turn % 16) as u8] }
    }
    /// The family for something new, by a number that is as good as chance.
    pub fn family_of(chance: u32) -> u32 { hash(chance as i32, (chance >> 7) as i32, 211) % FAMILIES }

    /// How far it flows from one moment to the next, to the right and down, in 128ths of a pixel, an even number of them so
    /// that it is where it began after `materials::LOOP`.
    pub fn flows(&self) -> (i32, i32) {
        if self.get(Way) == way::SWAYS || self.get(Speed) == 0 { return (0, 0); }
        // No place turns from one color to the other and back more than about once in a second: a fine pattern goes slowly.
        let most = if self.drawn.is_some() { 32 } else { self.apart() as i32 * 2 };
        let speed = [0, 16, 32, 64, 96][usize::from(self.get(Speed))].min(most) & !1;
        match self.get(Way) { way::DOWN => (0, speed), way::UP => (0, -speed), _ => (speed, 0) }
    }
    /// How far a pattern's parts are from each other, in pixels.
    pub fn apart(&self) -> f32 { 256.0 / self.across() as f32 }
    /// How many of them there are along the side of a tile.
    pub fn across(&self) -> i32 { [16, 12, 8, 6, 4][usize::from(self.get(Size))] }
    /// Whether nothing of its skin ever changes but where it lies.
    pub fn is_still(&self) -> bool { self.get(Speed) == 0 && (self.get(Glow) == 0 || self.drawn.is_some()) }

    /// A new one by chance, of those that look good: colors that go together, and each number where it does the most.
    pub fn surprise(chance: u32) -> Self {
        let roll = |of: u32, seed: u32| hash(chance as i32, (chance >> 9) as i32, 223 + seed) % of;
        let one = |of: &[u8], seed: u32| of[roll(of.len() as u32, seed) as usize];
        let (a, b) = PAIRS[roll(PAIRS.len() as u32, 0) as usize];
        let colors = if roll(3, 1) == 0 { [hex(b), hex(a)] } else { [hex(a), hex(b)] };
        let what = roll(9, 2) as u8;
        let mut new = Self::new("", colors, [
            what, one(&[1, 2, 2, 3, 3, 4], 3), one(&[1, 2, 3, 3, 4], 4), one(&[1, 2, 3, 3, 4, 4], 5), one(&[0, 0, 0, 1, 2, 3], 6),
            one(&[0, 0, 0, 1, 1, 2, 3], 7), one(&[1, 2, 2, 3, 3], 8), one(&[0, 1, 1, 2, 3, 3], 9), one(&[0, 1, 1, 2], 10),
            one(&[1, 2, 2, 3, 3, 4], 11), one(&[0, 0, 0, 1, 2, 3, 4, 5], 12), one(&[0, 1, 2, 2, 3, 4], 13), roll(255, 14) as u8,
        ]);
        // Fur has no gloss of water, scales are always a little bumpy, and what has no pattern has something on it.
        match what {
            // The tips of the hairs are the bright ones.
            pattern::FUR => { if light(new.colors[0]) > light(new.colors[1]) { new.colors.swap(0, 1); } new.set(Shine, new.get(Shine).min(1)); new.set(Extra, one(&[0, 0, 3], 15)); new.set(Size, new.get(Size).max(2)); new.set(Sound, 3); }
            pattern::SCALES => { new.set(Bumps, new.get(Bumps).max(2)); new.set(Size, new.get(Size).max(2)); }
            pattern::PLAIN => { new.set(Extra, one(&[1, 2, 3], 16)); new.set(Bumps, new.get(Bumps).max(2)); }
            _ => {}
        }
        new
    }
    /// The same with one or two of its numbers a step from where they were, for somebody who looks for something like it.
    pub fn nudged(&self, chance: u32) -> Self {
        let mut new = self.clone();
        for n in 0..2 {
            let h = hash(chance as i32, n, 227);
            let knob = [Size, Bumps, Shine, Speed, Many, Squish][(h % 6) as usize];
            let now = new.get(knob);
            new.set(knob, if h >> 8 & 1 == 0 && now > 0 { now - 1 } else { now + 1 });
        }
        new.set(Seed, (hash(chance as i32, 5, 227) % 255) as u8);
        new
    }
}
/// How bright a color is, about.
fn light(c: Color) -> u32 { 3 * u32::from(c[0]) + 6 * u32::from(c[1]) + u32::from(c[2]) }
/// As much of a name as there is room for.
pub fn short(text: &str) -> &str { let mut end = text.len().min(NAME); while !text.is_char_boundary(end) { end -= 1; } &text[..end] }
pub const fn hex(c: u32) -> Color { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
impl Paint {
    /// What this paint and those that the texture was before and after a change have in common, for one that somebody made.
    pub fn family(&self) -> Option<u32> {
        let [a, b, c] = self.color.map(u32::from);
        OWN.contains(&self.texture).then_some(a << 12 | b << 4 | c >> 4)
    }
}

/// Colors that go together: a body, and what lies on it.
const PAIRS: [(u32, u32); 24] = [
    (0x60E21C, 0xE8FF5A), (0xFF5FA8, 0xFFD23F), (0x7A3FF2, 0x35E0FF), (0x18B8D8, 0xFFF07A), (0xFF7A1A, 0xFFE45C), (0x1F3FBF, 0x6CF5FF),
    (0xE8334A, 0xFFB02E), (0x10A37F, 0xB6FF6B), (0xB84DFF, 0xFF8AD8), (0x2B2B6B, 0xFF5CC8), (0xFFC21F, 0xFF5A36), (0x0E6E63, 0xFFD966),
    (0xF25CDB, 0x7DF9FF), (0x3DA9FC, 0xFFFFFF), (0x8BD450, 0x2F7D32), (0x5B2A86, 0xF7C948), (0xFF8FA3, 0xFFFFFF), (0x2E2A4F, 0x4DF0A0),
    (0xC1440E, 0xFFB347), (0x00B894, 0xFF7BAC), (0x6D4C41, 0xFFCC80), (0x43C6F0, 0x1B4F9C), (0xD7263D, 0x3B1C32), (0x9BE564, 0xF9F871),
];
/// The first ones that the maker offers, the first of them the slime.
pub const FIRST: usize = 12;
pub fn first(n: usize) -> Recipe {
    let (name, a, b, knobs) = [
        ("My slime", 0x5CE01E, 0xE6FF66, [0, 2, 3, 4, 0, 0, 2, 1, 1, 3, 0, 2, 0]),
        ("Unicorn goo", 0xFF6EC0, 0x8AF0FF, [3, 3, 3, 4, 0, 0, 3, 3, 2, 3, 0, 3, 4]),
        ("Hot lava", 0x3A1210, 0xFF6A08, [2, 3, 3, 1, 3, 0, 2, 0, 1, 1, 1, 1, 7]),
        ("Dragon skin", 0x0F9B78, 0xC8F560, [7, 3, 3, 3, 0, 0, 1, 0, 1, 2, 5, 1, 2]),
        ("Galaxy jelly", 0x3B1E9E, 0xFF62D6, [0, 3, 4, 4, 1, 0, 2, 3, 2, 4, 0, 2, 9]),
        ("Monster fur", 0x7B3FF0, 0x4FE3FF, [8, 3, 3, 0, 0, 0, 3, 0, 1, 2, 3, 2, 1]),
        ("Honey", 0xF5A20A, 0xFFE27A, [0, 4, 3, 4, 0, 1, 1, 2, 2, 4, 0, 1, 3]),
        ("Frog spots", 0x4CC93A, 0x1E7A34, [5, 3, 3, 3, 0, 0, 2, 1, 0, 3, 0, 1, 6]),
        ("Candy goo", 0xFF4F7B, 0xFFF3F6, [4, 3, 2, 4, 0, 1, 2, 0, 1, 3, 0, 3, 0]),
        ("Star jam", 0x2440C8, 0xFFE24A, [6, 3, 2, 3, 2, 0, 2, 3, 0, 3, 0, 3, 5]),
        ("Bubble bath", 0x3CB9F2, 0xE9FBFF, [1, 3, 3, 4, 0, 2, 1, 1, 2, 3, 4, 3, 8]),
        ("Glow cracks", 0x17304F, 0x3CFFC4, [2, 3, 2, 2, 3, 0, 2, 0, 1, 2, 1, 3, 11]),
    ][n % FIRST];
    Recipe::new(name, [hex(a), hex(b)], knobs)
}
