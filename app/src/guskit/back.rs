//! What the eraser and Fill do on a background, a picture that was laid on the paper as a whole (`Rest::Paper`).
//!
//! The drawing keeps such a picture a second time (`Scene::back`), and as long as nobody drew on a piece of it both are the
//! same piece. So the eraser takes off what was drawn on it and shows the picture again. A fill goes over all the colors that
//! change little by little from pixel to pixel there, as a sky does (`GENTLE`), and over the few stars in it, and ends where
//! the color changes at once, where something is drawn, and where the picture goes over into the paper (`Scene::verge`).
//!
//! A search over a background keeps two bits for each pixel that it looks at, and nothing for those of a piece in one color
//! (`Part`), for a few bytes can say a background of any size. Where it goes on takes as little: a side of such a piece is one
//! number (`Starts`), and the pieces that it begins in come one at a time.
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
/// The most pieces with a color for each pixel that a search goes over, 1 KiB for each.
const MOST: usize = 1 << 17;
#[cfg(test)]
thread_local! { pub static PIECES: std::cell::Cell<usize> = const { std::cell::Cell::new(MOST) }; }
/// The same. A test can ask for fewer.
fn most() -> usize {
    #[cfg(test)] { PIECES.get() }
    #[cfg(not(test))] { MOST }
}

/// Some pixels of a piece: a number for each row, with a bit for each pixel.
type Bits = [u64; SIDE];
fn bits(is: impl Fn(usize) -> bool) -> Bits { std::array::from_fn(|y| (0..SIDE).filter(|x| is(y * SIDE + x)).fold(0, |row, x| row | 1 << x)) }
fn has(bits: &Bits, i: usize) -> bool { bits[i / SIDE] >> (i % SIDE) & 1 != 0 }
/// A piece of a background in a search.
enum Part {
    /// The search does not go there.
    Out,
    /// All of it has one color, and is of the region or not.
    One(Color, bool),
    /// The pixels that the search goes to, and those of the region.
    Each(Box<[Bits; 2]>),
}
impl Part {
    fn of(open: Bits) -> Self { if open == [0; SIDE] { Self::Out } else { Self::Each(Box::new([open, [0; SIDE]])) } }
    /// What a pixel of it is.
    fn cell(&self, i: usize) -> u8 {
        match self {
            Self::Out | Self::One(_, false) => 0,
            Self::One(_, true) => BACK | HERE,
            Self::Each(of) => u8::from(has(&of[0], i)) * BACK | u8::from(has(&of[1], i)) * HERE,
        }
    }
    /// Its pixels of the region.
    fn here(&self) -> Bits { match self { Self::Out | Self::One(_, false) => [0; SIDE], Self::One(_, true) => [!0; SIDE], Self::Each(of) => of[1] } }
}
type Parts = BTreeMap<Point, Part>;
/// Where a search goes on: in which piece, at which pixels, and from which color it comes to each. A number from `LEFT` on is
/// all of a side.
type Starts = Vec<(u16, Color)>;
const LEFT: u16 = (SIDE * SIDE) as u16;
const RIGHT: u16 = LEFT + 1;
const TOP: u16 = LEFT + 2;
const FOOT: u16 = LEFT + 3;
/// The pixels that such a number stands for.
fn cells(at: u16) -> impl Iterator<Item = usize> {
    let (from, step, many) = match at { LEFT => (0, SIDE, SIDE), RIGHT => (SIDE - 1, SIDE, SIDE), TOP => (0, 1, SIDE), FOOT => (SIDE * (SIDE - 1), 1, SIDE), i => (usize::from(i), 1, 1) };
    (0..many).map(move |n| from + n * step)
}

