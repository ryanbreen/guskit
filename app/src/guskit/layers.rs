//! The panel of layers down the window's right edge: the tree of what is on the drawing (`scene::tree`), the topmost first,
//! with who made and who changed each row, and the filter for some people's work alone. `rows` says what is listed.
//!
//! What somebody does here to rows is one operation (`DrawOp::Rows`), and one step of Undo. The filter is this user's view
//! alone, and neither the drawing, a file, nor the others know of it.
use super::{change_panel, collab::seconds, cursors::color_at, file_io::{fit, shrink}, invalidate, libgfx, living::{Fills, Stack}, members, panel::{Choice, Panel}, scene::{tree::{self, Note, Veil, Who}, Drawing, Thing}, settings, sidebar::{avatar, Face}, part_of, App, Clip, Color, Event, Handled, MenuBar, Paint, Rect, Surface, Theme, ERASER, SELECT};
use libbui::{drawing, shortcut::Shortcut, text, tree::{Flag, Node, Role}, widget::{button::{draw_button, ButtonState, Kind as Button}, file_browser::icons::{self, mix, Icon, Palette}, scroll_bar::ScrollBar, scroll_view::ScrollView, text_field::{TextEvent, TextField}, tooltip::{Hint, Tooltip}}, InputState, Key as Press};
use libcollab::wire::{Area, By, DrawOp, Id, Place, Row, BEFORE};
use libjson::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[path = "rows.rs"] mod rows;
use rows::{ago, holder, lines, only, Key, Kind, Line, PAPER};

/// How wide the panel is, and the least room that it leaves the drawing, in logical units.
pub const WIDTH: i32 = 288;
pub const ROOM: i32 = 360;
/// The menus' numbers.
pub const LAYERS: u16 = 30;
pub const GROUP: u16 = 31;
pub const UNGROUP: u16 = 32;
/// The timers for the tooltip, and for a held press on the track of the list's scroll bar.
pub const TIP: u64 = 5;
pub const BAR: u64 = 6;

/// A row of the list, its small picture, and how much farther right a row in a group begins, as deep as that still shows.
const ROW: i32 = 44;
const PICTURE: i32 = 32;
const STEP: i32 = 14;
const DEEPEST: usize = 6;
/// The side of the eye's and the lock's button, of an avatar in a row, and of one of the filter.
const SIGN: i32 = 28;
const FACE: i32 = 18;
const PERSON: i32 = 26;
/// The most people that the filter shows, and how many stand in a row.
const PEOPLE: usize = 16;
const ACROSS: usize = 8;
const HEAD: i32 = 36;
const FOOT: i32 = 46;
/// How many small pictures are kept, in rows of so many, and how many things one shows at most.
const CELLS: usize = 64;
const CELLS_ACROSS: usize = 8;
const THINGS: usize = 24;
/// How long a frame makes small pictures.
const MAKING: Duration = Duration::from_millis(3);
/// How long the pointer rests on a closed group, while it drags, before that opens.
const OPENS: Duration = Duration::from_millis(700);
/// Two clicks this close together, in milliseconds, are a double one.
const DOUBLE: u64 = 400;
const CHOICES: [(By, &str); 4] = [(By::Made, "Made"), (By::Changed, "Changed"), (By::Touched, "Touched"), (By::Untouched, "Not touched")];


/// What of the panel is under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part { Close, Person(usize), By(usize), Line(Key), Open(Key), Eye(Key), Lock(Key), Made(Key), Last(Key), Group, Ungroup, Delete, Else }
/// What a press took, and where the pointer went from there.
struct Held { part: Part, from: (i32, i32), at: (i32, i32), drags: bool, over: Option<(Key, Instant)> }
/// Where rows that are dragged would land: the place in the tree, and a line between two rows from `x` on, or a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drop { place: Place, mark: Mark }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark { Line { y: i32, x: i32 }, Group(usize) }

pub struct Layers {
    /// Whether the user wants the panel, which Gus Kit remembers in that file.
    pub shown: bool,
    settings: PathBuf,
    /// The user's name, if a line of the group's file has it.
    pub own: Option<Arc<str>>,
    /// Whose work alone this user looks at.
    pub veil: Option<Arc<Veil>>,
    pub scroll: ScrollView,
    pub tooltip: Tooltip,
    lines: Vec<Line>,
    people: Vec<Face>,
    /// The members' colors that `people` have.
    colors: Vec<(String, [u8; 3])>,
    /// The drawing that `lines` are of, as this user looks at it. Another one, or a line that opened, makes them `stale`.
    of: Option<Drawing>,
    stale: bool,
    /// Whether the panel looks otherwise than it was drawn.
    news: bool,
    open: BTreeSet<Key>,
    chosen: Vec<Key>,
    /// Where a choice of several began, and what was selected on the drawing when the panel last looked.
    first: Option<Key>,
    selected: Option<Id>,
    over: Option<Part>,
    held: Option<Held>,
    /// The last click on a line, and whether the last press of all was in the panel, which then has the keys for rows.
    click: Option<(Key, u64)>,
    focus: bool,
    naming: Option<(Key, TextField)>,
    pictures: Pictures,
    /// The half minute that the times are told of, when the list last moved by itself, and when it wants to go on.
    half: u32,
    moved: Option<Instant>,
    wakes: Option<Instant>,
}
impl Default for Layers {
    fn default() -> Self {
        let none = Rect::new(0, 0, 0, 0);
        Self {
            shown: false, settings: PathBuf::new(), own: None, veil: None, scroll: ScrollView::new(none), tooltip: Tooltip::new(none), lines: Vec::new(), people: Vec::new(), colors: Vec::new(), of: None, stale: true, news: false,
            open: BTreeSet::new(), chosen: Vec::new(), first: None, selected: None, over: None, held: None, click: None, focus: false, naming: None, pictures: Pictures::default(), half: 0, moved: None, wakes: None,
        }
    }
}
impl Layers {
    pub fn of(home: &Path) -> Self {
        let file = home.join(settings::FILE);
        let own = members::read(home).iter().find(|member| member.is_own()).and_then(|member| tree::name(member.name.as_bytes()));
        Self { shown: settings::get(&file, "layers").as_deref() == Some("on"), settings: file, own, ..Self::default() }
    }
    /// Another drawing is in front.
    pub fn forget(&mut self) {
        (self.lines, self.of, self.stale, self.news) = (Vec::new(), None, true, true);
        (self.open, self.chosen, self.first, self.selected) = Default::default();
        (self.held, self.click, self.naming) = Default::default();
        self.scroll.set_offset(0, 0);
    }
    /// The rows have other numbers from now on.
    pub fn renumber(&mut self, number: impl Fn(Id) -> Option<u32>) {
        let new = |(id, run): Key| Some((Id { peer: BEFORE, local: number(id)? }, run));
        self.open = self.open.iter().filter_map(|key| new(*key)).collect();
        self.chosen = self.chosen.iter().filter_map(|key| new(*key)).collect();
        (self.first, self.selected, self.stale) = (self.first.and_then(new), None, true);
        (self.held, self.click, self.naming) = Default::default();
    }
    pub fn drop_pictures(&mut self) { self.pictures = Pictures::default(); }
    /// How long until the panel goes on by itself.
    pub fn wake(&self, now: Instant) -> Option<Duration> { self.wakes.map(|at| at.saturating_duration_since(now)) }
    fn at(&self, key: Key) -> Option<usize> { self.lines.iter().position(|line| line.key == key && !line.inner || line.key == key && !key.1) }
    fn line(&self, key: Key) -> Option<&Line> { self.at(key).map(|i| &self.lines[i]) }
    /// Take in a drawing, if it is another one than the list is of.
    fn follow(&mut self, drawing: &Drawing) -> bool {
        let veil = |of: &Drawing| of.veil().cloned();
        if !self.stale && self.of.as_ref().is_some_and(|of| of.is_like(drawing) && veil(of) == self.veil) { return false; }
        self.stale = false;
        let drawing = drawing.veiled(self.veil.clone());
        self.lines = lines(&drawing, &self.open);
        // What is not there any more, or what the filter hides, is not chosen.
        if !self.chosen.is_empty() {
            let mut there: BTreeSet<Id> = self.lines.iter().map(|line| line.key.0).collect();
            for (id, thing) in drawing.rows() {
                if self.veil.is_some() && (thing.is_group() || !drawing.lists(thing)) { continue; }
                there.insert(id);
                let mut round = thing.note().group;
                while let Some(group) = round.filter(|group| there.insert(*group)) { round = drawing.thing(group).and_then(|thing| thing.note().group); }
            }
            self.chosen.retain(|key| there.contains(&key.0));
            if self.naming.as_ref().is_some_and(|(key, _)| !there.contains(&key.0)) { self.naming = None; }
        }
        self.scroll.set_content(0, self.lines.len() as i32 * ROW);
        self.of = Some(drawing);
        true
    }
    /// The avatars of the filter: the user group's, and those of everybody else whom the drawing names.
    fn name_people(&mut self, group: Vec<(String, [u8; 3])>) {
        let mut people: Vec<Face> = group.into_iter().map(|(name, color)| Face { name, color }).collect();
        let named = self.of.as_ref().map(Drawing::people).unwrap_or_default();
        for name in self.own.iter().cloned().chain(named) {
            if people.iter().any(|face| *face.name == *name) { continue; }
            people.push(Face { color: color_at(name.bytes().map(usize::from).sum()), name: name.to_string() });
        }
        people.truncate(PEOPLE);
        self.people = people;
    }
    /// The avatar of somebody, or of nobody who is known.
    fn face(&self, who: Option<&Who>) -> Face {
        let Some(who) = who else { return Face { name: "?".into(), color: [140, 140, 148] } };
        self.people.iter().find(|face| *face.name == *who.name).cloned().unwrap_or_else(|| Face { name: who.name.to_string(), color: color_at(who.name.bytes().map(usize::from).sum()) })
    }
    /// The one group that is chosen, where what somebody draws comes to lie: not in one that does not show or is locked.
    fn target(&self) -> Option<Id> {
        let [key @ (_, false)] = self.chosen[..] else { return None };
        self.line(key).filter(|line| line.kind == Kind::Group && line.thing.as_ref().is_some_and(|thing| !thing.note().off && !thing.note().fast)).map(|line| line.key.0)
    }
    /// The rows of some lines, the topmost first.
    fn rows_of(&self, keys: &[Key]) -> Vec<Id> {
        let Some(of) = &self.of else { return Vec::new() };
        let set: BTreeSet<Key> = keys.iter().copied().collect();
        let mut rows: Vec<Id> = Vec::new();
        for line in &self.lines { if set.contains(&line.key) && !(line.inner && rows.contains(&line.key.0)) { rows.extend(line.ids(of)); } }
        // What is chosen on the drawing can be in a closed group.
        if let [(id, false)] = keys { if rows.is_empty() && of.thing(*id).is_some() { rows.push(*id); } }
        rows
    }
    /// Where the line of a row is, or that of the closed group or run that has it.
    fn shows(&self, id: Id) -> Option<usize> {
        self.at((id, false)).or_else(|| holder(&self.lines, self.of.as_ref()?.rows().position(|(row, _)| row == id)?))
    }
    fn reveal(&mut self, i: usize) { self.scroll.reveal(Rect::new(0, i as i32 * ROW, 1, ROW)); }

