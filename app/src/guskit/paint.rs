//! Retained picker and canvas painting for Gus Kit.
//!
//! The chrome's colours, radii, hairlines, and type sizes are read from the look: bwm's `Look`
//! (`super::chrome`) for the chrome's tones, accent, border line, and type, and the toolkit's
//! `Theme` for its tab strip's tones, radii, and label size. The toolkit draws the tool and size
//! buttons, the popovers' panels, and the tooltip (`super::panel`); the wells, the hue and
//! saturation picker, and the swatches are Gus Kit's own, from the same values.
//!
//! The drawing itself is on the screen that `super::screen` keeps. What is being drawn goes over it there, and the marks,
//! the pointers, and the arrows over that, in the window's own pixels, as large at every zoom.
use super::{
    canvas::{brew, materials, shape::Style, textures::Paint}, chrome, cursors::{overlap, LABEL_SIZE}, draw_label, libgfx, living::{self, Fills, Kind},
    jiggle::OWN, label_width, layout::{LINES, RIM, SIZES}, node, panel::{self, Chosen, Well}, scene::Thing, select, shapes, stroke::Stroke, union, view::{View, BLOCK}, App, CachedFont, Clip, Color, MenuBar, Point, Rect, Surface, Theme,
    text::{Face, PAD}, ttf_font::{draw_text, text_width}, ERASER,
};

use super::maker::Maker;
use libcollab::wire::Area;

