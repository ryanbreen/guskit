//! A text on its way into the drawing: what is typed, where it stands, and how it looks there. It
//! becomes part of the drawing in one step, as the operations `ops` gives; until then `on` gives
//! the drawing with those very operations done, so what shows is what will be drawn.
//!
//! One that is on the drawing keeps its words, its font, and its size, so it can be written on (`Text::open`), and its
//! letters can be set in lines of another length or in another size (`Setter`), where this machine has the font.
use super::{canvas::{textures::Paint, Point}, layout::SIZES, letters::{self, Cast, Glyphs, Ink, Setting}, scene::{Drawing, Thing}, ttf_font::{CachedFont, Font}, union, Clip};
use libbui::{shortcut::standard, Key, KeyInput};
use libcollab::wire::{Area, Change, DrawOp, Id, Words, BEFORE, MAX_LETTERS, MAX_ROOM};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// The fonts a text can have, where Breenix keeps its fonts: some for every day, and some for fun.
const FONTS: [(&str, &str); 12] = [
    ("Poppins", "Poppins-Regular.ttf"),
    ("Bangers", "Bangers-Regular.ttf"),
    ("Merriweather", "Merriweather-Regular.ttf"),
    ("Chewy", "Chewy-Regular.ttf"),
    ("Playfair Display", "PlayfairDisplay-Regular.ttf"),
    ("Rubik Bubbles", "RubikBubbles-Regular.ttf"),
    ("Ubuntu Mono", "UbuntuMono-Regular.ttf"),
    ("Schoolbell", "Schoolbell-Regular.ttf"),
    ("Permanent Marker", "PermanentMarker-Regular.ttf"),
    ("Creepster", "Creepster-Regular.ttf"),
    ("Rubik Wet Paint", "RubikWetPaint-Regular.ttf"),
    ("Press Start 2P", "PressStart2P-Regular.ttf"),
];
/// The most bytes of letters that one text sends: a session's queue holds twice as many.
pub const SENT: usize = 512 << 10;
/// How many edits Command Z takes back.
const EDITS: usize = 100;
/// What the frame round the text keeps from it, and how far a press moves before it drags the text, in logical units.
pub const PAD: i32 = 6;
pub const DRAG: i32 = 3;
/// How soon a second press selects a word.
pub const DOUBLE_CLICK_MS: u64 = 500;
/// What the status line says of one that takes more than `SENT`.
pub const TOO_MUCH: &str = "That is too much text: make it smaller, or press Escape to give it up";
/// What it says when a text that is on the drawing would take more in another font or size, and of one whose font is not here.
pub const TOO_LARGE: &str = "That is too much text for such letters";
pub const NO_FONT: &str = "This machine does not have the font of that text, so it can only be moved";

pub struct Face {
    pub name: &'static str,
    pub font: Font,
    /// The same font, as the palette draws its name.
    pub drawn: RefCell<CachedFont>,
}
/// The fonts that this machine has, read when the first text needs them.
pub struct Faces { folder: PathBuf, list: Option<Vec<Face>> }
impl Default for Faces { fn default() -> Self { Self::from(std::path::Path::new(&breengel::system::fonts::display()).parent().unwrap_or(std::path::Path::new(""))) } }
impl Faces {
    pub fn from(folder: impl Into<PathBuf>) -> Self { Self { folder: folder.into(), list: None } }
    pub fn load(&mut self) {
        let face = |(name, file): (&'static str, &str)| {
            let font = Font::parse(&std::fs::read(self.folder.join(file)).ok()?).ok()?;
            Some(Face { name, drawn: RefCell::new(CachedFont::with_default_cache(font.clone())), font })
        };
        if self.list.is_none() { self.list = Some(FONTS.into_iter().filter_map(face).collect()); }
    }
    pub fn list(&self) -> &[Face] { self.list.as_deref().unwrap_or_default() }
    /// The font of that number, and the others after it for what it has no letter for.
    pub fn first(&self, number: usize) -> Vec<&libfont::Font> {
        let list = self.list();
        list.iter().skip(number).chain(list.iter().take(number)).map(|face| &*face.font).collect()
    }
    /// The number of the font of that name, if this machine has it.
    pub fn number(&self, name: &str) -> Option<usize> { self.list().iter().position(|face| face.name == name) }
}

/// Sets the letters of a text on the drawing again, in lines of another length or in another size. While a hand pulls at one it does
/// that for each frame, so it keeps what it has measured, and what it set last.
#[derive(Default)]
pub struct Setter { casts: RefCell<Vec<((Arc<str>, Arc<str>, u16), Rc<Cast>)>>, set: RefCell<Vec<(From, Words, Again)>> }
/// What a text was set from: its number, which the operations have, and all that it was.
type From = (Id, Thing);
/// A text that was set again: as it is on the drawing then, and what does that to the drawing.
pub type Again = Rc<(Thing, Vec<DrawOp>)>;
/// How many of each it keeps: one for each hand of a few people.
const KEPT: usize = 4;
impl Setter {
    fn cast(&self, faces: &Faces, words: &Words) -> Option<Rc<Cast>> {
        let mut casts = self.casts.borrow_mut();
        if let Some((_, cast)) = casts.iter().find(|((text, font, size), _)| (font, *size) == (&words.font, words.size) && (Arc::ptr_eq(text, &words.text) || *text == words.text)) { return Some(cast.clone()); }
        let fonts = faces.first(faces.number(&words.font)?);
        let cast = Rc::new(Cast::new(&words.text.chars().collect::<Vec<_>>(), &fonts, words.size.into(), Glyphs::new()));
        if casts.len() == KEPT { casts.remove(0); }
        casts.push(((words.text.clone(), words.font.clone(), words.size), cast.clone()));
        Some(cast)
    }
    /// How narrow the box of a text can be: as wide as its widest letter. `None` for one without words, or whose font is
    /// not here.
    pub fn least(&self, faces: &Faces, thing: &Thing) -> Option<i32> { Some(self.cast(faces, &thing.words()?)?.least) }
    /// A text with the upper left corner of its box there and lines that go on for so many pixels, as wide as those are if
    /// somebody chose that (`wide`); in a font and a size. `None` if it cannot be set, or is more than a session takes.
    fn set(&self, faces: &Faces, id: Id, thing: &Thing, new: Words, wide: bool) -> Option<Again> {
        thing.kept_words()?;
        let is = |of: &From| of.0 == id && of.1.note() == thing.note() && of.1.same(thing);
        if let Some((.., again)) = self.set.borrow().iter().find(|all| all.1 == new && is(&all.0)) { return Some(again.clone()); }
        let cast = self.cast(faces, &new)?;
        let room = new.room.clamp(cast.least, MAX_ROOM.max(cast.least));
        let setting = Setting::new(&cast, room);
        let area = Area { w: if wide { room } else { setting.width.max(1) }, h: setting.height, ..new.area };
        let words = Words { room, area, ..new.clone() };
        let ink = setting.draw(&cast, (area.x, area.y), SENT).filter(|ink| ink.sent() <= SENT && words.valid())?;
        let ops = ink.text(thing.paint(), Some(id), words);
        let again = Rc::new((thing.rewritten(&ops)?, ops));
        let mut set = self.set.borrow_mut();
        if set.len() == KEPT { set.remove(0); }
        set.push(((id, thing.clone()), new, again.clone()));
        Some(again)
    }
    /// A text whose box a hand made so wide.
    pub fn flow(&self, faces: &Faces, id: Id, thing: &Thing, at: Point, width: i32) -> Option<Again> {
        let words = thing.words()?;
        // Pulled back to where it was, it is as it was.
        if (at, width) == ((words.area.x, words.area.y), words.area.w) { return Some(Rc::new((thing.clone(), Vec::new()))); }
        self.set(faces, id, thing, Words { room: width, area: Area { x: at.0, y: at.1, ..words.area }, ..words }, true)
    }
    /// A thing after a change that somebody has in hand.
    pub fn changed(&self, faces: &Faces, id: Id, thing: &Thing, change: &Change) -> Option<Thing> {
        match change { Change::Box { at, width } => self.flow(faces, id, thing, *at, *width).map(|again| again.0.clone()), change => thing.changed(change) }
    }
    /// A text in another font or another size, in its box: one whose width nobody chose is as wide as it needs.
    pub fn restyled(&self, faces: &Faces, id: Id, thing: &Thing, font: &str, size: i32) -> Option<Again> {
        let words = thing.words()?;
        let wide = words.area.w == words.room;
        self.set(faces, id, thing, Words { font: font.into(), size: size as u16, ..words }, wide)
    }
}

