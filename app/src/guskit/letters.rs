//! A text's letters: where each stands, and how much of each pixel of the canvas they cover. The
//! machine that writes a text does this, and sends what comes of it (`libcollab::coverage`), so the
//! others need none of its fonts and get the same picture.
use super::{canvas::textures::Paint, Clip};
use libcollab::{coverage::{self, FULL}, wire::{Area, DrawOp, Id, Words}};
use libfont::{crossings::Crossings, Font, GlyphLayout};
use std::{collections::BTreeMap, sync::Arc};

/// The coverage of one letter, from its place against the pen and the top of its line.
pub struct Glyph { x: i32, y: i32, width: usize, levels: Vec<u8>, ink: [i32; 4] }
impl Glyph {
    /// `None` for one that draws nothing, as a space does, or that the font has no sound outline for.
    fn new(font: &Font, glyph: u16, size: i32) -> Option<Self> {
        let outline = font.glyph_outline(glyph).ok()?;
        let GlyphLayout::Outline { segments, width, height, x_offset, y_offset } = font.layout_glyph(&outline, glyph, size * 64).ok()? else { return None };
        let mut levels = Vec::with_capacity(width * height);
        let mut scan = Crossings::new(segments.len());
        let mut row = vec![0f32; width];
        for y in 0..height {
            row.fill(0.0);
            for sub in 0..8 {
                let (mut winding, mut from) = (0, 0.0);
                for c in scan.scanline(&segments, y, sub) {
                    if winding == 0 { from = c.x; }
                    winding += c.direction;
                    if winding == 0 { cover(&mut row, from, c.x); }
                }
            }
            levels.extend(row.iter().map(|v| (v / 8.0 * f32::from(FULL) + 0.5) as u8).map(|v| v.min(FULL)));
        }
        let ink = (0..levels.len()).filter(|i| levels[*i] > 0).map(|i| Clip::new((i % width) as i32, (i / width) as i32, 1, 1)).reduce(super::union).map_or([0; 4], |r| [r.x, r.y, r.w, r.h]);
        Some(Self { x: x_offset, y: y_offset, width, levels, ink })
    }
}
/// One letter where it stands on the drawing: which one it is, its place, how much of each pixel there it covers, and the part
/// of them that it covers at all.
pub struct Set<'a> { pub name: (usize, u16), pub place: Clip, pub levels: &'a [u8], pub ink: [i32; 4] }
/// Add to each pixel of `row` how much of it lies between `from` and `to`.
fn cover(row: &mut [f32], from: f32, to: f32) {
    let (from, to) = (from.max(0.0), to.min(row.len() as f32));
    if to <= from { return; }
    let (first, last) = (from as usize, (to as usize).min(row.len() - 1));
    if first == last { row[first] += to - from; return; }
    row[first] += first as f32 + 1.0 - from;
    for v in &mut row[first + 1..last] { *v += 1.0; }
    row[last] += to - last as f32;
}

