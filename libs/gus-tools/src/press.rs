//! What metal type leaves in paper: a letter lies in a dent, with the print of its block round it, and the paper comes up
//! again. Every wall has a sharp edge and moves, so nothing of it blurs: a wall toward the light is in shade, and the one
//! that looks to the light is bright. It lies over a drawing on which the letter is already, and leaves the letter as it is.
//!
//! A dent is a list of rectangles, each of one tone, so it is there in the same frame as its letter. The tones are one
//! small picture that the program holds.
use super::clay::{ease, mix};

/// How deep the letter still lies at each step.
pub const DEPTHS: [f32; 6] = [1.0, 0.76, 0.54, 0.34, 0.18, 0.07];
/// How far the block of a letter reaches beyond it to the sides, where the next one stands, and above and below, of the
/// size of its font.
const EDGE: (f32, f32) = (0.035, 0.09);
/// The way of the light over the paper, from the upper left.
const WAY: (f32, f32) = (0.63, 0.77);
/// The most pixels that a dent has. A larger letter fills the screen by itself, and leaves none.
const MOST: i64 = 250_000;
/// How many tones of shade there are, and as many of light, and how large the field of each is in their picture.
const TONES: usize = 16;
const FIELD: (usize, usize) = (32, 8);
/// The size of the picture of the tones.
pub const PALETTE: (usize, usize) = (2 * FIELD.0, TONES * FIELD.1);

/// How much a tone covers, of 255. The weak ones lie closer together, as an eye tells those apart best.
const fn cover(n: usize) -> usize { (n * (22 + 2 * n) * 255 + 500) / 1000 }
/// The tone that covers so much, of 1: below 0 for shade, above 0 for light, and 0 for nothing.
fn tone(cover: f32) -> i8 {
    let n = (((22.0f32 * 22.0 + 8000.0 * cover.abs()).sqrt() - 22.0) / 4.0 + 0.5).min(TONES as f32) as i8;
    if cover < 0.0 { -n } else { n }
}
/// The picture of the tones, each pixel with how much it covers: the shade on the left, nearly black, and the light on the
/// right, white.
pub static TABLE: [u8; PALETTE.0 * PALETTE.1 * 4] = table();
const fn table() -> [u8; PALETTE.0 * PALETTE.1 * 4] {
    let (mut all, mut i) = ([0; PALETTE.0 * PALETTE.1 * 4], 0);
    while i < all.len() {
        let (x, y) = (i / 4 % PALETTE.0, i / 4 / PALETTE.0);
        let color = if i % 4 == 3 || x >= FIELD.0 { 255 } else { 8 };
        all[i] = (cover(y / FIELD.1 + 1) * color / 255) as u8;
        i += 1;
    }
    all
}

/// A rectangle of one tone, from the letter's upper left corner. It is never larger than the field of its tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark { pub x: i32, pub y: i32, pub w: i32, pub h: i32, tone: i8 }
impl Mark {
    /// Where its tone is in the picture of the tones.
    pub fn field(&self) -> (i32, i32) { (if self.tone < 0 { 0 } else { FIELD.0 as i32 }, (i32::from(self.tone).abs() - 1) * FIELD.1 as i32) }
}

