//! Pure, length-delimited collaboration messages. Integers are little-endian, and those of places are as long as they
//! need to be (`put_int`).
extern crate alloc;
use alloc::{sync::Arc, vec::Vec};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    BadMagic,
    BadLength,
    BadValue,
    UnknownType(u8),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeError;
/// A place on the drawing, in pixels. The drawing goes on in every direction, also to the left and up, below 0.
pub type Point = (i32, i32);
/// How far from 0 a place may lie, so that no sum or product of two overflows.
pub const FAR: i32 = 1 << 24;

/// A rectangle of the drawing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self { Self { x, y, w, h } }
    /// The smallest one that has all of the points.
    pub fn round(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        points.into_iter().map(|(x, y)| Self::new(x, y, 1, 1)).reduce(|a, b| a.with(b))
    }
    pub fn is_empty(&self) -> bool { self.w <= 0 || self.h <= 0 }
    /// The smallest one that has both.
    pub fn with(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self::new(x, y, (self.x + self.w).max(other.x + other.w) - x, (self.y + self.h).max(other.y + other.h) - y)
    }
    /// What the two share.
    pub fn shared(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Self::new(x, y, (self.x + self.w).min(other.x + other.w) - x, (self.y + self.h).min(other.y + other.h) - y)
    }
    pub fn touches(self, other: Self) -> bool { !self.shared(other).is_empty() }
    /// This much larger to every side.
    pub fn wider(self, by: i32) -> Self { Self::new(self.x - by, self.y - by, self.w + 2 * by, self.h + 2 * by) }
    pub fn moved(self, (x, y): Point) -> Self { Self::new(self.x + x, self.y + y, self.w, self.h) }
    pub fn has(self, (x, y): Point) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
}

/// A texture by its number, 0 for none, in a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paint { pub texture: u8, pub color: [u8; 3] }

/// How a thing looks: the paint of its line, how wide that is, and the paint inside it. `edge` is a wider line under
/// the line, by so many pixels to each side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look { pub width: u8, pub line: Option<Paint>, pub inside: Option<Paint>, pub edge: Option<(u8, Paint)> }

/// A thing that was drawn, by who drew it and the number of the operation that began it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id { pub peer: u8, pub local: u32 }
/// The peer of the things that were on the drawing when the session began, numbered from 1 in their order. The host
/// gives it to nobody.
pub const BEFORE: u8 = 255;

/// What becomes of a thing. All of it says how the thing is afterwards, not how much it changes: of two hands on one
/// thing, the last in the host's order has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// It fills that box, and what it is painted with has moved so far since it was drawn: a resize shows more of the paint.
    Place { to: Area, shift: Point },
    /// It lies there with the upper left corner of its box, and its paint has moved so far. It is as large as it was: it can
    /// have got another size, or other letters, since the hand took it.
    Move { to: Point, shift: Point },
    /// A line or a polygon with these points.
    Points(Arc<[Point]>),
    Look(Look),
    Remove,
    /// A text whose box has its upper left corner there and is so wide, while a hand pulls at that: its letters go to other
    /// lines, in the size that they have. Only a `Presence` has it. What comes of it for the drawing is a `DrawOp::Text`,
    /// from the machine of the hand, for not every other one has the font.
    Box { at: Point, width: i32 },
}

/// What a text says, and how its letters were set: with these a machine that has the font sets them again, in lines of
/// another length, in another size, or with other words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    pub text: Arc<str>,
    /// The font by its name, and the size of the letters in pixels.
    pub font: Arc<str>,
    pub size: u16,
    /// How long a line gets. The box is as wide once somebody chose its width, and until then as wide as the longest line.
    pub room: i32,
    /// The box round the lines.
    pub area: Area,
}
/// The most characters of a text, and the most bytes that they take.
pub const MAX_LETTERS: usize = 2000;
pub const MAX_TEXT: usize = 4 * MAX_LETTERS;
/// The largest letters that a text can say it has, and the longest line. Whoever sets it draws each of its letters once.
pub const MAX_SIZE: u16 = 256;
pub const MAX_ROOM: i32 = 16_000;
/// The most bytes of letters in all parts of a text.
pub const MAX_COVERAGE: usize = 8 << 20;
impl Words {
    pub fn valid(&self) -> bool {
        !self.text.is_empty() && self.text.len() <= MAX_TEXT && self.text.chars().count() <= MAX_LETTERS && self.text.chars().all(|c| c == '\n' || !c.is_control())
            && (1..=MAX_NAME).contains(&self.font.len()) && (1..=MAX_SIZE).contains(&self.size) && (1..=MAX_ROOM).contains(&self.room)
            && !self.area.is_empty() && self.area.w <= self.room && is_near(self.area)
    }
}

/// What becomes of some rows of the tree of layers: of things, and of groups, which are things that paint nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// They lie there, in the order that they have, each group with all that is in it.
    Lay(Place),
    /// They lie in a new group of that name, where the topmost of them was. Its number is the operation's.
    Group(Arc<[u8]>),
    /// Nobody sees them, or everybody again.
    Hide(bool),
    /// Nobody changes them, or everybody again.
    Lock(bool),
    /// The first of them has that name, or with an empty one the name that says what it is.
    Name(Arc<[u8]>),
    /// They are gone. What is left of a group that goes lies where the group was.
    Remove,
    /// They lie so far from where they were on the drawing, each group with all that is in it, and what they are painted with
    /// goes along.
    Move(Point),
}
/// Where rows go in the tree, by a row that is there: on top in that group, or just over or under that row, in its group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place { Into(Id), Over(Id), Under(Id) }
/// Whose things somebody looks at: those that one of these people made, that one of them changed, either, or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By { Made, Changed, Touched, Untouched }

