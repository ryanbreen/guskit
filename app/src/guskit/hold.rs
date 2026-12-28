//! The tool in the hand, over the drawing: the real thing, large, with its point exactly where the pointer is. A hand
//! grabs slime, a pencil writes with one end and rubs out with the other, a brush bends, and a bucket tips. A letter that is
//! typed lies in the paper as metal type leaves it, until the paper has come up again. None of it is part of the drawing.
//!
//! `gus_tools` draws the pictures, on a thread of its own, and `Rack` keeps them on the graphics card. `Carried` is what
//! one person holds: which pictures show it now, and what of the window that changes. A tool that rests is due for
//! nothing. The desktop hides its own pointer over the canvas while a tool shows there (`super::in_hand`), so what
//! follows the hand is this alone.
use super::{canvas::{materials, textures::Paint}, cursors::{color_at, overlap}, libgfx, text::Text, union, view::View, Clip, Surface};
use gus_tools::{Grasp, Hole, Piece, Side, Type, DEPTHS, LEANS, OPENS, PALETTE, TABLE, TIPS};
use bgl::DeclaredFixture;
use libgfx::{blit::Texture, surface::Format};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

type Rgb = [u8; 3];
/// The colors of the pencil and of the brush's handle in this user's own hand. In another's they have that person's color.
const YELLOW: Rgb = [244, 178, 28];
const LACQUER: Rgb = [110, 24, 26];
/// The most bytes of pictures that are kept. The ones that show stay in any case.
const ROOM: usize = 24 << 20;
/// What was used within that time is in use.
const RECENT: Duration = Duration::from_secs(5);
/// A tool shows while so many places of it are in the view, each of them four units wide and high: about as much as a plain
/// pointer has. With less than that nobody would see where the hand is.
const SEEN: usize = 6;
/// The least time between two steps of what moves by itself.
const FRAME: Duration = Duration::from_millis(16);
/// How long a hand takes to close, and how long it stays open wide after it let go, and on its way there and back.
const CLOSES: f32 = 0.13;
const LETS: [u64; 3] = [50, 210, 270];
/// How long the hole takes to open and to go up the arm, how long the hand takes to slip back into it, and how long until
/// it is closed.
const COMES: f32 = 0.13;
const GOES: [f32; 2] = [0.1, 0.15];
/// How much of the way that a hand goes the hole stays behind, how much of the arm's length that can be, and how soon it is there again.
const TRAILS: (f32, f32, f32) = (0.3, 0.1, 0.07);
/// How far a hand pulls, in units, until one sees that it does, and until it strains.
const FAR: [f32; 2] = [36.0, 130.0];
/// A bucket tips, pours, and comes back.
const POURS: [u64; 3] = [180, 420, 600];
/// A typebar shows for so long, and the frame round the text gives.
const STRIKES: Duration = Duration::from_millis(50);
/// How long after the blow the paper has come up to the next of `DEPTHS`, and all the way at the end.
const RISES: [u64; DEPTHS.len()] = [50, 90, 130, 180, 240, 310];
/// The most dents at a time, of a paste or of many fingers at once.
const DENTS: usize = 8;
/// A key that is held strikes no more often than this, and one that is pressed over and over than this.
pub const REPEATS: Duration = Duration::from_millis(125);
pub const APART: Duration = Duration::from_millis(28);

/// What somebody holds. The numbers are those of `libcollab::wire::Presence::hold`; another one is the plain pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool { Pencil = 1, Brush, Eraser, Bucket, Pulls, Points, Grips, Pushes }
impl Tool {
    pub fn of(number: u8) -> Option<Self> {
        [Self::Pencil, Self::Brush, Self::Eraser, Self::Bucket, Self::Pulls, Self::Points, Self::Grips, Self::Pushes].into_iter().find(|tool| *tool as u8 == number)
    }
}
impl Tool { pub fn is_hand(self) -> bool { matches!(self, Self::Pulls | Self::Points | Self::Grips | Self::Pushes) } }
/// What is over at once: what a key did to the text that is being written, or that the bucket pours. By its number in `Presence::beat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck { Letter = 1, Space, Back, Return, Bell, Pour }
impl Struck { fn of(number: u8) -> Option<Self> { [Self::Letter, Self::Space, Self::Back, Self::Return, Self::Bell, Self::Pour].into_iter().find(|kind| *kind as u8 == number) } }

