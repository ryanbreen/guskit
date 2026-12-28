//! The Select tool: which thing of the drawing this user has chosen, what the pointer takes hold of on it, and what the
//! hand makes of it.
//!
//! A chosen thing has a box with a handle at each corner and at each side, and a line or a polygon a mark on each of its
//! own points. A handle, the box's line, and the outline of a shape pull at the box: the side or the corner that is
//! nearest goes with the hand, and the opposite one stays. Any other part of it moves it.
//!
//! No handle changes the shape of a letter. A text with its words has handles at its left and its right side and at its
//! corners, and they say how wide its box is: its letters go into lines of that length, and the box is as high as those. Any
//! other letters keep their proportions while they grow.
//!
//! What a hand does is one `Change`, which says how the thing is afterwards, reckoned from how it was at the press. So
//! pulling back and forth loses nothing, and all of a drag is one step of undo. It is no part of the drawing until the
//! hand lets go (`App::commit`); until then the screen shows it (`Screen::follow`).
//!
//! The box, the handles, and the marks are in the window's device pixels, so they are as large at every zoom, and a press
//! is held against them where the window shows them. What becomes of the thing is in the drawing's pixels.
use super::{canvas::{shape::Style, textures::{edge, Paint}, Point}, collab, scene::{beside, Drawing, Thing}, view::View, Clip};
use libcollab::wire::{Area, Change, DrawOp, Id, Look, Row, MAX_ROOM, MAX_ROWS};

/// How far a handle reaches from its middle, and how far from it a press still takes it, in logical units like all of
/// these: a child's hand is not exact.
pub const HANDLE: i32 = 9;
const TAKES: i32 = 16;
/// The same for the mark on a point.
pub const POINT: i32 = 8;
/// How far the box keeps from the thing, and from one whose points have marks of their own.
const ROOM: (i32, i32) = (8, 24);
/// The smallest box, so that its corners stay apart.
const LEAST: i32 = 44;
/// How near to an outline, or to the box's line, a press takes it.
const NEAR: i32 = 6;
/// How far the pointer moves with the button down before that is a drag.
const DRAG: i32 = 3;
/// A thing is pulled no smaller than this, unless it was, and no larger than that, in the drawing's pixels.
const SMALLEST: i32 = 6;
const LARGEST: i32 = 1 << 20;

/// What the pointer has hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Move,
    /// A side or a corner of the box: -1, 0, or 1 across and down.
    Pull(i32, i32),
    /// One of the thing's own points.
    Point(usize),
}
impl Grip {
    pub fn pointer(self) -> libbui::pointer::Shape {
        use libbui::pointer::Shape;
        match self {
            Self::Pull(0, _) => Shape::ResizeRows,
            Self::Pull(_, 0) => Shape::ResizeColumns,
            Self::Pull(x, y) if x == y => Shape::ResizeFalling,
            Self::Pull(..) => Shape::ResizeRising,
            Self::Move | Self::Point(_) => Shape::Hand,
        }
    }
}