/// What comes after a part of a drawing (`DrawOp::Put`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    /// Another part.
    More,
    /// Nothing, and all of the drawing is paper: a background, which no hand takes.
    Paper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawOp {
    /// A whole stroke of the pen, the brush, or the eraser, by the tool's number in `Presence`. One with more points
    /// than an operation carries goes on in the next: `part` says how many operations before this one it began, and
    /// 0 that it begins here.
    Stroke { gesture: u32, part: u32, tool: u8, look: Look, points: Arc<[Point]> },
    /// A line, a rectangle, a circle, or a polygon: its two points, or a polygon's corners, the last of which joins
    /// the first.
    Shape { gesture: u32, tool: u8, look: Look, points: Arc<[Point]> },
    Fill { gesture: u32, at: Point, paint: Paint },
    /// Some rows of a text, as its writer's machine drew the letters, so that nobody else needs the font: how much
    /// of each pixel of `area` they cover (`crate::coverage`), which every copy of the operation shares. `part` is as
    /// a stroke's.
    Letters { gesture: u32, part: u32, paint: Paint, area: Area, coverage: Arc<[u8]> },
    /// The same for a text that can be set again. With its last part come its `words`, and nothing of it is there before
    /// that. It is a new thing, or takes the place of the letters and the words that the text `of` has.
    Text { gesture: u32, part: u32, of: Option<Id>, paint: Paint, words: Option<Arc<Words>>, area: Area, coverage: Arc<[u8]> },
    Change { thing: Id, change: Change },
    /// It draws nothing: what stays in the log of an operation that an undo took back (`crate::forget`).
    Begin { gesture: u32 },
    /// A drawing in the bytes that a file has of it, which becomes the paper, as a template does. `part` is
    /// as a stroke's. Nothing of it is there before its last part, and then it lies under all that others drew meanwhile.
    Put { gesture: u32, part: u32, rest: Rest, bytes: Arc<[u8]> },
    /// What the paint of a texture that somebody made stands for, in the bytes of that (`docs/guskit-format.md`), which comes
    /// before anything that is drawn with it. It draws nothing, and no Undo takes it back.
    Texture { paint: Paint, bytes: Arc<[u8]> },
    /// Everything painted with a texture of the same family as this one, a change of which it is, is painted with it now.
    Swap { gesture: u32, to: Paint },
    Undo,
    /// More rows than an operation carries go in several of one gesture.
    Rows { gesture: u32, rows: Arc<[Id]>, row: Row },
    /// The next operation of the same gesture, a fill or a stroke of the eraser, leaves alone what its user does not see:
    /// all things but those that these people made, changed, or did not touch.
    Veil { gesture: u32, by: By, names: Vec<Vec<u8>> },
    /// Who does what comes next from this side, and when, in seconds since 1970. Only the host says so, from the name with
    /// which somebody joined and by its own clock. It draws nothing, and no Undo takes it back.
    Sign { name: Vec<u8>, time: u32 },
}
impl DrawOp {
    /// What everything that one Undo takes back shares: the parts of a stroke or of a text, or all of a picture.
    pub fn gesture(&self) -> Option<u32> {
        match self {
            Self::Stroke { gesture, .. } | Self::Shape { gesture, .. } | Self::Fill { gesture, .. } | Self::Letters { gesture, .. } | Self::Text { gesture, .. } | Self::Begin { gesture } | Self::Put { gesture, .. } | Self::Rows { gesture, .. } | Self::Veil { gesture, .. } | Self::Swap { gesture, .. } => Some(*gesture),
            _ => None,
        }
    }
    /// The same operation as a part of that gesture.
    pub fn of(mut self, of: u32) -> Self {
        if let Self::Stroke { gesture, .. } | Self::Shape { gesture, .. } | Self::Fill { gesture, .. } | Self::Letters { gesture, .. } | Self::Text { gesture, .. } | Self::Begin { gesture } | Self::Put { gesture, .. } | Self::Rows { gesture, .. } | Self::Veil { gesture, .. } | Self::Swap { gesture, .. } = &mut self { *gesture = of; }
        self
    }
}
/// How many built-in textures there are; 0 is a plain color.
pub const TEXTURES: u8 = 12;
/// The numbers of textures that people made. The color of such a paint is the rest of the texture's name.
pub const OWN: core::ops::RangeInclusive<u8> = 128..=251;
/// The most bytes of one.
pub const MAX_RECIPE: usize = 2300;
/// The widest line, in pixels.
pub const MAX_WIDTH: u8 = 100;
/// How many styles a shape comes in: an outline, filled, and filled with an outline.
pub const STYLES: u8 = 3;
/// The highest number of a tool.
pub const LAST_TOOL: u8 = 10;
/// The most corners of a polygon that somebody draws, and the most points of any shape: a template's have more.
pub const MAX_CORNERS: usize = 200;
/// The most points of a shape, of a part of a stroke, and of a stroke in progress that a message carries. As many as
/// far apart as can be fit in it.
pub const MAX_POINTS: usize = 2048;
/// The most bytes of a part of a drawing that a message carries, and of a whole drawing in such parts.
pub const MAX_PART: usize = 60_000;
pub const MAX_PUT: usize = 14 << 20;
/// The most rows of the tree that an operation has: so many of any numbers fit in a message.
pub const MAX_ROWS: usize = 8000;
/// The most people that a `Veil` names.
pub const MAX_VEIL: usize = 64;
/// Whether a line can be that wide.
pub fn is_width(width: u8) -> bool { (1..=MAX_WIDTH).contains(&width) }
/// Where somebody points and what they are drawing: no part of the drawing. Each one replaces the
/// one before it, so a receiver that gets only some of them still shows the newest state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presence {
    /// The image's pixel under the pointer, while it is on the image.
    pub at: Option<Point>,
    pub tool: u8,
    /// How wide the tool's line is, and the style of its shapes.
    pub width: u8,
    pub style: u8,
    pub paint: Paint,
    /// The stroke in progress, from its press; empty without one. A polygon has the corners set so
    /// far and where the next one would go, and a hand that pulls has its press and where it is now.
    pub points: Vec<Point>,
    /// The thing in hand, and how it is now.
    pub held: Option<(Id, Change)>,
    /// What the hand is seen with, by a number that the program gives it: 0 is the plain pointer, and so is one that the
    /// receiver does not know.
    pub hold: u8,
    /// What the hand did last that is over at once, as a key that strikes: its kind in the upper three bits, and a
    /// number in the others that is another one each time. Kind 7 is nothing that happened: the number is the shirt's.
    pub beat: u8,
}
impl Default for Presence {
    /// Nobody there, with nothing in hand.
    fn default() -> Self {
        Self { at: None, tool: 0, width: 1, style: 0, paint: Paint { texture: 0, color: [0; 3] }, points: Vec::new(), held: None, hold: 0, beat: 0 }
    }
}

