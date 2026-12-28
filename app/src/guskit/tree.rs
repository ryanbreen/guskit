//! The tree of layers. Every thing of a drawing is a row of it, and a group is a row that holds others, also other groups.
//!
//! A group is a thing that paints nothing (`Form::Group`). In the order of drawing it lies right over all that it holds, so
//! that the order says the same with groups as without them, and what each row holds in its `Note` is the group that it is
//! in, its name, whether it shows, whether it can be changed, and who made and changed it.
//!
//! What several people do at once ends in one tree on every side, for each does all of it in the host's order. A row that is
//! gone does nothing any more, no group comes to lie in itself, and a row that should lie beside one that is gone stays
//! where it is. So nothing is ever lost but what somebody removed by its number.
use super::*;
use libcollab::wire::{put_count, put_int, By, Place, Reader, Row as Change, MAX_NAME};

/// The most groups of a drawing, and how many of them can lie in each other.
const GROUPS: usize = 2000;
const DEPTH: usize = 16;
/// The most people of whom a row remembers that they changed it: the last ones.
const PEOPLE: usize = 16;

/// Somebody, by the name that a session knew them by, and when, in seconds since 1970.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who { pub name: Arc<str>, pub time: u32 }
/// What a row of the tree is beside what it paints.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    /// The group that it lies in.
    pub group: Option<Id>,
    /// The name that somebody gave it.
    pub name: Option<Arc<str>>,
    /// Whether it itself is hidden, and locked.
    pub hidden: bool,
    pub locked: bool,
    /// Nobody is known for what was drawn before Gus Kit kept names.
    pub made: Option<Who>,
    /// Everybody who changed it, each once, whoever did last at the end.
    pub changed: Vec<Who>,
    /// Whether it or a group round it is hidden, and locked (`Scene::refresh`).
    pub off: bool,
    pub fast: bool,
}
/// A name from outside as it is kept and shown: of at most `MAX_NAME` bytes, and with no sign that would do something.
/// `None` for no name.
pub fn name(bytes: &[u8]) -> Option<Arc<str>> {
    // Beside the control characters, those that turn the way of what is written, or take no room.
    let acts = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let mut name = String::from_utf8_lossy(bytes).replace(acts, "\u{fffd}");
    while name.len() > MAX_NAME { name.pop(); }
    let name = name.trim();
    (!name.is_empty()).then(|| name.into())
}
impl Note {
    pub(super) fn touch(&mut self, who: &Who) {
        self.changed.retain(|other| other.name != who.name);
        if self.changed.len() >= PEOPLE { self.changed.remove(0); }
        self.changed.push(who.clone());
    }
    /// Whether it says anything that a drawing of before did not, and whether that is more than who and when.
    fn says(&self) -> bool { self.made.is_some() || !self.changed.is_empty() || self.shapes() }
    fn shapes(&self) -> bool { self.name.is_some() || self.hidden || self.locked }
    /// All of it for the digest of the row.
    pub(super) fn put_all(&self, b: &mut Vec<u8>) {
        if !self.says() { return; }
        let mut names = Vec::new();
        self.put(&mut names, &mut 0, b);
        for name in names { put_count(name.len() as u32, b); b.extend_from_slice(name.as_bytes()); }
    }
    /// It with the names by their places in a list, and each time by how much later it is than the last one.
    fn put(&self, names: &mut Vec<Arc<str>>, last: &mut u32, b: &mut Vec<u8>) {
        let has = |on: bool, bit: u8| u8::from(on) << bit;
        b.push(has(self.made.is_some(), 0) | has(!self.changed.is_empty(), 1) | has(self.name.is_some(), 2) | has(self.hidden, 3) | has(self.locked, 4));
        let mut put = |who: &Who, b: &mut Vec<u8>| {
            let at = names.iter().position(|name| *name == who.name).unwrap_or_else(|| { names.push(who.name.clone()); names.len() - 1 });
            put_count(at as u32, b);
            put_int(who.time.wrapping_sub(*last) as i32, b);
            *last = who.time;
        };
        if let Some(who) = &self.made { put(who, b); }
        if !self.changed.is_empty() { put_count(self.changed.len() as u32, b); for who in &self.changed { put(who, b); } }
        if let Some(name) = &self.name { put_count(name.len() as u32, b); b.extend_from_slice(name.as_bytes()); }
    }
    fn take(r: &mut Reader<'_>, names: &[Arc<str>], last: &mut u32) -> Option<Self> {
        let has = r.u8().ok().filter(|has| *has < 32)?;
        let mut who = |r: &mut Reader<'_>| {
            let name = names.get(r.count().ok()? as usize)?.clone();
            *last = last.wrapping_add(r.int().ok()? as u32);
            Some(Who { name, time: *last })
        };
        let mut note = Self { hidden: has & 8 != 0, locked: has & 16 != 0, ..Self::default() };
        if has & 1 != 0 { note.made = Some(who(r)?); }
        if has & 2 != 0 { for _ in 0..r.count().ok().filter(|n| *n as usize <= PEOPLE)? { note.changed.push(who(r)?); } }
        if has & 4 != 0 { note.name = Some(take_name(r)?); }
        Some(note)
    }
}
fn take_name(r: &mut Reader<'_>) -> Option<Arc<str>> { name(r.count().ok().filter(|n| *n as usize <= MAX_NAME).and_then(|n| r.take(n as usize).ok())?) }

/// Whose rows somebody looks at. It is that one's view alone, and no part of the drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Veil { pub by: By, pub names: Vec<Arc<str>> }
impl Veil {
    pub fn new(by: By, names: &[Vec<u8>]) -> Self { Self { by, names: names.iter().filter_map(|n| name(n)).collect() } }
    pub fn shows(&self, note: &Note) -> bool {
        let one = |who: &Who| self.names.contains(&who.name);
        let (made, changed) = (|| note.made.as_ref().is_some_and(one), || note.changed.iter().any(one));
        match self.by { By::Made => made(), By::Changed => changed(), By::Touched => made() || changed(), By::Untouched => !made() && !changed() }
    }
}

type Entry = (Id, Area, Arc<Thing>);
impl Thing {
    fn group() -> Self {
        let none = OnceLock::new;
        Self { form: Form::Group, width: 1, line: None, whole: false, inside: None, edge: None, from: Area::default(), to: Area::default(), shift: (0, 0), shape: (0, 0), marks: Vec::new(), words: None, note: Note::default(), made: none(), extent: OnceLock::new(), small: OnceLock::new(), digest: OnceLock::new() }
    }
    pub fn is_group(&self) -> bool { matches!(self.form, Form::Group) }
    pub fn note(&self) -> &Note { &self.note }
}
impl Scene {
    /// Whether whoever looks at this one sees a thing, if it lies where they look.
    pub(super) fn sees(&self, thing: &Thing) -> bool { !thing.note.off && self.veil.as_ref().is_none_or(|veil| veil.shows(&thing.note)) }
    /// All rows, the lowest first.
    pub(super) fn all(&self) -> impl DoubleEndedIterator<Item = &Entry> { self.chunks.iter().flat_map(|chunk| &chunk.things) }
    /// All rows but the groups.
    pub(super) fn things(&self) -> impl DoubleEndedIterator<Item = &Entry> { self.all().filter(|row| !row.2.is_group()) }
    fn groups(&self) -> impl DoubleEndedIterator<Item = &Entry> { self.all().filter(|row| row.2.is_group()) }
    /// Remove a group that has nothing in it, and then the one round it.
    pub(super) fn prune(&mut self, mut group: Option<Id>) {
        while let Some((id, (c, i))) = group.and_then(|id| Some((id, self.find(id)?))) {
            let below = if i > 0 { self.chunks[c].things.get(i - 1) } else { c.checked_sub(1).and_then(|c| self.chunks[c].things.last()) };
            if below.is_some_and(|row| row.2.note.group == Some(id)) { return; }
            group = self.remove((c, i)).1.note.group;
        }
    }
    /// Change what some rows say, and nothing else of them.
    fn noted(&mut self, (c, i): Spot, change: impl FnOnce(&mut Note)) {
        let thing = Arc::make_mut(&mut Arc::make_mut(&mut self.chunks[c]).things[i].2);
        thing.digest.take();
        change(&mut thing.note);
    }
    /// Give each row what the groups round it say.
    pub(super) fn refresh(&mut self) {
        // From the top, a group comes before what it has.
        let mut groups: BTreeMap<Id, (bool, bool)> = BTreeMap::new();
        let mut new = Vec::new();
        self.hides = false;
        for (c, chunk) in self.chunks.iter().enumerate().rev() {
            for (i, (id, _, thing)) in chunk.things.iter().enumerate().rev() {
                let note = &thing.note;
                let (off, fast) = note.group.and_then(|group| groups.get(&group)).copied().unwrap_or_default();
                let now = (off || note.hidden, fast || note.locked);
                self.hides |= now.0;
                if thing.is_group() { groups.insert(*id, now); }
                if now != (note.off, note.fast) { new.push(((c, i), now)); }
            }
        }
        for (spot, now) in new { self.noted(spot, |note| (note.off, note.fast) = now); }
    }
    /// The rows in new chunks, in place of those of some.
    fn replace(&mut self, chunks: std::ops::Range<usize>, rows: Vec<Entry>) {
        let mut new = Vec::new();
        let mut rows = rows.into_iter().peekable();
        while rows.peek().is_some() {
            let mut chunk = Chunk { area: Area::default(), things: rows.by_ref().take(CHUNK).collect() };
            chunk.measure();
            new.push(Arc::new(chunk));
        }
        self.chunks.splice(chunks, new);
    }
    /// Do to some rows what somebody did to them. `id` is the number of the operation, and that of a new group.
    pub(super) fn arrange(&mut self, id: Id, rows: &[Id], change: &Change) {
        // Each row that this changes gets the name here, for what only comes to lie elsewhere by it is not changed.
        let hand = self.hand.take();
        match change {
            Change::Lay(place) => { self.lay_rows(rows, *place, hand.as_ref().map(|who| (who, id))); }
            Change::Group(text) => self.gather(id, rows, name(text), hand),
            Change::Remove => self.take_away(rows),
            Change::Move(by) => self.carry(rows, *by, hand),
            Change::Hide(on) => self.say(rows, hand.as_ref(), |note| std::mem::replace(&mut note.hidden, *on) != *on),
            Change::Lock(on) => self.say(rows, hand.as_ref(), |note| std::mem::replace(&mut note.locked, *on) != *on),
            Change::Name(text) => { let new = name(text); self.say(&rows[..rows.len().min(1)], hand.as_ref(), |note| std::mem::replace(&mut note.name, new.clone()) != new); }
        }
    }
    /// Change what some rows say. Whoever does so has changed those that say something else then.
    fn say(&mut self, rows: &[Id], hand: Option<&Who>, change: impl Fn(&mut Note) -> bool) {
        for spot in self.spots(rows) {
            let mut note = self.chunks[spot.0].things[spot.1].2.note.clone();
            if !change(&mut note) { continue; }
            if let Some(who) = hand { note.touch(who); }
            self.noted(spot, |old| *old = note);
        }
        self.refresh();
    }
    /// Move some rows on the drawing, each group with all that is in it, but for what is locked. If any of that would go too
    /// far, nothing moves.
    fn carry(&mut self, rows: &[Id], by: Point, hand: Option<Who>) {
        let named: BTreeSet<Id> = rows.iter().copied().collect();
        let mut inside: BTreeSet<Id> = BTreeSet::new();
        let mut goes = Vec::new();
        for (c, chunk) in self.chunks.iter().enumerate().rev() {
            for (i, (id, _, thing)) in chunk.things.iter().enumerate().rev() {
                if !named.contains(id) && !thing.note.group.is_some_and(|group| inside.contains(&group)) { continue; }
                if thing.is_group() { inside.insert(*id); } else if !thing.note.fast { goes.push(((c, i), thing.moved(by))); }
            }
        }
        let near = |(x, y): Point| x.abs().max(y.abs()) <= wire::FAR;
        if by == (0, 0) || goes.iter().any(|(_, thing)| !fits(thing.to) || !near(thing.shift)) { return; }
        self.hand = hand;
        for (spot, thing) in goes { self.set(spot, thing); }
    }
    /// Where those of some rows are that are there.
    fn spots(&self, rows: &[Id]) -> Vec<Spot> {
        if let [one] = rows { return self.find(*one).into_iter().collect(); }
        let rows: BTreeSet<&Id> = rows.iter().collect();
        self.chunks.iter().enumerate().flat_map(|(c, chunk)| chunk.things.iter().enumerate().map(move |(i, row)| ((c, i), &row.0))).filter(|(_, id)| rows.contains(id)).map(|(spot, _)| spot).collect()
    }
    /// How many groups lie round what is in a group, that one with them.
    fn depth(&self, mut group: Option<Id>, groups: &BTreeMap<Id, Option<Id>>) -> usize {
        let mut depth = 0;
        while let Some(id) = group { depth += 1; group = groups.get(&id).copied().flatten(); }
        depth
    }
    /// Lay some rows at a place in the tree, in the order that they have, each group with all that is in it. `hand` is who
    /// changes them by that, with the number of the operation. Returns whether they lie there.
    fn lay_rows(&mut self, rows: &[Id], place: Place, hand: Option<(&Who, Id)>) -> bool {
        let rows: BTreeSet<Id> = rows.iter().copied().collect();
        let all: Vec<&Entry> = self.all().collect();
        let groups: BTreeMap<Id, Option<Id>> = self.groups().map(|row| (row.0, row.2.note.group)).collect();
        // Those that go, from the top: a group comes before what it has. How deep each group lies in what goes.
        let mut goes = vec![false; all.len()];
        let mut within: BTreeMap<Id, usize> = BTreeMap::new();
        let mut deepest = 0;
        for (i, (id, _, thing)) in all.iter().enumerate().rev() {
            let round = thing.note.group.and_then(|group| within.get(&group)).copied();
            if round.is_none() && !rows.contains(id) { continue; }
            goes[i] = true;
            if thing.is_group() { let depth = round.map_or(1, |depth| depth + 1); deepest = deepest.max(depth); within.insert(*id, depth); }
        }
        let (Place::Into(beside) | Place::Over(beside) | Place::Under(beside)) = place;
        let Some(at) = all.iter().rposition(|row| row.0 == beside).filter(|&at| !goes[at]) else { return false };
        let (to, group) = match place {
            Place::Into(id) if all[at].2.is_group() => (at, Some(id)),
            Place::Into(_) => return false,
            Place::Over(_) => (at + 1, all[at].2.note.group),
            Place::Under(id) => {
                let mut inside = BTreeSet::from([id]);
                let mut first = at;
                while let Some((id, _, thing)) = first.checked_sub(1).map(|i| all[i]).filter(|row| row.2.note.group.is_some_and(|group| inside.contains(&group))) {
                    if thing.is_group() { inside.insert(*id); }
                    first -= 1;
                }
                (first, all[at].2.note.group)
            }
        };
        let (Some(first), Some(last)) = (goes.iter().position(|goes| *goes), goes.iter().rposition(|goes| *goes)) else { return false };
        if self.depth(group, &groups) + deepest > DEPTH { return false; }
        let (from, end) = (first.min(to), (last + 1).max(to));
        let is_root = |i: usize| !all[i].2.note.group.is_some_and(|group| within.contains_key(&group));
        // They lie there already.
        if (first..end).chain(from..last + 1).all(|i| goes[i]) && (first..last + 1).filter(|&i| is_root(i)).all(|i| all[i].2.note.group == group) { return true; }
        // Only the chunks from the first row that lies elsewhere to the last one are other ones.
        let mut starts = Vec::with_capacity(self.chunks.len() + 1);
        starts.push(0);
        for chunk in &self.chunks { starts.push(starts[starts.len() - 1] + chunk.things.len()); }
        let chunks = starts.partition_point(|&start| start <= from) - 1..starts.partition_point(|&start| start < end);
        let (from, end) = (starts[chunks.start], starts[chunks.end]);
        let moved = (first..=last).filter(|&i| goes[i]).map(|i| {
            let mut row = all[i].clone();
            if is_root(i) {
                let thing = Arc::make_mut(&mut row.2);
                thing.digest.take();
                thing.note.group = group;
                // Who draws into a group lays it there with the same gesture, and does not change it by that.
                let is_new = |by: Id| all[i].0.peer == by.peer && self.gestures.get(&by.peer).is_some_and(|(_, first)| (*first..by.local).contains(&all[i].0.local));
                if let Some((who, _)) = hand.filter(|(_, by)| !is_new(*by)) { thing.note.touch(who); }
            }
            row
        });
        let stay = |part: std::ops::Range<usize>| part.filter(|&i| !goes[i]).map(|i| all[i].clone());
        let new: Vec<Entry> = stay(from..to).chain(moved).chain(stay(to..end)).collect();
        self.replace(chunks, new);
        self.refresh();
        true
    }
    /// Lay some rows into a new group where the topmost of them is, or make one with nothing in it on top of all.
    fn gather(&mut self, id: Id, rows: &[Id], name: Option<Arc<str>>, hand: Option<Who>) {
        if self.groups().count() >= GROUPS { return; }
        let mut thing = Thing::group();
        (thing.note.name, thing.note.made) = (name, hand);
        // The topmost of them that lies in no other one.
        let set: BTreeSet<Id> = rows.iter().copied().collect();
        let mut inside: BTreeSet<Id> = BTreeSet::new();
        let mut top = None;
        for (spot, (row, _, of)) in self.chunks.iter().enumerate().flat_map(|(c, chunk)| chunk.things.iter().enumerate().map(move |(i, row)| ((c, i), row))).rev_all() {
            let held = of.note.group.is_some_and(|group| inside.contains(&group));
            if !held && !set.contains(row) { continue; }
            if of.is_group() { inside.insert(*row); }
            if !held && top.is_none() { top = Some((spot, of.note.group)); }
        }
        let Some(((c, i), group)) = top else { self.push(id, thing); return };
        thing.note.group = group;
        self.weight += thing.weight();
        self.count += 1;
        Arc::make_mut(&mut self.chunks[c]).things.insert(i + 1, (id, thing.bounds(), Arc::new(thing)));
        if !self.lay_rows(rows, Place::Into(id), None) { if let Some(spot) = self.find(id) { self.remove(spot); } }
    }
    /// Remove rows that nobody locked. What is still in a group that goes lies where that was.
    pub(super) fn take_away(&mut self, rows: &[Id]) {
        let rows: BTreeSet<&Id> = rows.iter().collect();
        let gone: BTreeMap<Id, Option<Id>> = self.all().filter(|row| rows.contains(&row.0) && !row.2.note.fast).map(|row| (row.0, row.2.note.group)).collect();
        // What still comes of a stroke that somebody removed is nothing, also if it was erased before that. One that is
        // locked goes on.
        let locked: Vec<Id> = self.open.iter().map(|(peer, open)| Id { peer: *peer, local: open.0 }).filter(|id| rows.contains(id) && !gone.contains_key(id) && self.find(*id).is_some()).collect();
        for (&peer, open) in &mut self.open { let id = Id { peer, local: open.0 }; open.1 |= rows.contains(&id) && !locked.contains(&id); }
        if gone.is_empty() { return; }
        for c in (0..self.chunks.len()).rev() {
            let is_other = |row: &Entry| gone.contains_key(&row.0) || row.2.note.group.is_some_and(|group| gone.contains_key(&group));
            if !self.chunks[c].things.iter().any(is_other) { continue; }
            let chunk = Arc::make_mut(&mut self.chunks[c]);
            let (count, weight) = (&mut self.count, &mut self.weight);
            chunk.things.retain(|row| { let gone = gone.contains_key(&row.0); if gone { *count -= 1; *weight -= row.2.weight(); } !gone });
            for (_, _, thing) in &mut chunk.things {
                let mut group = thing.note.group;
                while let Some(round) = group.and_then(|group| gone.get(&group)) { group = *round; }
                if group != thing.note.group { Arc::make_mut(thing).note.group = group; }
            }
            chunk.measure();
            if chunk.things.is_empty() { self.chunks.remove(c); }
        }
        self.refresh();
    }
    /// For each group its place among all rows, and how many of those right under it are in it, also in others there.
    fn holds(&self) -> Vec<(usize, usize)> {
        let mut inside: BTreeMap<Id, usize> = BTreeMap::new();
        let mut all = Vec::new();
        for (i, (id, _, thing)) in self.all().enumerate() {
            let mut many = 1;
            if thing.is_group() { let has = inside.remove(id).unwrap_or(0); all.push((i, has)); many += has; }
            if let Some(group) = thing.note.group { *inside.entry(group).or_default() += many; }
        }
        all
    }
    /// What the tree is beside its rows, for the digest of the drawing.
    pub(super) fn put_tree(&self, b: &mut Vec<u8>) { for (at, has) in self.holds() { put_count(at as u32, b); put_count(has as u32, b); } }
    /// Take what `Drawing::tree_to_bytes` gave for the things that are here, which have no groups yet.
    pub(super) fn take_tree(&mut self, r: &mut Reader<'_>) -> Option<()> {
        let mut names = Vec::new();
        for _ in 0..r.count().ok()? { names.push(take_name(r)?); }
        let mut last = 0;
        let mut groups = Vec::new();
        for _ in 0..r.count().ok().filter(|n| *n as usize <= GROUPS)? { groups.push((r.count().ok()? as usize, r.count().ok()? as usize, Note::take(r, &names, &mut last)?)); }
        let mut things: Vec<Entry> = self.all().cloned().collect();
        if r.count().ok()? as usize != things.len() { return None; }
        for (_, _, thing) in &mut things { Arc::make_mut(thing).note = Note::take(r, &names, &mut last)?; }
        // Each group goes over so many rows, and takes those right under it that no other one has yet.
        let mut rows: Vec<Entry> = Vec::with_capacity(things.len() + groups.len());
        let mut things = things.into_iter();
        let mut has: BTreeMap<Id, (usize, usize)> = BTreeMap::new();
        for (at, many, note) in groups {
            if at < rows.len() || many > at { return None; }
            while rows.len() < at { rows.push(things.next()?); }
            self.last += 1;
            let id = Id { peer: BEFORE, local: self.last };
            let (mut next, mut depth) = (at, 1);
            while next > at - many {
                next -= 1;
                let row = &mut rows[next];
                Arc::make_mut(&mut row.2).note.group = Some(id);
                if let Some((many, deep)) = has.get(&row.0) { next = next.checked_sub(*many)?; depth = depth.max(deep + 1); }
            }
            // One cannot have a part of another one alone.
            if next != at - many || depth > DEPTH { return None; }
            has.insert(id, (many, depth));
            let thing = Thing { note, ..Thing::group() };
            self.weight += thing.weight();
            self.count += 1;
            rows.push((id, thing.bounds(), Arc::new(thing)));
        }
        rows.extend(things);
        self.replace(0..self.chunks.len(), rows);
        self.refresh();
        Some(())
    }
}
/// The rows from the topmost down, of an iterator that only goes up.
trait Reversed: Iterator + Sized { fn rev_all(self) -> std::iter::Rev<std::vec::IntoIter<Self::Item>> { self.collect::<Vec<_>>().into_iter().rev() } }
impl<I: Iterator> Reversed for I {}

impl Drawing {
    /// All rows of the tree, the topmost first: a group comes right before what is in it.
    pub fn rows(&self) -> impl Iterator<Item = (Id, &Arc<Thing>)> { self.scene.all().rev().map(|(id, _, thing)| (*id, thing)) }
    /// The same from the one at a place among them on.
    pub fn rows_from(&self, at: usize) -> impl Iterator<Item = (Id, &Arc<Thing>)> {
        let (mut chunks, mut skip) = (&self.scene.chunks[..], at);
        while let Some((last, rest)) = chunks.split_last().filter(|(last, _)| last.things.len() <= skip) { (skip, chunks) = (skip - last.things.len(), rest); }
        chunks.iter().rev().flat_map(|chunk| chunk.things.iter().rev()).skip(skip).map(|(id, _, thing)| (*id, thing))
    }
    /// Whether it has the very same rows and paper as another one, by where they are kept.
    pub fn is_like(&self, other: &Self) -> bool {
        let (a, b) = (&self.scene, &other.scene);
        a.chunks.len() == b.chunks.len() && a.chunks.iter().zip(&b.chunks).all(|(a, b)| Arc::ptr_eq(a, b)) && a.base == b.base
    }
    /// Whose rows alone whoever has this one looks at.
    pub fn veil(&self) -> Option<&Arc<Veil>> { self.scene.veil.as_ref() }
    /// Whether whoever looks at some people's rows alone gets that one, hidden or not.
    pub fn lists(&self, thing: &Thing) -> bool { self.scene.veil.as_ref().is_none_or(|veil| veil.shows(&thing.note)) }
    /// A small picture of some things on this one's paper, the topmost first: RGB, at most twice `side` wide and high.
    pub fn small(&self, things: &[Arc<Thing>], side: i32) -> Option<(Vec<u8>, (usize, usize))> {
        let all = things.iter().map(|thing| thing.bounds()).reduce(Area::with)?.wider(1);
        let afar = |far: u8| { let (x, y) = (all.x >> far, all.y >> far); Area::new(x, y, ((all.x + all.w - 1) >> far) + 1 - x, ((all.y + all.h - 1) >> far) + 1 - y) };
        let (far, area) = (0..31).map(|far| (far, afar(far))).find(|(_, a)| a.w.max(a.h) <= 2 * side)?;
        let (mut canvas, corner) = (Canvas::far_off(area.w as usize, area.h as usize, far), (area.x, area.y));
        canvas.paint_rows(corner, &all_rows(area), self.base(), (0, 0));
        for thing in things.iter().rev() {
            // Not by `layers`, which keeps the size that the window shows.
            let of = if far == 0 { thing.layers(&within(area)) } else { thing.far_off(Far { far, least: 1 }).layers(&within(area)) };
            for layer in of { layer.paint(&mut canvas, corner); }
        }
        Some((canvas.still(), canvas.dimensions()))
    }
    /// Whether a row can be taken and changed on the drawing.
    pub fn is_free(&self, id: Id) -> bool { self.thing(id).is_some_and(|thing| !thing.is_group() && !thing.note.fast && self.scene.sees(thing)) }

    /// Everybody who is named in it, in the order of their names.
    pub fn people(&self) -> Vec<Arc<str>> {
        let mut all: BTreeSet<&Arc<str>> = BTreeSet::new();
        // Mostly it is whoever it was before.
        let mut last: Option<&Arc<str>> = None;
        for who in self.scene.all().flat_map(|(_, _, thing)| thing.note.made.iter().chain(&thing.note.changed)) {
            if last.is_some_and(|last| Arc::ptr_eq(last, &who.name)) { continue; }
            last = Some(&who.name);
            all.insert(&who.name);
        }
        all.into_iter().cloned().collect()
    }
    /// The same for somebody who looks at some people's rows alone. It is all the same drawing (`state`).
    pub fn veiled(&self, veil: Option<Arc<Veil>>) -> Self {
        let mut same = self.clone();
        if same.scene.veil != veil { same.used = OnceLock::new(); }
        same.scene.veil = veil;
        same
    }
    /// The number that the next operation of this user alone gets (`act_alone`).
    pub fn next_alone(&self) -> Id { Id { peer: BEFORE, local: self.scene.last + 1 } }
    /// Whether it was told who that person is.
    pub fn knows(&self, peer: u8) -> bool { self.scene.signed.contains_key(&peer) }
    /// Say who does what comes next, alone.
    pub fn sign(&mut self, who: Option<Who>) { match who { Some(who) => { self.scene.signed.insert(BEFORE, who); } None => { self.scene.signed.remove(&BEFORE); } } }
    /// The tree alone: the names, the groups, and what each thing says. `None` if nobody is named, and there is no more to
    /// say than an older Gus Kit knows. Also whether that one would lose more than who and when.
    pub fn tree_to_bytes(&self) -> Option<(Vec<u8>, bool)> {
        let must = self.scene.all().any(|(_, _, thing)| thing.is_group() || thing.note.shapes());
        if !must && !self.scene.all().any(|(_, _, thing)| thing.note.says()) { return None; }
        let (mut names, mut last, mut rest) = (Vec::new(), 0, Vec::new());
        let holds = self.scene.holds();
        put_count(holds.len() as u32, &mut rest);
        for ((at, has), (_, _, group)) in holds.into_iter().zip(self.scene.groups()) {
            put_count(at as u32, &mut rest);
            put_count(has as u32, &mut rest);
            group.note.put(&mut names, &mut last, &mut rest);
        }
        put_count(self.count() as u32, &mut rest);
        for (_, _, thing) in self.scene.things() { thing.note.put(&mut names, &mut last, &mut rest); }
        let mut b = Vec::new();
        put_count(names.len() as u32, &mut b);
        for name in names { put_count(name.len() as u32, &mut b); b.extend_from_slice(name.as_bytes()); }
        b.append(&mut rest);
        Some((b, must))
    }
}
