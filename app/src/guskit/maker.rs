//! The maker, where somebody makes a texture of their own: a large blob that moves all the time and can be poked and pulled,
//! some textures to start from beside it, and a few large controls with pictures. Whatever a control does shows on the blob
//! while it moves. Nothing is wrong here: every place of every control is a texture that is good to look at, Surprise Me
//! makes one by chance, and Step Back brings back each one before.
//!
//! A texture can also be a tile that somebody draws, with the pen, the brush, and the shapes. What crosses an edge of the tile
//! comes in at the other side, so it has no seam.
//!
//! The blob is a drawing of its own, on the screen as every drawing is (`super::screen`, `super::jiggle`). All that does not
//! move is on one surface, which is painted again when something is chosen.
use super::{canvas::{brew, recipe::{self, Drawn, Knob, Recipe, SIDE}, shape::{Style, CIRCLE, LINE, POLYGON, RECTANGLE}, textures::Paint, Canvas}, collab, jiggle::{Jiggle, OWN}, libgfx, living::{self, Fills, Living}, node, panel::icon, scene::Drawing, screen::Screen, shapes, view::{View, BLOCK}, versions::Seen, Clip, Color, Point, Surface};
use libbui::{input::{InputState, Key, KeyInput}, text, tree::{Flag, Node, Role}, widget::{button::{draw_button, ButtonState}, dialog::{centered, draw_backdrop, draw_panel, Kind}, text_field::TextField}, Rect, Theme};
use libcollab::wire::{Area, DrawOp};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const TITLE: &str = "Make your own slime";
/// The panel at its largest, in logical units, and the room between its parts.
const LARGEST: (i32, i32) = (1040, 660);
/// What lies behind the blob, so that a white one shows.
const GROUND: u32 = 0xE3E8F1;
const GAP: i32 = 8;
/// The colors to choose from: a row of strong ones, and one of soft and dark ones.
const COLORS: [u32; 24] = [
    0xE8334A, 0xFF7A1A, 0xFFC21F, 0xF7F052, 0x8BE03A, 0x18A558, 0x12BFA6, 0x35C4F0, 0x2F62E8, 0x7A3FF2, 0xD94BE8, 0xFF5FA8,
    0xFFFFFF, 0xFFD9E4, 0xFFE8B8, 0xDDF7C8, 0xC9F2FF, 0xD9D0FF, 0xA8ACB8, 0x8A5A34, 0x5A1420, 0x12402E, 0x182150, 0x17141F,
];
/// The controls with steps, each with its icon and its name; those of a drawn tile are the first ones.
const SLIDES: [(Knob, usize, &str); 8] = [
    (Knob::Size, 30, "Size"), (Knob::Speed, 31, "Fast"), (Knob::Squish, 36, "Squishy"), (Knob::Shine, 33, "Shiny"),
    (Knob::Bumps, 32, "Bumpy"), (Knob::Glow, 34, "Glow"), (Knob::Many, 35, "More"), (Knob::Deep, 37, "High"),
];
const DRAWN_SLIDES: usize = 4;
const PATTERNS: [&str; 9] = ["Plain", "Bubbles", "Cracks", "Waves", "Stripes", "Dots", "Stars", "Scales", "Fur"];
const WAYS: [&str; 4] = ["Sways", "Flows down", "Flows up", "Flows to the side"];
const EXTRAS: [&str; 4] = ["Nothing on it", "Bubbles", "Drips", "Glitter"];
/// The names of the sounds, by the steps of `Knob::Sound`.
const SOUNDS: [&str; 7] = ["Squelch", "Rumble", "Splish", "Rustle", "Scratch", "Scrape", "Hiss"];
/// The tools for a tile, by their places among the icons of the palette: their names, and how wide a line is.
const PENS: [(usize, &str, i32); 6] = [(0, "Pen", 2), (1, "Brush", 7), (LINE, "Line", 3), (RECTANGLE, "Rectangle", 1), (CIRCLE, "Circle", 1), (super::FILL, "Fill", 1)];
/// The ground and the flower of the first tile.
const TILE: [u32; 2] = [0x7DD3FC, 0xFF5FA8];
/// How much of the tile shows again round it, in its pixels.
const ROUND: i32 = 6;
const SHOWN: i32 = SIDE as i32 + 2 * ROUND;
/// How long and how far the blob is tugged to show how it wobbles.
const TUG: Duration = Duration::from_millis(190);
const FAR: i32 = 80;

/// What a key or the pointer did: `Save` with whether what the drawing has of the texture changes too, and `Hear` when there
/// is a new sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer { Stay, Close, Save { repaint: bool }, Delete, Hear }

/// A part of the maker that the pointer can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part { Start(usize), Blank, Tile, Well(usize), Swatch(usize), Hue, Pattern(u8), Slide(usize), Way(u8), Extra(u8), Sound, Pen(usize), Draw, Blob, Back, Surprise, Like, Cancel, Delete, Repaint, Save }
use Part::*;
impl Part {
    /// How the window's tree calls it.
    fn key(self) -> String {
        match self {
            Start(i) => format!("start-{i}"), Well(i) => format!("color-{i}"), Swatch(i) => format!("swatch-{i}"), Pattern(i) => format!("pattern-{i}"),
            Slide(i) => SLIDES[i].2.to_ascii_lowercase(), Way(i) => format!("way-{i}"), Extra(i) => format!("extra-{i}"), Pen(i) => format!("pen-{i}"),
            other => format!("{other:?}").to_ascii_lowercase(),
        }
    }
    fn name(self) -> String {
        match self {
            Start(i) => recipe::first(i).name, Blank => "Plain".into(), Tile => "Draw a tile".into(), Well(0) => "First color".into(), Well(_) => "Second color".into(),
            Swatch(i) => format!("Color {}", i + 1), Hue => "Any color".into(), Pattern(i) => PATTERNS[usize::from(i)].into(), Slide(i) => SLIDES[i].2.into(),
            Way(i) => WAYS[usize::from(i)].into(), Extra(i) => EXTRAS[usize::from(i)].into(), Sound => "Sound".into(), Pen(i) => PENS[i].1.into(), Draw => "Your tile".into(),
            Blob => "Poke it and pull it".into(), Back => "Step Back".into(), Surprise => "Surprise Me".into(), Like => "A Bit Different".into(), Cancel => "Cancel".into(),
            Delete => "Delete".into(), Repaint => "Change the Drawing Too".into(), Save => "Use It".into(),
        }
    }
}