impl App {
    pub(super) fn color(&self) -> [u8; 3] { self.selected_color.unwrap_or_else(|| node::hsv_to_rgb(self.hue, self.sat, self.val)) }
    /// What the tools paint with now.
    pub(super) fn paint(&self) -> Paint { let color = if brew::is_own(self.texture) { self.key } else { self.color() }; Paint { texture: self.texture, color } }
    /// The texture that the well shows: the one the tools paint with, or while that is a color the one chosen last.
    pub(super) fn texture(&self) -> Paint { let (texture, key) = if self.texture == 0 { self.last } else { (self.texture, self.key) }; Paint { texture, color: if brew::is_own(texture) { key } else { self.color() } } }
    /// The tool in use, how wide its line is, and the style of its shapes. A texture shows on a line of
    /// some width alone, so a thinner one is as wide as the smallest size, and until somebody chooses a
    /// style, a shape is an outline in a plain color and filled with a texture.
    pub(super) fn chosen(&self) -> Chosen {
        let textured = self.texture != 0;
        // While something is selected, the palette shows its size and its style.
        if let Some(thing) = self.selected().and_then(|id| self.shown(id)) {
            return Chosen { tool: self.tool, of: thing.tool().unwrap_or(super::SELECT), width: thing.look().width.into(), style: select::style(thing), textured };
        }
        let (tool, width) = (self.tool, self.widths[self.tool]);
        let style = self.styles[tool].unwrap_or(if textured { Style::Filled } else { Style::Outline });
        let chosen = Chosen { tool, of: tool, width, style, textured };
        if textured && tool != 6 && chosen.has_width() { Chosen { width: width.max(LINES[0]), ..chosen } } else { chosen }
    }
    /// The user's own stroke through `points`, with the tool, width, style, and color chosen now. The eraser bares the paper.
    pub(super) fn stroke_of<'a>(&self, points: &'a [Point]) -> Stroke<'a> {
        let Chosen { tool, width, style, .. } = self.chosen();
        Stroke { tool, width, style, paint: if tool == ERASER { self.canvas().base() } else { self.paint() }, points }
    }
    /// The points of what the user draws now: a stroke, a shape, or a polygon.
    pub(super) fn drawing(&self) -> Option<&[Point]> { self.stroke.as_deref().or_else(|| self.polygon.as_ref().map(|p| p.points())) }
    /// The part of the window that the user's own stroke, polygon, or text in progress takes.
    pub(super) fn stroke_bounds(&self) -> Option<Clip> {
        let (view, s) = (&self.view, self.view.scale);
        let stroke = self.drawing().and_then(|points| self.stroke_of(points).bounds()).map(|r| view.damage(r));
        // A polygon's corners have marks round them, and a text has a frame.
        let marks = self.polygon.iter().flat_map(|p| p.points()).map(|&p| { let ((x, y), r) = (view.spot(p), (MARK + 1) * s); Clip::new(x - r, y - r, 2 * r + 1, 2 * r + 1) });
        let text = self.text_bounds();
        stroke.into_iter().chain(marks).chain(text).reduce(union).map(|r| overlap(r, view.window)).filter(|r| !r.is_empty())
    }
    /// The part of the window that the text that is being written takes, with its frame.
    pub(super) fn text_bounds(&self) -> Option<Clip> { self.text.as_ref().map(|text| self.view.damage(text.bounds(self.view.units(PAD + 2)))) }
    pub(super) fn stroke_points(&self) -> usize { self.stroke.as_ref().map_or(0, Vec::len) }
    /// What a stroke that had `from` points and only went on since then changed in the window: `None` for
    /// a shape, which changes as a whole.
    pub(super) fn grown(&self, from: usize) -> Option<Clip> {
        let points = self.stroke.as_ref().filter(|points| (1..=points.len()).contains(&from))?;
        let stroke = self.stroke_of(&points[from - 1..]);
        if stroke.freehand() { stroke.bounds().map(|r| self.view.damage(r)) } else { None }
    }
    /// Mark the corners of the user's polygon: the first one lights up when a click would close it.
    fn draw_corners(&self, fb: &mut Surface, accent: Color) {
        let Some(polygon) = &self.polygon else { return };
        let s = self.view.scale;
        for (i, &corner) in polygon.corners().iter().enumerate().rev() {
            let (x, y) = self.view.spot(corner);
            let (mut disc, white) = (|r: i32, color| libgfx::smooth::disc(fb, x - r * s, y - r * s, (2 * r + 1) * s, color), Color::rgb(255, 255, 255));
            match i {
                0 if polygon.closes() => { disc(MARK, white); disc(MARK - 1, accent); disc(3, white); }
                0 => { disc(5, white); disc(4, accent); disc(2, white); }
                _ => { disc(3, white); disc(2, accent); }
            }
        }
    }
    /// The part of the window that the selected thing's box, its handles, and the marks on its points take.
    pub(super) fn marks_bounds(&self) -> Option<Clip> {
        let (thing, frame) = self.in_frame()?;
        let r = (select::HANDLE + 2) * self.view.scale;
        let points = thing.points().unwrap_or_default().into_iter().map(|p| self.view.spot(p)).map(|(x, y)| Clip::new(x - r, y - r, 2 * r + 1, 2 * r + 1));
        let all = points.fold(Clip::new(frame.x - r, frame.y - r, frame.w + 2 * r, frame.h + 2 * r), union);
        Some(overlap(all, self.view.window))
    }
    /// The selected thing as the window shows it, and its box in the window.
    pub(super) fn in_frame(&self) -> Option<(&Thing, Area)> {
        let thing = self.shown(self.selected()?)?;
        Some((thing, select::frame(thing, &self.view)))
    }
    /// Draw the box round the selected thing, its handles, and the marks on its points. Each lies between a dark and a
    /// white edge, to show on any color, and is as large at every zoom.
    fn draw_selection(&self, fb: &mut Surface, accent: Color) {
        let Some((thing, f)) = self.in_frame() else { return };
        let s = self.view.scale;
        let (dark, white) = (Color::rgb(40, 40, 40), Color::rgb(255, 255, 255));
        for (by, wide, color) in [(s, 3 * s, white), (0, s, accent)] {
            // As much of it as the window can show: the box of something large goes far beyond that.
            let (r, w) = (Clip::new(f.x - by, f.y - by, f.w + 2 * by, f.h + 2 * by), self.view.window);
            let sides = [Clip::new(r.x, r.y, r.w, wide), Clip::new(r.x, r.y + r.h - wide, r.w, wide), Clip::new(r.x, r.y + wide, wide, r.h - 2 * wide), Clip::new(r.x + r.w - wide, r.y + wide, wide, r.h - 2 * wide)];
            for r in sides.into_iter().map(|r| overlap(r, w)).filter(|r| !r.is_empty()) { shapes::fill_rect(fb, r.x, r.y, r.w, r.h, color); }
        }
        let grip = self.select.grip();
        let mut mark = |(x, y): Point, reach: i32, round: bool, held: bool| {
            for (by, color) in [(0, dark), (1, white), (if held { 5 } else { 3 }, accent)] {
                let r = reach - by;
                let (left, top, side) = (x - r * s, y - r * s, (2 * r + 1) * s);
                if round { libgfx::smooth::disc(fb, left, top, side, color); } else { libgfx::smooth::rounded_rect(fb, left, top, side, side, (4 - by / 2).max(1) * s, color); }
            }
        };
        let near = |(x, y): Point| { let (w, r) = (self.view.window, 2 * select::HANDLE * s); x >= w.x - r && y >= w.y - r && x <= w.x + w.w + r && y <= w.y + w.h + r };
        for (at, of) in select::handles(thing, f, s, self.select.sets).into_iter().filter(|(at, _)| near(*at)) { mark(at, select::HANDLE, false, grip == Some(of)); }
        for (i, at) in thing.points().unwrap_or_default().into_iter().map(|p| self.view.spot(p)).enumerate().filter(|(_, at)| near(*at)) { mark(at, select::POINT, true, grip == Some(select::Grip::Point(i))); }
    }
    /// Draw what shows that a text is being written: the frame round it, what is selected, and the caret.
    fn draw_text_marks(&self, fb: &mut Surface, accent: Color) {
        let Some(text) = &self.text else { return };
        let (view, s) = (&self.view, self.view.scale);
        for r in text.selected() { let r = overlap(view.part(r), view.window); if !r.is_empty() { shapes::shade(fb, r.x, r.y, r.w, r.h, accent, 96); } }
        // Each line lies between two white ones, to show on any color.
        let f = view.part(text.frame(view.units(PAD)));
        // It gives a little when a letter lands.
        let f = Clip { y: f.y + self.hold.jolt() * view.scale, ..f };
        let white = Color::rgb(255, 255, 255);
        for (by, color) in [(s, white), (-s, white), (0, accent)] {
            let r = Clip::new(f.x - by, f.y - by, f.w + 2 * by, f.h + 2 * by);
            for r in [Clip::new(r.x, r.y, r.w, s), Clip::new(r.x, r.y + r.h - s, r.w, s), Clip::new(r.x, r.y, s, r.h), Clip::new(r.x + r.w - s, r.y, s, r.h)] {
                shapes::fill_rect(fb, r.x, r.y, r.w, r.h, color);
            }
        }
        if let Some(c) = text.caret() {
            let r = view.part(c);
            shapes::fill_rect(fb, r.x - s, r.y, r.w + 2 * s, r.h, white);
            shapes::fill_rect(fb, r.x, r.y, r.w.max(s), r.h, Color::rgb(0, 0, 0));
        }
    }
    /// The strokes in progress: the others', and then the user's own.
    fn strokes(&self) -> impl Iterator<Item = Stroke<'_>> { self.cursors.strokes(self.canvas().base()).chain(self.drawing().map(|points| self.stroke_of(points))) }
    /// The parts of the window that change by themselves: what moves on the drawing, in the strokes in
    /// progress, and among the open textures.
    pub(super) fn moving(&self) -> Vec<Clip> {
        let strokes = self.strokes().filter(|s| kind(s.paint).is_some()).filter_map(|s| s.bounds()).map(|r| self.view.damage(r));
        if let Some(maker) = &self.maker { return maker.moving().to_vec(); }
        let swatches = self.panel.shows(Well::Texture).then(|| self.swatches().filter(|(_, paint, _)| kind(*paint).is_some()).map(|(_, _, r)| clip(r)));
        self.screen.moving().iter().copied().chain(strokes).chain(swatches.into_iter().flatten()).filter(|r| !r.is_empty()).collect()
    }
    /// The swatches among the open textures, with their numbers and their places: the built-in ones, in the color chosen, and those on this page that
    /// people made.
    fn swatches(&self) -> impl Iterator<Item = (usize, Paint, Rect)> + '_ {
        let own = self.panel.own().iter().map(|(paint, _)| *paint).zip(self.layout.own).enumerate().map(|(i, (paint, r))| (panel::OWN + i, paint, r));
        self.layout.textures.into_iter().enumerate().map(|(i, r)| (i, Paint { texture: i as u8 + 1, color: self.color() }, r)).chain(own)
    }
    /// Have the pictures ready that this frame copies: of what moves on the drawing, and of what the strokes in progress
    /// and the open textures paint with; and the shapes in progress themselves.
    fn prepare(&mut self) -> Result<(), String> {
        let (level, s) = (self.view.level(), self.layout.scale);
        // What shows smaller than it is has more than one of its pixels in each of the window's.
        self.living.far = (self.view.n() < BLOCK || level > 0).then_some(level);
        let texels = |view: &View, r: Clip| { let a = view.texels(r); Clip::new(a.x, a.y, a.w, a.h) };
        let strokes: Vec<(Kind, Clip)> = self.strokes().filter_map(|stroke| Some((kind(stroke.paint)?, texels(&self.view, self.view.damage(stroke.bounds()?))))).collect();
        // A swatch shows a material as it is round the canvas's first pixel, and the well, which shows a texture at all times
        // and stands still, is as large.
        let (well, swatch) = (self.layout.texture_well, self.layout.textures[0]);
        let swatch = Clip::new(0, 0, well.w.max(swatch.w) / s + 1, well.h.max(swatch.h) / s + 1);
        let shown = self.panel.shows(Well::Texture).then(|| self.swatches()).into_iter().flatten();
        let swatches: Vec<Kind> = shown.filter_map(|(_, paint, _)| kind(paint)).chain(kind(self.texture())).collect();
        let all: Vec<Kind> = self.screen.kinds().chain(self.jiggle.kinds()).chain(strokes.iter().map(|(kind, _)| *kind)).chain(swatches.iter().copied()).collect();
        self.living.keep(&all, self.view.moves());
        self.screen.prepare(&mut self.living, &self.view, |kind| self.slosh.flows(kind, level))?;
        self.slosh.prepare(&mut self.living, &self.screen, &self.view)?;
        let mut moving: Vec<Kind> = self.screen.kinds().chain(strokes.iter().map(|(kind, _)| *kind)).collect();
        if self.panel.shows(Well::Texture) { moving.extend(&swatches); }
        for (kind, part) in strokes { self.living.prepare_texels(kind, &[part])?; }
        for kind in swatches { self.living.prepare(kind, &[swatch], s, false)?; }
        let mut progress = std::mem::take(&mut self.progress);
        let ready = progress.prepare(self.strokes(), texels(&self.view, self.view.window), level);
        self.progress = progress;
        ready?;
        self.living.pace(moving.into_iter());
        self.jiggle.prepare(&mut self.living)
    }
}
/// How far a mark on a polygon's corner reaches, in logical units.
const MARK: i32 = 7;
/// The kind of a paint that moves.
pub(super) fn kind(paint: Paint) -> Option<Kind> {
    let material = paint.material();
    (material != 0).then(|| (material, materials::dye(material, paint.color), (0, 0)))
}
/// How much of the panel lies over a well that is dim, of 255.
const DIM: u8 = 184;
/// The color that a texture's swatch lies on, which its smooth corners show.
fn ground(paint: Paint) -> [u8; 3] { if paint.material() == 0 { paint.color } else { paint.color() } }
/// A rectangle with round corners that shows a texture, pixel for pixel as the image would.
fn textured(fb: &mut Surface, app: &App, r: Rect, radius: i32, paint: Paint, s: i32) {
    let parts = living::rounded(r.w / s, r.h / s, radius / s);
    match kind(paint) {
        Some(kind) => app.living.draw(fb, kind, &parts, (r.x, r.y), s),
        None => {
            let mut fills = Fills::default();
            // A part of the night that has stars of each kind.
            let (x, y) = if paint.goes_far() { (101, 4051) } else { (0, 0) };
            for part in parts { living::pattern(fb, &mut fills, (paint, 0), Clip { x: part.x + x, y: part.y + y, ..part }, (r.x - x * s, r.y - y * s), s); }
            fills.draw(fb);
        }
    }
}