/// One picture, by what it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key { Hand(Grasp, Side), Arm(Rgb, Side), Hole(Rgb, Side, usize), Pencil(i32, Rgb, Rgb), Eraser(i32, Rgb), Brush(i32, (u8, Rgb), Rgb), Bucket(i32, (u8, Rgb)), Typebar }
impl Key {
    /// Draw it. This takes some tens of milliseconds.
    fn make(self, scale: i32) -> Option<Fresh> {
        const SIDE: i32 = 256;
        let paint = |(texture, color)| Paint { texture, color };
        // A texture is on the brush and in the bucket as on the drawing. One that flows is there as it is at one moment.
        let cloth = |p: Paint| -> Vec<u8> {
            if p.is_plain() { return Vec::new(); }
            let places = (0..SIDE * SIDE).map(|i| (i % SIDE, i / SIDE));
            let colors: Vec<Rgb> = match materials::of(p.material(), p.color) {
                Some(material) => { let mut at = material.clone().moment(0); places.map(|(x, y)| material.shade(at(x, y), materials::held(p.material(), p.color))).collect() }
                None => places.map(|(x, y)| p.fill(x, y)).collect(),
            };
            colors.into_iter().flat_map(|[r, g, b]| [b, g, r, 255]).collect()
        };
        let held = |p: Paint, cloth: &[u8], make: &dyn Fn(gus_tools::Paint) -> gus_tools::Made| make(gus_tools::Paint { color: p.color(), cloth: (!cloth.is_empty()).then_some((cloth, SIDE, SIDE)) });
        let made = match self {
            Self::Hand(grasp, side) => Piece::Hand { grasp, side }.make(scale),
            Self::Arm(color, side) => Piece::Arm { color, side }.make(scale),
            Self::Hole(color, side, open) => Piece::Hole { color, side, open }.make(scale),
            Self::Pencil(lean, lead, lacquer) => Piece::Pencil { lean, lead, lacquer }.make(scale),
            Self::Eraser(lean, lacquer) => Piece::Eraser { lean, lacquer }.make(scale),
            Self::Brush(lean, p, lacquer) => held(paint(p), &cloth(paint(p)), &|paint| Piece::Brush { lean, paint, lacquer }.make(scale)),
            Self::Bucket(tip, p) => held(paint(p), &cloth(paint(p)), &|paint| Piece::Bucket { tip, paint }.make(scale)),
            Self::Typebar => Piece::Typebar.make(scale),
        };
        let (at, size) = (made.picture.at, (made.picture.w, made.picture.h));
        let every = |from: i32, to: i32| (from + 2 * scale..to).step_by(4 * scale as usize);
        let solid = every(0, size.1).flat_map(|y| every(0, size.0).map(move |x| (x, y))).filter(|(x, y)| made.picture.pixels[((y * size.0 + x) * 4 + 3) as usize] > 200).map(|(x, y)| (x - at.0, y - at.1)).collect();
        let image = gus_image::png::Image { width: size.0 as u32, height: size.1 as u32, pixels: made.picture.pixels };
        let image = libimg::Decoded::png(&gus_image::encode::encode(&image).ok()?).ok()?;
        Some(Fresh { image, at, wrist: made.wrist, size, solid })
    }
    /// How unlike another picture of the same thing is, if it is one.
    fn unlike(self, other: Self) -> Option<i32> {
        match (self, other) {
            (Self::Hand(_, a), Self::Hand(_, b)) if a == b => Some(1),
            (Self::Hole(a, side, x), Self::Hole(b, other, y)) if (a, side) == (b, other) => Some(x.abs_diff(y) as i32),
            // Better the color of a moment ago than no tool.
            (Self::Pencil(a, lead, lacquer), Self::Pencil(b, l, q)) if lacquer == q => Some((a - b).abs() + if lead == l { 0 } else { 100 }),
            (Self::Eraser(a, lacquer), Self::Eraser(b, q)) if lacquer == q => Some((a - b).abs()),
            (Self::Brush(a, paint, lacquer), Self::Brush(b, p, q)) if lacquer == q => Some((a - b).abs() + if paint == p { 0 } else { 100 }),
            (Self::Bucket(a, paint), Self::Bucket(b, p)) => Some((a - b).abs() + if paint == p { 0 } else { 100 }),
            _ => None,
        }
    }
}
/// `solid` has the places of it that cover what is below, as seen from its point.
struct Fresh { image: libimg::Decoded<'static>, at: (i32, i32), wrist: (i32, i32), size: (i32, i32), solid: Vec<(i32, i32)> }
struct Ready { texture: Texture, at: (i32, i32), wrist: (i32, i32), size: (i32, i32), solid: Vec<(i32, i32)>, used: Instant }
impl Ready {
    fn bytes(&self) -> usize { (self.size.0 * self.size.1 * 4) as usize }
    /// Whether enough of it is in the view with its point at a place.
    fn is_seen(&self, at: (i32, i32), view: Clip) -> bool {
        let inside = |(x, y): &&(i32, i32)| (view.x..view.x + view.w).contains(&(at.0 + x)) && (view.y..view.y + view.h).contains(&(at.1 + y));
        self.solid.iter().filter(inside).take(SEEN).count() == SEEN
    }
}

/// The pictures that somebody wants: at once, and those that are likely to come next. Each step says it anew.
#[derive(Default)]
pub struct Wants { now: Vec<Key>, soon: Vec<Key> }

/// What the thread has to do, and what it did.
#[derive(Default)]
struct Queue { todo: VecDeque<Key>, making: Option<Key>, made: Vec<(Key, Option<Fresh>)>, over: bool }
#[derive(Default)]
struct Shared { queue: Mutex<Queue>, wake: Condvar }
impl Shared { fn queue(&self) -> MutexGuard<'_, Queue> { self.queue.lock().unwrap_or_else(PoisonError::into_inner) } }
/// The thread, which ends with this.
struct Maker(Arc<Shared>);
impl Maker {
    fn start(scale: i32) -> std::io::Result<Self> {
        let shared = Arc::<Shared>::default();
        let theirs = shared.clone();
        std::thread::Builder::new().name("guskit-tools".into()).spawn(move || {
            let mut queue = theirs.queue();
            while !queue.over {
                queue.making = queue.todo.pop_front();
                let Some(key) = queue.making else { queue = theirs.wake.wait(queue).unwrap_or_else(PoisonError::into_inner); continue };
                drop(queue);
                let fresh = key.make(scale);
                queue = theirs.queue();
                queue.making = None;
                queue.made.push((key, fresh));
            }
        })?;
        Ok(Self(shared))
    }
}
impl Drop for Maker { fn drop(&mut self) { self.0.queue().over = true; self.0.wake.notify_one(); } }

/// The pictures that are there, and the thread that makes them. One that is wanted comes within some frames, and until
/// then the nearest one that is there does.
#[derive(Default)]
pub struct Rack {
    scale: i32,
    ready: BTreeMap<Key, Ready>,
    maker: Option<Maker>,
    /// When there was no room for a picture, or no thread.
    refused: Option<Instant>,
}
impl Rack {
    pub fn new(scale: i32) -> Self { Self { scale, ..Self::default() } }
    /// How many are on their way.
    pub fn waiting(&self) -> usize { self.maker.as_ref().map_or(0, |maker| { let queue = maker.0.queue(); queue.todo.len() + usize::from(queue.making.is_some()) + queue.made.len() }) }
    /// Whether some are on their way.
    pub fn working(&self) -> bool { self.waiting() > 0 }
    /// Have those made that are wanted now and are not there. This takes the place of all that was asked for before, so what
    /// nobody wants any more is not made, however fast somebody goes from one color to the next. First comes what this user's
    /// own hand wants, then what the others' do, those first that wait already, and then what is only likely to be wanted,
    /// unless what is in use fills half of the room already.
    fn order(&mut self, now: Instant, own: Vec<Key>, mut others: Vec<Key>, soon: Vec<Key>) {
        let scale = self.scale;
        let mut lacks = |keys: Vec<Key>| -> Vec<Key> { keys.into_iter().filter(|key| self.ready.get_mut(key).map(|ready| ready.used = now).is_none()).collect() };
        let (own, soon) = (lacks(own), lacks(soon));
        others = lacks(others);
        let busy: usize = self.ready.values().filter(|r| now.saturating_duration_since(r.used) < RECENT).map(Ready::bytes).sum();
        let rests = self.refused.is_some_and(|at| now.saturating_duration_since(at) < RECENT);
        if self.maker.is_none() {
            if rests || own.is_empty() && others.is_empty() && soon.is_empty() { return; }
            // Without a thread the pointer stays the plain one.
            match Maker::start(scale) { Ok(maker) => self.maker = Some(maker), Err(e) => { eprintln!("Gus Kit: no tools in hand: {e}"); self.refused = Some(now); } }
        }
        let Some(Maker(shared)) = &self.maker else { return };
        let mut queue = shared.queue();
        let mut known: BTreeSet<Key> = queue.making.into_iter().chain(queue.made.iter().map(|(key, _)| *key)).collect();
        let before: BTreeMap<Key, usize> = queue.todo.drain(..).enumerate().map(|(i, key)| (key, i)).collect();
        if rests { return; }
        others.sort_by_key(|key| before.get(key).copied().unwrap_or(usize::MAX));
        let soon = soon.into_iter().filter(|_| busy < ROOM / 2);
        queue.todo.extend(own.into_iter().chain(others).chain(soon).filter(|key| known.insert(*key)));
        if !queue.todo.is_empty() { shared.wake.notify_one(); }
    }
    /// Take in what was made. Returns whether something was.
    pub fn take(&mut self, shown: &[Key]) -> bool {
        let Some(Maker(shared)) = &self.maker else { return false };
        let made = std::mem::take(&mut shared.queue().made);
        let some = !made.is_empty();
        for (key, fresh) in made {
            let Some(Fresh { image, at, wrist, size, solid }) = fresh else { eprintln!("Gus Kit: no picture for {key:?}"); self.refused = Some(Instant::now()); continue };
            match Texture::from_decoded(image) {
                Ok(texture) => { self.ready.insert(key, Ready { texture, at, wrist, size, solid, used: Instant::now() }); }
                Err(e) => { eprintln!("Gus Kit: no room for a tool's picture: {e}"); self.refused = Some(Instant::now()); }
            }
        }
        if some { self.make_room(shown); }
        some
    }
    /// Let go of what was not used for longest, until the rest has room.
    fn make_room(&mut self, shown: &[Key]) {
        let mut all: usize = self.ready.values().map(Ready::bytes).sum();
        while all > ROOM {
            let Some(oldest) = self.ready.iter().filter(|(key, _)| !shown.contains(key)).min_by_key(|(_, r)| r.used).map(|(key, _)| *key) else { return };
            all -= self.ready.remove(&oldest).map_or(0, |r| r.bytes());
        }
    }
    /// The picture for that, or the nearest one that is there.
    fn find(&mut self, now: Instant, key: Key) -> Option<Key> {
        let found = if self.ready.contains_key(&key) { key } else { self.ready.keys().filter_map(|k| Some((key.unlike(*k)?, *k))).min_by_key(|(far, _)| *far)?.1 };
        if let Some(ready) = self.ready.get_mut(&found) { ready.used = now; }
        Some(found)
    }
    /// After the graphics card refused a frame: make them again.
    pub fn drop_pictures(&mut self) { self.ready.clear(); }
}

/// What somebody does with a tool, as the window sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doing {
    pub tool: Tool,
    /// The place of its point, in device pixels.
    pub at: (i32, i32),
    /// Whether it is at work, and how far it pulls what it holds, in units.
    pub down: bool,
    pub far: f32,
    pub paint: Paint,
    /// The color of the sleeve, and whether that is also the color of the things, as in another's hand.
    pub color: Rgb,
    pub other: bool,
}
/// One picture in the window: where its upper left corner is, and its size.
type Placed = (Key, Clip);
/// Where a hand is: its point and its wrist, how far it is in the hole, and where the hole is and how far it is open.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Arm { hand: Key, color: Rgb, side: Side, at: (i32, i32), wrist: (i32, i32), slips: (i32, i32), hole: (i32, i32), open: usize }
impl Arm {
    /// Its pictures, from the one that lies lowest: what of the hole is behind it, the hand, the sleeve over that, and the near
    /// rim of the hole. `None` while one of them is not there.
    fn places(&self, now: Instant, rack: &mut Rack) -> Option<[Placed; 4]> {
        let hole = rack.find(now, Key::Hole(self.color, self.side, self.open))?;
        let place = |rack: &mut Rack, key: Key, (x, y): (i32, i32)| {
            let ready = rack.ready.get_mut(&key)?;
            ready.used = now;
            Some((key, Clip::new(x - ready.at.0, y - ready.at.1, ready.size.0, ready.size.1)))
        };
        let slips = |p: (i32, i32)| (p.0 + self.slips.0, p.1 + self.slips.1);
        // The two pictures of the hole are the halves of one.
        let half = place(rack, hole, self.hole).map(|(key, r)| (key, Clip { w: r.w / 2, ..r }))?;
        let (hand, arm) = (place(rack, self.hand, slips(self.at))?, place(rack, Key::Arm(self.color, self.side), slips(self.wrist))?);
        Some([half, hand, arm, half])
    }
    fn draw(&self, fb: &mut Surface, rack: &Rack, places: &[Placed; 4]) {
        let hole = Hole::new(self.side, rack.scale);
        for (i, (key, r)) in places.iter().enumerate() {
            let Some(ready) = rack.ready.get(key) else { continue };
            let parts: Vec<(Clip, (i32, i32))> = match i {
                0 => vec![(*r, (0, 0))],
                3 => vec![(*r, (r.w, 0))],
                1 if self.slips == (0, 0) => vec![(*r, (0, 0))],
                // What is in the hole does not show. The near rim lies over the edge of these columns.
                _ => {
                    let rows = |x: i32| (self.hole.1 + hole.edge((r.x + x + 2 - self.hole.0) as f32, OPENS[self.open], i == 1) as i32 - r.y).clamp(0, r.h);
                    let mut parts: Vec<(Clip, (i32, i32))> = Vec::new();
                    for (x, h) in (0..r.w).step_by(4).map(|x| (x, rows(x))).filter(|(_, h)| *h > 0) {
                        let w = (r.w - x).min(4);
                        match parts.last_mut().filter(|(last, _)| last.h == h && last.x + last.w == r.x + x) { Some((last, _)) => last.w += w, None => parts.push((Clip::new(r.x + x, r.y, w, h), (x, 0))) }
                    }
                    parts
                }
            };
            if !parts.is_empty() { libgfx::blit::blit_over_parts(fb, &ready.texture, &parts); }
        }
    }
}

/// What one person carries.
#[derive(Default)]
pub struct Carried {
    tool: Option<Tool>,
    /// Where it was at the last step of its motion, and when that was; how fast it goes across itself, in units a second; and
    /// how far it leans for that, from -1 to 1.
    from: (i32, i32),
    moved: Option<Instant>,
    across: f32,
    lean: f32,
    /// How far the hand is closed, whether it works, and since when it has let go or the bucket pours.
    grip: f32,
    down: bool,
    since: Option<Instant>,
    side: Option<Side>,
    /// The arm of a hand that shows, since when it does, and by how much of its length it reaches.
    arm: Option<Arm>,
    since_here: Option<Instant>,
    reach: f32,
    /// The hand that was here last, which slips back into its hole, since when it does, and its pictures.
    gone: Option<(Instant, Arm)>,
    left: Option<(Arm, [Placed; 4])>,
    /// Whether there is more to come without news.
    goes_on: bool,
    shown: Vec<Placed>,
    wants: Wants,
}
impl Carried {
    /// Whether it shows. The plain pointer does otherwise.
    pub fn shows(&self) -> bool { !self.shown.is_empty() }
    pub fn tool(&self) -> Option<Tool> { self.tool.filter(|_| self.shows()) }
    fn bounds(&self) -> Option<Clip> { self.shown.iter().chain(self.left.iter().flat_map(|(_, places)| places)).map(|(_, r)| *r).reduce(union) }
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ { self.shown.iter().chain(self.left.iter().flat_map(|(_, places)| places)).map(|(key, _)| *key) }
    /// How long until it goes on by itself.
    pub fn wake(&self, now: Instant) -> Option<Duration> { (self.goes_on || self.gone.is_some()).then(|| self.moved.map_or(FRAME, |at| (at + FRAME).saturating_duration_since(now))) }