/// Whether no part of two colors differs by more than `by`.
fn near(a: Color, b: Color, by: u8) -> bool { a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= by) }
/// The piece of the drawing with a pixel, and the number of the pixel there.
fn split((x, y): Point) -> (Point, usize) { ((x.div_euclid(TILE), y.div_euclid(TILE)), (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize) }
fn place(at: Point, i: usize) -> Point { (at.0 * TILE + (i % SIDE) as i32, at.1 * TILE + (i / SIDE) as i32) }
fn beside((x, y): Point) -> [Point; 4] { [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] }
fn color(canvas: &Canvas, i: usize) -> Color { canvas.color(i % SIDE, i / SIDE) }
/// The pixels that are as the background has them.
fn alike(back: &Canvas, paper: &Canvas) -> Bits { bits(|i| back.cell(i).0 == 0 && paper.cell(i).0 == 0 && color(back, i) == color(paper, i)) }

impl Piece {
    /// A canvas with its pixels.
    fn canvas(&self, at: Point) -> Canvas { self.clone().each(at).clone() }
    /// The one color of all of it, if it has one.
    fn color(&self) -> Option<Color> { match self { Self::One(paint, _) if paint.is_plain() => Some(paint.color), _ => None } }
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
    /// Go over a background from pixel to pixel, to those that `look` opens and whose color differs by no more than `by` from
    /// the last one's. `None` if there are too many pieces to remember.
    fn search(&self, mut from: impl Iterator<Item = (Point, Starts)>, by: u8, look: impl Fn(Point) -> Part) -> Option<Parts> {
        let (mut parts, mut starts, mut kept) = (Parts::new(), BTreeMap::<Point, Starts>::new(), 0);
        while let Some((here, stack)) = starts.pop_first().or_else(|| from.next()) {
            let part = parts.entry(here).or_insert_with(|| { let part = look(here); kept += usize::from(matches!(part, Part::Each(_))); part });
            if kept > most() { return None; }
            let [open, seen] = match part {
                Part::Out | Part::One(_, true) => continue,
                Part::One(all, seen) => {
                    if !stack.iter().any(|(_, from)| near(*all, *from, by)) { continue; }
                    *seen = true;
                    for (at, side) in beside(here).into_iter().zip([RIGHT, LEFT, FOOT, TOP]) { starts.entry(at).or_default().push((side, *all)); }
                    continue;
                }
                Part::Each(of) => &mut **of,
            };
            let mut stack: Vec<(usize, Color)> = stack.into_iter().flat_map(|(at, from)| cells(at).map(move |i| (i, from))).filter(|(i, _)| has(open, *i) && !has(seen, *i)).collect();
            let (Some(back), false) = (self.back.get(&here), stack.is_empty()) else { continue };
            let canvas = back.canvas(here);
            let mut to = |i: i32, j: i32, cell: usize, from: Color| starts.entry((here.0 + i, here.1 + j)).or_default().push((cell as u16, from));
            while let Some((i, from)) = stack.pop() {
                if !has(open, i) || has(seen, i) { continue; }
                let now = color(&canvas, i);
                if !near(now, from, by) { continue; }
                let (x, y) = (i % SIDE, i / SIDE);
                seen[y] |= 1 << x;
                if x > 0 { stack.push((i - 1, now)); } else { to(-1, 0, i + SIDE - 1, now); }
                if x + 1 < SIDE { stack.push((i + 1, now)); } else { to(1, 0, i + 1 - SIDE, now); }
                if y > 0 { stack.push((i - SIDE, now)); } else { to(0, -1, i + SIDE * (SIDE - 1), now); }
                if y + 1 < SIDE { stack.push((i + SIDE, now)); } else { to(0, 1, i - SIDE * (SIDE - 1), now); }
            }
        }
        Some(parts)
    }

    /// Where a background goes over into a paper of that color: what looks like it, from the bare paper on. The same color
    /// farther in is the picture's own. `None` if that is too large to look through.
    fn verge(&self, paper: Color) -> Option<Parts> {
        let look = |at: Point| {
            let Some(back) = self.back.get(&at) else { return Part::Out };
            if let Some(all) = back.color() { return if near(all, paper, GENTLE) { Part::One(all, false) } else { Part::Out }; }
            let canvas = back.canvas(at);
            Part::of(bits(|i| canvas.cell(i).0 == 0 && near(color(&canvas, i), paper, GENTLE)))
        };
        let bare = |at: Point| { let (at, i) = split(at); self.back.get(&at).is_none_or(|back| back.is_bare_at(i)) };
        let rims = self.back.iter().filter_map(|(at, back)| {
            let part = look(*at);
            let edge = |i: usize| i < SIDE || i >= SIDE * (SIDE - 1) || i % SIDE == 0 || i % SIDE == SIDE - 1;
            // One pixel of a piece in one color stands for all of it.
            let most = if matches!(part, Part::One(..)) { 1 } else { SIDE * SIDE };
            let rim: Starts = (0..SIDE * SIDE).filter(|&i| match &part {
                Part::Out => false,
                Part::One(..) => edge(i) && beside(place(*at, i)).into_iter().any(bare),
                Part::Each(of) => has(&of[0], i) && if edge(i) { beside(place(*at, i)).into_iter().any(bare) } else { [i - 1, i + 1, i - SIDE, i + SIDE].into_iter().any(|j| back.is_bare_at(j)) },
            }).take(most).map(|i| (i as u16, paper)).collect();
            (!rim.is_empty()).then_some((*at, rim))
        });
        self.search(rims, u8::MAX, look)
    }
    /// Give the paper another paint. Where a background goes over into the old one, no edge of that can stay, so what looks
    /// like the old paper there goes with it.
    pub(super) fn repaint(&mut self, paint: Paint) {
        let old = std::mem::replace(&mut self.base, paint);
        // One that is too large to look through stays as it is.
        let Some(parts) = self.verge(old.color) else { return };
        for (at, part) in parts {
            let mut gone = part.here();
            if gone == [0; SIDE] { continue; }
            // All of a piece on which nobody drew.
            if gone == [!0; SIDE] && self.paper.get(&at).is_some_and(|piece| Arc::ptr_eq(piece, &self.back[&at])) {
                for of in [&mut self.paper, &mut self.back] { Paper::change(of).remove(&at); }
                continue;
            }
            let (area, back) = (Piece::area(at), self.back[&at].canvas(at));
            if !old.is_plain() {
                // With the old paper's stars there.
                let mut bare = Canvas::new(SIDE, SIDE);
                bare.paint_rows((area.x, area.y), &all_rows(area), old, (0, 0));
                let round: Bits = std::array::from_fn(|y| gone[y] << 1 | gone[y] >> 1 | if y > 0 { gone[y - 1] } else { 0 } | gone.get(y + 1).unwrap_or(&0));
                let stars = bits(|i| has(&round, i) && back.cell(i).0 == 0 && near(color(&back, i), color(&bare, i), GENTLE));
                for (row, stars) in gone.iter_mut().zip(stars) { *row |= stars; }
            }
            let wipe = |of: &mut Arc<Paper>, gone: &dyn Fn(usize) -> bool| {
                let pieces = Paper::change(of);
                let Some(piece) = pieces.get_mut(&at) else { return };
                Arc::make_mut(piece).each(at).wipe((area.x, area.y), &rows_of(area, gone));
                if piece.is_bare() { pieces.remove(&at); }
            };
            let shown = self.paper.get(&at).map(|piece| (Arc::ptr_eq(piece, &self.back[&at]), piece.clone()));
            wipe(&mut self.back, &|i| has(&gone, i));
            match shown {
                // Nobody drew there, so both stay the same piece.
                Some((true, _)) => { let pieces = Paper::change(&mut self.paper); match self.back.get(&at) { Some(piece) => pieces.insert(at, piece.clone()), None => pieces.remove(&at) }; }
                Some((false, piece)) => { let shown = alike(&back, &piece.canvas(at)); wipe(&mut self.paper, &|i| has(&gone, i) && has(&shown, i)); }
                None => {}
            }
        }
    }

    /// What of a piece of the background shows, but for what goes over into the paper there, `verge`, which goes with the paper.
    fn shown(&self, at: Point, verge: &Bits) -> Part {
        let (Some(back), Some(paper)) = (self.back.get(&at), self.paper.get(&at)) else { return Part::Out };
        let area = Piece::area(at);
        let over: Vec<Row> = self.each(area).flat_map(|(_, (.., thing))| thing.painted(area)).collect();
        let same = Arc::ptr_eq(back, paper);
        if let (Some(all), true) = (back.color(), same || back.color() == paper.color()) {
            if *verge == [!0; SIDE] { return Part::Out; }
            if over.is_empty() { return Part::One(all, false); }
        }
        let canvas = back.canvas(at);
        let same = if same { alike(&canvas, &canvas) } else { alike(&canvas, &paper.canvas(at)) };
        let mut free = [true; SIDE * SIDE];
        each_part(area, &over, |part| free[part].fill(false));
        Part::of(bits(|i| free[i] && has(&same, i) && !has(verge, i)))
    }
    /// The rows of the region of a background round a place, if that shows one: none if it is too large to look through.
    fn region(&self, at: Point) -> Option<Vec<Row>> {
        let (first, i) = split(at);
        let from = color(&self.back.get(&first)?.canvas(first), i);
        let Some(verge) = self.verge(self.base.color) else { return Some(Vec::new()) };
        let look = |at: Point| self.shown(at, &verge.get(&at).map_or([0; SIDE], Part::here));
        let Some(mut parts) = self.search(std::iter::once((first, vec![(i as u16, from)])), GENTLE, look) else { return Some(Vec::new()) };
        if parts.get(&first)?.cell(i) & HERE == 0 { return None; }
        Self::take_stars(&mut parts);
        // The pieces lie column by column, and all of their rows at once would be many times those of the whole.
        let mut lines: BTreeMap<i32, Vec<(i32, &Part)>> = BTreeMap::new();
        for ((i, j), part) in &parts { lines.entry(*j).or_default().push((*i, part)); }
        let rows = |at: Point, part: &Part| match part { Part::Out | Part::One(_, false) => Vec::new(), Part::One(_, true) => all_rows(Piece::area(at)), Part::Each(of) => rows_of(Piece::area(at), |i| has(&of[1], i)) };
        Some(lines.into_iter().flat_map(|(j, parts)| shape::joined(parts.into_iter().flat_map(|(i, part)| rows((i, j), part)).collect())).collect())
    }
    /// Add what is small and has the region all round it.
    fn take_stars(parts: &mut Parts) {
        let is = |parts: &Parts, p: Point| { let (at, i) = split(p); parts.get(&at).map_or(0, |part| part.cell(i)) };
        let edges: Vec<Point> = parts.iter().filter_map(|(at, part)| if let Part::Each(of) = part { Some((at, of)) } else { None })
            .flat_map(|(at, of)| (0..SIDE * SIDE).filter(|&i| has(&of[0], i) && !has(&of[1], i)).map(|i| place(*at, i)))
            .filter(|&(x, y)| is(parts, (x - 1, y)) & HERE != 0).collect();
        for edge in edges {
            if is(parts, edge) != BACK { continue; }
            let (mut star, mut next) = (vec![edge], 0);
            let whole = loop {
                let Some(&at) = star.get(next) else { break true };
                next += 1;
                for p in beside(at) { if is(parts, p) == BACK && !star.contains(&p) { star.push(p); } }
                if star.len() > STAR || beside(at).into_iter().any(|p| is(parts, p) == 0) { break false; }
            };
            if !whole { continue; }
            for p in star { let (at, i) = split(p); if let Some(Part::Each(of)) = parts.get_mut(&at) { of[1][i / SIDE] |= 1 << (i % SIDE); } }
        }
    }
}
impl Drawing {
    /// Fill the part of a background that shows at a place. Returns whether one does. As on bare paper, what one thing goes
    /// round is that thing's, and goes along with it.
    pub(super) fn pour_back(&mut self, at: Point, paint: Paint) -> bool {
        if self.scene.back.is_empty() { return false; }
        let Some(rows) = self.scene.region(at) else { return false };
        if !self.pour_round(&rows, paint) { self.pour_open(rows, paint); }
        true
    }
}