    // ---- Where things are ----

    fn places(&self, r: Rect) -> Places { Places::of(r, self.people.len(), self.veil.is_some()) }
    /// A line's place in the window, in logical units.
    fn row(&self, i: usize) -> Rect { let at = self.scroll.place(Rect::new(0, i as i32 * ROW, 0, ROW)); Rect::new(at.x, at.y, self.scroll.rect().w - ScrollBar::DEFAULT_WIDTH, ROW) }
    /// The lines of which something shows.
    fn in_view(&self) -> std::ops::Range<usize> {
        let (from, height) = (self.scroll.offset().1, self.scroll.view().h);
        let first = (from / ROW).max(0) as usize;
        first.min(self.lines.len())..(((from + height + ROW - 1) / ROW).max(0) as usize).min(self.lines.len())
    }
    fn line_at(&self, y: i32) -> Option<usize> { let r = self.row(0); (y >= r.y).then(|| ((y - r.y) / ROW) as usize).filter(|&i| i < self.lines.len()) }
    fn part(&self, r: Rect, (x, y): (i32, i32)) -> Option<Part> {
        if !r.contains(x, y) { return None; }
        let places = self.places(r);
        let has = |r: &Rect| r.contains(x, y);
        for (at, part) in [(places.close, Part::Close), (places.group, Part::Group), (places.ungroup, Part::Ungroup), (places.delete, Part::Delete)] { if has(&at) { return Some(part); } }
        if let Some(i) = places.people.iter().position(has) { return Some(Part::Person(i)); }
        if let Some(i) = places.by.iter().position(has) { return Some(Part::By(i)); }
        let Some(i) = Some(y).filter(|_| self.scroll.view().contains(x, y)).and_then(|y| self.line_at(y)) else { return Some(Part::Else) };
        let line = &self.lines[i];
        let spots = Spots::of(self.row(i), line);
        // A child's finger is not that exact: each of the two signs has all of the row's height.
        let column = |r: Rect| (r.x..r.right()).contains(&x);
        Some(match line.kind {
            Kind::Paper => Part::Line(PAPER),
            _ if column(spots.eye) => Part::Eye(line.key),
            _ if column(spots.lock) => Part::Lock(line.key),
            Kind::Group | Kind::Run if x < spots.picture.x => Part::Open(line.key),
            _ if has(&spots.made) => Part::Made(line.key),
            _ if line.other().is_some() && has(&spots.last) => Part::Last(line.key),
            _ => Part::Line(line.key),
        })
    }
    /// Where the rows that are dragged would land with the pointer there: `None` for a place in one of them.
    fn drop_at(&self, (x, y): (i32, i32), goes: &[Id]) -> Option<Drop> {
        let of = self.of.as_ref()?;
        let top = self.row(0).y;
        let i = ((y - top).max(0) / ROW).min(self.lines.len() as i32 - 1) as usize;
        let (line, at) = (&self.lines[i], self.row(i));
        let begin = |level: usize| at.x + 6 + STEP * level.min(DEEPEST) as i32;
        // Under all others is over the paper.
        if line.kind == Kind::Paper {
            let lowest = self.lines[..i].iter().rev().find(|line| line.level == 0 && !line.inner)?;
            let id = lowest.ids(of).last().copied()?;
            return self.lands(Drop { place: Place::Under(id), mark: Mark::Line { y: at.y, x: begin(0) } }, id, false, goes);
        }
        let part = y - at.y;
        let ids = line.ids(of);
        let (first, last) = (*ids.first()?, *ids.last()?);
        let inner = usize::from(line.inner);
        let over = Drop { place: Place::Over(first), mark: Mark::Line { y: at.y, x: begin(line.level + inner) } };
        if line.kind == Kind::Group {
            if part < ROW / 4 { return self.lands(over, first, false, goes); }
            if line.open || part < ROW * 3 / 4 { return self.lands(Drop { place: Place::Into(first), mark: Mark::Group(i) }, first, true, goes); }
        } else if part < ROW / 2 || line.kind == Kind::Run && line.open { return self.lands(over, first, false, goes); }
        // Under the last row of a group, the pointer's place says from which of the groups round it on.
        let next = self.lines.get(i + 1).map_or(0, |line| line.level);
        let wanted = ((x - at.x - 6) / STEP).max(0) as usize;
        let (mut level, mut id) = (line.level, last);
        while level > next && level > wanted {
            let Some(group) = of.thing(id).and_then(|thing| thing.note().group) else { break };
            (level, id) = (level - 1, group);
        }
        self.lands(Drop { place: Place::Under(id), mark: Mark::Line { y: at.bottom(), x: begin(level + inner) } }, id, false, goes)
    }
    /// It, unless that is in what goes.
    fn lands(&self, drop: Drop, beside: Id, into: bool, goes: &[Id]) -> Option<Drop> {
        let of = self.of.as_ref()?;
        let mut round = if into { Some(beside) } else { of.thing(beside)?.note().group };
        while let Some(group) = round {
            if goes.contains(&group) { return None; }
            round = of.thing(group)?.note().group;
        }
        Some(drop)
    }
    /// The rows that the pointer drags, and where they would land.
    fn drags(&self) -> Option<(Vec<Id>, Option<Drop>)> {
        let held = self.held.as_ref().filter(|held| held.drags)?;
        let goes = self.rows_of(&self.chosen);
        let list = self.scroll.rect();
        let inside = held.at.0 >= list.x - WIDTH / 2 && held.at.1 >= list.y - 2 * ROW && held.at.1 < list.bottom() + 2 * ROW;
        let drop = if inside { self.drop_at((held.at.0, held.at.1.clamp(list.y, list.bottom() - 1)), &goes) } else { None };
        Some((goes, drop))
    }
    fn hint(&self, r: Rect, part: &Part) -> Option<(Rect, String)> {
        let now = seconds();
        let told = |what: &str, who: Option<&Who>| who.map_or_else(|| format!("{what} by somebody unknown"), |who| format!("{what} by {}, {}", who.name, ago(now, who.time)));
        let places = self.places(r);
        let of = |key: &Key| self.at(*key).map(|i| (Spots::of(self.row(i), &self.lines[i]), &self.lines[i]));
        Some(match part {
            Part::Close => (places.close, "Close the layers".into()),
            Part::Person(i) => (*places.people.get(*i)?, if self.veil.as_ref().is_some_and(|veil| veil.names.iter().any(|name| **name == *self.people[*i].name)) { format!("{}: show everybody\u{2019}s work again", self.people[*i].name) } else { format!("Look at the work of {} alone", self.people[*i].name) }),
            Part::Eye(key) => { let (spots, line) = of(key)?; (spots.eye, if line.hidden() { "Show it for everybody".into() } else { "Hide it for everybody".into() }) }
            Part::Lock(key) => { let (spots, line) = of(key)?; (spots.lock, if line.locked() { "Unlock it".into() } else { "Lock it, so that nobody changes it".into() }) }
            Part::Made(key) => { let (spots, line) = of(key)?; (spots.made, match &line.last { Some(last) if line.other().is_none() => told("Made and last changed", Some(last)), _ => told("Made", line.made.as_ref()) }) }
            Part::Last(key) => { let (spots, line) = of(key)?; (spots.last, told("Changed", line.last.as_ref())) }
            _ => return None,
        })
    }
}
/// Where the panel's own parts are, in logical units.
struct Places { close: Rect, title: Rect, people: Vec<Rect>, by: Vec<Rect>, list: Rect, group: Rect, ungroup: Rect, delete: Rect }
impl Places {
    fn of(r: Rect, people: usize, by: bool) -> Self {
        let (left, wide) = (r.x + 10, r.w - 18);
        let mut y = r.y + HEAD;
        let pitch = wide / ACROSS as i32;
        let faces = (0..people).map(|i| Rect::new(left + (i % ACROSS) as i32 * pitch, y + (i / ACROSS) as i32 * (PERSON + 6), PERSON, PERSON)).collect();
        y += people.div_ceil(ACROSS) as i32 * (PERSON + 6);
        let half = (wide - 6) / 2;
        let choices = if by { (0..4).map(|i| Rect::new(left + i % 2 * (half + 6), y + 2 + i / 2 * 30, half, 26)).collect() } else { Vec::new() };
        if by { y += 64; }
        if people > 0 { y += 4; }
        let third = (wide - 12) / 3;
        let button = |i: i32| Rect::new(left + i * (third + 6), r.bottom() - FOOT + 8, third, FOOT - 16);
        Self {
            close: Rect::new(r.right() - 36, r.y + 4, 30, HEAD - 8), title: Rect::new(left, r.y, wide - 40, HEAD), people: faces, by: choices,
            list: Rect::new(r.x + 1, y, r.w - 1, (r.bottom() - FOOT - y).max(0)), group: button(0), ungroup: button(1), delete: button(2),
        }
    }
}
/// Where the parts of a row are.
struct Spots { arrow: Rect, picture: Rect, name: Rect, made: Rect, last: Rect, time: Rect, eye: Rect, lock: Rect }
impl Spots {
    fn of(at: Rect, line: &Line) -> Self {
        let x = at.x + 4 + STEP * (line.level + usize::from(line.inner)).min(DEEPEST) as i32;
        let (picture, lock) = (Rect::new(x + 18, at.y + (ROW - PICTURE) / 2, PICTURE, PICTURE), Rect::new(at.right() - SIGN, at.y + (ROW - SIGN) / 2, SIGN, SIGN));
        let eye = Rect::new(lock.x - SIGN, lock.y, SIGN, SIGN);
        let left = picture.right() + 8;
        let wide = |x: i32| (eye.x - 4 - x).max(0);
        let made = Rect::new(left, at.y + ROW - 5 - FACE, FACE, FACE);
        let last = Rect::new(made.right() + 2, made.y, FACE, FACE);
        let time = if line.other().is_some() { last.right() } else { made.right() } + 5;
        // The paper has nobody and no time.
        let name = if line.kind == Kind::Paper { Rect::new(left, at.y, wide(left), ROW) } else { Rect::new(left, at.y + 3, wide(left), 18) };
        Self { arrow: Rect::new(x - 2, at.y + (ROW - 20) / 2, 20, 20), picture, name, made, last, time: Rect::new(time, made.y, wide(time), FACE), eye, lock }
    }
}

