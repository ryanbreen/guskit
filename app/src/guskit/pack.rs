//! A drawing as bytes: what a session sends to somebody who joins, and what a file has of it, the paper and the things in
//! parts of their own (`super::super::gus`). Numbers are as in a message (`libcollab::wire`), places are those on the
//! drawing, also below 0, and nothing in it goes by the size of a picture.
//!
//! | what | how |
//! | --- | --- |
//! | a corner, which a file has not | (0, 0) |
//! | the textures that people made, which a file has in a part of their own | how many, and for each the texture and the color of its paint, how many bytes it has, and these (`super::super::canvas::recipe`) |
//! | the paper's paint | its texture and its color |
//! | the pieces of the paper on which something else is | how many, and for each its place in 64ths, and runs of pixels, each as 8 times its length and its kind: 0 the paper's paint, 2 one color, 3 a material with its color and the anchor of its pattern, and 4 a color for each, or 5 for a piece that is all one paint, with that and its anchor |
//! | the things, the lowest first | how many, and for each its form with its points, its letters, or its picture's size and pieces, its paints with how far it had moved when it got each, its box and how far it moved, and its marks |
//! | the tree of layers | 1 before what `super::tree` says of it, or 0 if there is no more of it than the things in their order |
//! | the words of the texts | 1 before how many things there are, how many of them have words, and for each how much farther on in their order it is than the last one, how many bytes follow, and what `wire::put_words` gives; or 0 if none has |
//! | the proportions of letters whose boxes say others, as when they were stretched and then made tiny | the same with a width and a height for each |
//! | the background, if there is one | the same as the pieces of the paper, and 6 for a piece that the paper has, too |
//! | zeros, which a file has not | as many as the drawing's memory asks for (`room`), after a background of 0 pieces if there is none |
//!
//! A PNG of before had these beside its picture. Their corner is where the picture's first pixel lies on the drawing, and
//! runs of kind 1 look as the picture shows them. The oldest have no paint for the paper, which was white (`FIRST`).
use super::*;
use super::{made::Made, super::canvas::{brew, recipe::Recipe, BARE}};
use libcollab::wire::{put_area, put_count, put_int, put_paint, put_points, Reader};

const PIXELS: usize = (TILE * TILE) as usize;
/// What a piece that is all one paint begins with.
const ALL_ONE: u32 = (PIXELS as u32) << 3 | 5;
/// What stands for a piece of the background that is the same on the paper.
const AS_PAPER: u32 = (PIXELS as u32) << 3 | 6;
/// The layouts: without a paint for the paper, and with one.
pub const FIRST: u8 = 1;
pub const LAYOUT: u8 = 2;
/// The most pixels of a picture from elsewhere.
const LARGEST: i64 = 1 << 24;
/// A picture that shows some of the drawing: where it lies there, and its RGB pixels.
#[derive(Clone, Copy)]
struct Shown<'a> { area: Area, rgb: &'a [u8] }

fn put_place((x, y): Point, b: &mut Vec<u8>) { put_int(x, b); put_int(y, b); }
fn put_ink(ink: &Ink, b: &mut Vec<u8>) { put_paint(ink.paint.into(), b); put_place(ink.since, b); }

fn put_textures(paints: &BTreeSet<Made>, b: &mut Vec<u8>) {
    let known: Vec<_> = paints.iter().filter_map(|&(texture, color)| { let paint = Paint { texture, color }; Some((paint, brew::recipe(paint)?.to_bytes())) }).collect();
    put_count(known.len() as u32, b);
    for (paint, bytes) in known { put_paint(paint.into(), b); put_count(bytes.len() as u32, b); b.extend_from_slice(&bytes); }
}
/// Learn the textures that some bytes have. One that this Gus Kit cannot read is a newer one's, and so is one under a paint that is not its own.
fn take_textures(r: &mut Reader<'_>) -> Option<()> {
    for _ in 0..r.count().ok()? {
        let paint: Paint = r.paint().ok()?.into();
        let long = r.count().ok()? as usize;
        if !brew::learn(paint, Recipe::from_bytes(r.take(long).ok()?)?) { return None; }
    }
    Some(())
}

