//! Where the pixels of a pulled piece go: its lattice, bent, as copies of blocks of the piece.
//!
//! Each square of the lattice is two triangles, which carry the piece's pixels along. For the corners
//! of small blocks of the image this finds how far the pixel there has come, and then grows a rectangle from each
//! block that is left as far as what lies in it came nearly equally far. Where the piece is hardly bent the copies are
//! large, and along its edge as fine as a pixel, so there are few of them and the edge stays clean.
use super::{lattice::{long, Field, V}, piece::Piece, Clip};

/// The side of the blocks looked at.
pub const BLOCK: i32 = 4;
/// How far outside a triangle at the lattice's edge the corner of a block still counts, in pixels: as
/// far as a block reaches.
const PAST: f32 = 6.0;
/// A pixel counts only this far outside.
const HAIR: f32 = 0.3;
/// How far apart what a copy at the piece's edge has in it may have come.
const EDGE: f32 = 0.75;
/// How much farther one of two places that lie on each other came, at a fold.
const LAYERS: f32 = 8.0;
/// More than this between a block's corners is a fold, too.
const FOLD: f32 = 24.0;
/// The copies that a frame aims to stay under, since each takes between one and two microseconds, and how far a
/// pixel inside may lie from where it belongs, at least and at most.
pub const COPIES: usize = 3_500;
const FINE: f32 = 1.0;
const COARSE: f32 = 7.0;
/// Where a block is bent more than it may be, it is strips along the way in which it is bent the least, and those of the
/// blocks beside it go on with them: two inside the piece and four at its edge. How far apart the pixels along one came at
/// most, in each.
const STRIP: (usize, f32) = (2, 3.0);
const RIM: (usize, f32) = (4, 1.5 * EDGE);

/// A copy: the rectangle of the image, and the place of the image it takes its pixels from.
pub type Copy = (Clip, (i32, i32));

/// The least and the most that the pixels of a block have come, across and down, and 1 where each of
/// them must be looked up; the least is more than the most where the lattice does not reach.
type Range = [f32; 5];
const NOTHING: Range = [f32::MAX, f32::MAX, f32::MIN, f32::MIN, 0.0];
/// How far the pixel at a place has come, how well a triangle covers that, and whether another one lies there too that came
/// from elsewhere.
type Place = ([f32; 2], f32, bool);
const NOWHERE: Place = ([0.0; 2], f32::MIN, false);
fn middle(a: Place, b: Place) -> Place { ([(a.0[0] + b.0[0]) / 2.0, (a.0[1] + b.0[1]) / 2.0], 1.0, false) }
fn join(a: Range, b: Range) -> Range { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3]), a[4].max(b[4])] }

/// A triangle of the lattice, as it is bent.
struct Triangle {
    at: [[f32; 2]; 3],
    /// How far each of its corners has come.
    off: [[f32; 2]; 3],
    twice: f32,
    /// How many pixels inside the side across from it each corner's whole share is.
    deep: [f32; 3],
}
fn cross(p: [f32; 2], q: [f32; 2], r: [f32; 2]) -> f32 { (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) }
impl Triangle {
    fn new(at: [[f32; 2]; 3], off: [[f32; 2]; 3]) -> Self {
        let twice = cross(at[0], at[1], at[2]);
        let side = |p: [f32; 2], q: [f32; 2]| twice.abs() / long([p[0] - q[0], p[1] - q[1]]);
        Self { at, off, twice, deep: [side(at[1], at[2]), side(at[2], at[0]), side(at[0], at[1])] }
    }
    /// Take the place `p` for this triangle if it covers it better than what does so far: by 1 and
    /// more, or less the pixels that it misses, which are at most `past`.
    fn cover(&self, p: [f32; 2], past: f32, best: &mut Place, holds: impl Fn([f32; 2]) -> bool) {
        let [a, b, c] = self.at;
        let whole = 1.0 / self.twice;
        let share = [cross(b, c, p) * whole, cross(c, a, p) * whole, cross(a, b, p) * whole];
        let inside = (share[0] * self.deep[0]).min(share[1] * self.deep[1]).min(share[2] * self.deep[2]);
        if inside < -past - 0.01 { return; }
        // One beside the triangle has come as far as the nearest place in it.
        let share = share.map(|s| s.max(0.0));
        let all: f32 = share.iter().sum();
        let d: [f32; 2] = core::array::from_fn(|k| (0..3).map(|n| share[n] * self.off[n][k]).sum::<f32>() / all);
        // Of two that lie there, the one that was pulled farther is on top.
        let score = if inside >= -0.01 { 1.0 + long(d) } else { inside };
        let folds = best.2 || score >= 1.0 && best.1 >= 1.0 && (d[0] - best.0[0]).abs().max((d[1] - best.0[1]).abs()) > LAYERS;
        best.2 = folds;
        // Where the piece is folded, what is beside it does not hide it.
        if score > best.1 && (best.1 == f32::MIN || holds([p[0] - d[0], p[1] - d[1]])) { *best = (d, score, folds); }
    }
    /// The first and the last of the lines, `BLOCK` pixels apart, that lie in it or up to `past` beside
    /// it, of `n` across or down, by `k`.
    fn lines(&self, k: usize, past: f32, n: usize) -> std::ops::Range<usize> {
        let of = |f: fn(f32, f32) -> f32| f(f(self.at[0][k], self.at[1][k]), self.at[2][k]);
        let (least, most) = (((of(f32::min) - past) / BLOCK as f32).ceil(), ((of(f32::max) + past) / BLOCK as f32).floor());
        least.max(0.0) as usize..(most + 1.0).clamp(0.0, n as f32) as usize
    }
}

