//! The color of the shirt that this user wears: of the sleeve on the arm that the drawing shows, and of the name that the
//! others see. Edit > Shirt Color has a round swatch for each. It is the user's own, in the settings and not in the drawing,
//! and goes along into every session (`super::hold::says_shirt`, `super::lines`).
use super::{cursors::{ink, shirt, SHIRTS}, settings, App, Color, Event, Clip, Handled, Rect, Surface, Theme};
use libbui::{text, tree::{Flag, Node, Role}, widget::dialog::{centered, draw_panel}, Key};
use std::path::PathBuf;

const TITLE: &str = "Shirt Color";
/// A swatch with its name, and the swatch's diameter, in logical units.
const CELL: (i32, i32) = (66, 78);
const DISC: i32 = 44;
const PAD: i32 = 18;
const HEAD: i32 = 34;

#[derive(Default)]
pub struct Shirt {
    /// The place in `SHIRTS`: 0 is the color that somebody has who chose none.
    pub number: u8,
    file: Option<PathBuf>,
    /// The swatches, while they are there: the one under the pointer, and the one that a press began on.
    open: Option<[Option<u8>; 2]>,
}
impl Shirt {
    /// The one that the user chose in an earlier run, or that somebody wrote into the settings.
    pub fn of(home: &std::path::Path) -> Self {
        let file = home.join(settings::FILE);
        let name = settings::get(&file, "shirt").unwrap_or_default();
        let number = SHIRTS.iter().position(|(known, _)| known.eq_ignore_ascii_case(name.trim())).unwrap_or(0);
        Self { number: number as u8, file: Some(file), open: None }
    }
    pub fn is_open(&self) -> bool { self.open.is_some() }
}

fn panel(window: Rect) -> Rect { centered(window, CELL.0 * SHIRTS.len() as i32 + 2 * PAD, HEAD + CELL.1 + 2 * PAD) }
fn cell(panel: Rect, number: u8) -> Rect { Rect::new(panel.x + PAD + CELL.0 * i32::from(number), panel.y + PAD + HEAD, CELL.0, CELL.1) }
fn at(panel: Rect, x: i32, y: i32) -> Option<u8> { (0..SHIRTS.len() as u8).find(|&i| cell(panel, i).contains(x, y)) }

