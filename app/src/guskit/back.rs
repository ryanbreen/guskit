//! What the eraser and Fill do on a background, a picture that was laid on the paper as a whole (`Rest::Paper`).
//!
//! The drawing keeps such a picture a second time (`Scene::back`), and as long as nobody drew on a piece of it both are the
//! same piece. So the eraser takes off what was drawn on it and shows the picture again. A fill goes over all the colors that
//! change little by little from pixel to pixel there, as a sky does (`GENTLE`), and over the few stars in it, and ends where
//! the color changes at once, where something is drawn, and where the picture goes over into the paper.
use super::*;

/// How much the color of two pixels side by side can differ, of 255, in each of its parts, for a fill to go on from one to
/// the other.
const GENTLE: u8 = 8;
/// The most pixels of a star that a fill all round it takes along.
const STAR: usize = 24;
const SIDE: usize = TILE as usize;
/// What a pixel is: of the background as it was laid down, and of the region.
const BACK: u8 = 1;
const HERE: u8 = 2;

fn near(a: Color, b: Color) -> bool { a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= GENTLE) }
/// The piece of the drawing with a pixel, and the number of the pixel there.
fn split((x, y): Point) -> (Point, usize) { ((x.div_euclid(TILE), y.div_euclid(TILE)), (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize) }
fn color(canvas: &Canvas, i: usize) -> Color { canvas.color(i % SIDE, i / SIDE) }
/// The pixels that are as the background has them.
fn alike(back: &Canvas, paper: &Canvas) -> Vec<bool> { (0..SIDE * SIDE).map(|i| back.cell(i).0 == 0 && paper.cell(i).0 == 0 && color(back, i) == color(paper, i)).collect() }

impl Piece {
    /// A canvas with its pixels.
    fn canvas(&self, at: Point) -> Canvas { self.clone().each(at).clone() }
}
impl Scene {
    /// Lay the pieces of the paper that came later over those of a picture.
    pub(super) fn lay(under: &mut Arc<Paper>, over: &Paper) {
        if over.is_empty() { return; }
        let paper = Paper::change(under);
        for (at, piece) in over.iter() {
            let (Some(tile), Piece::Each(over)) = (paper.get_mut(at), &**piece) else { paper.insert(*at, piece.clone()); continue };
            let tile = Arc::make_mut(tile).each(*at);
            over.each_run(None, |run| if run.material != BARE {
                let (x, y) = (run.x as i32, run.y as i32);
                tile.copy(over, (0, 0), &(x..x + run.width as i32, y..y + 1));
            });
        }
    }
    /// Put the background back on some rows of a piece of the paper that were bared.
    pub(super) fn restore(&self, piece: &mut Arc<Piece>, at: Point, rows: &[Row]) {
        let Some(back) = self.back.get(&at) else { return };
        let area = Piece::area(at);
        let (from, to) = (back.canvas(at), Arc::make_mut(piece).each(at));
        for (y, x) in cut(rows, &within(area)) { to.copy(&from, (0, 0), &(x.start - area.x..x.end - area.x, y - area.y..y - area.y + 1)); }
        // Nothing is left of what was drawn there.
        if to.same_within(&from, 0..SIDE, 0..SIDE) { *piece = back.clone(); }
    }
    /// Give the paper another paint. Where a background goes over into the old one, no edge of that can stay.
    pub(super) fn repaint(&mut self, paint: Paint) {
        let old = std::mem::replace(&mut self.base, paint);
        for at in self.back.keys().copied().collect::<Vec<_>>() {
            let area = Piece::area(at);
            let back = self.back[&at].canvas(at);
            let mut bare = Canvas::new(SIDE, SIDE);
            bare.paint_rows((area.x, area.y), &all_rows(area), old, (0, 0));
            let mut gone: Vec<bool> = (0..SIDE * SIDE).map(|i| back.cell(i).0 == 0 && near(color(&back, i), old.color)).collect();
            // With the old paper's stars there.
            let grid = Grid { area, cells: gone.clone() };
            for (i, gone) in gone.iter_mut().enumerate() { *gone |= back.cell(i).0 == 0 && near(color(&back, i), color(&bare, i)) && grid.beside(i).any(|j| grid.cells[j]); }
            if !gone.contains(&true) { continue; }
            let shown = self.paper.get(&at).map(|piece| alike(&back, &piece.canvas(at)));
            let wipe = |of: &mut Arc<Paper>, rows: &[Row]| {
                let pieces = Paper::change(of);
                let Some(piece) = pieces.get_mut(&at) else { return };
                Arc::make_mut(piece).each(at).wipe((area.x, area.y), rows);
                if piece.is_bare() { pieces.remove(&at); }
            };
            if let Some(shown) = shown { wipe(&mut self.paper, &rows_of(area, |i| gone[i] && shown[i])); }
            wipe(&mut self.back, &rows_of(area, |i| gone[i]));
        }
    }
    /// The colors of a piece of the background, and which of its pixels show it.
    fn haze(&self, at: Point) -> Option<(Canvas, Vec<u8>)> {
        let (back, paper) = (self.back.get(&at)?, self.paper.get(&at)?);
        let area = Piece::area(at);
        let canvas = back.canvas(at);
        let same = if Arc::ptr_eq(back, paper) { alike(&canvas, &canvas) } else { alike(&canvas, &paper.canvas(at)) };
        // The paper's own color goes with the paper.
        let mut cells: Vec<u8> = (0..SIDE * SIDE).map(|i| if same[i] && !near(color(&canvas, i), self.base.color) { BACK } else { 0 }).collect();
        for (_, (.., thing)) in self.each(area) { for (y, x) in thing.painted(area) { each_part(area, &[(y, x)], |part| cells[part].fill(0)); } }
        Some((canvas, cells))
    }
    /// The rows of the region of a background round a place, if that shows one.
    fn region(&self, at: Point) -> Option<Vec<Row>> {
        let (first, i) = split(at);
        let begin = self.haze(first)?;
        if begin.1[i] == 0 { return None; }
        let mut starts: BTreeMap<Point, Vec<(usize, Color)>> = BTreeMap::from([(first, vec![(i, color(&begin.0, i))])]);
        let mut pieces = BTreeMap::from([(first, begin)]);
        while let Some((here, mut stack)) = starts.pop_first() {
            if !pieces.contains_key(&here) { let Some(piece) = self.haze(here) else { continue }; pieces.insert(here, piece); }
            let Some((canvas, cells)) = pieces.get_mut(&here) else { continue };
            let mut to = |i: i32, j: i32, cell: usize, from: Color| starts.entry((here.0 + i, here.1 + j)).or_default().push((cell, from));
            while let Some((i, from)) = stack.pop() {
                let now = color(canvas, i);
                if cells[i] != BACK || !near(now, from) { continue; }
                cells[i] |= HERE;
                let (x, y) = (i % SIDE, i / SIDE);
                if x > 0 { stack.push((i - 1, now)); } else { to(-1, 0, i + SIDE - 1, now); }
                if x + 1 < SIDE { stack.push((i + 1, now)); } else { to(1, 0, i + 1 - SIDE, now); }
                if y > 0 { stack.push((i - SIDE, now)); } else { to(0, -1, i + SIDE * (SIDE - 1), now); }
                if y + 1 < SIDE { stack.push((i + SIDE, now)); } else { to(0, 1, i - SIDE * (SIDE - 1), now); }
            }
        }
        Self::take_stars(&mut pieces);
        let mut lines: BTreeMap<i32, Vec<Row>> = BTreeMap::new();
        for (at, (_, cells)) in &pieces { lines.entry(at.1).or_default().extend(rows_of(Piece::area(*at), |i| cells[i] & HERE != 0)); }
        Some(lines.into_values().flat_map(shape::joined).collect())
    }
    /// Add what is small and has the region all round it.
    fn take_stars(pieces: &mut BTreeMap<Point, (Canvas, Vec<u8>)>) {
        let is = |pieces: &BTreeMap<Point, (Canvas, Vec<u8>)>, p: Point| { let (at, i) = split(p); pieces.get(&at).map_or(0, |piece| piece.1[i]) };
        let edges: Vec<Point> = pieces.iter().flat_map(|(at, (_, cells))| {
            let area = Piece::area(*at);
            (0..cells.len()).filter(|&i| cells[i] == BACK).map(move |i| (area.x + (i % SIDE) as i32, area.y + (i / SIDE) as i32))
        }).filter(|&(x, y)| is(pieces, (x - 1, y)) & HERE != 0).collect();
        for edge in edges {
            if is(pieces, edge) != BACK { continue; }
            let (mut star, mut next) = (vec![edge], 0);
            let whole = loop {
                let Some(&(x, y)) = star.get(next) else { break true };
                next += 1;
                let beside = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                for p in beside { if is(pieces, p) == BACK && !star.contains(&p) { star.push(p); } }
                if star.len() > STAR || beside.iter().any(|p| is(pieces, *p) == 0) { break false; }
            };
            if !whole { continue; }
            for p in star { let (at, i) = split(p); if let Some(piece) = pieces.get_mut(&at) { piece.1[i] |= HERE; } }
        }
    }
}
impl Drawing {
    /// Fill the part of a background that shows at a place. Returns whether one does.
    pub(super) fn pour_back(&mut self, at: Point, paint: Paint) -> bool {
        if self.scene.back.is_empty() { return false; }
        let Some(rows) = self.scene.region(at) else { return false };
        self.pour_open(rows, paint);
        true
    }
}
