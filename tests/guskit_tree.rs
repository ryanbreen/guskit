//! The tree of layers: what several people do to it at once, who made and changed what, what is hidden, locked, or not
//! looked at, and all of it in a file.
#![allow(dead_code)]
extern crate alloc;
#[path = "../app/src/guskit/canvas.rs"] mod canvas;
#[path = "../app/src/guskit/files.rs"] mod files;
#[path = "../app/src/guskit/scene.rs"] mod scene;
#[path = "fixtures/guskit_ops.rs"] mod ops;
use canvas::{textures::Paint, Canvas};
use files::Look;
use libcollab::wire::{Area, By, Change, DrawOp, Id, Place, Point, Row, BEFORE};
use ops::{erase, fill, pick, shape, some_op, stroke, Dice};
use scene::{tree::{Veil, Who}, Drawing};
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};

const RED: Paint = Paint { texture: 0, color: [200, 0, 0] };
const BLUE: Paint = Paint { texture: 0, color: [0, 0, 200] };
const WHITE: [u8; 3] = [255; 3];
fn rows(rows: &[Id], row: Row) -> DrawOp { DrawOp::Rows { gesture: 1, rows: rows.into(), row } }
fn sign(name: &str, time: u32) -> DrawOp { DrawOp::Sign { name: name.into(), time } }
fn own(local: u32) -> Id { Id { peer: BEFORE, local } }
fn color(drawing: &Drawing, at: Point) -> [u8; 3] { drawing.part(Area::new(at.0, at.1, 1, 1)).color(0, 0) }
fn block(at: Point, paint: Paint) -> DrawOp { shape(3, 1, None, Some(paint), &[at, (at.0 + 19, at.1 + 19)]) }
/// The rows from the topmost down, each with the group that it is in.
fn tree(drawing: &Drawing) -> Vec<(Id, Option<Id>)> { drawing.rows().map(|(id, thing)| (id, thing.note().group)).collect() }
fn ids(drawing: &Drawing) -> Vec<Id> { drawing.rows().map(|row| row.0).collect() }
fn names(drawing: &Drawing, id: Id) -> (Option<String>, Vec<String>) {
    let note = drawing.thing(id).unwrap().note();
    (note.made.as_ref().map(|who| who.name.to_string()), note.changed.iter().map(|who| who.name.to_string()).collect())
}
/// Each group is there, has what is in it right under it, and lies in no more than 16.
fn assert_whole(drawing: &Drawing) {
    let mut round: Vec<Id> = Vec::new();
    for (id, thing) in drawing.rows() {
        let group = thing.note().group;
        while round.last().copied() != group { assert!(round.pop().is_some(), "{id:?} does not lie under its group {group:?}"); }
        if thing.is_group() { round.push(id); }
        assert!(round.len() <= 16);
    }
}