/// The small pictures of the lines in view, on one surface: each as large as it fits in a cell.
#[derive(Default)]
struct Pictures { side: i32, surface: Option<Surface>, cells: Vec<Option<Key>>, made: BTreeMap<Key, Cell> }
/// One, with what it shows on what paper, and how large it is.
struct Cell { at: usize, of: (Vec<Arc<Thing>>, Paint), size: (usize, usize) }
impl Pictures {
    /// Whether a line has the picture of just that.
    fn has(&self, key: Key, (things, paper): &(Vec<Arc<Thing>>, Paint)) -> bool {
        self.made.get(&key).is_some_and(|cell| cell.of.1 == *paper && cell.of.0.len() == things.len() && cell.of.0.iter().zip(things).all(|(a, b)| Arc::ptr_eq(a, b)))
    }
    fn place(&self, at: usize) -> (i32, i32) { ((at % CELLS_ACROSS) as i32 * self.side, (at / CELLS_ACROSS) as i32 * self.side) }
    /// Make one, in the place of one that `seen` does not name if all are taken.
    fn make(&mut self, drawing: &Drawing, key: Key, of: (Vec<Arc<Thing>>, Paint), side: i32, seen: impl Fn(&Key) -> bool) -> Result<(), String> {
        if self.side != side { *self = Self { side, cells: vec![None; CELLS], ..Self::default() }; }
        if self.surface.is_none() {
            let size = (side as usize * CELLS_ACROSS, side as usize * CELLS.div_ceil(CELLS_ACROSS));
            self.surface = Some(Surface::new(size.0, size.1, libgfx::surface::Format::BGRX).map_err(|e| format!("layer pictures: {e}"))?);
        }
        let known = self.made.get(&key).map(|cell| cell.at);
        let Some(at) = known.or_else(|| self.cells.iter().position(|cell| cell.as_ref().is_none_or(|key| !seen(key)))) else { return Ok(()) };
        if let Some(old) = self.cells[at].replace(key).filter(|old| *old != key) { self.made.remove(&old); }
        let (rgb, from) = if of.0.is_empty() {
            let all = Area::new(0, 0, side, side);
            (drawing.paper_from(all, 0).still(), (side as usize, side as usize))
        } else { drawing.small(&of.0, side).unwrap_or_default() };
        let most = side as usize;
        let size = if from.0.max(from.1) > most { fit(from, (most, most)) } else { from };
        let rgb = if size == from { rgb } else { shrink(&rgb, from, size).unwrap_or_default() };
        let (x0, y0) = self.place(at);
        if let Some(surface) = &mut self.surface {
            surface.batch(|fb| {
                let (mut fills, mut stack) = (Fills::default(), Stack::default());
                for (y, row) in rgb.chunks_exact(3 * size.0.max(1)).enumerate() {
                    let pixels = row.as_chunks::<3>().0;
                    let mut x = 0;
                    while x < pixels.len() {
                        let many = pixels[x..].iter().take_while(|pixel| **pixel == pixels[x]).count();
                        stack.add(Clip::new(x0 + x as i32, y0 + y as i32, many as i32, 1), pixels[x], |r, c| fills.add(fb, r, c));
                        x += many;
                    }
                }
                stack.end(|r, c| fills.add(fb, r, c));
                fills.draw(fb);
            });
        }
        self.made.insert(key, Cell { at, of, size });
        Ok(())
    }
    /// Draw a line's picture in the middle of a square; returns whether there is one.
    fn draw(&self, fb: &mut Surface, key: Key, r: Rect) -> bool {
        let (Some(cell), Some(surface)) = (self.made.get(&key), &self.surface) else { return false };
        let (s, (w, h)) = (fb.ui_scale() as i32, (cell.size.0 as i32, cell.size.1 as i32));
        let at = Clip::new(r.x * s + (r.w * s - w) / 2, r.y * s + (r.h * s - h) / 2, w, h);
        // Not by `blit_parts`: with that, a picture that the upper edge of the list cuts came out black in a guest.
        if w > 0 { let from = self.place(cell.at); libgfx::blit::blit_stretched(fb, surface, at, Clip::new(from.0, from.1, w, h)); }
        true
    }
}

/// What lies in some groups, but for what a filter hides, the topmost first.
fn within(of: &Drawing, mut groups: BTreeSet<Id>) -> Vec<Id> {
    if groups.is_empty() { return Vec::new(); }
    of.rows().filter(|(id, thing)| {
        let inside = thing.note().group.is_some_and(|group| groups.contains(&group));
        if inside && thing.is_group() { groups.insert(*id); }
        inside && of.lists(thing)
    }).map(|(id, _)| id).collect()
}
/// An open eye, or one that a line crosses out, in a square.
fn draw_eye(fb: &mut Surface, r: Rect, open: bool, color: Color) {
    let s = fb.ui_scale() as i32;
    let side = r.w * s;
    let lid = move |wide: f32, high: f32| -> Vec<[f32; 2]> {
        let (m, k) = (side as f32 / 2.0, side as f32 / 28.0);
        (0..48).map(|i| { let a = i as f32 * std::f32::consts::TAU / 48.0; let (sin, cos) = a.sin_cos(); [m + wide * k * cos, m + high * k * sin * sin.abs().powf(0.4)] }).collect()
    };
    let disc = move |r: f32| -> Vec<[f32; 2]> { let (m, k) = (side as f32 / 2.0, side as f32 / 28.0); (0..32).map(|i| { let a = i as f32 * std::f32::consts::TAU / 32.0; [m + r * k * a.cos(), m + r * k * a.sin()] }).collect() };
    let key = |what: u64| 0x4C41_5900_0000_0000 | what << 24 | side as u64;
    libgfx::smooth::outline(fb, key(1), r.x * s, r.y * s, side, side, || { let mut hole = lid(7.4, 4.0); hole.reverse(); vec![lid(9.2, 5.8), hole, disc(2.8)] }, color);
    if open { return; }
    libgfx::smooth::outline(fb, key(2), r.x * s, r.y * s, side, side, || { let k = side as f32 / 28.0; vec![[[6.2, 20.4], [20.4, 6.2], [21.8, 7.6], [7.6, 21.8]].map(|p| p.map(|v| v * k)).to_vec()] }, color);
}
/// A closed lock, or an open one.
fn draw_lock(fb: &mut Surface, r: Rect, closed: bool, color: Color) {
    let s = fb.ui_scale() as i32;
    let side = r.w * s;
    let k = side as f32 / 28.0;
    let key = 0x4C41_5900_0000_0000 | (3 + u64::from(closed)) << 24 | side as u64;
    libgfx::smooth::outline(fb, key, r.x * s, r.y * s, side, side, || {
        let body = [[8.0, 13.0], [20.0, 13.0], [20.0, 21.0], [8.0, 21.0]].map(|p| p.map(|v| v * k)).to_vec();
        // The bow: a half ring with two legs, which stands up and to the side while the lock is open.
        let (x, foot) = if closed { (14.0, 13.0) } else { (18.5, 13.0) };
        let arc = |r: f32, back: bool| { let points = (0..=16).map(move |i| { let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0); [(x + r * a.cos()) * k, (10.0 + r * a.sin()) * k] }); let mut all: Vec<[f32; 2]> = points.collect(); if back { all.reverse(); } all };
        let mut bow = vec![[(x - 4.5) * k, foot * k]];
        bow.extend(arc(4.5, false));
        bow.extend([[(x + 4.5) * k, if closed { foot * k } else { 11.5 * k }], [(x + 2.7) * k, if closed { foot * k } else { 11.5 * k }]]);
        bow.extend(arc(2.7, true));
        bow.push([(x - 2.7) * k, foot * k]);
        vec![body, bow]
    }, color);
}

impl App {
    /// Who this user is, now. What is drawn in a session has the time of its host.
    pub fn me(&self) -> Option<Who> { self.drawn_by().map(|name| Who { name, time: seconds() }) }
    /// The name with which this user draws here.
    fn drawn_by(&self) -> Option<Arc<str>> { self.session.as_ref().map_or_else(|| self.layers.own.clone(), |s| tree::name(s.core.model.name.as_bytes())) }
    /// The panel, in logical units.
    fn panel_of_layers(&self) -> Rect { self.layout.logical(self.layout.layers) }
    /// The panel has another size, other type, or other people above the list.
    pub fn lay_out_layers(&mut self) {
        let (r, window) = (self.panel_of_layers(), self.logical_window());
        let list = self.layers.places(r).list;
        if self.layers.scroll.rect().as_tree_rect() != list.as_tree_rect() { self.layers.scroll.set_rect(list); }
        self.layers.scroll.set_content(0, self.layers.lines.len() as i32 * ROW);
        self.layers.tooltip.set_rect(window);
        self.place_name();
        self.layers.news = true;
    }
    pub fn layers_damage(&self) -> Option<Clip> { Some(part_of(self.layout.layers)).filter(|r| r.w > 0) }
    /// View > Layers.
    pub fn turn_layers(&mut self) {
        self.end_naming(true);
        self.layers.shown = !self.layers.shown;
        let on = self.layers.shown;
        if !on { (self.layers.chosen, self.layers.held, self.layers.over, self.layers.focus) = (Vec::new(), None, None, false); }
        if let Err(e) = settings::put(&self.layers.settings, "layers", if on { "on" } else { "off" }) { self.message = format!("Layers: this choice was not saved: {e}"); }
        self.resize_view(self.window.0, self.window.1);
        if on && self.layout.layers.w == 0 { self.message = "Make the window wider to see the layers beside the drawing".into(); }
    }
    /// Take in what the drawing, the selection, and the time have come to, and make some of the small pictures that lack.
    /// Returns whether the panel looks otherwise.
    pub fn follow_layers(&mut self, now: Instant) -> bool {
        self.layers.wakes = None;
        if self.layout.layers.w == 0 { return false; }
        self.list_layers(now);
        self.make_pictures();
        std::mem::take(&mut self.layers.news)
    }
    fn list_layers(&mut self, now: Instant) {
        let drawing = self.whole().clone();
        let colors = self.group.as_ref().map(|group| group.colors(self.shirt.number)).unwrap_or_default();
        if self.layers.follow(&drawing) | (colors != self.layers.colors) {
            let before = self.layers.people.len();
            self.layers.colors = colors.clone();
            self.layers.name_people(colors);
            if self.layers.people.len() != before { self.lay_out_layers(); }
            self.place_name();
            self.layers.news = true;
        }
        let selected = self.selected();
        if selected != self.layers.selected {
            let before = std::mem::replace(&mut self.layers.selected, selected);
            let layers = &mut self.layers;
            match selected {
                Some(id) if !layers.chosen.contains(&(id, false)) => {
                    (layers.chosen, layers.first) = (vec![(id, false)], Some((id, false)));
                    if let Some(i) = layers.shows(id) { layers.reveal(i); }
                }
                None if before.is_some_and(|id| layers.chosen == [(id, false)]) => layers.chosen.clear(),
                _ => {}
            }
            layers.news = true;
        }
        let half = seconds() / 30;
        if std::mem::replace(&mut self.layers.half, half) != half { self.layers.news = true; }
        self.drag_on(now);
    }
    /// The list goes on by itself while something is dragged to its edge, and a closed group under the pointer opens.
    fn drag_on(&mut self, now: Instant) {
        let layers = &mut self.layers;
        let Some(held) = layers.held.as_mut().filter(|held| held.drags) else { layers.moved = None; return };
        let (list, y) = (layers.scroll.rect(), held.at.1);
        let past = if y < list.y + ROW / 2 { y - list.y - ROW / 2 } else { (y - list.bottom() + ROW / 2).max(0) };
        if past != 0 {
            // The nearer to the edge, and beyond it, the faster.
            let time = layers.moved.map_or(0.016, |last| now.duration_since(last).as_secs_f32().min(0.05));
            let by = (past.clamp(-2 * ROW, 2 * ROW) as f32 * 14.0 * time) as i32;
            let (x, down) = layers.scroll.offset();
            if layers.scroll.set_offset(x, down + if by == 0 { past.signum() } else { by }) { layers.news = true; }
            layers.moved = Some(now);
            layers.wakes = Some(now + Duration::from_millis(16));
        } else { layers.moved = None; }
        let into = layers.drags().and_then(|(_, drop)| drop).and_then(|drop| match drop.mark { Mark::Group(i) => Some(&layers.lines[i]), Mark::Line { .. } => None }).filter(|line| !line.open).map(|line| line.key);
        let Some(held) = &mut layers.held else { return };
        match (into, held.over) {
            (None, _) => held.over = None,
            (Some(key), Some((over, since))) if key == over => {
                let left = OPENS.saturating_sub(now.duration_since(since));
                if left.is_zero() { held.over = None; layers.open.insert(key); (layers.stale, layers.wakes) = (true, Some(now)); }
                else { layers.wakes = Some(layers.wakes.map_or(now + left, |wake| wake.min(now + left))); }
            }
            (Some(key), _) => { held.over = Some((key, now)); layers.wakes = Some(layers.wakes.map_or(now + OPENS, |wake| wake.min(now + OPENS))); }
        }
    }
    /// Make those of the pictures in view that are not of what is there now, for a moment in each frame. A hand that draws
    /// goes first.
    fn make_pictures(&mut self) {
        if self.stroke.is_some() || self.select.drags() || self.jiggle.held.is_some() { return; }
        let (began, side) = (Instant::now(), PICTURE * self.layout.scale);
        let layers = &mut self.layers;
        let Some(of) = &layers.of else { return };
        let seen = layers.in_view();
        let keys: Vec<Key> = layers.lines[seen.clone()].iter().map(|line| line.key).collect();
        for line in &layers.lines[seen] {
            let shows = (line.things(of, THINGS), of.base());
            if layers.pictures.side == side && layers.pictures.has(line.key, &shows) { continue; }
            if began.elapsed() >= MAKING { layers.wakes = Some(began); return; }
            // One that the graphics card refuses is missing alone.
            if let Err(why) = layers.pictures.make(of, line.key, shows, side, |key| keys.contains(key)) { eprintln!("Gus Kit: {why}"); return; }
            layers.news = true;
        }
    }