/// The pictures of the textures that do not move, for the list of them, side by side: a frame of what moves there copies them.
pub struct Grains { color: [u8; 3], surface: Surface }
impl Grains {
    fn new(app: &App, size: Rect, s: i32) -> Result<Self, String> {
        let (w, h) = (size.w / s + 1, size.h / s + 1);
        let mut surface = Surface::new((w * s) as usize * app.layout.textures.len(), (h * s) as usize, libgfx::surface::Format::BGRX).map_err(|e| format!("texture list: {e}"))?;
        surface.batch(|fb| for i in 0..app.layout.textures.len() as i32 {
            let paint = Paint { texture: i as u8 + 1, color: app.color() };
            if kind(paint).is_some() { continue; }
            // A part of the night that has stars of each kind.
            let (x, y) = if paint.goes_far() { (101, 4051) } else { (0, 0) };
            let mut fills = Fills::default();
            living::pattern(fb, &mut fills, (paint, 0), Clip::new(x, y, w, h), ((i * w - x) * s, -y * s), s);
            fills.draw(fb);
        });
        Ok(Self { color: app.color(), surface })
    }
    /// Draw one in a box with round corners.
    fn draw(&self, fb: &mut Surface, i: usize, count: usize, r: Rect, radius: i32, s: i32) {
        let left = (self.surface.width() / count * i) as i32;
        let parts: Vec<_> = living::rounded(r.w / s, r.h / s, radius / s).into_iter().map(|p| (Clip::new(r.x + p.x * s, r.y + p.y * s, p.w * s, p.h * s), (left + p.x * s, p.y * s))).collect();
        libgfx::blit::blit_parts(fb, &self.surface, &parts, 1);
    }
}