/// Four people draw, drag rows into groups and out of them, hide, lock, name, group, and remove, each by a tree that is a
/// little behind the host's. Whoever plays the host's order has the same tree, also from the bytes that somebody who joins
/// gets; a row goes only when somebody removed it by its number; and those that nobody moved keep their order.
#[test]
fn everybody_ends_with_one_tree_and_loses_nothing() {
    let size = (160, 120);
    let (mut most, mut laid) = (0, 0);
    for seed in 0..60 {
        let mut dice = Dice(seed * 77 + 3, true, (0, 0));
        let mut host = Drawing::default();
        for _ in 0..12 { let op = some_op(&mut dice, size, &host); host.act_alone(&op); }
        host.settle();
        let mut guest = Drawing::from_bytes(&host.to_bytes()).unwrap();
        let mut behind = vec![host.clone(); 4];
        let mut next = [0; 4];
        for step in 0..90 {
            let peer = dice.next(4) as usize;
            if dice.next(3) == 0 { behind[peer] = host.clone(); }
            let there = ids(&behind[peer]);
            let one = |dice: &mut Dice| there.get(dice.next(there.len().max(1) as u32) as usize).copied().unwrap_or(own(1));
            let some: Vec<Id> = (0..1 + dice.next(4)).map(|_| one(&mut dice)).collect();
            let op = match dice.next(14) {
                0..=2 => some_op(&mut dice, size, &behind[peer]),
                3..=5 => { let groups: Vec<Id> = behind[peer].rows().filter(|row| row.1.is_group()).map(|row| row.0).collect(); rows(&some, Row::Lay(Place::Into(groups.get(dice.next(groups.len().max(1) as u32) as usize).copied().unwrap_or(own(1))))) }
                6 | 7 => rows(&some, Row::Lay(Place::Over(one(&mut dice)))),
                8 => rows(&some, Row::Lay(Place::Under(one(&mut dice)))),
                9 | 10 => rows(&some, Row::Group([][..].into())),
                11 => rows(&some, if dice.next(2) == 0 { Row::Hide(dice.next(2) == 0) } else { Row::Lock(dice.next(3) == 0) }),
                12 => rows(&some, if dice.next(2) == 0 { Row::Remove } else { Row::Move((dice.next(40) as i32 - 20, 7)) }),
                _ => rows(&some, Row::Name(b"sky"[..].into())),
            };
            next[peer] += 1;
            let id = Id { peer: peer as u8, local: next[peer] };
            let (before, was) = (ids(&host), host.clone());
            host.act(id, &op);
            guest.act(id, &op);
            assert!(host.state() == guest.state() && tree(&host) == tree(&guest), "seed {seed}, step {step}: {op:?}");
            assert_whole(&host);
            let after: BTreeSet<Id> = ids(&host).into_iter().collect();
            if let DrawOp::Rows { rows, row, .. } = &op {
                for gone in before.iter().filter(|id| !after.contains(id)) { assert!(*row == Row::Remove && rows.contains(gone), "seed {seed}, step {step}: {gone:?} is lost"); }
                // What goes with a group, of what was named.
                let mut moved: BTreeSet<Id> = rows.iter().copied().collect();
                for (id, group) in tree(&was) { if group.is_some_and(|group| moved.contains(&group)) { moved.insert(id); } }
                let still = |of: Vec<Id>| of.into_iter().filter(|id| !moved.contains(id) && *id != Id { peer: peer as u8, local: next[peer] }).collect::<Vec<_>>();
                assert_eq!(still(before), still(ids(&host)), "seed {seed}, step {step}: {op:?}");
                laid += usize::from(matches!(row, Row::Lay(_)) && tree(&was) != tree(&host));
            }
        }
        most = most.max(host.rows().filter(|row| row.1.note().group.is_some_and(|group| host.thing(group).unwrap().note().group.is_some())).count());
        let opened = Drawing::from_bytes(&host.to_bytes()).unwrap();
        assert!(opened.state() == host.state() && opened.part(Area::new(-20, -20, 200, 160)).same(&host.part(Area::new(-20, -20, 200, 160))));
    }
    assert!(most > 5 && laid > 300, "{most} rows in groups of groups, {laid} moves");
}

/// The two that the owner asked for by name: both drag the same row, and one moves a group while the other draws into it
/// and then removes it.
#[test]
fn of_two_who_take_the_same_row_the_last_has_it() {
    let mut drawing = Drawing::default();
    for i in 0..4 { drawing.act_alone(&block((i * 30, 0), RED)); }
    let (a, b) = (Id { peer: 0, local: 1 }, Id { peer: 1, local: 1 });
    drawing.act(a, &rows(&[own(1), own(2)], Row::Group(b"castle"[..].into())));
    assert_eq!(tree(&drawing), [(own(4), None), (own(3), None), (a, None), (own(2), Some(a)), (own(1), Some(a))]);
    // Into the group, and then over the topmost.
    drawing.act(b, &rows(&[own(3)], Row::Lay(Place::Into(a))));
    drawing.act(Id { local: 2, ..a }, &rows(&[own(3)], Row::Lay(Place::Over(own(4)))));
    assert_eq!(ids(&drawing), [own(3), own(4), a, own(2), own(1)]);
    // The group goes over all of them, and what somebody draws into it meanwhile is on top in it.
    let new = Id { peer: 1, local: 2 };
    drawing.act(Id { local: 3, ..a }, &rows(&[a], Row::Lay(Place::Over(own(3)))));
    drawing.act(new, &block((200, 0), BLUE));
    drawing.act(Id { local: 3, ..new }, &rows(&[new], Row::Lay(Place::Into(a))));
    assert_eq!(tree(&drawing), [(a, None), (new, Some(a)), (own(2), Some(a)), (own(1), Some(a)), (own(3), None), (own(4), None)]);
    // Who removes it did not see the new one, which stays; and a row for the group stays where it is.
    drawing.act(Id { local: 4, ..a }, &rows(&[a, own(2), own(1)], Row::Remove));
    drawing.act(Id { local: 4, ..new }, &rows(&[own(4)], Row::Lay(Place::Into(a))));
    assert_eq!(tree(&drawing), [(new, None), (own(3), None), (own(4), None)]);
    // No group lies in itself.
    let (outer, inner) = (Id { peer: 0, local: 5 }, Id { peer: 0, local: 6 });
    drawing.act(outer, &rows(&[own(3), own(4)], Row::Group([][..].into())));
    drawing.act(inner, &rows(&[own(4)], Row::Group([][..].into())));
    let was = tree(&drawing);
    drawing.act(Id { peer: 1, local: 5 }, &rows(&[outer], Row::Lay(Place::Into(inner))));
    assert_eq!(tree(&drawing), was);
}

