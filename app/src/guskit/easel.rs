//! What a template is drawn with (`super::templates`): the shapes, the lines, and the letters of Gus Kit, at places
//! that go with the size of the view.
//!
//! A recipe draws on a stage of 1000 by 600. The stage stretches over the part of the drawing that the view shows at true
//! size, whatever that measures. A thing with a form of its own, as a rocket, stands at a place of the stage (`at`) and
//! grows evenly with that, by as much as its narrower side does, so that a wheel stays round and nothing is cut off.
//!
//! All that a recipe draws becomes the operations that a hand with the tools would send, so each of its shapes, lines,
//! and words can be taken with Select. A session sends these as it does any others, and one Undo takes all of them back.
//! The ground alone is the paper's own color, everywhere, for it lies under every place where somebody means the paper, and
//! all of a background is pressed onto the paper, and goes as one picture (`press`).
use super::{canvas::{shape::{self, CIRCLE, POLYGON}, textures::{self, Paint}, Color, Point}, collab, letters::{Cast, Glyphs, Setting}, scene::Drawing, text::Faces};
use libcollab::wire::{self, Area, DrawOp, Look};

/// The stage's width and height.
pub const STAGE: (f32, f32) = (1000.0, 600.0);
/// A place on the stage, or from the middle of a thing that stands on it.
pub type Spot = (i32, i32);

/// Where what is drawn next goes: its middle on the drawing, how much larger it is there each way, and its turn in
/// degrees.
#[derive(Clone, Copy)]
struct Place { at: (f32, f32), by: (f32, f32), turn: i32 }

pub struct Easel<'a> {
    area: Area,
    /// How much larger a thing is on the drawing than on the stage.
    even: f32,
    place: Place,
    /// The line round every area, while there is one: how wide it is, and its color.
    pen: Option<(i32, Paint)>,
    faces: &'a Faces,
    /// What of a background is on the drawing already (`stars`). `ops` come on it.
    under: Option<Drawing>,
    ops: Vec<DrawOp>,
}
impl<'a> Easel<'a> {
    pub fn new(area: Area, faces: &'a Faces) -> Self {
        let by = (area.w as f32 / STAGE.0, area.h as f32 / STAGE.1);
        Self { area, even: by.0.min(by.1), place: Place { at: (area.x as f32, area.y as f32), by, turn: 0 }, pen: None, faces, under: None, ops: Vec::new() }
    }
    pub fn into_ops(mut self) -> Vec<DrawOp> {
        if self.under.is_some() { self.press(); }
        self.ops
    }

    // ---- Where ----

    /// What comes next is placed on the stage itself.
    pub fn stage(&mut self) -> &mut Self {
        let area = self.area;
        self.place = Place { at: (area.x as f32, area.y as f32), by: (area.w as f32 / STAGE.0, area.h as f32 / STAGE.1), turn: 0 };
        self
    }
    /// What comes next is a part of a thing whose middle stands there on the stage, `percent` of its size.
    pub fn at(&mut self, x: i32, y: i32, percent: i32) -> &mut Self {
        let at = self.stage().exact((x as f32, y as f32));
        let size = self.even * percent as f32 / 100.0;
        self.place = Place { at, by: (size, size), turn: 0 };
        self
    }
    /// The thing is turned, clockwise.
    pub fn turn(&mut self, degrees: i32) -> &mut Self { self.place.turn = degrees; self }
    /// The thing looks the other way.
    pub fn flip(&mut self) -> &mut Self { self.place.by.0 = -self.place.by.0; self }

    /// A part of the thing, drawn from a place on it and turned there.
    pub fn on(&mut self, (x, y): Spot, degrees: i32, part: impl FnOnce(&mut Self)) -> &mut Self {
        let whole = self.place;
        let turn = whole.turn + if whole.by.0 < 0.0 { -degrees } else { degrees };
        self.place = Place { at: self.exact((x as f32, y as f32)), turn, ..whole };
        part(self);
        self.place = whole;
        self
    }