impl App {
    /// The color that this user has without a choice: by the name, or by the number in the session.
    fn usual(&self) -> [u8; 3] {
        let id = self.live().and_then(|session| session.core.model.id);
        self.cursors.color_of(&self.my_name(), id.map_or(1, usize::from))
    }
    /// The color of this user's sleeve, which is the one that the others see this user in.
    pub fn sleeve(&self) -> [u8; 3] { shirt(self.shirt.number).unwrap_or_else(|| self.usual()) }
    /// Edit > Shirt Color.
    pub fn show_shirts(&mut self) { self.shirt.open = Some([None; 2]); }
    /// Wear another one, from now on and in the next run.
    pub fn wear(&mut self, number: u8) {
        self.shirt.number = number;
        // The others hear of it at once.
        self.hold.beaten = None;
        let Some(file) = &self.shirt.file else { return };
        if let Err(e) = settings::put(file, "shirt", SHIRTS[usize::from(number)].0) { self.message = format!("{TITLE}: this choice was not saved: {e}"); }
    }
    pub fn draw_shirts(&self, fb: &mut Surface, theme: &Theme) {
        let Some([over, _]) = self.shirt.open else { return };
        let (p, s) = (panel(self.logical_window()), fb.ui_scale() as i32);
        let rgb = |c: [u8; 3]| Color::rgb(c[0], c[1], c[2]);
        draw_panel(fb, p, theme);
        text::draw_in(fb, TITLE, &Rect::new(p.x + PAD, p.y + PAD - 4, p.w - 2 * PAD, HEAD - 8), text::Align::Center, theme.text.heading, theme.text_primary, theme);
        for (i, (name, color)) in (0u8..).zip(SHIRTS) {
            let r = cell(p, i);
            let color = if i == 0 { self.usual() } else { color };
            let (x, y) = (r.center_x(), r.y + 4 + DISC / 2);
            let mut disc = |d: i32, c: Color| libgfx::smooth::disc(fb, x * s - d * s / 2, y * s - d * s / 2, d * s, c);
            // The one that is worn has a ring round it, clear of it, and a check mark.
            if i == self.shirt.number { disc(DISC + 10, theme.accent); disc(DISC + 5, theme.group.back); }
            else if over == Some(i) { disc(DISC + 6, theme.border); }
            disc(DISC, rgb(color));
            if i == self.shirt.number {
                let mark = || vec![[[0.0, 9.0], [2.6, 6.4], [7.0, 10.8], [17.4, 0.4], [20.0, 3.0], [7.0, 16.0]].map(|p: [f32; 2]| p.map(|v| v * s as f32)).to_vec()];
                libgfx::smooth::outline(fb, KEY | s as u64, (x - 10) * s, (y - 8) * s, 20 * s, 16 * s, mark, rgb(ink(color)));
            }
            text::draw_in(fb, &capital(name), &Rect::new(r.x, r.y + DISC + 10, r.w, 20), text::Align::Center, theme.text.small, theme.text_primary, theme);
        }
    }
    /// The panel, `shirt`, and its swatches, `shirt-` and the name of each, in logical units.
    pub fn shirt_nodes(&self) -> Vec<Node> {
        if !self.shirt.is_open() { return Vec::new(); }
        let p = panel(self.logical_window());
        let node = |key: String, parent: &str, role, name: String, r: Rect, chosen: bool| {
            let mut flags = vec![Flag::Enabled, Flag::Visible];
            if chosen { flags.push(Flag::Selected); }
            Node { key, parent: Some(parent.into()), role, name, value: libjson::Value::Null, bounds: r.as_tree_rect(), clip: r.as_tree_rect(), flags }
        };
        let swatches = (0u8..).zip(SHIRTS).map(|(i, (name, _))| node(format!("shirt-{name}"), "shirt", Role::Button, capital(name), cell(p, i), i == self.shirt.number));
        std::iter::once(node("shirt".into(), "root", Role::Dialog, TITLE.into(), p, false)).chain(swatches).collect()
    }
}
/// The name that libgfx keeps the check mark under.
const KEY: u64 = 0x5B1D << 48;
fn capital(name: &str) -> String { name[..1].to_uppercase() + &name[1..] }