/// Each row has the name of who made it and of who changed it, for what they did and for nothing else.
#[test]
fn a_row_says_who_made_and_changed_it() {
    let (eve, bob) = (Id { peer: 1, local: 1 }, Id { peer: 2, local: 1 });
    let mut drawing = Drawing::default();
    drawing.act_alone(&block((0, 0), RED));
    drawing.act(Id { local: 0, ..eve }, &sign("Eve", 100));
    drawing.act(Id { local: 0, ..bob }, &sign("Bob\u{7}", 160));
    drawing.act(eve, &block((40, 0), RED));
    drawing.act(bob, &stroke(5, BLUE, &[(80, 0), (80, 19)]));
    // It goes on, which changes nothing.
    drawing.act(Id { local: 2, ..bob }, &DrawOp::Stroke { gesture: 1, part: 1, tool: 1, look: ops::look(5, Some(BLUE), None), points: [(80, 60)].into() });
    assert_eq!(names(&drawing, own(1)), (None, vec![]));
    assert_eq!(names(&drawing, eve), (Some("Eve".into()), vec![]));
    assert_eq!(names(&drawing, bob), (Some("Bob\u{fffd}".into()), vec![]));
    // A pour and the eraser change what they meet.
    drawing.act(Id { local: 3, ..bob }, &fill((50, 10), BLUE));
    drawing.act(Id { local: 2, ..eve }, &erase(3, &[(10, -5), (10, 25), (50, 25), (50, -5)]));
    assert_eq!(names(&drawing, own(1)).1, ["Eve"]);
    assert_eq!(names(&drawing, eve).1, ["Bob\u{fffd}", "Eve"]);
    // A move in the tree is a change of that row alone, and a group is made without a change of what is in it.
    drawing.act(Id { local: 4, ..bob }, &rows(&[own(1)], Row::Lay(Place::Over(bob))));
    drawing.act(Id { local: 5, ..bob }, &rows(&[eve, bob], Row::Group(b"  two\n"[..].into())));
    let group = Id { local: 5, ..bob };
    assert_eq!((names(&drawing, own(1)).1.last().unwrap().as_str(), names(&drawing, bob).1.len(), names(&drawing, group).0.unwrap().as_str()), ("Bob\u{fffd}", 0, "Bob\u{fffd}"));
    assert_eq!(drawing.thing(group).unwrap().note().name.as_deref(), Some("  two\u{fffd}".trim()));
    // The time is that of the last word of the host.
    drawing.act(Id { local: 0, ..eve }, &sign("Eve", 400));
    drawing.act(Id { local: 3, ..eve }, &DrawOp::Change { thing: bob, change: Change::Place { to: Area::new(90, 0, 1, 61), shift: (10, 0) } });
    assert_eq!(drawing.thing(bob).unwrap().note().changed, [Who { name: "Eve".into(), time: 400 }]);
    assert_eq!(drawing.people().iter().map(|name| &**name).collect::<Vec<_>>(), ["Bob\u{fffd}", "Eve"]);
}