/// How much of each pixel a letter covers, from 0 to `full`, and how large it is on the screen: its own size, and that of
/// its font, in device pixels. `ink` is the part of `levels` that has any: its corner and its size. `bright` is how bright the
/// letter's color is, from 0 to 1. Whoever wants to read it has chosen another ground, so it says what that is like.
pub struct Type<'a> { pub levels: &'a [u8], pub width: usize, pub full: u8, pub ink: [i32; 4], pub size: (i32, i32), pub font: i32, pub bright: f32 }
impl Type<'_> {
    /// How many device pixels are worked out as one: two where the letter's own pixels are that wide too, which takes a quarter
    /// of the time. The measures of a dent are in these.
    fn grain(&self) -> i32 { if [(self.size.0, self.width), (self.size.1, self.levels.len() / self.width)].iter().all(|(size, of)| size % (2 * *of as i32) == 0) { 2 } else { 1 } }
    /// The block of the letter, which is a little larger than what one sees of it: its left, top, right, and bottom side, from
    /// the letter's corner.
    fn block(&self, grain: f32) -> [i32; 4] {
        let (rows, [x, y, w, h], font) = (self.levels.len() / self.width, self.ink, self.font as f32);
        let of = |v: i32, size: i32, all: usize| v as f32 * size as f32 / all as f32;
        let (across, down) = (|v| of(v, self.size.0, self.width), |v| of(v, self.size.1, rows));
        // The dark edge has room beside a small letter too. On the right stands the caret.
        let (side, above) = (font * EDGE.0, font * EDGE.1);
        [across(x) - side - 1.5, down(y) - above, across(x + w) + side, down(y + h) + above].map(|v| (v / grain).round() as i32)
    }
    /// How far the dent may reach beyond the letter.
    pub fn room(&self) -> i32 { (self.font as f32 * 0.0625) as i32 * 2 + 4 }
    /// Whether it leaves a dent.
    fn leaves(&self) -> bool {
        let (w, h) = (self.size.0 + 2 * self.room(), self.size.1 + 2 * self.room());
        self.size.0 > 0 && self.size.1 > 0 && !self.levels.is_empty() && i64::from(w) * i64::from(h) <= MOST
    }
    /// The dent at one of the steps of `DEPTHS`. None of it lies on another part of it.
    pub fn press(&self, step: usize) -> Vec<Mark> {
        if !self.leaves() { return Vec::new(); }
        let (grain, font, depth) = (self.grain(), self.font as f32, DEPTHS[step]);
        let (room, size) = (self.room() / grain, (self.size.0 / grain, self.size.1 / grain));
        let (wide, tall) = ((size.0 + 2 * room) as usize, (size.1 + 2 * room) as usize);
        let rows = self.levels.len() / self.width;
        // The letter as it is on the screen.
        let mut letter = vec![0u8; wide * tall];
        let from: Vec<usize> = (0..size.0 as usize).map(|x| x * self.width / size.0 as usize).collect();
        for y in 0..size.1 as usize {
            let row = &self.levels[y * rows / size.1 as usize * self.width..][..self.width];
            for (to, x) in letter[(y + room as usize) * wide + room as usize..].iter_mut().zip(&from) { *to = row[*x]; }
        }

        // On a light ground the shade does most of it, and on a dark one the light. What is like the ink stays weak right at
        // the letter, or that would look bolder or outlined.
        let (dark, large) = (ease(0.35, 0.75, self.bright), ease(40.0, 120.0, font));
        let hard = (depth * 1.25).min(1.0);
        let on = |light: f32, black: f32| mix(light, black, dark) * hard;
        let floor = on(mix(-0.075, -0.12, large), -0.34);
        // The left side of the block stands between two letters, and gets more light than the upper one.
        let (shaded, beside, lit) = (on(-0.52, -0.72), on(mix(-0.34, -0.46, large), -0.62), on(0.95, 0.46 * depth));
        // The lip of the paper round the block, which slopes the other way. The right one would show beyond the caret.
        let (near, far) = (on(0.0, 0.16), on(-0.24, 0.0));
        let walls = (on(mix(-0.075, -0.36, large), -0.70), on(0.95, 0.34));
        let whole = |v: f32| (v + 0.5) as i32;
        let long = |v: f32| whole(v / grain as f32);
        let (deep, thick) = (long((font * 0.034).max(1.6) * depth), long((font * 0.022).max(2.0) * depth.max(0.5)));
        let lip = long((font * 0.010).max(1.0) * depth);

        let [left, top, right, bottom] = self.block(grain as f32).map(|v| v + room);
        let round = long(font * 0.035);
        // The part of a row that is within the block, whose corners are round.
        let span = |y: i32| -> (i32, i32) {
            if y < top || y >= bottom { return (0, 0); }
            let up = (round - (y - top).min(bottom - 1 - y)).max(0) as f32 - 0.5;
            let inset = if up > 0.0 { whole(round as f32 - (round as f32 * round as f32 - up * up).max(0.0).sqrt()) } else { 0 };
            (left + inset, right - inset)
        };
        let within = |(from, to): (i32, i32), x: i32| from <= x && x < to;
        // The way to each part of a wall, in whole pixels, and whether that is its nearer half. No line of a letter is so thin that a
        // deep wall misses it between two of them.
        let ways: Vec<(usize, usize, bool)> = (1..=deep).rev().step_by(if deep > 5 { 2 } else { 1 }).map(|n| (whole(WAY.0 * n as f32) as usize, whole(WAY.1 * n as f32) as usize, 2 * n <= deep + 1)).collect();

        let mut all: Vec<Mark> = Vec::new();
        let (mut above, mut row) = (Vec::<usize>::new(), Vec::<usize>::new());
        let (mut shade, mut light, mut line) = (vec![0u8; wide], vec![0u8; wide], vec![0i8; wide]);
        let full = i32::from(self.full);
        let flat = tone(floor);
        for y in 0..tall {
            shade.fill(0);
            light.fill(0);
            for &(dx, dy, near) in &ways {
                let of = |v: u8| if near { v } else { (u16::from(v) * 5 / 8) as u8 };
                if y + dy < tall { for (to, v) in shade.iter_mut().zip(&letter[(y + dy) * wide + dx..(y + dy + 1) * wide]) { *to = (*to).max(of(*v)); } }
                if y >= dy { for (to, v) in light[dx..].iter_mut().zip(&letter[(y - dy) * wide..]) { *to = (*to).max(of(*v)); } }
            }
            let ink = &letter[y * wide..][..wide];
            let y = y as i32;
            let [here, before, after, lower, upper] = [0, -thick, thick, lip, -lip].map(|by| span(y + by));
            for (i, to) in line.iter_mut().enumerate() {
                let x = i as i32;
                let bare = full - i32::from(ink[i]);
                if bare == 0 { *to = 0; continue; }
                // Most of it is the bare floor.
                let inner = within(here, x) && within(before, x - thick) && within(after, x + thick);
                if inner && bare == full && shade[i] == 0 && light[i] == 0 { *to = flat; continue; }
                let mut v = if within(here, x) {
                    if y < top + thick { shaded } else if !within(before, x - thick) { beside } else if !within(after, x + thick) { lit } else { floor }
                } else if within(lower, x + lip) { near } else if y >= bottom && within(upper, x) { far } else { 0.0 };
                let (s, l) = (f32::from(shade[i]) / full as f32, f32::from(light[i]) / full as f32);
                if s > 0.0 && s >= l { v = v.min(walls.0 * s + floor * (1.0 - s)); } else if l > 0.0 { v = v.max(walls.1 * l + floor * (1.0 - l)); }
                *to = tone(v * bare as f32 / full as f32);
            }
            // Rows are mostly like the one above, so most of them only make its rectangles higher.
            std::mem::swap(&mut above, &mut row);
            row.clear();
            let (mut x, mut last) = (0, above.iter().peekable());
            while x < wide {
                let (from, v) = (x, line[x]);
                while x < wide && line[x] == v { x += 1; }
                if v == 0 { continue; }
                while last.next_if(|n| all[**n].x < from as i32).is_some() {}
                match last.peek().map(|n| **n).filter(|n| (all[*n].x, all[*n].w, all[*n].tone) == (from as i32, (x - from) as i32, v)) {
                    Some(n) => { all[n].h += 1; row.push(n); }
                    None => { row.push(all.len()); all.push(Mark { x: from as i32, y, w: (x - from) as i32, h: 1, tone: v }); }
                }
            }
        }
        let large = |m: Mark| Mark { x: (m.x - room) * grain, y: (m.y - room) * grain, w: m.w * grain, h: m.h * grain, ..m };
        all.into_iter().map(large).flat_map(|m| (0..m.h).step_by(FIELD.1).flat_map(move |y| (0..m.w).step_by(FIELD.0).map(move |x| {
            Mark { x: m.x + x, y: m.y + y, w: (m.w - x).min(FIELD.0 as i32), h: (m.h - y).min(FIELD.1 as i32), tone: m.tone }
        }))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No step of a dent covers what the letter covers whole, so that is in its full color from the first frame on, nor what a
    /// font leaves empty beside a letter, which belongs to the next one.
    #[test]
    fn a_dent_ends_with_its_letter_and_leaves_it_as_it_is() {
        let (wide, ink, high) = (60usize, 30usize, 48usize);
        let levels: Vec<u8> = (0..wide * high).map(|i| if i % wide < ink { 16 } else { 0 }).collect();
        for bright in [0.0, 1.0] {
            let letter = Type { levels: &levels, width: wide, full: 16, ink: [0, 0, ink as i32, high as i32], size: (wide as i32, high as i32), font: 64, bright };
            let room = letter.room();
            for step in 0..DEPTHS.len() {
                let marks = letter.press(step);
                assert!(marks.len() > 4);
                for m in marks {
                    assert!(m.x >= ink as i32 || m.x + m.w <= 0 || m.y >= high as i32 || m.y + m.h <= 0, "{m:?} lies on the letter at step {step}");
                    assert!(m.x >= -room && m.x + m.w <= ink as i32 + room && m.y >= -room && m.y + m.h <= high as i32 + room, "{m:?} at step {step}");
                    assert!(m.tone != 0 && m.w <= FIELD.0 as i32 && m.h <= FIELD.1 as i32);
                }
            }
        }
    }
}