    // ---- Doing something to rows ----

    /// The number that the next operation of this user gets.
    fn next_id(&self) -> Option<Id> {
        match &self.session { Some(s) => Some(Id { peer: s.core.model.id?, local: s.core.model.submitted.len() as u32 + 1 }), None => Some(self.canvas().next_alone()) }
    }
    /// What somebody draws with a filter on spares what that hides, and with a group chosen it comes to lie in that.
    pub fn with_layers(&self, ops: Vec<DrawOp>) -> Vec<DrawOp> {
        let takes_away = |op: &DrawOp| matches!(op, DrawOp::Fill { .. }) || matches!(op, DrawOp::Stroke { tool, .. } if usize::from(*tool) == ERASER);
        if let (Some(veil), true) = (&self.layers.veil, ops.iter().any(takes_away)) {
            let names = veil.names.iter().map(|name| name.as_bytes().to_vec()).collect();
            return std::iter::once(DrawOp::Veil { gesture: 0, by: veil.by, names }).chain(ops).collect();
        }
        let (Some(group), Some(next)) = (self.layers.target().filter(|_| self.layout.layers.w > 0), self.next_id()) else { return ops };
        let new = |op: &DrawOp| matches!(op, DrawOp::Shape { .. } | DrawOp::Letters { part: 0, .. } | DrawOp::Text { part: 0, of: None, .. } | DrawOp::Stroke { part: 0, .. }) && !takes_away(op);
        let made: Vec<Id> = ops.iter().zip(next.local..).filter(|(op, _)| new(op)).map(|(_, local)| Id { local, ..next }).collect();
        let lay = (!made.is_empty()).then(|| DrawOp::Rows { gesture: 0, rows: made.into(), row: Row::Lay(Place::Into(group)) });
        ops.into_iter().chain(lay).collect()
    }
    /// Do something to some rows: one step of Undo. Returns whether it changes anything.
    fn arrange(&mut self, rows: &[Id], row: Row) -> bool {
        if !self.takes_strokes() || rows.is_empty() && !matches!(row, Row::Group(_)) { return false; }
        // What makes room for a text that waits for it goes on without that.
        if !self.place_all() && !matches!(row, Row::Hide(false) | Row::Remove) { return false; }
        let ops = rows::ops(rows, row);
        let mut trial = self.whole().clone();
        for op in &ops { trial.act_alone(op); }
        if trial.state() == self.whole().state() { return false; }
        self.put(ops);
        true
    }
    /// The rows that a sign of a line is for: that line's, or all chosen ones with it.
    fn rows_with(&self, key: Key) -> Vec<Id> { if self.layers.chosen.contains(&key) { self.layers.rows_of(&self.layers.chosen) } else { self.layers.rows_of(&[key]) } }
    /// Edit > Group: what is chosen goes into a new group, or a new one is there with nothing in it.
    pub fn group_chosen(&mut self) {
        if !self.place_all() { return; }
        // The panel can never have been open. While it is closed, what is selected on the drawing is all that is chosen.
        self.list_layers(Instant::now());
        let keys = if self.layout.layers.w > 0 { self.layers.chosen.clone() } else { Vec::new() };
        self.gather(&keys, None);
    }
    fn gather(&mut self, keys: &[Key], name: Option<&str>) {
        // What is in hand gets its number first.
        if !self.place_all() { return; }
        let keys = if keys.is_empty() { self.selected().map(|id| (id, false)).into_iter().collect() } else { keys.to_vec() };
        let (rows, id) = (self.layers.rows_of(&keys), self.next_id());
        let id = if self.session.is_none() { Some(self.canvas().next_alone()) } else { id };
        if !self.arrange(&rows, Row::Group(name.unwrap_or_default().as_bytes().into())) { return; }
        self.deselect();
        let Some(id) = id else { return };
        self.layers.open.insert((id, false));
        (self.layers.chosen, self.layers.first, self.layers.selected, self.layers.stale) = (vec![(id, false)], Some((id, false)), None, true);
    }
    /// Edit > Ungroup: what is in the chosen groups lies where they were.
    pub fn ungroup_chosen(&mut self) {
        self.list_layers(Instant::now());
        let is_group = |id: &Id| self.whole().thing(*id).is_some_and(|thing| thing.is_group());
        let groups: Vec<Id> = self.layers.chosen.iter().filter(|key| !key.1).map(|key| key.0).filter(is_group).collect();
        if !groups.is_empty() && !self.arrange(&groups, Row::Remove) { self.message = LOCKED.into(); }
    }
    /// Remove what is chosen, a group with all in it, but for what the filter hides and what is locked.
    fn delete_chosen(&mut self) {
        let mut rows = self.layers.rows_of(&self.layers.chosen);
        let Some(of) = &self.layers.of else { return };
        let groups = rows.iter().copied().filter(|id| of.thing(*id).is_some_and(|thing| thing.is_group())).collect();
        rows.extend(within(of, groups));
        if rows.is_empty() { return; }
        self.deselect();
        if !self.arrange(&rows, Row::Remove) { self.message = LOCKED.into(); }
    }
    /// What the Select tool moves with a thing that lies in the group chosen in the panel: that group, or with a filter what
    /// shows of it.
    pub fn pack_of(&self, id: Id) -> Option<Vec<Id>> {
        let group = self.layers.target().filter(|_| self.layout.layers.w > 0)?;
        let whole = self.whole();
        let mut round = whole.thing(id)?.note().group?;
        while round != group { round = whole.thing(round)?.note().group?; }
        let Some(veil) = &self.layers.veil else { return Some(vec![group]) };
        let seen = whole.veiled(Some(veil.clone()));
        Some(within(&seen, [group].into()).into_iter().filter(|id| seen.thing(*id).is_some_and(|thing| !thing.is_group())).collect())
    }
    /// A click on a line: it alone is chosen, or with Shift all from the last one to it, or with Command it as well. One thing
    /// alone is selected on the drawing, too.
    fn choose_line(&mut self, key: Key) {
        if !self.place_all() { return; }
        let held = self.picking.held;
        let layers = &mut self.layers;
        let range = layers.first.filter(|_| held.shift).and_then(|first| Some((layers.at(first)?, layers.at(key)?)));
        if let Some((a, b)) = range {
            layers.chosen = layers.lines[a.min(b)..=a.max(b)].iter().filter(|line| line.kind != Kind::Paper && !(line.inner && layers.open.contains(&key))).map(|line| line.key).collect();
        } else if held.primary {
            if layers.chosen.contains(&key) { layers.chosen.retain(|other| *other != key); } else { layers.chosen.push(key); }
            layers.first = Some(key);
        } else { (layers.chosen, layers.first) = (vec![key], Some(key)); }
        layers.news = true;
        let one = match layers.chosen[..] { [(id, false)] => Some(id), _ => None };
        if let Some(id) = one.filter(|&id| self.seen(self.whole()).is_free(id)) {
            let chosen = self.layers.chosen.clone();
            if self.tool != SELECT { self.choose(Choice::Tool(SELECT)); }
            self.select_thing(id);
            (self.layers.chosen, self.layers.selected) = (chosen, Some(id));
            let place = self.whole().thing(id).map(|thing| thing.bounds());
            let area = self.view.area();
            if let Some(place) = place.filter(|p| p.x >= area.x + area.w || p.y >= area.y + area.h || p.x + p.w <= area.x || p.y + p.h <= area.y) { self.view.go_to(place, false); }
        } else { self.deselect(); self.layers.selected = None; }
    }

    // ---- The filter ----

