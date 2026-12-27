//! What the panel of layers lists (`super`): the rows of the drawing's tree as lines, the topmost first, and the words that
//! each one has. Many strokes in a row by one person are one line, which opens. Nothing here knows of a window.
use super::super::{canvas::{brew, textures::{Paint, TEXTURES}}, node, scene::{tree::Who, Drawing, Thing}};
use libcollab::wire::{By, DrawOp, Id, Place, Row, MAX_ROWS};
use std::collections::BTreeSet;
use std::sync::Arc;

/// So many strokes in a row by one person are one line.
const RUN: usize = 3;
/// A line, by the number of its row and whether it is one for many strokes, which has the number of the lowest of them: that
/// one stays while more are drawn.
pub type Key = (Id, bool);
/// The line of the paper.
pub const PAPER: Key = (Id { peer: u8::MAX, local: u32::MAX }, false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Thing, Group, Run, Paper }
#[derive(Clone)]
pub struct Line {
    pub key: Key,
    pub kind: Kind,
    /// Its place among all rows of the drawing, from the top, and how many rows it stands for, or a group has in it.
    pub at: usize,
    pub many: usize,
    /// How many groups lie round it, and whether it is one of the strokes of an open line for many.
    pub level: usize,
    pub inner: bool,
    pub open: bool,
    /// Its row, or the topmost of its strokes; none for the paper.
    pub thing: Option<Arc<Thing>>,
    pub made: Option<Who>,
    pub last: Option<Who>,
}
impl Line {
    fn of(at: usize, id: Id, thing: &Arc<Thing>, level: usize) -> Self {
        let kind = if thing.is_group() { Kind::Group } else { Kind::Thing };
        Self { key: (id, false), kind, at, many: 1, level, inner: false, open: false, thing: Some(thing.clone()), made: thing.note().made.clone(), last: thing.note().changed.last().cloned() }
    }
    /// Whoever changed it last, if that is somebody else than who made it: one badge is enough for one person.
    pub fn other(&self) -> Option<&Who> { self.last.as_ref().filter(|last| self.made.as_ref().is_none_or(|made| made.name != last.name)) }
    pub fn hidden(&self) -> bool { self.thing.as_ref().is_some_and(|thing| thing.note().hidden) }
    pub fn locked(&self) -> bool { self.thing.as_ref().is_some_and(|thing| thing.note().locked) }
    /// Whether it opens.
    pub fn opens(&self) -> bool { matches!(self.kind, Kind::Group | Kind::Run) }
    /// Its name: the one that somebody gave it, or one made from what it is.
    pub fn title(&self) -> String {
        let Some(thing) = &self.thing else { return "Paper".into() };
        match (&thing.note().name, self.kind) {
            (Some(name), Kind::Thing | Kind::Group) => name.to_string(),
            (_, Kind::Run) => format!("{} strokes", self.many),
            (_, Kind::Group) => "Group".into(),
            _ => called(thing),
        }
    }
    /// All rows that it stands for, the topmost first.
    pub fn ids(&self, drawing: &Drawing) -> Vec<Id> {
        match self.kind {
            Kind::Paper => Vec::new(),
            Kind::Run => drawing.rows_from(self.at).filter(|(_, thing)| drawing.lists(thing)).take(self.many).map(|(id, _)| id).collect(),
            _ => vec![self.key.0],
        }
    }
    /// The topmost things that it stands for, for its small picture.
    pub fn things(&self, drawing: &Drawing, most: usize) -> Vec<Arc<Thing>> {
        match self.kind {
            Kind::Paper => Vec::new(),
            Kind::Thing => self.thing.iter().cloned().collect(),
            Kind::Run => drawing.rows_from(self.at).filter(|(_, thing)| drawing.lists(thing)).take(self.many.min(most)).map(|(_, thing)| thing.clone()).collect(),
            Kind::Group => {
                // Each group round a row, and whether what is in it shows. The line's own one says by its eye that it does not.
                let mut round = vec![(self.key.0, true)];
                drawing.rows_from(self.at + 1).map_while(|(id, thing)| {
                    while round.last().is_some_and(|(group, _)| thing.note().group != Some(*group)) { round.pop(); }
                    let shows = round.last()?.1 && !thing.note().hidden;
                    if thing.is_group() { round.push((id, shows)); }
                    Some((shows, thing))
                }).filter(|(shows, thing)| *shows && !thing.is_group() && drawing.lists(thing)).take(most).map(|(_, thing)| thing.clone()).collect()
            }
        }
    }
}
/// The newer of two.
fn later(a: Option<Who>, b: Option<Who>) -> Option<Who> { match (a, b) { (Some(a), Some(b)) => Some(if b.time > a.time { b } else { a }), (a, b) => a.or(b) } }

