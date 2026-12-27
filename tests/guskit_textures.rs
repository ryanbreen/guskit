//! The textures that people make: what a recipe from anywhere can do, and how one goes to another computer. `here` and `there`
//! are two Gus Kits that share nothing, and so know only the recipes that they made or were told of.
#![allow(dead_code)]
extern crate alloc;
#[path = "."] mod here {
    #[path = "../app/src/guskit/canvas.rs"] pub mod canvas;
    pub use canvas::Canvas;
    #[path = "../app/src/guskit/files.rs"] pub mod files;
    #[path = "../app/src/guskit/scene.rs"] pub mod scene;
}
#[path = "."] mod there {
    #[path = "../app/src/guskit/canvas.rs"] pub mod canvas;
    pub use canvas::Canvas;
    #[path = "../app/src/guskit/files.rs"] pub mod files;
    #[path = "../app/src/guskit/scene.rs"] pub mod scene;
}
use here::{canvas::{brew, materials, recipe::{self, Drawn, Knob, Recipe, COLORS, KNOBS, SIDE}, textures::Paint}, files, scene::Drawing};
use libcollab::wire::{Area, DrawOp, Look, Row};

const KNOB: [Knob; KNOBS] = [Knob::Pattern, Knob::Size, Knob::Bumps, Knob::Shine, Knob::Glow, Knob::Way, Knob::Speed, Knob::Extra, Knob::Many, Knob::Squish, Knob::Sound, Knob::Deep, Knob::Seed];
fn next(dice: &mut u64) -> u32 { *dice ^= *dice << 13; *dice ^= *dice >> 7; *dice ^= *dice << 17; (*dice >> 20) as u32 }
fn tile() -> Drawn { Drawn::new(&(0..SIDE * SIDE).map(|i| [(i % 5 * 50) as u8, (i / SIDE * 4) as u8, 90]).collect::<Vec<_>>()).unwrap() }
fn round(drawing: &mut Drawing, gesture: u32, paint: Paint, x: i32) {
    drawing.act_alone(&DrawOp::Shape { gesture, tool: 4, look: Look { width: 3, line: Some(Paint::plain([9; 3]).into()), inside: Some(paint.into()), edge: None }, points: [(x, 0), (x + 30, 0)].into() });
}

/// Whatever the bytes of a recipe say, it is refused, or each of its numbers is one that the maker has, and it can be drawn.
#[test]
fn a_recipe_from_anywhere_has_only_numbers_within_their_bounds_or_is_refused() {
    let mut dice = 0x9E37_79B9_7F4A_7C15;
    let (mut taken, mut refused) = (0, 0);
    for n in 0..4000u32 {
        let mut recipe = Recipe::surprise(n);
        recipe.name = "Goo \u{1f40c}".into();
        if n % 3 == 0 { recipe.drawn = Some(tile()); }
        let good = recipe.to_bytes();
        assert_eq!(Recipe::from_bytes(&good), Some(recipe));
        let mut bytes = good.clone();
        for _ in 0..1 + next(&mut dice) % 6 { let at = next(&mut dice) as usize % bytes.len().min(80); bytes[at] = next(&mut dice) as u8; }
        if n % 5 == 0 { bytes.truncate(next(&mut dice) as usize % good.len()); }
        let Some(read) = Recipe::from_bytes(&bytes) else { refused += 1; continue };
        taken += 1;
        for knob in KNOB { assert!(read.get(knob) < knob.steps(), "{knob:?} of {bytes:?}"); }
        assert!(read.drawn.as_ref().is_none_or(|drawn| drawn.colors.len() <= COLORS && drawn.cells.iter().all(|cell| usize::from(*cell) < drawn.colors.len())));
        assert_eq!(Recipe::from_bytes(&read.to_bytes()), Some(read.clone()));
        if taken % 40 == 0 {
            let material = brew::material(read);
            let mut at = material.clone().moment(next(&mut dice));
            for i in 0..64 { let level = at(i * 37 - 900, i * 53 - 2000); assert!(usize::from(level) < material.levels()); }
        }
    }
    assert!(taken > 500 && refused > 500, "{taken} and {refused}");
}

