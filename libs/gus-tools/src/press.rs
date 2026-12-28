//! What metal type leaves in paper: a letter lies in a dent, with the print of its block round it, and the paper comes up
//! again. Every wall has a sharp edge and moves, so nothing of it blurs: a wall toward the light is in shade, and the one
//! that looks to the light is bright. It lies over a drawing on which the letter is already, and has no color of its own,
//! so that it goes with any paint on any ground.
use super::clay::{ease, mean, Picture};

/// How deep the letter still lies in each of the pictures, which are side by side in one.
pub const DEPTHS: [f32; 6] = [1.0, 0.76, 0.54, 0.34, 0.18, 0.07];
/// How far the block of a letter reaches beyond it to the sides, where the next one stands, and above and below, of the
/// size of its font.
const EDGE: (f32, f32) = (0.035, 0.09);
/// The way of the light over the paper, from the upper left.
const WAY: (f32, f32) = (0.63, 0.77);
/// The color of the shade. The light is white.
const DARK: [f32; 3] = [10.0, 9.0, 6.0];
/// The most pixels that all of the pictures have. A larger letter fills the screen by itself, and leaves no dent.
const MOST: i32 = 1_500_000;

/// How much of each pixel a letter covers, from 0 to `full`, and how large it is on the screen: its own size, and that of
/// its font, in device pixels. `ink` is the part of `levels` that has any: its corner and its size.
pub struct Type<'a> { pub levels: &'a [u8], pub width: usize, pub full: u8, pub ink: [i32; 4], pub size: (i32, i32), pub font: i32 }
impl Type<'_> {
    /// The block of the letter, which is a little larger than what one sees of it: its left, top, right, and bottom side, from
    /// the letter's corner.
    pub fn block(&self) -> [f32; 4] {
        let (rows, [x, y, w, h], font) = (self.levels.len() / self.width, self.ink, self.font as f32);
        let of = |v: i32, size: i32, all: usize| v as f32 * size as f32 / all as f32;
        let (across, down) = (|v| of(v, self.size.0, self.width), |v| of(v, self.size.1, rows));
        [across(x) - font * EDGE.0, down(y) - font * EDGE.1, across(x + w) + font * EDGE.0, down(y + h) + font * EDGE.1]
    }
    /// What the dent takes round the letter.
    pub fn room(&self) -> i32 { (self.font as f32 * 0.115) as i32 + 3 }
    /// The size of one of the pictures, or none for a letter that leaves no dent.
    pub fn cell(&self) -> Option<(i32, i32)> {
        let (w, h) = (self.size.0 + 2 * self.room(), self.size.1 + 2 * self.room());
        (self.size.0 > 0 && self.size.1 > 0 && !self.levels.is_empty() && i64::from(w) * i64::from(h) * DEPTHS.len() as i64 <= i64::from(MOST)).then_some((w, h))
    }
    /// The pictures of the dent, the deepest one first. The point `at` of each is the letter's upper left corner.
    pub fn press(&self) -> Option<Picture> {
        let ((w, h), room, font) = (self.cell()?, self.room(), self.font as f32);
        let (wide, tall) = (w as usize, h as usize);
        let rows = self.levels.len() / self.width;
        let mut letter = vec![0u8; wide * tall];
        for y in 0..self.size.1 { for x in 0..self.size.0 {
            let from = (y as usize * rows / self.size.1 as usize) * self.width + x as usize * self.width / self.size.0 as usize;
            letter[(y + room) as usize * wide + (x + room) as usize] = (u32::from(self.levels[from]) * 255 / u32::from(self.full)) as u8;
        } }
        let deep = font * 0.034;
        let walls = [sweep(&letter, wide, deep, -1.0), sweep(&letter, wide, deep, 1.0)];
        let mut hollow = letter.clone();
        let half = ((font * 0.045) as usize).max(1);
        for _ in 0..2 { mean(&mut hollow, wide, tall, 1, wide, half); mean(&mut hollow, tall, wide, wide, 1, half); }
        // The block of a small letter leaves less.
        // Its walls are lighter than ink, so that they never make the letter look bold.
        let (round, strong) = (font * 0.035, 0.75 + 0.25 * ease(40.0, 120.0, font));
        let wall = 0.24 + 0.12 * ease(40.0, 120.0, font);
        let [left, top, right, bottom] = self.block();
        let (half, middle) = (((right - left) * 0.5, (bottom - top) * 0.5), ((left + right) * 0.5 + room as f32, (top + bottom) * 0.5 + room as f32));
        let block = |x: f32, y: f32| {
            let (x, y) = ((x - middle.0).abs() - half.0 + round, (y - middle.1).abs() - half.1 + round);
            let far = if x > 0.0 && y > 0.0 { (x * x + y * y).sqrt() } else { x.max(y) } - round;
            (0.5 - far).clamp(0.0, 1.0)
        };
        let mut all = Picture::new(w * DEPTHS.len() as i32, h, (room, room));
        for (n, depth) in DEPTHS.into_iter().enumerate() {
            // While the block still stands on the paper, it keeps the light from it.
            let stands = if n == 0 { 0.16 } else { 0.115 * depth };
            let (sharp, thick) = ((depth * 1.6).min(1.0) * strong, (font * 0.02 * depth).max(0.5));
            let (shade, bright) = (walls[0].at(deep * depth), walls[1].at(deep * depth));
            // The wet ink shines along the wall that looks to the light.
            let by = ((WAY.0 * deep * 0.7 * depth) as usize, (WAY.1 * deep * 0.7 * depth) as usize);
            let pixel = |ink: u8, beyond: u8, [shade, bright, hollow]: [u8; 3], (whole, moved): (f32, f32)| {
                let of = |v: u8| f32::from(v) / 255.0;
                let (bare, ink) = (1.0 - of(ink), of(ink));
                let bright = 0.9 * (of(bright) - ink).max(0.0) * sharp * bare;
                let shine = 0.45 * (ink - of(beyond)).max(0.0) * ink * depth;
                let print = (stands * whole + 0.24 * (whole - moved).max(0.0) * depth) * strong * bare * (1.0 - bright);
                let dark = (wall * (of(shade) - ink).max(0.0) * sharp + 0.10 * of(hollow) * depth) * bare + 0.10 * ink * depth + print;
                let light = (bright + shine + 0.5 * (moved - whole).max(0.0) * depth * strong * bare).min(0.9);
                let dark = dark.min(0.85) * (1.0 - light);
                let alpha = ((dark + light) * 255.0 + 0.5) as u8;
                let [b, g, r] = DARK.map(|d| ((d * dark + 255.0 * light + 0.5) as u8).min(alpha));
                [b, g, r, alpha]
            };
            // Most of it is the bare floor of the block's print, which is the same everywhere.
            let floor = pixel(0, 0, [0; 3], (1.0, 1.0));
            let inner = |v: usize, middle: f32, half: f32| (v as f32 + 0.5 - middle).abs() < half - round - thick - 1.0;
            for y in 0..tall {
                let (row, amid) = (y * wide, inner(y, middle.1, half.1));
                let to = ((y * DEPTHS.len() + n) * wide) * 4;
                for (x, to) in all.pixels[to..to + wide * 4].chunks_exact_mut(4).enumerate() {
                    let i = row + x;
                    let walls = [shade[i], bright[i], hollow[i]];
                    let flat = amid && inner(x, middle.0, half.0);
                    if flat && letter[i] == 0 && walls == [0; 3] { to.copy_from_slice(&floor); continue; }
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let print = if flat { (1.0, 1.0) } else { (block(px, py), block(px - WAY.0 * thick, py - WAY.1 * thick)) };
                    let beyond = if x + by.0 < wide && y + by.1 < tall { letter[i + by.1 * wide + by.0] } else { 0 };
                    to.copy_from_slice(&pixel(letter[i], beyond, walls, print));
                }
            }
        }
        Some(all)
    }
}
/// What a letter covers on its way along the light, by so many whole steps.
struct Sweep(Vec<Vec<u8>>);
impl Sweep {
    /// The same after a way that ends between two steps.
    fn at(&self, long: f32) -> Vec<u8> {
        let step = (long as usize).min(self.0.len() - 2);
        let part = ((long - step as f32).clamp(0.0, 1.0) * 256.0) as u32;
        self.0[step].iter().zip(&self.0[step + 1]).map(|(a, b)| ((u32::from(*a) * (256 - part) + u32::from(*b) * part) >> 8) as u8).collect()
    }
}
fn sweep(letter: &[u8], wide: usize, long: f32, sign: f32) -> Sweep {
    let mut all = vec![letter.to_vec()];
    for step in 1..=long as usize + 1 {
        let by = ((WAY.0 * step as f32).round() as usize + (WAY.1 * step as f32).round() as usize * wide).min(letter.len());
        let mut next = all[step - 1].clone();
        // The cell has room for all of the way, so nothing comes in again at the other side.
        if sign > 0.0 { for (to, from) in next[by..].iter_mut().zip(letter) { *to = (*to).max(*from); } } else { for (to, from) in next.iter_mut().zip(&letter[by..]) { *to = (*to).max(*from); } }
        all.push(next);
    }
    Sweep(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a font leaves empty beside a letter belongs to the next one: no picture of the dent reaches there, nor into the
    /// picture beside it.
    #[test]
    fn a_dent_ends_with_its_letter() {
        let (wide, ink, high) = (60usize, 30usize, 48usize);
        let levels: Vec<u8> = (0..wide * high).map(|i| if i % wide < ink { 16 } else { 0 }).collect();
        let letter = Type { levels: &levels, width: wide, full: 16, ink: [0, 0, ink as i32, high as i32], size: (wide as i32, high as i32), font: 64 };
        let (picture, (cell, _), room) = (letter.press().unwrap(), letter.cell().unwrap(), letter.room());
        for (i, px) in picture.pixels.chunks_exact(4).enumerate() {
            let x = i as i32 % picture.w % cell - room;
            assert!(px[3] == 0 || (-room..ink as i32 + room).contains(&x), "{px:?} at {x}, in picture {}", i as i32 % picture.w / cell);
            assert!(px[..3].iter().all(|v| *v <= px[3]));
        }
    }
}