/// The size in the popover that is the nearest to a size in pixels.
pub fn size_number(size: i32) -> usize { (0..SIZES.len()).min_by_key(|&i| (SIZES[i] - size).abs()).unwrap_or(0) }

#[derive(Clone, Copy, PartialEq)]
enum Edit { Typing, Deleting, Other }

/// What a key did to the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrote { Changed, GaveUp, NotMine }

/// What an edit takes back: the characters, their marks (`Text::marks`), the cursor, and the anchor.
type Before = (Vec<char>, Vec<usize>, usize, usize);
/// A text on the drawing that is written on, by its number, with its words and its paint before that, whether it was the
/// Select tool that opened it, and the paint that it got.
pub struct Opened { pub id: Id, words: Words, paint: Paint, pub selected: bool, pub now: Paint }
pub struct Text {
    /// The upper left corner of its first line, on the drawing.
    at: Point,
    chars: Vec<char>,
    /// A number for each character that no other has, and how many there were: so a letter that was struck is known, however
    /// many come before it later.
    marks: Vec<usize>,
    marked: usize,
    cursor: usize,
    anchor: usize,
    /// The x that Up and Down keep to.
    goal: Option<i32>,
    past: Vec<Before>,
    future: Vec<Before>,
    last: Edit,
    /// The number of its font, the name of that, and the size of its letters in the drawing's pixels.
    font: usize,
    name: &'static str,
    size: i32,
    /// How long a line gets: as long as the view was wide, or with `wide` as its box, whose width somebody chose.
    room: i32,
    wide: bool,
    setting: Setting,
    cast: Cast,
    ink: Option<Ink>,
    pub of: Option<Opened>,
    /// The last press: when, where, and what a drag moves the text from.
    press: Option<(u64, Point, Point)>,
    held: bool,
    /// The state of the drawing and the paint that the last of the three was made from.
    shown: Option<([u8; 32], Paint, Drawing)>,
}
impl Text {
    /// An empty text with its caret at a point of the drawing, in a view so many of its pixels wide. `None` on a machine
    /// with no font.
    pub fn new((x, y): Point, room: i32, faces: &Faces, font: usize, size: usize) -> Option<Self> {
        let mut text = Self::of(Vec::new(), (x, y), room.clamp(1, MAX_ROOM), faces, font, SIZES[size])?;
        text.at.1 -= text.setting.line / 2;
        Some(text)
    }
    fn of(chars: Vec<char>, at: Point, room: i32, faces: &Faces, font: usize, size: i32) -> Option<Self> {
        let name = faces.list().get(font)?.name;
        let cast = Cast::new(&chars, &faces.first(font), size, Glyphs::new());
        let (marks, marked, end) = ((0..chars.len()).collect(), chars.len(), chars.len());
        let mut text = Self {
            at, chars, marks, marked, cursor: end, anchor: end, goal: None, past: Vec::new(), future: Vec::new(), last: Edit::Other,
            font, name, size, room, wide: false, setting: Setting::new(&cast, room), cast, ink: None, of: None, press: None, held: false, shown: None,
        };
        text.ink();
        Some(text)
    }
    /// One that is on the drawing, to write on, with the caret where somebody clicked. `None` if it has no words, or this
    /// machine has not got its font.
    pub fn open(id: Id, thing: &Thing, click: Point, selected: bool, faces: &Faces) -> Option<Self> {
        let words = thing.words()?;
        let mut text = Self::of(words.text.chars().collect(), (words.area.x, words.area.y), words.room, faces, faces.number(&words.font)?, words.size.into())?;
        text.wide = words.area.w == words.room;
        text.cursor = text.setting.at((click.0 - text.at.0, click.1 - text.at.1));
        text.anchor = text.cursor;
        text.of = Some(Opened { id, words, paint: thing.paint(), selected, now: thing.paint() });
        Some(text)
    }
    /// The things of the drawing have other numbers from now on. Returns whether it is one that was there. One that is there no
    /// more gets a number that no thing has.
    pub fn renumber(&mut self, to: impl Fn(Id) -> Option<u32>) -> bool {
        // The picture of it has the old ones.
        self.shown = None;
        let Some(of) = &mut self.of else { return false };
        of.id = Id { peer: BEFORE, local: to(of.id).unwrap_or(0) };
        true
    }
    /// The font by its number, and the size of its letters.
    pub fn style(&self) -> (usize, i32) { (self.font, self.size) }
    /// Give it another font or size.
    pub fn restyle(&mut self, faces: &Faces, font: usize, size: i32) {
        let Some(face) = faces.list().get(font).filter(|_| (font, size) != (self.font, self.size)) else { return };
        (self.font, self.name, self.size) = (font, face.name, size);
        self.cast.glyphs.clear();
        self.set(faces);
    }
    fn set(&mut self, faces: &Faces) {
        self.cast = Cast::new(&self.chars, &faces.first(self.font), self.size, std::mem::take(&mut self.cast.glyphs));
        self.setting = Setting::new(&self.cast, self.line_room());
        self.ink();
    }
    fn ink(&mut self) {
        self.ink = self.setting.draw(&self.cast, self.at, usize::MAX);
        self.shown = None;
    }
    /// How long its lines are: long enough for each of its letters.
    fn line_room(&self) -> i32 { self.room.max(self.cast.least) }
    /// How wide its box is.
    fn width(&self) -> i32 { if self.wide { self.line_room() } else { self.setting.width } }
    /// What it says, and how it is set.
    fn words(&self) -> Words {
        Words { text: self.text().into(), font: self.name.into(), size: self.size as u16, room: self.line_room(), area: Area::new(self.at.0, self.at.1, self.width().max(1), self.setting.height) }
    }