/// No recipe flashes: in any second, no part of a few squares of the canvas gets brighter and darker again by a tenth of the whole range
/// more than three times, which is what the guidelines for the web allow. The ones tried are those with the most light and speed.
#[test]
fn no_recipe_flashes() {
    let bright = |c: [u8; 3]| c.iter().zip([0.2126, 0.7152, 0.0722]).map(|(v, part)| (f32::from(*v) / 255.0).powf(2.2) * part).sum::<f32>();
    let mut worst = 0;
    for pattern in 0..Knob::Pattern.steps() { for way in [0, 1] { for (size, extra) in [(0, 1), (2, 3)] {
        let recipe = Recipe::new("", [[0; 3], [255; 3]], [pattern, size, 4, 4, 3, way, 4, extra, 2, 2, 0, 0, 0]);
        let material = brew::material(recipe);
        // The mean of 24 by 24 pixels, 15 times in each of 5 seconds.
        let light: Vec<f32> = (0..75).map(|n| {
            let mut at = material.clone().moment(n * materials::RATE / 15);
            (0..64).map(|i| bright(material.shade(at(40 + i % 8 * 3, 50 + i / 8 * 3), [0; 3]))).sum::<f32>() / 64.0
        }).collect();
        for second in light.windows(16) {
            let (mut turns, mut up, mut last) = (0, None, second[0]);
            for v in second {
                if (v - last).abs() >= 0.1 { if up != Some(*v > last) { turns += 1; up = Some(*v > last); } last = *v; }
                else if up == Some(true) && *v > last || up == Some(false) && *v < last { last = *v; }
            }
            worst = worst.max(turns);
            assert!(turns <= 6, "pattern {pattern}, way {way}, size {size}: {turns} turns in a second");
        }
    } } }
    println!("at most {worst} turns in a second");
}

/// A drawing opens on another computer with its textures, their names, and their makers, and each of its pixels moves there as it does here.
/// The file says that a Gus Kit has to know them, and without them it has no such part.
#[test]
fn the_textures_go_along_in_the_file_and_look_the_same_elsewhere() {
    let mut drawing = Drawing::default();
    let mut paints = Vec::new();
    for n in 0..4 {
        let mut recipe = recipe::first(n);
        if n == 3 { recipe.drawn = Some(tile()); }
        (recipe.maker, recipe.family) = ("Gus".into(), Recipe::family_of(n as u32));
        let (recipe, paint) = brew::make(recipe);
        round(&mut drawing, n as u32 + 1, paint, 80 * n as i32);
        paints.push((recipe, paint));
    }
    // One of them is hidden: it goes along with its texture, and shows again elsewhere as it was.
    let (area, all) = (Area::new(-40, -40, 330, 80), drawing.clone());
    let hide = |on: bool| DrawOp::Rows { gesture: 9, rows: [all.rows().nth(1).unwrap().0].into(), row: Row::Hide(on) };
    drawing.act_alone(&hide(true));
    assert_ne!(drawing.part(area).pixels(), all.part(area).pixels());
    let file = files::pack(&drawing, files::Look::default()).unwrap();
    assert!(file.windows(4).any(|w| w == b"TREE"));
    let must = |file: &[u8]| file.windows(5).find(|w| &w[..4] == b"TXTR").map(|w| w[4] & 1);
    assert_eq!(must(&file), Some(1));
    let mut plain = Drawing::default();
    round(&mut plain, 1, Paint { texture: 10, color: [90, 200, 40] }, 0);
    assert_eq!(must(&files::pack(&plain, files::Look::default()).unwrap()), None);

    let afar = |paint: Paint| there::canvas::textures::Paint { texture: paint.texture, color: paint.color };
    for (_, paint) in &paints { assert!(there::canvas::brew::recipe(afar(*paint)).is_none()); }
    let mut opened = there::files::decode(&file).unwrap_or_else(|why| panic!("{why}")).drawing;
    assert_eq!(opened.made(), drawing.made());
    assert_eq!(opened.part(area).pixels(), drawing.part(area).pixels());
    opened.act_alone(&hide(false));
    assert_eq!(opened.part(area).pixels(), all.part(area).pixels());
    for (recipe, paint) in &paints {
        assert_eq!(there::canvas::brew::recipe(afar(*paint)).unwrap().to_bytes(), recipe.to_bytes());
        let (one, other) = (materials::of(paint.texture, paint.color).unwrap(), there::canvas::materials::of(paint.texture, paint.color).unwrap());
        for frame in [0, 77, 5000] {
            let (mut a, mut b) = (one.clone().moment(frame), other.clone().moment(frame));
            for i in 0..2000 { let (x, y) = (i * 13 % 512 - 200, i * 7 % 300 - 100); assert_eq!(one.shade(a(x, y), [0; 3]), other.shade(b(x, y), [0; 3])); }
        }
    }
}