/// Join the copies that lie beside each other and came equally far. What is pulled one way did so across that way, in long
/// and narrow parts.
fn side_by_side(mut copies: Vec<Copy>) -> Vec<Copy> {
    let way = |(r, from): &Copy| (from.0 - r.x, from.1 - r.y);
    copies.sort_unstable_by_key(|(r, _)| (r.x, r.w, r.y));
    copies.dedup_by(|next, last| { let same = (last.0.x, last.0.w, last.0.y + last.0.h) == (next.0.x, next.0.w, next.0.y) && way(last) == way(next); if same { last.0.h += next.0.h; } same });
    copies.sort_unstable_by_key(|(r, _)| (r.y, r.h, r.x));
    copies.dedup_by(|next, last| { let same = (last.0.y, last.0.h, last.0.x + last.0.w) == (next.0.y, next.0.h, next.0.x) && way(last) == way(next); if same { last.0.w += next.0.w; } same });
    copies
}

pub struct Bend {
    /// `COPIES`, or more where the piece has sharp lines, such as stripes, that show the copies.
    pub most: usize,
    /// How far a pixel inside the piece may lie from where it belongs, as the last frame left it.
    loose: f32,
    triangles: Vec<Triangle>,
    corners: Vec<Place>,
    ranges: Vec<Range>,
    /// Which blocks have their copies.
    done: Vec<bool>,
    /// At a fold and at the lattice's edge the corners of a block say too little. Such a block has its
    /// number here, by which `pixels` has each of its pixels, looked up in the triangles.
    exact: Vec<u32>,
    pixels: Vec<[Place; (BLOCK * BLOCK) as usize]>,
}
const COARSELY: u32 = u32::MAX;
impl Default for Bend { fn default() -> Self { Self { most: COPIES, loose: FINE, triangles: Vec::new(), corners: Vec::new(), ranges: Vec::new(), done: Vec::new(), exact: Vec::new(), pixels: Vec::new() } } }
impl Bend {
    /// The copies that draw a piece as its lattice bends it, in the part `region` of the image, whose
    /// sides are multiples of `BLOCK`. No two of them overlap.
    pub fn copies(&mut self, piece: &Piece, lattice: &Field, region: Clip) -> Vec<Copy> {
        let (w, h) = ((region.w / BLOCK) as usize, (region.h / BLOCK) as usize);
        self.find(lattice, region, w + 1, h + 1);
        side_by_side(self.join(region, (w, h), Some(piece)))
    }
    /// The copies that draw what fills all of a part of the image and flows inside it: `at` says how far what is at a place
    /// has come.
    pub fn flows(&mut self, region: Clip, at: impl Fn([f32; 2]) -> [f32; 2]) -> Vec<Copy> {
        let (w, h) = ((region.w / BLOCK) as usize, (region.h / BLOCK) as usize);
        self.triangles.clear();
        self.corners.clear();
        self.corners.resize((w + 1) * (h + 1), NOWHERE);
        // At every second corner, and between them the middle.
        let far = |i: usize| i as f32 * BLOCK as f32;
        for y in (0..=h).step_by(2).chain((h % 2 == 1).then_some(h)) {
            for x in (0..=w).step_by(2).chain((w % 2 == 1).then_some(w)) { self.corners[y * (w + 1) + x] = (at([region.x as f32 + far(x), region.y as f32 + far(y)]), 1.0, false); }
            for x in (1..w).step_by(2) { self.corners[y * (w + 1) + x] = middle(self.corners[y * (w + 1) + x - 1], self.corners[y * (w + 1) + x + 1]); }
        }
        for y in (1..h).step_by(2) { for x in 0..=w { self.corners[y * (w + 1) + x] = middle(self.corners[(y - 1) * (w + 1) + x], self.corners[(y + 1) * (w + 1) + x]); } }
        side_by_side(self.join(region, (w, h), None))
    }
    /// Join the blocks of which the corners are known to copies.
    fn join(&mut self, region: Clip, (w, h): (usize, usize), piece: Option<&Piece>) -> Vec<Copy> {
        let of = |corners: &[Place], i: usize| {
            let (d, seen, folds) = corners[i];
            if seen == f32::MIN { NOTHING } else { [d[0], d[1], d[0], d[1], if folds { 1.0 } else { 0.0 }] }
        };
        self.ranges.clear();
        self.ranges.extend((0..w * h).map(|i| {
            let i = i / w * (w + 1) + i % w;
            [i, i + 1, i + w + 1, i + w + 2].into_iter().map(|i| of(&self.corners, i)).reduce(join).unwrap_or(NOTHING)
        }));
        self.exact.clear();
        if let Some(piece) = piece { self.look(piece, region, w, h); }
        self.done.clear();
        self.done.extend(self.ranges.iter().map(|range| range[0] > range[2]));
        let mut out = Vec::new();
        for i in 0..w * h { if !self.done[i] { self.grow(piece, region, (w, h), i, &mut out); } }
        // A piece that needs more copies than a frame should have is drawn a little more roughly.
        if out.len() > self.most { self.loose = (self.loose * 1.4).min(COARSE); } else if out.len() < self.most / 2 { self.loose = (self.loose / 1.2).max(FINE); }
        out
    }
    /// Find how far the pixels at the blocks' corners have come.
    fn find(&mut self, lattice: &Field, region: Clip, w: usize, h: usize) {
        self.corners.clear();
        self.corners.resize(w * h, NOWHERE);
        self.triangles.clear();
        for &(i, edge) in &lattice.squares {
            let at = [i, i + 1, i + lattice.across + 1, i + lattice.across];
            let off = at.map(|i| lattice.off[i]);
            let to: [[f32; 2]; 4] = core::array::from_fn(|k| { let p = lattice.place(at[k]); [p[0] + off[k][0] - region.x as f32, p[1] + off[k][1] - region.y as f32] });
            let past = if edge { PAST } else { 0.0 };
            for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
                let triangle = Triangle::new([to[a], to[b], to[c]], [off[a], off[b], off[c]]);
                // One that is folded over lies under those beside it.
                if triangle.twice < 0.01 { continue; }
                for y in triangle.lines(1, past, h) {
                    for x in triangle.lines(0, past, w) {
                        triangle.cover([(x as i32 * BLOCK) as f32, (y as i32 * BLOCK) as f32], past, &mut self.corners[y * w + x], |_| true);
                    }
                }
                self.triangles.push(triangle);
            }
        }
    }
    /// Look up every pixel of the blocks that need it.
    fn look(&mut self, piece: &Piece, region: Clip, w: usize, h: usize) {
        self.pixels.clear();
        self.exact.clear();
        for r in &mut self.ranges {
            let i = self.exact.len();
            let apart = (r[2] - r[0]).max(r[3] - r[1]);
            let beyond = || { let i = i / w * (w + 1) + i % w; [i, i + 1, i + w + 1, i + w + 2].into_iter().any(|i| self.corners[i].1 < 0.0) };
            let needs = r[0] <= r[2] && (r[4] > 0.0 || apart > FOLD || beyond());
            self.exact.push(if needs { self.pixels.len() as u32 } else { COARSELY });
            if needs { r[4] = 1.0; self.pixels.push([NOWHERE; (BLOCK * BLOCK) as usize]); }
        }
        for triangle in &self.triangles {
            // A block that it touches has its first line up to a block's side before it.
            for y in triangle.lines(1, BLOCK as f32, h) {
                for x in triangle.lines(0, BLOCK as f32, w) {
                    let Some(pixels) = self.pixels.get_mut(self.exact[y * w + x] as usize) else { continue };
                    for (i, best) in pixels.iter_mut().enumerate() {
                        let middle = |block: usize, i: usize| (block as i32 * BLOCK) as f32 + i as f32 + 0.5;
                        triangle.cover([middle(x, i % BLOCK as usize), middle(y, i / BLOCK as usize)], HAIR, best, |[x, y]| piece.count(Clip::new(region.x + x.floor() as i32, region.y + y.floor() as i32, 1, 1)) > 0);
                    }
                }
            }
        }
    }
    /// What the copy of a rectangle of the image must know, of whose pixels `range` says how far they have come: whether its
    /// pixels come from anywhere in the piece, and whether they all come from inside it.
    fn from(piece: Option<&Piece>, rect: Clip, range: Range) -> (bool, bool) {
        let Some(piece) = piece else { return (true, true) };
        let (x0, y0) = ((rect.x as f32 - range[2]).floor() as i32 - 1, (rect.y as f32 - range[3]).floor() as i32 - 1);
        let (x1, y1) = (((rect.x + rect.w) as f32 - range[0]).ceil() as i32 + 1, ((rect.y + rect.h) as f32 - range[1]).ceil() as i32 + 1);
        let count = piece.count(Clip::new(x0, y0, x1 - x0, y1 - y0));
        (count > 0, i64::from(count) == i64::from(x1 - x0) * i64::from(y1 - y0))
    }
    /// The copies of the `i`th block, of `w` in each of `h` rows, and of those that go with it to the right and below.
    fn grow(&mut self, piece: Option<&Piece>, region: Clip, (w, h): (usize, usize), i: usize, out: &mut Vec<Copy>) {
        let (x, y) = (i % w, i / w);
        let rect = |across: usize, down: usize| Clip::new(region.x + x as i32 * BLOCK, region.y + y as i32 * BLOCK, across as i32 * BLOCK, down as i32 * BLOCK);
        let apart = |range: Range| (range[2] - range[0]).max(range[3] - range[1]);
        let mut range = self.ranges[i];
        self.done[i] = true;
        let (any, inside) = Self::from(piece, rect(1, 1), range);
        if !any { return; }
        if range[4] > 0.0 || apart(range) > if inside { self.loose } else { EDGE } {
            match self.exact.get(i).and_then(|&i| self.pixels.get(i as usize)) {
                Some(pixels) => Self::pixels(piece, rect(1, 1), pixels, out),
                None => self.strips(piece, region, (w, h), (i, inside), out),
            }
            return;
        }
        let (mut across, mut down, mut right, mut below) = (1, 1, true, true);
        while right || below {
            // The shorter side first: what is nearly square has the most pixels for how far they came apart.
            let to_right = right && (across <= down || !below);
            let more = if to_right { x + across < w } else { y + down < h };
            let line = |k: usize| if to_right { (y + k) * w + x + across } else { (y + down) * w + x + k };
            let long = if to_right { down } else { across };
            let next = (more && (0..long).all(|k| !self.done[line(k)])).then(|| (0..long).fold(range, |range, k| join(range, self.ranges[line(k)])));
            let grown = if to_right { (across + 1, down) } else { (across, down + 1) };
            let fits = |next: &Range| next[4] == 0.0 && { let far = apart(*next); far <= EDGE || far <= self.loose && Self::from(piece, rect(grown.0, grown.1), *next).1 };
            let Some(next) = next.filter(fits) else { if to_right { right = false; } else { below = false; } continue };
            for k in 0..long { let i = line(k); self.done[i] = true; }
            (range, (across, down)) = (next, grown);
        }
        out.push(Self::copy(rect(across, down), range));
    }
    fn copy(rect: Clip, range: Range) -> Copy {
        let by = |a: f32, b: f32| ((a + b) / 2.0).round() as i32;
        (rect, (rect.x - by(range[0], range[2]), rect.y - by(range[1], range[3])))
    }
    /// How far the pixels at the four corners of a block have come, and whether it is bent more from its left to its right than
    /// from above to below.
    fn corners(&self, i: usize, w: usize) -> ([V; 4], bool) {
        let first = i / w * (w + 1) + i % w;
        let [a, b, c, d] = [first, first + 1, first + w + 1, first + w + 2].map(|i| self.corners[i].0);
        let far = |a: V, b: V| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        ([a, b, c, d], far(a, b).max(far(c, d)) > far(a, c).max(far(b, d)))
    }
    /// The strips of the `i`th block, which is bent too much for one copy, and of those like it that follow in its row, or in its
    /// column if it is bent more from the left to the right.
    fn strips(&mut self, piece: Option<&Piece>, region: Clip, (w, h): (usize, usize), (i, inside): (usize, bool), out: &mut Vec<Copy>) {
        let (parts, most) = if inside { STRIP } else { RIM };
        let (x, y, (_, upright)) = (i % w, i / w, self.corners(i, w));
        let (first, ends) = if upright { (x * parts, h - y) } else { (y * parts, w - x) };
        let block = |k: usize| Clip::new(region.x + (x + if upright { 0 } else { k }) as i32 * BLOCK, region.y + (y + if upright { k } else { 0 }) as i32 * BLOCK, BLOCK, BLOCK);
        let shows = |(r, f): &Copy| inside || piece.is_none_or(|piece| piece.count(Clip::new(f.0, f.1, r.w, r.h)) > 0);
        // How far the pixels came at the end of each strip, and those of the copy that is not done yet, from which block on.
        let mut open: [Option<(usize, Range)>; RIM.0] = [None; RIM.0];
        let mut k = 0;
        loop {
            let i = i + if upright { k * w } else { k };
            let goes = k < ends && (k == 0 || !self.done[i] && self.exact.get(i).is_none_or(|exact| *exact == COARSELY) && {
                let range = self.ranges[i];
                let (any, within) = Self::from(piece, block(k), range);
                any && within == inside && (range[2] - range[0]).max(range[3] - range[1]) > if inside { self.loose } else { EDGE } && self.corners(i, w).1 == upright
            });
            let four = if goes { self.corners(i, w).0 } else { Default::default() };
            let [a, b, c, d] = if upright { [four[0], four[2], four[1], four[3]] } else { four };
            for (n, open) in open[..parts].iter_mut().enumerate() {
                let share = (n as f32 + 0.5) / parts as f32;
                let along = |a: V, c: V| { let d: V = core::array::from_fn(|k| a[k] + (c[k] - a[k]) * share); [d[0], d[1], d[0], d[1], 0.0] };
                let range = join(along(a, c), along(b, d));
                if let Some((from, had)) = open {
                    let all = join(*had, range);
                    // Every second one ends sooner the first time, so that the ends make no line across the piece.
                    let most = if *from == 0 && (first + n) % 2 == 1 { most / 2.0 } else { most };
                    if goes && (all[2] - all[0]).max(all[3] - all[1]) <= most { *had = all; continue; }
                    let (at, side) = (block(*from), BLOCK / parts as i32);
                    let (long, by) = ((k - *from) as i32 * BLOCK, n as i32 * side);
                    out.extend(Some(Self::copy(if upright { Clip::new(at.x + by, at.y, side, long) } else { Clip::new(at.x, at.y + by, long, side) }, *had)).filter(shows));
                }
                *open = goes.then_some((k, range));
            }
            if !goes { return; }
            self.done[i] = true;
            k += 1;
        }
    }
    /// The copies of a block pixel by pixel, those beside each other in one as long as none lies farther from where it belongs
    /// than it may.
    fn pixels(piece: Option<&Piece>, rect: Clip, pixels: &[Place; (BLOCK * BLOCK) as usize], out: &mut Vec<Copy>) {
        let shows = |(r, f): &Copy| piece.is_none_or(|piece| piece.count(Clip::new(f.0, f.1, r.w, r.h)) > 0);
        for y in 0..BLOCK {
            let mut last: Option<Copy> = None;
            for x in 0..BLOCK {
                let (by, seen, _) = pixels[(y * BLOCK + x) as usize];
                if seen == f32::MIN { continue; }
                let at = Clip::new(rect.x + x, rect.y + y, 1, 1);
                match &mut last {
                    Some((r, f)) if r.x + r.w == at.x && ((r.x - f.0) as f32 - by[0]).abs() <= EDGE && ((r.y - f.1) as f32 - by[1]).abs() <= EDGE => r.w += 1,
                    _ => {
                        out.extend(last.filter(shows));
                        last = Some((at, (at.x - by[0].round() as i32, at.y - by[1].round() as i32)));
                    }
                }
            }
            out.extend(last.filter(shows));
        }
    }
}