/// The keys and the pointer while the swatches are there. Returns `None` for what is not theirs.
pub fn input(app: &mut App, delivered: &breengel::Delivered, redraw: &mut bool) -> Option<Handled> {
    let [over, held] = app.shirt.open?;
    // A question that a file asks meanwhile lies over the swatches, and goes first.
    if app.dialog_mut().is_some() { app.shirt.open = None; return None; }
    let (p, s) = (panel(app.logical_window()), app.layout.scale);
    let last = SHIRTS.len() as u8 - 1;
    let mut open = Some([over, held]);
    let before = app.shirt.number;
    let mut worn = before;
    let theirs = match &delivered.event {
        Event::MouseMove { x, y } => { open = Some([at(p, x / s, y / s), held]); true }
        Event::MouseButton { button: breengel::buttons::LEFT, pressed, x, y } => {
            let on = at(p, x / s, y / s);
            if *pressed { open = p.contains(x / s, y / s).then_some([on, on]); }
            else { if on.is_some() && on == held { worn = on.unwrap_or(worn); } open = Some([on, None]); }
            true
        }
        Event::MouseButton { .. } | Event::Scroll { .. } | Event::Text { .. } => true,
        Event::PointerLeave { .. } | Event::PointerCancel => { open = Some([None; 2]); true }
        Event::KeyPress { .. } => {
            match delivered.event.key_input().map(|input| input.key) {
                Some(Key::Left) => worn = worn.saturating_sub(1),
                Some(Key::Right) => worn = (worn + 1).min(last),
                Some(Key::Escape | Key::Enter | Key::Space) => open = None,
                _ => {}
            }
            true
        }
        // The question that a close asks has the window for itself.
        Event::CloseRequested => { open = None; false }
        _ => return None,
    };
    let shows = open != Some([over, held]) || worn != before;
    app.shirt.open = open;
    if worn != before { app.wear(worn); }
    // Under the swatches is the drawing, and the sidebar's avatar goes with the shirt.
    let part = Clip::new(p.x * s, p.y * s, p.w * s, p.h * s);
    if shows { super::invalidate(app, redraw, (open.is_some() && worn == before).then_some(part)); }
    if !theirs { return None; }
    Some(if shows { Handled::Redraw } else { Handled::NoChange })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tests::{canvas_area_app, Pointer}, SHIRT};
    use breengel::Modifiers;

    /// A swatch puts the shirt on at once and for the next run, and nothing of that is on the drawing or in its history.
    #[test]
    fn a_shirt_is_chosen_with_a_click_and_kept() {
        let home = std::env::temp_dir().join(format!("guskit-shirt-{}", std::process::id()));
        let file = home.join(settings::FILE);
        settings::put(&file, "sidebar", "off").unwrap();
        let (mut app, mut pointer) = (canvas_area_app(2), Pointer::new());
        app.shirt = Shirt::of(&home);
        let (usual, drawn) = (app.sleeve(), app.canvas().state());
        assert!(app.shirt.number == 0 && app.shirt_nodes().is_empty() && !app.covered());
        app.command(SHIRT);
        assert!(app.covered());
        let s = app.layout.scale;
        let place = |app: &App, key: &str| { let n = app.shirt_nodes().into_iter().find(|n| n.key == key).unwrap().bounds.map(|v| v as i32 * s); (n[0] + n[2] / 2, n[1] + n[3] / 2) };
        let chosen = |app: &App| app.shirt_nodes().into_iter().filter(|n| n.flags.contains(&Flag::Selected)).map(|n| n.key).collect::<Vec<_>>();
        assert_eq!((chosen(&app), app.shirt_nodes().len()), (vec!["shirt-usual".to_string()], 1 + SHIRTS.len()));
        let blue = place(&app, "shirt-blue");
        pointer.click(&mut app, blue);
        assert_eq!((chosen(&app), app.sleeve(), Some(app.sleeve())), (vec!["shirt-blue".to_string()], SHIRTS[1].1, shirt(1)));
        assert_eq!((Shirt::of(&home).number, settings::get(&file, "sidebar").as_deref()), (1, Some("off")));
        // The arrows go along the row, and a press beside it only closes it.
        pointer.key(&mut app, 106, "", Modifiers::default());
        assert_eq!((Shirt::of(&home).number, app.shirt.is_open()), (2, true));
        let view = app.layout.view;
        pointer.click(&mut app, (view.x + 5, view.y + 5));
        assert!(!app.covered() && app.canvas().state() == drawn && app.undo_depth() == 0 && app.sleeve() == SHIRTS[2].1);
        app.command(SHIRT);
        let first = place(&app, "shirt-usual");
        pointer.click(&mut app, first);
        pointer.key(&mut app, 1, "", Modifiers::default());
        assert!(!app.covered() && app.sleeve() == usual && Shirt::of(&home).number == 0 && app.message.is_empty(), "{}", app.message);
        // Somebody writes the line, and a name that is none is no color.
        for (line, number) in [("green", 3), ("Yellow", 6), ("plaid", 0), ("", 0)] {
            std::fs::write(&file, format!("sounds=off\nshirt={line}\nlayers=on\n")).unwrap();
            assert_eq!(Shirt::of(&home).number, number, "{line}");
        }
        std::fs::remove_dir_all(home).unwrap();
    }

    /// Every shirt has a name that can be read on it.
    #[test]
    fn a_name_can_be_read_on_every_shirt() {
        let light = |c: [u8; 3]| { let [r, g, b] = c.map(|v| (f32::from(v) / 255.0).powf(2.2)); 0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05 };
        for (name, color) in &SHIRTS[1..] {
            let (a, b) = (light(*color), light(ink(*color)));
            assert!(a.max(b) / a.min(b) > 3.5, "{name}: {}", a.max(b) / a.min(b));
        }
    }
}