    /// What it takes to draw it on a drawing; none if it has no letters. One that was there takes its own place, and with no
    /// letters left it goes. One that somebody else has removed or locked meanwhile is a new one. An error says that it takes
    /// more than `most` bytes.
    pub fn ops(&self, paint: Paint, most: usize, on: &Drawing) -> Result<Vec<DrawOp>, &'static str> {
        let words = self.words();
        if self.of.as_ref().is_some_and(|of| of.paint == paint && of.words == words) { return Ok(Vec::new()); }
        let of = self.of.as_ref().map(|of| of.id).filter(|id| on.takes_text(*id));
        let Some(ink) = &self.ink else { return Ok(of.map(|thing| DrawOp::Change { thing, change: Change::Remove }).into_iter().collect()) };
        if ink.sent() > most { return Err(TOO_MUCH); }
        Ok(ink.text(paint, of, words))
    }
    /// A drawing with the text on it.
    pub fn on(&mut self, drawing: &Drawing, paint: Paint) -> Drawing {
        let state = drawing.state();
        if let Some((_, _, shown)) = self.shown.as_ref().filter(|(of, with, _)| *of == state && *with == paint) { return shown.clone(); }
        let mut shown = drawing.clone();
        for op in self.ops(paint, usize::MAX, drawing).unwrap_or_default() { shown.act_alone(&op); }
        self.shown = Some((state, paint, shown.clone()));
        shown
    }

    /// The frame round it, in which a press is the text's own, `pad` pixels off it.
    pub fn frame(&self, pad: i32) -> Clip {
        Clip::new(self.at.0 - pad, self.at.1 - pad, self.width().max(self.size / 4) + 2 * pad, self.setting.height + 2 * pad)
    }
    /// The part of the drawing that it and its frame take.
    pub fn bounds(&self, pad: i32) -> Clip { self.ink.as_ref().map(|ink| ink.area).into_iter().fold(self.frame(pad), union) }
    /// Where the caret is, whether it shows or not.
    pub fn place(&self) -> Clip {
        let (x, row) = self.setting.carets[self.cursor];
        Clip::new(self.at.0 + x, self.at.1 + row * self.setting.line, 1, self.setting.line)
    }
    /// Whether the caret has come so near to where the line ends that a typewriter would ring: some six letters before that.
    pub fn nears_end(&self) -> bool { self.setting.carets[self.cursor].0 > self.line_room() - 3 * self.size }
    /// The number of the letter before the caret, for `letter`. It stays that letter's, whatever is written before it.
    pub fn last_letter(&self) -> Option<usize> { let at = self.cursor.checked_sub(1)?; (self.chars[at] != '\n').then(|| self.marks[at]) }
    /// The letter of that number, where it stands now.
    pub fn letter(&self, number: usize) -> Option<letters::Set<'_>> {
        let at = self.marks.iter().position(|mark| *mark == number).filter(|&at| self.chars[at] != '\n')?;
        self.setting.letter(self.chars[..at].iter().filter(|c| **c != '\n').count(), self.at, &self.cast.glyphs)
    }
    /// The size of its letters, in the drawing's pixels.
    pub fn letter_size(&self) -> i32 { self.size }
    /// How many letters it has.
    pub fn count(&self) -> usize { self.chars.len() }
    /// The caret, while nothing is selected.
    pub fn caret(&self) -> Option<Clip> {
        if self.selection().is_some() { return None; }
        let ((x, row), line) = (self.setting.carets[self.cursor], self.setting.line);
        let w = (self.size / 20).clamp(1, 6);
        Some(Clip::new(self.at.0 + x - w / 2, self.at.1 + row * line, w, line))
    }
    /// What is selected, a rectangle for each line.
    pub fn selected(&self) -> Vec<Clip> {
        let Some((from, to)) = self.selection() else { return Vec::new() };
        let (carets, line) = (&self.setting.carets, self.setting.line);
        let mut rows: Vec<Clip> = Vec::new();
        for i in from..to {
            let ((x, row), (next, below)) = (carets[i], carets[i + 1]);
            // The end of a line shows as a little space, inside the frame.
            let end = if below == row { next } else { (x + self.size / 4).min(self.width().max(self.size / 4)) };
            let cell = Clip::new(self.at.0 + x, self.at.1 + row * line, (end - x).max(0), line);
            match rows.last_mut().filter(|r| r.y == cell.y) { Some(r) => r.w = cell.x + cell.w - r.x, None => rows.push(cell) }
        }
        rows
    }
    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.cursor != self.anchor).then(|| (self.cursor.min(self.anchor), self.cursor.max(self.anchor)))
    }
    pub fn cursor(&self) -> usize { self.cursor }
    pub fn text(&self) -> String { self.chars.iter().collect() }

    // ---- Editing ----

    /// Put `value` in the place of the selection, as much of it as there is room for.
    fn put(&mut self, edit: Edit, value: &str, faces: &Faces) -> bool {
        let (from, to) = self.selection().unwrap_or((self.cursor, self.cursor));
        let value = value.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n").replace('\t', " ");
        let room = MAX_LETTERS.saturating_sub(self.chars.len() - (to - from));
        let new: Vec<char> = value.chars().filter(|c| *c == '\n' || !c.is_control()).take(room).collect();
        if new.is_empty() && (from == to || !value.is_empty()) { return false; }
        if edit == Edit::Other || edit != self.last {
            if self.past.len() == EDITS { self.past.remove(0); }
            self.past.push((self.chars.clone(), self.marks.clone(), self.cursor, self.anchor));
        }
        self.future.clear();
        self.last = edit;
        self.cursor = from + new.len();
        self.anchor = self.cursor;
        self.marks.splice(from..to, (0..new.len()).map(|i| self.marked + i));
        self.marked += new.len();
        self.chars.splice(from..to, new);
        self.set(faces);
        true
    }
    pub fn type_in(&mut self, value: &str, faces: &Faces) -> bool { self.goal = None; self.put(Edit::Typing, value, faces) }
    fn step(&mut self, back: bool, faces: &Faces) {
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        let Some((chars, marks, cursor, anchor)) = from.pop() else { return };
        to.push((std::mem::replace(&mut self.chars, chars), std::mem::replace(&mut self.marks, marks), self.cursor, self.anchor));
        (self.cursor, self.anchor, self.last) = (cursor, anchor, Edit::Other);
        self.set(faces);
    }
    /// A key, as the desktop's text fields take it: typing comes as text. `paste` gives what is on
    /// the clipboard, and `copy` puts something there.
    pub fn key(&mut self, input: &KeyInput<'_>, faces: &Faces, paste: impl FnOnce() -> Option<String>, copy: impl FnOnce(&str) -> bool) -> Wrote {
        // Command goes by lines and Option by words; Control works as Command.
        let line = input.logo || input.ctrl;
        let word = input.alt && !line;
        let len = self.chars.len();
        let goal = self.goal.take();
        let copied = |text: &Self| text.selection().is_some_and(|(from, to)| copy(&text.chars[from..to].iter().collect::<String>()));
        if standard::UNDO.matches(input) || standard::REDO.matches(input) { self.step(standard::UNDO.matches(input), faces); return Wrote::Changed; }
        if standard::SELECT_ALL.matches(input) { (self.anchor, self.cursor, self.last) = (0, len, Edit::Other); return Wrote::Changed; }
        if standard::COPY.matches(input) { copied(self); return Wrote::Changed; }
        // What the clipboard refused stays in the text.
        if standard::CUT.matches(input) { if copied(self) { self.put(Edit::Other, "", faces); } return Wrote::Changed; }
        if standard::PASTE.matches(input) { if let Some(text) = paste() { self.put(Edit::Other, &text, faces); } return Wrote::Changed; }
        let to = match input.key {
            Key::Escape => return Wrote::GaveUp,
            Key::Enter => { self.put(Edit::Other, "\n", faces); return Wrote::Changed; }
            Key::Tab => return Wrote::Changed,
            Key::Backspace | Key::Delete => {
                let back = input.key == Key::Backspace;
                if self.selection().is_none() {
                    self.anchor = match (line, word) {
                        (true, _) => self.end(back),
                        (_, true) => self.word_stop(!back),
                        _ if back => self.cursor.saturating_sub(1),
                        _ => (self.cursor + 1).min(len),
                    };
                }
                self.put(if line || word { Edit::Other } else { Edit::Deleting }, "", faces);
                return Wrote::Changed;
            }
            Key::Up if line => 0,
            Key::Down if line => len,
            Key::Up | Key::Down => {
                let (x, row) = self.setting.carets[self.cursor];
                let x = goal.unwrap_or(x);
                self.goal = Some(x);
                let row = if input.key == Key::Up { row - 1 } else { row + 1 };
                if row < 0 { 0 } else if row > self.setting.carets[len].1 { len } else { self.setting.at((x, row * self.setting.line)) }
            }
            Key::Home => self.end(true),
            Key::End => self.end(false),
            Key::Left if line => self.end(true),
            Key::Right if line => self.end(false),
            Key::Left | Key::Right if word => self.word_stop(input.key == Key::Right),
            Key::Left => match self.selection().filter(|_| !input.shift) { Some((from, _)) => from, None => self.cursor.saturating_sub(1) },
            Key::Right => match self.selection().filter(|_| !input.shift) { Some((_, to)) => to, None => (self.cursor + 1).min(len) },
            _ => return Wrote::NotMine,
        };
        self.cursor = to;
        if !input.shift { self.anchor = to; }
        self.last = Edit::Other;
        Wrote::Changed
    }
    /// The start or the end of the caret's line.
    fn end(&self, start: bool) -> usize {
        let carets = &self.setting.carets;
        let row = carets[self.cursor].1;
        if start { carets.iter().position(|c| c.1 == row) } else { carets.iter().rposition(|c| c.1 == row) }.unwrap_or(self.cursor)
    }
    /// Where Option Left or Right lands: a word's start, or its end.
    fn word_stop(&self, forward: bool) -> usize {
        let (chars, mut at) = (&self.chars, self.cursor);
        if forward {
            while at < chars.len() && !in_word(chars[at]) { at += 1; }
            while at < chars.len() && in_word(chars[at]) { at += 1; }
        } else {
            while at > 0 && !in_word(chars[at - 1]) { at -= 1; }
            while at > 0 && in_word(chars[at - 1]) { at -= 1; }
        }
        at
    }

    // ---- The pointer ----

    /// A press inside the frame: the caret goes there, from where it is with Shift, and a second
    /// press no farther than `near` from it selects the word.
    pub fn press(&mut self, now_ms: u64, (x, y): Point, shift: bool, near: i32) {
        let to = self.setting.at((x - self.at.0, y - self.at.1));
        let near = |&(then, (px, py), _): &(u64, Point, Point)| now_ms.saturating_sub(then) <= DOUBLE_CLICK_MS && (x - px).abs().max((y - py).abs()) <= near;
        let again = self.press.as_ref().is_some_and(near);
        self.cursor = to;
        if !shift { self.anchor = to; }
        if again && !self.chars.is_empty() {
            let of = |i: usize| in_word(self.chars[i]);
            let at = to.min(self.chars.len() - 1);
            let (mut from, mut to) = (at, at + 1);
            while from > 0 && of(from - 1) == of(at) { from -= 1; }
            while to < self.chars.len() && of(to) == of(at) { to += 1; }
            (self.anchor, self.cursor) = (from, to);
        }
        // A third press is a first one again.
        self.press = Some((if again { 0 } else { now_ms }, (x, y), self.at));
        (self.held, self.goal, self.last) = (true, None, Edit::Other);
    }
    /// Whether the hand holds it.
    pub fn is_held(&self) -> bool { self.held }
    /// The pointer moves with the button held: the text goes with it, once that is farther than `near`. Returns whether it
    /// moved.
    pub fn drag(&mut self, (x, y): Point, near: i32) -> bool {
        let Some((_, (px, py), from)) = self.press.filter(|_| self.held) else { return false };
        if (x - px).abs().max((y - py).abs()) <= near && self.at == from { return false; }
        let to = (from.0 + x - px, from.1 + y - py);
        if to == self.at { return false; }
        // A press that drags is not half of a double-click.
        self.press = Some((0, (px, py), from));
        self.at = to;
        self.ink();
        true
    }
    pub fn release(&mut self) { self.held = false; }
}
fn in_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }

#[cfg(test)]
mod tests {
    use super::{super::{canvas::shape::Style, collab, file_io, select::{handles, moved, Grip}, tests::{carry, drag, exchange, writing_app, Pointer}, App, Choice, ERASER, SELECT, TEXT, UNDO}, *};
    use breengel::Modifiers;
    use libcollab::wire::{Place, Row};
    use std::time::{Duration, Instant};

    const SAYS: &str = "Dear Gus,\nthe incomprehensibilities of it all";
    /// An app with a text on its drawing in a font whose letters are all 12 pixels wide, and that text selected.
    fn text_app() -> (App, Pointer, Id) {
        let (mut app, mut pointer) = writing_app();
        (app.font, app.letters) = (6, 1);
        let v = app.layout.view;
        pointer.click(&mut app, (v.x + 110, v.y + 90));
        let App { text, faces, .. } = &mut app;
        text.as_mut().unwrap().type_in(SAYS, faces);
        app.choose(Choice::Tool(SELECT));
        let id = app.canvas().rows().last().unwrap().0;
        app.select_thing(id);
        app.bring_up();
        assert_eq!((words(&app, id).area.w, app.undo_depth()), (35 * 12, 1));
        (app, pointer, id)
    }
    fn words(app: &App, id: Id) -> Words { app.whole().thing(id).unwrap().words().unwrap() }
    fn opened(app: &App, id: Id) -> Text { Text::open(id, app.whole().thing(id).unwrap(), (0, 0), false, &app.faces).unwrap() }
    fn lines(app: &App, id: Id) -> Vec<String> {
        let text = opened(app, id);
        let mut lines = vec![String::new(); text.setting.carets.last().unwrap().1 as usize + 1];
        for (c, at) in text.chars.iter().zip(&text.setting.carets) { lines[at.1 as usize].push(*c); }
        lines.iter().map(|line| line.trim_end().into()).collect()
    }
    /// The pixels of each letter, as they are on the drawing.
    fn letters(app: &App, id: Id) -> Vec<Vec<u8>> {
        let text = opened(app, id);
        text.marks.iter().filter_map(|&n| text.letter(n)).map(|letter| { let r = letter.place; app.canvas().part(Area::new(r.x, r.y, r.w, r.h)).pixels().to_vec() }).collect()
    }
    /// The middle of a handle of what is selected, and all of them.
    fn grips(app: &App) -> Vec<(Point, Grip)> { let (thing, f) = app.in_frame().unwrap(); handles(thing, f, 1, app.select.sets) }
    /// Pull at a handle.
    fn pull(app: &mut App, pointer: &mut Pointer, grip: (i32, i32), by: Point) {
        let (x, y) = grips(app).into_iter().find(|(_, of)| *of == Grip::Pull(grip.0, grip.1)).unwrap().0;
        drag(app, pointer, (x, y), (x + by.0, y + by.1));
    }