/// The characters of a text in one font and one size, measured once for lines of any length.
pub struct Cast {
    each: Vec<Each>,
    size: i32,
    /// From one line to the next.
    line: i32,
    /// How wide the widest letter is. No line can be shorter.
    pub least: i32,
    pub glyphs: Glyphs,
}
/// A character: the font it is from, of those given, and its glyph; how much nearer to the one before it the pen goes, and how
/// far on from there, in 64ths of a pixel.
struct Each { c: char, from: usize, glyph: u16, kern: i32, wide: i32 }
impl Cast {
    /// Measure `text` in the first of `fonts`, and what that has no letter for in one that does. `glyphs` are the letters
    /// drawn before in these fonts and this size.
    pub fn new(text: &[char], fonts: &[&Font], size: i32, mut glyphs: Glyphs) -> Self {
        let size26 = size * 64;
        let mut last: Option<(usize, u16)> = None;
        let each: Vec<Each> = text.iter().map(|&c| {
            if c == '\n' { last = None; return Each { c, from: 0, glyph: 0, kern: 0, wide: 0 }; }
            let (from, glyph) = fonts.iter().map(|f| f.glyph_index(c)).enumerate().find(|(_, g)| *g != 0).unwrap_or((0, 0));
            let kern = last.filter(|(font, _)| *font == from).map_or(0, |(_, before)| fonts[from].kern26(before, glyph, size26));
            last = Some((from, glyph));
            glyphs.entry((from, glyph)).or_insert_with(|| Glyph::new(fonts[from], glyph, size));
            Each { c, from, glyph, kern, wide: fonts[from].advance26(glyph, size26) }
        }).collect();
        let least = each.iter().filter(|e| !e.c.is_whitespace()).map(|e| (e.wide + 32) >> 6).max().unwrap_or(0).max(1);
        Self { each, size, line: (fonts[0].metrics(size as f32).line_height.ceil() as i32).max(1), least, glyphs }
    }
}
/// What the letters of a text cover, packed: the part of the drawing, and the rows of it in parts for one operation each.
pub struct Ink { pub area: Clip, parts: Vec<(Area, Arc<[u8]>)> }
/// How many bytes the coverage of some operations takes.
#[cfg(test)]
pub fn sent(ops: &[DrawOp]) -> usize { ops.iter().map(|op| match op { DrawOp::Letters { coverage, .. } | DrawOp::Text { coverage, .. } => coverage.len(), _ => 0 }).sum() }
impl Ink {
    /// How many bytes of coverage it has.
    pub fn sent(&self) -> usize { self.parts.iter().map(|part| part.1.len()).sum() }
    /// The operations that paint it. The session gives each its gesture as it leaves.
    pub fn ops(&self, paint: Paint) -> Vec<DrawOp> {
        self.parts.iter().zip(0..).map(|((area, coverage), part)| DrawOp::Letters { gesture: 0, part, paint: paint.into(), area: *area, coverage: coverage.clone() }).collect()
    }
    /// The same for a text that keeps its words, in the place of what the text `of` has, or as a new one.
    pub fn text(&self, paint: Paint, of: Option<Id>, words: Words) -> Vec<DrawOp> {
        let last = self.parts.len().saturating_sub(1);
        let mut words = Some(Arc::new(words));
        self.parts.iter().enumerate().map(|(i, (area, coverage))| DrawOp::Text {
            gesture: 0, part: i as u32, of, paint: paint.into(), words: if i == last { words.take() } else { None }, area: *area, coverage: coverage.clone(),
        }).collect()
    }
}
/// The most rows of a part of a text: a message says how many there are in two bytes.
const ROWS: i32 = 1 << 15;
/// Pack some rows of an area, as parts of at most so many bytes as an operation carries.
fn pack(area: Area, levels: &[u8], parts: &mut Vec<(Area, Vec<u8>)>) {
    let mut coverage = coverage::pack(levels);
    if coverage.len() > coverage::MAX_BYTES && area.h > 1 {
        let h = area.h / 2;
        let (above, below) = levels.split_at((h * area.w) as usize);
        pack(Area { h, ..area }, above, parts);
        return pack(Area::new(area.x, area.y + h, area.w, area.h - h), below, parts);
    }
    match parts.last_mut().filter(|(part, bytes)| bytes.len() + coverage.len() <= coverage::MAX_BYTES && part.h + area.h <= ROWS) {
        Some((part, bytes)) => { part.h += area.h; bytes.append(&mut coverage); }
        None => parts.push((area, coverage)),
    }
}

