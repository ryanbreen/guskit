//! A new Gus Kit that was put in place of this one while it runs: noticed at a quiet moment, offered in the row of the
//! status line, and begun when its user wants it.
//!
//! The new one starts beside the old one and says so once it has a window. The old one then writes what is open, as at any
//! end, and goes, and the new one opens it again (`restore`). Until then everything is still here, so a new one that does
//! not start, or work that cannot be written, leaves the old one as it was.
use super::{part_of, unsaved::Pending, App, Event, Handled, MenuBar, Panel, Rect, Surface, Theme};
use breengel::job::Job;
use libbui::{text, tree::{Flag, Node, Role}, widget::{button::{draw_button, ButtonState, Kind}, status_line::StatusLine}};
use std::fs::{self, Metadata};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::{fs::MetadataExt, net::UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How often the program's file is looked at, beside the moments at which somebody could miss a new one.
const EVERY: Duration = Duration::from_secs(60);
/// How long a new Gus Kit has until its window.
const PATIENCE: Duration = Duration::from_secs(20);
/// What it says then.
const UP: &[u8] = b"up\n";

const READY: &str = "A new Gus Kit is ready";
const PARTS: &str = "A new Gus Kit is ready. Reopening ends the session";
/// The same in less room.
const SHORT: &str = "New Gus Kit";
const SHORT_PARTS: &str = "Reopening ends the session";
const GOES: &str = "Reopening Gus Kit";
const BUTTONS: [&str; 2] = ["Reopen", "Later"];
/// A button's height, and the room that the words leave for what the status line has to say.
const HIGH: i32 = 24;
const SAYS: i32 = 220;

/// The file that this program runs from.
#[derive(Clone, Debug)]
pub struct Program { path: PathBuf, file: (u64, u64) }
fn number(file: &Metadata) -> (u64, u64) { (file.dev(), file.ino()) }
impl Program {
    /// None where the system does not say, and then nobody hears of a new one.
    pub fn own() -> Option<Self> {
        let path = std::env::current_exe().ok()?;
        // The file that runs can be another one than the one there already. A Mac has only the name.
        let runs = fs::metadata("/proc/self/exe").or_else(|_| fs::metadata(&path)).ok()?;
        Some(Self { path: named(path), file: number(&runs) })
    }
    /// Whether another program lies there. The same file with another date is none.
    pub fn is_replaced(&self) -> bool {
        fs::metadata(&self.path).is_ok_and(|now| now.is_file() && now.len() > 0 && now.mode() & 0o111 != 0 && number(&now) != self.file)
    }
}
/// The place of a program that the system may call deleted.
fn named(path: PathBuf) -> PathBuf {
    let lies = path.symlink_metadata().is_ok();
    match path.to_str().and_then(|name| name.strip_suffix(" (deleted)")) { Some(name) if !lies => name.into(), _ => path }
}

/// The new Gus Kit, from its start until this one ends.
pub struct New { child: Child, _line: UnixStream, says: Option<Job<bool>>, until: Instant }
impl New {
    fn start(path: &Path, now: Instant) -> std::io::Result<Self> {
        let (ours, theirs) = UnixStream::pair()?;
        let mut hears = ours.try_clone()?;
        // The port, the connections, and the window's own files are this one's alone.
        keep_from_children();
        let child = command(path).stdin(Stdio::from(OwnedFd::from(theirs))).spawn()?;
        let mut new = Self { child, _line: ours, says: None, until: now + PATIENCE };
        // One that ends before it says anything closes the line, which ends the thread too.
        let says = Job::start("guskit-new", move |_| { let mut said = [0; UP.len()]; hears.read_exact(&mut said).is_ok() && said == *UP });
        match says { Ok(says) => { new.says = Some(says); Ok(new) } Err(why) => { new.stop(); Err(why) } }
    }
    /// Whether it has a window, once that is known.
    fn is_up(&mut self, now: Instant) -> Option<Result<(), &'static str>> {
        match self.says.as_mut().map(Job::poll) {
            None | Some(Some(Ok(true))) => { self.says = None; Some(Ok(())) }
            Some(Some(_)) => Some(Err("it ended at once")),
            Some(None) => (now >= self.until).then_some(Err("it did not answer")),
        }
    }
    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn keep_from_children() {
    #[cfg(target_os = "breenix")]
    for fd in 3..1024 { let _ = libbreenix::io::fcntl_setfd(libbreenix::types::Fd::from_raw(fd), libbreenix::io::fd_flags::FD_CLOEXEC); }
}
#[cfg(not(test))]
fn command(path: &Path) -> Command { let mut command = Command::new(path); command.arg("--again"); command }
/// In a test the program is the test itself, which plays the new one.
#[cfg(test)]
fn command(path: &Path) -> Command { let mut command = Command::new(path); command.args(tests::NEW); command }

/// The new Gus Kit's side: say to the one of before that this one can take its place, and wait for its end.
pub fn take_over() {
    let line = std::io::stdin().as_fd().try_clone_to_owned().map(UnixStream::from);
    // One that is gone already waits for nothing.
    if let Ok(mut line) = line { if line.write_all(UP).is_ok() { while let Err(ErrorKind::Interrupted) = line.read_to_end(&mut Vec::new()).map_err(|e| e.kind()) {} } }
}
/// What the one of before had, which it lets go of at its end, whatever that was.
pub fn soon<T>(get: impl Fn() -> Option<T>) -> Option<T> {
    for _ in 0..40 { if let Some(got) = get() { return Some(got); } std::thread::sleep(Duration::from_millis(50)); }
    None
}

enum Going {
    /// What the file worker does comes to its end first; whether there was something.
    Waits(bool),
    Starts(New),
    /// All is written, and this one ends.
    Ends(New),
}

#[derive(Default)]
pub struct Update {
    program: Option<Program>,
    looked: Option<Instant>,
    ready: bool,
    /// The user wants to hear of it when the window comes to the front again.
    later: bool,
    going: Option<Going>,
    /// How many members had another version.
    others: usize,
    /// What the line says, as the window shows it.
    says: Option<&'static str>,
    /// The button under the pointer, and the one that a press is on. Any press on the line has the pointer.
    over: Option<usize>, held: Option<usize>, down: bool,
}
impl Update {
    pub fn of(program: Option<Program>) -> Self { Self { program, ..Self::default() } }
    pub fn is_ready(&self) -> bool { self.ready }
    #[cfg(test)]
    pub fn found() -> Self { Self { ready: true, ..Self::default() } }
    #[cfg(test)]
    pub fn is_going(&self) -> bool { self.going.is_some() }
    /// Whether this one ends now for a new one that has begun.
    pub fn hands_over(&self) -> bool { matches!(self.going, Some(Going::Ends(_))) }
    /// Somebody could miss a new one now.
    pub fn look_soon(&mut self) { self.looked = None; }
    pub fn comes_to_front(&mut self) { self.later = false; self.look_soon(); }
    fn look(&mut self, now: Instant) {
        if self.ready || self.looked.is_some_and(|at| now.duration_since(at) < EVERY) { return; }
        self.looked = Some(now);
        self.ready = self.program.as_ref().is_some_and(Program::is_replaced);
    }
    /// Why a join failed: where this Gus Kit is too old for it, it can be that a new one is here.
    pub fn explain(&mut self, why: String, now: Instant) -> String {
        self.look_soon();
        self.look(now);
        if !self.ready || !why.ends_with("this session needs the newer Gus Kit") { return why; }
        self.later = false;
        format!("{why}, which is here already. Reopen Gus Kit to join")
    }
    /// The new Gus Kit that this one ends for. One that is on its way when its user quits is not wanted.
    pub fn leave(&mut self) -> Option<New> {
        match self.going.take()? { Going::Ends(new) => Some(new), Going::Starts(new) => { new.stop(); None } Going::Waits(_) => None }
    }

    pub fn draw(&self, offer: &Offer, fb: &mut Surface, theme: &Theme) {
        text::draw_label_at(fb, offer.words.as_bytes(), offer.at.x, &offer.at, theme.text.small, theme.text_primary, theme);
        for (i, r) in offer.buttons.iter().enumerate() {
            let state = ButtonState { hovered: self.over == Some(i), pressed: self.over == Some(i) && self.held == Some(i), focused: false, enabled: true };
            draw_button(fb, *r, BUTTONS[i], if i == 0 { Kind::Default } else { Kind::Plain }, state, theme);
        }
    }
}

/// The line at the end of the status line's row, in logical units: its words, its buttons, and what is left beside it.
pub struct Offer { words: &'static str, at: Rect, buttons: Vec<Rect>, pub beside: Rect }
impl Offer {
    fn of(says: &'static str, row: Rect, status: &str, theme: &Theme) -> Self {
        let wide = |words: &str, size| text::text_width_at(words.as_bytes(), size, theme);
        let (gap, y, h) = (theme.space.m, row.y + (row.h - HIGH.min(row.h)) / 2, HIGH.min(row.h));
        let names = if says == GOES { &BUTTONS[..0] } else { &BUTTONS[..] };
        let mut x = row.right();
        let mut buttons: Vec<Rect> = names.iter().rev().map(|name| { let w = wide(name, theme.text.body) + 2 * theme.space.l; x -= w + gap; Rect::new(x, y, w, h) }).collect();
        buttons.reverse();
        // What the status line says keeps as much room as it needs, up to a point.
        let mut line = StatusLine::new(row);
        line.set_rest(status);
        let needs = if status.is_empty() { 0 } else { (line.width(theme) + theme.check_size + theme.space.s).min(SAYS) + gap };
        let short = match says { PARTS => SHORT_PARTS, GOES => GOES, _ => SHORT };
        let words = [(says, needs), (short, needs), (short, 0)].into_iter().find(|(words, needs)| x - gap - wide(words, theme.text.small) >= row.x + needs).map_or("", |(words, _)| words);
        let w = wide(words, theme.text.small);
        let at = Rect::new(x - gap - w, row.y, w, row.h);
        Self { words, at, buttons, beside: Rect::new(row.x, row.y, (at.x - gap - row.x).max(0), row.h) }
    }
    fn button(&self, x: i32, y: i32) -> Option<usize> { self.buttons.iter().position(|r| r.contains(x, y)) }
}

impl App {
    /// Look for a new Gus Kit when it is time, and bring the way to it on; returns whether the line changed. It neither comes
    /// nor goes while the hand draws.
    pub fn mind_update(&mut self, now: Instant) -> bool {
        if self.hand_is_down() { return false; }
        if let Some(group) = &mut self.group {
            let others = group.asker.others();
            if others > std::mem::replace(&mut self.update.others, others) { self.update.look_soon(); }
            self.update.look(now);
            group.asker.tell(self.update.ready);
            group.door.ready = self.update.ready;
        } else { self.update.look(now); }
        let before = self.message.clone();
        self.go_on_reopening(now);
        let u = &self.update;
        let says = if u.going.is_some() { Some(GOES) } else if !u.ready || u.later { None } else if self.is_together() { Some(PARTS) } else { Some(READY) };
        let other = std::mem::replace(&mut self.update.says, says) != says;
        if other { (self.update.over, self.update.held) = (None, None); }
        other || self.message != before
    }
    /// The user wants the new one. What is in hand is put on the drawing, and what the file worker does comes first.
    pub fn reopen(&mut self) {
        if self.update.going.is_some() || !self.place_all() { return; }
        let busy = self.file_busy();
        if !busy { self.message.clear(); }
        self.update.going = Some(Going::Waits(busy));
    }
    fn go_on_reopening(&mut self, now: Instant) {
        // A save that began meanwhile ends here, too.
        if self.quit || self.file_busy() { if let Some(Going::Waits(any)) = &mut self.update.going { *any = true; } return; }
        match self.update.going.take() {
            None => {}
            // The save ended in a question, which is answered first.
            Some(Going::Waits(_)) if self.covered() => {}
            Some(Going::Waits(true)) if self.status_kind() == super::StatusKind::Error && !self.message.is_empty() => self.stay(None, &self.message.clone()),
            // Without a list for the new one, this is the end of what is open here, about which every end asks.
            Some(Going::Waits(_)) => if self.book.is_some() { self.start_new(now) } else { self.ask(Pending::Reopen) },
            Some(Going::Ends(new)) => self.update.going = Some(Going::Ends(new)),
            Some(Going::Starts(mut new)) => match new.is_up(now) {
                None => self.update.going = Some(Going::Starts(new)),
                Some(Err(why)) => self.stay(Some(new), &format!("the new one did not start ({why})")),
                Some(Ok(())) => {
                    if !self.place_all() { return new.stop(); }
                    self.hear_out(0..self.tabs.pages.len());
                    match self.write_all_down() {
                        Ok(()) => { self.update.going = Some(Going::Ends(new)); self.quit = true; }
                        Err(why) => self.stay(Some(new), &why),
                    }
                }
            },
        }
    }
    /// This Gus Kit goes on, and says why.
    fn stay(&mut self, new: Option<New>, why: &str) {
        if let Some(new) = new { new.stop(); }
        self.message = format!("This Gus Kit stays open: {why}");
    }
    /// All that is drawn, and what is open, on the disk.
    fn write_all_down(&mut self) -> Result<(), String> {
        self.keeper.check();
        self.keep_all().map_err(|lost| lost.why)?;
        self.write_book()
    }
    pub fn start_new(&mut self, now: Instant) {
        let Some(path) = self.update.program.as_ref().map(|program| program.path.clone()) else { return };
        let new = self.write_all_down().and_then(|()| New::start(&path, now).map_err(|why| format!("the new one did not start ({why})")));
        match new { Ok(new) => self.update.going = Some(Going::Starts(new)), Err(why) => self.stay(None, &why) }
    }

    pub fn offer(&self) -> Option<Offer> { self.update.says.map(|says| Offer::of(says, self.layout.logical(self.layout.status), self.status(), Theme::active())) }
    /// The line and its buttons for the window's tree, in logical units.
    pub fn offer_nodes(&self) -> Vec<Node> {
        let Some(offer) = self.offer() else { return Vec::new() };
        let node = |key: &str, role, name: &str, at: Rect| Node { key: key.into(), parent: Some("root".into()), role, name: name.into(), value: libjson::Value::Null, bounds: at.as_tree_rect(), clip: at.as_tree_rect(), flags: vec![Flag::Enabled, Flag::Visible] };
        let buttons = offer.buttons.iter().zip(["update-reopen", "update-later"]).zip(BUTTONS).map(|((r, key), name)| node(key, Role::Button, name, *r));
        std::iter::once(node("update", Role::Text, self.update.says.unwrap_or_default(), offer.at)).chain(buttons).collect()
    }
}

/// The pointer over the line's buttons. Returns `None` for what is not theirs.
pub fn pointer(app: &mut App, menu: &MenuBar, delivered: &breengel::Delivered, redraw: &mut bool) -> Option<Handled> {
    let offer = app.offer().filter(|_| !(menu.is_open() || app.covered()));
    let s = app.layout.scale;
    // What a press began elsewhere keeps the pointer until its release.
    let free = !(app.panel.is_open() || app.hand_is_down() || app.travel.holds() || app.panel.down && !app.update.down);
    let at = |x: i32, y: i32| offer.as_ref().filter(|_| free).and_then(|offer| offer.button(x / s, y / s));
    let u = &mut app.update;
    let before = (u.over, u.held);
    let mut click = None;
    let taken = match delivered.event {
        Event::MouseButton { button: breengel::buttons::LEFT, pressed: true, x, y } => { (u.over, u.held) = (at(x, y), at(x, y)); u.down = u.held.is_some(); u.down }
        Event::MouseButton { button: breengel::buttons::LEFT, pressed: false, x, y } => { u.over = at(x, y); click = u.held.take().filter(|held| u.over == Some(*held)); std::mem::take(&mut u.down) }
        Event::MouseMove { x, y } => { u.over = at(x, y); u.down || u.over.is_some() }
        Event::PointerLeave { .. } => { u.over = None; u.down }
        Event::PointerCancel => { (u.over, u.held, u.down) = (None, None, false); false }
        _ => return None,
    };
    let shows = before != (u.over, u.held);
    match click {
        Some(0) => app.reopen(),
        Some(_) => { app.update.later = true; app.update.over = None; }
        None => {}
    }
    if click.is_some() { app.mind_update(Instant::now()); super::invalidate(app, redraw, None); }
    else if shows { let part = part_of(app.layout.status); super::invalidate(app, redraw, Some(part)); }
    if !taken { return None; }
    // A pointer that came here left the palette, and its tooltip.
    let left = super::change_panel(app, redraw, Panel::leave);
    Some(if shows || left || click.is_some() { Handled::Redraw } else { Handled::NoChange })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{end, keeper::Keeper, restore::{self, Book, Load}, tests::{canvas_area_app, pen, Pointer}, versions, StatusKind, NEW as NEW_TAB};
    use libcollab::wire::{Change, DrawOp};
    use std::os::unix::fs::PermissionsExt;

    /// How a test calls the program that it starts: as the test below that plays the new one.
    pub const NEW: [&str; 3] = ["--exact", "update::tests::the_new_one", "--nocapture"];
    const HOME: &str = "GUSKIT_TEST_HOME";

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("guskit-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn put(path: &Path, text: &str) {
        let beside = path.with_extension("part");
        fs::write(&beside, text).unwrap();
        fs::set_permissions(&beside, fs::Permissions::from_mode(0o755)).unwrap();
        fs::rename(beside, path).unwrap();
    }
    fn of(path: &Path) -> Program { Program { path: path.into(), file: number(&fs::metadata(path).unwrap()) } }
    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        for _ in 0..30_000 { if done() { return; } std::thread::sleep(Duration::from_millis(1)); }
        panic!("{what} did not come");
    }
    /// A Gus Kit with a home of its own, as `main` begins it.
    fn begin(home: &Path) -> App {
        let mut app = canvas_area_app(1);
        app.stage = None;
        app.keeper = Keeper::new(home.join(versions::FOLDER));
        app.book = soon(|| Book::of(home));
        assert!(app.book.is_some());
        app.open_again();
        app
    }
    /// One round of the loop in `main`.
    fn turn(app: &mut App) { app.start_file_io(); app.settle(); app.mind_update(Instant::now()); }

    #[test]
    fn another_file_in_its_place_is_noticed_and_the_same_one_touched_is_not() {
        let dir = folder("replaced");
        let path = dir.join("guskit");
        put(&path, "one");
        let program = of(&path);
        assert!(!program.is_replaced());
        fs::File::options().write(true).open(&path).unwrap().set_modified(std::time::SystemTime::now() + Duration::from_secs(60)).unwrap();
        assert!(!program.is_replaced(), "it was only touched");
        // Another one that cannot be started, and none at all, are no new Gus Kit.
        put(&path, "two");
        assert!(program.is_replaced());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!program.is_replaced());
        fs::remove_file(&path).unwrap();
        assert!(!program.is_replaced());
        // The place that a system tells of a program whose file is gone.
        assert_eq!(named(dir.join("guskit (deleted)")), path);
        assert!(Program::own().is_some_and(|own| !own.is_replaced()));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn it_is_offered_at_a_quiet_moment_and_can_wait() {
        let dir = folder("offered");
        let (path, now) = (dir.join("guskit"), Instant::now());
        put(&path, "one");
        let mut app = canvas_area_app(1);
        app.update = Update::of(Some(of(&path)));
        assert!(!app.mind_update(now) && app.offer().is_none());
        put(&path, "two");
        assert!(!app.mind_update(now + EVERY / 2), "it was looked at a moment ago");
        // Not in the middle of a stroke.
        app.update.comes_to_front();
        let mut pointer = Pointer::new();
        let on = app.layout.view;
        pointer.button(&mut app, true, (on.x + on.w / 2, on.y + on.h / 2));
        assert!(app.hand_is_down() && !app.mind_update(now + 2 * EVERY));
        pointer.button(&mut app, false, (on.x + on.w / 2, on.y + on.h / 2));
        assert!(app.mind_update(now + 2 * EVERY));
        let offer = app.offer().unwrap();
        assert!(app.layout.logical(app.layout.status).contains(offer.at.x, offer.at.y) && offer.words == READY, "{}", offer.words);
        // What it costs others is said in the smallest window too, beside a long status.
        let row = app.layout.logical(app.layout.status);
        assert_eq!(Offer::of(PARTS, row, &"why ".repeat(40), Theme::active()).words, SHORT_PARTS);
        // Later is until the window comes to the front.
        let button = offer.buttons[1];
        pointer.click(&mut app, (button.x + 3, button.y + 3));
        assert!(app.offer().is_none() && !app.mind_update(now + 9 * EVERY));
        app.update.comes_to_front();
        assert!(app.mind_update(now + 9 * EVERY) && app.offer().is_some());
        // Somebody whom a newer one refuses hears that it is here.
        let why = "Session refused: this session needs the newer Gus Kit";
        assert!(app.update.explain(why.into(), now).ends_with("Reopen Gus Kit to join"));
        assert_eq!(Update::default().explain(why.into(), now), why);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_save_or_a_new_one_that_fails_leaves_this_one_open() {
        let dir = folder("fails");
        let path = dir.join("guskit");
        put(&path, "one");
        let program = of(&path);
        put(&path, "#!/bin/sh\ntouch \"${0%/*}/began\"\nexit 1\n");
        let mut app = begin(&dir);
        app.put(pen(&[(5, 5), (60, 9)], [200, 0, 0]));
        app.update = Update::of(Some(program));
        let drawn = app.whole().state();
        let stays = |app: &mut App, why: &str| {
            app.reopen();
            wait(why, || { turn(app); app.update.going.is_none() });
            assert!(!app.quit && app.whole().state() == drawn && app.status().contains(why) && app.status_kind() == StatusKind::Error, "{}", app.status());
            assert_eq!(app.offer().unwrap().buttons.len(), 2, "it can be tried again");
        };
        // The save that is under way has no folder.
        app.save_named(dir.join("none/boat.gus"), crate::Over::Ask);
        app.start_file_io();
        assert!(app.file_busy());
        stays(&mut app, "This Gus Kit stays open");
        assert!(!dir.join("began").exists(), "{}", app.status());
        // The folder of the copies cannot be made.
        let folder = dir.join(versions::FOLDER);
        app.keeper.finish().unwrap();
        fs::remove_dir_all(&folder).unwrap();
        fs::write(&folder, "in its place").unwrap();
        stays(&mut app, "This Gus Kit stays open");
        assert!(!dir.join("began").exists(), "nothing begins before all is written");
        fs::remove_file(&folder).unwrap();
        stays(&mut app, "the new one did not start");
        assert!(dir.join("began").exists() && fs::read_dir(&folder).unwrap().count() == 1);
        drop(app);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Three processes: this one puts another program in place of the old one while that runs, the old one reopens itself, and
    /// the new one has all that was open.
    #[test]
    fn one_that_is_replaced_while_it_runs_reopens_with_all_its_tabs() {
        let dir = folder("handover");
        let path = dir.join("guskit");
        let own = std::env::current_exe().unwrap();
        fs::copy(&own, &path).unwrap();
        let mut old = Command::new(&path).args(["--exact", "update::tests::the_old_one", "--nocapture"]).env(HOME, &dir).spawn().unwrap();
        wait("the old one", || dir.join("runs").exists());
        fs::copy(&own, dir.join("next")).unwrap();
        fs::rename(dir.join("next"), &path).unwrap();
        assert!(old.wait().unwrap().success());
        wait("the new one", || dir.join("opened").exists());
        assert_eq!(fs::read_to_string(dir.join("opened")).unwrap(), fs::read_to_string(dir.join("runs")).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
    /// The names, the drawings, and which one is in front.
    fn open(app: &App) -> String { (0..app.tabs.pages.len()).map(|i| format!("{} {:?} {}\n", app.name_at(i), app.whole_at(i).state(), i == app.tabs.front)).collect() }
    #[test]
    fn the_old_one() {
        let Some(home) = std::env::var_os(HOME).map(PathBuf::from) else { return };
        let program = Program::own();
        let mut app = begin(&home);
        app.update = Update::of(program);
        for n in 0..3 {
            if n > 0 { app.action(NEW_TAB); }
            app.put(pen(&[(5, 5 + n), (60, 9)], [200, 0, 0]));
        }
        app.save_named(home.join("boat.gus"), crate::Over::Ask);
        wait("the save", || { turn(&mut app); !app.file_busy() });
        app.put(pen(&[(9, 90), (60, 99)], [0, 0, 200]));
        // One with a file and a copy of what was done since, of which all is gone by now.
        app.action(NEW_TAB);
        app.put(pen(&[(5, 5), (60, 9)], [200, 0, 0]));
        app.save_named(home.join("gone.gus"), crate::Over::Ask);
        wait("the save", || { turn(&mut app); !app.file_busy() });
        app.put(pen(&[(9, 90), (60, 99)], [0, 0, 200]));
        app.keep();
        let gone = app.whole().rows().map(|row| DrawOp::Change { thing: row.0, change: Change::Remove }).collect();
        app.put(gone);
        assert!(app.whole().is_bare() && app.unsaved_at(app.tabs.front));
        // And one with nothing on it, in front.
        app.action(NEW_TAB);
        assert_eq!((app.tabs.pages.len(), app.tabs.front), (5, 4));
        put(&home.join("runs"), &open(&app));
        wait("the line", || { app.update.look_soon(); turn(&mut app); app.offer().is_some() });
        let button = app.offer().unwrap().buttons[0];
        Pointer::new().click(&mut app, (button.x + 3, button.y + 3));
        wait("the end", || { turn(&mut app); app.quit });
        end(app, ());
    }
    #[test]
    fn the_new_one() {
        let Some(home) = std::env::var_os(HOME).map(PathBuf::from) else { return };
        assert!(Book::of(&home).is_none(), "the old one still has all");
        take_over();
        let mut app = begin(&home);
        wait("what was open", || { turn(&mut app); !app.reads_again() && app.tabs.pages.iter().all(|page| page.load == Load::Done) });
        put(&home.join("opened"), &open(&app));
        assert!(home.join(restore::FILE).exists());
    }
}