    /// Look at everybody's work again.
    pub fn show_all(&mut self) { self.look_at_work(By::Touched, Vec::new()); }
    fn look_at_work(&mut self, by: By, names: Vec<Arc<str>>) {
        if !self.place_all() { return; }
        self.layers.veil = (!names.is_empty()).then(|| Arc::new(Veil { by, names }));
        self.layers.stale = true;
        self.lay_out_layers();
        self.bring_up();
    }
    fn turn_person(&mut self, i: usize) {
        let Some(name) = self.layers.people.get(i).and_then(|face| tree::name(face.name.as_bytes())) else { return };
        let (by, mut names) = self.layers.veil.as_ref().map_or((By::Touched, Vec::new()), |veil| (veil.by, veil.names.clone()));
        if names.contains(&name) { names.retain(|other| *other != name); } else { names.push(name); }
        self.look_at_work(by, names);
    }
    /// Somebody begins something new. With a filter that would hide it, everything shows again.
    pub fn see_own(&mut self) {
        let Some(veil) = &self.layers.veil else { return };
        let note = Note { made: self.drawn_by().map(|name| Who { name, time: 0 }), ..Note::default() };
        if veil.shows(&note) { return; }
        self.show_all();
        self.message = SHOWS_AGAIN.into();
    }
    /// The sign over the drawing that something is filtered, in logical units, with its words.
    fn filter_sign(&self) -> Option<(Rect, String)> {
        let (veil, theme) = (self.layers.veil.as_ref()?, Theme::active());
        let view = self.layout.logical(self.layout.view);
        let words = format!("{}", only(veil.by, &veil.names));
        let button = text::text_width_at(ALL.as_bytes(), theme.text.body, theme) + 24;
        let wide = (text::text_width_at(words.as_bytes(), theme.text.body, theme) + 28 + button).min(view.w - 24).max(0);
        Some((Rect::new(view.x + (view.w - wide) / 2, view.y + 10, wide, 34), words))
    }
    /// Whether a place of the window is on the sign that says that some people's work alone shows.
    pub fn is_on_sign(&self, (x, y): (i32, i32)) -> bool { let s = self.layout.scale; self.filter_sign().is_some_and(|(r, _)| r.contains(x / s, y / s)) }
    pub fn draw_filter_sign(&self, fb: &mut Surface, theme: &Theme) {
        let Some((r, words)) = self.filter_sign() else { return };
        let round = r.h / 2;
        drawing::rounded_rect(fb, r.x - 1, r.y - 1, r.w + 2, r.h + 2, round + 1, theme.border);
        drawing::rounded_rect(fb, r.x, r.y, r.w, r.h, round, theme.accent);
        let button = text::text_width_at(ALL.as_bytes(), theme.text.body, theme) + 24;
        let all = Rect::new(r.right() - button - 4, r.y + 4, button, r.h - 8);
        text::draw_in(fb, &words, &Rect::new(r.x + 14, r.y, all.x - r.x - 20, r.h), text::Align::Left, theme.text.body, theme.text_active, theme);
        drawing::rounded_rect(fb, all.x, all.y, all.w, all.h, all.h / 2, theme.sidebar.back);
        text::draw_in(fb, ALL, &all, text::Align::Center, theme.text.body, theme.text_primary, theme);
    }

    // ---- Names ----

    /// The field stays on its line.
    fn place_name(&mut self) {
        let layers = &mut self.layers;
        let Some(key) = layers.naming.as_ref().map(|(key, _)| *key) else { return };
        let Some(i) = layers.at(key) else { layers.naming = None; return };
        let name = Spots::of(layers.row(i), &layers.lines[i]).name;
        let height = Theme::active().control_height.min(ROW - 8);
        if let Some((_, field)) = &mut layers.naming { field.set_rect(Rect::new(name.x - 4, name.y - 1 + (ROW - 8 - height) / 2, name.w + 6, height)); }
    }
    fn begin_naming(&mut self, key: Key) {
        if !self.takes_strokes() || !self.place_all() { return; }
        let Some(i) = self.layers.at(key).filter(|&i| self.layers.lines[i].kind != Kind::Paper) else { return };
        self.layers.reveal(i);
        let title = self.layers.lines[i].title();
        let mut field = TextField::new(Rect::new(0, 0, 100, 24), libcollab::wire::MAX_NAME);
        field.set_focused(true);
        field.insert_str(&title);
        field.select(0, title.chars().count());
        (self.layers.naming, self.layers.held, self.layers.news) = (Some((key, field)), None, true);
        self.place_name();
    }
    /// The name is done. One for a line of many strokes makes a group of them.
    fn end_naming(&mut self, keep: bool) {
        let Some((key, field)) = self.layers.naming.take() else { return };
        self.layers.news = true;
        let Some(line) = self.layers.line(key).filter(|line| keep && line.title() != field.text()) else { return };
        let (run, name) = (line.kind == Kind::Run, tree::name(field.text().as_bytes()));
        match name { Some(name) if run => self.gather(&[key], Some(&name)), None if run => {}, name => { self.arrange(&[key.0], Row::Name(name.unwrap_or_default().as_bytes().into())); } }
    }

    // ---- The pointer and the keys ----

    /// Something of the panel was clicked.
    fn click_layers(&mut self, part: Part) {
        let hidden = |app: &Self, key: Key| app.layers.line(key).is_some_and(Line::hidden);
        match part {
            Part::Close => self.turn_layers(),
            Part::Person(i) => self.turn_person(i),
            Part::By(i) => if let Some(veil) = self.layers.veil.clone() { self.look_at_work(CHOICES[i].0, veil.names.clone()); },
            Part::Line(PAPER) | Part::Else => { self.layers.chosen.clear(); self.deselect(); }
            Part::Line(key) | Part::Made(key) | Part::Last(key) => self.choose_line(key),
            Part::Open(key) => { if !self.layers.open.remove(&key) { self.layers.open.insert(key); } self.layers.stale = true; }
            Part::Eye(key) => { let on = !hidden(self, key); self.arrange(&self.rows_with(key), Row::Hide(on)); }
            Part::Lock(key) => { let on = !self.layers.line(key).is_some_and(Line::locked); self.arrange(&self.rows_with(key), Row::Lock(on)); }
            Part::Group => self.group_chosen(),
            Part::Ungroup => self.ungroup_chosen(),
            Part::Delete => self.delete_chosen(),
        }
    }
    /// Whether nothing else has the pointer and the keys.
    fn layers_are_free(&self, menu: &MenuBar) -> bool { !(menu.is_open() || self.covered() || self.file_busy() || self.panel.is_open() || self.panel.down || self.hand_is_down() || self.travel.holds()) }

    // ---- Drawing the panel ----