/// The box round a thing where the window shows it.
pub fn frame(thing: &Thing, view: &View) -> Area {
    let b = thing.frame();
    let part = view.part(Clip::new(b.x, b.y, b.w, b.h));
    let room = view.scale * if thing.points().is_some() { ROOM.1 } else { ROOM.0 };
    let grow = |size: i32| (LEAST * view.scale - size - 2 * room).max(0);
    let (across, down) = (grow(part.w), grow(part.h));
    Area::new(part.x - room - across / 2, part.y - room - down / 2, part.w + 2 * room + across, part.h + 2 * room + down)
}
/// Whether the letters of a thing go into other lines when somebody pulls at it.
fn flows(thing: &Thing) -> bool { thing.kept_words().is_some() }
/// Whether a hand can pull at the sides of a thing's box, and at its top and its foot. The lines of a text say how high it
/// is, and one that cannot be set here (`Select::sets`) is only moved.
fn pulls(thing: &Thing, sets: bool) -> (bool, bool) { if flows(thing) { (sets, false) } else { thing.stretches() } }
/// The middles of the handles of a thing's box, each with what it pulls. A side too short for one between those of its
/// corners has none.
pub fn handles(thing: &Thing, frame: Area, scale: i32, sets: bool) -> Vec<(Point, Grip)> {
    let (wide, high) = pulls(thing, sets);
    let mut all = Vec::new();
    for (gx, gy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
        // A line that is level has nothing to pull up or down. The corners of a text make it wider, too.
        if gx != 0 && !wide || gy != 0 && !high && (gx == 0 || !flows(thing)) { continue; }
        if gx == 0 && frame.w < 6 * HANDLE * scale || gy == 0 && frame.h < 6 * HANDLE * scale { continue; }
        all.push(((frame.x + (frame.w - 1) * (gx + 1) / 2, frame.y + (frame.h - 1) * (gy + 1) / 2), Grip::Pull(gx, gy)));
    }
    all
}
/// How far a press may be from an outline, in the drawing's pixels: less on something small, which must still be there to
/// be moved.
fn near(thing: &Thing, view: &View) -> i32 {
    let place = thing.place();
    let line = thing.look().line.map_or(0, |_| i32::from(thing.look().width) / 2);
    line.max(view.units(NEAR).min(place.w.min(place.h) / 10)).max(1)
}
/// The side or the corner of a thing's box that is nearest to a place on its outline.
fn nearest(thing: &Thing, at: Point) -> Grip {
    let place = thing.place();
    let (wide, high) = thing.stretches();
    // How far across the box, in 256ths, and how far that is from the nearer side.
    let part = |at: i32, from: i32, size: i32| { let p = (i64::from(at - from) * 256 / i64::from(size.max(1))).clamp(0, 256); (if p < 128 { -1 } else { 1 }, p.min(256 - p)) };
    let ((x, dx), (y, dy)) = (part(at.0, place.x, place.w), part(at.1, place.y, place.h));
    match (wide, high) {
        (true, true) if dx < 60 && dy < 60 => Grip::Pull(x, y),
        (true, true) if dx <= dy => Grip::Pull(x, 0),
        (_, true) => Grip::Pull(0, y),
        (true, false) => Grip::Pull(x, 0),
        (false, false) => Grip::Move,
    }
}
/// What a press on the outline of a thing takes hold of, if it is there.
fn outline(thing: &Thing, view: &View, at: Point) -> Option<Grip> { (thing.is_closed() && thing.passes(at, near(thing, view))).then(|| nearest(thing, at)) }
/// Whether a thing shows anything in a box of the drawing that a press at `at` means.
fn covers(thing: &Thing, view: &View, at: Point) -> bool { thing.covers(Area::new(at.0, at.1, 1 << view.level(), 1 << view.level())) }
/// What a press at a place of the window takes hold of on a chosen thing, without regard to what lies over it: a mark or a
/// handle, its outline, or the line of its box.
pub fn grip(thing: &Thing, view: &View, at: Point, sets: bool) -> Option<Grip> {
    let (frame, scale, place) = (frame(thing, view), view.scale, view.place(at.0, at.1));
    let away = |p: Point| { let (x, y) = (i64::from(p.0 - at.0), i64::from(p.1 - at.1)); x * x + y * y };
    let points = thing.points().unwrap_or_default().into_iter().enumerate().map(|(i, p)| (view.spot(p), Grip::Point(i)));
    let near = points.chain(handles(thing, frame, scale, sets)).map(|(p, grip)| (away(p), grip)).min_by_key(|(away, _)| *away);
    // On the thing itself only the mark is taken where the thing is small, for the rest of it to move it.
    let small = view.long(thing.place().w.min(thing.place().h));
    let takes = if covers(thing, view, place) { (TAKES * scale).min((small / 5).max(POINT * scale)) } else { TAKES * scale };
    if let Some((_, grip)) = near.filter(|(away, _)| *away <= i64::from(takes) * i64::from(takes)) { return Some(grip); }
    outline(thing, view, place).or_else(|| {
        let on = |v: i32, side: i32| (v - side).abs() <= NEAR * scale;
        let (left, right, top, foot) = (on(at.0, frame.x), on(at.0, frame.x + frame.w - 1), on(at.1, frame.y), on(at.1, frame.y + frame.h - 1));
        let (wide, high) = pulls(thing, sets);
        let beside = frame.wider(NEAR * scale).has(at);
        if beside && wide && (left || right) { Some(Grip::Pull(if left { -1 } else { 1 }, 0)) }
        else if beside && high && (top || foot) { Some(Grip::Pull(0, if top { -1 } else { 1 })) } else { None }
    })
}