/// Whether a box is one that a message and a file can say, with all of it at most `FAR` from 0.
pub fn is_near(a: Area) -> bool { [a.x, a.y, a.x.saturating_add(a.w), a.y.saturating_add(a.h)].iter().all(|n| (-FAR..=FAR).contains(n)) && a.w <= FAR && a.h <= FAR }
/// What a session takes of what somebody sends: all that a Gus Kit can draw. The drawing has no size, so none of it goes
/// by what anybody's window shows.
impl Change {
    /// Whether a thing can become that.
    pub fn valid(&self) -> bool {
        match self {
            Self::Place { to, .. } => !to.is_empty() && is_near(*to),
            Self::Move { to, .. } => is_near(Area::new(to.0, to.1, 1, 1)),
            Self::Points(points) => points.len() >= 2 && Area::round(points.iter().copied()).is_some_and(is_near),
            Self::Look(look) => look.valid(),
            Self::Remove => true,
            Self::Box { at, width } => (1..=MAX_ROOM).contains(width) && is_near(Area::new(at.0, at.1, *width, 1)),
        }
    }
}
impl DrawOp {
    pub fn valid(&self) -> bool {
        let near = |points: &[Point]| Area::round(points.iter().copied()).is_some_and(is_near);
        match self {
            Self::Stroke { gesture, tool, look, points, .. } => *gesture != 0 && matches!(tool, 0 | 1 | 6) && look.valid() && look.line.is_some() && near(points),
            Self::Shape { gesture, tool, look, points } => {
                let corners = match tool { 2..=4 => 2..=2, 9 => 2..=MAX_POINTS, _ => return false };
                *gesture != 0 && corners.contains(&points.len()) && look.valid() && near(points) && match points[..] {
                    // A circle goes round its first point as far away as the other one is, which is less than this.
                    [(x, y), to] if *tool == 4 => { let r = (to.0 - x).abs() + (to.1 - y).abs(); is_near(Area::new(x - r, y - r, 2 * r + 1, 2 * r + 1)) }
                    _ => true,
                }
            }
            Self::Letters { gesture, area, coverage, .. } | Self::Text { gesture, area, coverage, .. } => {
                let size = |n: i32| u16::try_from(n).unwrap_or(0);
                *gesture != 0 && crate::coverage::fits(coverage, size(area.w), size(area.h)) && is_near(*area)
                    && !matches!(self, Self::Text { words: Some(words), .. } if !words.valid())
            }
            Self::Fill { gesture, at, .. } => *gesture != 0 && near(&[*at]),
            Self::Change { change: Change::Box { .. }, .. } => false,
            Self::Change { change, .. } => change.valid(),
            Self::Begin { gesture } => *gesture != 0,
            // What the bytes say is looked at once all of them are there.
            Self::Put { gesture, bytes, .. } => *gesture != 0 && (1..=MAX_PART).contains(&bytes.len()),
            Self::Texture { paint, bytes } => OWN.contains(&paint.texture) && (1..=MAX_RECIPE).contains(&bytes.len()),
            Self::Swap { gesture, to, .. } => *gesture != 0 && OWN.contains(&to.texture),
            Self::Undo => true,
            Self::Rows { gesture, rows, row } => *gesture != 0 && rows.len() <= MAX_ROWS && match row { Row::Group(name) | Row::Name(name) => name.len() <= MAX_NAME, Row::Move(by) => near(&[*by]), _ => true },
            Self::Veil { gesture, names, .. } => *gesture != 0 && names.len() <= MAX_VEIL && names.iter().all(|name| name.len() <= MAX_NAME),
            // Nobody signs for somebody else, or in another time than the host's.
            Self::Sign { .. } => false,
        }
    }
}
impl Presence {
    pub fn valid(&self) -> bool {
        self.tool <= LAST_TOOL && is_width(self.width) && self.style < STYLES && self.at.iter().chain(&self.points).all(|&at| is_near(Area::new(at.0, at.1, 0, 0)))
            && self.held.as_ref().is_none_or(|(_, change)| change.valid())
    }
}
/// Where somebody looks: the place in the middle of the window, and the zoom, in 256ths of true size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sight { pub at: Point, pub zoom: u32 }
impl Default for Sight { fn default() -> Self { Self { at: (0, 0), zoom: 256 } } }
impl Look {
    fn valid(&self) -> bool {
        // A template on a large canvas has wider lines than anybody chooses.
        self.width > 0 && (self.line.is_some() || self.inside.is_some()) && self.edge.is_none_or(|(by, _)| by > 0)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Hello {
        version: u16,
        name: Vec<u8>,
    },
    /// Where the host looks, for the guest to begin there, and how many bytes the drawing takes that `SyncChunk`
    /// brings.
    Welcome {
        peer: u8,
        sight: Sight,
        bytes: u32,
    },
    JoinRefused {
        reason: Vec<u8>,
    },
    SyncChunk {
        offset: u32,
        data: Vec<u8>,
    },
    /// The drawing is whole: its picture came before this, and so did each `Apply` that the log had.
    SyncEnd,
    Op {
        local: u32,
        op: DrawOp,
    },
    Ack {
        local: u32,
        global: u64,
    },
    Refused {
        local: u32,
        reason: Vec<u8>,
    },
    Apply {
        global: u64,
        peer: u8,
        local: u32,
        op: DrawOp,
    },
    PeerJoined {
        peer: u8,
        name: Vec<u8>,
    },
    PeerLeft {
        peer: u8,
        reason: Vec<u8>,
    },
    Bye,
    /// `peer` is whose presence it is; the host sets it.
    Presence {
        peer: u8,
        presence: Presence,
    },
    /// The answer to one `Presence` of `peer`, which makes room for the next.
    Seen {
        peer: u8,
    },
    /// What is open there? It makes a line (`crate::line`) of the connection: whoever asks joins nothing by it, and each
    /// side then tells the other what is open. `key` is a number that each running Gus Kit chose for itself. `ready` says that
    /// a new Gus Kit lies there already, so that this one has only to be reopened. What another version has after these two
    /// is left out, here and in the answer, so that both sides learn at least that.
    Ask {
        version: u16,
        ready: bool,
        key: u64,
        name: Vec<u8>,
    },
    /// The drawings that are open here, and which of all drawings the user looks at: the answer, and each time either
    /// changes. `shirt` is the number of the color that the user chose, up to 127, in the bits above `ready`, which a side
    /// from before the shirts leaves out.
    Answer {
        version: u16,
        ready: bool,
        shirt: u8,
        key: u64,
        looks: Looks,
        drawings: Vec<Open>,
    },
    /// What follows on this line belongs to a visit of a drawing, until the next of these. `own` says that the drawing
    /// is the sender's; whoever visits numbers the visits.
    On {
        own: bool,
        visit: u32,
        drawing: u32,
    },
}
/// A drawing that somebody has open, by its number there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open { pub id: u32, pub name: Vec<u8> }
/// Which drawing somebody looks at, as one who has a line to another one says it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Looks {
    /// None: the window is hidden.
    #[default] Nowhere,
    /// One of the sender's own.
    Mine(u32),
    /// One of whoever reads this.
    Yours(u32),
    /// One of somebody else's, by that member's name.
    Of(Vec<u8>, u32),
}
/// An answer has at most so many drawings, and so many bytes in a name.
pub const MAX_OPEN: usize = 64;
pub const MAX_NAME: usize = 64;
fn put_name(name: &[u8], b: &mut Vec<u8>) {
    let name = &name[..name.len().min(MAX_NAME)];
    b.push(name.len() as u8);
    b.extend_from_slice(name);
}
/// A whole number in as few bytes as it needs: seven bits in each, the lowest first, and the eighth says that
/// another follows. Its sign is the lowest bit of all.
pub fn put_int(n: i32, b: &mut Vec<u8>) { put_count((n << 1 ^ n >> 31) as u32, b); }
/// The same for one that is never below 0.
pub fn put_count(mut n: u32, b: &mut Vec<u8>) {
    while n > 127 { b.push(n as u8 | 128); n >>= 7; }
    b.push(n as u8);
}
fn put_point((x, y): Point, b: &mut Vec<u8>) { put_int(x, b); put_int(y, b); }
/// Points, after how many there are, each by how far it lies from the one before.
pub fn put_points(points: &[Point], b: &mut Vec<u8>) {
    put_count(points.len() as u32, b);
    let mut last = (0, 0);
    for &(x, y) in points {
        put_point((x.wrapping_sub(last.0), y.wrapping_sub(last.1)), b);
        last = (x, y);
    }
}
pub fn put_area(a: Area, b: &mut Vec<u8>) { put_point((a.x, a.y), b); put_point((a.w, a.h), b); }
pub fn put_paint(p: Paint, b: &mut Vec<u8>) { b.push(p.texture); b.extend_from_slice(&p.color); }
pub fn put_look(l: &Look, b: &mut Vec<u8>) {
    b.extend_from_slice(&[l.width, u8::from(l.line.is_some()) | u8::from(l.inside.is_some()) << 1 | u8::from(l.edge.is_some()) << 2]);
    for paint in [l.line, l.inside].into_iter().flatten() { put_paint(paint, b); }
    if let Some((by, paint)) = l.edge { b.push(by); put_paint(paint, b); }
}
fn put_id(id: Id, b: &mut Vec<u8>) { b.push(id.peer); put_count(id.local, b); }
fn put_change(v: &Change, b: &mut Vec<u8>) {
    match v {
        Change::Place { to, shift } => { b.push(1); put_area(*to, b); put_point(*shift, b); }
        Change::Points(points) => { b.push(2); put_points(points, b); }
        Change::Look(look) => { b.push(3); put_look(look, b); }
        Change::Remove => b.push(4),
        Change::Box { at, width } => { b.push(5); put_point(*at, b); put_count(*width as u32, b); }
        Change::Move { to, shift } => { b.push(6); put_point(*to, b); put_point(*shift, b); }
    }
}
/// A text's words, as a file has them too.
pub fn put_words(words: &Words, b: &mut Vec<u8>) {
    put_count(words.text.len() as u32, b);
    b.extend_from_slice(words.text.as_bytes());
    put_name(words.font.as_bytes(), b);
    put_count(words.size.into(), b);
    put_count(words.room as u32, b);
    put_area(words.area, b);
}
fn put_drawop(v: &DrawOp, b: &mut Vec<u8>) {
    match v {
        DrawOp::Stroke { gesture, part, tool, look, points } => {
            b.push(1);
            put_count(*gesture, b);
            put_count(*part, b);
            b.push(*tool);
            put_look(look, b);
            put_points(points, b);
        }
        DrawOp::Shape { gesture, tool, look, points } => {
            b.push(2);
            put_count(*gesture, b);
            b.push(*tool);
            put_look(look, b);
            put_points(points, b);
        }
        DrawOp::Fill { gesture, at, paint } => { b.push(3); put_count(*gesture, b); put_point(*at, b); put_paint(*paint, b); }
        DrawOp::Letters { gesture, part, paint, area, coverage } => {
            b.push(4);
            put_count(*gesture, b);
            put_count(*part, b);
            put_paint(*paint, b);
            put_area(*area, b);
            b.extend_from_slice(coverage);
        }
        DrawOp::Text { gesture, part, of, paint, words, area, coverage } => {
            b.push(13);
            put_count(*gesture, b);
            put_count(*part, b);
            b.push(u8::from(of.is_some()) | u8::from(words.is_some()) << 1);
            if let Some(of) = of { put_id(*of, b); }
            put_paint(*paint, b);
            if let Some(words) = words { put_words(words, b); }
            put_area(*area, b);
            b.extend_from_slice(coverage);
        }
        DrawOp::Change { thing, change } => { b.push(5); put_id(*thing, b); put_change(change, b); }
        DrawOp::Begin { gesture } => { b.push(6); put_count(*gesture, b); }
        // 7 was for a new drawing in place of the old one, up to version 7.
        DrawOp::Undo => b.push(8),
        DrawOp::Texture { paint, bytes } => { b.push(20); put_paint(*paint, b); b.extend_from_slice(bytes); }
        DrawOp::Swap { gesture, to } => { b.push(21); put_count(*gesture, b); put_paint(*to, b); }
        DrawOp::Put { gesture, part, rest, bytes } => { b.push(9); put_count(*gesture, b); put_count(*part, b); b.push(*rest as u8); b.extend_from_slice(bytes); }
        DrawOp::Rows { gesture, rows, row } => {
            b.push(10);
            put_count(*gesture, b);
            put_ids(rows, b);
            match row {
                Row::Lay(place) => { let (tag, id) = match place { Place::Into(id) => (1, id), Place::Over(id) => (2, id), Place::Under(id) => (3, id) }; b.push(tag); put_id(*id, b); }
                Row::Group(name) => { b.push(4); put_name(name, b); }
                Row::Hide(on) => b.extend_from_slice(&[5, u8::from(*on)]),
                Row::Lock(on) => b.extend_from_slice(&[6, u8::from(*on)]),
                Row::Name(name) => { b.push(7); put_name(name, b); }
                Row::Remove => b.push(8),
                Row::Move(by) => { b.push(9); put_point(*by, b); }
            }
        }
        DrawOp::Veil { gesture, by, names } => {
            b.push(11);
            put_count(*gesture, b);
            b.extend_from_slice(&[*by as u8, names.len().min(MAX_VEIL) as u8]);
            for name in names.iter().take(MAX_VEIL) { put_name(name, b); }
        }
        DrawOp::Sign { name, time } => { b.push(12); put_name(name, b); b.extend_from_slice(&time.to_le_bytes()); }
    }
}
/// The numbers of some things: how many, and in stretches of one person's that person, how many, and by how much each is
/// farther than the one before it.
fn put_ids(ids: &[Id], b: &mut Vec<u8>) {
    put_count(ids.len() as u32, b);
    for of in ids.chunk_by(|a, b| a.peer == b.peer) {
        b.push(of[0].peer);
        put_count(of.len() as u32, b);
        let mut last = 0u32;
        for id in of { put_int(id.local.wrapping_sub(last) as i32, b); last = id.local; }
    }
}
fn put_message(v: &Message, b: &mut Vec<u8>) -> u8 {
    match v {
        Message::Hello { version, name } => {
            b.extend_from_slice(&version.to_le_bytes());
            b.extend_from_slice(name);
            1
        }
        Message::Welcome { peer, sight, bytes } => {
            b.push(*peer);
            put_point(sight.at, b);
            for n in [sight.zoom, *bytes] { b.extend_from_slice(&n.to_le_bytes()); }
            2
        }
        Message::JoinRefused { reason } => {
            b.extend_from_slice(reason);
            3
        }
        Message::SyncChunk { offset, data } => {
            b.extend_from_slice(&offset.to_le_bytes());
            b.extend_from_slice(data);
            4
        }
        Message::SyncEnd => 5,
        Message::Op { local, op } => {
            b.extend_from_slice(&local.to_le_bytes());
            put_drawop(op, b);
            6
        }
        Message::Ack { local, global } => {
            b.extend_from_slice(&local.to_le_bytes());
            b.extend_from_slice(&global.to_le_bytes());
            7
        }
        Message::Refused { local, reason } => {
            b.extend_from_slice(&local.to_le_bytes());
            b.extend_from_slice(reason);
            8
        }
        Message::Apply {
            global,
            peer,
            local,
            op,
        } => {
            b.extend_from_slice(&global.to_le_bytes());
            b.push(*peer);
            b.extend_from_slice(&local.to_le_bytes());
            put_drawop(op, b);
            9
        }
        Message::PeerJoined { peer, name } => {
            b.push(*peer);
            b.extend_from_slice(name);
            10
        }
        Message::PeerLeft { peer, reason } => {
            b.push(*peer);
            b.extend_from_slice(reason);
            11
        }
        Message::Bye => 12,
        Message::Presence { peer, presence: p } => {
            b.push(*peer);
            b.extend_from_slice(&[u8::from(p.at.is_some()) | u8::from(p.held.is_some()) << 1, p.tool, p.width, p.style, p.hold, p.beat]);
            put_paint(p.paint, b);
            if let Some(at) = p.at { put_point(at, b); }
            put_points(&p.points, b);
            if let Some((id, change)) = &p.held { put_id(*id, b); put_change(change, b); }
            13
        }
        Message::Seen { peer } => {
            b.push(*peer);
            14
        }
        Message::Ask { version, ready, key, name } => {
            b.extend_from_slice(&version.to_le_bytes());
            b.push(u8::from(*ready));
            b.extend_from_slice(&key.to_le_bytes());
            put_name(name, b);
            15
        }
        Message::Answer { version, ready, shirt, key, looks, drawings } => {
            b.extend_from_slice(&version.to_le_bytes());
            b.push(u8::from(*ready) | shirt << 1);
            b.extend_from_slice(&key.to_le_bytes());
            match looks {
                Looks::Nowhere => b.push(0),
                Looks::Mine(id) => { b.push(1); put_count(*id, b); }
                Looks::Yours(id) => { b.push(2); put_count(*id, b); }
                Looks::Of(name, id) => { b.push(3); put_name(name, b); put_count(*id, b); }
            }
            b.push(drawings.len().min(MAX_OPEN) as u8);
            for Open { id, name } in drawings.iter().take(MAX_OPEN) {
                put_count(*id, b);
                put_name(name, b);
            }
            16
        }
        Message::On { own, visit, drawing } => {
            b.push(u8::from(*own));
            put_count(*visit, b);
            put_count(*drawing, b);
            17
        }
    }
}
/// Takes the values from a message, or from the drawing of a file, one after another.
#[derive(Clone)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self { Self { bytes, pos: 0 } }
    pub fn is_done(&self) -> bool { self.pos == self.bytes.len() }
    pub fn count(&mut self) -> Result<u32, DecodeError> {
        let mut n = 0u32;
        for i in 0..5 {
            let byte = self.u8()?;
            // The fifth byte has the four highest bits, and nothing follows it.
            if i == 4 && byte > 15 { break; }
            n |= u32::from(byte & 127) << (7 * i);
            if byte < 128 { return Ok(n); }
        }
        Err(DecodeError::BadValue)
    }
    pub fn int(&mut self) -> Result<i32, DecodeError> { let n = self.count()?; Ok((n >> 1) as i32 ^ -((n & 1) as i32)) }
    /// A place that is not too far.
    pub fn point(&mut self) -> Result<Point, DecodeError> { near((self.int()?, self.int()?)) }
    /// At most `most` points, after how many there are.
    pub fn points(&mut self, most: usize) -> Result<Vec<Point>, DecodeError> {
        let count = self.count()? as usize;
        // Each takes two bytes at least.
        if count > most || count > (self.bytes.len() - self.pos) / 2 { return Err(if count > most { DecodeError::BadValue } else { DecodeError::BadLength }); }
        let (mut points, mut last) = (Vec::with_capacity(count), (0i32, 0i32));
        for _ in 0..count {
            last = near((last.0.wrapping_add(self.int()?), last.1.wrapping_add(self.int()?)))?;
            points.push(last);
        }
        Ok(points)
    }
    pub fn area(&mut self) -> Result<Area, DecodeError> {
        let ((x, y), (w, h)) = (self.point()?, self.point()?);
        if w < 1 || h < 1 { return Err(DecodeError::BadValue); }
        Ok(Area::new(x, y, w, h))
    }
    pub fn paint(&mut self) -> Result<Paint, DecodeError> {
        let texture = Some(self.u8()?).filter(|n| *n < TEXTURES || OWN.contains(n)).ok_or(DecodeError::BadValue)?;
        Ok(Paint { texture, color: self.array()? })
    }
    pub fn look(&mut self) -> Result<Look, DecodeError> {
        let [width, has] = self.array()?;
        if has > 7 { return Err(DecodeError::BadValue); }
        let line = if has & 1 != 0 { Some(self.paint()?) } else { None };
        let inside = if has & 2 != 0 { Some(self.paint()?) } else { None };
        let edge = if has & 4 != 0 { Some((self.u8()?, self.paint()?)) } else { None };
        Some(Look { width, line, inside, edge }).filter(Look::valid).ok_or(DecodeError::BadValue)
    }
    fn id(&mut self) -> Result<Id, DecodeError> { Ok(Id { peer: self.u8()?, local: self.count()? }) }
    fn ids(&mut self) -> Result<Vec<Id>, DecodeError> {
        let count = self.count()? as usize;
        if count > MAX_ROWS { return Err(DecodeError::BadValue); }
        let mut ids = Vec::new();
        while ids.len() < count {
            let (peer, many) = (self.u8()?, self.count()? as usize);
            if many == 0 || many > count - ids.len() { return Err(DecodeError::BadValue); }
            let mut last = 0u32;
            for _ in 0..many { last = last.wrapping_add(self.int()? as u32); ids.push(Id { peer, local: last }); }
        }
        Ok(ids)
    }
    fn flag(&mut self) -> Result<bool, DecodeError> { match self.u8()? { 0 => Ok(false), 1 => Ok(true), _ => Err(DecodeError::BadValue) } }
    fn change(&mut self) -> Result<Change, DecodeError> {
        Ok(match self.u8()? {
            1 => Change::Place { to: self.area()?, shift: self.point()? },
            2 => Change::Points(self.points(MAX_POINTS)?.into()),
            3 => Change::Look(self.look()?),
            4 => Change::Remove,
            5 => Change::Box { at: self.point()?, width: self.count()?.min(i32::MAX as u32) as i32 },
            6 => Change::Move { to: self.point()?, shift: self.point()? },
            tag => return Err(DecodeError::UnknownType(tag)),
        })
    }
    pub fn words(&mut self) -> Result<Words, DecodeError> {
        let long = self.count()? as usize;
        if long > MAX_TEXT { return Err(DecodeError::BadValue); }
        let text = |bytes: &[u8]| core::str::from_utf8(bytes).map(Arc::from).map_err(|_| DecodeError::BadValue);
        let words = Words {
            text: text(self.take(long)?)?, font: text(&get_name(self)?)?, size: self.count()?.try_into().map_err(|_| DecodeError::BadValue)?,
            room: self.count()?.try_into().map_err(|_| DecodeError::BadValue)?, area: self.area()?,
        };
        Some(words).filter(Words::valid).ok_or(DecodeError::BadValue)
    }
    /// The rest of a message: how much letters cover of each pixel of an area.
    fn coverage(&mut self, area: Area) -> Result<Arc<[u8]>, DecodeError> {
        let coverage = self.rest();
        let size = |n: i32| u16::try_from(n).map_err(|_| DecodeError::BadValue);
        if !crate::coverage::fits(coverage, size(area.w)?, size(area.h)?) { return Err(DecodeError::BadValue); }
        Ok(coverage.into())
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let part = self.bytes[self.pos..].get(..n).ok_or(DecodeError::BadLength)?;
        self.pos += n;
        Ok(part)
    }
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let end = self.pos.checked_add(N).ok_or(DecodeError::BadLength)?;
        let bytes = self
            .bytes
            .get(self.pos..end)
            .ok_or(DecodeError::BadLength)?;
        self.pos = end;
        bytes.try_into().map_err(|_| DecodeError::BadLength)
    }
    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.array::<1>()?[0])
    }
    fn rest(&mut self) -> &'a [u8] {
        let rest = &self.bytes[self.pos..];
        self.pos = self.bytes.len();
        rest
    }
}
fn near(at: Point) -> Result<Point, DecodeError> {
    if (-FAR..=FAR).contains(&at.0) && (-FAR..=FAR).contains(&at.1) { Ok(at) } else { Err(DecodeError::BadValue) }
}
fn get_drawop(r: &mut Reader<'_>) -> Result<DrawOp, DecodeError> {
    Ok(match r.u8()? {
        1 => DrawOp::Stroke { gesture: r.count()?, part: r.count()?, tool: r.u8()?, look: r.look()?, points: r.points(MAX_POINTS)?.into() },
        2 => DrawOp::Shape { gesture: r.count()?, tool: r.u8()?, look: r.look()?, points: r.points(MAX_POINTS)?.into() },
        3 => DrawOp::Fill { gesture: r.count()?, at: r.point()?, paint: r.paint()? },
        4 => {
            let (gesture, part, paint, area) = (r.count()?, r.count()?, r.paint()?, r.area()?);
            DrawOp::Letters { gesture, part, paint, area, coverage: r.coverage(area)? }
        }
        13 => {
            let (gesture, part, has) = (r.count()?, r.count()?, r.u8()?);
            if has > 3 { return Err(DecodeError::BadValue); }
            let of = if has & 1 != 0 { Some(r.id()?) } else { None };
            let paint = r.paint()?;
            let words = if has & 2 != 0 { Some(r.words()?.into()) } else { None };
            let area = r.area()?;
            DrawOp::Text { gesture, part, of, paint, words, area, coverage: r.coverage(area)? }
        }
        5 => DrawOp::Change { thing: r.id()?, change: r.change()? },
        6 => DrawOp::Begin { gesture: r.count()? },
        8 => DrawOp::Undo,
        20 => DrawOp::Texture { paint: r.paint()?, bytes: r.rest().into() },
        21 => DrawOp::Swap { gesture: r.count()?, to: r.paint()? },
        9 => DrawOp::Put { gesture: r.count()?, part: r.count()?, rest: match r.u8()? { 0 => Rest::More, 1 => Rest::Paper, _ => return Err(DecodeError::BadValue) }, bytes: r.rest().into() },
        10 => DrawOp::Rows { gesture: r.count()?, rows: r.ids()?.into(), row: match r.u8()? {
            1 => Row::Lay(Place::Into(r.id()?)),
            2 => Row::Lay(Place::Over(r.id()?)),
            3 => Row::Lay(Place::Under(r.id()?)),
            4 => Row::Group(get_name(r)?.into()),
            5 => Row::Hide(r.flag()?),
            6 => Row::Lock(r.flag()?),
            7 => Row::Name(get_name(r)?.into()),
            8 => Row::Remove,
            9 => Row::Move(r.point()?),
            tag => return Err(DecodeError::UnknownType(tag)),
        } },
        11 => {
            let (gesture, by) = (r.count()?, match r.u8()? { 0 => By::Made, 1 => By::Changed, 2 => By::Touched, 3 => By::Untouched, _ => return Err(DecodeError::BadValue) });
            let count = r.u8()?;
            if usize::from(count) > MAX_VEIL { return Err(DecodeError::BadValue); }
            DrawOp::Veil { gesture, by, names: (0..count).map(|_| get_name(r)).collect::<Result<_, _>>()? }
        }
        12 => DrawOp::Sign { name: get_name(r)?, time: u32::from_le_bytes(r.array()?) },
        tag => return Err(DecodeError::UnknownType(tag)),
    })
}
fn get_presence(r: &mut Reader<'_>) -> Result<Presence, DecodeError> {
    let [has, tool, width, style, hold, beat] = r.array()?;
    if has > 3 { return Err(DecodeError::BadValue); }
    let paint = r.paint()?;
    let at = if has & 1 != 0 { Some(r.point()?) } else { None };
    let points = r.points(MAX_POINTS)?;
    let held = if has & 2 != 0 { Some((r.id()?, r.change()?)) } else { None };
    Ok(Presence { at, tool, width, style, paint, points, held, hold, beat })
}
fn get_message(tag: u8, r: &mut Reader<'_>) -> Result<Message, DecodeError> {
    Ok(match tag {
        1 => Message::Hello {
            version: u16::from_le_bytes(r.array()?),
            name: r.rest().to_vec(),
        },
        2 => Message::Welcome {
            peer: r.u8()?,
            sight: Sight { at: r.point()?, zoom: u32::from_le_bytes(r.array()?) },
            bytes: u32::from_le_bytes(r.array()?),
        },
        3 => Message::JoinRefused {
            reason: r.rest().to_vec(),
        },
        4 => Message::SyncChunk {
            offset: u32::from_le_bytes(r.array()?),
            data: r.rest().to_vec(),
        },
        5 => Message::SyncEnd,
        6 => Message::Op {
            local: u32::from_le_bytes(r.array()?),
            op: get_drawop(r)?,
        },
        7 => Message::Ack {
            local: u32::from_le_bytes(r.array()?),
            global: u64::from_le_bytes(r.array()?),
        },
        8 => Message::Refused {
            local: u32::from_le_bytes(r.array()?),
            reason: r.rest().to_vec(),
        },
        9 => Message::Apply {
            global: u64::from_le_bytes(r.array()?),
            peer: r.u8()?,
            local: u32::from_le_bytes(r.array()?),
            op: get_drawop(r)?,
        },
        10 => Message::PeerJoined {
            peer: r.u8()?,
            name: r.rest().to_vec(),
        },
        11 => Message::PeerLeft {
            peer: r.u8()?,
            reason: r.rest().to_vec(),
        },
        12 => Message::Bye,
        13 => Message::Presence {
            peer: r.u8()?,
            presence: get_presence(r)?,
        },
        14 => Message::Seen { peer: r.u8()? },
        15 => {
            let (version, ready, _) = get_version(r)?;
            if version != crate::host::VERSION { r.rest(); return Ok(Message::Ask { version, ready, key: 0, name: Vec::new() }); }
            Message::Ask { version, ready, key: u64::from_le_bytes(r.array()?), name: get_name(r)? }
        }
        16 => {
            let (version, ready, shirt) = get_version(r)?;
            if version != crate::host::VERSION { r.rest(); return Ok(Message::Answer { version, ready, shirt: 0, key: 0, looks: Looks::Nowhere, drawings: Vec::new() }); }
            let key = u64::from_le_bytes(r.array()?);
            let looks = match r.u8()? {
                0 => Looks::Nowhere,
                1 => Looks::Mine(r.count()?),
                2 => Looks::Yours(r.count()?),
                3 => Looks::Of(get_name(r)?, r.count()?),
                _ => return Err(DecodeError::BadValue),
            };
            Message::Answer { version, ready, shirt, key, looks, drawings: get_open(r)? }
        }
        17 => Message::On { own: match r.u8()? { 0 => false, 1 => true, _ => return Err(DecodeError::BadValue) }, visit: r.count()?, drawing: r.count()? },
        _ => return Err(DecodeError::UnknownType(tag)),
    })
}

