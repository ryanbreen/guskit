//! The textures that people made, as a drawing has them: which of them it is painted with, and all that is painted with one at
//! once made to show a change of that.
use super::*;

/// The texture and the color of a paint that names one.
pub(super) type Made = (u8, [u8; 3]);

impl Thing {
    /// The same with each paint that is so in place of another, and an outline of one color in that of another where any of its paints changed;
    /// `None` where none did. Its pattern goes on from where it was.
    fn swapped(&self, is: impl Fn(Paint) -> bool, to: Paint, edge: [[u8; 3]; 2]) -> Option<Self> {
        if !self.inks().any(|ink| is(ink.paint)) { return None; }
        let mut new = self.clone().renewed();
        new.digest = OnceLock::new();
        let line = |ink: &mut Ink| if is(ink.paint) { ink.paint = to; } else if ink.paint == Paint::plain(edge[0]) { ink.paint = Paint::plain(edge[1]); };
        for ink in new.line.iter_mut().chain(&mut new.inside).chain(new.edge.as_mut().map(|(_, ink)| ink)) { line(ink); }
        for mark in &mut new.marks { if let What::Pour { ink, .. } = &mut mark.what { if is(ink.paint) { ink.paint = to; } } }
        Some(new)
    }
}
impl Drawing {
    /// The textures that people made and that any of it is painted with.
    pub fn made(&self) -> BTreeSet<Made> {
        let mut made = BTreeSet::new();
        let mut add = |paint: Paint| if paint.is_own() { made.insert((paint.texture, paint.color)); };
        add(self.scene.base);
        for piece in self.scene.paper.values().chain(self.scene.back.values()) {
            match &**piece { Piece::One(paint, _) => add(*paint), Piece::Each(canvas) => canvas.made().into_iter().for_each(&mut add) }
        }
        for ink in self.scene.things().flat_map(|(_, _, thing)| thing.inks()) { add(ink.paint); }
        made
    }
    /// Paint all with a texture that somebody changed that is painted with it as it was, or with any that it was before.
    pub(super) fn swap(&mut self, to: Paint, edge: [[u8; 3]; 2]) {
        let Some(family) = to.family() else { return };
        let is = |paint: Paint| paint.family() == Some(family) && paint != to;
        if is(self.scene.base) { self.scene.base = to; }
        for paper in [&mut self.scene.paper, &mut self.scene.back] {
            let old: Vec<(Point, Arc<Piece>)> = paper.iter().filter(|(_, piece)| match &***piece { Piece::One(paint, _) => is(*paint), Piece::Each(canvas) => canvas.made().into_iter().any(is) }).map(|(at, piece)| (*at, piece.clone())).collect();
            if old.is_empty() { continue; }
            let pieces = Paper::change(paper);
            for (at, piece) in old {
                let new = match &*piece { Piece::One(_, anchor) => Piece::One(to, *anchor), Piece::Each(canvas) => { let mut canvas = canvas.clone(); canvas.swap(is, to); Piece::Each(canvas) } };
                pieces.insert(at, Arc::new(new));
            }
        }
        let new: Vec<(Spot, Thing)> = self.scene.chunks.iter().enumerate().flat_map(|(c, chunk)| chunk.things.iter().enumerate().map(move |(i, thing)| ((c, i), thing)))
            // What somebody hid changes too, and what somebody locked stays as it is.
            .filter(|(_, row)| !row.2.note.fast).filter_map(|(spot, (_, _, thing))| Some((spot, thing.swapped(is, to, edge)?))).collect();
        for (spot, thing) in new { self.scene.set(spot, thing); }
    }
}