/// What is hidden shows nowhere, no tool meets it, and it is there again; what is locked shows, and no tool changes it; and
/// both go for all that is in a group.
#[test]
fn nothing_changes_what_is_hidden_or_locked() {
    let make = |row: Row| {
        let mut drawing = Drawing::default();
        drawing.act_alone(&block((0, 0), RED));
        drawing.act_alone(&block((40, 0), RED));
        drawing.act_alone(&rows(&[own(1), own(2)], Row::Group([][..].into())));
        drawing.act_alone(&rows(&[own(3)], row));
        drawing
    };
    let tools = [fill((5, 5), BLUE), erase(9, &[(-5, 5), (70, 5)]), DrawOp::Change { thing: own(2), change: Change::Remove }, DrawOp::Change { thing: own(1), change: Change::Look(ops::look(1, None, Some(BLUE))) }];
    let mut hidden = make(Row::Hide(true));
    assert_eq!((hidden.used(), color(&hidden, (5, 5)), pick(&hidden, (5, 5), 4), hidden.is_bare()), (None, WHITE, None, false));
    for op in &tools[..2] { hidden.act_alone(op); }
    assert_eq!(color(&hidden, (5, 15)), BLUE.color, "the paper is filled where nothing shows");
    hidden.act_alone(&rows(&[own(3)], Row::Hide(false)));
    assert_eq!([(5, 5), (45, 5)].map(|at| color(&hidden, at)), [RED.color; 2]);

    let mut locked = make(Row::Lock(true));
    let before = locked.part(Area::new(-5, -5, 80, 40));
    assert_eq!(pick(&locked, (5, 5), 4), None);
    for op in &tools { locked.act_alone(op); }
    assert!(locked.part(Area::new(-5, -5, 80, 40)).same(&before));
    locked.act_alone(&rows(&[own(1), own(3)], Row::Remove));
    assert_eq!(locked.count(), 2);
    // What goes out of the group is free, and a color goes under the lines of what is locked.
    locked.act_alone(&rows(&[own(2)], Row::Lay(Place::Over(own(3)))));
    for op in &tools[2..] { locked.act_alone(op); }
    assert_eq!(ids(&locked), [own(3), own(1)]);
    let mut lines = Drawing::default();
    lines.act_alone(&shape(4, 3, Some(RED), None, &[(50, 50), (80, 50)]));
    lines.act_alone(&rows(&[own(1)], Row::Lock(true)));
    lines.act_alone(&fill((50, 50), BLUE));
    assert_eq!((color(&lines, (50, 50)), color(&lines, (50, 5)), lines.thing(own(1)).unwrap().is_full()), (BLUE.color, WHITE, false));
}

/// Somebody who looks at one person's things alone sees no others, and no tool of theirs meets those, on every side alike.
/// The drawing itself is the same.
#[test]
fn a_filter_is_ones_own_and_holds_the_tools_back() {
    let (eve, bob) = (Id { peer: 1, local: 1 }, Id { peer: 2, local: 1 });
    let mut drawing = Drawing::default();
    drawing.act(Id { local: 0, ..eve }, &sign("Eve", 1));
    drawing.act(Id { local: 0, ..bob }, &sign("Bob", 1));
    drawing.act(eve, &block((0, 0), RED));
    drawing.act(bob, &block((0, 0), BLUE));
    drawing.act(Id { local: 2, ..eve }, &block((40, 0), RED));
    drawing.act(Id { local: 2, ..bob }, &rows(&[Id { local: 2, ..eve }], Row::Name(b"roof"[..].into())));
    let look = |by: By, name: &str| drawing.veiled(Some(Arc::new(Veil { by, names: vec![name.into()] })));
    let seen = |by, name: &str| { let look = look(by, name); assert!(look.state() == drawing.state()); [(5, 5), (45, 5)].map(|at| color(&look, at)) };
    assert_eq!(seen(By::Made, "Eve"), [RED.color, RED.color]);
    assert_eq!(seen(By::Made, "Bob"), [BLUE.color, WHITE]);
    assert_eq!(seen(By::Changed, "Bob"), [WHITE, RED.color]);
    assert_eq!(seen(By::Touched, "Bob"), [BLUE.color, RED.color]);
    assert_eq!(seen(By::Untouched, "Bob"), [RED.color, WHITE]);
    assert_eq!(pick(&look(By::Made, "Eve"), (5, 5), 4), Some(eve));
    // Eve looks at her own, and fills and erases: that goes under what Bob made.
    let veil = |gesture| DrawOp::Veil { gesture, by: By::Made, names: vec![b"Eve".to_vec()] };
    let of = |op: DrawOp, gesture| op.of(gesture);
    drawing.act(Id { local: 3, ..eve }, &veil(7));
    drawing.act(Id { local: 4, ..eve }, &of(fill((5, 5), Paint::plain([0, 200, 0])), 7));
    assert_eq!((color(&drawing, (5, 5)), color(&drawing.veiled(Some(Arc::new(Veil { by: By::Made, names: vec!["Eve".into()] }))), (5, 5))), (BLUE.color, [0, 200, 0]));
    drawing.act(Id { local: 5, ..eve }, &veil(8));
    drawing.act(Id { local: 6, ..eve }, &of(erase(9, &[(-5, 5), (30, 5)]), 8));
    assert_eq!(color(&drawing, (5, 5)), BLUE.color);
    // It goes for that gesture alone.
    drawing.act(Id { local: 7, ..eve }, &of(erase(9, &[(-5, 5), (30, 5)]), 9));
    assert_eq!(color(&drawing, (5, 5)), WHITE);
}