/// The first version that says whether a new Gus Kit lies there.
pub const TELLS: u16 = 15;
/// The version of a question or an answer, and the byte that every version from `TELLS` on has next: whether a new Gus Kit lies
/// there, and above that bit the shirt.
fn get_version(r: &mut Reader<'_>) -> Result<(u16, bool, u8), DecodeError> {
    let version = u16::from_le_bytes(r.array()?);
    let byte = if version >= TELLS { r.u8()? } else { 0 };
    Ok((version, byte & 1 != 0, byte >> 1))
}
fn get_name(r: &mut Reader<'_>) -> Result<Vec<u8>, DecodeError> {
    let len = usize::from(r.u8()?);
    if len > MAX_NAME { return Err(DecodeError::BadValue); }
    Ok(r.take(len)?.to_vec())
}
fn get_open(r: &mut Reader<'_>) -> Result<Vec<Open>, DecodeError> {
    let count = r.u8()?;
    if usize::from(count) > MAX_OPEN { return Err(DecodeError::BadValue); }
    (0..count).map(|_| Ok(Open { id: r.count()?, name: get_name(r)? })).collect()
}

/// Encode a message, rejecting payloads that cannot fit in the wire length.
pub fn encode(message: &Message) -> Result<Vec<u8>, EncodeError> {
    let mut payload = Vec::new();
    let tag = put_message(message, &mut payload);
    let len = u16::try_from(payload.len()).map_err(|_| EncodeError)?;
    let mut frame = Vec::with_capacity(payload.len() + 4);
    frame.extend_from_slice(&[0xbc, tag]);
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}
/// The tag of the first message, and how many bytes it takes, or `None` until all of them are there.
pub fn peek(bytes: &[u8]) -> Result<Option<(u8, usize)>, DecodeError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    if bytes[0] != 0xbc {
        return Err(DecodeError::BadMagic);
    }
    if bytes.len() < 4 {
        return Ok(None);
    }
    let tag = bytes[1];
    if !(1..=17).contains(&tag) {
        return Err(DecodeError::UnknownType(tag));
    }
    let len = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
    let end = 4 + len;
    Ok((bytes.len() >= end).then_some((tag, end)))
}
/// Decode one frame and return the number of bytes consumed, or wait for more input.
pub fn decode(bytes: &[u8]) -> Result<Option<(Message, usize)>, DecodeError> {
    let Some((tag, end)) = peek(bytes)? else { return Ok(None) };
    let mut r = Reader::new(&bytes[4..end]);
    let message = get_message(tag, &mut r)?;
    if !r.is_done() {
        return Err(DecodeError::BadLength);
    }
    Ok(Some((message, end)))
}