/// The texture that somebody changes: how it was, its paint, and its file if it is one of the user's own.
#[derive(Clone)]
pub struct From { pub recipe: Recipe, pub paint: Paint, pub file: Option<(PathBuf, Seen)>, /** Whether the drawing has it. */ pub used: bool }

pub struct Maker {
    window: Rect,
    panel: Rect,
    /// The part of the panel that `face` shows.
    inner: Rect,
    scale: i32,
    parts: Vec<(Part, Rect)>,
    pub recipe: Recipe,
    paint: Paint,
    pub from: Option<From>,
    past: Vec<Recipe>,
    /// The recipe before the hand that is down did anything to it.
    before: Option<Recipe>,
    /// Which of the two colors the swatches change, and what a tile is drawn with.
    color: usize,
    pen: usize,
    ink: [u8; 3],
    line: Vec<Point>,
    name: TextField,
    /// Whether somebody typed the name.
    named: bool,
    held: Option<Part>,
    over: Option<Part>,
    pub redraw: bool,
    chance: u32,
    // ---- The blob ----
    view: View,
    screen: Screen,
    living: Living,
    pub jiggle: Jiggle,
    drawing: Drawing,
    hand: Option<(Point, Point)>,
    tug: Option<(Instant, Point)>,
    // ---- What does not move ----
    face: Option<Surface>,
    stale: bool,
    /// The textures to start from, and the patterns in the colors chosen, each in one row or column of pictures.
    starts: Option<Surface>,
    patterns: Option<(Recipe, Surface)>,
}

/// A blob painted with something, so many pixels from its middle to its edge.
pub fn blob(paint: Paint, r: i32) -> Drawing { let mut drawing = Drawing::default(); blob_on(&mut drawing, paint, r); drawing }
fn blob_on(drawing: &mut Drawing, paint: Paint, r: i32) {
    let points: Vec<Point> = (0..96).map(|i| {
        let a = i as f32 * core::f32::consts::TAU / 96.0;
        let far = r as f32 * (0.93 + 0.05 * (3.0 * a + 0.6).sin() + 0.04 * (5.0 * a + 2.0).sin());
        ((far * 1.06 * a.cos()).round() as i32, (far * a.sin()).round() as i32)
    }).collect();
    for op in collab::stroke(POLYGON, 1, Style::Filled, paint, &points) { drawing.act_alone(&op.of(1)); }
}
/// Parts beside each other in one row, all as wide.
fn row_of(put: &mut impl FnMut(Part, i32, i32, i32, i32), parts: Vec<Part>, (x, y, wide, h): (i32, i32, i32, i32)) {
    let n = parts.len() as i32;
    let one = (wide - (n - 1) * GAP / 2) / n;
    for (i, part) in parts.into_iter().enumerate() { put(part, x + i as i32 * (one + GAP / 2), y, one, h); }
}
/// A tile to begin with: a plain ground with a flower.
fn first_tile([ground, on]: [[u8; 3]; 2]) -> Option<Drawn> {
    let pixels: Vec<[u8; 3]> = (0..SIDE * SIDE).map(|i| {
        let (x, y) = ((i % SIDE) as i32 - 32, (i / SIDE) as i32 - 32);
        let petal = [(0, -11), (10, -3), (6, 9), (-6, 9), (-10, -3)].iter().any(|(a, b)| (x - a) * (x - a) + (y - b) * (y - b) <= 52);
        if x * x + y * y <= 26 { recipe::hex(0xFFD23F) } else if petal { on } else { ground }
    }).collect();
    Drawn::new(&pixels)
}