/// A font's name, written in it, in the middle of `r`.
fn draw_name(fb: &mut Surface, face: &Face, r: Rect, color: Color) { draw_word(fb, face, face.name, r, r.h * 5 / 8, color); }
/// A word in the middle of `r`, in letters of `size` device pixels or as much smaller as fit.
fn draw_word(fb: &mut Surface, face: &Face, word: &str, r: Rect, size: i32, color: Color) {
    let (mut font, room) = (face.drawn.borrow_mut(), r.w * 9 / 10);
    let wide = text_width(&mut font, word, size as f32).max(1);
    let size = if wide > room { (size * room / wide).max(1) } else { size } as f32;
    let (wide, m) = (text_width(&mut font, word, size), font.metrics(size));
    // The capitals' middle, which is higher than that of the whole line.
    let baseline = r.y + r.h / 2 + (size * 0.35) as i32;
    fb.push_clip(clip(r));
    draw_text(fb, &mut font, word, r.x + (r.w - wide) / 2, baseline - m.ascender as i32, size, color);
    fb.pop_clip();
}

fn rgb(c: [u8; 3]) -> Color { Color::rgb(c[0], c[1], c[2]) }
fn clip(r: Rect) -> Clip { Clip::new(r.x, r.y, r.w, r.h) }

/// A rounded box `line` pixels inside a hairline of `edge`.
fn framed(fb: &mut Surface, r: Rect, radius: i32, line: i32, fill: Color, edge: Color) {
    libgfx::smooth::rounded_rect(fb, r.x, r.y, r.w, r.h, radius, edge);
    libgfx::smooth::rounded_rect(fb, r.x + line, r.y + line, r.w - 2 * line, r.h - 2 * line, (radius - line).max(0), fill);
}