/// At the most things of a drawing the lowest that shows becomes paper. What is hidden, the groups that have anything, and
/// every name stay.
#[test]
fn what_becomes_paper_takes_no_name_and_nothing_hidden_along() {
    let mut drawing = Drawing::default();
    let mut dice = Dice(5, true, (0, 0));
    drawing.sign(Some(Who { name: "Eve".into(), time: 9 }));
    let dot = |dice: &mut Dice| { let at = dice.point((300, 200)); stroke(2, dice.paint(), &[at, (at.0 + 9, at.1 + 5)]) };
    for _ in 0..30 { let op = dot(&mut dice); drawing.act_alone(&op); }
    // A hidden one alone at the bottom, one group with a hidden one in it, and one that all becomes paper.
    drawing.act_alone(&rows(&[own(1), own(5)], Row::Hide(true)));
    drawing.act_alone(&rows(&[own(4), own(5)], Row::Group([][..].into())));
    drawing.act_alone(&rows(&[own(7), own(8)], Row::Group([][..].into())));
    for _ in 0..20_000 { let op = dot(&mut dice); drawing.act_alone(&op); }
    let area = Area::new(-20, -20, 360, 240);
    let shown = drawing.part(area);
    let kept: BTreeMap<Id, bool> = drawing.rows().map(|(id, thing)| (id, thing.is_group())).collect();
    assert_eq!([1, 4, 5, 7, 32, 33].map(|n| kept.contains_key(&own(n))), [true, false, true, false, true, false]);
    assert!(kept.len() == 20_000 && names(&drawing, own(1)).0.is_some() && drawing.rows().all(|row| row.1.note().made.is_some()));
    assert_whole(&drawing);
    assert!(Drawing::from_bytes(&drawing.to_bytes()).unwrap().part(area).same(&shown));
}