impl Maker {
    pub fn new(window: Rect, scale: i32, recipe: Recipe, from: Option<From>, chance: u32, theme: &Theme) -> Self {
        let mut maker = Self {
            window, panel: window, inner: window, scale, parts: Vec::new(), paint: Paint::plain([0; 3]), past: Vec::new(), before: None, color: 0, pen: 1, ink: recipe.colors[1], line: Vec::new(),
            name: TextField::new(window, 32).name("Name"), named: from.is_some(), held: None, over: None, redraw: true, chance,
            view: View::new(Clip::new(0, 0, 1, 1), scale), screen: Screen::default(), living: Living::default(), jiggle: Jiggle::default(), drawing: Drawing::default(), hand: None, tug: None,
            face: None, stale: true, starts: None, patterns: None, from, recipe,
        };
        maker.name.insert_str(&maker.recipe.name.clone());
        maker.lay_out(window, theme);
        maker
    }
    /// What the texture is to be called.
    pub fn called(&self) -> String { let name = self.name.text().trim(); if name.is_empty() { "My slime".into() } else { recipe::short(name).trim().into() } }
    /// A number that is another one each time.
    pub fn dice(&mut self) -> u32 { self.chance = self.chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); self.chance >> 7 }
    /// The blob wobbles when the maker opens.
    pub fn greet(&mut self, now: Instant) { self.wobble(now, (0, FAR)); }
    pub fn living(&mut self) -> &mut Living { &mut self.living }
    /// The part of the window that it takes, in device pixels.
    pub fn panel(&self) -> Clip { let (r, s) = (self.panel, self.scale); Clip::new(r.x * s, r.y * s, r.w * s, r.h * s) }
    /// The paint of the blob, for its sound.
    pub fn paint(&self) -> Paint { self.paint }

    /// Place all of it over a window of that size.
    pub fn lay_out(&mut self, window: Rect, theme: &Theme) {
        let pad = theme.dialog.pad.min(18);
        self.window = window;
        self.panel = centered(window, (window.w - 2 * GAP).min(LARGEST.0), (window.h - 2 * GAP).min(LARGEST.1));
        self.inner = self.panel.inset(pad);
        let Rect { x, y, w, h } = self.inner;
        let title = text::line_height_at(theme.text.title, theme) + GAP;
        let (top, foot) = (y + title, 40);
        let tall = h - title;
        self.parts = Vec::new();
        let mut put = |part, x, y, w, h| self.parts.push((part, Rect::new(x, y, w, h)));
        // On the left the textures to start from, in two columns.
        let cell = ((tall + GAP) / 7 - GAP).clamp(20, 74);
        for i in 0..14 {
            let part = match i { 12 => Blank, 13 => Tile, i => Start(i) };
            put(part, x + (i % 2) as i32 * (cell + GAP), top + (i / 2) as i32 * (cell + GAP), cell, cell);
        }
        let left = x + 2 * (cell + GAP) + GAP;
        // On the right the controls.
        let wide = ((x + w - left) * 9 / 20).clamp(200, 392);
        let right = x + w - wide;
        let drawn = self.recipe.drawn.is_some();
        let slides = if drawn { DRAWN_SLIDES } else { SLIDES.len() } as i32 / 2;
        // Its rows share the height: the colors, the patterns, the sliders, which get what is left over, how it moves and what is on it, and the sound.
        let room = tall - foot - GAP;
        let row = ((room - (7 + slides) * GAP) / (6 + slides)).clamp(18, 44);
        let mut at = top;
        let mut each = |parts: Vec<Part>, at: i32, h: i32| row_of(&mut put, parts, (right, at, wide, h));
        if !drawn { each(vec![Well(0), Well(1)], at, row); at += row + GAP; }
        for half in 0..2 { each((half * 12..half * 12 + 12).map(Swatch).collect(), at, row * 3 / 4); at += row * 3 / 4 + GAP / 2; }
        each(vec![Hue], at, row / 2);
        at += row / 2 + GAP;
        if !drawn { each((0..9).map(Pattern).collect(), at, row); at += row + GAP; }
        let last = top + room - 2 * (row + GAP);
        let line = if drawn { row } else { ((last - at) / slides - GAP / 2).clamp(18, 60) };
        if drawn {
            // The tile, as many whole pixels to each of its own as there is room for, and the tools beside it.
            let from = last - slides * (line + GAP / 2);
            let side = ((from - at - GAP).min(wide * 3 / 4) / SHOWN * SHOWN).max(SHOWN);
            let (w, h) = ((wide - side - 2 * GAP) / 2, (side - 2 * GAP) / 3);
            for i in 0..PENS.len() { put(Pen(i), right + (i % 2) as i32 * (w + GAP), at + (i / 2) as i32 * (h + GAP), w, h); }
            put(Draw, right + wide - side, at, side, side);
            at = from;
        }
        let mut each = |parts: Vec<Part>, at: i32, h: i32| row_of(&mut put, parts, (right, at, wide, h));
        for i in 0..slides as usize { each(vec![Slide(i * 2), Slide(i * 2 + 1)], at, line); at += line + GAP / 2; }
        at = last;
        each((0..4).map(Way).chain((0..4).map(Extra)).collect(), at, row);
        at += row + GAP;
        each(vec![Sound], at, row);
        // In the middle the blob, and what is done with all of it below.
        let middle = right - left - 2 * GAP;
        let low = y + h - foot;
        put(Blob, left, top, middle, low - GAP - 48 - GAP - top);
        let third = (middle - 2 * GAP) / 3;
        for (i, part) in [Back, Surprise, Like].into_iter().enumerate() { put(part, left + i as i32 * (third + GAP), low - GAP - 48, third, 48); }
        self.name.set_rect(Rect::new(left, low, (middle * 3 / 5).max(80), foot));
        self.name.set_theme(theme);
        let mut end = x + w;
        let changes = self.from.is_some();
        for (part, w, shows) in [(Save, 104, true), (Repaint, 196, changes && self.from.as_ref().is_some_and(|from| from.used)), (Cancel, 84, true), (Delete, 78, self.from.as_ref().is_some_and(|from| from.file.is_some()))] {
            if shows { end -= w; put(part, end, low, w, foot); end -= GAP; }
        }
        let named = self.name.rect.right().min(end - GAP);
        self.name.set_rect(Rect::new(left, low, (named - left).max(60), foot));
        let s = self.scale;
        if let Some(r) = self.place(Blob) { self.view = View::new(Clip::new((r.x + 1) * s, (r.y + 1) * s, (r.w - 2).max(8) * s, (r.h - 2).max(8) * s), s); }
        (self.face, self.starts, self.patterns) = Default::default();
        self.taste();
    }
    fn place(&self, part: Part) -> Option<Rect> { self.parts.iter().find(|(of, _)| *of == part).map(|(_, r)| *r) }
    /// Show the recipe on the blob.
    fn taste(&mut self) {
        self.paint = brew::try_out(self.recipe.clone());
        let r = self.place(Blob).map_or(40, |r| (r.w.min(r.h) * 41 / 100).clamp(8, 260));
        self.drawing = Drawing::default();
        self.drawing.act_alone(&DrawOp::Fill { gesture: 0, at: (4 * r, 0), paint: Paint::plain(recipe::hex(GROUND)).into() });
        blob_on(&mut self.drawing, self.paint, r);
        (self.stale, self.redraw) = (true, true);
    }
    /// Tug at the blob for a moment.
    fn wobble(&mut self, now: Instant, way: Point) { self.tug = Some((now, way)); }
    /// Another recipe, after which Step Back brings this one back.
    fn become_(&mut self, new: Recipe) {
        if new == self.recipe { return; }
        let old = std::mem::replace(&mut self.recipe, new);
        if self.before.is_none() { self.past.push(old.clone()); if self.past.len() > 200 { self.past.remove(0); } }
        if !self.named { self.name.clear(); self.name.insert_str(&self.recipe.name.clone()); }
        if old.drawn.is_some() != self.recipe.drawn.is_some() { let window = self.window; return self.lay_out(window, Theme::active()); }
        self.taste();
    }
    fn change(&mut self, change: impl FnOnce(&mut Recipe)) { let mut new = self.recipe.clone(); change(&mut new); self.become_(new); }
    fn paint_with(&mut self, color: [u8; 3]) { if self.recipe.drawn.is_some() { self.ink = color; self.stale = true; } else { let i = self.color; self.change(|recipe| recipe.colors[i] = color); } }

    /// A press on a part, or a drag of one that is held: `at` is where in the part, from 0 to 1.
    fn act(&mut self, part: Part, (x, _): (f32, f32), pressed: bool, now: Instant) -> Answer {
        match part {
            Hue => {
                let hue = (x.clamp(0.0, 1.0) * 359.0) as u16;
                self.paint_with(node::hsv_to_rgb(hue, 205, 245));
            }
            Slide(i) => {
                let knob = SLIDES[i].0;
                let to = self.step_at(i, x);
                if to != self.recipe.get(knob) {
                    self.change(|recipe| recipe.set(knob, to));
                    if knob == Knob::Squish { self.wobble(now, (FAR, 0)); }
                    if knob == Knob::Deep { return Answer::Hear; }
                }
            }
            _ if !pressed => {}
            Start(i) => { let first = recipe::first(i); self.become_(first); self.wobble(now, (0, FAR)); }
            Blank => { let colors = self.recipe.colors; self.become_(Recipe::new("My goo", colors, [0, 2, 2, 2, 0, 0, 2, 0, 1, 2, 0, 2, 0])); }
            Tile => if self.recipe.drawn.is_none() {
                self.ink = recipe::hex(TILE[1]);
                let mut new = Recipe::new("My tile", TILE.map(recipe::hex), [0, 2, 0, 0, 0, 1, 2, 0, 1, 2, 2, 2, 0]);
                new.drawn = first_tile(new.colors);
                self.become_(new);
            },
            Well(i) => { self.color = i; self.stale = true; }
            Swatch(i) => self.paint_with(recipe::hex(COLORS[i])),
            Pattern(i) => self.change(|recipe| recipe.set(Knob::Pattern, i)),
            Way(i) => self.change(|recipe| { recipe.set(Knob::Way, i); if recipe.get(Knob::Speed) == 0 { recipe.set(Knob::Speed, 2); } }),
            Extra(i) => self.change(|recipe| recipe.set(Knob::Extra, i)),
            Sound => { self.change(|recipe| { let next = (recipe.get(Knob::Sound) + 1) % Knob::Sound.steps(); recipe.set(Knob::Sound, next); }); return Answer::Hear; }
            Pen(i) => { self.pen = i; self.stale = true; }
            Back => if let Some(old) = self.past.pop() {
                let last = self.past.len();
                self.become_(old);
                self.past.truncate(last);
            },
            Surprise => { let dice = self.dice(); let mut new = Recipe::surprise(dice); new.name = "My slime".into(); self.become_(new); self.wobble(now, (0, FAR)); }
            Like => { let dice = self.dice(); let new = self.recipe.nudged(dice); self.become_(new); }
            Blob | Draw | Cancel | Delete | Repaint | Save => {}
        }
        Answer::Stay
    }
    /// The step of a slider at a part of its width, of which the icon and the name take the first piece.
    fn step_at(&self, i: usize, x: f32) -> u8 {
        let (last, wide) = (f32::from(SLIDES[i].0.steps() - 1), self.place(Slide(i)).map_or(1.0, |r| r.w as f32));
        ((x * wide - NAMED as f32) / (wide - NAMED as f32 - KNOB as f32).max(1.0) * last).round().clamp(0.0, last) as u8
    }

    /// The left button and the pointer, `device` its device pixel.
    pub fn pointer(&mut self, input: &InputState, device: (i32, i32), now: Instant) -> Answer {
        self.redraw = false;
        self.name.update(input);
        self.redraw |= self.name.last_update_redraw();
        let (x, y) = (input.mouse_x, input.mouse_y);
        let over = self.parts.iter().find(|(_, r)| r.contains(x, y)).map(|(part, _)| *part);
        let over_new = over.filter(|part| !input.mouse_down && !input.mouse_released || self.held == Some(*part) || input.mouse_pressed);
        if over_new != self.over { (self.over, self.stale, self.redraw) = (over_new, true, true); }
        if over == Some(Blob) || self.held == Some(Blob) { libbui::pointer::want(libbui::pointer::Shape::Hand); }
        if input.mouse_pressed { (self.held, self.stale, self.redraw) = (over, over != Some(Blob), true); }
        let Some(held) = self.held else { return Answer::Stay };
        let inside = self.place(held).map_or((0.0, 0.0), |r| ((x - r.x) as f32 / r.w.max(1) as f32, (y - r.y) as f32 / r.h.max(1) as f32));
        let mut answer = Answer::Stay;
        match held {
            Blob => {
                let at = self.view.place(device.0, device.1);
                if input.mouse_pressed { self.hand = Some((at, at)); } else if let Some((_, to)) = &mut self.hand { *to = at; }
                if input.mouse_released { if let Some((press, at)) = self.hand.take() { if (press.0 - at.0).abs() + (press.1 - at.1).abs() < 6 {
                    // A poke pushes it away from there.
                    let far = ((press.0 * press.0 + press.1 * press.1) as f32).sqrt().max(1.0);
                    let by = |v: i32| (-v as f32 / far * FAR as f32 * 0.8) as i32;
                    self.wobble(now, if far < 24.0 { (0, FAR) } else { (by(press.0), by(press.1)) });
                } } }
            }
            Draw => self.draw_on_tile(input, inside),
            Hue | Slide(_) => {
                if input.mouse_pressed { self.before = Some(self.recipe.clone()); }
                answer = self.act(held, inside, input.mouse_pressed, now);
            }
            // The others act on a release over them.
            _ if input.mouse_released && over == Some(held) => answer = match held {
                Cancel => Answer::Close, Delete => Answer::Delete, Save => Answer::Save { repaint: false }, Repaint => Answer::Save { repaint: true },
                part => self.act(part, inside, true, now),
            },
            _ => {}
        }
        if input.mouse_released { self.settle(); }
        answer
    }
    /// The hand is up: what it did is one step to go back.
    fn settle(&mut self) {
        if let Some(before) = self.before.take() { if before != self.recipe { self.past.push(before); } }
        (self.held, self.hand, self.stale, self.redraw) = (None, None, true, true);
        self.line.clear();
    }
    /// The pointer is somewhere else now.
    pub fn leave(&mut self) { self.settle(); self.over = None; }
    fn draw_on_tile(&mut self, input: &InputState, (x, y): (f32, f32)) {
        let place = |v: f32| ((v * SHOWN as f32).floor() as i32 - ROUND).clamp(-3 * SIDE as i32, 4 * SIDE as i32);
        let at = (place(x), place(y));
        if input.mouse_pressed { self.before = Some(self.recipe.clone()); self.line = vec![at]; }
        else if self.line.last() == Some(&at) || self.line.is_empty() { return; }
        else { if PENS[self.pen].0 > 1 { self.line.truncate(1); } self.line.push(at); }
        let Some(tile) = self.before.as_ref().and_then(|before| before.drawn.as_ref()) else { return };
        let drawn = pen(tile, PENS[self.pen], &self.line, self.ink);
        if drawn.is_some() && drawn != self.recipe.drawn { self.change(|recipe| recipe.drawn = drawn); }
    }

    pub fn key(&mut self, input: &KeyInput<'_>) -> Answer {
        match input.key {
            Key::Escape => return Answer::Close,
            Key::Enter => return Answer::Save { repaint: false },
            Key::Char if input.primary() && input.text.eq_ignore_ascii_case("z") => return self.act(Back, (0.0, 0.0), true, Instant::now()),
            _ => {}
        }
        let old = self.name.text().to_owned();
        self.name.key(input);
        self.named |= old != self.name.text();
        self.redraw = true;
        Answer::Stay
    }

    // ---- The blob ----

    /// Let the blob go on to `now`.
    pub fn feel(&mut self, now: Instant) {
        self.jiggle.beat = self.living.beat(now);
        if let Some((since, by)) = self.tug {
            let part = now.saturating_duration_since(since).as_secs_f32() / TUG.as_secs_f32();
            if part < 1.0 && self.hand.is_none() { let far = |v: i32| (v as f32 * part) as i32; self.jiggle.held = Some(((0, 0), (far(by.0), far(by.1)))); } else { self.tug = None; }
        }
        if self.tug.is_none() { self.jiggle.held = self.hand; }
        self.jiggle.feel(now, &self.drawing, &self.view, std::iter::empty());
        self.living.calm = if self.jiggle.busy() || self.tug.is_some() { 1 } else { living::CALM };
    }
    /// Bring the blob's picture up to date. Returns the parts of the window that changed.
    pub fn show(&mut self) -> Result<Vec<Clip>, String> { self.screen.follow(&self.drawing, Vec::new(), &self.view) }
    pub fn moving(&self) -> &[Clip] { self.screen.moving() }
    /// How long until the next frame of a tug, or of a wobble.
    pub fn wake(&self, now: Instant) -> Option<Duration> { self.jiggle.wake(now).or(self.tug.map(|_| Duration::ZERO)) }
    pub fn go_on(&mut self, now: Instant) -> Option<Clip> { self.jiggle.go_on(now, &self.view).filter(|r| !r.is_empty()) }
    /// Make all of it again, after a frame that the graphics card refused.
    pub fn start_over(&mut self, lost: bool) {
        self.screen = self.screen.again();
        self.living.start_over(lost);
        (self.face, self.starts, self.patterns) = Default::default();
    }
    /// Have all ready that the next frame copies.
    pub fn prepare(&mut self, theme: &Theme) -> Result<(), String> {
        let level = self.view.level();
        self.living.far = (self.view.n() < BLOCK || level > 0).then_some(level);
        let kinds: Vec<living::Kind> = self.screen.kinds().chain(self.jiggle.kinds()).collect();
        self.living.keep(&kinds, false);
        self.screen.prepare(&mut self.living, &self.view, |_| false)?;
        self.living.pace(self.screen.kinds());
        self.jiggle.prepare(&mut self.living)?;
        if self.stale || self.face.is_none() { self.paint_face(theme)?; self.stale = false; }
        Ok(())
    }

    // ---- What does not move ----

    fn paint_face(&mut self, theme: &Theme) -> Result<(), String> {
        let s = self.scale;
        let surface = |w: i32, h: i32| Surface::new((w * s).max(1) as usize, (h * s).max(1) as usize, libgfx::surface::Format::BGRX).map_err(|e| format!("maker surface: {e}"));
        let back = theme.group.back;
        let radius = theme.radius.max(6);
        let mut face = match self.face.take() { Some(face) => face, None => surface(self.inner.w, self.inner.h)? };
        // The pictures of what there is to start from never change, and those of the patterns once a hand is up again.
        let cell = self.place(Start(0)).map_or(1, |r| r.w);
        if self.starts.is_none() {
            let mut starts = surface(cell * 14, cell)?;
            starts.batch(|fb| {
                fb.clear(back);
                for i in 0..recipe::FIRST { still(fb, recipe::first(i), Rect::new(i as i32 * cell, 0, cell, cell), radius, s); }
                still(fb, Recipe::new("", [recipe::hex(0xE9EBF2), [255; 3]], [0, 2, 2, 2, 0, 0, 0, 0, 0, 2, 0, 2, 0]), Rect::new(12 * cell, 0, cell, cell), radius, s);
                let mut tile = Recipe::new("", TILE.map(recipe::hex), [0, 1, 0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 0]);
                tile.drawn = first_tile(tile.colors);
                still(fb, tile, Rect::new(13 * cell, 0, cell, cell), radius, s);
            });
            self.starts = Some(starts);
        }
        if let Some(first) = self.place(Pattern(0)).filter(|_| self.before.is_none() && self.patterns.as_ref().is_none_or(|(of, _)| *of != self.recipe)) {
            let mut row = surface(first.w * 9, first.h)?;
            row.batch(|fb| {
                fb.clear(back);
                for i in 0..9 { still(fb, self.recipe.clone().with(Knob::Pattern, i).with(Knob::Extra, 0).with(Knob::Size, self.recipe.get(Knob::Size).min(1)), Rect::new(i32::from(i) * first.w, 0, first.w, first.h), radius, s); }
            });
            self.patterns = Some((self.recipe.clone(), row));
        }
        let (ox, oy) = (self.inner.x, self.inner.y);
        let on = |r: Rect| Rect::new(r.x - ox, r.y - oy, r.w, r.h);
        let device = |r: Rect| Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
        face.batch(|fb| {
            fb.clear(back);
            text::draw_text_medium_at(fb, TITLE.as_bytes(), 0, 0, theme.text.title, theme.text_primary, theme);
            for (part, r) in &self.parts {
                let (part, r) = (*part, on(*r));
                let (over, down) = (self.over == Some(part), self.held == Some(part));
                let chosen = self.is_chosen(part);
                let edge = if over { theme.text_primary } else { theme.border };
                // A picture on a button, with a ring round the chosen one.
                let ring = |fb: &mut Surface| {
                    let r = device(r);
                    if chosen { frame(fb, r, radius * s, 3 * s, theme.accent); } else if over { frame(fb, r, radius * s, s, theme.text_primary); }
                };
                let button = |fb: &mut Surface, picture: usize| {
                    let (d, ground) = (device(r), if chosen { theme.accent } else if over { theme.widget_bg_hover } else { theme.widget_bg });
                    libgfx::smooth::rounded_rect(fb, d.x, d.y, d.w, d.h, radius * s, ground);
                    let side = r.w.min(r.h) * 5 / 8;
                    icon(fb, picture, Rect::new(r.x + (r.w - side) / 2, r.y + (r.h - side) / 2, side, side), if chosen { theme.text_active } else { theme.text_primary });
                };
                let color = |fb: &mut Surface, c: [u8; 3]| {
                    let d = device(r);
                    let by = if chosen { 3 * s } else { s };
                    libgfx::smooth::rounded_rect(fb, d.x, d.y, d.w, d.h, radius * s, if chosen { theme.accent } else { edge });
                    libgfx::smooth::rounded_rect(fb, d.x + by, d.y + by, d.w - 2 * by, d.h - 2 * by, (radius * s - by).max(1), Color::rgb(c[0], c[1], c[2]));
                };
                match part {
                    Start(_) | Blank | Tile => {
                        let i = match part { Start(i) => i as i32, Blank => 12, _ => 13 };
                        if let Some(starts) = &self.starts { libgfx::blit::blit_parts(fb, starts, &[(clip(device(r)), (i * cell * s, 0))], 1); }
                        ring(fb);
                        if part == Tile { let side = r.w * 2 / 5; icon(fb, 0, Rect::new(r.right() - side - 4, r.y + 4, side, side), theme.text_primary); }
                    }
                    Pattern(i) => { if let Some((_, row)) = &self.patterns { libgfx::blit::blit_parts(fb, row, &[(clip(device(r)), (i32::from(i) * r.w * s, 0))], 1); } ring(fb); }
                    Well(i) => color(fb, self.recipe.colors[i]),
                    Swatch(i) => color(fb, recipe::hex(COLORS[i])),
                    Hue => { let d = device(r); for x in 0..d.w { let c = node::hsv_to_rgb((x * 359 / d.w.max(1)) as u16, 205, 245); shapes::fill_rect(fb, d.x + x, d.y, 1, d.h, Color::rgb(c[0], c[1], c[2])); } }
                    Slide(i) => self.paint_slide(fb, i, r, (over, down), theme),
                    Way(i) => button(fb, 38 + usize::from(i)),
                    Extra(i) => button(fb, 42 + usize::from(i)),
                    Pen(i) => button(fb, PENS[i].0),
                    Sound => {
                        draw_button(fb, r, SOUNDS[usize::from(self.recipe.get(Knob::Sound))], Kind::Plain, ButtonState { hovered: over, pressed: down, focused: false, enabled: true }, theme);
                        let side = r.h * 5 / 8;
                        icon(fb, 46, Rect::new(r.x + 12, r.y + (r.h - side) / 2, side, side), theme.text_primary);
                    }
                    Draw => if let Some(tile) = &self.recipe.drawn { paint_tile(fb, tile, device(r)); },
                    Blob => { let d = device(r); shapes::fill_rect(fb, d.x, d.y, d.w, d.h, theme.border); }
                    Back | Surprise | Like | Cancel | Delete | Repaint | Save => {
                        let kind = match part { Save | Surprise => Kind::Default, Delete => Kind::Destructive, _ => Kind::Plain };
                        draw_button(fb, r, &part.name(), kind, ButtonState { hovered: over, pressed: down, focused: false, enabled: part != Back || !self.past.is_empty() }, theme);
                    }
                }
            }
        });
        face.wait().map_err(|e| format!("maker: {e}"))?;
        self.face = Some(face);
        Ok(())
    }
    fn is_chosen(&self, part: Part) -> bool {
        let get = |knob| self.recipe.get(knob);
        match part {
            Start(i) => self.recipe.is_like(&recipe::first(i)), Tile => self.recipe.drawn.is_some(), Well(i) => self.color == i,
            Swatch(i) => recipe::hex(COLORS[i]) == if self.recipe.drawn.is_some() { self.ink } else { self.recipe.colors[self.color] },
            Pattern(i) => get(Knob::Pattern) == i, Way(i) => get(Knob::Way) == i, Extra(i) => get(Knob::Extra) == i, Pen(i) => self.pen == i, _ => false,
        }
    }
    /// A control with steps: its icon, its name, and a dot for each step, up to a large one where it is.
    fn paint_slide(&self, fb: &mut Surface, i: usize, r: Rect, (over, down): (bool, bool), theme: &Theme) {
        let ((knob, picture, name), s) = (SLIDES[i], self.scale);
        let side = 22.min(r.h);
        icon(fb, picture, Rect::new(r.x, r.y + (r.h - side) / 2, side, side), theme.text_primary);
        text::draw_in(fb, name, &Rect::new(r.x + side + 5, r.y, NAMED - KNOB - side - 5, r.h), text::Align::Left, theme.text.body, theme.text_primary, theme);
        let (from, wide, middle) = (r.x + NAMED, r.w - NAMED - KNOB, r.y + r.h / 2);
        let (at, last) = (i32::from(self.recipe.get(knob)), i32::from(knob.steps() - 1));
        let x = |step: i32| from + wide * step / last;
        let bar = |fb: &mut Surface, to: i32, c: Color| libgfx::smooth::rounded_rect(fb, (from - 3) * s, (middle - 3) * s, (to - from + 6) * s, 6 * s, 3 * s, c);
        bar(fb, x(last), theme.border);
        bar(fb, x(at), theme.accent);
        for step in 0..=last { let d = 6 * s; libgfx::smooth::disc(fb, x(step) * s - d / 2, middle * s - d / 2, d, if step <= at { theme.text_active } else { theme.text_secondary }); }
        let d = if down { 2 * KNOB } else if over { 2 * KNOB - 2 } else { 2 * KNOB - 4 } * s;
        libgfx::smooth::disc(fb, x(at) * s - d / 2, middle * s - d / 2, d, theme.accent);
        libgfx::smooth::disc(fb, x(at) * s - d / 4, middle * s - d / 4, d / 2, theme.text_active);
    }

    /// Draw a part of the window, for which all is prepared.
    pub fn draw(&mut self, fb: &mut Surface, part: Option<Clip>, accent: Color, theme: &Theme) {
        draw_backdrop(fb, self.window, theme);
        draw_panel(fb, self.panel, theme);
        let s = self.scale;
        if let Some(face) = &self.face { libgfx::blit::blit(fb, face, self.inner.x * s, self.inner.y * s); }
        self.name.draw(fb, theme);
        self.draw_stage(fb, part, accent);
    }
    /// The part of the window that shows the blob, and nothing beside it.
    pub fn stage(&self) -> Clip { self.view.window }
    /// Whether all that does not move is drawn, so that the blob can go on alone.
    pub fn is_retained(&self) -> bool { self.face.is_some() }
    /// Draw the blob, or a part of it.
    pub fn draw_stage(&mut self, fb: &mut Surface, part: Option<Clip>, accent: Color) {
        let (view, living, jiggle) = (&self.view, &self.living, &self.jiggle);
        fb.push_clip(view.window);
        self.screen.draw(fb, part.unwrap_or(view.window), view, living, |_, _, _, _| false, |fb, region, origin| jiggle.draw(fb, region, origin));
        jiggle.draw_drops(fb, view, Instant::now(), |owner| if owner == OWN { accent } else { Color::rgb(0, 0, 0) });
        fb.pop_clip();
    }
    /// The maker, `maker`, and each of its parts, `maker-` and what it is, in device pixels. The value of a slider is its step.
    pub fn nodes(&self) -> Vec<Node> {
        let node = |key: String, parent: &str, role: Role, name: String, r: Rect, value: libjson::Value, chosen: bool| Node {
            key, parent: Some(parent.into()), role, name, value, bounds: [r.x, r.y, r.w, r.h].map(|v| i64::from(v * self.scale)), clip: [r.x, r.y, r.w, r.h].map(|v| i64::from(v * self.scale)),
            flags: if chosen { vec![Flag::Enabled, Flag::Visible, Flag::Selected] } else { vec![Flag::Enabled, Flag::Visible] },
        };
        let mut nodes = vec![node("maker".into(), "root", Role::Dialog, TITLE.into(), self.panel, libjson::json!({"steps": self.past.len()}), false)];
        nodes.extend(self.parts.iter().map(|(part, r)| {
            let value = match part { Slide(i) => libjson::json!(self.recipe.get(SLIDES[*i].0)), Sound => libjson::json!(SOUNDS[usize::from(self.recipe.get(Knob::Sound))]), _ => libjson::Value::Null };
            node(format!("maker-{}", part.key()), "maker", Role::Button, part.name(), *r, value, self.is_chosen(*part))
        }));
        nodes.push(node("maker-name".into(), "maker", Role::Textfield, "Name".into(), self.name.rect, libjson::json!(self.name.text()), self.name.is_focused()));
        nodes
    }
}
/// How much of a slider its icon and its name take, with half of the knob, and that half.
const NAMED: i32 = 94;
const KNOB: i32 = 14;

