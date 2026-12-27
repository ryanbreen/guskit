//! The tool in the hand, over the drawing: the real thing, large, with its point exactly where the pointer is. A hand
//! grabs slime, a pencil writes with one end and rubs out with the other, a brush bends, a bucket tips, and the bar of a
//! typewriter strikes each letter. None of it is part of the drawing.
//!
//! `gus_tools` draws the pictures, on a thread of its own, and `Rack` keeps them on the graphics card. `Carried` is what
//! one person holds: which pictures show it now, and what of the window that changes. A tool that rests is due for
//! nothing. The desktop hides its own pointer over the canvas while a tool shows there (`super::in_hand`), so what
//! follows the hand is this alone.
use super::{canvas::{materials, textures::Paint}, cursors::{color_at, overlap}, libgfx, union, Clip, Surface};
use gus_tools::{Grasp, Piece, Side, LEANS, SWINGS, TIPS};
use libgfx::blit::Texture;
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
/// How far a hand pulls, in units, until one sees that it does, and until it strains.
const FAR: [f32; 2] = [36.0, 130.0];
/// A bucket tips, pours, and comes back.
const POURS: [u64; 3] = [180, 420, 600];
/// A typebar lies on the paper for so long, and then falls back a step at a time: a tenth of a second in all.
const STRIKES: [u64; 4] = [42, 60, 78, 95];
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
pub enum Key { Hand(Grasp, Side), Cuff(Rgb, Side), Cloth(Rgb, Side), Pencil(i32, Rgb, Rgb), Eraser(i32, Rgb), Brush(i32, (u8, Rgb), Rgb), Bucket(i32, (u8, Rgb)), Typebar(i32) }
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
            Self::Cuff(color, side) => Piece::Cuff { color, side }.make(scale),
            Self::Cloth(color, side) => Piece::Cloth { color, side }.make(scale),
            Self::Pencil(lean, lead, lacquer) => Piece::Pencil { lean, lead, lacquer }.make(scale),
            Self::Eraser(lean, lacquer) => Piece::Eraser { lean, lacquer }.make(scale),
            Self::Brush(lean, p, lacquer) => held(paint(p), &cloth(paint(p)), &|paint| Piece::Brush { lean, paint, lacquer }.make(scale)),
            Self::Bucket(tip, p) => held(paint(p), &cloth(paint(p)), &|paint| Piece::Bucket { tip, paint }.make(scale)),
            Self::Typebar(swing) => Piece::Typebar { swing }.make(scale),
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
    /// Whether there is more to come without news.
    goes_on: bool,
    shown: Vec<Placed>,
    wants: Wants,
}
impl Carried {
    /// Whether it shows. The plain pointer does otherwise.
    pub fn shows(&self) -> bool { !self.shown.is_empty() }
    pub fn tool(&self) -> Option<Tool> { self.tool.filter(|_| self.shows()) }
    fn bounds(&self) -> Option<Clip> { self.shown.iter().map(|(_, r)| *r).reduce(union) }
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ { self.shown.iter().map(|(key, _)| *key) }
    /// How long until it goes on by itself.
    pub fn wake(&self, now: Instant) -> Option<Duration> { self.goes_on.then(|| self.moved.map_or(FRAME, |at| (at + FRAME).saturating_duration_since(now))) }

    /// The bucket pours from now on.
    pub fn pour(&mut self, now: Instant) { if self.tool == Some(Tool::Bucket) { self.since = Some(now); } }