/// What lies over something hidden does not become paper, for it would lie under that once it shows again. What lies
/// elsewhere does. With twice as much as a drawing keeps nothing more has room, and all of it opens again.
#[test]
fn what_is_hidden_comes_back_under_all_that_lay_over_it() {
    let mut drawing = Drawing::default();
    let dot = |x: i32| stroke(2, BLUE, &[(x, 0), (x + 5, 5)]);
    drawing.act_alone(&block((0, 0), RED));
    drawing.act_alone(&block((10, 0), BLUE));
    // This one lies over the blue one alone.
    drawing.act_alone(&block((29, 0), Paint::plain([0, 200, 0])));
    drawing.act_alone(&block((300, 0), BLUE));
    drawing.act_alone(&rows(&[own(1)], Row::Hide(true)));
    for i in 0..20_000 { drawing.act_alone(&dot(1000 + i % 500)); }
    assert_eq!([1, 2, 3, 4].map(|n| drawing.thing(own(n)).is_some()), [true, true, true, false]);
    assert_eq!((drawing.rows().count(), color(&drawing, (305, 5))), (20_000, BLUE.color));
    let opened = Drawing::from_bytes(&drawing.to_bytes()).unwrap();
    assert!(opened.state() == drawing.state());
    drawing.act_alone(&rows(&[own(1)], Row::Hide(false)));
    let shown = |drawing: &Drawing| [(5, 5), (15, 5), (29, 5), (40, 5)].map(|at| color(drawing, at));
    assert_eq!(shown(&drawing), [RED.color, BLUE.color, [0, 200, 0], [0, 200, 0]]);
    // It all becomes paper in that order now.
    for i in 0..4 { drawing.act_alone(&dot(1000 + i)); }
    assert!((1..4).all(|n| drawing.thing(own(n)).is_none()));
    assert_eq!(shown(&drawing), [RED.color, BLUE.color, [0, 200, 0], [0, 200, 0]]);

    let mut covered = Drawing::default();
    covered.act_alone(&shape(3, 1, None, Some(RED), &[(0, -50), (2000, 50)]));
    covered.act_alone(&rows(&[own(1)], Row::Hide(true)));
    for i in 0..39_999 { covered.act_alone(&dot(i % 1900)); }
    let after = |op: &DrawOp| { let mut new = covered.clone(); new.act_alone(op); new };
    let has_room = |op: &DrawOp| !after(op).outgrows(&covered, scene::BEGINS);
    assert!(covered.count() == 40_000 && covered.hides());
    // Not for a stroke, nor for an eraser that would leave a mark on so many that they take too much memory.
    let more = dot(1950);
    assert!(!has_room(&more) && !has_room(&erase(1, &(0..2000).map(|x| (x, 2)).collect::<Vec<_>>())));
    // What had begun can go on, and opens too.
    assert!(!after(&more).outgrows(&covered, scene::ENDS) && Drawing::from_bytes(&after(&more).to_bytes()).unwrap().state() == after(&more).state());
    // Something else than more has room, and so has everything once nothing is hidden.
    assert!([rows(&[own(5)], Row::Remove), rows(&[own(5)], Row::Lock(true)), rows(&[own(1)], Row::Hide(false))].iter().all(has_room));
    covered.act_alone(&rows(&[own(1)], Row::Hide(false)));
    assert_eq!((covered.rows().count(), color(&covered, (1999, 40))), (20_000, RED.color));
    let before = covered.clone();
    covered.act_alone(&more);
    assert!(!covered.hides() && !covered.outgrows(&before, scene::BEGINS));
}
/// Somebody who joined later has the things in other chunks than whoever removed some meanwhile, and what becomes paper on
/// one side does on the other.
#[test]
fn what_becomes_paper_does_not_go_by_who_joined_when() {
    let mut host = Drawing::default();
    let bar = |y: i32| shape(3, 1, None, Some(RED), &[(0, y), (2000, y + 50)]);
    let dot = |x: i32, y: i32| stroke(2, BLUE, &[(x, y), (x + 5, y + 5)]);
    for i in 0..32 { host.act_alone(&dot(i * 10, -500)); }
    host.act_alone(&bar(0));
    host.act_alone(&bar(100));
    for i in 1..63 { host.act_alone(&dot(i * 10, 10)); }
    // Each 64 lie over one of the two, so that they begin where a chunk does, or in the middle of one.
    for i in 0..12_800 { host.act_alone(&dot(10 + i % 190 * 10, if i / 64 % 2 == 0 { 10 } else { 110 })); }
    // So many more hidden ones, apart from all others, that nobody can look at all of them.
    let first = host.count() as u32 + 1;
    for i in 0..2044 { host.act_alone(&dot(i % 200 * 20, 1000 + i / 200 * 20)); }
    for ids in (first..first + 2044).map(own).collect::<Vec<_>>().chunks(500) { host.act_alone(&rows(ids, Row::Hide(true))); }
    host.act_alone(&rows(&[own(33), own(34)], Row::Hide(true)));
    host.act_alone(&rows(&(1..=32).map(own).collect::<Vec<_>>(), Row::Remove));
    for i in host.count() as i32..20_000 { host.act_alone(&dot(i % 200 * 20, 5000)); }
    let mut guest = Drawing::from_bytes(&host.to_bytes()).unwrap();
    for x in 0..3 {
        for side in [&mut host, &mut guest] { side.act_alone(&dot(x * 20, 6000)); }
        assert!(host.count() == guest.count() && host.state() == guest.state(), "{x}: {} and {}", host.count(), guest.count());
    }
}
/// A group moves with all that is in it, in groups there too, but for what is locked, and nothing goes where no session
/// would take it.
#[test]
fn a_group_moves_with_all_that_is_in_it() {
    let mut drawing = Drawing::default();
    for x in 0..5 { drawing.act_alone(&block((x * 30, 0), if x == 4 { BLUE } else { RED })); }
    drawing.act_alone(&rows(&[own(2), own(3)], Row::Group([][..].into())));
    let inner = Id { peer: BEFORE, local: 6 };
    drawing.act_alone(&rows(&[own(1), inner], Row::Group([][..].into())));
    let outer = Id { peer: BEFORE, local: 7 };
    drawing.act_alone(&rows(&[own(3)], Row::Lock(true)));
    let order = tree(&drawing);
    let bob = Id { peer: 1, local: 2 };
    drawing.act(Id { local: 1, ..bob }, &sign("Bob", 9));
    drawing.act(bob, &rows(&[outer, own(1)], Row::Move((5, 40))));
    let at = |n: u32| { let area = drawing.thing(own(n)).unwrap().place(); (area.x, area.y) };
    assert_eq!([1, 2, 3, 4, 5].map(at), [(5, 40), (35, 40), (60, 0), (90, 0), (120, 0)]);
    assert_eq!([1, 2, 3].map(|n| names(&drawing, own(n)).1), [vec!["Bob".to_string()], vec!["Bob".into()], vec![]]);
    assert!(tree(&drawing) == order && color(&drawing, (40, 45)) == RED.color && color(&drawing, (40, 5)) == WHITE);
    let state = drawing.state();
    let far = libcollab::wire::FAR;
    for by in [(0, 0), (far, 0), (0, -far)] { drawing.act(Id { local: 3, ..bob }, &rows(&[outer], Row::Move(by))); assert!(by == (0, -far) || drawing.state() == state, "{by:?}"); }
}