    /// The bucket pours from now on.
    pub fn pour(&mut self, now: Instant) { if self.tool == Some(Tool::Bucket) { self.since = Some(now); } }

    /// Go on to `now`, with what its person does. Returns the part of the window that changed.
    pub fn step(&mut self, now: Instant, doing: Option<Doing>, rack: &mut Rack, view: Clip) -> Option<Clip> {
        let (before, was) = (self.bounds(), self.arm);
        let next = match doing {
            Some(doing) => { self.sway(now, &doing, rack.scale); self.places(now, &doing, rack, view) }
            None => { *self = Self { shown: std::mem::take(&mut self.shown), gone: self.gone, left: self.left.take(), ..Self::default() }; Vec::new() }
        };
        // Whatever takes the place of the hand is there at once, while the hand slips back.
        if let (Some(arm), None) = (was, self.arm) { self.gone = Some((now, arm)); }
        let left = self.leaves(now, rack);
        if next == self.shown && left == self.left { return None; }
        (self.shown, self.left) = (next, left);
        before.into_iter().chain(self.bounds()).reduce(union).map(|r| overlap(r, view)).filter(|r| !r.is_empty())
    }
    /// The hand that goes, and its hole after it.
    fn leaves(&mut self, now: Instant, rack: &mut Rack) -> Option<(Arm, [Placed; 4])> {
        let (since, arm) = self.gone?;
        let (age, hole) = (now.saturating_duration_since(since).as_secs_f32(), Hole::new(arm.side, rack.scale));
        if age >= GOES[1] || self.arm.is_some() { self.gone = None; return None; }
        let closes = ((age - GOES[0]) / (GOES[1] - GOES[0])).max(0.0);
        let arm = Arm { slips: hole.along(hole.depth() * (age / GOES[0]).min(1.0).powi(2)), open: arm.open.min((((1.0 - closes) * OPENS.len() as f32).ceil() as usize).saturating_sub(1)), ..arm };
        Some((arm, arm.places(now, rack)?))
    }
    /// What moves of it by itself: how it lags behind the hand, and how the hand closes and opens.
    fn sway(&mut self, now: Instant, doing: &Doing, scale: i32) {
        if self.tool != Some(doing.tool) {
            // Another tool comes in at rest. The hand that points and the one that grips are one hand.
            let here = self.since_here.filter(|_| doing.tool.is_hand());
            *self = Self { tool: Some(doing.tool), from: doing.at, side: self.side, shown: std::mem::take(&mut self.shown), since_here: here, gone: self.gone, left: self.left.take(), ..Self::default() };
        }
        let goes = self.moved.map_or(1.0, |at| now.saturating_duration_since(at).as_secs_f32());
        if doing.down != self.down {
            self.down = doing.down;
            // A hand that held nothing yet has nothing to let go, and a bucket pours to its end.
            if doing.tool != Tool::Bucket { self.since = (!doing.down && self.grip > 0.8).then_some(now); }
        }
        // News of the pointer come as fast as they like; its speed is that over a while.
        if goes >= 0.007 {
            self.moved = Some(now);
            let time = goes.min(0.05);
            // A tool goes down to the right; what is across that is to the lower left.
            const ACROSS: [f32; 2] = [-0.73, 0.68];
            let by = [(doing.at.0 - self.from.0) as f32, (doing.at.1 - self.from.1) as f32];
            // The hole stays a little behind, and the arm reaches so much farther.
            if doing.tool.is_hand() {
                let reach = (self.reach + TRAILS.0 * Hole::new(self.side.unwrap_or(Side::Below), scale).reaches((by[0], by[1]))).clamp(-TRAILS.1, TRAILS.1) * (-time / TRAILS.2).exp();
                self.reach = if reach.abs() < 0.004 { 0.0 } else { reach };
            }
            let speed = (by[0] * ACROSS[0] + by[1] * ACROSS[1]) / scale as f32 / goes;
            self.from = doing.at;
            let way = |seconds: f32| 1.0 - (-time / seconds).exp();
            self.across += (speed - self.across) * way(0.035);
            // Soft, so that a small hand's stroke shows and a wild one does not turn it over.
            let to = self.across / (self.across.abs() + 420.0) * 1.25;
            self.lean += (to.clamp(-1.0, 1.0) - self.lean) * way(0.045);
            if self.across.abs() < 12.0 && self.lean.abs() < 0.5 / LEANS as f32 { (self.across, self.lean) = (0.0, 0.0); }
            let closes = time / CLOSES;
            self.grip = if self.down { (self.grip + closes).min(1.0) } else if self.since.is_some() { 0.0 } else { (self.grip - closes).max(0.0) };
        }
    }
    /// How long ago it let go or began to pour, in milliseconds, until that is over.
    fn age(&mut self, now: Instant, all: u64) -> Option<u64> {
        let age = now.saturating_duration_since(self.since?).as_millis() as u64;
        if age >= all { self.since = None; return None; }
        Some(age)
    }
    /// The pictures that show it.
    fn places(&mut self, now: Instant, doing: &Doing, rack: &mut Rack, view: Clip) -> Vec<Placed> {
        let (scale, paint) = (rack.scale, (doing.paint.texture, doing.paint.color));
        // Rounded with some play, so that a hand that trembles does not have the tool tremble.
        let lean = (self.lean * LEANS as f32).round() as i32;
        let things = |own: Rgb| if doing.other { doing.color } else { own };
        let mut moves = self.across != 0.0 || self.lean != 0.0;
        let key = match doing.tool {
            Tool::Pencil => Key::Pencil(lean, doing.paint.color(), things(YELLOW)),
            Tool::Eraser => Key::Eraser(lean, things(YELLOW)),
            // The hairs trail behind the hand, so the handle goes before.
            Tool::Brush => Key::Brush(-lean, paint, things(LACQUER)),
            Tool::Bucket => {
                let age = self.age(now, POURS[2]);
                moves = age.is_some();
                let part = |age: u64, from: u64, to: u64| (age.saturating_sub(from) as f32 / (to - from) as f32).min(1.0);
                Key::Bucket(age.map_or(0, |age| if age < POURS[1] { (part(age, 0, POURS[0]) * TIPS as f32).ceil() as i32 } else { TIPS - (part(age, POURS[1], POURS[2]) * TIPS as f32) as i32 }), paint)
            }
            hand => {
                let side = self.side(doing, view, scale);
                let grasp = match hand {
                    Tool::Points => { moves = false; Grasp::Points }
                    Tool::Grips => { moves = false; Grasp::Holds }
                    Tool::Pushes => { moves = false; Grasp::Pushes }
                    _ => {
                        let age = self.age(now, LETS[2]);
                        moves = age.is_some() || self.grip > 0.0 && self.grip < 1.0 || self.down && self.grip == 0.0;
                        match age {
                            Some(age) if age < LETS[0] => Grasp::Opens,
                            Some(age) if age < LETS[1] => Grasp::Lets,
                            Some(_) => Grasp::Hovers,
                            None if self.grip < 0.2 => Grasp::Hovers,
                            None if self.grip < 0.55 => Grasp::Closes,
                            None if self.grip < 0.9 => Grasp::Nears,
                            None if doing.far < FAR[0] => Grasp::Holds,
                            None if doing.far < FAR[1] => Grasp::Pulls,
                            None => Grasp::Strains,
                        }
                    }
                };
                Key::Hand(grasp, side)
            }
        };
        self.goes_on = moves || doing.at != self.from;
        // What comes next of the same tool is there then when it is wanted.
        let soon = match key {
            Key::Pencil(_, a, b) => leans().map(|lean| Key::Pencil(lean, a, b)).collect(),
            Key::Eraser(_, a) => leans().map(|lean| Key::Eraser(lean, a)).collect(),
            Key::Brush(_, a, b) => leans().map(|lean| Key::Brush(lean, a, b)).collect(),
            Key::Bucket(_, a) => (1..=TIPS).map(|tip| Key::Bucket(tip, a)).collect(),
            Key::Hand(_, side) if doing.tool == Tool::Pulls => Grasp::ALL.into_iter().filter(|g| !matches!(g, Grasp::Points | Grasp::Pushes)).map(|grasp| Key::Hand(grasp, side)).collect(),
            Key::Hand(_, side) if doing.tool == Tool::Points => vec![Key::Hand(Grasp::Holds, side)],
            _ => Vec::new(),
        };
        let sleeve = if let Key::Hand(_, side) = key { sleeve(doing.color, side) } else { Vec::new() };
        self.wants = Wants { now: std::iter::once(key).chain(sleeve).collect(), soon };
        self.arm = None;
        let Some(found) = rack.find(now, key) else { return Vec::new() };
        // At the lower and the right edge of the view there can be next to nothing of it to see.
        let Some(ready) = rack.ready.get(&found).filter(|ready| ready.is_seen(doing.at, view)) else { return Vec::new() };
        let Key::Hand(_, side) = found else { return vec![(found, Clip::new(doing.at.0 - ready.at.0, doing.at.1 - ready.at.1, ready.size.0, ready.size.1))] };
        // The hand is where the pointer is from the first moment, and the hole goes up its arm from the cuff.
        let wrist = (doing.at.0 + ready.wrist.0, doing.at.1 + ready.wrist.1);
        let here = self.since_here.unwrap_or(if self.gone.is_some() { now - Duration::from_secs_f32(COMES) } else { now });
        let part = (now.saturating_duration_since(here).as_secs_f32() / COMES).min(1.0);
        let hole = Hole::new(side, scale).from_wrist(1.0 - (1.0 - part).powi(2) + self.reach);
        let arm = Arm { hand: found, color: doing.color, side, at: doing.at, wrist, slips: (0, 0), hole: (wrist.0 + hole.0, wrist.1 + hole.1), open: OPENS.len() - if part < 0.35 { 2 } else { 1 } };
        let Some(places) = arm.places(now, rack) else { return Vec::new() };
        self.goes_on |= part < 1.0 || self.reach != 0.0;
        (self.arm, self.since_here) = (Some(arm), Some(here));
        places.to_vec()
    }
    /// The edge that the arm points to: the nearer one, that way. It stays while the hand works.
    fn side(&mut self, doing: &Doing, view: Clip, scale: i32) -> Side {
        let room = ((view.x + view.w - doing.at.0).max(0) as f32, (view.y + view.h - doing.at.1).max(0) as f32);
        let long = |side: Side| { let (x, y) = side.step(scale); let (x, y) = (x as f32, y as f32); (room.0 / x).min(room.1 / y) * x.hypot(y) };
        let other = |side| if side == Side::Below { Side::Right } else { Side::Below };
        let side = match self.side {
            Some(side) if doing.down || self.grip > 0.0 || self.since.is_some() || long(other(side)) > 0.7 * long(side) => side,
            Some(side) => other(side),
            None if long(Side::Right) < long(Side::Below) => Side::Right,
            None => Side::Below,
        };
        self.side = Some(side);
        side
    }
    pub fn draw(&self, fb: &mut Surface, rack: &Rack) {
        if let Some((arm, places)) = &self.left { arm.draw(fb, rack, places); }
        match (&self.arm, <&[Placed; 4]>::try_from(&self.shown[..])) {
            (Some(arm), Ok(places)) => arm.draw(fb, rack, places),
            _ => for (key, r) in &self.shown { if let Some(ready) = rack.ready.get(key) { libgfx::blit::blit_over(fb, &ready.texture, r.x, r.y); } },
        }
    }
}
/// The pictures of an arm and its hole, first how it stays.
fn sleeve(color: Rgb, side: Side) -> Vec<Key> { std::iter::once(Key::Arm(color, side)).chain((0..OPENS.len()).rev().map(|open| Key::Hole(color, side, open))).collect() }
/// The pictures that this user's tool has where it rests, which so are there when the pointer comes.
pub fn at_rest(tool: Tool, paint: Paint, color: Rgb) -> Vec<Key> {
    let (side, p) = (Side::Below, (paint.texture, paint.color));
    let hand = |grasp| std::iter::once(Key::Hand(grasp, side)).chain(sleeve(color, side)).collect();
    match tool {
        Tool::Pencil => vec![Key::Pencil(0, paint.color(), YELLOW)],
        Tool::Brush => vec![Key::Brush(0, p, LACQUER)],
        Tool::Eraser => vec![Key::Eraser(0, YELLOW)],
        Tool::Bucket => vec![Key::Bucket(0, p)],
        Tool::Pulls => hand(Grasp::Hovers),
        Tool::Points | Tool::Grips => hand(Grasp::Points),
        Tool::Pushes => hand(Grasp::Pushes),
    }
}
/// The leans of a tool, the small ones first.
fn leans() -> impl Iterator<Item = i32> { (1..=LEANS).flat_map(|lean| [lean, -lean]) }

/// The bar that struck last, where somebody else writes: what that text says comes only when it is done.
#[derive(Default)]
pub struct Typing { struck: Option<(Instant, (i32, i32))>, shown: Option<Placed>, wrote: bool }
impl Typing {
    /// A letter lands at a place of the window.
    pub fn strike(&mut self, now: Instant, at: (i32, i32)) { (self.struck, self.wrote) = (Some((now, at)), true); }
    /// The picture that is wanted once there was a letter, for the ones that follow.
    pub fn wants(&self) -> Option<Key> { self.wrote.then_some(Key::Typebar) }
    pub fn wake(&self, now: Instant) -> Option<Duration> { self.struck.map(|(at, _)| (at + STRIKES).saturating_duration_since(now)) }
    pub fn step(&mut self, now: Instant, rack: &mut Rack, view: Clip) -> Option<Clip> {
        let before = self.shown.map(|(_, r)| r);
        let next = self.struck.and_then(|(since, at)| {
            if now.saturating_duration_since(since) >= STRIKES { self.struck = None; return None; }
            // One that is not there yet strikes nothing: the letter has landed anyway.
            let ready = rack.ready.get_mut(&Key::Typebar)?;
            ready.used = now;
            Some((Key::Typebar, Clip::new(at.0 - ready.at.0, at.1 - ready.at.1, ready.size.0, ready.size.1)))
        });
        if next == self.shown { return None; }
        self.shown = next;
        before.into_iter().chain(next.map(|(_, r)| r)).reduce(union).map(|r| overlap(r, view)).filter(|r| !r.is_empty())
    }
    /// Its person is gone.
    pub fn drop_now(&mut self, view: Clip) -> Option<Clip> { (self.struck, self.wrote) = (None, false); self.shown.take().map(|(_, r)| overlap(r, view)).filter(|r| !r.is_empty()) }
    pub fn draw(&self, fb: &mut Surface, rack: &Rack) {
        if let Some((ready, r)) = self.shown.and_then(|(key, r)| Some((rack.ready.get(&key)?, r))) { libgfx::blit::blit_over(fb, &ready.texture, r.x, r.y); }
    }
}

/// The letters that were struck last, each in its dent until the paper has come up again. It lies over a letter that is
/// there already and stays as it is.
#[derive(Default)]
pub struct Dents {
    struck: Vec<Dent>,
    shown: Vec<Shown>,
    tones: Option<Texture>,
    /// The sheets that dents were on, for the next ones.
    spare: Vec<Surface>,
}
struct Dent { since: Instant, number: usize, name: (usize, u16), bright: f32 }
/// A dent in the window: where its letter is, how far it reaches beyond that, what it was worked out from, and a sheet with it
/// in the upper left corner. It has none if the graphics card had no room: the letter is there anyway.
struct Shown { place: Clip, room: i32, of: Pressed, sheet: Option<Surface> }
/// The number of a letter, which one that is, its step, the size of its font, and its own.
type Pressed = (usize, (usize, u16), usize, i32, (i32, i32));
impl Shown { fn bounds(&self) -> Clip { let (r, room) = (self.place, self.room); Clip::new(r.x - room, r.y - room, r.w + 2 * room, r.h + 2 * room) } }
impl Dents {
    /// The letter of that number was struck, in a color. One of a key that is held leaves less.
    pub fn strike(&mut self, now: Instant, text: &Text, number: usize, held: bool, [r, g, b]: Rgb) {
        let Some(letter) = text.letter(number) else { return };
        if self.struck.len() == DENTS { self.struck.remove(0); }
        let bright = (0.3 * f32::from(r) + 0.59 * f32::from(g) + 0.11 * f32::from(b)) / 255.0;
        self.struck.push(Dent { since: if held { now.checked_sub(Duration::from_millis(RISES[1])).unwrap_or(now) } else { now }, number, name: letter.name, bright });
    }
    /// Another text is written now, whose letters have numbers of their own.
    pub fn forget(&mut self) { self.struck.clear(); }
    /// Whether the last blow still jolts what is round the text.
    pub fn jolts(&self, now: Instant) -> bool { self.struck.last().is_some_and(|dent| now.saturating_duration_since(dent.since) < STRIKES) }
    #[cfg(test)]
    pub fn count(&self) -> usize { self.shown.len() }
    pub fn wake(&self, now: Instant) -> Option<Duration> {
        self.struck.iter().filter_map(|dent| RISES.into_iter().map(|ms| dent.since + Duration::from_millis(ms)).find(|due| *due > now)).min().map(|due| due - now).or((!self.struck.is_empty()).then_some(Duration::ZERO))
    }
    /// Go on to `now`. Returns the part of the window that changed.
    pub fn step(&mut self, now: Instant, text: Option<&Text>, view: &View) -> Option<Clip> {
        if self.struck.is_empty() && self.shown.is_empty() { return None; }
        let mut before = std::mem::take(&mut self.shown);
        let mut changed: Vec<Clip> = Vec::new();
        self.struck.retain(|dent| {
            let age = now.saturating_duration_since(dent.since).as_millis() as u64;
            // One that was taken away again, or whose text is done, leaves nothing.
            let (Some(step), Some((letter, size))) = (RISES.iter().position(|end| age < *end), text.and_then(|text| Some((text.letter(dent.number)?, text.letter_size()))).filter(|(letter, _)| letter.name == dent.name)) else { return false };
            let (place, font) = (view.part(letter.place), view.long(size));
            if overlap(place, view.window).is_empty() { return true; }
            let of = (dent.number, dent.name, step, font, (place.w, place.h));
            let shown = match before.iter().position(|shown| shown.of == of).map(|i| before.swap_remove(i)) {
                Some(shown) if shown.place == place => shown,
                // The view moved.
                Some(shown) => { changed.push(shown.bounds()); let shown = Shown { place, ..shown }; changed.push(shown.bounds()); shown }
                None => {
                    let letter = Type { levels: letter.levels, width: letter.place.w as usize, full: libcollab::coverage::FULL, ink: letter.ink, size: (place.w, place.h), font, bright: dent.bright };
                    let mut shown = Shown { place, room: letter.room(), of, sheet: None };
                    shown.sheet = sheet(&letter, step, shown.bounds(), &mut self.tones, &mut self.spare).inspect_err(|e| eprintln!("Gus Kit: a letter leaves no dent: {e}")).ok().flatten();
                    changed.push(shown.bounds());
                    shown
                }
            };
            self.shown.push(shown);
            true
        });
        changed.extend(before.iter().map(Shown::bounds));
        self.spare.extend(before.into_iter().filter_map(|shown| shown.sheet));
        if self.struck.is_empty() { self.spare.clear(); }
        changed.into_iter().reduce(union).map(|r| overlap(r, view.window)).filter(|r| !r.is_empty())
    }
    pub fn draw(&self, fb: &mut Surface) {
        for shown in &self.shown { if let Some(sheet) = &shown.sheet { libgfx::blit::blit_over_parts(fb, sheet, &[(shown.bounds(), (0, 0))]); } }
    }
    /// After the graphics card refused a frame: make them again.
    pub fn drop_pictures(&mut self) { (self.shown, self.tones, self.spare) = Default::default(); }
}
// Whether a test has no graphics card, so that dents have no pictures.
#[cfg(test)]
std::thread_local! { pub static NO_CARD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// The dent of a letter at a step, on a sheet that is at least as large as `r`. `None` for a letter that leaves none.
fn sheet(letter: &Type, step: usize, r: Clip, tones: &mut Option<Texture>, spare: &mut Vec<Surface>) -> Result<Option<Surface>, String> {
    #[cfg(test)] if NO_CARD.get() { return Ok(None); }
    let room = letter.room();
    let parts: Vec<(Clip, (i32, i32))> = letter.press(step).iter().map(|m| (Clip::new(m.x + room, m.y + room, m.w, m.h), m.field())).collect();
    if parts.is_empty() { return Ok(None); }
    let tones = match tones { Some(tones) => tones, none => none.insert(Texture::from_fixture(DeclaredFixture::table(&TABLE), PALETTE.0, PALETTE.1, Format::BGRA_PREMULTIPLIED).map_err(|e| format!("tones: {e}"))?) };
    let fits = |sheet: &Surface| sheet.width() as i32 >= r.w && sheet.height() as i32 >= r.h;
    let mut sheet = match spare.iter().position(fits) { Some(i) => spare.swap_remove(i), None => Surface::new(r.w as usize, r.h as usize, Format::BGRA_PREMULTIPLIED).map_err(|e| format!("sheet: {e}"))? };
    sheet.batch(|sheet| {
        libgfx::shapes::clear_rects(sheet, &[Clip::new(0, 0, r.w, r.h)]);
        libgfx::blit::blit_parts(sheet, tones, &parts, 1);
    });
    sheet.error().map_or(Ok(Some(sheet)), |e| Err(format!("sheet: {e}")))
}

/// What this user's own hand holds, and what it did last with a text.
pub struct Hold {
    pub rack: Rack,
    pub own: Carried,
    pub dents: Dents,
    /// Whether the last press began on the drawing.
    pub inside: bool,
    /// Whether the pointer is over a handle or a point of the selected thing, which it takes a fine one to hit.
    pub fine: bool,
    /// Whether the last key was one that is held, when the last strike was, and whether the pointer has not moved since.
    pub repeats: bool,
    pub struck: Option<Instant>,
    pub writes: bool,
    /// `Presence::beat`: the kind of the last strike, and a number that is another one each time.
    pub beat: u8,
    /// When that was.
    pub beaten: Option<Instant>,
    pub jolted: bool,
}
impl Hold {
    pub fn new(scale: i32) -> Self {
        Self { rack: Rack::new(scale), own: Carried::default(), dents: Dents::default(), inside: false, fine: false, repeats: false, struck: None, writes: false, beat: 0, beaten: None, jolted: false }
    }
    /// Have the pictures made that both this user's hand and the others' want now, and what this user's hand is `likely` to want.
    pub fn order<'a>(&mut self, now: Instant, others: impl Iterator<Item = (&'a Carried, &'a Typing)>, likely: Vec<Key>) {
        let (own, mut theirs, mut soon) = (self.own.wants.now.clone(), Vec::new(), likely);
        soon.extend(&self.own.wants.soon);
        for (carried, typing) in others {
            theirs.extend(carried.wants.now.iter().copied().chain(typing.wants()));
            soon.extend(&carried.wants.soon);
        }
        self.rack.order(now, own, theirs, soon);
    }
    /// `Presence::beat` for the message that goes out now: a strike for a while, and else the shirt.
    pub fn says(&self, now: Instant, shirt: u8) -> u8 {
        if self.beaten.is_some_and(|at| now.duration_since(at) < TELLS) { self.beat } else { SHIRT << 5 | shirt & 31 }
    }
    /// How far the frame round the text gives now, in units.
    pub fn jolt(&self) -> i32 { i32::from(self.jolted) }
    /// How long until what is in the hand goes on by itself.
    pub fn wake(&self, now: Instant) -> Option<Duration> { self.own.wake(now).into_iter().chain(self.dents.wake(now)).min() }
}
/// `Presence::hold` of somebody who writes: `at` is where the letters land then.
pub const TYPES: u8 = 9;
/// The kind of `Presence::beat` that is no strike: the other five bits are the number of the shirt (`super::cursors::SHIRTS`).
/// A Gus Kit from before the shirts had colors knows no strike of that kind, and leaves it out.
const SHIRT: u8 = 7;
/// How long a strike is told, before the shirt is again: longer than the way of a message that waits behind others.
const TELLS: Duration = Duration::from_secs(1);
/// The number of the shirt, if that is what it says.
pub fn shirt(beat: u8) -> Option<u8> { (beat >> 5 == SHIRT).then_some(beat & 31) }
/// A strike as `Presence::beat` has it.
pub fn struck(beat: u8) -> Option<Struck> { Struck::of(beat >> 5) }

/// Which of the two colors a person has: the one that goes with the name, or that of the number in the session.
pub fn color_of(named: &[(String, Rgb)], name: &str, number: usize) -> Rgb { named.iter().find(|(known, _)| known == name).map_or(color_at(number), |(_, color)| *color) }

#[cfg(test)]
mod tests {
    use super::*;

    /// What says the shirt is no strike, for a Gus Kit that knows no shirts either.
    #[test]
    fn a_shirt_is_no_strike() {
        let (mut hold, now) = (Hold::new(1), Instant::now());
        for number in 0..8 { assert_eq!((struck(hold.says(now, number)), shirt(hold.says(now, number))), (None, Some(number))); }
        (hold.beat, hold.beaten) = ((Struck::Bell as u8) << 5 | 4, Some(now));
        assert_eq!((struck(hold.says(now, 2)), shirt(hold.says(now, 2))), (Some(Struck::Bell), None));
        assert_eq!(shirt(hold.says(now + TELLS, 2)), Some(2));
    }
    /// The part of the window where a tool lay is drawn again once the pointer has left the drawing.
    #[test]
    fn a_tool_that_goes_is_taken_off_the_drawing() {
        let (view, place) = (Clip::new(0, 0, 400, 300), Clip::new(40, 30, 50, 90));
        let mut held = Carried { tool: Some(Tool::Pencil), shown: vec![(Key::Pencil(0, [0; 3], YELLOW), place)], ..Carried::default() };
        assert_eq!(held.step(Instant::now(), None, &mut Rack::new(1), view), Some(place));
        assert!(!held.shows());
    }
}