fn clip(r: Rect) -> Clip { Clip::new(r.x, r.y, r.w, r.h) }
/// A ring of that width inside a rectangle with round corners, on a picture whose own corners are as round.
fn frame(fb: &mut Surface, r: Rect, radius: i32, wide: i32, color: Color) {
    for part in living::rounded(r.w, r.h, radius) {
        let (y, inner) = (part.y, living::rounded(r.w - 2 * wide, r.h - 2 * wide, (radius - wide).max(0)));
        if part.h > 1 {
            for (x, w) in [(0, wide), (r.w - wide, wide)] { shapes::fill_rect(fb, r.x + x, r.y + y, w, part.h, color); }
            continue;
        }
        let row = y - wide;
        let hole = inner.iter().find(|r| row >= r.y && row < r.y + r.h).map(|r| (r.x + wide, r.w));
        match hole {
            Some((x, w)) => for (from, to) in [(part.x, x), (x + w, part.x + part.w)] { if to > from { shapes::fill_rect(fb, r.x + from, r.y + y, to - from, 1, color); } },
            None => shapes::fill_rect(fb, r.x + part.x, r.y + y, part.w, 1, color),
        }
    }
}
/// A texture as it looks at one moment, in a box with round corners in logical units, on a surface.
pub fn still(fb: &mut Surface, recipe: Recipe, r: Rect, radius: i32, s: i32) {
    let material = brew::material(recipe);
    let mut at = material.clone().moment(40);
    let mut fills = Fills::default();
    for part in living::rounded(r.w, r.h, radius) {
        for y in part.y..part.y + part.h {
            let (mut x, end) = (part.x, part.x + part.w);
            while x < end {
                let (from, level) = (x, at(x, y));
                while x < end && at(x, y) == level { x += 1; }
                fills.add(fb, Clip::new((r.x + from) * s, (r.y + y) * s, (x - from) * s, s), material.shade(level, [0; 3]));
            }
        }
    }
    fills.draw(fb);
}
/// The tile that somebody draws, with what lies round it when it repeats, which is paler.
fn paint_tile(fb: &mut Surface, tile: &Drawn, r: Rect) {
    let k = (r.w.min(r.h) / SHOWN).max(1);
    let wrap = |v: i32| (v - ROUND).rem_euclid(SIDE as i32) as usize;
    let outside = |v: i32| v < ROUND || v >= ROUND + SIDE as i32;
    let left = r.x + (r.w - k * SHOWN) / 2;
    let mut fills = Fills::default();
    for y in 0..SHOWN {
        let shade = |x: i32| { let c = tile.color(wrap(x), wrap(y)); if outside(x) || outside(y) { c.map(|v| ((u16::from(v) + 2 * 236) / 3) as u8) } else { c } };
        let mut x = 0;
        while x < SHOWN {
            let (from, c) = (x, shade(x));
            while x < SHOWN && shade(x) == c { x += 1; }
            fills.add(fb, Clip::new(left + from * k, r.y + y * k, (x - from) * k, k), c);
        }
    }
    fills.draw(fb);
}
/// The tile after a tool went along a path on it. What leaves it on one side comes in on the other.
fn pen(tile: &Drawn, (tool, _, width): (usize, &str, i32), points: &[Point], ink: [u8; 3]) -> Option<Drawn> {
    let side = SIDE as i32;
    let mut pixels: Vec<[u8; 3]> = tile.cells.iter().map(|cell| tile.colors[usize::from(*cell)]).collect();
    if tool == super::FILL {
        let at = |(x, y): Point| (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
        let first = *points.first()?;
        let old = pixels[at(first)];
        if old == ink { return Some(tile.clone()); }
        let mut open = vec![first];
        while let Some((x, y)) = open.pop() {
            if std::mem::replace(&mut pixels[at((x, y))], ink) == ink { continue; }
            open.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)].into_iter().map(|(x, y)| (x.rem_euclid(side), y.rem_euclid(side))).filter(|p| pixels[at(*p)] == old));
        }
        return Drawn::new(&pixels);
    }
    let mut drawing = Drawing::on_paper(&Canvas::from_pixels(SIDE, SIDE, &pixels.concat())?);
    let points: Vec<Point> = if points.len() == 1 { vec![points[0], points[0]] } else { points.to_vec() };
    // As many tiles round this one as the path can cross.
    let reach = |k: fn(&Point) -> i32| { let (low, high) = points.iter().map(k).fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v), b.max(v))); let far = if tool == CIRCLE { high - low + 1 } else { width }; ((-high - far).div_euclid(side)..=(side - low + far).div_euclid(side)).take(12) };
    let mut gesture = 0;
    for (i, j) in reach(|p| p.0).flat_map(|i| reach(|p| p.1).map(move |j| (i, j))) {
        let moved: Vec<Point> = points.iter().map(|p| (p.0 + i * side, p.1 + j * side)).collect();
        gesture += 1;
        for op in collab::stroke(tool, width, if tool == LINE { Style::Outline } else { Style::Filled }, Paint::plain(ink), &moved) { drawing.act_alone(&op.of(gesture)); }
    }
    let part = drawing.part(Area::new(0, 0, side, side));
    Drawn::new(&part.pixels().chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>())
}