    fn exact(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let Place { at, by, turn } = self.place;
        let (sin, cos) = (turn as f32).to_radians().sin_cos();
        let (x, y) = (x * by.0, y * by.1);
        (at.0 + x * cos - y * sin, at.1 + x * sin + y * cos)
    }
    fn spot(&self, at: (f32, f32)) -> Point { let (x, y) = self.exact(at); (x.round() as i32, y.round() as i32) }
    fn spots(&self, points: &[Spot]) -> Vec<Point> { points.iter().map(|&(x, y)| self.spot((x as f32, y as f32))).collect() }
    /// A length on the canvas, of at least one pixel.
    fn long(&self, length: i32) -> i32 { ((length as f32 * self.place.by.0.abs().min(self.place.by.1)).round() as i32).max(1) }

    // ---- What ----

    /// Every area from now on has a line round it, until `no_pen`.
    pub fn pen(&mut self, width: i32, color: u32) -> &mut Self { self.pen = Some((width, plain(color))); self }
    pub fn no_pen(&mut self) -> &mut Self { self.pen = None; self }

    /// An area between corners.
    pub fn area(&mut self, corners: &[Spot], paint: Paint) -> &mut Self { let points = self.spots(corners); self.filled(POLYGON, &points, paint) }
    /// An area with a round outline that goes through the points.
    pub fn blob(&mut self, points: &[Spot], paint: Paint) -> &mut Self { let points = self.bent(points, true); self.filled(POLYGON, &points, paint) }
    pub fn rect(&mut self, (x0, y0): Spot, (x1, y1): Spot, paint: Paint) -> &mut Self { self.area(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], paint) }
    pub fn disc(&mut self, (x, y): Spot, r: i32, paint: Paint) -> &mut Self {
        let (x, y) = self.spot((x as f32, y as f32));
        let r = self.long(r);
        self.filled(CIRCLE, &[(x, y), (x + r, y)], paint)
    }
    pub fn oval(&mut self, (x, y): Spot, (across, down): Spot, paint: Paint) -> &mut Self { let points = self.arc((x, y), (across, down), (0, 360)); self.filled(POLYGON, &points, paint) }
    /// The land, or the water, below a line of hills from the left edge of the stage to the right one.
    pub fn land(&mut self, hills: &[Spot], paint: Paint) -> &mut Self {
        let mut points = self.bent(hills, false);
        points.extend(self.spots(&[(1010, 610), (-10, 610)]));
        self.filled(POLYGON, &points, paint)
    }
    /// All of the paper.
    pub fn ground(&mut self, paint: Paint) -> &mut Self {
        self.ops.push(DrawOp::Fill { gesture: 0, at: (self.area.x, self.area.y), paint: paint.into() });
        self
    }
    /// The stars that the paper's night has in a part of the stage, as they show on what is drawn there so far, which becomes a
    /// background. `light` says how much of theirs, of 256, they have at a place. Where nothing is drawn the paper shows them by
    /// itself: painted there, they would stay when somebody gives the paper another color.
    pub fn stars(&mut self, (from, to): (Spot, Spot), light: impl Fn(Spot) -> i32) -> &mut Self {
        let area = self.stage().area;
        let (from, to) = (self.spot((from.0 as f32, from.1 as f32)), self.spot((to.0 as f32, to.1 as f32)));
        let by = self.place.by;
        let on = |at: i32, from: i32, by: f32| ((at - from) as f32 / by) as i32;
        let so_far = self.so_far();
        let paper = so_far.base();
        let dots: Vec<DrawOp> = textures::starlit(from, to).into_iter().filter_map(|(x, y)| {
            let back = so_far.part(Area::new(x, y, 1, 1)).color(0, 0);
            if back == paper.fill(x, y) { return None; }
            let lit = textures::night((x, y), 0, back, light((on(x, area.x, by.0), on(y, area.y, by.1))));
            (lit != back).then(|| dot((x, y), lit))
        }).collect();
        self.ops.extend(dots);
        self
    }
    /// All that is drawn so far becomes a part of the paper, as a background that Select does not take. In a session it is
    /// there all at once: nobody can take a piece of it while the rest comes, and what others draw meanwhile lies on it.
    pub fn press(&mut self) -> &mut Self {
        self.ops = collab::whole(self.so_far());
        self.under = None;
        self
    }
    /// All that is drawn so far.
    fn so_far(&mut self) -> &mut Drawing {
        let drawing = self.under.get_or_insert_default();
        for op in self.ops.drain(..) { drawing.act_alone(&op); }
        drawing
    }
    /// A line from corner to corner.
    pub fn line(&mut self, points: &[Spot], width: i32, paint: Paint) -> &mut Self { let points = self.spots(points); self.drawn(&points, width, paint) }
    /// A round line through the points.
    pub fn curve(&mut self, points: &[Spot], width: i32, paint: Paint) -> &mut Self { let points = self.bent(points, false); self.drawn(&points, width, paint) }
    /// A round line through the points and back to the first.
    pub fn closed(&mut self, points: &[Spot], width: i32, paint: Paint) -> &mut Self {
        let mut points = self.bent(points, true);
        points.extend(points.first().copied());
        self.drawn(&points, width, paint)
    }
    /// Dashes across such a line, `width` wide, as long as the gaps between them.
    pub fn dashes(&mut self, points: &[Spot], (long, width): (i32, i32), paint: Paint) -> &mut Self {
        let (path, half) = (self.bent(points, true), self.long(width) as f32 / 2.0);
        let next = |i: usize| path[(i + 1) % path.len()];
        let lengths: Vec<f32> = path.iter().enumerate().map(|(i, &p)| shape::distance(p, next(i)) as f32).collect();
        // A whole number of them goes round.
        let whole: f32 = lengths.iter().sum();
        let count = (whole / self.long(long) as f32 / 2.0).round().max(1.0) * 2.0;
        let at = |along: f32| {
            let (mut i, mut rest) = (0, along.rem_euclid(whole));
            while rest > lengths[i] && i + 1 < path.len() { rest -= lengths[i]; i += 1; }
            let (a, b, part) = (path[i], next(i), rest / lengths[i].max(1.0));
            (a.0 as f32 + (b.0 - a.0) as f32 * part, a.1 as f32 + (b.1 - a.1) as f32 * part)
        };
        // The points on both sides of the line, that far along it. Which way it goes there is measured over a stretch:
        // between two points a few whole pixels apart it would be far off at the ends of a wide dash.
        let sides = |along: f32| {
            let ((x, y), a, b) = (at(along), at(along - half / 3.0), at(along + half / 3.0));
            let length = (b.0 - a.0).hypot(b.1 - a.1).max(1.0);
            let (dx, dy) = ((b.0 - a.0) / length * half, (b.1 - a.1) / length * half);
            [((x - dy).round() as i32, (y + dx).round() as i32), ((x + dy).round() as i32, (y - dx).round() as i32)]
        };
        for i in 0..count as i32 / 2 {
            let [a, b, c, d] = [0, 1, 2, 3].map(|part| sides((i * 6 + part) as f32 * whole / count / 3.0));
            self.shape(POLYGON, &[a[0], b[0], c[0], d[0], d[1], c[1], b[1], a[1]], Look { width: 1, line: None, inside: Some(paint.into()), edge: None });
        }
        self
    }
    /// A part of an oval's outline, from one angle to another: 0 is right of its middle, and 90 below it.
    pub fn bow(&mut self, middle: Spot, radii: Spot, degrees: Spot, width: i32, paint: Paint) -> &mut Self { let points = self.arc(middle, radii, degrees); self.drawn(&points, width, paint) }
    /// An arm, a leg, or a stalk: a round line with the pen's line on both sides of it.
    pub fn limb(&mut self, points: &[Spot], width: i32, paint: Paint) -> &mut Self {
        let edge = self.pen.map(|(edge, ink)| (wide((self.long(width + 2 * edge) - self.long(width) + 1) / 2), ink.into()));
        let points = self.bent(points, false);
        self.lined(&points, width, paint, edge)
    }
    /// Words with their middle there, in a font by its place in the panel, `size` high.
    pub fn words(&mut self, words: &str, (x, y): Spot, font: usize, size: i32, paint: Paint) -> &mut Self {
        let fonts = self.faces.first(font);
        if fonts.is_empty() { return self; }
        let mut size = self.long(size).max(6);
        // The pixel font's em is eight pixels, and only a whole number of them is sharp.
        if font == PIXEL { size = (size / 8).max(1) * 8; }
        let chars: Vec<char> = words.chars().collect();
        let cast = Cast::new(&chars, &fonts, size, Glyphs::new());
        let setting = Setting::new(&cast, i32::MAX / 128);
        let (x, y) = self.spot((x as f32, y as f32));
        let at = (x - setting.width / 2, y - setting.height / 2);
        if let Some(ink) = setting.draw(&cast, at, usize::MAX) { self.ops.extend(ink.ops(paint)); }
        self
    }

    // ---- How ----

    /// The points of a round line through some, in the way of Catmull and Rom.
    fn bent(&self, points: &[Spot], closed: bool) -> Vec<Point> {
        const STEPS: usize = 10;
        let n = points.len();
        if n < 3 { return self.spots(points); }
        let at = |i: isize| {
            let i = if closed { i.rem_euclid(n as isize) } else { i.clamp(0, n as isize - 1) } as usize;
            (points[i].0 as f32, points[i].1 as f32)
        };
        let mut all = Vec::new();
        for i in 0..if closed { n } else { n - 1 } as isize {
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            for step in 0..STEPS {
                let t = step as f32 / STEPS as f32;
                let on = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
                all.push(self.spot((on(a.0, b.0, c.0, d.0), on(a.1, b.1, c.1, d.1))));
            }
        }
        if !closed { all.push(self.spot(at(n as isize - 1))); }
        all.dedup();
        all
    }
    fn arc(&self, (x, y): Spot, (across, down): Spot, (from, to): (i32, i32)) -> Vec<Point> {
        let steps = ((to - from).abs() / 6).max(2);
        (0..=steps).map(|i| {
            let (sin, cos) = (from as f32 + (to - from) as f32 * i as f32 / steps as f32).to_radians().sin_cos();
            self.spot((x as f32 + across as f32 * cos, y as f32 + down as f32 * sin))
        }).collect()
    }
    fn filled(&mut self, tool: usize, points: &[Point], paint: Paint) -> &mut Self {
        let (width, line) = self.pen.map_or((1, None), |(width, ink)| (wide(self.long(width)), Some(ink.into())));
        self.shape(tool, points, Look { width, line, inside: Some(paint.into()), edge: None });
        self
    }
    fn drawn(&mut self, points: &[Point], width: i32, paint: Paint) -> &mut Self { self.lined(points, width, paint, None) }
    fn lined(&mut self, points: &[Point], width: i32, paint: Paint, edge: Option<(u8, wire::Paint)>) -> &mut Self {
        // As with the tools: a thinner line shows nothing of a texture.
        let width = wide(self.long(width).max(if paint.is_plain() { 1 } else { 5 }));
        self.ops.push(DrawOp::Stroke { gesture: 0, part: 0, tool: BRUSH, look: Look { width, line: Some(paint.into()), inside: None, edge }, points: points.into() });
        self
    }
    fn shape(&mut self, tool: usize, points: &[Point], look: Look) { self.ops.push(DrawOp::Shape { gesture: 0, tool: tool as u8, look, points: points.into() }); }
}
/// One pixel of the drawing, on a stage of any size.
fn dot(at: Point, color: Color) -> DrawOp {
    DrawOp::Stroke { gesture: 0, part: 0, tool: BRUSH, look: Look { width: 1, line: Some(Paint::plain(color).into()), inside: None, edge: None }, points: [at, at].into() }
}
const BRUSH: u8 = 1;
/// A width as an operation has it.
fn wide(width: i32) -> u8 { width.clamp(1, 255) as u8 }
/// The place of the pixel font in the panel.
pub const PIXEL: usize = 11;
/// A color as it is written, red first.
pub fn plain(color: u32) -> Paint { of(0, color) }
/// A texture by its number, in a color.
pub fn of(texture: u8, color: u32) -> Paint { let [_, r, g, b] = color.to_be_bytes(); Paint { texture, color: [r, g, b] } }