/// A fill ends at what is locked, also where that has the pressed color, and goes on under it.
#[test]
fn a_fill_goes_round_what_is_locked() {
    let area = Area::new(-10, -10, 90, 50);
    for locked in [false, true] {
        let mut drawing = Drawing::default();
        for x in [0, 20, 40] { drawing.act_alone(&block((x, 0), RED)); }
        drawing.act_alone(&rows(&[own(2)], Row::Lock(locked)));
        drawing.act_alone(&fill((5, 5), BLUE));
        let middle = if locked { RED.color } else { BLUE.color };
        assert_eq!([(5, 5), (25, 5), (45, 5)].map(|at| color(&drawing, at)), [BLUE.color, middle, middle]);
        // White on white in a ring: the paper under it is poured, for no hole to be there once it goes.
        let mut ring = Drawing::default();
        ring.act_alone(&shape(3, 3, Some(RED), None, &[(-5, -5), (70, 30)]));
        ring.act_alone(&block((20, 5), Paint::plain(WHITE)));
        ring.act_alone(&rows(&[own(2)], Row::Lock(locked)));
        ring.act_alone(&fill((5, 5), BLUE));
        assert_eq!([(5, 5), (25, 10), (60, 10)].map(|at| color(&ring, at)), [BLUE.color, if locked { WHITE } else { BLUE.color }, BLUE.color]);
        ring.act_alone(&rows(&[own(2)], Row::Lock(false)));
        ring.act_alone(&rows(&[own(2)], Row::Remove));
        assert_eq!(ring.part(area).color(35, 20), BLUE.color, "{locked}");
    }
    // Between two that nothing goes round alone.
    let mut open = Drawing::default();
    for points in [[(0, 0), (60, 0)], [(60, 0), (60, 30)], [(60, 30), (0, 30)], [(0, 30), (0, 0)]] { open.act_alone(&stroke(3, RED, &points)); }
    open.act_alone(&block((20, 5), Paint::plain(WHITE)));
    open.act_alone(&rows(&[own(5)], Row::Lock(true)));
    open.act_alone(&fill((5, 5), BLUE));
    assert_eq!([(5, 5), (25, 10), (50, 10)].map(|at| color(&open, at)), [BLUE.color, WHITE, BLUE.color]);
    open.act_alone(&rows(&[own(5)], Row::Lock(false)));
    open.act_alone(&rows(&[own(5)], Row::Remove));
    assert_eq!(color(&open, (25, 10)), BLUE.color);
}

/// The first part of a long stroke makes its user one who changed a thing. The others go on with it, though the filter
/// would hide it by then, and spare what it hid when the stroke began.
#[test]
fn a_long_eraser_ends_what_it_began_under_a_filter() {
    let (eve, bob) = (Id { peer: 1, local: 1 }, Id { peer: 2, local: 1 });
    let mut drawing = Drawing::default();
    drawing.act(Id { local: 0, ..eve }, &sign("Eve", 1));
    drawing.act(Id { local: 0, ..bob }, &sign("Bob", 1));
    drawing.act(bob, &shape(3, 1, None, Some(RED), &[(0, 0), (99, 9)]));
    drawing.act(eve, &shape(3, 1, None, Some(BLUE), &[(0, 20), (99, 29)]));
    drawing.act(Id { local: 2, ..eve }, &DrawOp::Veil { gesture: 7, by: By::Untouched, names: vec![b"Eve".to_vec()] });
    for (local, points) in [(3, [(10, 5), (40, 25)]), (4, [(40, 5), (80, 5)]), (5, [(80, 25), (90, 5)])] { drawing.act(Id { local, ..eve }, &erase(3, &points).of(7)); }
    assert_eq!([(11, 5), (60, 5), (90, 5), (40, 25), (80, 25)].map(|at| color(&drawing, at)), [WHITE, WHITE, WHITE, BLUE.color, BLUE.color]);
    // The next stroke is another one, and Eve has changed it by now.
    drawing.act(Id { local: 6, ..eve }, &DrawOp::Veil { gesture: 8, by: By::Untouched, names: vec![b"Eve".to_vec()] });
    drawing.act(Id { local: 7, ..eve }, &erase(3, &[(95, 0), (95, 9)]).of(8));
    assert_eq!(color(&drawing, (95, 5)), RED.color);
}