/// Where the letters of a text stand, from its upper left corner.
pub struct Setting {
    /// Each letter: the font it is from, of those given, its glyph, and its pen.
    letters: Vec<(usize, u16, i32, i32)>,
    /// The caret before each character and after the last: its x, and its line.
    pub carets: Vec<(i32, i32)>,
    /// From one line to the next.
    pub line: i32,
    pub width: i32,
    pub height: i32,
}
impl Setting {
    /// Set a text in lines of at most `room` pixels: one that is longer goes on below, from its last word, or within a word
    /// that is longer than that itself.
    pub fn new(cast: &Cast, room: i32) -> Self {
        let (line, at) = (cast.line, |pen: i32| (pen + 32) >> 6);
        // `goes_on` is whether a letter of this line is there already.
        let (mut pen, mut row, mut width, mut goes_on) = (0, 0, 0, false);
        let (mut letters, mut carets) = (Vec::with_capacity(cast.each.len()), Vec::with_capacity(cast.each.len() + 1));
        // Where this line's last word starts: the character, its letter, and the pen before it.
        let mut word = None;
        while let Some(&Each { c, from, glyph, kern, wide }) = cast.each.get(carets.len()) {
            if c == '\n' {
                carets.push((at(pen), row));
                width = width.max(at(pen));
                (pen, row, goes_on, word) = (0, row + 1, false, None);
                continue;
            }
            let kern = if goes_on { kern } else { 0 };
            let next = pen + kern + wide;
            if at(next) > room && !c.is_whitespace() && goes_on {
                if let Some((first, letter, before)) = word {
                    carets.truncate(first);
                    letters.truncate(letter);
                    pen = before;
                }
                width = width.max(at(pen));
                (pen, row, goes_on, word) = (0, row + 1, false, None);
                continue;
            }
            carets.push((at(pen), row));
            letters.push((from, glyph, at(pen + kern), row * line));
            (pen, goes_on) = (next, true);
            if c.is_whitespace() { word = Some((carets.len(), letters.len(), pen)); }
        }
        carets.push((at(pen), row));
        Self { letters, carets, line, width: width.max(at(pen)).min(room), height: (row + 1) * line }
    }
    /// The place between two characters that is nearest to a point.
    pub fn at(&self, (x, y): (i32, i32)) -> usize {
        let last = self.carets.last().map_or(0, |c| c.1);
        let row = y.div_euclid(self.line).clamp(0, last);
        let near = self.carets.iter().enumerate().filter(|(_, c)| c.1 == row).min_by_key(|(_, c)| (c.0 - x).abs());
        near.map_or(0, |(i, _)| i)
    }
    /// The letter of that number, with their corner at `at`; `None` for one that draws nothing.
    pub fn letter<'a>(&self, number: usize, at: (i32, i32), glyphs: &'a Glyphs) -> Option<Set<'a>> {
        let &(from, glyph, x, y) = self.letters.get(number)?;
        let g = glyphs.get(&(from, glyph))?.as_ref().filter(|g| g.ink[2] > 0)?;
        Some(Set { name: (from, glyph), place: Clip::new(at.0 + x + g.x, at.1 + y + g.y, g.width as i32, (g.levels.len() / g.width) as i32), levels: &g.levels, ink: g.ink })
    }
    /// What the letters cover with their corner at `at`; `None` if that is nothing. No more of it is made than that it takes
    /// more than `most` bytes, for whoever refuses it then.
    pub fn draw(&self, cast: &Cast, at: (i32, i32), most: usize) -> Option<Ink> {
        // The letters of each line, and the rows that they cover.
        let mut lines: Vec<(Vec<(&Glyph, Clip)>, i32, i32)> = Vec::new();
        for of in self.letters.chunk_by(|a, b| a.3 == b.3) {
            let placed: Vec<_> = of.iter().filter_map(|&(from, glyph, x, y)| {
                let g = cast.glyphs.get(&(from, glyph))?.as_ref()?;
                Some((g, Clip::new(at.0 + x + g.x, at.1 + y + g.y, g.width as i32, (g.levels.len() / g.width.max(1)) as i32)))
            }).filter(|(_, r)| !r.is_empty()).collect();
            let Some((top, foot)) = placed.iter().map(|(_, r)| (r.y, r.y + r.h)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { continue };
            lines.push((placed, top, foot));
        }
        let area = lines.iter().flat_map(|line| &line.0).map(|(_, r)| *r).reduce(super::union)?;
        // Some rows at a time, so that a long text takes the memory of a line. A line's letters can reach into those beside it.
        let (mut parts, mut levels, mut first) = (Vec::new(), Vec::new(), 0);
        let high = self.line.max(cast.size);
        for y in (area.y..area.y + area.h).step_by(high as usize) {
            let band = Area::new(area.x, y, area.w, high.min(area.y + area.h - y));
            levels.clear();
            levels.resize((band.w * band.h) as usize, 0u8);
            while lines.get(first).is_some_and(|line| line.2 <= band.y) { first += 1; }
            // No letter is so high that it reaches farther up than this.
            let near = lines[first..].iter().take_while(|line| line.1 < band.y + band.h + 2 * high);
            for (glyph, r) in near.filter(|line| line.1 < band.y + band.h && line.2 > band.y).flat_map(|line| &line.0) {
                for y in r.y.max(band.y)..(r.y + r.h).min(band.y + band.h) {
                    let from = ((y - r.y) * r.w) as usize;
                    let to = ((y - band.y) * band.w + r.x - band.x) as usize;
                    for (to, from) in levels[to..].iter_mut().zip(&glyph.levels[from..]).take(r.w as usize) {
                        // Letters that touch cover together what either leaves.
                        *to += (FULL - *to) * from / FULL;
                    }
                }
            }
            pack(band, &levels, &mut parts);
            if parts.iter().map(|part| part.1.len()).sum::<usize>() > most { break; }
        }
        Some(Ink { area, parts: parts.into_iter().map(|(area, bytes)| (area, bytes.into())).collect() })
    }
}
/// The letters drawn so far in one size, by their font and glyph.
pub type Glyphs = BTreeMap<(usize, u16), Option<Glyph>>;