#[cfg(test)]
mod tests {
    use super::{*, super::{canvas::{shape::Style, Canvas}, templates::TEMPLATES}};

    /// Fill on the sky of a background takes all of it, with the stars in it, and leaves the land and what stands in the sky.
    /// The eraser shows the picture again, also for somebody who joins.
    #[test]
    fn a_background_is_filled_as_one_and_comes_back_where_it_is_erased() {
        let faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        let (area, pink) = (Area::new(-40, 15, 1020, 548), Paint::plain([240, 60, 160]));
        let spot = |(x, y): Spot| (area.x + x * area.w / 1000, area.y + y * area.h / 600);
        // Where to press, what gets the paint, and what does not.
        // The last one is on paper in a shade of that sky.
        let all: [(&str, Spot, &[Spot], &[Spot]); 5] = [
            // All of the sky on the stage, up to its corners and with the dark lane in the faint band, and none of the hills.
            ("Saturn Night", (560, 480), &[(300, 500), (700, 520), (500, 300), (900, 480), (4, 4), (996, 4), (331, 231)], &[(500, 590), (790, 180), (500, 566)]),
            ("Saturn Night", (300, 60), &[(560, 480), (4, 4), (996, 4), (331, 231)], &[(500, 590), (790, 180), (500, 566)]),
            ("Mars", (480, 60), &[(330, 200), (600, 90), (900, 40), (60, 60), (440, 230)], &[(196, 118), (768, 92), (600, 330), (500, 560), (100, 500)]),
            ("Mars", (500, 520), &[(420, 560), (380, 470)], &[(480, 60), (600, 330)]),
            ("Mars", (480, 60), &[(330, 200), (600, 90), (900, 40), (60, 60), (440, 230)], &[(196, 118), (768, 92), (600, 330), (500, 560), (100, 500)]),
        ];
        for (n, (name, press, with, without)) in all.into_iter().enumerate() {
            let mut drawing = Drawing::default();
            for op in TEMPLATES.iter().find(|t| t.name == name).unwrap().ops(area, &faces) { drawing.act_alone(&op); }
            let (x, y) = spot((440, 230));
            let shade = drawing.part(Area::new(x, y, 1, 1)).color(0, 0);
            if n == 4 { drawing.act_alone(&DrawOp::Fill { gesture: 0, at: (-90_000, 7), paint: Paint::plain(shade).into() }); }
            let before = drawing.part(area);
            let color = |canvas: &Canvas, at: Spot| { let (x, y) = spot(at); canvas.color((x - area.x) as usize, (y - area.y) as usize) };
            drawing.act_alone(&DrawOp::Fill { gesture: 0, at: spot(press), paint: pink.into() });
            let filled = drawing.part(area);
            for at in with { assert_eq!(color(&filled, *at), pink.color, "{name} at {at:?}"); }
            for at in without { assert_eq!(color(&filled, *at), color(&before, *at), "{name} at {at:?}"); }
            let mut opened = Drawing::from_bytes(&drawing.to_bytes()).expect("its own bytes");
            assert!(opened.state() == drawing.state());
            for y in (0..=area.h + 40).step_by(40) {
                let points = [(area.x - 20, area.y + y), (area.x + area.w + 20, area.y + y)];
                for op in collab::stroke(6, 50, Style::Outline, pink, &points) { drawing.act_alone(&op); opened.act_alone(&op); }
            }
            assert!(drawing.part(area).same(&before) && opened.state() == drawing.state());
        }
    }
    /// Also the largest window gets a background, though that takes much memory for its few bytes.
    #[test]
    fn a_background_is_laid_down_in_the_largest_window() {
        let faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        let mars = TEMPLATES.iter().find(|t| t.name == "Mars").unwrap();
        let mut drawing = Drawing::default();
        for op in mars.ops(Area::new(0, 0, 4096, 4096), &faces) { drawing.act_alone(&op); }
        assert!(drawing.pixels() > 50_000_000, "{}", drawing.pixels());
    }
    /// Another paper takes along what goes over into the old one, and nothing farther in that only has its color: the middle of
    /// the sun on Mars is as white as white paper.
    #[test]
    fn a_background_keeps_what_has_the_paper_s_color_farther_in() {
        let faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        let area = Area::new(0, 0, 1000, 600);
        let mut drawing = Drawing::default();
        for op in TEMPLATES.iter().find(|t| t.name == "Mars").unwrap().ops(area, &faces) { drawing.act_alone(&op); }
        let before = drawing.part(area);
        let sun = drawing.part(Area::new(196, 118, 1, 1)).color(0, 0);
        assert!(sun.iter().all(|c| *c > 247), "{sun:?}");
        for color in [[255; 3], [20, 40, 220], sun, [0; 3]] {
            drawing.act_alone(&DrawOp::Fill { gesture: 0, at: (-90_000, 7), paint: Paint::plain(color).into() });
            assert!(drawing.base().color == color && drawing.part(area).same(&before), "{color:?}");
        }
        for op in collab::stroke(6, 50, Style::Outline, Paint::plain([0; 3]), &[(100, 118), (300, 118)]) { drawing.act_alone(&op); }
        assert!(drawing.part(area).same(&before));
    }
    /// On a stage of any size a star has the pixels that it has on the paper, and none is painted beside what is drawn.
    #[test]
    fn stars_show_pixel_by_pixel_on_what_is_drawn_and_nowhere_else() {
        let faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        let (night, back, plain_paper) = (of(textures::NIGHT, 0x05060E), [40, 20, 60], [240, 190, 210]);
        for (w, h) in [(700, 420), (2000, 1200)] {
            let mut e = Easel::new(Area::new(-90, 33, w, h), &faces);
            e.ground(night).rect((300, 100), (700, 500), Paint::plain(back)).stars(((0, 0), (1000, 600)), |_| textures::FULL).press();
            let mut drawing = Drawing::default();
            for op in e.into_ops() { drawing.act_alone(&op); }
            let all = Area::new(-90, 33, w, h);
            let on_night = drawing.part(all);
            drawing.act_alone(&DrawOp::Fill { gesture: 0, at: (-90_000, 7), paint: Paint::plain(plain_paper).into() });
            let on_plain = drawing.part(all);
            for y in 0..h { for x in 0..w {
                let (at, i) = ((x - 90, y + 33), (x as usize, y as usize));
                let picture = (w * 3 / 10 + 2..w * 7 / 10 - 2).contains(&x) && (h / 6 + 2..h * 5 / 6 - 2).contains(&y);
                let beside = !(w * 3 / 10 - 2..w * 7 / 10 + 3).contains(&x) || !(h / 6 - 2..h * 5 / 6 + 3).contains(&y);
                if picture {
                    let star = textures::night(at, 0, back, textures::FULL);
                    assert_eq!([on_night.color(i.0, i.1), on_plain.color(i.0, i.1)], [star; 2], "{at:?} of {w} by {h}");
                } else if beside {
                    assert_eq!([on_night.color(i.0, i.1), on_plain.color(i.0, i.1)], [night.fill(at.0, at.1), plain_paper], "{at:?} of {w} by {h}");
                }
            } }
        }
    }
}