    /// Go on to `now`, with what its person does. Returns the part of the window that changed.
    pub fn step(&mut self, now: Instant, doing: Option<Doing>, rack: &mut Rack, view: Clip) -> Option<Clip> {
        let before = self.bounds();
        let next = match doing {
            Some(doing) => { self.sway(now, &doing, rack.scale); self.places(now, &doing, rack, view) }
            None => { *self = Self::default(); Vec::new() }
        };
        if next == self.shown && doing.is_some() { return None; }
        self.shown = next;
        before.into_iter().chain(self.bounds()).reduce(union).map(|r| overlap(r, view)).filter(|r| !r.is_empty())
    }
    /// What moves of it by itself: how it lags behind the hand, and how the hand closes and opens.
    fn sway(&mut self, now: Instant, doing: &Doing, scale: i32) {
        if self.tool != Some(doing.tool) {
            // Another tool comes in at rest. The hand that points and the one that grips are one hand.
            *self = Self { tool: Some(doing.tool), from: doing.at, side: self.side, shown: std::mem::take(&mut self.shown), ..Self::default() };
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
        let sleeve = |side| [Key::Cuff(doing.color, side), Key::Cloth(doing.color, side)];
        self.wants = Wants { now: std::iter::once(key).chain(if let Key::Hand(_, side) = key { Some(sleeve(side)) } else { None }.into_iter().flatten()).collect(), soon };
        let mut all = Vec::new();
        let Some(found) = rack.find(now, key) else { return all };
        // At the lower and the right edge of the view there can be next to nothing of it to see.
        let Some(ready) = rack.ready.get(&found).filter(|ready| ready.is_seen(doing.at, view)) else { return all };
        let place = |ready: &Ready, (x, y): (i32, i32)| Clip::new(x - ready.at.0, y - ready.at.1, ready.size.0, ready.size.1);
        all.push((found, place(ready, doing.at)));
        let Key::Hand(_, side) = found else { return all };
        // The sleeve goes on from the wrist to the edge of the view.
        let mut wrist = (doing.at.0 + ready.wrist.0, doing.at.1 + ready.wrist.1);
        let ([cuff, cloth], step) = (sleeve(side).map(|key| rack.find(now, key)), side.step(scale));
        let (Some(cuff), Some(cloth)) = (cuff, cloth) else { return Vec::new() };
        for key in std::iter::once(cuff).chain(std::iter::repeat_n(cloth, 64)) {
            let part = place(&rack.ready[&key], wrist);
            if part.x >= view.x + view.w || part.y >= view.y + view.h { break; }
            all.push((key, part));
            if key != cuff { wrist = (wrist.0 + step.0, wrist.1 + step.1); }
        }
        all
    }
    /// The edge that the arm comes from: the one that it hides less on its way to. It stays while the hand works.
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
        // The sleeve lies over the arm, and its cloth under its cuff.
        for (key, r) in &self.shown { if let Some(ready) = rack.ready.get(key) { libgfx::blit::blit_over(fb, &ready.texture, r.x, r.y); } }
    }
}
/// The pictures that this user's tool has where it rests, which so are there when the pointer comes.
pub fn at_rest(tool: Tool, paint: Paint, color: Rgb) -> Vec<Key> {
    let (side, p) = (Side::Below, (paint.texture, paint.color));
    let hand = |grasp| vec![Key::Hand(grasp, side), Key::Cuff(color, side), Key::Cloth(color, side)];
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
/// Those of the bar that strikes, in the order that it has them.
fn typebars() -> Vec<Key> { (0..=SWINGS).rev().map(Key::Typebar).collect() }
/// The leans of a tool, the small ones first.
fn leans() -> impl Iterator<Item = i32> { (1..=LEANS).flat_map(|lean| [lean, -lean]) }

/// The bar that struck last, over the text that somebody writes.
#[derive(Default)]
pub struct Typing { struck: Option<(Instant, (i32, i32))>, shown: Option<Placed>, wrote: bool }
impl Typing {
    /// A letter lands at a place of the window.
    pub fn strike(&mut self, now: Instant, at: (i32, i32)) { (self.struck, self.wrote) = (Some((now, at)), true); }
    /// The pictures that are wanted once there was a letter, for the ones that follow.
    pub fn wants(&self) -> Vec<Key> { if self.wrote { typebars() } else { Vec::new() } }
    /// Whether what it struck still jolts.
    pub fn jolts(&self, now: Instant) -> bool { self.struck.is_some_and(|(at, _)| now.saturating_duration_since(at).as_millis() < STRIKES[0].into()) }
    pub fn wake(&self, now: Instant) -> Option<Duration> {
        let (at, _) = self.struck?;
        STRIKES.into_iter().map(|ms| at + Duration::from_millis(ms)).find(|due| *due > now).map(|due| due - now).or(Some(Duration::ZERO))
    }
    pub fn step(&mut self, now: Instant, rack: &mut Rack, view: Clip) -> Option<Clip> {
        let before = self.shown.map(|(_, r)| r);
        let next = self.struck.and_then(|(since, at)| {
            let age = now.saturating_duration_since(since).as_millis() as u64;
            let Some(step) = STRIKES.iter().position(|end| age < *end) else { self.struck = None; return None };
            let key = Key::Typebar(SWINGS - step as i32);
            // One that is not there yet strikes nothing: the letter has landed anyway.
            let ready = rack.ready.get_mut(&key)?;
            ready.used = now;
            Some((key, Clip::new(at.0 - ready.at.0, at.1 - ready.at.1, ready.size.0, ready.size.1)))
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

/// What this user's own hand holds, and what it did last with a text.
pub struct Hold {
    pub rack: Rack,
    pub own: Carried,
    pub typing: Typing,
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
    pub jolted: bool,
}
impl Hold {
    pub fn new(scale: i32) -> Self {
        Self { rack: Rack::new(scale), own: Carried::default(), typing: Typing::default(), inside: false, fine: false, repeats: false, struck: None, writes: false, beat: 0, jolted: false }
    }
    /// Have the pictures made that both this user's hand and the others' want now, and what this user's hand is `likely` to want.
    pub fn order<'a>(&mut self, now: Instant, others: impl Iterator<Item = (&'a Carried, &'a Typing)>, writes: bool, likely: Vec<Key>) {
        let (mut own, mut theirs, mut soon) = (self.own.wants.now.clone(), Vec::new(), likely);
        soon.extend(&self.own.wants.soon);
        if writes { own.extend(typebars()); }
        for (carried, typing) in others {
            theirs.extend(carried.wants.now.iter().copied().chain(typing.wants()));
            soon.extend(&carried.wants.soon);
        }
        self.rack.order(now, own, theirs, soon);
    }
    /// How far the frame round the text gives now, in units.
    pub fn jolt(&self) -> i32 { i32::from(self.jolted) }
    /// How long until what is in the hand goes on by itself.
    pub fn wake(&self, now: Instant) -> Option<Duration> { self.own.wake(now).into_iter().chain(self.typing.wake(now)).min() }
}
/// `Presence::hold` of somebody who writes: `at` is where the letters land then.
pub const TYPES: u8 = 9;
/// A strike as `Presence::beat` has it.
pub fn struck(beat: u8) -> Option<Struck> { Struck::of(beat >> 5) }

/// Which of the two colors a person has: the one that goes with the name, or that of the number in the session.
pub fn color_of(named: &[(String, Rgb)], name: &str, number: usize) -> Rgb { named.iter().find(|(known, _)| known == name).map_or(color_at(number), |(_, color)| *color) }
