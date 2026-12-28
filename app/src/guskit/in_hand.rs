//! Which tool this user's own hand shows over the drawing, and what the keys of a text strike (`super::hold`).
use super::{hold::{at_rest, Carried, Doing, Key, Struck, Tool, APART, REPEATS}, select::Grip, App, Clip, ERASER, FILL, PULL, SELECT, TEXT};
use libbui::pointer::Shape;
use std::time::Instant;

/// The pointer that the desktop shows over this window.
pub struct Told {
    /// The shape that it has where it shows.
    pub wanted: Shape,
    /// What the desktop took last, or nothing after it did not take one: it may have that one, or the one before.
    told: Option<Shape>,
}
impl Default for Told { fn default() -> Self { Self { wanted: Shape::Arrow, told: Some(Shape::Arrow) } } }
impl Told {
    /// Have the desktop show the pointer, or none while a tool `hides` it. `send` says whether that got there, and what did not
    /// is sent again at the next call.
    pub fn tell(&mut self, hides: bool, send: impl FnOnce(Shape) -> bool) {
        let shape = if hides { Shape::Hidden } else { self.wanted };
        if self.told != Some(shape) { self.told = send(shape).then_some(shape); }
    }
}

impl App {
    /// The color of this user's sleeve, which is the one that the others see this user in.
    fn sleeve(&self) -> [u8; 3] {
        let id = self.live().and_then(|session| session.core.model.id);
        self.cursors.color_of(&self.my_name(), id.map_or(1, usize::from))
    }
    /// What the hand does over the drawing, if a tool shows there: not under a menu or a dialog, nor where the pointer has a shape
    /// that says something, as over a handle. `shape` is the one that was asked for.
    fn doing(&self, menu: bool, shape: Shape) -> Option<Doing> {
        let (x, y) = self.pointed;
        if menu || self.covered() || self.panel.is_open() || self.file_busy() || !self.view.has(x, y) || self.travel.over.is_some() || self.travel.holds() && self.travel.pan.is_none() || self.panel.down && !self.hold.inside { return None; }
        let pans = self.travel.pan.is_some() || self.travel.space && !self.hand_is_down();
        let doing = |tool, down, far| Some(Doing { tool, at: (x, y), down, far, paint: self.paint(), color: self.sleeve(), other: false });
        if pans { return doing(Tool::Pushes, self.travel.pan.is_some(), 0.0); }
        let hand = matches!(self.tool, PULL | SELECT);
        if !(shape == Shape::Arrow || shape == Shape::Hand && hand) || self.is_on_arrow((x, y)) || self.is_on_sign((x, y)) || !self.takes_strokes() { return None; }
        match self.chosen_tool()? {
            Tool::Pulls => {
                let far = self.jiggle.held.map_or(0.0, |(press, _)| { let from = self.view.spot(press); ((x - from.0) as f32).hypot((y - from.1) as f32) / self.view.scale as f32 });
                doing(Tool::Pulls, self.jiggle.held.is_some(), far)
            }
            Tool::Points if self.select.drags() => if self.select.grip() == Some(Grip::Move) { doing(Tool::Grips, true, 0.0) } else { None },
            Tool::Points => if self.hold.fine { None } else { doing(Tool::Points, false, 0.0) },
            tool => doing(tool, self.stroke.is_some(), 0.0),
        }
    }
    /// What the hand holds with the tool that is chosen. A text has the pointer of its own.
    fn chosen_tool(&self) -> Option<Tool> {
        Some(match self.tool { TEXT => return None, 1 => Tool::Brush, FILL => Tool::Bucket, ERASER => Tool::Eraser, PULL => Tool::Pulls, SELECT => Tool::Points, _ => Tool::Pencil })
    }
    /// Bring the tool in the hand to where the pointer is now. Returns the parts of the window that changed.
    pub fn carry(&mut self, now: Instant, menu: bool, shape: Shape) -> Vec<Clip> {
        let doing = self.doing(menu, shape);
        let shown: Vec<Key> = self.hold.own.keys().chain(self.cursors.carried().flat_map(Carried::keys)).collect();
        self.hold.rack.take(&shown);
        let likely = self.chosen_tool().filter(|_| doing.is_none() && !self.panel.is_open() && !self.panel.down).map_or_else(Vec::new, |tool| at_rest(tool, self.paint(), self.sleeve()));
        let view = self.view.window;
        let mut parts: Vec<Clip> = self.hold.own.step(now, doing, &mut self.hold.rack, view).into_iter().collect();
        parts.extend(self.hold.dents.step(now, self.text.as_ref(), &self.view));
        self.hold.order(now, self.cursors.things(), likely);
        // The frame round the text gives a little under each strike.
        let jolts = self.text.is_some() && self.hold.dents.jolts(now);
        if std::mem::replace(&mut self.hold.jolted, jolts) != jolts { parts.extend(self.text_bounds()); }
        parts
    }
    /// Whether the desktop's pointer shows over this window: not while the tool does.
    pub fn pointer_shows(&self) -> bool { !self.hold.own.shows() }
    /// Where the next letter of the text that is being written lands, on the drawing: a little before the caret.
    pub fn lands(&self) -> Option<(i32, i32)> { self.text.as_ref().map(|text| { let r = text.place(); (r.x - r.h / 5, r.y + r.h * 11 / 20) }) }
    /// The bucket pours, and the others are told.
    pub fn pour(&mut self) {
        self.beats(Struck::Pour);
        self.hold.own.pour(Instant::now());
    }
    /// Count one more of what happens in a moment, for the message that goes out next.
    fn beats(&mut self, kind: Struck) { self.hold.beat = (kind as u8) << 5 | (self.hold.beat + 1) & 31; }
    /// A key did something to the text: it is seen and heard, and the others are told. A key that is held is no machine gun.
    pub fn strike(&mut self, kind: Struck) {
        let (now, held) = (Instant::now(), self.hold.repeats);
        self.hold.writes = true;
        if self.hold.struck.is_some_and(|at| now.duration_since(at) < if held { REPEATS } else { APART }) { return; }
        self.hold.struck = Some(now);
        self.beats(kind);
        if matches!(kind, Struck::Letter | Struck::Bell) {
            let color = self.paint().color;
            if let Some((text, number)) = self.text.as_ref().and_then(|text| Some((text, text.last_letter()?))) { self.hold.dents.strike(now, text, number, held, color); }
        }
        self.hear_strike(kind, if held { 0.5 } else { 1.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{canvas_area_app, writing_app, Pointer};
    use breengel::Modifiers;
    use std::time::Duration;

    /// What the hand shows with the pointer as it is.
    fn tool(app: &App, menu: bool, shape: Shape) -> Option<Tool> { app.doing(menu, shape).map(|doing| doing.tool) }

    #[test]
    fn a_tool_shows_over_the_drawing_alone() {
        let mut app = canvas_area_app(1);
        let mut pointer = Pointer::new();
        let v = app.layout.view;
        let (on, off) = ((v.x + 300, v.y + 200), (app.layout.tools[1].x + 4, app.layout.tools[1].y + 4));
        for (number, held) in [Tool::Pencil, Tool::Brush, Tool::Pencil, Tool::Pencil, Tool::Pencil, Tool::Bucket, Tool::Eraser].into_iter().enumerate() {
            app.tool = number;
            pointer.move_to(&mut app, on);
            assert_eq!(tool(&app, false, Shape::Arrow), Some(held), "tool {number}");
        }
        // A menu that is open, a shape that says something, and what lies beside the drawing.
        assert_eq!((tool(&app, true, Shape::Arrow), tool(&app, false, Shape::Hand)), (None, None));
        pointer.move_to(&mut app, off);
        assert_eq!(tool(&app, false, Shape::Arrow), None);
        // A press there that comes over the drawing brings none, and one that began on the drawing keeps it.
        app.panel.down = true;
        app.pointed = on;
        assert_eq!(tool(&app, false, Shape::Arrow), None);
        app.hold.inside = true;
        assert_eq!(tool(&app, false, Shape::Arrow), Some(Tool::Eraser));
        (app.panel.down, app.tool) = (false, TEXT);
        assert_eq!(tool(&app, false, Shape::Arrow), None, "a text has its own pointer");
        (app.tool, app.travel.space) = (PULL, true);
        assert_eq!(tool(&app, false, Shape::Hand), Some(Tool::Pushes));
        app.travel.space = false;
        assert_eq!(tool(&app, false, Shape::Arrow), Some(Tool::Pulls));
    }

    /// The desktop did not hear that the pointer shows again, and then hears it without another change of its shape. After it
    /// did not say whether it hid the pointer, it is told to show it in any case.
    #[test]
    fn the_desktop_hears_of_its_pointer_until_it_has() {
        let (mut told, mut sent) = (Told::default(), Vec::new());
        for (hides, arrives) in [(false, true), (true, true), (true, true), (false, false), (false, false), (false, true), (false, true), (true, false), (false, true)] {
            told.tell(hides, |shape| { sent.push((shape, arrives)); arrives });
        }
        use Shape::{Arrow, Hidden};
        assert_eq!(sent, [(Hidden, true), (Arrow, false), (Arrow, false), (Arrow, true), (Hidden, false), (Arrow, true)]);
    }

    /// A fill is done at its press, and the others are told that the bucket pours.
    #[test]
    fn a_fill_pours_once() {
        let mut app = canvas_area_app(1);
        let (v, mut pointer) = (app.layout.view, Pointer::new());
        app.tool = FILL;
        pointer.click(&mut app, (v.x + 300, v.y + 200));
        assert_eq!((app.hold.beat, app.undo_depth()), (6 << 5 | 1, 1));
    }

    /// Each key strikes, and one that is held some times a second. All of the letters are there at once in any case.
    #[test]
    fn a_held_key_and_a_paste_are_no_machine_gun_and_no_letter_waits() {
        let (mut app, mut pointer) = writing_app();
        let v = app.layout.view;
        pointer.click(&mut app, (v.x + 100, v.y + 100));
        pointer.key(&mut app, 48, "b", Modifiers::default());
        assert_eq!((app.hold.beat, app.hold.dents.jolts(Instant::now())), (1 << 5 | 1, true));
        (app.hold.repeats, app.hold.struck) = (true, Some(Instant::now()));
        for _ in 0..50 { app.strike(Struck::Letter); }
        assert_eq!(app.hold.beat, 1 << 5 | 1);
        app.hold.struck = Some(Instant::now() - REPEATS);
        app.strike(Struck::Back);
        assert_eq!(app.hold.beat, 3 << 5 | 2);
        for text in ["w", "o", "r", "d"] { pointer.key(&mut app, 48, text, Modifiers::default()); }
        assert_eq!(app.text.as_ref().unwrap().text(), "bword");
    }

    /// Each letter has its dent from the first frame on and by itself, a paste has one for all, and what was taken away again has
    /// none. Then the paper is flat, and nothing is due any more.
    #[test]
    fn each_letter_lies_in_a_dent_of_its_own_until_the_paper_has_come_up() {
        super::super::hold::NO_CARD.set(true);
        let (mut app, mut pointer) = writing_app();
        let v = app.layout.view;
        pointer.click(&mut app, (v.x + 100, v.y + 100));
        let dents = |app: &mut App, now: Instant| { let App { hold, text, view, .. } = app; hold.dents.step(now, text.as_ref(), view); hold.dents.count() };
        let from = Instant::now();
        for (n, letter) in ["w", "o", "r"].into_iter().enumerate() {
            app.hold.struck = None;
            pointer.key(&mut app, 48, letter, Modifiers::default());
            assert_eq!(dents(&mut app, Instant::now()), n + 1);
        }
        assert!(from.elapsed() < Duration::from_millis(250), "the dents are still there");
        pointer.key(&mut app, breengel::keys::BACKSPACE, "\u{8}", Modifiers::default());
        assert_eq!(dents(&mut app, Instant::now()), 2);
        app.hold.struck = None;
        pointer.key(&mut app, 48, "pasted", Modifiers::default());
        assert_eq!(dents(&mut app, Instant::now()), 3);
        assert_eq!(dents(&mut app, Instant::now() + Duration::from_millis(400)), 0);
        assert_eq!(app.hold.dents.wake(Instant::now()), None);
    }
}