/// A drawing that is put together from the parts of a file, of which some can be missing.
pub struct Gathered {
    scene: Scene,
    /// How many pixels with a color for each it can still have.
    pub room: i64,
}
impl Gathered {
    pub fn new(room: i64) -> Self { Self { scene: Scene::default(), room } }
    /// Take what `Drawing::paper_to_bytes` gave; `None` for bytes that are no paper, or for one without room.
    pub fn paper(&mut self, bytes: &[u8]) -> Option<()> {
        let mut r = Reader::new(bytes);
        self.scene.take_paper(LAYOUT, &mut r, None, &mut self.room)?;
        r.is_done().then_some(())
    }
    /// The same for the next of `Drawing::things_to_bytes`.
    pub fn things(&mut self, bytes: &[u8]) -> Option<()> {
        let mut r = Reader::new(bytes);
        self.scene.take_things(&mut r, None, &mut self.room)?;
        r.is_done().then_some(())
    }
    /// The same for what `Drawing::back_to_bytes` gave, after the paper.
    pub fn back(&mut self, bytes: &[u8]) -> Option<()> {
        let mut r = Reader::new(bytes);
        self.scene.back = Arc::new(take_pieces(&mut r, None, Some(&self.scene.paper), &mut self.room)?.into());
        r.is_done().then_some(())
    }
    /// Learn what `Drawing::textures_to_bytes` gave.
    pub fn textures(&mut self, bytes: &[u8]) -> Option<()> { let mut r = Reader::new(bytes); take_textures(&mut r)?; r.is_done().then_some(()) }
    /// The same for what `Drawing::tree_to_bytes` gave, after all of the things.
    pub fn tree(&mut self, bytes: &[u8]) -> Option<()> {
        let mut r = Reader::new(bytes);
        // One that is not for these things leaves them as they are.
        let mut scene = self.scene.clone();
        scene.take_tree(&mut r)?;
        if !r.is_done() { return None; }
        self.scene = scene;
        Some(())
    }
    /// The same for what `Drawing::words_to_bytes` gave, after the tree. Without them the texts are there and cannot be set again.
    pub fn words(&mut self, bytes: &[u8]) -> Option<()> { let mut r = Reader::new(bytes); self.scene.take_words(&mut r)?; r.is_done().then_some(()) }
    /// The same for what `Drawing::shapes_to_bytes` gave. Without them letters have the proportions that their boxes say.
    pub fn shapes(&mut self, bytes: &[u8]) -> Option<()> { let mut r = Reader::new(bytes); self.scene.take_shapes(&mut r)?; r.is_done().then_some(()) }
    pub fn count(&self) -> usize { self.scene.things().count() }
    pub fn fits(&self) -> bool { self.scene.fits() }
    pub fn drawing(self) -> Drawing { Drawing { scene: self.scene, ..Drawing::default() } }
}
impl Scene {
    fn take_paper(&mut self, layout: u8, r: &mut Reader<'_>, shown: Option<Shown<'_>>, room: &mut i64) -> Option<()> {
        match layout { FIRST => {} LAYOUT => self.base = r.paint().ok()?.into(), _ => return None }
        self.paper = Arc::new(take_pieces(r, shown, None, room)?.into());
        Some(())
    }
    /// The next things over those that are here.
    fn take_things(&mut self, r: &mut Reader<'_>, shown: Option<Shown<'_>>, room: &mut i64) -> Option<()> {
        for _ in 0..r.count().ok()? {
            self.last += 1;
            self.push(Id { peer: BEFORE, local: self.last }, Thing::take(r, shown, room)?);
            // With something hidden there can be more than `MOST` (`Scene::fits`), but not so much.
            if self.is_over(ENDS * MOST, ENDS * ROOM) { *room = -1; return None; }
        }
        Some(())
    }
    /// The words of the texts among the things.
    fn take_words(&mut self, r: &mut Reader<'_>) -> Option<()> { self.take_some(r, |thing, of| { thing.words = Some(of.words().ok()?.into()); Some(()) }) }
    /// The proportions of some letters, unless their box has others.
    fn take_shapes(&mut self, r: &mut Reader<'_>) -> Option<()> {
        self.take_some(r, |thing, of| { thing.shape = of.point().ok().filter(|shape| shape.0 > 0 && shape.1 > 0 && is_like(*shape, size(thing.to)))?; Some(()) })
    }
    /// What `Drawing::some_to_bytes` gave of some letters, which `take` puts there. What a newer Gus Kit wrote in a way that this one
    /// does not know is left out.
    fn take_some(&mut self, r: &mut Reader<'_>, take: impl Fn(&mut Thing, &mut Reader<'_>) -> Option<()>) -> Option<()> {
        let spots: Vec<Spot> = self.chunks.iter().enumerate().flat_map(|(c, chunk)| chunk.things.iter().enumerate().filter(|(_, row)| !row.2.is_group()).map(move |(i, _)| (c, i))).collect();
        if r.count().ok()? as usize != spots.len() { return None; }
        let mut next = 0usize;
        for _ in 0..r.count().ok()? {
            next = next.checked_add(r.count().ok()? as usize)?;
            let long = r.count().ok()? as usize;
            let mut of = Reader::new(r.take(long).ok()?);
            let &(c, i) = spots.get(next)?;
            next += 1;
            let mut thing = (*self.chunks[c].things[i].2).clone();
            if thing.is_letters() && take(&mut thing, &mut of).is_some() && of.is_done() { self.set((c, i), thing); }
        }
        Some(())
    }
}
impl Scene {
    /// Whether it has no more things than a drawing keeps: `press` leaves none with more, and each side of a session has to
    /// have the same. Over what is hidden there can be more, up to what `take_things` takes.
    fn fits(&self) -> bool { !self.is_over(MOST, ROOM) || self.hides }
}
/// Some pieces, which can be the same as those of the `paper`.
fn take_pieces(r: &mut Reader<'_>, shown: Option<Shown<'_>>, paper: Option<&Paper>, room: &mut i64) -> Option<BTreeMap<Point, Arc<Piece>>> {
    let mut pieces = BTreeMap::new();
    for _ in 0..r.count().ok()? {
        let at = r.point().ok()?;
        // A place that a pixel of the drawing can have.
        if at.0.abs().max(at.1.abs()) > wire::FAR / TILE { return None; }
        let mut one = r.clone();
        let piece = match (one.count().ok()?, paper) {
            (ALL_ONE, _) => { *r = one; Arc::new(Piece::One(r.paint().ok()?.into(), r.point().ok()?)) }
            (AS_PAPER, Some(paper)) => { *r = one; paper.get(&at)?.clone() }
            _ => { spend(room, PIXELS as i64)?; Arc::new(Piece::Each(tile(r, at, shown)?)) }
        };
        pieces.insert(at, piece);
    }
    pieces.retain(|_, piece: &mut Arc<Piece>| !piece.is_bare());
    Some(pieces)
}
fn put_piece(piece: &Piece, b: &mut Vec<u8>) {
    match piece {
        Piece::One(paint, anchor) => { put_count(ALL_ONE, b); put_paint((*paint).into(), b); put_place(*anchor, b); }
        Piece::Each(tile) => put_tile(tile, b),
    }
}
/// How many pixels with a color for each a drawing in so many bytes can have. A piece of 4,096 can be a few bytes, so without
/// this a little of what comes from another computer would take all of the memory here. Whoever writes a drawing that needs more
/// adds zeros.
pub fn room(length: usize) -> i64 { length as i64 * 64 + (1 << 25) }
/// Take pixels from what there is room for.
pub(super) fn spend(room: &mut i64, pixels: i64) -> Option<()> { *room -= pixels; (*room >= 0).then_some(()) }