/// Whoever draws into a group made that, and whoever drags it elsewhere changed it, also within the minute for which a host
/// says one time.
#[test]
fn a_drag_right_after_a_layer_was_drawn_is_a_change() {
    let eve = Id { peer: 1, local: 1 };
    let mut drawing = Drawing::default();
    drawing.act(Id { local: 0, ..eve }, &sign("Eve", 100));
    drawing.act(eve, &rows(&[], Row::Group([][..].into())));
    let new = Id { local: 2, ..eve };
    drawing.act(new, &block((0, 0), RED).of(2));
    drawing.act(Id { local: 3, ..eve }, &rows(&[new], Row::Lay(Place::Into(eve))).of(2));
    assert_eq!((tree(&drawing), names(&drawing, new)), (vec![(eve, None), (new, Some(eve))], (Some("Eve".into()), vec![])));
    drawing.act(Id { local: 4, ..eve }, &rows(&[new], Row::Lay(Place::Over(eve))).of(3));
    assert_eq!(names(&drawing, new).1, ["Eve"]);
}

const MUST: u8 = 1;
/// The parts of a file, each with what it says of itself and where it lies.
fn parts(file: &[u8]) -> Vec<(String, u8, std::ops::Range<usize>)> {
    let (mut at, mut all) = (5, Vec::new());
    while at < file.len() {
        let end = at + 17 + u32::from_be_bytes(file[at + 5..at + 9].try_into().unwrap()) as usize;
        all.push((String::from_utf8(file[at..at + 4].to_vec()).unwrap(), file[at + 4], at..end));
        at = end;
    }
    all
}
/// A file keeps the whole tree. One with groups, given names, or something hidden or locked says that an older Gus Kit
/// cannot open it, and one that has no more than who and when does not. A drawing that nobody is named in has the bytes
/// that it always had, and a picture of a drawing has nobody's name.
#[test]
fn a_file_keeps_the_tree_and_an_older_one_never_loses_it() {
    let look = Look::default();
    let mut drawing = Drawing::default();
    for i in 0..3 { drawing.act_alone(&block((i * 30, 0), RED)); }
    let old = files::pack(&drawing, look).unwrap();
    assert!(parts(&old).iter().all(|part| part.0 != "TREE"));
    drawing.sign(Some(Who { name: "Quentin".into(), time: 1_800_000_000 }));
    drawing.act_alone(&block((90, 0), BLUE));
    let named = files::pack(&drawing, look).unwrap();
    assert_eq!(parts(&named).iter().find(|part| part.0 == "TREE").unwrap().1 & MUST, 0);
    let mut one = drawing.clone();
    for row in [Row::Name(b"sky"[..].into()), Row::Hide(true), Row::Lock(true), Row::Group([][..].into())] {
        one.act_alone(&rows(&[own(2)], row));
        let file = files::pack(&one, look).unwrap();
        assert_eq!(parts(&file).iter().find(|part| part.0 == "TREE").unwrap().1 & MUST, MUST);
        let opened = files::decode(&file).unwrap_or_else(|why| panic!("{why}")).drawing;
        assert!(opened.state() == one.state());
        let mut numbered = one.clone();
        numbered.settle();
        assert_eq!(tree(&opened), tree(&numbered));
    }
    // The eye counts for a picture, and nobody is named in it.
    let all = |drawing: &Drawing| files::export(drawing, look, files::Picture::Whole).unwrap();
    let (with, without) = (all(&drawing), all(&one));
    assert_ne!(gus_image::png::decode(&with).unwrap().pixels, gus_image::png::decode(&without).unwrap().pixels);
    for png in [&with, &without] { assert!(!png.windows(7).any(|bytes| bytes == b"Quentin")); }
    // Damage in the tree leaves the things.
    let mut broken = files::pack(&one, look).unwrap();
    let at = parts(&broken).into_iter().find(|part| part.0 == "TREE").unwrap().2;
    broken[at.start + 15] ^= 1;
    assert!(matches!(files::decode(&broken), Err(files::Trouble::Damaged(Some(opened))) if opened.drawing.count() == 4));
}

/// Bytes from outside that say no tree give none, and take neither long nor much memory.
#[test]
fn a_tree_that_is_none_is_refused() {
    let mut drawing = Drawing::default();
    for i in 0..6 { drawing.act_alone(&block((i * 30, 0), RED)); }
    drawing.act_alone(&rows(&[own(2), own(3)], Row::Group(b"a"[..].into())));
    drawing.act_alone(&rows(&[own(7), own(4)], Row::Group(b"b"[..].into())));
    let bytes = drawing.to_bytes();
    let mut dice = Dice(1, true, (0, 0));
    let mut right = 0;
    for _ in 0..20_000 {
        let mut other = bytes.clone();
        let at = bytes.len() - 1 - dice.next(24) as usize;
        other[at] = dice.next(256) as u8;
        if let Some(drawing) = Drawing::from_bytes(&other) { assert_whole(&drawing); assert_eq!(drawing.count(), 6); right += 1; }
    }
    assert!(right > 100 && right < 19_000, "{right}");
}