/// What becomes of a thing that was as `start` when the hand took it by `grip` and moved by `by` since: with `even`,
/// it keeps its proportions, as letters always do. A text whose lines can be others gets a box as wide as that, and no less
/// than `least`.
pub fn moved(start: &Thing, grip: Grip, by: Point, even: bool, least: i32) -> Change {
    let (place, shift) = (start.place(), start.shift());
    if let (Grip::Pull(gx, _), Some(words)) = (grip, start.words()) {
        let (at, wide) = ((words.area.x, words.area.y), words.area.w);
        let width = (wide + gx * by.0).clamp(least, MAX_ROOM.max(least));
        return Change::Box { at: (if gx < 0 { at.0 + wide - width } else { at.0 }, at.1), width };
    }
    let even = even || start.is_letters();
    match grip {
        Grip::Point(n) => {
            let mut points = start.points().unwrap_or_default();
            if let Some(p) = points.get_mut(n) { *p = (p.0 + by.0, p.1 + by.1); }
            Change::Points(points.into())
        }
        Grip::Move => Change::Move { to: (place.x + by.0, place.y + by.1), shift: (shift.0 + by.0, shift.1 + by.1) },
        Grip::Pull(gx, gy) => {
            let (wide, high) = start.stretches();
            let size = |size: i32, g: i32, by: i32| (size + g * by).clamp(size.min(SMALLEST), LARGEST.max(size));
            let (mut w, mut h) = (size(place.w, gx, by.0), size(place.h, gy, by.1));
            if even && wide && high && (w, h) != (place.w, place.h) {
                let (across, down) = start.proportions();
                // The larger of the two goes with the hand, and the other one after it.
                if gy == 0 || gx != 0 && i64::from(w) * i64::from(place.h) >= i64::from(h) * i64::from(place.w) { h = beside(w, across, down).min(LARGEST.max(place.h)); } else { w = beside(h, down, across).min(LARGEST.max(place.w)); }
            }
            // The opposite side stays; one that only follows grows to both sides.
            let at = |at: i32, old: i32, new: i32, g: i32| match g { 1 => at, 0 => at - (new - old) / 2, _ => at + old - new };
            Change::Place { to: Area::new(at(place.x, place.w, w, gx), at(place.y, place.h, h, gy), w, h), shift }
        }
    }
}

/// Whether a hand can make that of a thing: a session takes it, and some of it still shows, for the hand to take again.
/// `new` is the thing then.
fn is_good(start: &Thing, change: &Change, new: Option<Thing>) -> bool { change.valid() && new.is_some_and(|new| new.shows() || !start.shows()) }

/// The style of a thing as the palette shows it.
pub fn style(thing: &Thing) -> Style { if thing.look().line.is_none() { Style::Filled } else if thing.is_full() { Style::Both } else { Style::Outline } }
/// A look with another paint: that of the inside if there is one, with an outline that was its darker shade, or that
/// of the line.
pub fn painted(thing: &Thing, paint: Paint) -> Look {
    let (old, mut look) = (thing.paint(), thing.look());
    let to = Some(paint.into());
    if thing.is_full() {
        look.inside = to;
        if look.line == Some(Paint::plain(edge(old)).into()) { look.line = Some(Paint::plain(edge(paint)).into()); }
    } else { look.line = to; }
    look
}
/// A look with a line as wide as that.
pub fn widened(thing: &Thing, width: i32) -> Look { Look { width: width.clamp(1, 255) as u8, ..thing.look() } }
/// A look in another style. A line that only a line can show in one gets the width that such a texture needs.
pub fn styled(thing: &Thing, style: Style) -> Look { Look { edge: thing.look().edge, ..collab::look(thing.look().width.into(), style, thing.paint()) } }