/// Those of a drawing's rows that whoever looks at some people's work alone gets (`Drawing::veiled`), in one pass. What is in
/// a group shows while that is among the `open` ones. A group shows also for the sake of what is in it.
pub fn lines(drawing: &Drawing, open: &BTreeSet<Key>) -> Vec<Line> {
    /// A group round the row, with its place among the lines if it has one, whether what it has shows, and how much that is.
    struct Round { id: Id, line: Option<usize>, shows: bool, many: usize }
    fn end(round: &mut Vec<Round>, all: &mut [Line]) {
        let Some(Round { line, many, .. }) = round.pop() else { return };
        if let Some(line) = line { all[line].many = many; }
        if let Some(outer) = round.last_mut() { outer.many += many; }
    }
    let (mut all, mut round): (Vec<Line>, Vec<Round>) = Default::default();
    for (at, (id, thing)) in drawing.rows().enumerate() {
        while round.last().is_some_and(|r| thing.note().group != Some(r.id)) { end(&mut round, &mut all); }
        let shows = round.last().is_none_or(|r| r.shows);
        if thing.is_group() {
            let is_open = open.contains(&(id, false));
            if shows { all.push(Line { open: is_open, ..Line::of(at, id, thing, round.len()) }); }
            round.push(Round { id, line: shows.then(|| all.len() - 1), shows: shows && is_open, many: 0 });
        } else if drawing.lists(thing) {
            if let Some(r) = round.last_mut() { r.many += 1; }
            if shows { all.push(Line::of(at, id, thing, round.len())); }
        }
    }
    while !round.is_empty() { end(&mut round, &mut all); }
    all.retain(|line| line.kind != Kind::Group || line.many > 0 || line.thing.as_ref().is_some_and(|thing| drawing.lists(thing)));
    let mut lines = Vec::with_capacity(all.len() + 1);
    let mut i = 0;
    while i < all.len() {
        let many = 1 + all[i..].windows(2).take_while(|two| go_together(&two[0], &two[1])).count();
        let run = &all[i..i + many];
        i += many;
        if many < RUN { lines.extend_from_slice(run); continue; }
        let key = (run[many - 1].key.0, true);
        let is_open = open.contains(&key);
        let (made, last) = run.iter().fold((None, None), |(made, last), line| (later(made, line.made.clone()), later(last, line.last.clone())));
        lines.push(Line { key, kind: Kind::Run, many, open: is_open, made, last, ..run[0].clone() });
        if is_open { lines.extend(run.iter().map(|line| Line { inner: true, ..line.clone() })); }
    }
    lines.push(Line { key: PAPER, kind: Kind::Paper, at: usize::MAX, many: 1, level: 0, inner: false, open: false, thing: None, made: None, last: None });
    lines
}
/// Whether two lines, one right under the other, are strokes that one line can stand for.
fn go_together(a: &Line, b: &Line) -> bool {
    let (Some(x), Some(y)) = (&a.thing, &b.thing) else { return false };
    let of = |line: &Line| line.made.as_ref().map(|who| who.name.clone());
    let plain = |thing: &Thing| thing.tool() == Some(1) && thing.note().name.is_none();
    plain(x) && plain(y) && x.note().group == y.note().group && of(a) == of(b) && (x.note().hidden, x.note().locked) == (y.note().hidden, y.note().locked)
}
/// The line that shows a row that has such a place among all: its own, or the one of the closed group or run that has it.
pub fn holder(lines: &[Line], at: usize) -> Option<usize> { lines.partition_point(|line| line.at <= at).checked_sub(1) }