    pub fn draw_layers(&self, fb: &mut Surface, theme: &Theme) {
        let (layers, r) = (&self.layers, self.panel_of_layers());
        let (back, places) = (theme.sidebar.back, layers.places(r));
        drawing::fill_rect(fb, r.x, r.y, r.w, r.h, back);
        drawing::fill_rect(fb, r.x, r.y, 1, r.h, theme.separator);
        text::draw_in(fb, "Layers", &places.title, text::Align::Left, theme.text.heading, theme.text_primary, theme);
        let lit = |fb: &mut Surface, at: Rect, part: Part| if layers.over.as_ref() == Some(&part) { drawing::rounded_rect(fb, at.x, at.y, at.w, at.h, theme.radius, mix(back, theme.text_primary, 24)); };
        lit(fb, places.close, Part::Close);
        let s = fb.ui_scale() as i32;
        libgfx::smooth::cross(fb, (places.close.center_x() - 5) * s, (places.close.center_y() - 5) * s, 10 * s, 2 * s, theme.text_secondary);
        let names = layers.veil.as_ref().map_or(&[][..], |veil| &veil.names);
        for (i, (face, at)) in layers.people.iter().zip(&places.people).enumerate() {
            let on = names.iter().any(|name| **name == *face.name);
            if on { drawing::fill_circle(fb, at.x + at.w / 2, at.y + at.h / 2, at.w / 2 + 3, theme.accent); drawing::fill_circle(fb, at.x + at.w / 2, at.y + at.h / 2, at.w / 2 + 1, back); }
            else if layers.over == Some(Part::Person(i)) { drawing::fill_circle(fb, at.x + at.w / 2, at.y + at.h / 2, at.w / 2 + 2, mix(back, theme.text_primary, 60)); }
            // While somebody is chosen the others step back.
            let color = if on || names.is_empty() { face.color } else { let c = mix(Color::rgb(face.color[0], face.color[1], face.color[2]), back, 130); [c.r, c.g, c.b] };
            avatar(fb, *at, &Face { name: face.name.clone(), color }, theme);
        }
        for (i, ((by, word), at)) in CHOICES.iter().zip(&places.by).enumerate() {
            let on = layers.veil.as_ref().is_some_and(|veil| veil.by == *by);
            draw_button(fb, *at, word, if on { Button::Default } else { Button::Plain }, ButtonState { hovered: layers.over == Some(Part::By(i)), pressed: layers.holds(&Part::By(i)), focused: false, enabled: true }, theme);
        }
        drawing::fill_rect(fb, places.list.x, places.list.y - 1, places.list.w, 1, theme.separator);
        layers.scroll.draw_with(fb, theme, |fb| self.draw_rows_of_layers(fb, theme));
        drawing::fill_rect(fb, places.list.x, places.list.bottom(), places.list.w, 1, theme.separator);
        let (any, groups) = (!layers.chosen.is_empty(), layers.chosen.iter().any(|key| layers.line(*key).is_some_and(|line| line.kind == Kind::Group)));
        for (at, word, part, enabled) in [(places.group, if any { "Group" } else { "New Group" }, Part::Group, true), (places.ungroup, "Ungroup", Part::Ungroup, groups), (places.delete, "Delete", Part::Delete, any)] {
            draw_button(fb, at, word, Button::Plain, ButtonState { hovered: layers.over.as_ref() == Some(&part), pressed: layers.holds(&part), focused: false, enabled }, theme);
        }
    }
    fn draw_rows_of_layers(&self, fb: &mut Surface, theme: &Theme) {
        let (layers, back, now) = (&self.layers, theme.sidebar.back, seconds());
        let drags = layers.drags();
        let drop = drags.as_ref().and_then(|(_, drop)| *drop);
        // What is chosen in a line that is closed shows on that one, but not as strongly.
        let holds = match layers.chosen[..] { [(id, false)] if layers.at((id, false)).is_none() => layers.shows(id), _ => None };
        let target = layers.target();
        for i in layers.in_view() {
            let (line, at) = (&layers.lines[i], layers.row(i));
            let spots = Spots::of(at, line);
            let chosen = layers.chosen.contains(&line.key);
            let over = layers.over.as_ref().is_some_and(|part| part.key() == Some(line.key)) && layers.held.is_none();
            let into = matches!(drop, Some(Drop { mark: Mark::Group(group), .. }) if group == i);
            let ground = if into { mix(back, theme.accent, 90) } else if chosen { if layers.focus { theme.selected_focus } else { theme.selected_soft } } else if holds == Some(i) { mix(back, theme.accent, 36) } else if over { mix(back, theme.text_primary, 14) } else { back };
            let box_ = Rect::new(at.x + 3, at.y + 1, at.w - 5, at.h - 2);
            if into { drawing::rounded_rect(fb, box_.x - 1, box_.y - 1, box_.w + 2, box_.h + 2, theme.radius + 1, theme.accent); }
            if ground != back { drawing::rounded_rect(fb, box_.x, box_.y, box_.w, box_.h, theme.radius, ground); }
            let off = line.thing.as_ref().is_some_and(|thing| thing.note().off);
            let faint = |color: Color| if off { mix(color, ground, 130) } else { color };
            if line.opens() { icons::draw(fb, if line.open { Icon::Opened } else { Icon::Closed }, spots.arrow.x, spots.arrow.y, spots.arrow.w, &Palette::of(theme)); }
            let p = spots.picture;
            // More than one thing looks like a small stack.
            if line.opens() { drawing::rounded_rect(fb, p.x + 3, p.y - 3, p.w, p.h, 3, mix(ground, theme.text_primary, 60)); }
            drawing::fill_rect(fb, p.x - 1, p.y - 1, p.w + 2, p.h + 2, mix(ground, theme.text_primary, 90));
            let paper = self.canvas().base().mean();
            drawing::fill_rect(fb, p.x, p.y, p.w, p.h, Color::rgb(paper[0], paper[1], paper[2]));
            layers.pictures.draw(fb, line.key, p);
            if off { drawing::shade(fb, p.x - 1, p.y - 1, p.w + 2, p.h + 2, ground, 150); }
            let named = layers.naming.as_ref().filter(|(key, _)| *key == line.key);
            if named.is_none() { text::draw_in(fb, &line.title(), &spots.name, text::Align::Left, theme.text.body, faint(theme.text_primary), theme); }
            if line.kind == Kind::Paper { continue; }
            if named.is_none() {
                avatar(fb, spots.made, &layers.face(line.made.as_ref()), theme);
                if let Some(who) = line.other() { avatar(fb, spots.last, &layers.face(Some(who)), theme); }
                let told = if target == Some(line.key.0) && line.kind == Kind::Group { "Drawing in here".into() } else { line.last.as_ref().or(line.made.as_ref()).map_or_else(|| "unknown".into(), |who| ago(now, who.time)) };
                text::draw_in(fb, &told, &spots.time, text::Align::Left, theme.text.small, faint(theme.text_secondary), theme);
            }
            let quiet = mix(ground, theme.text_secondary, 90);
            // The eye of what is hidden with a group round it is open, and as faint as the row.
            draw_eye(fb, spots.eye, !line.hidden(), if line.hidden() || !off { theme.text_primary } else { quiet });
            let fast = line.thing.as_ref().is_some_and(|thing| thing.note().fast);
            draw_lock(fb, spots.lock, fast, if line.locked() { theme.text_primary } else if fast { theme.text_secondary } else { quiet });
        }
        if let Some((_, field)) = &layers.naming { field.draw(fb, theme); }
        if let Some(Drop { mark: Mark::Line { y, x }, .. }) = drop {
            let right = layers.scroll.view().right() - 4;
            drawing::fill_rect(fb, x, y - 1, right - x, 3, theme.accent);
            drawing::fill_circle(fb, x, y, 4, theme.accent);
        }
        // What is dragged goes with the pointer.
        if let (Some((goes, _)), Some(held)) = (&drags, &layers.held) {
            let title = match (&held.part, goes.len()) { (Part::Line(key), _) if layers.chosen.len() == 1 => layers.line(*key).map(Line::title), (_, n) => Some(format!("{n} layers")) }.unwrap_or_default();
            let wide = (text::text_width_at(title.as_bytes(), theme.text.body, theme) + 20).min(WIDTH - 60);
            let r = Rect::new(held.at.0 + 10, held.at.1 + 8, wide, 26);
            drawing::rounded_rect(fb, r.x - 1, r.y - 1, r.w + 2, r.h + 2, theme.radius + 1, theme.accent);
            drawing::rounded_rect(fb, r.x, r.y, r.w, r.h, theme.radius, back);
            text::draw_in(fb, &title, &r.inset(6), text::Align::Left, theme.text.body, theme.text_primary, theme);
        }
    }
    /// The semantic nodes, in logical units: `layers` with what is filtered, a `layer-` and its place in the list for each line
    /// in view, with its eye and its lock, the people and the choices of the filter, and the sign over the drawing.
    pub fn layer_nodes(&self) -> Vec<Node> {
        let layers = &self.layers;
        let node = |key: String, role, name: String, value, at: Rect, clip: Rect, parent: &str| Node { key, parent: Some(parent.into()), role, name, value, bounds: at.as_tree_rect(), clip: at.intersection(clip).as_tree_rect(), flags: vec![Flag::Enabled, Flag::Visible] };
        let window = self.logical_window();
        let mut nodes = Vec::new();
        if let Some((r, words)) = self.filter_sign() { nodes.push(node("layers-sign".into(), Role::Button, words, libjson::Value::Null, r, window, "root")); }
        let r = self.panel_of_layers();
        if r.w == 0 { return nodes; }
        let (theme, places, list) = (Theme::active(), layers.places(r), layers.scroll.view());
        nodes.push(node("layers".into(), Role::List, "Layers".into(), json!({"count": layers.lines.len(), "only": layers.veil.as_ref().map(|veil| only(veil.by, &veil.names)), "naming": layers.naming.as_ref().map(|(_, field)| field.text())}), r, window, "root"));
        for (key, name, at) in [("layers-close", "Close", places.close), ("layers-group", "Group", places.group), ("layers-ungroup", "Ungroup", places.ungroup), ("layers-delete", "Delete", places.delete)] { nodes.push(node(key.into(), Role::Button, name.into(), libjson::Value::Null, at, r, "layers")); }
        for (i, (face, at)) in layers.people.iter().zip(&places.people).enumerate() { nodes.push(node(format!("layers-person-{i}"), Role::Button, face.name.clone(), libjson::Value::Null, *at, r, "layers")); }
        for (i, ((_, word), at)) in CHOICES.iter().zip(&places.by).enumerate() { nodes.push(node(format!("layers-by-{i}"), Role::Button, (*word).into(), libjson::Value::Null, *at, r, "layers")); }
        for i in layers.in_view() {
            let (line, at) = (&layers.lines[i], layers.row(i));
            let (spots, name) = (Spots::of(at, line), |who: &Option<Who>| who.as_ref().map(|who| who.name.to_string()));
            let mut n = node(format!("layer-{i}"), Role::Listitem, line.title(), json!({"kind": format!("{:?}", line.kind), "many": line.many, "level": line.level + usize::from(line.inner), "open": line.open, "hidden": line.hidden(), "locked": line.locked(), "made": name(&line.made), "changed": name(&line.last)}), at, list, "layers");
            if layers.chosen.contains(&line.key) { n.flags.push(Flag::Selected); }
            nodes.push(n);
            if line.kind == Kind::Paper { continue; }
            for (key, at) in [("eye", spots.eye), ("lock", spots.lock)] { nodes.push(node(format!("layer-{i}-{key}"), Role::Button, key.into(), libjson::Value::Null, at, list, "layers")); }
            if line.opens() { nodes.push(node(format!("layer-{i}-open"), Role::Button, "open".into(), libjson::Value::Null, spots.arrow, list, "layers")); }
        }
        nodes.extend(layers.scroll.bar_nodes("layers", r, theme));
        nodes
    }
}
const ALL: &str = "Show All";
const LOCKED: &str = "That is locked. Click its lock first";
/// Why something that somebody drew is not there.
pub const FULL: &str = "There is no more room over what is hidden. Show or delete that first";
const SHOWS_AGAIN: &str = "Everything shows again, for you to see what you draw";
impl Part {
    fn key(&self) -> Option<Key> { match self { Part::Line(key) | Part::Open(key) | Part::Eye(key) | Part::Lock(key) | Part::Made(key) | Part::Last(key) => Some(*key), _ => None } }
}
impl Layers { fn holds(&self, part: &Part) -> bool { self.held.as_ref().is_some_and(|held| held.part == *part) && self.over.as_ref() == Some(part) } }

/// The keys while a name is written, and those for the rows that are chosen, while the panel was pressed last. Returns `None`
/// for all others.
pub fn key(app: &mut App, menu: &MenuBar, delivered: &breengel::Delivered, redraw: &mut bool) -> Option<Handled> {
    if app.layout.layers.w == 0 { return None; }
    let done = |app: &mut App, redraw: &mut bool| { app.bring_up(); app.layers.news = false; invalidate(app, redraw, None); Some(Handled::Redraw) };
    if app.layers.naming.is_some() && !menu.is_open() && !app.covered() {
        let event = match &delivered.event {
            Event::KeyPress { keycode, .. } => {
                if super::is_modifier(*keycode) { return None; }
                app.picking.chord = None;
                let input = delivered.event.key_input()?;
                match input.key {
                    Press::Escape => { app.end_naming(false); return done(app, redraw); }
                    Press::Tab => { app.end_naming(true); return done(app, redraw); }
                    // Plain typing arrives again as `Event::Text`, and so does a Command chord's letter, which is none.
                    Press::Char | Press::Space if libbui::shortcut::types_text(&input) => return Some(Handled::NoChange),
                    _ => {}
                }
                let (_, field) = app.layers.naming.as_mut()?;
                if input.primary() && !field.takes_chord(&input) { app.end_naming(true); return None; }
                let event = field.key(&input);
                if matches!(input.key, Press::Char | Press::Space) { app.picking.chord = Some(input.text.into()); }
                event
            }
            Event::Text { text } => {
                if app.picking.chord.take().is_some_and(|c| c == *text) || text.chars().all(char::is_control) { return Some(Handled::NoChange); }
                app.layers.naming.as_mut()?.1.key(&libbui::KeyInput::text(text))
            }
            _ => return None,
        };
        if event == TextEvent::Submitted { app.end_naming(true); return done(app, redraw); }
        let part = app.layers_damage();
        invalidate(app, redraw, part);
        return Some(Handled::Redraw);
    }
    let Event::KeyPress { .. } = delivered.event else { return None };
    let input = delivered.event.key_input()?;
    if !app.layers.focus || app.layers.chosen.is_empty() || !app.layers_are_free(menu) || app.text.is_some() || app.polygon.is_some() || input.primary() { return None; }
    match input.key {
        Press::Backspace | Press::Delete => if app.takes_strokes() { app.delete_chosen(); },
        Press::Escape => { app.layers.chosen.clear(); app.deselect(); }
        Press::Enter => { let [key] = app.layers.chosen[..] else { return None }; app.begin_naming(key); }
        _ => return None,
    }
    done(app, redraw)
}