    /// Each handle of a text gives its box another width, and its letters go to other lines as they are. The other side stays.
    #[test]
    fn the_handles_of_a_text_make_room_and_never_change_a_letter() {
        let (mut app, mut pointer, id) = text_app();
        let (shapes, was, line) = (letters(&app, id), words(&app, id).area, opened(&app, id).setting.line);
        assert_eq!(shapes.len(), SAYS.chars().filter(|c| !c.is_whitespace()).count());
        assert_eq!(grips(&app).iter().map(|(_, grip)| *grip).collect::<Vec<_>>(), [(-1, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1)].map(|(x, y)| Grip::Pull(x, y)));
        let single: Vec<String> = SAYS.chars().filter(|c| !c.is_whitespace()).map(String::from).collect();
        for (columns, expected) in [
            (40, vec!["Dear Gus,", "the incomprehensibilities of it all"]), (30, vec!["Dear Gus,", "the incomprehensibilities of", "it all"]),
            (12, vec!["Dear Gus,", "the", "incomprehens", "ibilities of", "it all"]), (1, single.iter().map(String::as_str).collect()),
        ] {
            for (gx, gy) in [(1, 0), (-1, 0), (1, 1), (-1, -1)] {
                // The last one is pulled in farther than a letter is wide.
                let by = if columns == 1 { -was.w } else { columns * 12 - was.w };
                pull(&mut app, &mut pointer, (gx, gy), (by * gx, 33));
                let area = words(&app, id).area;
                assert_eq!((area.w, area.y, area.h), (columns * 12, was.y, expected.len() as i32 * line), "{columns} columns by {gx}, {gy}");
                assert_eq!(if gx < 0 { area.x + area.w } else { area.x }, if gx < 0 { was.x + was.w } else { was.x });
                assert_eq!(lines(&app, id), expected);
                assert!(letters(&app, id) == shapes, "{columns} columns by {gx}, {gy}: a letter is another");
                assert_eq!(app.undo_depth(), 2);
                app.action(UNDO);
                app.bring_up();
                assert_eq!(words(&app, id).area, was);
            }
        }
        // While the hand holds it, it shows as it will be.
        let (x, y) = grips(&app)[3].0;
        pointer.button(&mut app, true, (x, y));
        pointer.move_to(&mut app, (x - 200, y));
        let hand = app.hands[0].1.clone();
        assert_eq!(app.undo_depth(), 1);
        pointer.button(&mut app, false, (x - 200, y));
        assert!(hand.same(app.canvas().thing(id).unwrap()) && hand.kept_words().is_some());
        // It has its texture and its new width in another size, too, in one step each.
        app.choose(Choice::Texture(10));
        pull(&mut app, &mut pointer, (1, 0), (360 - (was.w - 200), 0));
        let (depth, slime) = (app.undo_depth(), app.canvas().thing(id).unwrap().paint());
        app.choose(Choice::Letters(3));
        assert_eq!((lines(&app, id), app.undo_depth(), app.canvas().thing(id).unwrap().paint(), slime.texture), (["Dear Gus,", "the", "incomprehensibi", "lities of it", "all"].map(String::from).to_vec(), depth + 1, slime, 10));
        app.choose(Choice::Font(0));
        assert_eq!((&*words(&app, id).font, words(&app, id).size, words(&app, id).area.w, app.undo_depth()), ("Poppins", 48, 360, depth + 2));
    }
    /// Letters that have no words, and those that somebody erased from or poured into, grow in proportion by every handle.
    #[test]
    fn letters_that_cannot_be_set_again_keep_their_proportions() {
        let (mut app, mut pointer, id) = text_app();
        let area = words(&app, id).area;
        app.put(collab::stroke(ERASER, 5, Style::Outline, app.canvas().base(), &[(area.x + 5, area.y + 9), (area.x + 60, area.y + 9)]));
        app.bring_up();
        let of = |app: &App| app.whole().thing(id).unwrap().place();
        assert!(app.whole().thing(id).unwrap().words().is_none() && !app.select.sets && app.letters_shown().is_none());
        let was = of(&app);
        for (_, grip) in grips(&app) {
            let Grip::Pull(gx, gy) = grip else { panic!() };
            pull(&mut app, &mut pointer, (gx, gy), (40 * gx, 40 * gy));
            let now = of(&app);
            assert!(now.w > was.w && (now.w * was.h - now.h * was.w).abs() <= was.w.max(now.w), "{grip:?}: {was:?} is {now:?}");
            app.action(UNDO);
            app.bring_up();
        }
        // Undo gives it its words again.
        app.action(UNDO);
        app.bring_up();
        assert!(app.select.sets && app.whole().thing(id).unwrap().words().is_some());
    }
    /// Somebody writes on a text that is there: with a double-click of the Select tool or a click of the Text tool. It stays
    /// where it is under what lies over it, all of that is one step of undo, and Escape is none.
    #[test]
    fn a_text_is_written_on_in_its_place() {
        crate::hold::NO_CARD.set(true);
        let (mut app, mut pointer, id) = text_app();
        let (area, v) = (words(&app, id).area, app.layout.view);
        app.put(collab::stroke(3, 1, Style::Filled, Paint::plain([200, 30, 40]), &[(area.x + 240, area.y + 20), (area.x + 300, area.y + 60)]));
        app.choose(Choice::Tool(TEXT));
        (app.selected_color, app.letters) = (Some([1, 2, 3]), 5);
        app.choose(Choice::Tool(SELECT));
        let (state, depth) = (app.canvas().state(), app.undo_depth());
        let (on, far) = ((v.x + area.x + 48, v.y + area.y + 14), (v.x + 30, v.y + 380));
        let again = |app: &mut App, pointer: &mut Pointer| {
            // As long as a click was no part of the last double-click.
            for _ in 0..60 { pointer.move_to(app, on); }
            pointer.click(app, on);
            assert!(app.text.is_none() && app.selected() == Some(id));
            pointer.click(app, on);
            assert_eq!((app.tool, app.text.as_ref().unwrap().cursor(), app.color(), app.letters), (TEXT, 4, [0, 0, 0], 1));
        };
        let dents = |app: &mut App| { let App { hold, text, view, .. } = app; hold.dents.step(Instant::now(), text.as_ref(), view); hold.dents.count() };
        again(&mut app, &mut pointer);
        // Nothing that was there strikes, and what is typed now does, alone.
        assert_eq!(dents(&mut app), 0);
        pointer.key(&mut app, 48, "!", Modifiers::default());
        assert_eq!(dents(&mut app), 1);
        pointer.click(&mut app, far);
        assert_eq!((app.tool, app.selected(), app.undo_depth()), (SELECT, Some(id), depth + 1));
        assert_eq!((lines(&app, id)[0].as_str(), words(&app, id).area.x), ("Dear! Gus,", area.x));
        let over = |app: &App| app.canvas().part(Area::new(area.x + 270, area.y + 40, 1, 1)).color(0, 0);
        assert_eq!((app.canvas().rows().last().unwrap().0, over(&app)), (id, [200, 30, 40]));
        app.action(UNDO);
        assert!(app.canvas().state() == state);
        // It is as it was after Escape, and when nothing was changed.
        for end in ["escape", "beside"] {
            again(&mut app, &mut pointer);
            if end == "escape" { pointer.key(&mut app, 48, "!", Modifiers::default()); pointer.key(&mut app, 1, "", Modifiers::default()); } else { pointer.click(&mut app, far); }
            assert!(app.text.is_none() && app.canvas().state() == state && app.undo_depth() == depth && app.selected() == Some(id), "{end}");
        }
        // With no letter left it goes.
        again(&mut app, &mut pointer);
        pointer.key(&mut app, 30, "a", Modifiers { logo: true, ..Modifiers::default() });
        pointer.key(&mut app, breengel::keys::BACKSPACE, "\u{8}", Modifiers::default());
        pointer.click(&mut app, far);
        assert!(app.canvas().thing(id).is_none() && app.selected().is_none() && (app.color(), app.letters) == ([1, 2, 3], 5));
        app.action(UNDO);
        assert!(app.canvas().state() == state);
        // The Text tool stays, with the color and the size that it had, and what is chosen meanwhile is the text's.
        app.choose(Choice::Tool(TEXT));
        pointer.click(&mut app, on);
        assert!(app.text.as_ref().unwrap().of.is_some());
        app.choose(Choice::Texture(9));
        app.choose(Choice::Letters(2));
        pointer.click(&mut app, far);
        assert_eq!((app.tool, app.text.is_none(), words(&app, id).size, app.canvas().thing(id).unwrap().paint().texture, app.undo_depth()), (TEXT, true, 32, 9, depth + 1));
        // One click beside every text begins another.
        pointer.click(&mut app, far);
        assert!(app.text.as_ref().unwrap().of.is_none());
    }
    /// However small the hand made letters that cannot be set again, and however often it lets go, they get their shape back with
    /// their size.
    #[test]
    fn letters_that_were_tiny_grow_back_as_they_were() {
        let (mut app, _, id) = text_app();
        let area = words(&app, id).area;
        app.put(collab::stroke(ERASER, 3, Style::Outline, app.canvas().base(), &[(area.x + 5, area.y + 9), (area.x + 9, area.y + 9)]));
        let was = (**app.whole().thing(id).unwrap()).clone();
        let pull = |of: &Thing, grip: (i32, i32), by: Point| of.changed(&moved(of, Grip::Pull(grip.0, grip.1), by, false, 0)).unwrap();
        let (w, h) = (was.place().w, was.place().h);
        let path = std::env::temp_dir().join(format!("guskit-tiny-{}.gus", std::process::id()));
        for grip in [(1, 0), (-1, 0), (0, 1), (1, 1), (-1, -1)] {
            let away = (-w * grip.0, -h * grip.1);
            let tiny = pull(&was, grip, away);
            assert!(tiny.place().h <= 6 && tiny.place().w < w / 4, "{grip:?}: {:?}", tiny.place());
            // It lies on the drawing like that, and a file has it.
            let mut drawing = app.whole().clone();
            drawing.act_alone(&DrawOp::Change { thing: id, change: moved(&was, Grip::Pull(grip.0, grip.1), away, false, 0) });
            std::fs::write(&path, file_io::pack(&drawing, file_io::Look::default()).unwrap()).unwrap();
            let file_io::Completion::Opened { image: read, .. } = file_io::open_copy(path.clone()).unwrap().0 else { panic!() };
            let read = read.rows().map(|row| row.1).find(|thing| thing.is_letters()).unwrap();
            for tiny in [&tiny, drawing.thing(id).unwrap(), read] {
                let back = (w - tiny.place().w, h - tiny.place().h);
                let again = pull(tiny, grip, (back.0 * grip.0, back.1 * grip.1)).place();
                assert_eq!((again.w, again.h), (w, h), "{grip:?} from {:?}", tiny.place());
            }
        }
        std::fs::remove_file(path).unwrap();
    }
    /// An app with two texts in one place of the tree, the first of which now lies over the second, and the numbers of both.
    fn two_texts() -> (App, Id, Id) {
        let (mut app, mut pointer, first) = text_app();
        app.choose(Choice::Tool(TEXT));
        app.selected_color = Some([200, 30, 40]);
        let v = app.layout.view;
        pointer.click(&mut app, (v.x + 110, v.y + 260));
        let App { text, faces, .. } = &mut app;
        text.as_mut().unwrap().type_in("Another one", faces);
        app.choose(Choice::Tool(SELECT));
        let second = app.canvas().rows().next().unwrap().0;
        assert!(first != second);
        (app, first, second)
    }
    fn lay_over(app: &mut App, first: Id, second: Id) {
        app.put(vec![DrawOp::Rows { gesture: 1, rows: [first].into(), row: Row::Lay(Place::Over(second)) }]);
        // What was the second one's number is the first one's in a session.
        assert_eq!(app.canvas().number(first), Some(second.local));
        assert_eq!(app.canvas().number(second), Some(first.local));
    }
    /// All that is on a drawing gets another number when its session begins. A text that somebody writes on meanwhile is still
    /// that one, with its own paint and letters, and no other text changes.
    #[test]
    fn a_text_that_is_written_on_is_the_same_one_after_a_session_begins() {
        let (mut app, first, second) = two_texts();
        lay_over(&mut app, first, second);
        app.choose(Choice::Tool(TEXT));
        (app.selected_color, app.letters) = (Some([1, 2, 3]), 5);
        app.choose(Choice::Tool(SELECT));
        let (one, other) = (app.whole().thing(first).unwrap().clone(), app.whole().thing(second).unwrap().clone());
        assert!(app.write_on(first, (0, 0)));
        // It was shown already with the old number.
        app.picture();
        app.share(Some("Sam"));
        let [now, beside] = [second.local, first.local].map(|local| Id { peer: BEFORE, local });
        let App { text, faces, .. } = &mut app;
        assert!(text.as_mut().unwrap().type_in("Oh! ", faces));
        app.bring_up();
        let shown = app.picture();
        assert!(app.place_all());
        for drawing in [&shown, app.whole()] {
            let text = drawing.thing(now).unwrap();
            let words = text.words().unwrap();
            assert_eq!((words.text.get(..13), words.size, text.paint()), (Some("Oh! Dear Gus,"), 24, one.paint()));
            assert!(drawing.thing(beside).unwrap().same(&other) && drawing.rows().count() == 2);
        }
        app.deselect();
        assert_eq!((app.color(), app.letters), ([1, 2, 3], 5));
        // One that somebody took off the drawing meanwhile is a new one, and none of those that are there.
        assert!(app.write_on(now, (0, 0)));
        app.text.as_mut().unwrap().renumber(|_| None);
        let App { text, faces, .. } = &mut app;
        assert!(text.as_mut().unwrap().type_in("Oh! ", faces));
        assert!(app.place_all() && app.whole().thing(beside).unwrap().same(&other) && app.whole().rows().count() == 3);
    }
    /// What the letters of a text were set to is that text's alone, also when another one has its number.
    #[test]
    fn letters_that_were_set_before_a_session_are_set_again_in_it() {
        let (mut app, first, second) = two_texts();
        app.select_thing(first);
        app.choose(Choice::Letters(3));
        assert_eq!(words(&app, first).size, 48);
        app.action(UNDO);
        lay_over(&mut app, first, second);
        let other = app.whole().thing(second).unwrap().clone();
        app.share(Some("Sam"));
        let [now, beside] = [second.local, first.local].map(|local| Id { peer: BEFORE, local });
        app.select_thing(now);
        app.choose(Choice::Letters(3));
        assert_eq!((words(&app, now).size, words(&app, now).text.get(..4)), (48, Some("Dear")));
        assert!(app.whole().thing(beside).unwrap().same(&other));
    }
    /// The app of a guest in the session of an app with a text, which is selected on both sides.
    fn guest_of(father: &mut App, id: Id) -> (App, Pointer, Id) {
        let mut drawing = father.canvas().clone();
        drawing.settle();
        let id = Id { peer: BEFORE, local: father.canvas().number(id).unwrap() };
        father.session = Some(collab::session_fixture(collab::Core::host("Father", drawing)));
        father.session.as_mut().unwrap().core.connect(7);
        let (mut child, pointer) = writing_app();
        child.tool = SELECT;
        child.session = Some(collab::session_fixture(collab::Core::join("Child")));
        exchange(&mut child, &mut father.session.as_mut().unwrap().core);
        for app in [&mut *father, &mut child] { app.select_thing(id); app.bring_up(); }
        (child, pointer, id)
    }
    /// One moves a text while another makes room in its box. Whichever comes last, the letters are whole, with their words, and
    /// they lie where the hand put them. So they do when one of the two is taken back.
    #[test]
    fn a_text_that_is_moved_while_it_flows_keeps_its_letters() {
        for last in ["move", "flow"] {
            let (mut father, mut pointer, id) = text_app();
            let (mut child, _, id) = guest_of(&mut father, id);
            let was = words(&father, id).area;
            let shape = letters(&father, id);
            let step = |child: &mut App| { let thing = child.whole().thing(id).unwrap().clone(); child.select.nudge(&thing, (40, 9)); child.commit(); };
            let meet = |father: &mut App, child: &mut App| { exchange(child, &mut father.session.as_mut().unwrap().core); child.bring_up(); father.bring_up(); };
            step(&mut child);
            if last == "flow" { meet(&mut father, &mut child); }
            pull(&mut father, &mut pointer, (1, 0), (-180, 0));
            meet(&mut father, &mut child);
            for app in [&father, &child] {
                let now = words(app, id).area;
                assert_eq!((now.x, now.y, now.w), (was.x + 40, was.y + 9, 240), "{last}");
                assert!(letters(app, id) == shape, "{last}: a letter is another");
            }
            father.action(UNDO);
            meet(&mut father, &mut child);
            for app in [&father, &child] { assert_eq!(words(app, id).area, was.moved((40, 9)), "{last}"); }
        }
    }
    /// A guest ends a text and opens it again before the host answers: what is typed then shows as it is typed.
    #[test]
    fn a_text_that_is_opened_again_before_the_host_answers_shows_what_is_typed() {
        let (mut father, _, id) = text_app();
        let (mut child, mut pointer, id) = guest_of(&mut father, id);
        fn write(child: &mut App, id: Id, what: &str) {
            assert!(child.write_on(id, (0, 0)));
            let App { text, faces, .. } = child;
            assert!(text.as_mut().unwrap().type_in(what, faces));
        }
        // What the window has: what is in a hand lies over the picture.
        let says = |child: &mut App| {
            child.bring_up();
            let picture = child.picture();
            child.shown(id).filter(|_| child.hands.iter().any(|(held, _)| *held == id)).or(picture.thing(id).map(|thing| &**thing)).unwrap().words().unwrap().text.lines().next().unwrap().to_owned()
        };
        write(&mut child, id, "One ");
        assert!(child.place_all());
        assert_eq!(says(&mut child), "One Dear Gus,");
        assert!(child.write_on(id, (0, 0)));
        assert_eq!(says(&mut child), "One Dear Gus,", "nothing is typed yet");
        let App { text, faces, .. } = &mut child;
        assert!(text.as_mut().unwrap().type_in("Two ", faces));
        assert_eq!(says(&mut child), "Two One Dear Gus,");
        exchange(&mut child, &mut father.session.as_mut().unwrap().core);
        assert_eq!(says(&mut child), "Two One Dear Gus,");
        assert!(child.place_all());
        exchange(&mut child, &mut father.session.as_mut().unwrap().core);
        assert_eq!(words(&father, id).text.lines().next(), Some("Two One Dear Gus,"));
        // Given up before the host answers, it is what was sent.
        write(&mut child, id, "Three ");
        assert!(child.place_all());
        write(&mut child, id, "Four ");
        pointer.key(&mut child, 1, "", Modifiers::default());
        assert!(child.text.is_none());
        assert_eq!(says(&mut child), "Three Two One Dear Gus,");
    }
    /// A guest moves a group, and writes before the host has answered: on a text that is there, or a new one. What is typed shows
    /// as it is typed, and the group stays where it was let go.
    #[test]
    fn what_is_typed_shows_while_a_group_that_was_moved_waits_for_the_host() {
        for on_it in [true, false] {
            let (mut father, _, id) = text_app();
            father.put(collab::stroke(3, 1, Style::Filled, Paint::plain([200, 30, 40]), &[(20, 300), (60, 340)]));
            let other = father.canvas().rows().next().unwrap().0;
            let other = Id { peer: BEFORE, local: father.canvas().number(other).unwrap() };
            let (mut child, mut pointer, id) = guest_of(&mut father, id);
            let from = child.whole().thing(other).unwrap().place();
            child.deselect();
            child.select.pack = Some(super::super::select::Pack::new(vec![other], other, (30, 310)));
            child.select.go((70, 330), false, &child.view, |_, _, _| None);
            assert_eq!(child.select.release(), None);
            child.commit();
            assert!(child.last_waiting().is_some());
            child.choose(Choice::Tool(TEXT));
            if on_it { assert!(child.write_on(id, (0, 0))); } else { let v = child.layout.view; pointer.click(&mut child, (v.x + 110, v.y + 260)); }
            let App { text, faces, .. } = &mut child;
            assert!(text.as_mut().unwrap().type_in("Oh! ", faces));
            let shows = |child: &mut App| {
                child.bring_up();
                let picture = child.picture();
                assert!(child.hands.is_empty());
                let texts: Vec<_> = picture.rows().filter_map(|row| Some(row.1.words()?.text.lines().next()?.trim_end().to_owned())).collect();
                (texts, picture.thing(other).unwrap().place())
            };
            let expected = if on_it { vec!["Oh! Dear Gus,"] } else { vec!["Oh!", "Dear Gus,"] };
            assert!(child.select.pack.is_some());
            assert_eq!(shows(&mut child), (expected.iter().map(|text| text.to_string()).collect(), from.moved((40, 20))));
            exchange(&mut child, &mut father.session.as_mut().unwrap().core);
            assert_eq!(shows(&mut child), (expected.iter().map(|text| text.to_string()).collect(), from.moved((40, 20))));
            assert!(child.select.pack.is_none());
        }
    }
    /// The others in a session see a text flow in somebody's hand, and have it with its words. A machine without the font has
    /// the same drawing. Of two who change it at once the last has it, on every side.
    #[test]
    fn a_text_flows_for_everybody_and_all_have_the_same_drawing() {
        let (mut father, mut pointer, id) = text_app();
        let mut drawing = father.canvas().clone();
        drawing.settle();
        let id = Id { peer: libcollab::wire::BEFORE, local: drawing.number(id).unwrap() };
        father.session = Some(collab::session_fixture(collab::Core::host("Father", drawing)));
        father.select_thing(id);
        let mut others = [("Child", true), ("Guest", false)].map(|(name, has)| {
            let (mut app, _) = writing_app();
            if !has { app.faces = Faces::from("/nowhere"); }
            app.session = Some(collab::session_fixture(collab::Core::join(name)));
            app.tool = SELECT;
            app
        });
        for conn in [7, 8] { father.session.as_mut().unwrap().core.connect(conn); }
        fn meet(father: &mut App, others: &mut [App; 2]) {
            for _ in 0..4 { for (app, conn) in others.iter_mut().zip([7, 8]) {
                let (host, guest) = (&mut father.session.as_mut().unwrap().core, &mut app.session.as_mut().unwrap().core);
                carry(guest, 1, host, conn);
                carry(host, conn, guest, 1);
            } }
            for app in others { app.bring_up(); }
            father.bring_up();
        }
        meet(&mut father, &mut others);
        let same = |father: &App, others: &[App; 2]| others.iter().all(|app| app.canvas().state() == father.canvas().state() && app.canvas().thing(id).unwrap().same(father.canvas().thing(id).unwrap()));
        assert!(same(&father, &others));

        let (x, y) = grips(&father)[3].0;
        pointer.button(&mut father, true, (x, y));
        pointer.move_to(&mut father, (x - 180, y));
        father.tell(Instant::now(), (x - 180, y), false);
        meet(&mut father, &mut others);
        for app in &mut others { app.follow(Instant::now() + Duration::from_millis(400), &mut None); }
        assert_eq!(father.hands[0].1.words().unwrap().area.w, 240);
        assert!(others[0].hands[0].1.same(&father.hands[0].1), "the child sees it flow");
        assert!(others[1].hands.is_empty(), "without the font it stays until it is let go");
        pointer.button(&mut father, false, (x - 180, y));
        father.tell(Instant::now() + Duration::from_secs(1), (x - 180, y), false);
        meet(&mut father, &mut others);
        for app in &mut others { app.follow(Instant::now() + Duration::from_secs(2), &mut None); }
        assert!(same(&father, &others) && words(&others[1], id).area.w == 240 && father.undo_depth() == 1);

        // The guest without the font can move it, and nothing else.
        others[1].select_thing(id);
        others[1].bring_up();
        assert!(grips(&others[1]).is_empty() && !others[1].write_on(id, (0, 0)) && others[1].letters_shown().is_none());
        others[1].select.nudge(&others[1].whole().thing(id).unwrap().clone(), (9, 5));
        others[1].commit();
        meet(&mut father, &mut others);
        assert!(same(&father, &others));

        // The child writes on it while the father gives it another size, and each sees the own one until both have met.
        others[0].select_thing(id);
        assert!(others[0].write_on(id, (0, 0)));
        let App { text, faces, .. } = &mut others[0];
        assert!(text.as_mut().unwrap().type_in("Hello ", faces));
        assert!(others[0].place_all());
        others[0].bring_up();
        assert_eq!(others[0].hands[0].1.words().unwrap().text.get(..5), Some("Hello"), "it does not jump back while the host has not answered");
        father.choose(Choice::Letters(2));
        assert_eq!(words(&father, id).size, 32);
        meet(&mut father, &mut others);
        assert!(same(&father, &others) && others[0].select.hold.is_none());
        assert_eq!((words(&father, id).size, words(&others[1], id).text.get(..5)), (24, Some("Hello")));
        // Each takes back the own part of it.
        others[0].action(UNDO);
        meet(&mut father, &mut others);
        assert!(same(&father, &others));
        assert_eq!((words(&father, id).size, words(&others[0], id).text.get(..4)), (32, Some("Dear")));
    }
}