impl Drawing {
    /// All of it, as long as its memory asks for (`room`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::new();
        put_place((0, 0), &mut b);
        put_textures(&self.made(), &mut b);
        b.extend_from_slice(&self.paper_to_bytes());
        put_count(self.count() as u32, &mut b);
        for (_, _, thing) in self.scene.things() { thing.put(&mut b); }
        match self.tree_to_bytes() { Some((tree, _)) => { b.push(1); b.extend_from_slice(&tree); } None => b.push(0) }
        match self.words_to_bytes() { Some(words) => { b.push(1); b.extend_from_slice(&words); } None => b.push(0) }
        match self.shapes_to_bytes() { Some(shapes) => { b.push(1); b.extend_from_slice(&shapes); } None => b.push(0) }
        let back = self.back_to_bytes();
        if let Some(back) = &back { b.extend_from_slice(back); }
        let missing = self.pixels() - room(b.len());
        if missing > 0 { b.resize(b.len() + usize::from(back.is_none()) + missing as usize / 64 + 1, 0); }
        b
    }
    /// Whether the paper has a piece as the background has it.
    fn is_as_paper(&self, at: &Point, piece: &Arc<Piece>) -> bool { self.scene.paper.get(at).is_some_and(|paper| Arc::ptr_eq(paper, piece) || paper.digest() == piece.digest()) }
    /// The textures that people made and that it is painted with, if there are any.
    pub fn textures_to_bytes(&self) -> Option<Vec<u8>> {
        let made = self.made();
        if made.is_empty() { return None; }
        let mut b = Vec::new();
        put_textures(&made, &mut b);
        Some(b)
    }
    /// The background alone, if there is one.
    pub fn back_to_bytes(&self) -> Option<Vec<u8>> {
        let back = &self.scene.back;
        if back.is_empty() { return None; }
        let mut b = Vec::new();
        put_count(back.len() as u32, &mut b);
        for (at, piece) in back.iter() {
            put_place(*at, &mut b);
            if self.is_as_paper(at, piece) { put_count(AS_PAPER, &mut b); } else { put_piece(piece, &mut b); }
        }
        Some(b)
    }
    /// The paper alone: its paint, and its pieces.
    pub fn paper_to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::new();
        put_paint(self.scene.base.into(), &mut b);
        put_count(self.scene.paper.len() as u32, &mut b);
        for (at, piece) in self.scene.paper.iter() { put_place(*at, &mut b); put_piece(piece, &mut b); }
        b
    }
    /// The things alone, the lowest first, some at a time: each time how many, and they themselves, with one that brings
    /// the bytes to `large` as the last.
    pub fn things_to_bytes(&self, large: usize) -> impl Iterator<Item = Vec<u8>> + '_ {
        let mut things = self.scene.things();
        std::iter::from_fn(move || {
            let (mut count, mut b) = (0, Vec::new());
            while b.len() < large { let Some((_, _, thing)) = things.next() else { break }; thing.put(&mut b); count += 1; }
            let mut all = Vec::with_capacity(b.len() + 4);
            put_count(count, &mut all);
            all.append(&mut b);
            (count > 0).then_some(all)
        })
    }
    /// What its texts say, if there are any that can be set again.
    pub fn words_to_bytes(&self) -> Option<Vec<u8>> { self.some_to_bytes(|thing, b| { wire::put_words(thing.kept_words()?, b); Some(()) }) }
    /// The proportions of its letters whose boxes say others, if there are any.
    pub fn shapes_to_bytes(&self) -> Option<Vec<u8>> { self.some_to_bytes(|thing, b| { put_place(thing.kept_shape()?, b); Some(()) }) }
    /// What `put` gives of some of the things, if it gives any.
    fn some_to_bytes(&self, put: impl Fn(&Thing, &mut Vec<u8>) -> Option<()>) -> Option<Vec<u8>> {
        let (mut all, mut count, mut next) = (Vec::new(), 0, 0);
        for (at, mut b) in self.scene.things().zip(0u32..).filter_map(|((_, _, thing), at)| { let mut b = Vec::new(); put(thing, &mut b)?; Some((at, b)) }) {
            put_count(at - next, &mut all);
            put_count(b.len() as u32, &mut all);
            all.append(&mut b);
            (count, next) = (count + 1, at + 1);
        }
        if count == 0 { return None; }
        let mut b = Vec::new();
        put_count(self.count() as u32, &mut b);
        put_count(count, &mut b);
        b.append(&mut all);
        Some(b)
    }
    /// How many things it has, without the groups.
    pub fn count(&self) -> usize { self.scene.things().count() }
    /// How many of its pixels have a color for each in memory: those of its pictures, of the paper on which something is, and
    /// of a background under that.
    pub fn pixels(&self) -> i64 {
        let own = self.scene.back.iter().filter(|(at, piece)| !self.is_as_paper(at, piece)).map(|(_, piece)| piece);
        let paper = self.scene.paper.values().chain(own).filter(|piece| matches!(***piece, Piece::Each(_))).count() * PIXELS;
        let pictures = self.scene.all().filter_map(|(_, _, thing)| match &thing.form { Form::Picture(image) => Some(image.size()), _ => None });
        paper as i64 + pictures.map(|(w, h)| i64::from(w) * i64::from(h)).sum::<i64>()
    }
    /// The SHA-256 of all of it: the paper, its background, and each thing, in their order, also where another hides it, and
    /// the tree. The numbers of the things are not in it, for a new session changes those alone.
    pub fn state(&self) -> [u8; 32] {
        *self.state.get_or_init(|| {
            let mut b = Vec::new();
            put_paint(self.scene.base.into(), &mut b);
            // Each part keeps its own: a stroke over a photo takes the photo's no second time.
            for paper in [&self.scene.paper, &self.scene.back].into_iter().enumerate().filter(|(i, paper)| *i == 0 || !paper.is_empty()).map(|(_, paper)| paper) {
                b.extend_from_slice(paper.digest.get_or_init(|| {
                    let mut b = Vec::new();
                    for (at, piece) in paper.iter() { put_place(*at, &mut b); b.extend_from_slice(&piece.digest()); }
                    gus_image::sha256::sha256(&b)
                }));
            }
            for (_, _, thing) in self.scene.all() { b.extend_from_slice(thing.digest()); }
            self.scene.put_tree(&mut b);
            gus_image::sha256::sha256(&b)
        })
    }
    /// The drawing that `to_bytes` gave; `None` for bytes that are none, or that ask for more memory than they may.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader::new(bytes);
        r.point().ok()?;
        take_textures(&mut r)?;
        let mut all = Gathered::new(room(bytes.len()));
        all.scene.take_paper(LAYOUT, &mut r, None, &mut all.room)?;
        all.scene.take_things(&mut r, None, &mut all.room)?;
        match r.u8().ok()? { 0 => {} 1 => all.scene.take_tree(&mut r)?, _ => return None }
        match r.u8().ok()? { 0 => {} 1 => all.scene.take_words(&mut r)?, _ => return None }
        match r.u8().ok()? { 0 => {} 1 => all.scene.take_shapes(&mut r)?, _ => return None }
        if !all.fits() { return None; }
        if r.is_done() { return Some(all.drawing()); }
        all.scene.back = Arc::new(take_pieces(&mut r, None, Some(&all.scene.paper), &mut all.room)?.into());
        let mut zeros = usize::from(all.scene.back.is_empty());
        while !r.is_done() { if r.u8().ok()? != 0 { return None; } zeros += 1; }
        // Zeros that no memory asks for are no part of a drawing.
        (zeros == 0 || room(bytes.len()) - all.room > room(bytes.len() - zeros)).then(|| all.drawing())
    }
    /// The drawing in a PNG of before, in that layout, and where the picture lies on it. `shown` are the width, the height, and the
    /// pixels of that, if it shows any of the drawing. `room` is how many pixels it can have, and below 0 once it has more.
    pub fn of_before(layout: u8, bytes: &[u8], shown: Option<(Point, &[u8])>, room: &mut i64) -> Option<(Self, Point)> {
        let mut r = Reader::new(bytes);
        let corner = r.point().ok()?;
        let shown = match shown { Some(((w, h), rgb)) => Some(Shown { area: Area::new(corner.0, corner.1, w, h), rgb }).filter(|_| rgb.len() as i64 == 3 * i64::from(w) * i64::from(h)), None => None };
        let mut scene = Scene::default();
        scene.take_paper(layout, &mut r, shown, room)?;
        scene.take_things(&mut r, shown, room)?;
        r.is_done().then(|| (Self { scene, ..Self::default() }, corner))
    }
    /// What a picture of before shows as the paper itself, white where nothing was.
    pub fn on_paper(picture: &Canvas) -> Self {
        let (w, h) = picture.dimensions();
        let mut drawing = Self::default();
        let mut rows: BTreeMap<Point, Vec<Row>> = BTreeMap::new();
        picture.each_run(None, |run| {
            if run.material == 0 && run.color == [255; 3] { return; }
            let (y, x) = (run.y as i32, run.x as i32..(run.x + run.width) as i32);
            for i in x.start / TILE..=(x.end - 1) / TILE { rows.entry((i, y / TILE)).or_default().push((y, x.start.max(i * TILE)..x.end.min((i + 1) * TILE))); }
        });
        let pieces = rows.into_iter().map(|(at, rows)| {
            let mut tile = Canvas::bare(TILE as usize, TILE as usize);
            let corner = (at.0 * TILE, at.1 * TILE);
            for (y, x) in rows { tile.copy(picture, (-corner.0, -corner.1), &(x.start - corner.0..x.end.min(w as i32) - corner.0, y - corner.1..(y + 1).min(h as i32) - corner.1)); }
            (at, Arc::new(Piece::Each(tile)))
        }).collect::<BTreeMap<_, _>>();
        drawing.scene.paper = Arc::new(pieces.into());
        drawing
    }
}
/// The runs of a piece, by what each is.
fn put_tile(tile: &Canvas, b: &mut Vec<u8>) {
    #[derive(PartialEq)]
    enum Kind { Bare, One([u8; 3]), Moves([u8; 3], u8, Point) }
    let mut kinds: Vec<(Kind, usize)> = Vec::new();
    tile.each_run(None, |run| {
        let kind = if run.material == BARE { Kind::Bare } else if run.material != 0 { Kind::Moves(run.color, run.material, run.anchor) } else { Kind::One(run.color) };
        match kinds.last_mut() { Some((last, n)) if *last == kind => *n += run.width, _ => kinds.push((kind, run.width)) }
    });
    let mut i = 0;
    while let Some((kind, n)) = kinds.get(i) {
        // Colors that change all the time go without a length for each.
        let raw = kinds[i..].iter().take_while(|(kind, n)| *n < 3 && matches!(kind, Kind::One(_))).count();
        if raw > 1 {
            put_count(kinds[i..i + raw].iter().map(|(_, n)| *n as u32).sum::<u32>() << 3 | 4, b);
            for (kind, n) in &kinds[i..i + raw] { if let Kind::One(color) = kind { for _ in 0..*n { b.extend_from_slice(color); } } }
            i += raw;
            continue;
        }
        let head = |kind: u32, b: &mut Vec<u8>| put_count((*n as u32) << 3 | kind, b);
        match kind {
            Kind::Bare => head(0, b),
            Kind::One(color) => { head(2, b); b.extend_from_slice(color); }
            Kind::Moves(color, material, anchor) => { head(3, b); b.push(*material); b.extend_from_slice(color); put_place(*anchor, b); }
        }
        i += 1;
    }
}
fn tile(r: &mut Reader<'_>, (i, j): Point, shown: Option<Shown<'_>>) -> Option<Canvas> {
    let mut tile = Canvas::bare(TILE as usize, TILE as usize);
    let mut next = 0;
    while next < PIXELS {
        let head = r.count().ok()?;
        let (n, kind) = ((head >> 3) as usize, head & 7);
        if n == 0 || n > PIXELS - next { return None; }
        // The stretches of it on each row.
        let mut rows = Vec::new();
        let mut from = next;
        while from < next + n {
            let to = (next + n).min((from / TILE as usize + 1) * TILE as usize);
            let (y, x) = ((from / TILE as usize) as i32, (from % TILE as usize) as i32);
            rows.push((y, x..x + (to - from) as i32));
            from = to;
        }
        next += n;
        let mut pixels = |pixel: &mut dyn FnMut(i32, i32) -> Option<[u8; 3]>| -> Option<()> {
            for (y, x) in &rows { for x in x.clone() { let color = pixel(x, *y)?; tile.paint_rows((0, 0), &[(*y, x..x + 1)], Paint::plain(color), (0, 0)); } }
            Some(())
        };
        match kind {
            0 => {}
            1 => pixels(&mut |x, y| {
                let (at, Shown { area, rgb }) = ((i * TILE + x, j * TILE + y), shown?);
                if !area.has(at) { return None; }
                let from = ((at.1 - area.y) as usize * area.w as usize + (at.0 - area.x) as usize) * 3;
                rgb.get(from..from + 3)?.try_into().ok()
            })?,
            2 => { let color = r.array().ok()?; tile.paint_rows((0, 0), &rows, Paint::plain(color), (0, 0)); }
            3 => {
                let (material, color) = (r.u8().ok()?, r.array().ok()?);
                let anchor = r.point().ok()?;
                tile.paint_rows((0, 0), &rows, Paint::moving(material, color)?, anchor);
            }
            4 => pixels(&mut |_, _| r.array().ok())?,
            _ => return None,
        }
    }
    Some(tile)
}
impl Thing {
    fn digest(&self) -> &[u8; 32] {
        self.digest.get_or_init(|| {
            let mut b = Vec::new();
            if let Form::Picture(image) = &self.form {
                // It keeps its own, however often it is moved, drawn on, and erased.
                b.push(8);
                put_place(image.size(), &mut b);
                b.extend_from_slice(&image.pixels().digest());
            } else { self.put_form(&mut b); }
            self.put_rest(&mut b);
            if let Some(words) = self.kept_words() { wire::put_words(words, &mut b); }
            if let Some(shape) = self.kept_shape() { put_place(shape, &mut b); }
            self.note.put_all(&mut b);
            gus_image::sha256::sha256(&b)
        })
    }
    fn put(&self, b: &mut Vec<u8>) {
        self.put_form(b);
        self.put_rest(b);
    }
    fn put_form(&self, b: &mut Vec<u8>) {
        match &self.form {
            Form::Picture(image) => {
                b.push(8);
                let (w, h) = image.size();
                put_place((w, h), b);
                each_piece(w, h, |at| {
                    let mut tile = Canvas::bare(TILE as usize, TILE as usize);
                    tile.copy(image.pixels(), (-at.0 * TILE, -at.1 * TILE), &(0..TILE, 0..TILE));
                    put_tile(&tile, b);
                    Some(())
                });
            }
            // No drawing has one among its things: it is a part of the tree.
            Form::Group => b.push(10),
            Form::Stroke(points) => { b.push(0); put_points(points, b); }
            Form::Shape(tool, points) => { b.push(*tool); put_points(points, b); }
            Form::Letters(parts) => {
                b.push(7);
                put_count(parts.len() as u32, b);
                for part in parts.iter() { put_area(part.area, b); put_count(part.bytes.len() as u32, b); b.extend_from_slice(&part.bytes); }
            }
        }
    }
    fn put_rest(&self, b: &mut Vec<u8>) {
        let has = |on: bool, bit: u8| u8::from(on) << bit;
        b.extend_from_slice(&[self.width, has(self.line.is_some(), 0) | has(self.inside.is_some(), 1) | has(self.edge.is_some(), 2) | has(self.whole, 3)]);
        for ink in [self.line, self.inside].iter().flatten() { put_ink(ink, b); }
        if let Some((by, ink)) = &self.edge { b.push(*by); put_ink(ink, b); }
        put_area(self.to, b);
        put_place(self.shift, b);
        put_count(self.marks.len() as u32, b);
        for mark in &self.marks {
            put_area(mark.base, b);
            match &mark.what {
                What::Cut { points, width } => { b.extend_from_slice(&[0, *width]); put_points(points, b); }
                What::Pour { rows, ink, over } => {
                    b.push(if *over { 2 } else { 1 });
                    put_ink(ink, b);
                    put_count(rows.len() as u32, b);
                    let mut last = (0, 0);
                    for (y, x) in rows.iter() {
                        put_place((x.start - last.0, y - last.1), b);
                        put_count(x.len() as u32, b);
                        last = (x.start, *y);
                    }
                }
            }
        }
    }
    fn take(r: &mut Reader<'_>, shown: Option<Shown<'_>>, room: &mut i64) -> Option<Self> {
        let points = |r: &mut Reader<'_>| Some(Arc::<[Point]>::from(r.points(usize::MAX).ok().filter(|points| !points.is_empty())?));
        let form = match r.u8().ok()? {
            8 => {
                let (w, h) = r.point().ok()?;
                if w < 1 || h < 1 || i64::from(w) * i64::from(h) > LARGEST { return None; }
                spend(room, i64::from(w) * i64::from(h))?;
                return Self::take_picture(r, (w, h), shown);
            }
            0 => Form::Stroke(points(r)?),
            tool @ (2..=4 | 9) => Form::Shape(tool, points(r).filter(|points| if tool == 9 { points.len() > 1 } else { points.len() == 2 })?),
            7 => {
                let mut parts = Vec::new();
                for _ in 0..r.count().ok()? {
                    let area = r.area().ok()?;
                    let n = r.count().ok()? as usize;
                    let bytes = r.take(n).ok()?;
                    if !libcollab::coverage::fits(bytes, u16::try_from(area.w).ok()?, u16::try_from(area.h).ok()?) { return None; }
                    parts.push(written::Part::new(area, bytes.into()));
                }
                Form::Letters(parts.into())
            }
            _ => return None,
        };
        let ink = |r: &mut Reader<'_>| Some(Ink { paint: r.paint().ok()?.into(), since: r.point().ok()? });
        let [width, has] = r.array().ok()?;
        // As wide as in an operation (`Look`): a template on a large canvas has wider lines than anybody chooses.
        if width == 0 || has > 15 || has & 3 == 0 { return None; }
        let line = if has & 1 != 0 { Some(ink(r)?) } else { None };
        let inside = if has & 2 != 0 { Some(ink(r)?) } else { None };
        let edge = if has & 4 != 0 { Some((r.u8().ok().filter(|by| *by > 0)?, ink(r)?)) } else { None };
        let mut thing = Self::new(form, &Look { width, line: line.map(|ink| ink.paint.into()), inside: inside.map(|ink| ink.paint.into()), edge: None })?;
        (thing.inside, thing.edge, thing.line, thing.whole) = (inside, edge, line, has & 8 != 0);
        thing.take_rest(r)
    }
    /// A picture's pieces, and what every thing ends with. Its pieces can be what the drawing's picture shows, whose
    /// place on it only the box says that comes after them.
    fn take_picture(r: &mut Reader<'_>, (w, h): Point, shown: Option<Shown<'_>>) -> Option<Self> {
        let start = r.clone();
        let skip = |r: &mut Reader<'_>| each_piece(w, h, |_| skip_tile(r));
        skip(r)?;
        let [width, has] = r.array().ok()?;
        if (width, has) != (1, 0) { return None; }
        let to = r.clone().area().ok()?;
        let mut pixels = Canvas::new(w as usize, h as usize);
        let shown = shown.map(|shown| Shown { area: shown.area.moved((-to.x, -to.y)), ..shown });
        let mut from = start;
        each_piece(w, h, |at| { pixels.copy(&tile(&mut from, at, shown)?, (at.0 * TILE, at.1 * TILE), &(0..w, 0..h)); Some(()) })?;
        Self::picture(pixels.into(), to)?.take_rest(r)
    }
    fn take_rest(mut self, r: &mut Reader<'_>) -> Option<Self> {
        let points = |r: &mut Reader<'_>| Some(Arc::<[Point]>::from(r.points(usize::MAX).ok().filter(|points| !points.is_empty())?));
        let ink = |r: &mut Reader<'_>| Some(Ink { paint: r.paint().ok()?.into(), since: r.point().ok()? });
        let thing = &mut self;
        (thing.to, thing.shift) = (r.area().ok()?, r.point().ok()?);
        thing.find_shape();
        for _ in 0..r.count().ok()? {
            let base = r.area().ok()?;
            let what = match r.u8().ok()? {
                0 => What::Cut { width: r.u8().ok()?.max(1), points: points(r)? },
                over @ (1 | 2) => {
                    let ink = ink(r)?;
                    let (mut rows, mut last) = (Vec::new(), (0i32, 0i32));
                    for _ in 0..r.count().ok()? {
                        let step = r.point().ok()?;
                        last = (last.0.checked_add(step.0)?, last.1.checked_add(step.1)?);
                        let long = r.count().ok()?.min(wire::FAR as u32) as i32;
                        if last.0.abs().max(last.1.abs()) > wire::FAR { return None; }
                        rows.push((last.1, last.0..last.0 + long));
                    }
                    if !extent(&rows).is_none_or(fits) || !rows.is_sorted_by_key(|(y, x)| (*y, x.start)) { return None; }
                    What::Pour { rows: rows.into(), ink, over: over == 2 }
                }
                _ => return None,
            };
            thing.marks.push(Mark { base, what });
        }
        (fits(self.to) && self.marks.len() < usize::from(Slot::MAX - MARKS)).then_some(self)
    }
}
/// The pieces of a picture of that size, in their order.
fn each_piece(w: i32, h: i32, mut to: impl FnMut(Point) -> Option<()>) -> Option<()> {
    for j in 0..(h + TILE - 1) / TILE { for i in 0..(w + TILE - 1) / TILE { to((i, j))?; } }
    Some(())
}
/// Pass over a piece.
fn skip_tile(r: &mut Reader<'_>) -> Option<()> {
    let mut next = 0;
    while next < PIXELS {
        let head = r.count().ok()?;
        let (n, kind) = ((head >> 3) as usize, head & 7);
        if n == 0 || n > PIXELS - next { return None; }
        next += n;
        match kind { 0 | 1 => {} 2 => { r.take(3).ok()?; } 3 => { r.take(4).ok()?; r.point().ok()?; } 4 => { r.take(3 * n).ok()?; } _ => return None }
    }
    Some(())
}