/// A paint stands for its own recipe and for no other, whoever says so, in a session or in a file. However many recipes there are already, those
/// of one more drawing are known, too, and go into its file.
#[test]
fn a_paint_stands_for_its_own_recipe_and_there_is_always_room_for_one_more() {
    let make = |family: u32, seed: u8| { let mut recipe = recipe::first(0).with(Knob::Seed, seed); (recipe.name, recipe.family) = ("Goo 1".into(), family); brew::make(recipe) };
    let ((mine, paint), (other, _)) = (make(41, 1), make(41, 2));
    let bytes = |recipe: &Recipe| -> std::sync::Arc<[u8]> { recipe.to_bytes().into() };
    let mut drawing = Drawing::default();
    drawing.act_alone(&DrawOp::Texture { paint: paint.into(), bytes: bytes(&other) });
    assert_eq!(brew::recipe(paint), Some(mine.clone()));
    round(&mut drawing, 1, paint, 0);
    let good = drawing.to_bytes();
    let at = good.windows(5).position(|w| w == b"Goo 1").unwrap();
    let mut forged = good.clone();
    forged[at + 4] = b'2';
    let afar = there::canvas::textures::Paint { texture: paint.texture, color: paint.color };
    assert!(there::scene::Drawing::from_bytes(&forged).is_none() && there::canvas::brew::recipe(afar).is_none());

    for n in 0..2500 { make(1000 + n, 0); }
    let (last, paint) = make(42, 3);
    round(&mut drawing, 2, paint, 80);
    let opened = there::files::decode(&files::pack(&drawing, files::Look::default()).unwrap()).unwrap_or_else(|why| panic!("{why}")).drawing;
    assert_eq!(opened.made(), drawing.made());
    for (paint, recipe) in [(afar, mine), (there::canvas::textures::Paint { texture: paint.texture, color: paint.color }, last)] { assert_eq!(there::canvas::brew::recipe(paint).unwrap().to_bytes(), recipe.to_bytes()); }
}

/// A texture that somebody changed changes what is painted with it when the user says so, in things, on the paper, and in the outline's color,
/// also of one that has the texture as it was some changes ago, and nothing that is painted with another one.
#[test]
fn a_changed_texture_changes_the_shapes_of_its_family_alone() {
    let own = |family: u32, color: [u8; 3]| { let mut recipe = recipe::first(0); (recipe.colors[0], recipe.family) = (color, family); brew::make(recipe).1 };
    let (oldest, old, new, other) = (own(900, [30, 200, 30]), own(900, [200, 30, 30]), own(900, [30, 30, 200]), own(901, [30, 200, 30]));
    assert!(old != new && old.family() == new.family() && old.family() != other.family());
    let mut drawing = Drawing::default();
    drawing.act_alone(&DrawOp::Fill { gesture: 0, at: (500, 500), paint: old.into() });
    round(&mut drawing, 1, old, 0);
    round(&mut drawing, 2, other, 80);
    round(&mut drawing, 3, old, 160);
    // Also what is hidden.
    let hidden = drawing.rows().next().unwrap().0;
    drawing.act_alone(&DrawOp::Rows { gesture: 4, rows: [hidden].into(), row: Row::Hide(true) });
    let edge = |paint: Paint| Paint::plain(here::canvas::textures::edge(paint));
    for (gesture, x, paint) in [(5, 240, oldest), (6, 320, old), (7, 400, other)] {
        drawing.act_alone(&DrawOp::Shape { gesture, tool: 4, look: Look { width: 3, line: Some(edge(paint).into()), inside: Some(paint.into()), edge: None }, points: [(x, 0), (x + 30, 0)].into() });
    }
    drawing.act_alone(&DrawOp::Swap { gesture: 8, to: new.into() });
    let key = |paint: Paint| (paint.texture, paint.color);
    assert_eq!(drawing.made(), [key(new), key(other)].into());
    let lines: Vec<Paint> = drawing.rows().filter_map(|(id, ..)| drawing.thing(id)?.look().line).map(Paint::from).filter(|line| line.color != [9; 3]).collect();
    assert!(lines.len() == 3 && lines.iter().filter(|line| **line == edge(new)).count() == 2 && lines.contains(&edge(other)), "{lines:?}");
}