/// What this user chose, and what the hand is doing with it.
#[derive(Default)]
pub struct Select {
    pub id: Option<Id>,
    drag: Option<Drag>,
    pub hold: Option<Hold>,
    pub pack: Option<Pack>,
    /// The arrow key that moved it last: its release ends that step, and no other key's does.
    pub arrow: u32,
    /// The color and the texture that this user painted with before a chosen thing showed its own in the palette, and the font
    /// and the size of the letters.
    pub own: Option<(u16, u8, u8, Option<[u8; 3]>, u8, [u8; 3])>,
    pub letters: Option<(usize, usize)>,
    /// Whether the letters of the chosen thing can be set again: it has its words, and their font is here.
    pub sets: bool,
    /// The last press on a thing: when, where in the window, and on which one. A second one soon after it writes on a text.
    pub pressed: Option<(u64, Point, Id)>,
    /// The part of the window that the box and the marks took on the last frame.
    pub marked: Option<Clip>,
}
/// The hand, since a press. `over` is another thing that shows where it took hold of this one, and `least` is how narrow the
/// box of a text can be.
struct Drag { grip: Grip, from: Point, start: Thing, moves: bool, over: Option<Id>, least: i32 }
/// A change that is not on the drawing yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    pub id: Id,
    pub change: Change,
    /// Its number once it was sent to a session's host, which has not answered yet: until then it stays in hand, for the
    /// thing not to jump back.
    pub sent: Option<u32>,
}
/// All of a chosen group, which the hand moves by one thing in it: `rows` are the group, or what a filter shows of it.
#[derive(Clone)]
pub struct Pack {
    rows: Vec<Id>,
    under: Id,
    from: Point,
    by: Point,
    down: bool,
    moves: bool,
    /// As in a `Hold`.
    pub sent: Option<u32>,
    /// The drawing with it there, and the state of the one without.
    shown: Option<([u8; 32], Drawing)>,
}
impl Pack {
    /// Takes `rows` at a place of the drawing where the thing `under` is.
    pub fn new(rows: Vec<Id>, under: Id, from: Point) -> Self { Self { rows, under, from, by: (0, 0), down: true, moves: false, sent: None, shown: None } }
    pub fn ops(&self) -> Vec<DrawOp> {
        if self.by == (0, 0) { return Vec::new(); }
        self.rows.chunks(MAX_ROWS).map(|rows| DrawOp::Rows { gesture: 0, rows: rows.into(), row: Row::Move(self.by) }).collect()
    }
    /// The drawing as the window shows it with that in hand.
    pub fn on(&mut self, drawing: &Drawing) -> Drawing {
        // What was sent is on it.
        if self.sent.is_some() || self.by == (0, 0) { return drawing.clone(); }
        let state = drawing.state();
        if let Some((_, shown)) = self.shown.as_ref().filter(|(of, _)| *of == state) { return shown.clone(); }
        let mut shown = drawing.clone();
        for op in self.ops() { shown.act_alone(&op); }
        self.shown = Some((state, shown.clone()));
        shown
    }
}
impl Select {
    /// Whether the hand has hold of something.
    pub fn drags(&self) -> bool { self.drag.is_some() || self.pack.as_ref().is_some_and(|pack| pack.down) }
    pub fn grip(&self) -> Option<Grip> { self.drag.as_ref().map(|drag| drag.grip).or_else(|| self.pack.as_ref().filter(|pack| pack.down).map(|_| Grip::Move)) }
    /// What the hand did so far, to tell whether that is another thing now.
    pub fn hand(&self) -> (Option<Hold>, Option<Point>) { (self.hold.clone(), self.pack.as_ref().map(|pack| pack.by)) }
    /// Whether anything is in hand that was not sent and would change the drawing.
    pub fn has_changes(&self) -> bool { self.changes().is_some() || self.pack.as_ref().is_some_and(|pack| pack.sent.is_none() && pack.by != (0, 0)) }
    /// The change that is in hand and was not sent.
    pub fn changes(&self) -> Option<(Id, &Change)> { self.hold.as_ref().filter(|hold| hold.sent.is_none()).map(|hold| (hold.id, &hold.change)) }
    /// What a press at a place of the window takes: a thing and by what. The chosen thing's own handles and outline come first, then
    /// the chosen thing where it lies, also under another, then what shows there, then the chosen thing by its box, and
    /// last what is round there. `chosen` is the chosen thing as the window shows it.
    pub fn take(&self, drawing: &Drawing, chosen: Option<&Thing>, view: &View, at: Point) -> Option<(Id, Grip)> {
        let (mine, place) = (self.id.zip(chosen), view.place(at.0, at.1));
        if let Some((id, thing)) = mine { if let Some(grip) = grip(thing, view, at, self.sets) { return Some((id, grip)); } }
        let shows = drawing.shows(place, view.units(NEAR));
        if let Some((id, _)) = mine.filter(|(id, thing)| shows == Some(*id) || covers(thing, view, place) || shows.is_none() && frame(thing, view).has(at)) { return Some((id, Grip::Move)); }
        let id = shows.or_else(|| drawing.around(place))?;
        Some((id, drawing.thing(id).and_then(|thing| outline(thing, view, place)).unwrap_or(Grip::Move)))
    }
    /// The hand takes hold of a thing at a place of the drawing. `shows` is the one that shows there.
    pub fn press(&mut self, id: Id, grip: Grip, from: Point, start: Thing, shows: Option<Id>, least: i32) {
        self.id = Some(id);
        self.drag = Some(Drag { grip, from, start, moves: false, over: shows.filter(|&over| over != id && grip == Grip::Move), least });
    }
    /// The hand is at a place of the drawing. `changed` says how a thing is after a change.
    pub fn go(&mut self, at: Point, even: bool, view: &View, changed: impl FnOnce(Id, &Thing, &Change) -> Option<Thing>) {
        if let Some(pack) = self.pack.as_mut().filter(|pack| pack.down) {
            let by = (at.0 - pack.from.0, at.1 - pack.from.1);
            pack.moves |= by.0.abs().max(by.1.abs()) >= view.units(DRAG);
            if pack.moves && by != pack.by { (pack.by, pack.shown) = (by, None); }
            return;
        }
        let (Some(id), Some(drag)) = (self.id, &mut self.drag) else { return };
        let by = (at.0 - drag.from.0, at.1 - drag.from.1);
        drag.moves |= by.0.abs().max(by.1.abs()) >= view.units(DRAG);
        if !drag.moves { return; }
        let change = moved(&drag.start, drag.grip, by, even, drag.least);
        // What a session would refuse, and what nobody could take again, goes no farther than it was.
        if is_good(&drag.start, &change, changed(id, &drag.start, &change)) { self.hold = Some(Hold { id, change, sent: None }); }
    }
    /// The hand lets go. What it did stays in `hold`. A press that moved nothing was meant for the thing that shows
    /// there: it returns that one, if it is another.
    pub fn release(&mut self) -> Option<Id> {
        if let Some(pack) = self.pack.as_mut().filter(|pack| pack.down) {
            pack.down = false;
            // A click on something in a group is for that alone.
            return if pack.moves { None } else { self.pack.take().map(|pack| pack.under) };
        }
        self.drag.take().filter(|drag| !drag.moves)?.over
    }
    /// Put back what the hand did. Returns whether it did anything.
    pub fn put_back(&mut self) -> bool {
        let drags = self.drag.take().is_some() | self.pack.take_if(|pack| pack.sent.is_none()).is_some();
        self.hold.take_if(|hold| hold.sent.is_none()).is_some() || drags
    }
    /// A step with the arrow keys, from how the thing is now.
    pub fn nudge(&mut self, thing: &Thing, by: Point) {
        let Some(id) = self.id else { return };
        let change = moved(thing, Grip::Move, by, false, 0);
        if is_good(thing, &change, thing.changed(&change)) { self.hold = Some(Hold { id, change, sent: None }); }
    }
    /// Another look, for as long as the hand is on the palette.
    pub fn dress(&mut self, look: Look) { if let Some(id) = self.id { self.hold = Some(Hold { id, change: Change::Look(look), sent: None }); } }
}