/// The pointer over the panel, and over the sign that something is filtered. Returns `None` for what is neither's.
pub fn pointer(app: &mut App, menu: &MenuBar, delivered: &breengel::Delivered, redraw: &mut bool) -> Option<Handled> {
    let (r, s, now) = (app.panel_of_layers(), app.layout.scale, delivered.time_ns / 1_000_000);
    // The panel alone is drawn again for what shows there alone.
    let shows = |app: &mut App, redraw: &mut bool, tip: bool| {
        if tip { invalidate(app, redraw, None); } else if app.layers.news { let part = app.layers_damage(); invalidate(app, redraw, part); } else { return Some(Handled::NoChange); }
        app.layers.news = false;
        Some(Handled::Redraw)
    };
    match delivered.event {
        Event::Timer { id: TIP, .. } => { let tip = app.layers.tooltip.tick(now); return shows(app, redraw, tip); }
        Event::Timer { id: BAR, .. } => { if app.layers.scroll.tick(now) { app.layers.news = true; app.place_name(); } return shows(app, redraw, false); }
        _ => {}
    }
    let free = app.layers_are_free(menu);
    let bar = app.layers.scroll.held();
    let ours = bar || app.layers.held.is_some();
    match delivered.event {
        Event::MouseButton { button: breengel::buttons::LEFT, pressed: true, x, y } => {
            let at = (x / s, y / s);
            let input = InputState::from_raw(at.0, at.1, 1, 0, now);
            let tip = app.layers.tooltip.hide();
            if let Some((_, field)) = &mut app.layers.naming {
                let event = field.update(&input);
                if field.is_focused() && event != TextEvent::Submitted { app.layers.news = true; app.layers.held = None; return shows(app, redraw, tip); }
                app.end_naming(true);
                app.bring_up();
                invalidate(app, redraw, None);
            }
            if !free { return None; }
            if app.filter_sign().is_some_and(|(r, _)| r.contains(at.0, at.1)) { app.show_all(); invalidate(app, redraw, None); return Some(Handled::Redraw); }
            app.layers.news |= app.layers.focus != r.contains(at.0, at.1);
            app.layers.focus = r.contains(at.0, at.1);
            if !app.layers.focus { if app.layers.news || tip { shows(app, redraw, tip); } return None; }
            change_panel(app, redraw, Panel::leave);
            if app.layers.scroll.update(&input) { app.layers.news |= app.layers.scroll.last_update_redraw(); app.place_name(); return shows(app, redraw, tip); }
            let part = app.layers.part(r, at)?;
            // The second click on a line is on its name.
            let again = matches!(&part, Part::Line(key) if app.layers.click.take().is_some_and(|(last, then)| last == *key && now.saturating_sub(then) < DOUBLE));
            if let (Part::Line(key), true) = (&part, again) { let key = *key; app.begin_naming(key); return shows(app, redraw, tip); }
            if let Part::Line(key) = part { app.layers.click = Some((key, now)); }
            (app.layers.over, app.layers.news) = (Some(part.clone()), true);
            app.layers.held = Some(Held { part, from: at, at, drags: false, over: None });
            shows(app, redraw, tip)
        }
        Event::MouseButton { button: breengel::buttons::LEFT, pressed: false, x, y } => {
            let at = (x / s, y / s);
            if bar { app.layers.scroll.update(&InputState::from_raw(at.0, at.1, 0, 1, now)); app.layers.news = true; app.place_name(); return shows(app, redraw, false); }
            let held = app.layers.held.as_mut()?;
            held.at = at;
            let drags = app.layers.drags();
            let held = app.layers.held.take()?;
            match drags {
                Some((goes, drop)) => if let Some(drop) = drop { app.arrange(&goes, Row::Lay(drop.place)); },
                None if app.layers.part(r, at).as_ref() == Some(&held.part) => app.click_layers(held.part),
                None => {}
            }
            app.bring_up();
            app.layers.news = false;
            invalidate(app, redraw, None);
            Some(Handled::Redraw)
        }
        Event::MouseMove { x, y } => {
            let at = (x / s, y / s);
            if bar { app.layers.scroll.update(&InputState::from_raw(at.0, at.1, 1, 1, now)); app.layers.news |= app.layers.scroll.last_update_redraw(); app.place_name(); return shows(app, redraw, false); }
            if let Some(held) = &mut app.layers.held {
                held.at = at;
                let far = (at.0 - held.from.0).abs().max((at.1 - held.from.1).abs()) >= 4;
                let row = match held.part { Part::Line(key) | Part::Made(key) | Part::Last(key) if key != PAPER => Some(key), _ => None };
                if let Some(key) = row.filter(|_| far && !held.drags) {
                    held.drags = true;
                    app.layers.click = None;
                    // A line that is not chosen goes alone, and is chosen from then on.
                    if !app.layers.chosen.contains(&key) { app.deselect(); (app.layers.chosen, app.layers.first, app.layers.selected) = (vec![key], Some(key), None); app.bring_up(); invalidate(app, redraw, None); }
                }
                if app.layers.held.as_ref().is_some_and(|held| held.drags) { app.layers.news = true; libbui::pointer::want(libbui::pointer::Shape::Hand); }
                else { let over = app.layers.part(r, at); app.layers.news |= over != app.layers.over; app.layers.over = over; }
                return shows(app, redraw, false);
            }
            if free && app.filter_sign().is_some_and(|(r, _)| r.contains(at.0, at.1)) { libbui::pointer::want(libbui::pointer::Shape::Hand); return Some(Handled::NoChange); }
            let over = if free { app.layers.part(r, at) } else { None };
            let inside = over.is_some();
            let input = InputState::from_raw(if inside { at.0 } else { -1 }, if inside { at.1 } else { -1 }, 0, 0, now);
            if r.w > 0 && app.layers.scroll.update(&input) { app.layers.news |= app.layers.scroll.last_update_redraw(); }
            app.layers.news |= over != app.layers.over;
            let hint = over.as_ref().and_then(|part| app.layers.hint(r, part));
            app.layers.tooltip.update(&input, hint.iter().map(|(control, text)| Hint { control: *control, text, shortcut: Shortcut::NONE }));
            let tip = app.layers.tooltip.last_update_redraw();
            app.layers.over = over;
            if inside { change_panel(app, redraw, Panel::leave); }
            if inside { return shows(app, redraw, tip); }
            if app.layers.news || tip { shows(app, redraw, tip); }
            None
        }
        Event::Scroll { delta_y, .. } if (free || ours) && r.contains(app.pointed.0 / s, app.pointed.1 / s) => {
            let tip = app.layers.tooltip.hide();
            app.layers.news |= app.layers.scroll.wheel(0, delta_y);
            if !ours { app.layers.over = app.layers.part(r, (app.pointed.0 / s, app.pointed.1 / s)); }
            app.place_name();
            shows(app, redraw, tip)
        }
        // A drag goes on outside the window until its release.
        Event::PointerLeave { .. } if ours => Some(Handled::NoChange),
        Event::PointerLeave { .. } | Event::PointerCancel => {
            if app.layers.over.take().is_some() | app.layers.held.take().is_some() | bar { app.layers.scroll.update(&InputState::from_raw(-1, -1, 0, u32::from(bar), now)); app.layers.news = true; shows(app, redraw, false); }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{super::{canvas::{brew, recipe, shape::Style}, deliver, menu, tests::canvas_area_app, UNDO}, *};
    use breengel::Modifiers;

    const RED: Paint = Paint { texture: 0, color: [220, 20, 20] };
    fn shape(tool: usize, (x, y): (i32, i32)) -> Vec<DrawOp> { super::super::collab::stroke(tool, 5, Style::Filled, RED, &[(x, y), (x + 40, y + 30)]) }
    /// A window with the panel, in which Sam drew a rectangle, a circle, and a polygon, the last one topmost.
    struct Desk { app: App, menu: MenuBar, now_ms: u64 }
    impl Desk {
        fn new() -> Self {
            let mut app = canvas_area_app(1);
            (app.layers.own, app.layers.shown) = (Some("Sam".into()), true);
            app.resize_view(1400, 900);
            for (tool, x) in [(3, 0), (4, 60), (2, 120)] { app.put(shape(tool, (x, 0))); }
            let mut desk = Self { app, menu: menu(), now_ms: 1000 };
            desk.follow();
            desk
        }
        fn follow(&mut self) { self.app.list_layers(Instant::now()); }
        fn send(&mut self, event: Event) {
            self.now_ms += 10;
            deliver(&mut self.app, &mut self.menu, &breengel::Delivered { serial: 1, time_ns: self.now_ms * 1_000_000, clicks: 1, modifiers: breengel::Modifiers::default(), num_lock: false, event }, &mut false);
            self.follow();
        }
        fn at(&self, key: &str) -> (i32, i32) {
            let [x, y, w, h] = self.app.layer_nodes().into_iter().find(|n| n.key == key).unwrap_or_else(|| panic!("no {key}")).bounds.map(|v| v as i32);
            (x + w / 2, y + h / 2)
        }
        fn button(&mut self, pressed: bool, (x, y): (i32, i32)) { self.send(Event::MouseButton { button: breengel::buttons::LEFT, pressed, x, y }); }
        fn click(&mut self, key: &str) { self.now_ms += 1000; let at = self.at(key); self.button(true, at); self.button(false, at); }
        /// Drag a line to a place as far below the top of another one.
        fn drag(&mut self, key: &str, to: &str, down: i32) {
            let (from, (x, y)) = (self.at(key), self.at(to));
            self.button(true, from);
            for at in [(from.0 + 6, from.1), (x, y - ROW / 2 + down)] { self.send(Event::MouseMove { x: at.0, y: at.1 }); }
            self.button(false, (x, y - ROW / 2 + down));
        }
        fn write(&mut self, text: &str) { self.send(Event::Text { text: text.into() }); }
        fn key(&mut self, keycode: u32) { self.send(Event::KeyPress { ascii: 0, keycode, modifiers: Modifiers::default(), text: "".into(), repeat: false }); }
        fn told(&self) -> Vec<(String, usize)> { self.app.layers.lines.iter().map(|line| (line.title(), line.level)).collect() }
    }
    fn list(lines: &[(&str, usize)]) -> Vec<(String, usize)> { lines.iter().map(|(name, level)| (name.to_string(), *level)).collect() }

    #[test]
    fn rows_are_chosen_grouped_dragged_hidden_and_named_by_hand() {
        let mut desk = Desk::new();
        assert_eq!(desk.told(), list(&[("Red line", 0), ("Red circle", 0), ("Red rectangle", 0), ("Paper", 0)]));
        // A row that is chosen is selected on the drawing, and the other way round.
        desk.click("layer-0");
        let top = desk.app.whole().rows().next().unwrap().0;
        assert_eq!((desk.app.tool, desk.app.selected()), (SELECT, Some(top)));
        let low = desk.app.whole().rows().last().unwrap().0;
        desk.app.select_thing(low);
        desk.follow();
        assert_eq!(desk.app.layers.chosen, [(low, false)]);
        // A group of the top one, and the lowest one dropped on it, both by Kim: a step of Undo each.
        desk.app.layers.own = Some("Kim".into());
        desk.click("layer-0");
        desk.click("layers-group");
        assert_eq!((desk.told(), desk.app.undo_depth()), (list(&[("Group", 0), ("Red line", 1), ("Red circle", 0), ("Red rectangle", 0), ("Paper", 0)]), 4));
        desk.drag("layer-3", "layer-0", ROW / 2);
        assert_eq!((desk.told(), desk.app.undo_depth()), (list(&[("Group", 0), ("Red rectangle", 1), ("Red line", 1), ("Red circle", 0), ("Paper", 0)]), 5));
        // Only the row that was dragged says that somebody changed it.
        assert_eq!(desk.app.layers.lines.iter().map(|line| line.last.as_ref().map(|who| &*who.name)).collect::<Vec<_>>(), [None, Some("Kim"), None, None, None]);
        // A group does not go into itself, nor does a click move anything.
        desk.drag("layer-0", "layer-2", 5);
        desk.click("layer-3");
        assert_eq!(desk.app.undo_depth(), 5);
        // Under the last one of the group on the left is out of it.
        let (x, y) = desk.at("layer-2");
        desk.button(true, desk.at("layer-1"));
        for at in [(x, y - 20), (desk.app.panel_of_layers().x + 8, y + ROW / 2 - 4)] { desk.send(Event::MouseMove { x: at.0, y: at.1 }); }
        desk.button(false, (desk.app.panel_of_layers().x + 8, y + ROW / 2 - 4));
        assert_eq!(desk.told(), list(&[("Group", 0), ("Red line", 1), ("Red rectangle", 0), ("Red circle", 0), ("Paper", 0)]));
        desk.app.command(UNDO);
        desk.follow();
        assert_eq!(desk.told()[1], ("Red rectangle".into(), 1));
        // The eye hides all of the group, and what is hidden is not in anybody's hand.
        desk.click("layer-0-eye");
        assert_eq!(desk.app.whole().shows((5, 25), 0), None);
        desk.click("layer-0-eye");
        assert_eq!(desk.app.whole().shows((5, 25), 0), Some(low));
        // Two clicks, a name, and Return.
        desk.click("layer-3");
        desk.button(true, desk.at("layer-3"));
        desk.button(false, desk.at("layer-3"));
        desk.write("Sun");
        desk.write("ny");
        assert_eq!(desk.told()[3].0, "Red circle");
        desk.key(breengel::keys::ENTER);
        assert_eq!(desk.told()[3].0, "Sunny");
        // Plus and minus are letters of a name, and do not zoom.
        desk.key(breengel::keys::ENTER);
        for (keycode, text) in [(13, "="), (12, "-")] {
            desk.send(Event::KeyPress { ascii: text.as_bytes()[0], keycode, modifiers: Modifiers::default(), text: text.into(), repeat: false });
            desk.write(text);
        }
        assert_eq!((desk.app.layers.naming.as_ref().unwrap().1.text(), desk.app.view.moves()), ("=-", false));
        desk.key(breengel::keys::ESC);
        // A locked one stays, and says why.
        desk.click("layer-3-lock");
        desk.click("layer-3");
        assert_eq!(desk.app.selected(), None);
        desk.click("layers-delete");
        assert_eq!((desk.app.message.as_str(), desk.told().len()), (LOCKED, 5));
        desk.click("layer-0");
        desk.click("layers-delete");
        assert_eq!(desk.told(), list(&[("Sunny", 0), ("Paper", 0)]));
    }
    #[test]
    fn what_is_drawn_goes_into_the_group_that_is_chosen_also_in_a_session() {
        for shared in [false, true] {
            let mut desk = Desk::new();
            desk.click("layers-group");
            if shared { desk.app.share(Some("Sam")); desk.follow(); }
            let depth = desk.app.undo_depth();
            desk.app.choose(Choice::Tool(1));
            // A session sends what the paint stands for first, and that takes a number, too.
            let mut goo = recipe::first(0);
            goo.name = "Goo".into();
            let (_, goo) = brew::make(goo);
            desk.app.put(super::super::collab::stroke(4, 5, Style::Filled, goo, &[(0, 100), (40, 130)]));
            desk.follow();
            assert_eq!((desk.told()[..2].to_vec(), desk.app.undo_depth()), (list(&[("Group", 0), ("Goo circle", 1)]), depth + 1), "{shared}");
            let oval = &desk.app.layers.lines[1];
            assert_eq!((oval.made.as_ref().map(|who| &*who.name), oval.last.is_none()), (Some("Sam"), true), "{shared}");
        }
    }
    /// The panel need not be open, nor have been.
    #[test]
    fn a_group_is_of_what_is_selected_also_while_the_panel_is_closed() {
        let mut app = canvas_area_app(1);
        for x in [0, 60] { app.put(shape(3, (x, 0))); }
        let low = app.whole().rows().last().unwrap().0;
        app.choose(Choice::Tool(SELECT));
        app.select_thing(low);
        app.command(GROUP);
        let told = |app: &App| app.whole().rows().map(|(_, thing)| (thing.is_group(), thing.note().group.is_some())).collect::<Vec<_>>();
        assert_eq!(told(&app), [(false, false), (true, false), (false, true)]);
        app.command(UNGROUP);
        assert_eq!(told(&app), [(false, false); 2]);
    }
    #[test]
    fn a_click_after_a_shortcut_chooses_that_row_alone() {
        let mut desk = Desk::new();
        desk.click("layer-0");
        // Command 0. The window system keeps the Command key, and only the 0 comes with it.
        let modifiers = Modifiers { logo: true, ..Modifiers::default() };
        desk.send(Event::KeyPress { ascii: 0, keycode: 11, modifiers, text: String::new(), repeat: false });
        assert!(desk.app.picking.held.primary);
        desk.send(Event::KeyRelease { keycode: 11, modifiers });
        desk.click("layer-1");
        assert_eq!(desk.app.layers.chosen.len(), 1);
    }
    #[test]
    fn a_chosen_group_goes_with_the_hand_by_anything_in_it() {
        for shared in [false, true] {
            let mut desk = Desk::new();
            if shared { desk.app.share(Some("Sam")); desk.follow(); }
            desk.click("layer-0");
            desk.app.picking.held.shift = true;
            desk.click("layer-1");
            desk.app.picking.held.shift = false;
            desk.click("layers-group");
            let places = |app: &App| app.whole().rows().filter(|row| !row.1.is_group()).map(|row| (row.1.place().x, row.1.place().y)).collect::<Vec<_>>();
            let (before, depth) = (places(&desk.app), desk.app.undo_depth());
            assert_eq!(desk.told().iter().map(|line| line.1).collect::<Vec<_>>(), [0, 1, 1, 0, 0]);
            let spot = |desk: &Desk, at| desk.app.view.spot(at);
            // By the circle, which begins at 60 with its middle there.
            let from = spot(&desk, (62, 2));
            desk.button(true, from);
            for by in [2, 30] { desk.send(Event::MouseMove { x: from.0 + by, y: from.1 + 2 * by }); }
            // The window shows it there, the drawing has it as it was, and Escape puts it back.
            assert!(places(&desk.app) == before && desk.app.picture().state() != desk.app.whole().state() && desk.app.can_undo());
            desk.key(1);
            assert!(desk.app.picture().state() == desk.app.whole().state());
            desk.button(false, from);
            assert_eq!(desk.app.undo_depth(), depth);
            desk.button(true, from);
            desk.send(Event::MouseMove { x: from.0 + 30, y: from.1 + 60 });
            desk.button(false, (from.0 + 30, from.1 + 60));
            let moved: Vec<_> = before.iter().enumerate().map(|(i, at)| if i < 2 { (at.0 + 30, at.1 + 60) } else { *at }).collect();
            assert_eq!((places(&desk.app), desk.app.undo_depth(), desk.app.selected()), (moved, depth + 1, None), "{shared}");
            assert!(desk.app.layers.target().is_some());
            desk.app.command(UNDO);
            assert_eq!(places(&desk.app), before, "{shared}");
            // The rectangle is not in it, and a click is for one thing alone.
            let out = spot(&desk, (10, 10));
            desk.button(true, out);
            desk.button(false, out);
            assert!(desk.app.selected().is_some() && desk.app.whole().thing(desk.app.selected().unwrap()).unwrap().note().group.is_none());
            desk.click("layer-0");
            desk.button(true, from);
            desk.button(false, from);
            assert!(desk.app.whole().thing(desk.app.selected().unwrap()).unwrap().note().group.is_some());
        }
    }
    #[test]
    fn a_template_that_somebody_opens_beside_a_session_is_under_the_own_name() {
        let mut desk = Desk::new();
        desk.app.share(Some("Visitor"));
        desk.app.begin(&shape(3, (0, 0)));
        assert!(desk.app.session.is_none());
        assert_eq!(desk.app.whole().rows().map(|(_, thing)| thing.note().made.as_ref().map(|who| who.name.to_string())).collect::<Vec<_>>(), [Some("Sam".to_string())]);
    }
    /// Hosting numbers the things first and then the groups, and the group that was chosen is another number.
    #[test]
    fn what_is_chosen_stays_so_when_hosting_begins() {
        for among in [false, true] {
            let mut desk = Desk::new();
            desk.click("layer-0");
            desk.click("layers-group");
            desk.click("layer-4");
            desk.app.put(shape(4, (0, 100)));
            desk.follow();
            assert_eq!(desk.told()[..2], list(&[("Red circle", 0), ("Group", 0)]));
            desk.click("layer-1");
            if among { desk.app.share(Some("Sam")); } else {
                let core = super::super::collab::Core::host("Sam", desk.app.canvas().clone());
                desk.app.begin_session(super::super::collab::session_fixture(core));
            }
            desk.follow();
            assert!(desk.app.layers.line(desk.app.layers.chosen[0]).unwrap().kind == Kind::Group && desk.app.layers.chosen.len() == 1, "{among}");
            desk.click("layers-delete");
            assert_eq!(desk.told(), list(&[("Red circle", 0), ("Red circle", 0), ("Red rectangle", 0), ("Paper", 0)]), "{among}");
        }
    }
    #[test]
    fn the_filter_is_a_view_that_nothing_reaches_through() {
        let mut desk = Desk::new();
        desk.app.layers.own = Some("Kim".into());
        desk.app.put(shape(4, (0, 0)));
        desk.follow();
        let state = desk.app.whole().state();
        assert_eq!(desk.app.layers.people.iter().map(|face| face.name.as_str()).collect::<Vec<_>>(), ["Kim", "Sam"]);
        // What was chosen and does not show any more is not chosen: Delete would take it away unseen.
        desk.click("layer-0");
        desk.click("layers-person-1");
        desk.click("layers-by-0");
        desk.follow();
        assert!(desk.app.layers.chosen.is_empty());
        desk.click("layers-delete");
        assert_eq!(desk.app.whole().state(), state);
        assert_eq!((desk.told().len(), desk.app.filter_sign().unwrap().1.as_str()), (4, "Only what Sam made"));
        // Kim's oval lies over the rectangle: neither the arrow, nor a fill, nor the eraser finds it.
        let drawing = desk.app.whole().clone();
        let hidden = drawing.rows().next().unwrap().0;
        assert!(drawing.shows((20, 15), 0) == Some(hidden) && desk.app.seen(&drawing).shows((20, 15), 0) != Some(hidden));
        for tool in [super::super::FILL, ERASER] {
            desk.app.put(super::super::collab::stroke(tool, 9, Style::Outline, Paint { texture: 0, color: [0, 0, 250] }, &[(20, 15), (22, 15)]));
            let now = desk.app.whole();
            assert!(now.state() != state && Arc::ptr_eq(now.thing(hidden).unwrap(), drawing.thing(hidden).unwrap()), "{tool}");
            desk.app.command(UNDO);
        }
        assert_eq!(desk.app.whole().state(), state);
        // Kim would not see the next one, so everything shows again, as with a click on the sign.
        desk.app.see_own();
        assert!(desk.app.layers.veil.is_none() && desk.app.message == SHOWS_AGAIN);
        desk.click("layers-person-1");
        desk.click("layers-sign");
        assert!(desk.app.layers.veil.is_none());
    }
}