/// The parts of the square with one color each, for a hue. At twice the scale there are no more of them, for four times the
/// pixels.
fn square(l: &super::layout::Layout, hue: u16, mut part: impl FnMut(Rect, [u8; 3])) {
    let r = l.sv;
    let mut y = 0;
    while y < r.h {
        let val = l.sv_at(r.x, r.y + y).1;
        let h = (y..r.h).take_while(|y| l.sv_at(r.x, r.y + y).1 == val).count() as i32;
        let row: Vec<[u8; 3]> = (0..r.w).map(|x| node::hsv_to_rgb(hue, l.sv_at(r.x + x, r.y).0, val)).collect();
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            part(Rect::new(r.x + x, r.y + y, run.len() as i32, h), run[0]);
            x += run.len() as i32;
        }
        y += h;
    }
}

/// A round knob in `color` that fills the square `r`: a white ring, dark outside, that shows on
/// any colour.
fn knob(fb: &mut Surface, r: Rect, unit: i32, color: [u8; 3]) {
    for (inset, c) in [(0, [40, 40, 40]), (unit, [255; 3]), (3 * unit, color)] {
        libgfx::smooth::disc(fb, r.x + inset, r.y + inset, r.w - 2 * inset, rgb(c));
    }
}

pub(super) fn render(fb: &mut Surface, app: &mut App, menu: &MenuBar, font: &mut Option<CachedFont>, _font_size: f32) -> Result<(), String> {
    let l = app.layout;
    let theme = Theme::active();
    let look = chrome();
    let s = l.scale;
    let line = l.line;
    let radius = theme.launcher.row_radius * s;
    let small = theme.launcher.inner_radius * s;
    let label = theme.strip.text_size;
    let side = rgb(look.focused.title_bottom);
    let edge = rgb(look.focused.border);
    let accent = rgb(look.accent);
    let (strong, quiet) = (rgb(look.focused.title_text), theme.strip.text);
    // Input acknowledgments wait for this frame. Retain the hue-dependent picker
    // on the GPU so unchanged input redraws only copy its pixels, and make it only when it shows:
    // a thing taken in hand brings its own hue, and the drag would wait for a picker that nobody sees.
    if app.panel.shows(Well::Color) && app.palette.as_ref().is_none_or(|(hue, surface)| *hue != app.hue || surface.width() != l.palette.w as usize || surface.height() != l.palette.h as usize) {
        let mut palette = Surface::new(l.palette.w as usize, l.palette.h as usize, libgfx::surface::Format::BGRX)
            .map_err(|e| format!("picker surface: {e}"))?;
        palette.batch(|fb| {
            fb.clear(theme.group.back);
            for x in 0..l.hue.w { let c = node::hsv_to_rgb(l.hue_at(l.hue.x + x), 255, 255); shapes::fill_rect(fb, x, l.hue.y - l.palette.y, 1, l.hue.h, rgb(c)); }
            square(&l, app.hue, |r, color| shapes::fill_rect(fb, r.x - l.palette.x, r.y - l.palette.y, r.w, r.h, rgb(color)));
        });
        palette.wait().map_err(|e| format!("picker rendering: {e}"))?;
        app.palette = Some((app.hue, palette));
    }
    if app.panel.shows(Well::Texture) && app.grains.as_ref().is_none_or(|grains| grains.color != app.color()) { app.grains = Some(Grains::new(app, l.textures[0], s)?); }
    // While the maker is open, the drawing stands still, and the graphics card has its memory for the blob.
    app.living.rest(app.maker.is_some());
    app.prepare()?;
    // The maker lies over all of it, so it is out of the app while the rest is drawn.
    let mut maker = app.maker.take();
    let ready = maker.as_mut().map_or(Ok(()), |maker| maker.prepare(theme));
    if let Err(why) = ready { app.maker = maker; return Err(why); }
    let color = app.color();
    // The palette's controls change only with a choice: retain them, as the picker is, so a
    // frame copies them once rather than drawing each button again.
    let c = l.controls();
    let chosen = app.chosen();
    let key = app.panel.controls(chosen, app.paint(), app.texture());
    if app.controls.as_ref().is_none_or(|(k, surface)| *k != key || surface.width() != c.w as usize || surface.height() != c.h as usize) {
        let mut surface = Surface::new(c.w as usize, c.h as usize, libgfx::surface::Format::BGRX)
            .map_err(|e| format!("palette surface: {e}"))?;
        let at = |r: Rect| Rect::new(r.x - c.x, r.y - c.y, r.w, r.h);
        surface.batch(|fb| {
            fb.clear(side);
            let sizes = match key.letters {
                Some((_, size)) => format!("Letters, {}", SIZES[size]),
                None if chosen.has_width() => format!("Size {}", chosen.width),
                None => "Size".into(),
            };
            let styles = if chosen.has_styles() { "Shape" } else { "" };
            for (r, text) in [(l.tools_header, "Tools"), (l.sizes_header, &sizes), (l.colors_header, "Color"), (l.textures_header, "Texture"), (l.styles_header, styles)] {
                let r = at(r);
                draw_label(fb, font.as_mut(), label, text, r.x, clip(r), quiet);
            }
            // The two sides of one control, and the one that is on is lit.
            let sides = l.paints.map(at);
            let r = Rect::new(sides[0].x, sides[0].y, sides[1].right() - sides[0].x, sides[0].h).inset(-RIM * s);
            framed(fb, r, radius, line, theme.group.back, edge);
            app.draw_controls(fb, theme);
            for ((r, word), on) in sides.into_iter().zip(["Color", "Texture"]).zip([!chosen.textured, chosen.textured]) {
                let wide = label_width(font.as_mut(), label, s, word);
                draw_label(fb, font.as_mut(), label, word, r.x + (r.w - wide) / 2, clip(r), if on { theme.text_active } else { strong });
            }
            // What makes no difference to the paint is dim, and can be pressed as well: its edge then lights up as the other's does.
            let dim = |fb: &mut Surface, r: Rect, well| {
                let by = if key.well(well) == (false, false) { 0 } else { line };
                let r = r.inset(by);
                shapes::shade_rounded(fb, r.x, r.y, r.w, r.h, radius - by, [0; 4], side, DIM);
            };
            let edge = |well| match key.well(well) { (true, _) => accent, (_, true) => strong, _ => edge };
            framed(fb, at(l.well), radius, line, rgb(color), edge(Well::Color));
            if !app.paint().takes_color() { dim(fb, at(l.well), Well::Color); }
            if let Some((face, _)) = key.letters {
                let r = at(l.letters_well);
                framed(fb, r, radius, line, theme.group.back, edge(Well::Letters));
                if let Some(face) = app.faces.list().get(face) { draw_name(fb, face, r, strong); }
            }
            let r = at(l.texture_well);
            framed(fb, r, radius, line, rgb(ground(app.texture())), edge(Well::Texture));
            textured(fb, app, r.inset(line), radius - line, app.texture(), s);
            if !chosen.textured { dim(fb, r, Well::Texture); }
        });
        surface.wait().map_err(|e| format!("palette rendering: {e}"))?;
        app.controls = Some((key, surface));
    }
    // The frame's parts: the damage of what happened, or more than one when something moves.
    let mut frames: Vec<Option<Clip>> = std::mem::take(&mut app.living.frames).into_iter().map(Some).collect();
    if frames.is_empty() { frames.push(app.damage); }
    let mut screen = std::mem::take(&mut app.screen);
    fb.batch(|fb| for damage in frames {
    if let Some(damage) = damage { fb.push_clip(damage); }
    // What moves in the maker changes nothing round it.
    let inside = |maker: &&mut Maker| maker.is_retained() && damage.is_some_and(|d| { let p = maker.stage(); d.x >= p.x && d.y >= p.y && d.x + d.w <= p.x + p.w && d.y + d.h <= p.y + p.h });
    if let Some(maker) = maker.as_mut().filter(inside) { maker.draw_stage(fb, damage, accent); fb.pop_clip(); continue; }
    let seen = |r: Rect| damage.is_none_or(|d| !overlap(clip(r), d).is_empty());
    // The image sits on the chrome's empty-content backdrop; the palette continues the title bar.
    fb.clear(rgb(look.empty_content));
    let r = l.sidebar;
    shapes::fill_rect(fb, r.x, r.y, r.w - line, fb.height() as i32 - r.y, side);
    libgfx::blit::blit(fb, &app.controls.as_ref().expect("palette rendered above").1, c.x, c.y);
    shapes::fill_rect(fb, r.x + r.w - line, r.y, line, fb.height() as i32 - r.y, edge);
    // The drawing goes on past the view, to whose edges it reaches without a border.
    screen.draw(fb, damage.unwrap_or(app.view.window), &app.view, &app.living, |fb, kind, parts, origin| app.slosh.draw(fb, kind, parts, origin), |fb, region, origin| {
        app.jiggle.draw(fb, region, origin);
        app.progress.draw(fb, &app.living, app.strokes(), region, origin, app.view.level());
    });
    fb.push_clip(app.view.window);
    app.jiggle.draw_drops(fb, &app.view, std::time::Instant::now(), |owner| if owner == OWN { accent } else { rgb(app.cursors.color(owner)) });
    app.draw_selection(fb, accent);
    app.hold.dents.draw(fb);
    app.draw_text_marks(fb, accent);
    app.draw_corners(fb, accent);
    app.draw_way_back(fb, accent);
    app.draw_filter_sign(fb, theme);
    let seen_now = app.seen(app.canvas());
    let under = |(x, y): Point| seen_now.part_from(app.view.texels(Clip::new(app.view.spot((x, y)).0, app.view.spot((x, y)).1, 32 * s, 32 * s)), app.view.level());
    app.cursors.draw(fb, &app.hold.rack, under, |fb, name, x, row, color| { draw_label(fb, font.as_mut(), LABEL_SIZE, name, x, row, color); });
    app.hold.own.draw(fb, &app.hold.rack);
    fb.pop_clip();
    let r = Rect::new(l.view.x, l.view.y - line, l.view.w, line);
    shapes::fill_rect(fb, r.x, r.y, r.w, r.h, edge);
    if seen(l.people) { app.draw_people(fb, theme); }
    if l.layers.w > 0 && seen(l.layers) { app.draw_layers(fb, theme); }
    // The tabs name the drawings, and the row below says what last happened to the one in front, with the zoom at its end.
    if seen(l.tabs) { app.draw_tabs(fb, theme); }
    shapes::fill_rect(fb, l.view.x, l.tabs.bottom(), l.view.w, r.y - l.tabs.bottom(), side);
    if seen(l.status) { app.draw_status(fb, theme); }
    if seen(l.zoom_control()) { app.draw_zoom(fb, font.as_mut(), theme, (strong, quiet)); }
    if app.panel.is_open() { app.draw_popover(fb, theme); }
    // One of the swatches: a rounded box round what `fill` draws in it, and the chosen one inside a
    // ring, clear of it.
    let swatch = |fb: &mut Surface, r: Rect, c: [u8; 3], (chosen, over): (bool, bool), fill: &dyn Fn(&mut Surface, Rect)| {
        let edge = if over { strong } else { edge };
        let inner = if chosen {
            let by = (l.grid.gap * s / 2).max(line);
            framed(fb, Rect::new(r.x - by, r.y - by, r.w + 2 * by, r.h + 2 * by), small + by, by, theme.group.back, accent);
            r.inset(line)
        } else { r };
        framed(fb, inner, small, line, rgb(c), edge);
        fill(fb, inner.inset(line));
    };
    if app.panel.shows(Well::Texture) {
        let over = app.panel.over();
        for (i, paint, r) in app.swatches().filter(|(_, _, r)| seen(*r)) {
            let chosen = if i < panel::OWN { paint.texture == app.texture } else { paint == app.paint() };
            swatch(fb, r, ground(paint), (chosen, over == Some(i)), &|fb, r| match app.grains.as_ref().filter(|_| i < panel::OWN && kind(paint).is_none()) {
                Some(grains) => grains.draw(fb, i, l.textures.len(), r, small - line, s),
                None => textured(fb, app, r, small - line, paint, s),
            });
        }
        app.draw_list(fb, font.as_mut(), theme, quiet, &seen);
    }
    if app.panel.shows(Well::Letters) {
        let marks = |i: usize, chosen: usize, r: Rect| (i == chosen, r, app.panel.over());
        for (i, (face, r)) in app.faces.list().iter().zip(l.fonts).enumerate().filter(|(_, (_, r))| seen(*r)) {
            let (chosen, r, over) = marks(i, app.font, r);
            swatch(fb, r, [255; 3], (chosen, over == Some(i)), &|fb, r| draw_name(fb, face, r, Color::rgb(0, 0, 0)));
        }
        // Each size is a letter of the font chosen, the larger the larger, as far as the button is.
        for (i, r) in l.letters.into_iter().enumerate().filter(|(_, r)| seen(*r)) {
            let (chosen, r, over) = marks(i, app.letters, r);
            let size = (12 + 3 * i as i32) * s;
            swatch(fb, r, [255; 3], (chosen, over == Some(l.fonts.len() + i)), &|fb, r| if let Some(face) = app.faces.list().get(app.font) { draw_word(fb, face, "A", r, size, Color::rgb(0, 0, 0)); });
        }
    }
    if app.panel.shows(Well::Color) {
        libgfx::blit::blit(fb, &app.palette.as_ref().expect("picker rendered above").1, l.palette.x, l.palette.y);
        // A knob marks the hue on the bar, and one the shade in the square.
        knob(fb, l.hue_knob(app.hue), s, node::hsv_to_rgb(app.hue, 255, 255));
        knob(fb, l.shade_knob(app.sat, app.val), s, color);
        framed(fb, l.preview, small, line, rgb(color), edge);
        for (r, text) in [(l.presets_label, "Swatches"), (l.recent_label, "Recent")] {
            draw_label(fb, font.as_mut(), label, text, r.x, clip(r), quiet);
        }
        let swatches = l.presets.iter().enumerate().map(|(i, r)| (*r, node::preset(i))).chain(l.recent.iter().copied().zip(app.recent));
        for (i, (r, c)) in swatches.enumerate() { swatch(fb, r, c, (color == c, app.panel.over() == Some(i)), &|_, _| {}); }
    }
    // The dot that the line leaves, as large as on the drawing at this zoom, on a card with the paper's color.
    if app.panel.sizing(chosen) && seen(l.size_card) {
        let (r, width, paint) = (l.size_card, chosen.width, app.paint());
        let paper = ground(app.canvas().base());
        framed(fb, r, radius, line, rgb(paper), edge);
        let (d, color) = (app.view.long(width).max(1), if app.tool == ERASER { paper } else { ground(paint) });
        let dot = |fb: &mut Surface, d: i32, color| libgfx::smooth::disc(fb, r.x + (r.w - d) / 2, r.y + (r.h - d) / 2, d, color);
        fb.push_clip(clip(r.inset(line)));
        // One that is nearly as the paper has a hairline round it.
        if color.iter().zip(paper).all(|(&a, b)| a.abs_diff(b) < 32) { dot(fb, d + 2 * line, edge); }
        dot(fb, d, rgb(color));
        fb.pop_clip();
    }
    app.draw_tooltip(fb, theme);

    menu.draw(fb, theme);
    if let Some(picker) = &app.picker { picker.draw(fb, theme); }
    if let Some(maker) = &mut maker { maker.draw(fb, damage, accent, theme); }
    app.draw_modal(fb, theme);
    if damage.is_some() { fb.pop_clip(); }
    });
    (app.screen, app.maker) = (screen, maker);
    app.select.marked = app.marks_bounds();
    Ok(())
}