/// What some strokes, shapes, and so on are called that nobody named: "Slime oval", "Red circle".
fn called(thing: &Thing) -> String {
    let what = match thing.tool() { Some(2) => "line", Some(3) => "rectangle", Some(4) => { let place = thing.place(); if place.w == place.h { "circle" } else { "oval" } } Some(9) => "polygon", Some(7) => "text", Some(_) => "stroke", None => return "Picture".into() };
    let paint = thing.paint();
    format!("{} {what}", if paint.is_plain() { color(paint.color).into() } else { texture(paint) })
}
/// A wall of bricks is a brick wall, and a texture that somebody made has the name that they gave it.
fn texture(paint: Paint) -> String {
    if paint.is_own() { return brew::recipe(paint).map_or_else(|| "Gray".into(), |recipe| recipe.name.clone()); }
    let name = TEXTURES.get(usize::from(paint.texture)).map_or("Plain", |texture| texture.name);
    name.strip_suffix('s').filter(|one| !one.ends_with('s')).unwrap_or(name).into()
}
/// The word that a child has for a color.
fn color(color: [u8; 3]) -> &'static str {
    let (hue, sat, val) = node::rgb_to_hsv(color);
    if val < 40 { return "Black"; }
    let Some(hue) = hue.filter(|_| sat >= 30) else { return if val > 235 { "White" } else { "Gray" } };
    match hue {
        _ if (15..50).contains(&hue) && val < 170 => "Brown",
        0..15 | 345.. => if sat < 130 && val > 180 { "Pink" } else { "Red" },
        15..45 => "Orange", 45..70 => "Yellow", 70..165 => "Green", 165..195 => "Turquoise", 195..255 => "Blue", 255..290 => "Purple",
        _ => "Pink",
    }
}
/// How long ago something was, both in seconds since 1970.
pub fn ago(now: u32, then: u32) -> String {
    let past = now.saturating_sub(then);
    let (one, many, of) = match past {
        0..60 => return "just now".into(),
        60..3600 => ("min", "min", 60), 3600..86400 => ("hour", "hours", 3600), 86400..604800 => ("day", "days", 86400),
        604800..31536000 => ("week", "weeks", 604800), _ => ("year", "years", 31536000),
    };
    let n = past / of;
    format!("{n} {} ago", if n == 1 { one } else { many })
}
/// Some names in a sentence.
fn all_of(names: &[Arc<str>], word: &str) -> String {
    match names { [] => String::new(), [one] => one.to_string(), [one, two] => format!("{one} {word} {two}"), [more @ .., last] => format!("{}, {word} {last}", more.join(", ")) }
}
/// What shows while somebody looks at some people's work alone.
pub fn only(by: By, names: &[Arc<str>]) -> String {
    let one_of = || all_of(names, "or");
    match (by, names) {
        (By::Made, _) => format!("Only what {} made", one_of()),
        (By::Changed, _) => format!("Only what {} changed", one_of()),
        (By::Touched, _) => format!("Only what {} touched", one_of()),
        (By::Untouched, [_]) => format!("Only what {} did not touch", one_of()),
        (By::Untouched, [one, two]) => format!("Only what neither {one} nor {two} touched"),
        (By::Untouched, _) => format!("Only what none of {} touched", all_of(names, "and")),
    }
}
/// What does something to some rows, the topmost first: one operation, or several for more rows than one has room for, which
/// leave the rows in their order.
pub fn ops(rows: &[Id], row: Row) -> Vec<DrawOp> {
    let op = |rows: &[Id], row: Row| DrawOp::Rows { gesture: 0, rows: rows.into(), row };
    if rows.len() <= MAX_ROWS { return vec![op(rows, row)]; }
    let parts = rows.chunks(MAX_ROWS);
    match row {
        // The first of them come to lie next to the place, and the others beyond them.
        Row::Lay(Place::Over(_)) | Row::Hide(_) | Row::Lock(_) | Row::Remove | Row::Name(_) | Row::Move(_) => parts.map(|part| op(part, row.clone())).collect(),
        Row::Lay(_) => parts.rev().map(|part| op(part, row.clone())).collect(),
        Row::Group(_) => {
            let under = Row::Lay(Place::Under(rows[MAX_ROWS - 1]));
            std::iter::once(op(&rows[..MAX_ROWS], row)).chain(rows[MAX_ROWS..].chunks(MAX_ROWS).rev().map(|part| op(part, under.clone()))).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::super::{canvas::shape::Style, collab}, *};

    fn stroke(paint: Paint) -> DrawOp { collab::stroke(1, 5, Style::Outline, paint, &[(0, 0), (30, 10)]).remove(0) }
    fn shape(tool: usize, paint: Paint, to: (i32, i32)) -> DrawOp { collab::stroke(tool, 5, Style::Filled, paint, &[(0, 0), to]).remove(0) }
    #[test]
    fn a_groups_picture_leaves_out_what_a_hidden_one_in_it_has() {
        let mut drawing = Drawing::default();
        for x in [30, 40, 50] { drawing.act_alone(&shape(3, Paint { texture: 0, color: [220, 20, 20] }, (x, 20))); }
        let own = |local| Id { peer: libcollab::wire::BEFORE, local };
        let mut to = |rows: &[Id], row: Row| for op in ops(rows, row) { drawing.act_alone(&op); };
        to(&[own(3), own(2)], Row::Group([][..].into()));
        to(&[own(4), own(1)], Row::Group([][..].into()));
        to(&[own(4)], Row::Hide(true));
        let made = |drawing: &Drawing, i: usize| lines(drawing, &[(own(5), false)].into())[i].things(drawing, 9).len();
        assert_eq!([made(&drawing, 0), made(&drawing, 1)], [1, 2]);
        // Its own eye says that it does not show.
        for op in ops(&[own(5)], Row::Hide(true)) { drawing.act_alone(&op); }
        assert_eq!([made(&drawing, 0), made(&drawing, 1)], [1, 2]);
    }
    fn who(name: &str, time: u32) -> Option<Who> { Some(Who { name: name.into(), time }) }
    fn told(drawing: &Drawing, open: &BTreeSet<Key>) -> Vec<(String, usize)> { lines(drawing, open).iter().map(|line| (line.title(), line.level + usize::from(line.inner))).collect() }

    #[test]
    fn many_strokes_by_one_are_one_line_and_groups_open() {
        let red = Paint::plain([230, 20, 20]);
        let mut drawing = Drawing::default();
        drawing.sign(who("Sam", 100));
        for _ in 0..4 { drawing.act_alone(&stroke(red)); }
        drawing.act_alone(&shape(4, Paint { texture: 10, color: [0, 200, 0] }, (40, 20)));
        drawing.sign(who("Kim", 200));
        for _ in 0..3 { drawing.act_alone(&stroke(red)); }
        let ids: Vec<Id> = drawing.rows().map(|(id, _)| id).collect();
        // The oval and one of Kim's go into a group.
        drawing.act_alone(&ops(&[ids[2], ids[3]], Row::Group(b"Fish".to_vec().into()))[0]);
        let group = drawing.rows().find(|(_, thing)| thing.is_group()).unwrap().0;
        let mut open = BTreeSet::new();
        let line = |name: &str, level| (name.to_string(), level);
        assert_eq!(told(&drawing, &open), [line("Red stroke", 0), line("Red stroke", 0), line("Fish", 0), line("4 strokes", 0), line("Paper", 0)]);
        open.extend([(group, false), (ids[7], true)]);
        assert_eq!(told(&drawing, &open), [line("Red stroke", 0), line("Red stroke", 0), line("Fish", 0), line("Red stroke", 1), line("Slime circle", 1), line("4 strokes", 0), line("Red stroke", 1), line("Red stroke", 1), line("Red stroke", 1), line("Red stroke", 1), line("Paper", 0)]);
        let all = lines(&drawing, &open);
        assert_eq!((all[5].ids(&drawing), all[2].many, all[2].things(&drawing, 9).len()), (ids[3 + 1..].to_vec(), 2, 2));
        // A row in a closed line is where that is.
        let closed = lines(&drawing, &BTreeSet::new());
        assert_eq!((holder(&closed, 4), holder(&closed, 7), holder(&all, 4)), (Some(2), Some(3), Some(4)));
        // Kim did not make the oval, and it is in Kim's group: the group stays for what is in it.
        let sams = Arc::new(super::super::super::scene::tree::Veil { by: By::Made, names: vec!["Sam".into()] });
        assert_eq!(told(&drawing.veiled(Some(sams)), &open)[..2], [line("Fish", 0), line("Slime circle", 1)]);
    }
    /// More rows than one operation has room for end as they would by one.
    #[test]
    fn very_many_rows_keep_their_order() {
        let mut drawing = Drawing::default();
        // Only the paper holds more than so many, so the rows are named and what is there of them moves.
        for _ in 0..6 { drawing.act_alone(&stroke(Paint::plain([0; 3]))); }
        let ids: Vec<Id> = drawing.rows().map(|(id, _)| id).collect();
        let gone = (0..MAX_ROWS as u32 - 2).map(|i| Id { peer: 77, local: i });
        let some: Vec<Id> = [ids[1], ids[2]].into_iter().chain(gone).chain([ids[3], ids[4]]).collect();
        for (row, order) in [(Row::Lay(Place::Over(ids[0])), [1, 2, 3, 4, 0, 5]), (Row::Lay(Place::Under(ids[5])), [0, 5, 1, 2, 3, 4])] {
            let mut moved = drawing.clone();
            let ops = ops(&some, row);
            assert_eq!(ops.len(), 2);
            for op in &ops { moved.act_alone(op); }
            assert_eq!(moved.rows().map(|(id, _)| id).collect::<Vec<_>>(), order.map(|i| ids[i]));
        }
    }
    #[test]
    fn words() {
        assert_eq!([(100, 100), (100, 90), (4000, 100), (200000, 1), (90, 100)].map(|(now, then)| ago(now, then)), ["just now", "just now", "1 hour ago", "2 days ago", "just now"]);
        let names: Vec<Arc<str>> = ["Sam", "Kim", "Pat"].map(Arc::from).to_vec();
        assert_eq!([only(By::Made, &names[..1]), only(By::Touched, &names), only(By::Untouched, &names[..2]), only(By::Untouched, &names)], ["Only what Sam made", "Only what Sam, Kim, or Pat touched", "Only what neither Sam nor Kim touched", "Only what none of Sam, Kim, and Pat touched"]);
        assert_eq!([[255, 0, 0], [255, 255, 0], [139, 69, 19], [0, 0, 255], [128, 128, 128], [255, 150, 180]].map(color), ["Red", "Yellow", "Brown", "Blue", "Gray", "Pink"]);
    }
}
