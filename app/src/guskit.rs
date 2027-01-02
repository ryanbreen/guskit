//! Gus Kit drawing window.
use breengel::{Color, Event, Handled, Surface, Window};
use libbui::{InputState, Rect, Theme, pointer::Followed, shortcut::Shortcut, widget::menu_bar::{Menu, MenuBar, MenuEvent, MenuItem}};
use libgfx;
use libgfx::{bitmap_font, shapes, ttf_font::{self, CachedFont}, surface::Rect as Clip};
use libbui::widget::{file_browser::Held, file_picker::{FilePicker, PickerEvent}, status_line::{StatusKind, StatusLine}};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[path = "guskit/canvas.rs"] mod canvas;
#[path = "guskit/scene.rs"] mod scene;
use scene::{Drawing, Thing};
#[path = "guskit/collab.rs"] mod collab;
use libcollab::wire::{Area, Change, DrawOp, Id, Presence, Sight, BEFORE};
#[path = "guskit/stroke.rs"] mod stroke;
#[path = "guskit/cursors.rs"] mod cursors;
use cursors::Cursors;
#[path = "guskit/hold.rs"] mod hold;
use hold::{Hold, Struck};
#[path = "guskit/in_hand.rs"] mod in_hand;
#[path = "guskit/node.rs"] mod node;
#[path = "guskit/session_dialog.rs"] mod session_dialog;
#[path = "guskit/members.rs"] mod members;
#[path = "guskit/door.rs"] mod door;
#[path = "guskit/sidebar.rs"] mod sidebar;
#[path = "guskit/group.rs"] mod group;
use group::Group;
#[path = "guskit/layers.rs"] mod layers;
use layers::Layers;
#[path = "guskit/lines.rs"] mod lines;
#[path = "guskit/tabs.rs"] mod tabs;
use tabs::Tabs;
#[path = "guskit/restore.rs"] mod restore;
use restore::Load;
#[path = "guskit/joining.rs"] mod joining;
use joining::Joining;
#[path = "guskit/unsaved.rs"] mod unsaved;
#[path = "guskit/update.rs"] mod update;
use update::Update;
use libbui::widget::{dialog::{Dialog, DialogEvent, Kind}, form::{Form, Row, Section}};
#[path = "guskit/save_barrier.rs"] mod save_barrier;
#[path = "no_replace.rs"] mod no_replace;
#[path = "guskit/versions.rs"] mod versions;
#[path = "guskit/file_io.rs"] mod file_io;
#[path = "guskit/asking.rs"] mod asking;
#[path = "guskit/glimpse.rs"] mod glimpse;
#[path = "guskit/keeper.rs"] mod keeper;
use asking::{Asking, Picks};
use file_io::{Over, Picture};
use keeper::Keeper;
use versions::Seen;
use canvas::{textures::{Paint, TEXTURES}, History, Point};

/// As much of a name as has room in a title.
fn cut(name: &str, room: usize) -> &str {
    let mut end = name.len().min(room);
    while !name.is_char_boundary(end) { end -= 1; }
    &name[..end]
}
/// The window's title: the session's name while there is one, else the drawing's file name.
fn window_title(session: Option<&str>, file: Option<&Path>) -> String {
    let room = libbreenix::window::abi::limits::MAX_TITLE;
    if let Some(name) = session { return format!("Gus Kit ({})", cut(name, room - "Gus Kit ()".len())); }
    // A control character in a file's name is not part of a title.
    let name = file.and_then(Path::file_name).map(|n| n.to_string_lossy().replace(char::is_control, "\u{fffd}"));
    name.map_or_else(|| "Gus Kit".into(), |n| cut(&n, room).into())
}

/// Why a session on `port` could not start.
fn session_trouble(port: u16, error: libbreenix::error::Error) -> String {
    match error {
        libbreenix::error::Error::Os(libbreenix::errno::Errno::EADDRINUSE) =>
            format!("Another program on this machine is using port {port}, perhaps another Gus Kit that hosts. Close it and try again."),
        error => format!("Session: {error}"),
    }
}

/// Give the window the title `next`, if it does not have it.
fn retitle<E>(title: &mut String, next: String, window: u64, set_title: impl FnOnce(u64, &[u8]) -> Result<u64, E>) -> Result<(), E> {
    if next != *title {
        set_title(window, next.as_bytes())?;
        *title = next;
    }
    Ok(())
}

#[path = "guskit/dimensions.rs"] mod dimensions;
#[path = "guskit/room.rs"] mod room;
/// The room bwm's chrome takes in the look the session chose, once `breengel::look::apply`
/// has run.
fn chrome_room() -> [u32; 2] {
    room::chrome_room(chrome())
}
/// bwm's look in the session's choice: the chrome's tones, accent, hairline and type, which
/// Gus Kit's palette continues.
fn chrome() -> &'static bwm_look::Look {
    bwm_look::Look::named(Theme::active_name()).unwrap_or(&bwm_look::Look::CURRENT)
}
#[path = "guskit/layout.rs"] mod layout;
use layout::Layout;
#[path = "guskit/panel.rs"] mod panel;
use panel::{Choice, Panel, Well};
#[path = "guskit/view.rs"] mod view;
use view::View;
#[path = "guskit/travel.rs"] mod travel;
use travel::Travel;
#[path = "guskit/screen.rs"] mod screen;
use screen::Screen;
#[path = "guskit/progress.rs"] mod progress;
use progress::Progress;
#[path = "guskit/living.rs"] mod living;
use living::Living;
#[path = "guskit/piece.rs"] mod piece;
#[path = "guskit/lattice.rs"] mod lattice;
#[path = "guskit/bend.rs"] mod bend;
#[path = "guskit/relief.rs"] mod relief;
#[path = "guskit/slosh.rs"] mod slosh;
#[path = "guskit/jiggle.rs"] mod jiggle;
use jiggle::Jiggle;
#[path = "guskit/settings.rs"] mod settings;
#[path = "guskit/shirt.rs"] mod shirt;
use shirt::Shirt;
#[path = "guskit/sounds.rs"] mod sounds;
use sounds::Sounds;
#[path = "guskit/polygon.rs"] mod polygon;
use polygon::{Polygon, Reach, Step};
#[path = "guskit/select.rs"] mod select;
use select::Select;
#[path = "guskit/letters.rs"] mod letters;
#[path = "guskit/text.rs"] mod text;
use text::{Faces, Text, Wrote};
#[path = "guskit/easel.rs"] mod easel;
#[path = "guskit/templates.rs"] mod templates;
#[path = "guskit/sheet.rs"] mod sheet;
use sheet::{Answer, Sheet};
#[path = "guskit/maker.rs"] mod maker;
use maker::Maker;
#[path = "guskit/tub.rs"] mod tub;
use tub::Tub;
#[path = "guskit/shelf.rs"] mod shelf;
use shelf::Errand;
use canvas::shape::{regular, Style, POLYGON};
use panel::Chosen;
const NAMES: [&str; 11] = ["pencil", "brush", "line", "rectangle", "circle", "fill", "eraser", "text", "pull", "polygon", "select"];
/// How wide each tool's line is until somebody chooses another width.
const FIRST_WIDTHS: [i32; 11] = [1, layout::LINES[0], 1, 1, 1, 1, layout::LINES[0], 1, 1, 1, 1];
/// The tool that writes, by its place in `NAMES`.
const TEXT: usize = 7;
const FILL: usize = 5;
const ERASER: usize = 6;
/// The hand that pulls slime and lava, and paints nothing.
const PULL: usize = 8;
/// The arrow, which takes, moves, and resizes what is on the drawing.
const SELECT: usize = 10;
/// What the status line says while a polygon is drawn.
const CORNERS: &str = "Click the first corner or press Return to close it; Backspace takes back a corner";
const NEW: u16 = 1;
const QUIT: u16 = 2;
const UNDO: u16 = 3;
const REDO: u16 = 4;
const OPEN: u16 = 5;
const SAVE: u16 = 6;
const SAVE_AS: u16 = 7;
const HOST_SESSION: u16 = 8;
const JOIN_SESSION: u16 = 9;
const OPEN_VERSION: u16 = 10;
const FROM_TEMPLATE: u16 = 11;
const SOUNDS: u16 = 12;
const SIDEBAR: u16 = 13;
const SAVE_AS_TEMPLATE: u16 = 14;
const CLOSE: u16 = 15;
const EXPORT: u16 = 16;
const SHIRT: u16 = 17;
/// What the status line says to a save of a drawing that has nothing on it.
const NOTHING: &str = "There is nothing to save yet. Draw something first";
/// What it says of a drawing from the last run that is still being read.
const COMING: &str = "Opening this drawing";
/// The timer that shows a tooltip once the pointer has rested.
const TIP: u64 = 2;
/// The timer that a held press on the track of the sidebar's scroll bar scrolls on by.
const PEOPLE: u64 = 3;
/// `SCROLL`, for the sheet of templates.
const CARDS: u64 = 4;
/// How often the window asks whether anybody can see it, for the others to know where this user looks.
const LOOKS: Duration = Duration::from_millis(500);

/// Host Session and Join Session: the toolkit's dialog around a form, its
/// fields checked by `session_dialog`'s model.
struct SessionDialog {
    model: session_dialog::Dialog,
    dialog: Dialog,
}
impl SessionDialog {
    const CANCEL: u32 = 0;
    const START: u32 = 1;
    /// The form's rows, which the published nodes are named after too.
    const ADDRESS: &str = "session-address";
    const NAME: &str = "session-name";
    fn new(mode: session_dialog::Mode, window: Rect) -> Self {
        let join = mode == session_dialog::Mode::Join;
        let (title, message) = if join {
            ("Join a Session", "Enter the address of the computer hosting the drawing.")
        } else {
            ("Host a Session", "Others on your network can join this drawing with its address.")
        };
        let mut form = Form::new(Rect::new(0, 0, 0, 0));
        let address = join.then(|| Row::field(Self::ADDRESS, "Address", 64));
        form.set_sections(vec![Section::new("").rows(address.into_iter().chain([Row::field(Self::NAME, "Your name", 64)]))]);
        let dialog = Dialog::new(title, message).with_form(form)
            .button(Self::CANCEL, "Cancel", Kind::Cancel)
            .button(Self::START, if join { "Join" } else { "Host" }, Kind::Default)
            .open(window, Theme::active());
        Self { model: session_dialog::Dialog::new(mode), dialog }
    }
    fn text(&self, key: &str) -> &str { self.dialog.form().map_or("", |form| form.text(key)) }
    fn address(&self) -> &str { self.text(Self::ADDRESS) }
    fn name(&self) -> &str { self.text(Self::NAME) }
    /// The model's verdict on an answer, its reason shown in the dialog when it refuses one.
    fn answer(&mut self, event: DialogEvent) -> Option<session_dialog::Outcome> {
        let outcome = match event {
            DialogEvent::Chose(Self::CANCEL) => self.model.cancel(),
            DialogEvent::Chose(Self::START) => self.model.submit(&self.address().to_owned(), &self.name().to_owned()),
            _ => return None,
        };
        if outcome == session_dialog::Outcome::Invalid { self.dialog.set_error(Some(self.model.status())); }
        Some(outcome)
    }
    /// The published nodes: `session-dialog`, whose status is the reason a start was refused,
    /// and its `session-address` and `session-name` fields.
    fn nodes(&self, message: &str, window: Rect, scale: i32) -> Vec<breengel::tree::Node> {
        let status = if self.model.status().is_empty() { message } else { self.model.status() };
        node::dialog(self.dialog.tree_nodes("session-dialog", Some("root"), window), "session-dialog", &[Self::ADDRESS, Self::NAME], libjson::json!({"status": status}), scale)
    }
}
/// What the file picker keeps between uses in a run: the reader that lists and makes folders off
/// the drawing thread, the last folder shown, and what the pointer's events do not carry (the
/// modifiers last reported, whether their Shift keeps what is drawn regular, and whether the left button
/// is held), the text of a Command chord the picker took, which bwm sends again as typed text, what it
/// picks a file for, and the small pictures of the files that it shows.
#[derive(Default)]
struct Picking { files: breengel::folders::Reader, last: Option<Vec<u8>>, held: Held, regular: bool, down: bool, chord: Option<String>, picks: Picks, glimpses: glimpse::Glimpses }
/// The colours the colour popover shows: the hue, the saturation and the value chosen, the
/// chosen swatch, the recent colors, and the texture; and the letters' font and size.
type Colors = (u16, u8, u8, Option<[u8; 3]>, [[u8; 3]; 8], (canvas::textures::Paint, usize), (usize, usize));

struct App {
    layout: Layout,
    /// The window's size.
    window: (u32, u32),
    /// The part of the drawing that this user sees, what the window shows of it, and what moves the one over the other.
    view: View, screen: Screen, travel: Travel,
    /// Where the pointer is, in device pixels.
    pointed: (i32, i32),
    /// The part of the drawing from its middle on that a test suite asked to see and to have told, if one did.
    stage: Option<(i32, i32)>,
    damage: Option<Clip>,
    history: History<Drawing>, clean: [u8; 32],
    tool: usize, hue: u16, sat: u8, val: u8,
    /// How wide each tool's line is, and the style of its shapes, once somebody chose one.
    widths: [i32; NAMES.len()], styles: [Option<Style>; NAMES.len()],
    /// A number in `TEXTURES`, or that of one that somebody made, whose paint then has `key` for its color. The color chosen stays beside it.
    texture: u8, key: [u8; 3],
    /// The same two of the texture that the tools go back to from a color. It counts while `texture` is 0.
    last: (u8, [u8; 3]),
    /// The text that is being written, the fonts, and the one and the size chosen, by their places in
    /// the popover.
    text: Option<Text>, faces: Faces, font: usize, letters: usize,
    /// What sets the letters of a text on the drawing again.
    setter: text::Setter,
    /// The text that this user, a guest, placed last, until the host has it: the number of the drawing's tab, and of the
    /// last operation.
    sent: Option<(u32, u32, Text)>,
    /// The stroke between a press and its release: a path, or the two points of a line or a shape,
    /// whose second one Shift may keep away from `aim`, where the pointer is.
    stroke: Option<Vec<Point>>, aim: Point,
    /// The polygon that is being drawn, from its first corner until it is closed.
    polygon: Option<Polygon>,
    selected_color: Option<[u8; 3]>, recent: [[u8; 3]; 8], quit: bool,
    /// The templates to start from, while they are shown, and their pictures, with one's own templates.
    sheet: Option<Sheet>, pictures: sheet::Pictures,
    /// Where somebody makes a texture, while it is open, and the ones made so far.
    maker: Option<Maker>, tub: Tub,
    grains: Option<paint::Grains>,
    /// Whether another window is in front of this one, or has the keys: nothing moves by itself here then.
    behind: bool,
    /// The unsaved-changes question, while one is open.
    confirm: Option<unsaved::Question>,
    /// The palette's buttons, the colour well's popover, and the tooltip.
    panel: Panel,
    file: Option<PathBuf>,
    /// What `file` held when this window last opened or saved it: Save over that asks nothing. A
    /// session that ends leaves the drawing and its file as they are, so this stays too.
    known: Option<file_io::Known>,
    /// What the status line has to say, and what it said on the screen last.
    message: String, said: String, picker: Option<FilePicker>, picking: Picking,
    file_io: file_io::State,
    /// The question that work with a file ended in.
    asking: Option<Asking>,
    /// Whether the picker named the save under way, which it then asks about.
    picked: bool,
    /// The file the open question is about: Replace is about this one alone.
    seen: Option<(PathBuf, Seen)>,
    /// Keeps the drawings nobody saved, and knows which are open, for the next run.
    keeper: Keeper, book: Option<restore::Book>,
    /// The open drawings. What is here in the App is of the one in front.
    tabs: Tabs,
    /// Whether the window is out of sight, by when that was asked last.
    hidden: bool, looked: Option<Instant>,
    palette: Option<(u16, Surface)>,
    /// The palette's retained controls, and the choices they show.
    controls: Option<(panel::Controls, Surface)>,
    /// What moves on the screen, and the strokes and shapes that are being drawn.
    living: Living, progress: Progress,
    /// The slime and the lava that somebody pulls or that still wobbles.
    jiggle: Jiggle,
    slosh: slosh::Slosh,
    sounds: Sounds, shirt: Shirt,
    /// What the Select tool chose, and the things that this user and the others have in hand, as they are there.
    select: Select, hands: Vec<(Id, Thing)>,
    session: Option<collab::Session>,
    /// The session that is being joined, until its drawing is here and gets a tab.
    joining: Option<Joining>,
    /// Where the others in the session point.
    cursors: Cursors,
    /// The tool in this user's hand, as it shows over the drawing.
    hold: Hold,
    /// Whether anything but `cursors` changed since the window's tree was last published.
    tree_stale: bool,
    session_dialog: Option<SessionDialog>,
    /// The people who draw together, if a file names any: what they have open, and the way there.
    group: Option<Group>,
    /// The tree of what is on the drawing, and whose of it this user looks at.
    layers: Layers,
    /// Whether another Gus Kit lies where this one began, and the way to it.
    update: Update,
}
impl App {
    /// A window of that size with an empty drawing.
    fn new(layout: Layout, window: (u32, u32)) -> Self {
        let drawing = Drawing::default();
        Self {
            layout, window, view: View::new(part_of(layout.view), layout.scale), screen: Screen::default(), travel: Travel::default(), pointed: (-1, -1), stage: None, damage: None,
            clean: drawing.state(), history: History::new(drawing), tool: 0, hue: 0, sat: 0, val: 0, widths: FIRST_WIDTHS, styles: Default::default(), texture: 0, key: [0; 3], last: (canvas::textures::SLIME, [0; 3]),
            text: None, sent: None, faces: Faces::default(), font: 0, letters: 3, setter: text::Setter::default(), stroke: None, aim: (0, 0), polygon: None,
            selected_color: None, recent: [[0, 0, 0], [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255], [128, 128, 128]], quit: false,
            sheet: None, pictures: sheet::Pictures::default(), maker: None, tub: Tub::default(), grains: None, behind: false, confirm: None, panel: Panel::new(&layout), file: None, known: None,
            message: String::new(), said: String::new(), picker: None, picking: Picking::default(), file_io: file_io::State::default(), asking: None, picked: false, seen: None, keeper: Keeper::default(), book: None, tabs: Tabs::default(), hidden: false, looked: None,
            palette: None, controls: None, living: Living::default(), progress: Progress::default(), jiggle: Jiggle::default(), slosh: slosh::Slosh::default(), sounds: Sounds::default(), shirt: Shirt::default(),
            select: Select::default(), hands: Vec::new(), session: None, joining: None, cursors: Cursors::default(), hold: Hold::new(layout.scale), tree_stale: true, session_dialog: None, group: None, layers: Layers::default(), update: Update::default(),
        }
    }
    fn resize_view(&mut self, width: u32, height: u32) {
        self.window = (width, height);
        // The picker is laid out inside the client, so a resize lays it out again. The drawing stays where it is, and
        // more or less of it shows.
        self.layout = Group::layout(self.group.as_ref(), self.layers.shown, self.layout.scale as u32, width, height);
        self.view.set_window(part_of(self.layout.view));
        self.panel.lay_out(&self.layout, Theme::active());
        self.lay_out_people();
        self.lay_out_tabs();
        self.lay_out_layers();
        self.cursors.measure_again();
        let window = self.logical_window();
        if let Some(p) = &mut self.picker { p.set_window(window, Theme::active()); }
        if let Some(d) = &mut self.session_dialog { d.dialog.layout(window); }
        if let Some(q) = &mut self.confirm { q.dialog.layout(window); }
        if let Some(sheet) = &mut self.sheet { sheet.lay_out(window, &self.pictures.own, Theme::active()); }
        if let Some(maker) = &mut self.maker { maker.lay_out(window, Theme::active()); }
        if let Some((d, _)) = &mut self.pictures.own.asking { d.layout(window); }
        if let Some(asking) = &mut self.asking { asking.dialog.layout(window); }
    }
    /// What an event may have changed beside the drawing, whose own changes the screen finds: the status line, what is
    /// being drawn, and the marks round the selected thing.
    fn content_damage(&self) -> Clip {
        self.stroke_bounds().into_iter().chain(self.select.marked).chain(self.marks_bounds()).fold(part_of(self.layout.status), union)
    }
    /// The part of the window where the box round the selected thing changed since the last frame.
    fn marks_damage(&self) -> Option<Clip> {
        let now = self.marks_bounds();
        if now == self.select.marked { None } else { self.select.marked.into_iter().chain(now).reduce(union) }
    }
    /// The drawing as the window shows it, but for what is in hand: with the text that is being written.
    fn picture(&mut self) -> Drawing {
        let paint = self.paint();
        // A group that was let go waits for the host, and its user can write meanwhile.
        let mut pack = self.select.pack.take();
        let with_pack = pack.as_mut().map(|pack| pack.on(self.whole()));
        self.select.pack = pack;
        let Some(mut text) = self.text.take() else { return self.seen(with_pack.as_ref().unwrap_or(self.canvas())).into_owned() };
        // One that is there already can have been changed a moment ago, which the host has not answered yet.
        let mut drawing = with_pack.unwrap_or_else(|| if text.of.is_some() { self.whole() } else { self.canvas() }.clone());
        drawing.sign(self.me());
        let shown = text.on(&drawing, paint);
        self.text = Some(text);
        self.seen(&shown).into_owned()
    }
    /// A drawing as this user looks at it now, who can have asked for some people's work alone.
    fn seen<'a>(&self, drawing: &'a Drawing) -> std::borrow::Cow<'a, Drawing> {
        match &self.layers.veil { Some(veil) => std::borrow::Cow::Owned(drawing.veiled(Some(veil.clone()))), None => std::borrow::Cow::Borrowed(drawing) }
    }
    /// Bring the window's picture of the drawing up to date. Returns the parts of the window that changed.
    fn show(&mut self) -> Result<Vec<Clip>, String> {
        let drawing = self.picture();
        let mut parts = self.screen.follow(&drawing, self.slosh.shown(self.hands.clone()), &self.view)?;
        if !self.living.is_away() { parts.extend(self.slosh.damage(&self.view)); }
        if let Some(maker) = &mut self.maker { parts.extend(maker.show()?); }
        parts.extend(self.point_back());
        Ok(parts)
    }
    /// After a frame that the graphics card refused: what it should have drawn may be missing, so the next one makes all
    /// of it again. What moves gets less memory from now on, unless the frame was only `lost`.
    fn start_over(&mut self, lost: bool) {
        self.screen = self.screen.again();
        (self.controls, self.palette, self.grains) = Default::default();
        self.layers.drop_pictures();
        self.living.start_over(lost);
        self.slosh.drop_pictures();
        self.hold.dents.drop_pictures();
        self.hold.rack.drop_pictures();
        if let Some(maker) = &mut self.maker { maker.start_over(lost); }
        // Their memory is free when the work that is under way is done, and what comes after that waits for all of it.
        if let Ok(mut last) = Surface::new(1, 1, libgfx::surface::Format::BGRX) { last.clear(Color::rgb(0, 0, 0)); let _ = last.wait(); }
    }
    /// Take in what the drawing and the hands have come to.
    fn bring_up(&mut self) {
        // Whoever sees somebody pull at a text sets its letters, too.
        if self.cursors.held().any(|(_, change)| matches!(change, Change::Box { .. })) { self.faces.load(); }
        self.check_selection();
        self.hands = self.held();
    }
    /// The things that this user and the others have in hand, as they are there. On one that two hands have, this user
    /// sees the own hand; on the drawing the last to let go wins. A text that this user writes on shows as it is written.
    fn held(&self) -> Vec<(Id, Thing)> {
        let written = self.written_on();
        let mine = self.select.hold.as_ref().filter(|hold| Some(hold.id) != written).and_then(|hold| {
            let thing = self.whole().thing(hold.id)?;
            Some((hold.id, if hold.sent.is_some() { (**thing).clone() } else { self.setter.changed(&self.faces, hold.id, thing, &hold.change)? }))
        });
        let own = written.or(mine.as_ref().map(|(id, _)| *id));
        let others = self.cursors.held().filter(|(id, _)| Some(*id) != own).filter_map(|(id, change)| Some((*id, self.setter.changed(&self.faces, *id, self.canvas().thing(*id)?, change)?)));
        others.chain(mine).collect()
    }
    /// The text of the drawing that this user is writing on.
    fn written_on(&self) -> Option<Id> { self.text.as_ref()?.of.as_ref().map(|of| of.id) }
    /// The thing that is selected, while the Select tool is chosen.
    fn selected(&self) -> Option<Id> { self.select.id.filter(|_| self.tool == SELECT) }
    /// A thing as the window shows it.
    fn shown(&self, id: Id) -> Option<&Thing> { self.hands.iter().find(|(held, _)| *held == id).map(|(_, thing)| thing).or_else(|| self.whole().thing(id).map(|thing| &**thing)) }
    /// The font and the size of letters that the palette shows: while the Text tool is chosen, and of a text that is selected,
    /// if they can be others.
    fn letters_shown(&self) -> Option<(usize, usize)> { (self.tool == TEXT || self.selected().is_some() && self.select.sets).then_some((self.font, self.letters)) }
    /// Let go of what is not there any more, and have the palette show the color and the letters of what is selected.
    fn check_selection(&mut self) {
        if let Some(sent) = self.select.hold.as_ref().and_then(|hold| hold.sent) {
            if self.session.as_ref().is_none_or(|s| !s.core.model.is_waiting(sent)) { self.select.hold = None; }
        }
        self.select.pack.take_if(|pack| pack.sent.is_some_and(|sent| self.session.as_ref().is_none_or(|s| !s.core.model.is_waiting(sent))));
        let Some(id) = self.select.id else { return };
        // What is gone, hidden, or locked by now is not in anybody's hand.
        let thing = Some(self.seen(self.whole())).filter(|whole| whole.is_free(id)).and_then(|whole| whole.thing(id).cloned());
        let Some(thing) = thing else { return self.deselect() };
        if !matches!(self.select.changes(), Some((_, Change::Look(_)))) { self.show_paint(thing.paint()); }
        let words = thing.kept_words();
        if words.is_some() { self.faces.load(); }
        let letters = words.and_then(|words| Some((self.faces.number(&words.font)?, text::size_number(words.size.into()))));
        self.select.sets = letters.is_some();
        if let Some(letters) = letters { (self.font, self.letters) = letters; }
        self.panel.set_letters(self.letters_shown());
    }
    /// The palette shows a paint that something on the drawing has.
    fn show_paint(&mut self, paint: canvas::textures::Paint) {
        if paint == self.paint() { return; }
        if paint.is_own() { self.key = paint.color; } else { self.show_color(paint.color); }
        self.texture = paint.texture;
    }
    /// Select a thing. The palette shows its color until something else is chosen.
    fn select_thing(&mut self, id: Id) {
        self.lend_palette();
        self.select.id = Some(id);
        self.check_selection();
    }
    /// The palette is about to show the color and the letters of something on the drawing, until `deselect`.
    fn lend_palette(&mut self) {
        self.deselect();
        self.set_aside();
        self.select.own = Some((self.hue, self.sat, self.val, self.selected_color, self.texture, self.key));
        self.select.letters = Some((self.font, self.letters));
    }
    /// Let go of the selected thing. This user's own color comes back, unless another one was chosen for the thing, and so do the
    /// letters.
    fn deselect(&mut self) {
        if let Some((hue, sat, val, color, texture, key)) = self.select.own.take() { (self.hue, self.sat, self.val, self.selected_color, self.texture, self.key) = (hue, sat, val, color, texture, key); }
        if let Some(letters) = self.select.letters.take() { (self.font, self.letters) = letters; }
        (self.select.id, self.select.sets) = (None, false);
        self.select.put_back();
        self.panel.set_letters(self.letters_shown());
    }
    /// Remember the texture that the tools paint with, to go back to.
    fn set_aside(&mut self) { if self.texture != 0 { self.last = (self.texture, self.key); } }
    /// Paint with the color from now on. A shape that was filled with the texture is filled with the color.
    fn leave_texture(&mut self) {
        let chosen = self.chosen();
        if chosen.textured && chosen.has_styles() && self.selected().is_none() { self.styles[self.tool] = Some(chosen.style); }
        self.set_aside();
        self.texture = 0;
    }
    /// The hue bar and the square move to a color; a grey keeps the hue.
    fn show_color(&mut self, color: [u8; 3]) {
        let (hue, sat, val) = node::rgb_to_hsv(color);
        (self.hue, self.sat, self.val) = (hue.unwrap_or(self.hue), sat, val);
        self.selected_color = Some(color);
    }
    /// Take what the hand made of the selected thing out of it, as what does that to the drawing: nothing, if the thing
    /// is as it was on `drawing`.
    fn take_change(&mut self, drawing: &Drawing) -> Vec<DrawOp> {
        if let Some(pack) = self.select.pack.take_if(|pack| pack.sent.is_none()) { return pack.ops(); }
        let Some((id, change)) = self.select.changes().map(|(id, change)| (id, change.clone())) else { return Vec::new() };
        self.select.hold = None;
        let Some(thing) = drawing.thing(id) else { return Vec::new() };
        // Only this machine sets the letters, and the others get them as pixels.
        if let Change::Box { at, width } = change { return self.setter.flow(&self.faces, id, thing, at, width).map_or_else(Vec::new, |again| again.1.clone()); }
        if thing.changed(&change).is_none_or(|new| new.same(thing)) { return Vec::new(); }
        vec![DrawOp::Change { thing: id, change }]
    }
    /// The drawing takes what the hand made of the selected thing: one step of undo. In a session it stays in hand
    /// until the host has it, so that the thing does not jump back meanwhile.
    fn commit(&mut self) {
        let (hold, pack) = (self.select.hold.clone(), self.select.pack.clone().filter(|pack| pack.sent.is_none()));
        let ops = self.take_change(&self.whole().clone());
        if ops.is_empty() {
            if hold.as_ref().is_some_and(|hold| hold.sent.is_some()) { self.select.hold = hold; }
            return;
        }
        if !self.put(ops) { return; }
        let sent = self.last_waiting();
        if let Some(mut pack) = pack { pack.sent = sent; self.select.pack = Some(pack).filter(|_| sent.is_some()); return; }
        self.select.hold = hold.zip(sent).map(|(hold, sent)| select::Hold { sent: Some(sent), ..hold });
    }
    /// The number of what this user did last, while the host of the session has not answered it.
    fn last_waiting(&self) -> Option<u32> { self.session.as_ref().and_then(|s| s.core.model.submitted.last().copied().filter(|&n| s.core.model.is_waiting(n))) }
    /// A text that was just set again stays in hand until the host has it, as it is then, for it not to jump back.
    fn await_text(&mut self, id: Id) {
        let Some((sent, words)) = self.last_waiting().zip(self.whole().thing(id).and_then(|thing| thing.words())) else { return };
        self.select.hold = Some(select::Hold { id, change: Change::Box { at: (words.area.x, words.area.y), width: words.area.w }, sent: Some(sent) });
    }
    /// Set the letters of the selected text in the font or the size that was chosen, in its box: one step of undo.
    fn dress_letters(&mut self, id: Id, font: bool) -> bool {
        self.commit();
        let Some((thing, words)) = self.whole().thing(id).filter(|_| self.select.sets).and_then(|thing| Some((thing.clone(), thing.words()?))) else { return false };
        let name = self.faces.list().get(self.font).map_or(&*words.font, |face| face.name);
        let (name, size) = if font { (name, i32::from(words.size)) } else { (&*words.font, layout::SIZES[self.letters]) };
        if (name, size) == (&*words.font, i32::from(words.size)) { return true; }
        let again = self.setter.restyled(&self.faces, id, &thing, name, size);
        if again.is_none() { self.message = text::TOO_LARGE.into(); }
        if again.is_some_and(|again| self.put(again.1.clone())) { self.select.letters = None; self.await_text(id); }
        self.check_selection();
        true
    }
    /// Take the selected thing off the drawing.
    fn remove_selected(&mut self) {
        let Some(id) = self.select.id else { return };
        self.deselect();
        self.put(vec![DrawOp::Change { thing: id, change: Change::Remove }]);
    }
    /// The left button and the pointer over the drawing while the Select tool is chosen.
    fn select_at(&mut self, input: &InputState, x: i32, y: i32) {
        let (on, there) = (self.view.has(x, y), self.at_edge((x, y)));
        let at = self.view.place(there.0, there.1);
        let ready = self.takes_strokes();
        if input.mouse_pressed {
            if !on { return; }
            self.commit();
            // What was in hand is on the drawing now, and in a session it still shows.
            self.bring_up();
            let taken = ready.then(|| self.select.take(&self.seen(self.whole()), self.select.id.and_then(|id| self.shown(id)), &self.view, there)).flatten();
            let Some((id, grip)) = taken else { return self.deselect() };
            // A second press on a text writes on it.
            let near = |(then, (px, py), of): (u64, Point, Id)| of == id && input.time_ms.saturating_sub(then) <= text::DOUBLE_CLICK_MS && (px - there.0).abs().max((py - there.1).abs()) <= text::DRAG * self.view.scale;
            if self.select.pressed.take().is_some_and(near) && grip == select::Grip::Move && self.write_on(id, at) { return; }
            self.select.pressed = Some((input.time_ms, there, id));
            // Something in the group that is chosen in the panel is a handle for all of that.
            if let Some(rows) = self.pack_of(id) {
                self.deselect();
                self.aim = at;
                self.select.pack = Some(select::Pack::new(rows, id, at));
                return libbui::pointer::want(libbui::pointer::Shape::Hand);
            }
            if self.select.id != Some(id) { self.select_thing(id); }
            let Some(start) = self.shown(id).cloned() else { return };
            self.aim = at;
            let shows = self.seen(self.whole()).shows(at, 0);
            let least = self.setter.least(&self.faces, &start).unwrap_or(1);
            self.select.press(id, grip, at, start, shows, least);
        } else if self.select.drags() && (input.mouse_down || input.mouse_released) {
            self.aim = at;
            self.pull_on(self.picking.regular);
            if input.mouse_released {
                if self.select.has_changes() { self.select.pressed = None; }
                if let Some(over) = self.select.release() { self.select_thing(over); }
                self.commit();
            }
        }
        let over = || self.select.take(&self.seen(self.canvas()), self.select.id.and_then(|id| self.shown(id)), &self.view, there).map(|(_, grip)| grip);
        let grip = self.select.grip().or_else(|| if ready && on { over() } else { None });
        // A corner or a point takes a fine pointer.
        self.hold.fine = grip.is_some_and(|grip| grip != select::Grip::Move);
        if let Some(grip) = grip { libbui::pointer::want(grip.pointer()); }
    }
    /// The hand that has hold of something is at `aim` now.
    fn pull_on(&mut self, even: bool) {
        let start = Instant::now();
        let Self { select, setter, faces, view, aim, .. } = self;
        select.go(*aim, even, view, |id, thing, change| setter.changed(faces, id, thing, change));
        self.screen.spent += start.elapsed();
    }
    /// A key for the selected thing; returns whether it took it.
    fn select_key(&mut self, input: &libbui::KeyInput<'_>) -> bool {
        use libbui::Key;
        if input.key == Key::Escape && self.select.pack.is_some() && self.select.put_back() { return true; }
        if self.selected().is_none() || input.primary() { return false; }
        let by = match input.key {
            // What the hand did goes back first, and then the thing is let go.
            Key::Escape => { if !self.select.put_back() { self.deselect(); } return true; }
            Key::Backspace | Key::Delete => { if self.takes_strokes() { self.remove_selected(); } return true; }
            Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), Key::Down => (0, 1),
            _ => return false,
        };
        if !self.takes_strokes() || self.select.drags() { return true; }
        // From far off a step is as large as it can be seen.
        let far = self.view.units(1).max(1) * if self.picking.held.shift { 10 } else { 1 };
        if let Some(thing) = self.selected().and_then(|id| self.shown(id)).cloned() { self.select.nudge(&thing, (by.0 * far, by.1 * far)); }
        true
    }
    /// A choice in the palette while a thing is selected changes that thing. Returns whether it was one for it.
    fn dress(&mut self, choice: Choice) -> bool {
        let Some(id) = self.selected().filter(|_| self.takes_strokes()) else { return false };
        if matches!(choice, Choice::Font(_) | Choice::Letters(_)) { return self.dress_letters(id, matches!(choice, Choice::Font(_))); }
        // Each is reckoned from how the thing is on the drawing, also while the hand goes on along the slider.
        let paint = self.paint();
        let Some(thing) = self.whole().thing(id).cloned() else { return false };
        let mut look = match choice {
            Choice::Size(i) => select::widened(&thing, layout::LINES[i]),
            Choice::Width(width) => select::widened(&thing, width),
            Choice::Style(style) => select::styled(&thing, style),
            Choice::Hue(_) | Choice::Shade(..) | Choice::Swatch(_) | Choice::Textured(_) | Choice::Texture(_) | Choice::Own(_) => {
                self.select.own = None;
                select::painted(&thing, paint)
            }
            _ => return false,
        };
        // A texture shows on a line of some width alone.
        if look.line.is_some_and(|line| line.texture != 0) { look.width = look.width.max(layout::LINES[0] as u8); }
        self.select.dress(look);
        // One that no drag goes on with is done.
        if !self.panel.down { self.commit(); }
        true
    }
    fn canvas(&self) -> &Drawing { self.session.as_ref().map_or_else(|| self.history.canvas(), |s| &s.core.model.canvas) }
    fn undo_depth(&self) -> usize { self.session.as_ref().map_or_else(||self.history.undo_depth(),|s|s.core.model.undo_depth()) }
    /// Undo takes back a polygon's corner before anything on the drawing.
    fn can_undo(&self) -> bool { self.select.has_changes() || self.live().is_some() || self.polygon.is_some() || self.undo_depth() > 0 }
    fn redo_depth(&self) -> usize { if self.session.is_some() {0} else {self.history.redo_depth()} }
    fn status(&self) -> &str {
        let holds = match self.message.as_str() { "" => false, saved if asking::is_saved(saved) => !self.dirty(), shelf::SAVED => self.whole().state() == self.pictures.own.saved, _ => true };
        if holds { return &self.message; }
        if self.is_loading() { return COMING; }
        if let Some(news) = self.news() { return news; }
        if let Some(joining) = &self.joining { return &joining.status; }
        self.session.as_ref().map_or("", |s| s.core.model.status.as_str())
    }
    /// What the status line's text is. A session's own news and work under way are notes; what is
    /// left is the reason something the user asked for did not happen.
    fn status_kind(&self) -> StatusKind {
        match self.status() {
            shelf::SAVED => StatusKind::Success,
            text if asking::is_saved(text) || asking::is_exported(text) => StatusKind::Success,
            NOTHING | CORNERS => StatusKind::Note,
            text if text.ends_with(tabs::YOURS) || self.file_busy() || text != self.message => StatusKind::Note,
            _ => StatusKind::Error,
        }
    }
    /// The session, unless it has ended.
    fn live(&self) -> Option<&collab::Session> { self.session.as_ref().filter(|s| s.core.model.state != "disconnected") }
    /// The session that is being joined, else the present or the last one: what the window's tree tells of.
    fn told_session(&self) -> Option<&collab::Session> { self.joining.as_ref().map(|j| &j.session).or(self.session.as_ref()) }
    /// Whether something new can be begun on the drawing: not before it is here. One whose session has ended is this user's
    /// own from the first thing on that is done to it.
    fn takes_strokes(&self) -> bool { self.page().load == Load::Done && self.session.as_ref().is_none_or(|s| s.core.model.complete) }
    /// The drawing with what this user did that a session's host has not answered yet: what there is to
    /// save, and to lose.
    fn whole(&self) -> &Drawing { self.session.as_ref().map_or_else(|| self.history.canvas(), |s| s.core.model.whole()) }
    /// Whether there is work to lose. A drawing without a name that has nothing on it is none, and another's is not this
    /// user's to lose.
    fn dirty(&self) -> bool { self.unsaved_at(self.tabs.front) }
    /// Whether a picker or a dialog lies over the drawing.
    fn covered(&self) -> bool { self.picker.is_some() || self.session_dialog.is_some() || self.sheet.is_some() || self.maker.is_some() || self.confirm.is_some() || self.asking.is_some() || self.pictures.own.asking.is_some() || self.shirt.is_open() }
    /// Keep a drawing's unsaved state, if it has one: before another comes to the front, and while
    /// it is drawn on once a minute.
    fn keep_at(&mut self, i: usize) { if self.unsaved_at(i) { self.copy_at(i); } }
    fn copy_at(&mut self, i: usize) {
        // Cloning a drawing shares all that is on it.
        let (id, image, look, file) = (self.tabs.pages[i].id, self.whole_at(i).clone(), self.look_kept_at(i), self.file_at(i).map(Path::to_path_buf));
        self.keeper.keep(id, &image, look, file.as_deref(), Instant::now());
    }
    fn keep(&mut self) { self.keep_at(self.tabs.front); }
    /// Where the user looks, as a file has it.
    fn look_kept(&self) -> file_io::Look { self.look_kept_at(self.tabs.front) }
    /// How far a polygon's clicks reach at this zoom.
    fn polygon_reach(&self) -> Reach { Reach::new(|units| self.view.units(units)) }
    /// The minute's copy, and what the last one brought; whether the status line changed.
    fn keep_up(&mut self) -> bool {
        let now = Instant::now();
        self.keeper.look(now);
        for i in 0..self.tabs.pages.len() { if self.keeper.due(self.tabs.pages[i].id, now) { self.keep_at(i); } }
        match self.keeper.poll(now) {
            Some(keeper::News::Fails(why)) => self.message = why,
            Some(keeper::News::Works(said)) => self.end_message(&said),
            None => return false,
        }
        true
    }
    fn keep_all(&mut self) -> Result<(), keeper::Lost> {
        for i in 0..self.tabs.pages.len() { if self.unanswered_at(i) { self.copy_at(i); } else { self.keep_at(i); } }
        self.keeper.finish()
    }
    /// Whether every drawing's last state is written, which the end of the program waits for: this user's own, and what the
    /// owner of another's has not answered, all of which its page gets once it closes (`leave_page`). While one cannot be
    /// written, the window stays and says so, for that state is nowhere else. It ends without it only if that was on the screen,
    /// and nothing was drawn since.
    pub(crate) fn all_kept(&mut self) -> bool {
        let Err(keeper::Lost { why, known }) = self.keep_all() else { return true };
        let text = format!("Not everything here could be kept, so Gus Kit is still open. Quit again to lose it: {why}");
        let told = known && self.message == text && self.said == text;
        self.message = text;
        if !told { self.said.clear(); }
        told
    }
    fn request_quit(&mut self) {
        if self.place_all() { self.ask(unsaved::Pending::Quit); }
    }
    /// The window in logical units, which a dialog centres itself over.
    fn logical_window(&self) -> Rect {
        let units = |device| libbui::layout::logical(device as usize, self.layout.scale as u32);
        Rect::new(0, 0, units(self.window.0), units(self.window.1))
    }
    /// A point outside the window, in device pixels.
    fn outside(&self) -> (i32, i32) { (-self.layout.scale, -self.layout.scale) }
    /// Do `pending` now, or first ask about the unsaved work and the visitors that it would lose.
    fn ask(&mut self, pending: unsaved::Pending) {
        // One question at a time: a close while one is open, or while the picker it opened
        // names the drawing, is already being answered.
        if self.confirm.is_some() || self.asking.is_some() { return; }
        let goes: Vec<usize> = if pending == unsaved::Pending::Close { vec![self.tabs.front] } else { (0..self.tabs.pages.len()).collect() };
        let unsaved: Vec<usize> = goes.iter().copied().filter(|&i| self.unsaved_at(i)).collect();
        let guests = self.guests_of(&goes);
        if unsaved.is_empty() && guests.is_none() { return self.perform(pending); }
        // The question about one drawing is about the one that is seen.
        if let [i] = unsaved[..] { self.turn_to(i); }
        // The question takes the session form's place, so the dialog shown is the one that
        // takes the keyboard and the pointer.
        self.close_maker();
        (self.session_dialog, self.sheet, self.picker) = (None, None, None);
        let file = |i: usize| self.file_at(i).and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        self.confirm = Some(unsaved::Question::ask(unsaved::About {
            pending, unsaved: unsaved.iter().map(|&i| (self.tabs.pages[i].id, file(i))).collect(), untitled: unsaved.iter().map(|&i| self.name_at(i)).collect(),
            guests, returns: self.book.is_some(), window: self.logical_window(), theme: Theme::active(),
        }));
    }
    /// Who else has some of these drawings open, for the question before they close.
    fn guests_of(&self, pages: &[usize]) -> Option<String> {
        let open: Vec<usize> = pages.iter().copied().filter(|&i| !self.guests_at(i).is_empty()).collect();
        let mut names: Vec<String> = Vec::new();
        for name in open.iter().flat_map(|&i| self.guests_at(i)) { if !names.contains(&name) { names.push(name); } }
        let has = if names.len() == 1 { "has" } else { "have" };
        let last = names.pop()?;
        let who = match &names[..] { [] => last, [one] => format!("{one} and {last}"), more => format!("{}, and {last}", more.join(", ")) };
        let what = match open[..] { [i] => format!("\u{201c}{}\u{201d}", self.name_at(i)), _ => format!("{} of your drawings", open.len()) };
        let copies = if open.len() == 1 && has == "has" { "keeps a copy" } else if open.len() == 1 { "keep a copy each" } else if has == "has" { "keeps copies" } else { "keep copies" };
        Some(format!("{who} {has} {what} open, and {copies}."))
    }
    fn perform(&mut self, pending: unsaved::Pending) {
        self.keeper.check();
        match pending {
            unsaved::Pending::Quit => {
                // The others hear of it first, for a copy can take a while.
                self.hear_out(0..self.tabs.pages.len());
                self.quit = self.all_kept();
            }
            unsaved::Pending::Reopen => self.start_new(Instant::now()),
            unsaved::Pending::Close => { self.keep(); self.close_page(self.tabs.front); }
        }
    }
    /// The part of a new drawing that the window shows.
    fn first_view(&self) -> Area {
        let mut view = self.view;
        if self.stage.is_some() { view.start_at((0, 0)); } else { view.home(); }
        let (w, h) = self.stage.unwrap_or((view.window.w / view.scale, view.window.h / view.scale));
        let (x, y) = view.place(view.window.x, view.window.y);
        Area::new(x, y, w.max(1), h.max(1))
    }
    /// A new drawing in a tab: bare paper, and what `ops` draw on it.
    fn begin(&mut self, ops: &[DrawOp]) {
        // Who begins with a template made what is on it, as with a paste: in a drawing of one's own, under the name for these,
        // whatever this user is called in a session that is in front now.
        let mut drawing = Drawing::default();
        drawing.sign(self.layers.own.clone().map(|name| scene::tree::Who { name, time: collab::seconds() }));
        for op in ops { drawing.act_alone(op); }
        self.begin_with(drawing);
    }
    /// A new drawing starts from a template of one's own, in its own size, and all of it shows.
    fn begin_own(&mut self, image: Drawing) {
        let used = image.used();
        if !self.begin_with(image) { return; }
        if let Some(used) = used.filter(|_| self.stage.is_none()) { self.view.go_to(used, true); }
    }
    fn begin_with(&mut self, drawing: Drawing) -> bool {
        if !self.new_page(true) { return false; }
        // Nobody has drawn on it yet, so there is no work to lose.
        self.clean = drawing.state();
        self.history = History::new(drawing);
        true
    }
    /// What a key or the pointer did in the sheet of templates.
    fn sheet_answer(&mut self, answer: Answer) {
        let (window, theme, own) = (self.logical_window(), Theme::active(), &mut self.pictures.own);
        match answer {
            Answer::Stay => {}
            Answer::Close => self.sheet = None,
            Answer::Open(i) => { self.sheet = None; self.faces.load(); let ops = templates::TEMPLATES[i].ops(self.first_view(), &self.faces); self.begin(&ops); }
            Answer::Own(i) => if let Some(path) = own.opens(i) {
                self.sheet = None;
                if self.request_file(file_io::Request::Open(path)) { self.pictures.own.errand = Some(Errand::Open); }
            },
            Answer::Rename(i) => own.ask_rename(i, window, theme),
            Answer::Delete(i) => own.ask_delete(i, window, theme),
        }
    }
    /// Lay the sheet out for the templates that there are now.
    fn lay_out_sheet(&mut self) {
        let window = self.logical_window();
        if let Some(sheet) = &mut self.sheet { sheet.lay_out(window, &self.pictures.own, Theme::active()); }
    }
    fn sheet_nodes(&self) -> Vec<breengel::tree::Node> { self.sheet.as_ref().map_or_else(Vec::new, |sheet| sheet.nodes(&self.pictures, Theme::active(), self.layout.scale)) }
    /// Take in what is known by now about one's own templates; returns whether the sheet changed.
    fn take_templates(&mut self) -> bool {
        let size = self.sheet.as_ref().map(|sheet| sheet.picture_size(self.layout.scale));
        let changed = self.pictures.own.fill(size) && self.sheet.is_some();
        if changed { self.lay_out_sheet(); }
        changed
    }
    /// The same, and draw the next picture for the sheet, while it is open and has not all of them.
    fn fill_sheet(&mut self) -> bool {
        let changed = self.take_templates() | self.pictures.own.take_made();
        let Some(size) = self.sheet.as_ref().map(|sheet| sheet.picture_size(self.layout.scale)).filter(|size| !self.pictures.ready(*size)) else { return changed };
        if let Err(why) = self.pictures.draw_one(size, &self.faces) { (self.sheet, self.message) = (None, why); }
        true
    }
    /// Act on the unsaved-changes question's next step.
    fn step(&mut self, step: unsaved::Step) {
        match step {
            unsaved::Step::Wait => {}
            unsaved::Step::Dismiss => self.confirm = None,
            unsaved::Step::Proceed(pending) => { self.confirm = None; self.perform(pending); }
            unsaved::Step::Save => self.save(),
            unsaved::Step::Next(id) => {
                let there = self.tabs.at(id).is_some_and(|i| self.turn_to(i));
                let named = self.file.is_some();
                let step = self.confirm.as_mut().map_or(unsaved::Step::Wait, |q| if there { q.save(named) } else { unsaved::Step::Again });
                self.step(step);
            }
            unsaved::Step::Again => if let Some(q) = self.confirm.take() {
                self.ask(q.pending);
                if let Some(now) = &mut self.confirm { now.dialog.set_error(q.dialog.error()); }
            },
            unsaved::Step::Name => {
                self.open_picker(Picks::Save);
                if self.picker.is_none() {
                    let step = self.confirm.as_mut().map_or(unsaved::Step::Wait, |q| q.naming_cancelled());
                    self.step(step);
                }
            }
        }
    }
    /// Once a save the question started has finished, do what was asked, or ask again with the
    /// reason it failed. A finished save leaves the drawing clean; a failed one leaves it
    /// dirty with the reason in the status line. Returns whether the question changed.
    fn settle_question(&mut self) -> bool {
        let saving = self.confirm.as_ref().is_some_and(|q| q.phase == unsaved::Phase::Saving);
        if !saving || self.file_busy() || self.asking.is_some() { return false; }
        let failed = self.dirty().then(|| if asking::is_saved(&self.message) { "Somebody drew on it while it was saved".into() } else { self.message.clone() });
        let mut step = self.confirm.as_mut().map_or(unsaved::Step::Wait, |q| q.saved(failed.as_deref().map_or(Ok(()), Err)));
        // Somebody can have drawn on one that was saved before the last one was.
        if matches!(step, unsaved::Step::Proceed(unsaved::Pending::Quit | unsaved::Pending::Reopen)) && (0..self.tabs.pages.len()).any(|i| self.unsaved_at(i)) { step = unsaved::Step::Again; }
        self.step(step);
        true
    }
    /// Take in what the file worker, the picker, and a finished save brought since the last frame.
    /// Returns whether the window changed.
    fn settle(&mut self) -> bool {
        let (read, picked) = (self.poll_file_io(), self.poll_picker());
        let asked = self.settle_question() | self.keep_up();
        let book = self.keep_book(Instant::now());
        read || picked || asked || book
    }
    fn title(&self) -> String { tabs::title(self).unwrap_or_else(|| window_title(self.live().map(|s| s.core.model.name.as_str()), self.file.as_deref())) }
    /// An answer from the topmost dialog: the question about a file there, the unsaved-changes
    /// question, the session form, then one about a template.
    fn answer(&mut self, event: DialogEvent) {
        if self.asking.is_some() {
            let DialogEvent::Chose(choice) = event else { return };
            if let Some(Asking { about, .. }) = self.asking.take() { self.answer_about(about, choice); }
            return;
        }
        if self.confirm.as_ref().is_some_and(|q| q.shown()) {
            let named = self.file.is_some();
            let step = self.confirm.as_mut().map_or(unsaved::Step::Wait, |q| q.answer(event, named));
            return self.step(step);
        }
        if let Some(dialog) = &mut self.session_dialog {
            let result = dialog.answer(event);
            return self.dialog_result(result);
        }
        if let DialogEvent::Chose(choice) = event {
            if let Some((path, drawing, over)) = self.pictures.own.answer(choice) { self.save_template(path, drawing, over); }
            self.lay_out_sheet();
        }
    }
    /// Keep a drawing as a template, or the one that is open. That one, its name, and whether it counts as saved stay as they are.
    fn save_template(&mut self, path: PathBuf, drawing: Option<Drawing>, over: Over) {
        let image = drawing.unwrap_or_else(|| self.whole().clone());
        if let Some(Err(why)) = path.parent().map(std::fs::create_dir_all) { self.message = format!("{}: {why}", shelf::FOLDER); return; }
        if self.request_file(file_io::Request::Save { path: Some(path), image: image.clone(), look: self.look_kept(), over, known: None }) { self.pictures.own.errand = Some(Errand::Save(image)); }
    }
    /// The topmost dialog, which alone takes the keyboard and the pointer: the question about a
    /// file there, the unsaved-changes question while it asks (while its save runs, no dialog
    /// takes input), the session form, then one about a template. The picker's own questions are the picker's.
    fn dialog_mut(&mut self) -> Option<&mut Dialog> {
        if let Some(asking) = &mut self.asking { return Some(&mut asking.dialog); }
        if let Some(q) = self.confirm.as_mut().filter(|q| q.shown()) {
            return (q.phase == unsaved::Phase::Asking).then_some(&mut q.dialog);
        }
        self.session_dialog.as_mut().map(|d| &mut d.dialog).or(self.pictures.own.asking.as_mut().map(|(dialog, _)| dialog))
    }
    /// Draw the open dialogs over the window, which they dim, the topmost last.
    fn draw_modal(&self, fb: &mut Surface, theme: &Theme) {
        self.draw_shirts(fb, theme);
        if let Some(sheet) = &self.sheet { sheet.draw(fb, &self.pictures, theme); }
        if let Some((d, _)) = &self.pictures.own.asking { d.draw(fb, theme); }
        if let Some(d) = &self.session_dialog { d.dialog.draw(fb, theme); }
        if let Some(q) = self.confirm.as_ref().filter(|q| q.shown()) { q.dialog.draw(fb, theme); }
        if let Some(asking) = &self.asking { asking.dialog.draw(fb, theme); }
    }
    /// Say what last happened, up to the zoom's control.
    fn draw_status(&self, fb: &mut Surface, theme: &Theme) {
        let offer = self.offer();
        let mut line = StatusLine::new(offer.as_ref().map_or_else(|| self.layout.logical(self.layout.status), |offer| offer.beside));
        if !self.status().is_empty() { line.show(self.status_kind(), self.status(), 0); }
        line.draw(fb, theme);
        if let Some(offer) = offer { self.update.draw(&offer, fb, theme); }
    }
    /// Draw the buttons and the slider on the palette's retained surface.
    fn draw_controls(&self, fb: &mut Surface, theme: &Theme) {
        let c = self.layout.logical(self.layout.controls());
        self.panel.draw_controls(fb, (c.x, c.y), self.chosen(), theme);
    }
    fn draw_popover(&self, fb: &mut Surface, theme: &Theme) { self.panel.draw_popover(fb, theme); }
    fn draw_tooltip(&self, fb: &mut Surface, theme: &Theme) { self.panel.tooltip.draw(fb, theme); self.layers.tooltip.draw(fb, theme); }
    /// What a choice in the palette, or the pointer over it, changes on the screen.
    fn look(&self) -> panel::Look<Colors> {
        let colors = (self.hue, self.sat, self.val, self.selected_color, self.recent, (self.paint(), self.panel.page()), (self.font, self.letters));
        self.panel.look(self.panel.controls(self.chosen(), self.paint(), self.texture()), colors, self.layout.size_card, Theme::active())
    }
    fn action(&mut self, action: u16) {
        // Undo takes back a corner while a polygon is drawn, and what the hand does while it does it.
        if action == UNDO && self.polygon.is_some() { return self.take_back(); }
        if action == UNDO && self.select.put_back() { return; }
        // What a menu does is done to the drawing with what is in hand on it, and Undo takes that back.
        if !self.place_all() { return; }
        if matches!(action, SAVE | SAVE_AS | SAVE_AS_TEMPLATE | EXPORT) && !self.can_save() { return; }
        match action {
            HOST_SESSION if self.can_host() => self.session_dialog = Some(SessionDialog::new(session_dialog::Mode::Host, self.logical_window())),
            JOIN_SESSION if self.can_join() => self.session_dialog = Some(SessionDialog::new(session_dialog::Mode::Join, self.logical_window())),
            OPEN => self.open_picker(Picks::Open),
            OPEN_VERSION => {
                let Some(folder) = self.keeper.folder().map(Path::to_path_buf) else { return };
                // Before the first copy there is no folder yet; the picker shows it empty.
                match std::fs::create_dir_all(&folder) {
                    Ok(()) => self.open_picker_in(Picks::Open, folder.into_os_string().into_vec()),
                    Err(e) => self.message = format!("{}: {e}", versions::FOLDER),
                }
            }
            SAVE_AS => self.open_picker(Picks::Save),
            EXPORT => self.open_picker(Picks::Export),
            SAVE => self.save(),
            NEW => { self.new_page(false); }
            CLOSE => self.request_close(self.tabs.front),
            FROM_TEMPLATE => {
                self.faces.load();
                self.pictures.own.refresh();
                self.sheet = Some(Sheet::new(self.logical_window(), &self.pictures.own, Theme::active()));
            }
            SAVE_AS_TEMPLATE => { let window = self.logical_window(); self.pictures.own.ask_name(self.file.as_deref(), window, Theme::active()); }
            QUIT => self.request_quit(),
            UNDO => { if let Some(session)=&mut self.session { session.core.submit(DrawOp::Undo); } else { self.history.undo(); } },
            REDO => { if self.session.is_none() { self.history.redo(); } },
            _ => {}
        }
    }
    fn dialog_result(&mut self, result: Option<session_dialog::Outcome>) {
        match result {
            Some(session_dialog::Outcome::Cancelled) => self.session_dialog = None,
            Some(session_dialog::Outcome::Start(host, address, port, name)) => {
                match self.start_session((host, address, port, name)) {
                    Ok(()) => { self.session_dialog = None; self.message.clear(); }
                    Err(e) => {
                        self.message = session_trouble(port, e);
                        if let Some(d) = &mut self.session_dialog { d.dialog.set_error(Some(&self.message)); }
                    }
                }
            }
            _ => {}
        }
    }
    /// The drawing in front has a session from now on, in which its things have other numbers. What is selected and what is
    /// chosen in the panel stay so.
    fn begin_session(&mut self, session: collab::Session) {
        let selected = self.select.id.and_then(|id| self.canvas().number(id));
        let before = self.canvas().clone();
        // Somebody can be writing on a text that is there. The palette goes on showing that one's paint.
        let writes = self.text.as_mut().is_some_and(|text| text.renumber(|id| before.number(id)));
        if !writes { self.deselect(); }
        self.session = Some(session);
        self.update.look_soon();
        self.cursors = self.fresh_cursors();
        if let Some(local) = selected { self.select_thing(Id { peer: BEFORE, local }); }
        self.layers.renumber(|id| before.number(id));
    }
    /// Host the drawing, or begin to join somebody else's.
    fn start_session(&mut self, (host, address, port, name): (bool, [u8; 4], u16, String)) -> Result<(), libbreenix::error::Error> {
        if host {
            // Among the members the port is open already: from now on to everybody.
            if let Some(group) = &mut self.group {
                group.door.listen(Instant::now());
                if group.door.listens() && group.door.port() == port {
                    group.door.open = true;
                    self.tabs.hosted = Some(self.page().id);
                    self.share(Some(&name));
                    return Ok(());
                }
            }
            // One that the members have open has a session, which they leave with a copy each. One whose session has ended
            // is this user's own.
            self.leave_page(self.tabs.front);
            let session = collab::Session::host(address, port, &name, self.canvas().clone())?;
            self.begin_session(session);
            self.tabs.hosted = Some(self.page().id);
        } else {
            self.joining = Some(Joining::new(collab::Session::join(address, port, &name)?, Instant::now()));
        }
        Ok(())
    }
    /// Take the join on: the host's drawing gets a tab once all of it is here, and a join that
    /// fails leaves the window as it was and says why. Returns whether the window changed.
    fn join_on(&mut self, now: Instant) -> bool {
        // A question, a picker, or a save is about the drawing that is in front.
        let taken = self.covered() || self.file_busy();
        let Some(joining) = &mut self.joining else { return false };
        match joining.step(now) {
            joining::Step::Joined if !taken => {
                // A text that a session does not take stays in hand, and the other drawing waits.
                if !self.place_all() { return false; }
                let Some(joining) = self.joining.take() else { return false };
                self.new_page(true);
                self.show_joined(joining);
            }
            joining::Step::Failed(why) => { self.leave_join(); self.joining = None; self.message = self.update.explain(why, now); }
            _ => return false,
        }
        true
    }
    /// The host's drawing is here, for the new tab in front.
    fn show_joined(&mut self, Joining { session, visit, .. }: Joining) {
        let model = &session.core.model;
        if visit.is_none() {
            let host = model.peers.get(&0).map_or("Somebody", |name| name.as_str());
            self.page_mut().name = group::plain(&format!("{host}\u{2019}s drawing"));
        }
        // On an empty drawing nobody has any work to lose.
        if model.canvas.is_empty() { self.clean = model.canvas.state(); }
        // The view begins where the host looks.
        if self.stage.is_some() { self.look_home(); } else { self.look_from(model.sight); }
        self.page_mut().visit = visit;
        self.session = Some(session); self.cursors = self.fresh_cursors(); self.session_dialog = None; self.message.clear();
    }
    fn file_busy(&self) -> bool { self.file_io.busy() }
    /// Give the file worker something to do, for the drawing that is open unless an `Errand` says so. Returns whether it takes it.
    fn request_file(&mut self, request: file_io::Request) -> bool {
        let queued = self.file_io.queue(request);
        let taken = queued.is_ok();
        self.message = queued.map_or_else(|e| e, Into::into);
        taken
    }
    /// Open a file in a tab, or go to the one that has it.
    fn open_file(&mut self, path: PathBuf) { if !self.show_file(&path) { self.request_file(file_io::Request::Open(path)); } }
    /// Save the drawing to a file of its own: one that was opened from a picture, beside that.
    fn save_to(&mut self, path: Option<PathBuf>, over: Over) {
        let path = path.map(file_io::drawing_beside);
        let known = self.known.filter(|_| path == self.file);
        self.tabs.saves = self.page().id;
        self.request_file(file_io::Request::Save { path, image: self.whole().clone(), look: self.look_kept(), over, known });
    }
    /// Whether there is anything to save; the status line says so if not.
    fn can_save(&mut self) -> bool {
        let any = !self.whole().is_bare();
        if !any { self.message = NOTHING.into(); }
        any
    }
    fn save(&mut self) {
        self.picked = false;
        self.save_to(self.file.clone(), Over::Ask);
    }
    /// Save to the name the picker or a question's answer gave, for the unsaved-changes question
    /// when that asked.
    fn save_named(&mut self, path: PathBuf, over: Over) {
        if let Some(q) = &mut self.confirm { q.named(); }
        self.save_to(Some(path), over);
    }
    /// Do with the name that the picker gave what it was opened for.
    fn write_named(&mut self, path: PathBuf, over: Over) {
        if self.picking.picks == Picks::Export { self.export(path, over, Picture::Whole) } else { self.save_named(path, over) }
    }
    /// The user agreed to replace the file at `path`: the one the save found there, or else the one
    /// the picker's listing showed.
    fn replace(&mut self, path: PathBuf, listed: Option<Seen>) {
        let found = self.seen.take().filter(|(at, _)| *at == path).map(|(_, seen)| seen);
        let over = found.or(listed).map_or(Over::Ask, Over::Replace);
        if self.picked { self.write_named(path, over) } else { self.save_named(path, over) }
    }
    /// The unsaved-changes question comes back if the save it asked for got no name.
    fn unnamed(&mut self) {
        let step = self.confirm.as_mut().map_or(unsaved::Step::Wait, |q| q.naming_cancelled());
        self.step(step);
    }
    /// A save found another file at `path`: ask about it, in the picker when that gave the name.
    fn ask_replace(&mut self, path: PathBuf, seen: Seen) {
        if let Some(q) = &mut self.confirm { q.renaming(); }
        self.message.clear();
        self.seen = Some((path.clone(), seen));
        if self.picked {
            self.open_picker(self.picking.picks);
            if let Some(picker) = &mut self.picker { picker.ask_replace(path.as_os_str().as_bytes()); }
        } else { self.asking = Some(Asking::exists(path, self.logical_window())); }
    }
    fn start_file_io(&mut self) -> bool {
        if let Err(e) = self.file_io.start() { self.pictures.own.errand = None; self.message = e; true } else { false }
    }
    fn apply_file_result(&mut self, result: Result<file_io::Completion, String>) {
        match (self.pictures.own.errand.take(), result) {
            (Some(Errand::Save(image)), Ok(file_io::Completion::Exists { path, seen })) => {
                self.message.clear();
                let window = self.logical_window();
                return self.pictures.own.ask_replace(path, seen, image, window, Theme::active());
            }
            (Some(Errand::Save(image)), Ok(file_io::Completion::Saved { .. })) => { self.pictures.own.refresh(); self.pictures.own.saved = image.state(); self.message = shelf::SAVED.into(); }
            (Some(Errand::Open), Ok(file_io::Completion::Opened { image, .. })) => { self.message.clear(); self.begin_own(image); }
            (_, result) => self.apply_drawing_result(result),
        }
    }
    fn apply_drawing_result(&mut self, result: Result<file_io::Completion, String>) {
        match result {
            Ok(file_io::Completion::Saved { path, clean, known }) => {
                let Some(i) = self.tabs.at(self.tabs.saves) else { return };
                let message = asking::saved(self.file_at(i), &path);
                self.has_saved(i, path, clean, known);
                self.set_message(i, message);
                // It can have gone over the copy of another drawing.
                self.keeper.check();
            }
            Ok(file_io::Completion::Opened { path, image, look, known }) => {
                if !self.new_page(true) { return; }
                let used = image.used();
                self.clean = image.state(); self.history = History::new(image);
                self.file = Some(path); self.known = Some(known); self.message.clear();
                // A drawing opens as its user looked at it, and a picture from elsewhere with its middle in the view.
                match (look, used) {
                    _ if self.stage.is_some() => self.look_home(),
                    (Some(look), _) => self.look_from(Sight { at: look.at, zoom: look.zoom }),
                    (None, Some(used)) => self.view.go_to(used, true),
                    (None, None) => self.look_home(),
                }
            }
            Ok(file_io::Completion::Exported { path, still }) => self.message = asking::exported(&path, still),
            Ok(file_io::Completion::TooLarge { path, over, size }) => {
                self.message.clear();
                self.asking = Some(Asking::too_large(path, over, size, self.logical_window()));
            }
            Ok(file_io::Completion::Damaged { path, image, look }) => {
                self.message.clear();
                self.asking = Some(Asking::damaged(path, image, look, self.logical_window()));
            }
            Ok(file_io::Completion::Exists { path, seen }) => self.ask_replace(path, seen),
            Err(e) => self.message = e,
        }
    }
    fn poll_file_io(&mut self) -> bool {
        let said = self.file_io.status();
        let Some(result) = self.file_io.poll() else { return false };
        // An opened drawing comes in another tab than the one that said "Loading".
        if let Some(said) = said { for text in [said.to_owned(), under_way(said)] { self.end_message(&text); } }
        self.apply_file_result(result);
        true
    }
    /// An open drawing's own folder, else the home folder, which outlives a restart and an upgrade.
    /// A version's folder is for versions: the one it stands in is offered instead.
    fn start_directory(file: Option<&Path>, home: Option<std::ffi::OsString>) -> PathBuf {
        file.and_then(Path::parent).and_then(|p| if versions::is_folder(p) { p.parent() } else { Some(p) }).filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
            .or_else(|| home.filter(|h| !h.is_empty()).map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."))
    }
    /// Open the picker in the last folder used this run, else the open drawing's folder, else
    /// home. An export starts in the drawing's own folder, if it has one.
    fn open_picker(&mut self, picks: Picks) {
        let home = breengel::folders::home();
        let start = self.picking.last.clone().filter(|_| picks != Picks::Export || self.file.is_none()).unwrap_or_else(|| {
            let home = Some(std::ffi::OsString::from_vec(home.clone()));
            let dir = Self::start_directory(self.file.as_deref(), home);
            std::path::absolute(&dir).unwrap_or(dir).into_os_string().into_vec()
        });
        self.open_picker_in(picks, start);
    }
    fn open_picker_in(&mut self, picks: Picks, start: Vec<u8>) {
        let home = breengel::folders::home();
        let places = breengel::folders::places(&home);
        let (window, theme) = (self.logical_window(), Theme::active());
        let name = picks.name(self.file.as_deref(), &self.name_at(self.tabs.front));
        let save = |title| FilePicker::save(window, title, places.clone(), &home, &start, picks.kinds(), name.as_os_str().as_bytes(), theme);
        self.picker = Some(match picks {
            Picks::Open => FilePicker::open(window, places, &home, &start, picks.kinds(), theme),
            Picks::Save => save("Save As"),
            Picks::Export => save("Export as PNG").with_button("Export"),
        }.with_pictures());
        (self.picking.picks, self.picking.glimpses) = (picks, glimpse::Glimpses::default());
        self.poll_picker();
    }
    /// Hand the picker's reads and new folders to the reader and act on what came back; whether
    /// the picker changed.
    fn poll_picker(&mut self) -> bool {
        let Some(picker) = &mut self.picker else { return false };
        let event = picker.exchange(&mut self.picking.files);
        self.picking.glimpses.fill(picker, self.layout.scale);
        let changed = picker.take_redraw() || event != PickerEvent::None;
        self.picker_event(event);
        changed
    }
    fn picker_event(&mut self, event: PickerEvent) {
        if event == PickerEvent::None { return; }
        let Some(picker) = self.picker.take() else { return };
        let path = |p: Vec<u8>| PathBuf::from(std::ffi::OsString::from_vec(p));
        let folder = path(picker.folder().to_vec());
        // The next Open or Save As does not start among the versions.
        if !versions::is_folder(&folder) { self.picking.last = Some(folder.into_os_string().into_vec()); }
        self.picked = true;
        match event {
            PickerEvent::Open(p) => self.open_file(path(p)),
            PickerEvent::Save(p) => self.write_named(path(p), Over::Ask),
            PickerEvent::Replace(p) => {
                let (dir, name) = libbui::widget::file_browser::path::split(&p);
                let entry = picker.browser().listing(if dir.is_empty() { b"/".as_slice() } else { dir }).and_then(Result::ok)
                    .and_then(|entries| entries.iter().find(|e| e.name == name));
                let listed = entry.map(|e| Seen::Listed { size: e.size, modified: e.modified });
                self.replace(path(p), listed);
            }
            PickerEvent::KeepBoth(p) => self.write_named(path(p), Over::KeepBoth),
            // A picker the unsaved-changes question opened brings the question back.
            PickerEvent::Cancel | PickerEvent::None => self.unnamed(),
        }
    }
    /// The pixel of the drawing under `(x, y)`, where the window shows one.
    fn point(&self, x: i32, y: i32) -> Option<Point> { self.view.point(x, y) }
    /// Tell the others in the session where the pointer is, at a device pixel, and what is being
    /// drawn. While something lies `over` the image, it is not on it.
    fn tell(&mut self, now: Instant, (x, y): (i32, i32), over: bool) {
        if self.session.as_ref().is_none_or(|s| s.core.model.state != "connected") {
            self.cursors.news(now, Presence::default(), false);
            return;
        }
        let mut at = if over || self.covered() || self.panel.is_open() { None } else { self.point(x, y) };
        // Whoever writes is where the letters land.
        let lands = self.lands().filter(|_| self.hold.writes);
        let hold = if lands.is_some() { at = lands; hold::TYPES } else { self.hold.own.tool().map_or(0, |tool| tool as u8) };
        let hand = self.jiggle.held.map(|(press, at)| [press, at]);
        let points = collab::in_progress(self.tool, hand.as_ref().map_or_else(|| self.drawing().unwrap_or_default(), |hand| &hand[..]));
        let Chosen { width, style, .. } = self.chosen();
        let beat = self.hold.says(now, self.shirt.number);
        // What this user has in hand, until the host answers that the drawing has it.
        let held = self.select.hold.as_ref().map(|hold| (hold.id, hold.change.clone()));
        let mine = if at.is_none() && points.is_empty() && held.is_none() { Presence { beat, ..Presence::default() } } else {
            Presence { at, hold, beat, tool: self.tool as u8, width: if self.tool == SELECT { 1 } else { width as u8 }, style: style as u8, paint: self.paint().into(), points, held }
        };
        let Some(session) = &mut self.session else { return };
        if let Some(news) = self.cursors.news(now, mine, !session.core.model.peers.is_empty()) { session.core.show(news); }
    }
    /// Move the others' pointers on; returns the part of the window that changed.
    fn follow(&mut self, now: Instant, font: &mut Option<CachedFont>) -> Option<Clip> {
        let pointers = self.follow_pointers(now, font);
        if self.hands.is_empty() && self.cursors.held().next().is_none() { return pointers; }
        // What the others have in hand went on too.
        self.bring_up();
        self.marks_damage().into_iter().chain(pointers).reduce(union)
    }
    fn follow_pointers(&mut self, now: Instant, font: &mut Option<CachedFont>) -> Option<Clip> {
        let session = self.session.as_mut()?;
        let scale = self.layout.scale;
        self.cursors.step(now, &mut session.core.model, &self.view, &mut self.hold.rack, |name| label_width(font.as_mut(), cursors::LABEL_SIZE, scale, name))
    }
    /// The left button and the pointer over the drawing while the Pull tool is chosen.
    fn pull_at(&mut self, input: &InputState, x: i32, y: i32) {
        let on = self.point(x, y);
        let slime = on.is_some_and(|(x, y)| self.seen(self.canvas()).part(Area::new(x, y, 1, 1)).materials().is_some_and(|m| m[0] != 0));
        if slime || self.jiggle.held.is_some() { libbui::pointer::want(libbui::pointer::Shape::Hand); }
        if input.mouse_pressed && self.takes_strokes() { self.jiggle.held = on.map(|at| (at, at)); }
        if !input.mouse_down { self.jiggle.held = None; }
        // A hand that leaves the view pulls along its edge.
        let to = self.nearest_place((x, y));
        if let Some((_, at)) = &mut self.jiggle.held { *at = to; }
    }
    /// Let the slime and the lava go on to `now`: to where the hands pull them, or back. Returns the part of the
    /// window to draw again.
    fn wobble(&mut self, now: Instant) -> Option<Clip> { self.jiggle.go_on(now, &self.view).filter(|r| !r.is_empty()) }
    /// Take in who pulls at what now, and who moves and resizes what, and let that flow on to `now`.
    fn feel(&mut self, now: Instant) {
        if self.covered() { self.jiggle.held = None; }
        let picture = self.picture();
        self.jiggle.beat = self.living.beat(now);
        self.jiggle.feel(now, &picture, &self.view, self.cursors.pulls());
        if let Some(maker) = &mut self.maker { maker.feel(now); }
        self.slosh.feel(now, self.living.beat(now), &picture, &self.hands, self.select.hold.as_ref().map(|hold| hold.id));
        self.living.calm = if self.jiggle.busy() || self.slosh.busy() { 1 } else if self.panel.shows(panel::Well::Texture) { living::LISTED } else { living::CALM };
    }
    /// The stroke goes on to `point`, or the shape's other end does, with Shift where it stays regular.
    fn reach(&mut self, point: Point) {
        self.aim = point;
        let (tool, shift) = (self.tool, self.picking.regular);
        let Some(stroke) = &mut self.stroke else { return };
        // A hand that rests in a pixel adds nothing to a path.
        if matches!(tool, 0 | 1 | 6) { if stroke.last() != Some(&point) { stroke.push(point); } return; }
        stroke.truncate(1);
        stroke.push(if shift { regular(tool, stroke[0], point) } else { point });
    }
    /// Those keys are down now; returns whether what is being drawn follows them.
    fn hold(&mut self, held: Held) -> bool {
        // A Shift that comes with or after Command is a part of a shortcut. One that was down before goes on.
        self.picking.regular = held.shift && (self.picking.regular || !held.primary);
        self.picking.held = held;
        let before = self.drawing().map(<[Point]>::to_vec);
        if self.stroke.as_ref().is_some_and(|points| self.stroke_of(points).is_shape()) { self.reach(self.aim); }
        let shift = self.picking.regular;
        if let Some(polygon) = &mut self.polygon { polygon.turn(shift); }
        let hand = self.select.hand();
        if self.select.drags() { self.pull_on(shift); }
        before.as_deref() != self.drawing() || hand != self.select.hand()
    }
    /// What the tool draws with those points.
    fn ops(&self, points: &[Point]) -> Vec<DrawOp> {
        let Chosen { tool, width, style, .. } = self.chosen();
        collab::stroke(tool, width, style, self.paint(), points)
    }
    fn take_stroke(&mut self) -> Vec<DrawOp> { self.stroke.take().map_or_else(Vec::new, |points| self.ops(&points)) }
    /// The polygon as a part of the drawing, closed. One corner alone is none, and goes.
    fn take_polygon(&mut self) -> Vec<DrawOp> {
        let Some(polygon) = self.polygon.take() else { return Vec::new() };
        if self.message == CORNERS { self.message.clear(); }
        let corners = polygon.finished();
        if corners.len() > 1 { self.ops(&corners) } else { Vec::new() }
    }
    fn finish_stroke(&mut self) {
        let ops = self.take_stroke();
        self.put(ops);
        self.select.release();
        self.commit();
    }
    fn place_polygon(&mut self) { let ops = self.take_polygon(); self.put(ops); }
    /// Draw those on the drawing: one step of undo. Returns false if there is no room for all of it, and nothing of it is
    /// drawn then.
    fn put(&mut self, ops: Vec<DrawOp>) -> bool {
        if ops.is_empty() { return true; }
        if !matches!(ops[0], DrawOp::Rows { .. } | DrawOp::Swap { .. }) { self.hear_put(); }
        self.own_again();
        // What was said about the last thing holds no longer.
        if [layers::FULL, text::TOO_LARGE, text::NO_FONT].contains(&self.message.as_str()) { self.message.clear(); }
        if let Some(session) = &mut self.session { session.core.tell(&ops); }
        let ops = self.with_layers(ops);
        if let Some(session) = &mut self.session {
            session.core.clock(collab::seconds());
            let room = session.core.submit_stroke(ops);
            if !room { self.message = layers::FULL.into(); }
            return room;
        }
        let mut image = self.canvas().clone();
        image.sign(self.me());
        let gesture = image.next_alone().local;
        for op in &ops { image.act_alone(&op.clone().of(gesture)); }
        if image.outgrows(self.canvas(), scene::BEGINS) { self.message = layers::FULL.into(); return false; }
        if let [DrawOp::Rows { .. }, ..] = &ops[..] { if image.state() != self.canvas().state() { self.history.push(image); } }
        // A thing can have moved without a trace, as white on white, and Undo takes that back too.
        else if let [DrawOp::Change { change, .. }] = &ops[..] {
            self.history.push(image);
            if matches!(change, Change::Look(_)) { self.remember_color(); }
        } else if let Some(DrawOp::Text { of: Some(of), paint, .. }) = ops.last() {
            let painted = self.canvas().thing(*of).is_some_and(|thing| thing.paint() != (*paint).into());
            self.history.push(image);
            if painted { self.remember_color(); }
        } else { self.drew(image); }
        true
    }
    /// The polygon's last corner goes, and with the first one the polygon.
    fn take_back(&mut self) {
        if self.polygon.as_mut().is_some_and(|p| p.back()) { return; }
        self.polygon = None;
        if self.message == CORNERS { self.message.clear(); }
    }
    /// What is in hand becomes a part of the drawing: a stroke whose button is still down, a polygon that is not closed, a
    /// change of a thing, and a text. Returns false if not all of it can; what was asked for must not go on without it. A
    /// text of more bytes than a session takes, or for which there is no room, stays in hand, and the status line says why.
    fn place_all(&mut self) -> bool {
        let hand = [self.take_stroke(), self.take_polygon(), self.take_change(&self.whole().clone())];
        let mut all = true;
        for ops in hand { all &= self.put(ops); }
        let Some(mut text) = self.text.take() else { return all };
        let paint = self.paint();
        let ops = match text.ops(paint, text::SENT, self.whole()) { Ok(ops) => ops, Err(why) => { self.message = why.into(); self.text = Some(text); return false } };
        let writes = !ops.is_empty();
        if !self.put(ops) { self.text = Some(text); return false; }
        self.leave_text(&text);
        if let Some(of) = &mut text.of { of.now = paint; if writes { self.await_text(of.id); } }
        // A guest's one comes back if somebody else took the last room.
        if let Some(last) = self.last_waiting().filter(|_| writes) { self.sent = Some((self.page().id, last, text)); }
        all
    }
    /// Write on a text of the drawing, in its place, with the caret where somebody clicked. Returns whether that can be.
    fn write_on(&mut self, id: Id, at: Point) -> bool {
        self.faces.load();
        let Some(thing) = self.whole().thing(id).cloned() else { return false };
        let selected = self.tool == SELECT;
        let Some(text) = Text::open(id, &thing, at, selected, &self.faces) else {
            if selected && thing.kept_words().is_some() { self.message = text::NO_FONT.into(); }
            return false;
        };
        if self.tool != TEXT { self.choose(Choice::Tool(TEXT)); }
        if self.tool != TEXT { return false; }
        self.go_on_with(text, thing.paint());
        true
    }
    /// The palette shows the paint and the letters of a text of the drawing while somebody writes on it.
    fn go_on_with(&mut self, text: Text, paint: canvas::textures::Paint) {
        self.lend_palette();
        self.show_paint(paint);
        let (font, size) = text.style();
        (self.font, self.letters) = (font, text::size_number(size));
        self.panel.set_letters(self.letters_shown());
        // No letter that was there strikes again.
        self.hold.dents.forget();
        self.text = Some(text);
    }
    /// A text that was on the drawing before is written no more: the palette is as it was, and so is the tool that opened it.
    fn leave_text(&mut self, text: &Text) {
        let Some(of) = &text.of else { return };
        self.deselect();
        if !of.selected { return; }
        self.tool = SELECT;
        if self.whole().thing(of.id).is_some() { self.select_thing(of.id); } else { self.panel.set_letters(None); }
    }
    /// What the host of a session had no room for: the status line says so, and a text is in hand again. Returns whether
    /// there was such a text.
    fn take_refused(&mut self) -> bool {
        let (page, idle) = (self.page().id, self.text.is_none() && !self.hand_is_down());
        let Some(model) = self.session.as_mut().map(|s| &mut s.core.model) else { self.sent.take_if(|sent| sent.0 == page); return false };
        if std::mem::take(&mut model.full) { self.message = layers::FULL.into(); }
        let Some(last) = self.sent.as_ref().filter(|sent| sent.0 == page).map(|sent| sent.1) else { return false };
        if model.is_waiting(last) { return false; }
        if !model.lacks_room(last) { self.sent = None; return false; }
        // Another text, or a stroke, that is under way ends first.
        if !idle { return false; }
        if self.tool != TEXT { self.choose(Choice::Tool(TEXT)); }
        if self.tool != TEXT { return false; }
        let Some((.., text)) = self.sent.take() else { return false };
        match text.of.as_ref().map(|of| of.now) { Some(paint) => self.go_on_with(text, paint), None => self.text = Some(text) }
        true
    }
    /// The left button and the pointer over the drawing while the Polygon tool is chosen.
    fn corner_at(&mut self, input: &InputState, x: i32, y: i32) {
        let (on, near, shift, reach) = (self.point(x, y), self.nearest_place((x, y)), self.picking.regular, self.polygon_reach());
        let Some(polygon) = &mut self.polygon else {
            let ready = self.takes_strokes();
            if let Some(point) = on.filter(|_| input.mouse_pressed && ready) {
                self.see_own();
                self.polygon = Some(Polygon::new(point, input.time_ms, reach));
                self.message = CORNERS.into();
            }
            return;
        };
        if on.is_some() || polygon.is_held() { polygon.aim(near, shift, reach); }
        let step = if input.mouse_pressed && on.is_some() { polygon.press(input.time_ms) } else if input.mouse_released { polygon.release() } else { return };
        match step {
            Step::Open => {}
            Step::Close => self.place_polygon(),
            Step::Full => self.message = "A polygon has no more corners than this one; press Return to close it".into(),
        }
    }
    /// A key for the polygon that is being drawn; returns whether it took it.
    fn polygon_key(&mut self, input: &libbui::KeyInput<'_>) -> bool {
        if self.polygon.is_none() || input.primary() { return false; }
        match input.key {
            libbui::Key::Enter => self.place_polygon(),
            libbui::Key::Backspace | libbui::Key::Delete => self.take_back(),
            libbui::Key::Escape => while self.polygon.is_some() { self.take_back(); },
            _ => return false,
        }
        true
    }
    /// The drawing becomes `image`, which something painted with the color chosen. What it painted can be selected also
    /// where it looks like what it lies on.
    fn drew(&mut self, image: Drawing) {
        if image.state() != self.canvas().state() {
            self.history.push(image);
            self.remember_color();
        }
    }
    fn remember_color(&mut self) {
        // One that somebody made has its own colors.
        if self.paint().is_own() { return; }
        let color = self.color();
        if color != [255; 3] && !self.recent.contains(&color) { self.recent.copy_within(0..7, 1); self.recent[0] = color; }
    }
    /// The left button and the pointer over the drawing while the Text tool is chosen. A press beside
    /// the text that is being written places it, and one with none there starts one, or goes on with one that is there.
    fn write_at(&mut self, input: &InputState, x: i32, y: i32) {
        let on = self.point(x, y);
        if on.is_some() { libbui::pointer::want(libbui::pointer::Shape::Text); }
        let (at, near) = (self.nearest_place((x, y)), self.view.units(text::DRAG));
        if !input.mouse_pressed {
            if let Some(text) = &mut self.text { if input.mouse_down { text.drag(at, near); } else { text.release(); } }
            return;
        }
        if on.is_none() { return; }
        let f = self.text.as_ref().map(|text| text.frame(self.view.units(text::PAD)));
        let inside = f.map(|f| at.0 >= f.x && at.0 < f.x + f.w && at.1 >= f.y && at.1 < f.y + f.h);
        let ready = self.takes_strokes();
        match (&mut self.text, inside) {
            (Some(text), Some(true)) => text.press(input.time_ms, at, self.picking.held.shift, near),
            (Some(_), _) => { self.place_all(); }
            // A text goes on after the end of its session, and no other one begins.
            _ if !ready => {}
            _ => {
                let there = self.seen(self.whole()).text_at(at);
                if there.is_some_and(|id| self.write_on(id, at)) { return; }
                self.see_own();
                // A line goes as far as the view does, and has some room also at the right of that.
                let area = self.view.area();
                let room = (area.x + area.w - at.0 - self.view.units(2 * text::PAD)).max(area.w / 3);
                self.text = Text::new(at, room, &self.faces, self.font, self.letters);
                if self.text.is_none() { self.message = "This machine has none of Gus Kit's fonts".into(); }
            }
        }
    }
    /// A key for the text that is being written; returns whether it took it.
    fn write(&mut self, input: &libbui::KeyInput<'_>) -> bool {
        let Some(text) = &mut self.text else { return false };
        let clipboard = libbui::clipboard::connected();
        let count = text.count();
        let wrote = text.key(input, &self.faces, || clipboard?.get(), |text| clipboard.is_some_and(|c| c.set(text)));
        // A key that wrote or took away something strikes, also one that pastes much at once.
        let now = text.count();
        if wrote == Wrote::Changed && now != count {
            self.strike(match input.key { libbui::Key::Enter => Struck::Return, libbui::Key::Backspace | libbui::Key::Delete => Struck::Back, _ if now > count => Struck::Letter, _ => Struck::Back });
        }
        if wrote == Wrote::GaveUp { if let Some(text) = self.text.take() { self.leave_text(&text); } }
        if wrote == Wrote::Changed { self.see_caret(); }
        wrote != Wrote::NotMine
    }
    /// The view follows the caret of the text that is being written.
    fn see_caret(&mut self) {
        let caret = self.text.as_ref().map(Text::place);
        if let Some(caret) = caret { self.view.reveal(caret); }
    }
    fn choose(&mut self, choice: Choice) {
        match choice {
            Choice::Tool(i) => {
                if i != self.tool {
                    // A stroke, a polygon, and a text are the tool's that began them.
                    if !self.place_all() { return; }
                    self.jiggle.held = None;
                    self.deselect();
                }
                self.tool = i;
                if i == TEXT { self.faces.load(); }
            }
            // The letters have sizes of their own.
            Choice::Size(_) if !self.chosen().has_width() => {}
            Choice::Size(_) | Choice::Width(_) | Choice::Style(_) if self.selected().is_some() => {}
            Choice::Size(i) => self.widths[self.tool] = layout::LINES[i],
            Choice::Width(width) => self.widths[self.tool] = width,
            Choice::Style(style) => self.styles[self.tool] = Some(style),
            Choice::Font(i) => if i < self.faces.list().len() { self.font = i; },
            Choice::Letters(i) => self.letters = i,
            Choice::Textured(on) if on == self.chosen().textured => return,
            Choice::Textured(true) => (self.texture, self.key) = self.last,
            Choice::Textured(false) => self.leave_texture(),
            Choice::Texture(i) => self.texture = i as u8,
            Choice::Own(paint) => (self.texture, self.key) = (paint.texture, paint.color),
            Choice::Make => return self.open_maker(None),
            Choice::Change(paint) => return self.open_maker(Some(paint)),
            Choice::Hue(hue) => (self.hue, self.selected_color) = (hue, None),
            Choice::Shade(sat, val) => (self.sat, self.val, self.selected_color) = (sat, val, None),
            Choice::Swatch(i) => {
                let color = self.recent.get(i.wrapping_sub(self.layout.presets.len())).copied().unwrap_or_else(|| node::preset(i));
                self.show_color(color);
            }
        }
        // Who chooses a color means one that shows.
        if matches!(choice, Choice::Hue(_) | Choice::Shade(..) | Choice::Swatch(_)) && !self.paint().takes_color() { self.leave_texture(); }
        if self.chosen().has_width() || !matches!(choice, Choice::Size(_)) { self.dress(choice); }
        self.panel.set_letters(self.letters_shown());
        let Some(text) = &mut self.text else { return };
        let (font, size) = text.style();
        // What is chosen while somebody writes on a text of the drawing stays chosen after it.
        match choice {
            Choice::Font(_) => { text.restyle(&self.faces, self.font, size); self.select.letters = None; }
            Choice::Letters(_) => { text.restyle(&self.faces, font, layout::SIZES[self.letters]); self.select.letters = None; }
            Choice::Hue(_) | Choice::Shade(..) | Choice::Swatch(_) | Choice::Textured(_) | Choice::Texture(_) | Choice::Own(_) => self.select.own = None,
            _ => {}
        }
    }
    /// The left button and the pointer, which no menu or dialog has, at a device pixel. A press
    /// on the image starts a stroke, unless the colour popover was open: that press only closes it.
    fn pointer(&mut self, input: &InputState, x: i32, y: i32) {
        let open = self.panel.is_open();
        let chosen = self.chosen();
        if let Some(choice) = self.panel.pointer(chosen, input, (x, y), &self.layout, Theme::active()) { self.choose(choice); }
        if !open && self.panel.shows(Well::Texture) { self.list_textures(); }
        if open { return; }
        if self.tool == TEXT { return self.write_at(input, x, y); }
        if self.tool == PULL { return self.pull_at(input, x, y); }
        if self.tool == POLYGON { return self.corner_at(input, x, y); }
        if self.tool == SELECT { return self.select_at(input, x, y); }
        if !input.mouse_pressed || !self.takes_strokes() { return; }
        let Some(point) = self.point(x, y) else { return };
        // A fill is at its press alone, and done then.
        if self.tool == FILL { let ops = self.ops(&[point]); if !ops.is_empty() { self.pour(); } self.put(ops); return; }
        if self.tool != ERASER { self.see_own(); }
        (self.stroke, self.aim) = (Some(vec![point]), point);
    }
}
#[cfg(test)]
fn menu() -> MenuBar { menu_among(false) }
/// The menus; the sidebar has an item while there are `members` to show in it.
fn menu_among(members: bool) -> MenuBar {
    let mut view = vec![MenuItem::new(b"Go to Drawing", travel::GO_THERE, Shortcut::NONE), MenuItem::new(b"Show Whole Drawing", travel::SHOW_ALL, Shortcut::NONE), MenuItem::separator(),
        MenuItem::new(b"Zoom In", travel::NEARER, Shortcut::cmd(b'+')), MenuItem::new(b"Zoom Out", travel::FARTHER, Shortcut::cmd(b'-')), MenuItem::new(b"Actual Size", travel::TRUE_SIZE, Shortcut::cmd(b'0'))];
    view.extend([MenuItem::separator(), MenuItem::new(b"Layers", layers::LAYERS, Shortcut::cmd(b'L'))]);
    if members { view.push(MenuItem::new(b"Sidebar", SIDEBAR, Shortcut::NONE)); }
    let view = [Menu { label: b"View", items: view }];
    let menus = vec![
        Menu { label: b"File", items: vec![MenuItem::new(b"New", NEW, Shortcut::cmd(b'N')), MenuItem::new(b"New from Template...", FROM_TEMPLATE, Shortcut::cmd_shift(b'N')), MenuItem::new(b"Open...", OPEN, Shortcut::cmd(b'O')), MenuItem::new(b"Open Version...", OPEN_VERSION, Shortcut::cmd_shift(b'O')), MenuItem::new(b"Save", SAVE, Shortcut::cmd(b'S')), MenuItem::new(b"Save As...", SAVE_AS, Shortcut::cmd_shift(b'S')), MenuItem::new(b"Save as Template...", SAVE_AS_TEMPLATE, Shortcut::NONE), MenuItem::new(b"Export as PNG...", EXPORT, Shortcut::cmd_shift(b'E')), MenuItem::separator(), MenuItem::new(b"Close Drawing", CLOSE, Shortcut::cmd(b'W')), MenuItem::new(b"Quit", QUIT, Shortcut::cmd(b'Q'))] },
        Menu { label: b"Session", items: vec![MenuItem::new(b"Host Session...", HOST_SESSION, Shortcut::NONE), MenuItem::new(b"Join Session...", JOIN_SESSION, Shortcut::NONE)] },
        Menu { label: b"Edit", items: vec![MenuItem::disabled(b"Undo", UNDO, Shortcut::cmd(b'Z')), MenuItem::disabled(b"Redo", REDO, Shortcut::cmd_shift(b'Z')), MenuItem::separator(), MenuItem::new(b"Group", layers::GROUP, Shortcut::cmd(b'G')), MenuItem::new(b"Ungroup", layers::UNGROUP, Shortcut::cmd_shift(b'G')), MenuItem::separator(), MenuItem::new(b"Shirt Color...", SHIRT, Shortcut::NONE), MenuItem::new(b"Sounds", SOUNDS, Shortcut::NONE)] },
    ];
    let mut menu = MenuBar::new(Rect::new(0, 0, 800, 0), menus.into_iter().chain(view).collect());
    menu.layout(Theme::active()); menu
}
/// How wide a line of text of logical `size` is as `draw_label` draws it, in device pixels.
fn label_width(font: Option<&mut CachedFont>, size: f32, scale: i32, text: &str) -> i32 {
    let (size, raster) = libbui::text::scaled_font(size, scale as u32);
    font.map_or_else(|| (text.len() * bitmap_font::metrics_at(raster).char_width) as i32, |font| ttf_font::text_width(font, text, size))
}
/// A rectangle of the layout as the surface has them.
fn part_of(r: Rect) -> Clip { Clip::new(r.x, r.y, r.w, r.h) }
/// Draw one line of text of logical `size` from `x`, its capitals centred on `row`'s middle and
/// clipped to it; returns its width in device pixels.
fn draw_label(fb: &mut Surface, font: Option<&mut CachedFont>, size: f32, text: &str, x: i32, row: Clip, color: Color) -> i32 {
    let (s, logical) = (fb.ui_scale() as i32, size);
    let (size, raster) = libbui::text::scaled_font(size, fb.ui_scale());
    fb.push_clip(row);
    // Placed in logical units and then scaled, so scale two is exactly twice scale one.
    let middle = (row.y as f32 + row.h as f32 / 2.0) / s as f32;
    let width = if let Some(font) = font {
        // Capitals stand 0.729 em above the baseline in the sans faces Breenix ships.
        // Rounded once, so an odd row's half unit is not lost.
        let y = (middle + 0.3645 * logical) as i32 * s - font.metrics(size).ascender as i32;
        ttf_font::draw_text(fb, font, text, x, y, size, color)
    } else {
        let height = bitmap_font::metrics_at(raster).char_height as i32;
        bitmap_font::draw_text_at(fb, text.as_bytes(), x as usize, (middle as i32 * s - height / 2).max(0) as usize, color, raster);
        (text.len() * bitmap_font::metrics_at(raster).char_width) as i32
    };
    fb.pop_clip();
    width
}
fn union(a: Clip, b: Clip) -> Clip {
    let x = a.x.min(b.x); let y = a.y.min(b.y);
    Clip::new(x,y,(a.x+a.w).max(b.x+b.w)-x,(a.y+a.h).max(b.y+b.h)-y)
}
#[path = "guskit/paint.rs"]
mod paint;
use paint::render;

fn publish(win: &mut Window, app: &App, menu: &MenuBar, font_size: f32) {
    // The others' pointers alone are news for a reader, not for the page a later one starts from.
    if !app.tree_stale && win.tree_reader_count() == 0 { return; }
    use libbui::widget::Widget;
    use breengel::tree::{Flag, Node, Role, Tree};
    let bounds = [0, 0, i64::from(win.width()), i64::from(win.height())];
    let l = app.layout;
    let rect = |r: Clip| Rect::new(r.x, r.y, r.w, r.h).as_tree_rect();
    // The part of the drawing that a suite named, with the digest of its pixels, or else the part that shows.
    let (area, digest) = match app.stage { Some((w, h)) => { let area = Area::new(0, 0, w, h); (area, app.canvas().part(area).digest()) } None => (app.view.area(), app.canvas().state()) };
    let canvas_bounds = if app.stage.is_some() { rect(app.view.part(Clip::new(area.x, area.y, area.w, area.h))) } else { l.view.as_tree_rect() };
    let chosen = app.chosen();
    let size = layout::LINES.iter().position(|&w| w == chosen.width).map_or_else(|| chosen.width.to_string(), |i| ["small", "medium", "large"][i].into());
    let used = app.canvas().used().map(|a| [a.x, a.y, a.w, a.h]);
    let mut children = vec![node::canvas(canvas_bounds, &node::Shown { place: [area.x, area.y, area.w, area.h], used, percent: app.view.percent(), digest }), node::status(l.status.as_tree_rect(), &node::Status { tool: NAMES[app.tool], size: &size, width: chosen.width, style: ["outline", "filled", "both"][chosen.style as usize], color: app.color(), undo: app.undo_depth(), redo: app.redo_depth(), dirty: app.dirty(), file: app.file.as_ref().and_then(|p| p.to_str()), message: app.status(), font_path: win.display_path(), font_size })];
    children[0].clip = l.view.as_tree_rect();
    if let Some(session)=app.told_session() { children.push(node::collab(bounds,&session.core.model)); }
    let logical = app.logical_window();
    let scaled = |mut n: Node| { n.bounds = n.bounds.map(|v| v * i64::from(l.scale)); n.clip = n.clip.map(|v| v * i64::from(l.scale)); n };
    children.extend(app.travel_nodes());
    children.extend(menu.tree_nodes("menu", Some("root"), logical, Theme::active()).into_iter().map(scaled));
    children.extend(app.panel.nodes(chosen, logical, Theme::active()).into_iter().map(scaled));
    children.push(node::well(l.well.as_tree_rect(), app.color(), app.paint().takes_color(), app.panel.shows(Well::Color)));
    let texture = app.texture();
    children.push(node::texture_well(l.texture_well.as_tree_rect(), &canvas::brew::recipe(texture).map_or_else(|| TEXTURES.get(usize::from(texture.texture)).map_or("A texture", |t| t.name).into(), |recipe| recipe.name), chosen.textured, app.panel.shows(Well::Texture)));
    if app.panel.shows(Well::Texture) {
        children.extend(TEXTURES.iter().enumerate().skip(1).zip(l.textures).map(|((i, t), r)| node::texture(r.as_tree_rect(), &format!("texture-{i}"), t.name, i == usize::from(app.texture))));
        children.push(node::texture(l.make.as_tree_rect(), "texture-make", "Make your own slime", false));
        for (i, (paint, name)) in app.panel.own().iter().enumerate() {
            children.push(node::texture(l.own[i].as_tree_rect(), &format!("texture-own-{i}"), name, *paint == app.paint()));
            children.push(node::texture(l.changes[i].as_tree_rect(), &format!("texture-change-{i}"), "Change it, or make another one like it", false));
        }
        if app.panel.pages() > 1 { for (r, name) in l.pages.into_iter().zip(["back", "on"]) { children.push(node::texture(r.as_tree_rect(), &format!("texture-page-{name}"), name, false)); } }
    }
    if app.letters_shown().is_some() {
        let (list, open) = (app.faces.list(), app.panel.shows(Well::Letters));
        children.push(node::letters_well(l.letters_well.as_tree_rect(), list.get(app.font).map_or("", |f| f.name), layout::SIZES[app.letters], open));
        if open {
            children.extend(list.iter().zip(l.fonts).enumerate().map(|(i, (f, r))| node::letters(r.as_tree_rect(), &format!("font-{i}"), f.name, i == app.font)));
            children.extend(layout::SIZES.iter().zip(l.letters).enumerate().map(|(i, (n, r))| node::letters(r.as_tree_rect(), &format!("letters-{n}"), &n.to_string(), i == app.letters)));
        }
    }
    if let Some(polygon) = &app.polygon { children.push(node::polygon(canvas_bounds, polygon.corners(), polygon.closes())); }
    if let Some(text) = &app.text {
        children.push(node::text(rect(app.view.part(text.frame(app.view.units(text::PAD)))), &text.text(), text.cursor(), text.selection()));
    }
    if let Some((thing, f)) = app.in_frame() {
        let place = if thing.kept_words().is_some() { thing.frame() } else { thing.place() };
        let handles: Vec<_> = select::handles(thing, f, l.scale, app.select.sets).into_iter().map(|(at, _)| at).collect();
        children.push(node::selection(rect(Clip::new(f.x, f.y, f.w, f.h)), thing.tool().map_or("picture", |tool| NAMES[tool]), [place.x, place.y, place.w, place.h], &thing.points().unwrap_or_default(), &handles));
    }
    if app.panel.shows(Well::Color) { children.push(node::hue(l.hue.as_tree_rect())); children.push(node::sv(l.sv.as_tree_rect())); }
    if let Some(p) = &app.picker {
        let key = if p.mode() == libbui::widget::file_picker::Mode::Save { "save-as" } else { "open" };
        children.extend(p.tree_nodes(key, Some("root"), logical).into_iter().map(scaled));
    }
    children.extend(app.people_nodes().into_iter().map(scaled));
    children.extend(app.layer_nodes().into_iter().map(scaled));
    children.extend(app.tab_nodes().into_iter().map(scaled));
    children.extend(app.offer_nodes().into_iter().map(scaled));
    children.extend(app.shirt_nodes().into_iter().map(scaled));
    children.extend(app.sheet_nodes());
    if let Some(maker) = &app.maker { children.extend(maker.nodes()); }
    if let Some(dialog) = &app.session_dialog { children.extend(dialog.nodes(&app.message, app.logical_window(), l.scale)); }
    if let Some(q) = app.confirm.as_ref().filter(|q| q.shown()) { children.extend(node::dialog(q.dialog.tree_nodes("confirm", Some("root"), app.logical_window()), "confirm", &[], libjson::json!({"error": q.dialog.error()}), l.scale)); }
    if let Some((d, _)) = &app.pictures.own.asking { children.extend(node::dialog(d.tree_nodes("template", Some("root"), app.logical_window()), "template", &[], libjson::json!({"error": d.error()}), l.scale)); }
    if let Some(asking) = &app.asking {
        let key = asking.key();
        children.extend(node::dialog(asking.dialog.tree_nodes(key, Some("root"), app.logical_window()), key, &[], libjson::Value::Null, l.scale));
    }
    win.set_tree(Tree { root: Node { key: "root".into(), parent: None, role: Role::Window, name: app.live().map_or_else(||"Gus Kit".into(),|s|format!("Gus Kit ({})",s.core.model.name)), value: libjson::Value::Null, bounds, clip: bounds, flags: vec![Flag::Enabled, Flag::Visible] }, children });
}
/// The keys that only change what others mean: Control, Shift, Alt, and Command.
fn is_modifier(keycode: u32) -> bool { matches!(keycode, 29 | 42 | 54 | 56 | 97 | 100 | 125 | 126) }
fn handle(app: &mut App, menu: &mut MenuBar, delivered: &breengel::Delivered) -> Handled {
    // Shift keeps what is being drawn regular from the moment it goes down, and counts for a click in the
    // picker and for its next key, as Command does.
    let turned = match delivered.event {
        Event::KeyPress { keycode, modifiers, .. } => app.hold(Held {
            shift: modifiers.shift || matches!(keycode, 42 | 54), primary: modifiers.ctrl || modifiers.logo || matches!(keycode, 29 | 97 | 125 | 126),
        }),
        Event::KeyRelease { modifiers, .. } => {
            let turned = app.hold(Held { shift: modifiers.shift, primary: modifiers.ctrl || modifiers.logo });
            // The window system keeps Command itself, so nobody says when it goes up. It ends with the key that it came with.
            app.picking.held.primary = modifiers.ctrl;
            turned
        }
        _ => false,
    };
    if app.file_busy() {
        let escape = delivered.event.key_input().is_some_and(|input| input.key == libbui::Key::Escape);
        if escape && app.file_io.cancel_open() {
            app.pictures.own.errand = None;
            app.message.clear();
            return Handled::Redraw;
        }
        return match delivered.event {
            Event::CloseRequested | Event::KeyPress { .. } | Event::MouseButton { pressed: true, .. } => {
                app.message = under_way(app.file_io.status().unwrap_or("File operation")); Handled::Redraw
            }
            Event::PointerCancel | Event::MouseButton { pressed: false, .. } => {
                let (before, drawn) = (app.look(), app.stroke.is_some());
                app.panel.leave();
                app.jiggle.held = None;
                app.finish_stroke();
                if drawn || before != app.look() { Handled::Redraw } else { Handled::NoChange }
            }
            _ => Handled::NoChange,
        };
    }
    match delivered.event {
        Event::CloseRequested => app.request_quit(),
        Event::KeyPress { ascii, keycode, modifiers, repeat, .. } => {
            app.picking.chord = None;
            if is_modifier(keycode) { return if turned { Handled::Redraw } else { Handled::NoChange }; }
            if let Some(dialog) = app.dialog_mut() {
                let Some(mut input) = delivered.event.key_input() else { return Handled::NoChange };
                // Typed text reaches a field as Event::Text; a press brings keys and shortcuts.
                if !input.primary() { input.text = ""; }
                // Space presses a focused button; in a field it is typed text.
                if input.key == libbui::Key::Space && dialog.focused_button().is_none() { input.key = libbui::Key::Char; }
                let event = dialog.key(&input);
                app.answer(event);
            } else if let Some(maker) = &mut app.maker {
                let Some(input) = delivered.event.key_input() else { return Handled::NoChange };
                // Plain typing arrives again as Event::Text, which feeds it once.
                if matches!(input.key, libbui::Key::Char | libbui::Key::Space) {
                    if libbui::shortcut::types_text(&input) { return Handled::NoChange; }
                    app.picking.chord = Some(input.text.into());
                }
                let answer = maker.key(&input);
                app.maker_answer(answer);
            } else if let Some(sheet) = &mut app.sheet {
                let Some(input) = delivered.event.key_input() else { return Handled::NoChange };
                let answer = sheet.key(&input, Theme::active());
                app.sheet_answer(answer);
            } else if let Some(picker) = &mut app.picker {
                let Some(input) = delivered.event.key_input() else { return Handled::NoChange };
                // Plain typing arrives again as Event::Text, which feeds it once.
                if matches!(input.key, libbui::Key::Char | libbui::Key::Space) {
                    if libbui::shortcut::types_text(&input) { return Handled::NoChange; }
                    app.picking.chord = Some(input.text.into());
                }
                picker.set_time(delivered.time_ns / 1_000_000);
                let event = picker.key(&input);
                app.picker_event(event);
            }
            // An open menu takes the keys, so Escape closes it before it closes the colour picker.
            else if menu.is_open() { if let MenuEvent::Activated(action) = delivered.event.key_input().map_or(MenuEvent::None, |input| menu.key(&input)) { let middle = app.outside(); if !app.look_about(action, middle) { app.command(action); } } }
            else if delivered.event.key_input().is_some_and(|input| app.tab_key(&input)) {}
            else if delivered.event.key_input().is_some_and(|input| app.panel.key(&input)) {}
            else if delivered.event.key_input().is_some_and(|input| app.polygon_key(&input) || app.select_key(&input)) {
                if matches!(keycode, breengel::keys::UP | breengel::keys::DOWN | breengel::keys::LEFT | breengel::keys::RIGHT) { app.select.arrow = keycode; }
            }
            // A text has the keyboard while it is written: plain typing arrives again as Event::Text, and
            // so does a Command chord's letter, which is none.
            else if app.text.is_some() && delivered.event.key_input().is_some_and(|input| {
                if matches!(input.key, libbui::Key::Char | libbui::Key::Space) {
                    if libbui::shortcut::types_text(&input) { return false; }
                    app.picking.chord = Some(input.text.into());
                }
                app.write(&input)
            }) {}
            else if let Some(action) = delivered.event.key_input().and_then(|input| menu.match_key(&input)) {
                // A zoom by a key goes toward the pointer.
                if app.look_about(action, app.pointed) { return if turned { Handled::Redraw } else { Handled::NoChange }; }
                // Keys that are held say nothing a second time.
                if repeat && matches!(action, QUIT | CLOSE) { return Handled::NoChange; }
                app.command(action);
            }
            else if app.text.is_some() { return Handled::NoChange; }
            else if delivered.event.key_input().is_some_and(|input| app.travel_key(keycode, &input)) { return if turned { Handled::Redraw } else { Handled::NoChange }; }
            else if !modifiers.ctrl && !modifiers.alt && !modifiers.logo { if let Some(choice) = panel::shortcut(ascii) { app.choose(choice); } }
        },
        Event::Text { ref text } if app.dialog_mut().is_some() => {
            // bwm also emits control text after Tab/Enter key actions.
            if text.chars().all(char::is_control) { return Handled::NoChange; }
            let input = libbui::KeyInput::text(text);
            let event = app.dialog_mut().map_or(DialogEvent::None, |d| d.key(&input));
            app.answer(event);
        },
        Event::Text { ref text } if app.maker.is_some() => {
            if app.picking.chord.take().is_some_and(|c| c == *text) || text.chars().all(char::is_control) { return Handled::NoChange; }
            if let Some(maker) = &mut app.maker { maker.key(&libbui::KeyInput::text(text)); }
        },
        Event::Text { ref text } if app.picker.is_some() => {
            // Control text follows Tab, Return and Control chords, and a Command chord's letter
            // follows its key press: neither is typing.
            if app.picking.chord.take().is_some_and(|c| c == *text) || text.chars().all(char::is_control) { return Handled::NoChange; }
            let input = libbui::KeyInput::text(text);
            let event = app.picker.as_mut().unwrap().key(&input);
            app.picker_event(event);
        },
        Event::Text { ref text } if app.text.is_some() && !menu.is_open() => {
            if app.picking.chord.take().is_some_and(|c| c == *text) || text.chars().all(char::is_control) { return Handled::NoChange; }
            let near = app.text.as_ref().is_some_and(Text::nears_end);
            if !app.text.as_mut().is_some_and(|t| t.type_in(text, &app.faces)) { return Handled::NoChange; }
            let rings = !near && app.text.as_ref().is_some_and(Text::nears_end);
            app.strike(if rings { Struck::Bell } else if text == " " { Struck::Space } else { Struck::Letter });
            app.see_caret();
        },
        // An arrow key that is held moves the selected thing on in one step of undo, whatever Shift does meanwhile.
        Event::KeyRelease { keycode, .. } => {
            let nudged = keycode == app.select.arrow && app.select.changes().is_some() && !app.select.drags() && !app.panel.down;
            if nudged { app.commit(); }
            if !turned && !nudged { return Handled::NoChange; }
        }
        Event::Scroll { delta_y, .. } if app.picker.is_some() => {
            let picker = app.picker.as_mut().unwrap();
            let event = picker.wheel(delta_y);
            let changed = picker.take_redraw();
            app.picker_event(event);
            if !changed { return Handled::NoChange; }
        },
        Event::Scroll { delta_x, delta_y } if app.dialog_mut().is_some() => {
            let moved = app.dialog_mut().and_then(Dialog::form_mut).is_some_and(|form| form.wheel(delta_x, delta_y));
            if !moved { return Handled::NoChange; }
        },
        Event::Scroll { .. } if app.maker.is_some() => return Handled::NoChange,
        Event::Scroll { delta_x, delta_y } if app.sheet.is_some() => if !app.sheet.as_mut().is_some_and(|sheet| sheet.wheel(delta_x, delta_y)) { return Handled::NoChange; },
        Event::Timer { id: CARDS, .. } => if !app.sheet.as_mut().is_some_and(|sheet| sheet.tick(delivered.time_ns / 1_000_000)) { return Handled::NoChange; },
        Event::MouseButton { button: breengel::buttons::LEFT, pressed, x, y } => {
            let input = InputState::from_raw(x / app.layout.scale,y / app.layout.scale, u32::from(pressed), u32::from(!pressed), delivered.time_ns / 1_000_000);
            if let Some(dialog) = app.dialog_mut() { let event = dialog.update(&input); app.answer(event); return Handled::Redraw; }
            // While its save runs, a shown question ignores the pointer, and so does the window behind it.
            if app.confirm.as_ref().is_some_and(|q| q.shown()) { return Handled::NoChange; }
            if let Some(maker) = &mut app.maker { let answer = maker.pointer(&input, (x, y), Instant::now()); app.maker_answer(answer); return Handled::Redraw; }
            if let Some(sheet) = &mut app.sheet { let answer = sheet.pointer(&input, Theme::active()); app.sheet_answer(answer); return Handled::Redraw; }
            if let Some(picker) = &mut app.picker {
                app.picking.down = pressed;
                let event = picker.pointer(&input, app.picking.held);
                app.picker_event(event);
                return Handled::Redraw;
            }
            // The open popover takes the press, even one on the menu bar.
            let was_open = menu.is_open();
            if !app.panel.is_open() { if let MenuEvent::Activated(action) = menu.update(&input, Theme::active()) { let middle = app.outside(); if !app.look_about(action, middle) { app.command(action); } } }
            if !was_open && !menu.is_open() {
                app.pointer(&input, x, y);
                // A stroke that ends beside the view goes to its edge.
                if !pressed { if app.stroke.is_some() { app.reach(app.nearest_place((x, y))); } app.finish_stroke(); }
            }
        },
        Event::MouseMove { x,y } => {
            let input = InputState::from_raw(x / app.layout.scale, y / app.layout.scale, 0, 0, delivered.time_ns / 1_000_000);
            let down = app.panel.down;
            if let Some(dialog) = app.dialog_mut() {
                // A drag keeps the button down, so it selects in a field.
                dialog.update(&InputState { mouse_down: down, ..input });
                return if dialog.last_update_redraw() { Handled::Redraw } else { Handled::NoChange };
            }
            if app.confirm.as_ref().is_some_and(|q| q.shown()) { return Handled::NoChange; }
            if let Some(maker) = &mut app.maker {
                let answer = maker.pointer(&InputState { mouse_down: down, ..input }, (x, y), Instant::now());
                let redraw = maker.redraw;
                app.maker_answer(answer);
                return if redraw { Handled::Redraw } else { Handled::NoChange };
            }
            if let Some(sheet) = &mut app.sheet {
                sheet.pointer(&InputState { mouse_down: down, ..input }, Theme::active());
                return if sheet.redraw { Handled::Redraw } else { Handled::NoChange };
            }
            if let Some(picker) = &mut app.picker {
                // A drag keeps the button down, so the browser can drag-select its rows.
                let down = u32::from(app.picking.down);
                let input = InputState::from_raw(x / app.layout.scale,y / app.layout.scale,down,down,delivered.time_ns / 1_000_000);
                let event = picker.pointer(&input, app.picking.held);
                let changed = picker.take_redraw();
                app.picker_event(event);
                if !changed && app.picker.is_some() { return Handled::NoChange; }
            }
            else if menu.is_open() { let input = InputState::from_raw(x / app.layout.scale, y / app.layout.scale, 0, 0, delivered.time_ns / 1_000_000); menu.update(&input, Theme::active()); }
            else {
                let (before, down) = (app.look(), app.panel.down);
                let (text, corner) = (app.text.as_ref().map(Text::place), app.polygon.as_ref().map(Polygon::mark));
                let hand = app.select.hand();
                app.pointer(&InputState { mouse_down: down, ..input }, x, y);
                let drawn = app.stroke.is_some();
                if drawn { app.reach(app.nearest_place((x, y))); }
                let same = text == app.text.as_ref().map(Text::place) && corner == app.polygon.as_ref().map(Polygon::mark) && hand == app.select.hand();
                if !drawn && same && before == app.look() { return Handled::NoChange; }
            }
        },
        // No row or button of a picker or a dialog is under a pointer outside the window.
        Event::PointerLeave { .. } if !app.panel.down && !app.picking.down && (app.picker.is_some() || app.sheet.is_some() || app.maker.is_some() || app.dialog_mut().is_some()) => {
            let (x, y) = app.outside();
            return handle(app, menu, &breengel::Delivered { event: Event::MouseMove { x, y }, ..delivered.clone() });
        }
        // A drag goes on outside the window until its release.
        Event::PointerLeave { .. } if app.panel.down => return Handled::NoChange,
        Event::PointerLeave { .. } | Event::PointerCancel => {
            let (before, drawn) = (app.look(), app.stroke.is_some() || app.select.drags() || app.select.has_changes());
            app.panel.leave();
            app.jiggle.held = None;
            if let Some(maker) = &mut app.maker { maker.leave(); return Handled::Redraw; }
            if let Some(text) = &mut app.text { text.release(); }
            if let Some(polygon) = &mut app.polygon { polygon.let_go(); }
            // A stroke whose pointer is taken away ends where it is.
            app.finish_stroke();
            if !drawn && before == app.look() { return Handled::NoChange; }
        },
        _ => return Handled::NoChange,
    }
    menu.set_enabled(HOST_SESSION, app.can_host()); menu.set_enabled(JOIN_SESSION, app.can_join());
    menu.set_enabled(UNDO, app.can_undo());
    menu.set_enabled(REDO, app.redo_depth() > 0);
    Handled::Redraw
}
fn invalidate(app: &mut App, redraw: &mut bool, delta: Option<Clip>) {
    app.damage = if *redraw { app.damage.zip(delta).map(|(a,b)| union(a,b)) } else { delta };
    *redraw = true;
}
/// Change the palette outside `dispatch_input`; returns whether that shows.
fn change_panel(app: &mut App, redraw: &mut bool, change: impl FnOnce(&mut Panel)) -> bool {
    let before = app.look();
    change(&mut app.panel);
    let damage = before.damage(&app.look(), &app.layout);
    if let Some(r) = damage { invalidate(app, redraw, Some(Clip::new(r.x, r.y, r.w, r.h))); }
    damage.is_some()
}
/// Act on one of the window's events.
fn deliver(app: &mut App, menu: &mut MenuBar, delivered: &breengel::Delivered, redraw: &mut bool) -> Handled {
    match delivered.event {
        Event::MouseMove { x, y } | Event::MouseButton { x, y, .. } => {
            (app.pointed, app.hold.writes) = ((x, y), false);
            if let Event::MouseButton { button: breengel::buttons::LEFT, pressed: true, .. } = delivered.event { app.hold.inside = app.view.has(x, y); }
        }
        Event::KeyPress { repeat, .. } => app.hold.repeats = repeat,
        // A drag goes on outside the window.
        Event::PointerLeave { .. } if !app.panel.down => app.pointed = app.outside(),
        _ => {}
    }
    if let Some(handled) = shirt::input(app, delivered, redraw).or_else(|| layers::key(app, menu, delivered, redraw)).or_else(|| layers::pointer(app, menu, delivered, redraw)).or_else(|| group::pointer(app, menu, delivered, redraw)).or_else(|| tabs::pointer(app, menu, delivered, redraw)).or_else(|| update::pointer(app, menu, delivered, redraw)) { return handled; }
    let changed = match delivered.event {
        Event::Timer { id: TIP, .. } => {
            let shows = change_panel(app, redraw, |p| { p.tooltip.tick(delivered.time_ns / 1_000_000); });
            return if shows { Handled::Redraw } else { Handled::NoChange };
        }
        Event::MouseButton { button, pressed, .. } => {
            if button == breengel::buttons::LEFT { app.panel.down = pressed; }
            change_panel(app, redraw, |p| { p.tooltip.hide(); })
        }
        Event::PointerCancel => { app.panel.down = false; false }
        // What a key, the wheel, or a close opens or moves has no tooltip over it.
        Event::KeyPress { .. } | Event::Scroll { .. } | Event::CloseRequested => change_panel(app, redraw, |p| { p.tooltip.hide(); }),
        _ => false,
    };
    let handled = travel::travel(app, menu, delivered, redraw).unwrap_or_else(|| dispatch_input(app, menu, delivered, redraw));
    if changed { Handled::Redraw } else { handled }
}
fn dispatch_input(app: &mut App, menu: &mut MenuBar, delivered: &breengel::Delivered, redraw: &mut bool) -> Handled {
    let modal = menu.is_open() || app.covered();
    // The maker alone changes while it is open, and nothing else lies over it.
    let making = app.maker.is_some() && app.dialog_mut().is_none();
    let before = app.stroke_bounds();
    let drawn = app.stroke_points();
    let look = app.look();
    // What the status line shows, which a choice in the palette leaves as it was.
    let shown = (!matches!(delivered.event, Event::MouseMove { .. })).then(|| (app.status().to_owned(), app.file.clone()));
    let handled = handle(app, menu, delivered);
    if handled == Handled::Redraw {
        app.bring_up();
        // What changed of the drawing itself, the screen finds (`App::show`).
        let delta = if let Some(maker) = app.maker.as_ref().filter(|_| making) {
            Some(maker.panel())
        } else if modal || menu.is_open() || app.covered() {
            None
        } else {
            let grown = if matches!(delivered.event, Event::MouseMove { .. }) { app.grown(drawn) } else { None };
            let parts = if grown.is_some() { [None, grown] } else { [before, app.stroke_bounds()] };
            let stroke = parts.into_iter().flatten().chain(app.marks_damage()).reduce(union);
            // The palette's controls, and the popover and the tooltip, which lie over the drawing.
            let panel = look.damage(&app.look(), &app.layout).map(part_of);
            if matches!(delivered.event, Event::MouseMove { .. }) {
                stroke.into_iter().chain(panel).reduce(union)
            } else {
                let mut r = app.content_damage();
                if let Some(stroke) = stroke { r = union(r,stroke); }
                if let Some(panel) = panel {
                    // The status line sits apart from them, so it joins them only if it changed too.
                    let same = r == part_of(app.layout.status)
                        && shown.is_some_and(|(message, file)| message == app.status() && file == app.file);
                    r = if same { panel } else { union(r,panel) };
                }
                Some(r)
            }
        };
        invalidate(app,redraw,delta);
    }
    handled
}
/// Draw what changed, if anything did (`redraw`), with the parts of the window where the drawing did, and what moves once
/// its next moment is due.
fn present_frame(win: &mut Window, app: &mut App, menu: &MenuBar,
    font: &mut Option<CachedFont>, font_size: f32, redraw: bool, drawing: Vec<Clip>) -> Result<(), String> {
    let whole = Clip::new(0,0,win.width() as i32,win.height() as i32);
    let inside = |r: Clip| cursors::overlap(r, whole);
    let mut parts: Vec<Clip> = if redraw { app.damage.map(inside).into_iter().collect() } else { Vec::new() };
    if redraw && drawing.is_empty() && parts.iter().all(Clip::is_empty) || redraw && app.damage.is_none() { parts = vec![whole]; }
    parts.extend(drawing.into_iter().map(inside).filter(|r| !r.is_empty()));
    let (moving, now) = (app.moving(), Instant::now());
    if !moving.is_empty() && app.beating().advance(now) { parts.extend(moving.into_iter().map(inside)); }
    parts.extend(app.wobble_on(now).into_iter().map(inside));
    if parts.is_empty() { return Ok(()); }
    let parts = living::cover(parts, 4);
    // ACQUIRE's replay is repair of this back buffer, not new frame
    // damage. Include it when drawing, but commit only this input's delta.
    let acquired = win.acquire(u64::MAX).map_err(|e| e.to_string())?;
    app.living.frames = if acquired.replay_full { vec![whole] } else {
        living::cover(parts.iter().copied().chain(acquired.replay.iter().map(|b| Clip::new(b.x,b.y,b.w,b.h))).collect(), 4)
    };
    render(win.surface().map_err(|e| e.to_string())?, app, menu, font, font_size)?;
    if redraw || win.tree_reader_count() != 0 { publish(win, app, menu, font_size); }
    let parts: Vec<_> = parts.iter().map(|r| libbreenix::window::abi::Rect::new(r.x,r.y,r.w,r.h)).collect();
    win.commit(&parts).map_err(|e| e.to_string())?;
    Ok(())
}
#[path = "guskit/options.rs"] mod options;
use options::Options;
/// What a press says while a file is on its way.
fn under_way(work: &str) -> String { format!("{work}: file operation already in progress") }
fn main() {
    // Before anything can take its place.
    let program = update::Program::own();
    let options=Options::parse(std::env::args().skip(1)).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
    let mode = libbreenix::gpu::current_mode().expect("Gus Kit display mode");
    let scale = mode.scale.max(1);
    // The look sizes the layout and the window, so it is chosen first, not when the window
    // is created.
    breengel::look::apply();
    // The room that it draws itself is the desktop's dark one: where that has no such look, it keeps its own.
    if bwm_look::Look::named(Theme::active_name()).is_none() { breengel::look::keep("current", true); }
    let (window_width, window_height) = dimensions::initial_window(mode.width, mode.height, scale, chrome_room());
    let new_window = |title: &str| Window::new(title.as_bytes(), window_width, window_height).unwrap_or_else(|e| { eprintln!("Gus Kit: {e}"); std::process::exit(1) });
    // The Gus Kit of before goes once this one has a window, and leaves it all that was open.
    let win = options.again.then(|| { let win = new_window("Gus Kit"); update::take_over(); win });
    let home = PathBuf::from(std::ffi::OsString::from_vec(breengel::folders::home()));
    let group = Group::of(&home);
    let layers = Layers::of(&home);
    let layout = Group::layout(group.as_ref(), layers.shown, scale, window_width, window_height);
    let mut app = App::new(layout, (window_width, window_height));
    app.layers = layers;
    app.stage = options.explicit_canvas.then_some((options.width as i32, options.height as i32));
    (app.sounds, app.shirt, app.keeper) = (Sounds::new(home.clone()), Shirt::of(&home), Keeper::new(home.join(versions::FOLDER)));
    app.have_group(group);
    app.update = Update::of(program);
    app.lay_out_tabs();
    app.lay_out_layers();
    // The folder is looked into now, for the sheet to have its cards from the first time on.
    app.pictures.own = shelf::Shelf::new(home.join(shelf::FOLDER));
    app.pictures.own.refresh();
    app.tub = Tub::new(home.join(tub::FOLDER));
    app.look_home();
    // What was open the last time is open again, unless this run is for one drawing alone.
    if !options.explicit_canvas && options.session.is_none() {
        app.book = if options.again { update::soon(|| restore::Book::of(&home)) } else { restore::Book::of(&home) };
        app.open_again();
    }
    if let Some(path) = options.file.map(PathBuf::from) {
        if path.exists() { if !app.show_file(&path) { app.apply_file_result(file_io::Request::Open(path).run()); } } else if app.new_page(true) { app.file = Some(path); }
    }
    if let Some(session)=options.session {
        let port = session.2;
        app.start_session(session).unwrap_or_else(|e| {eprintln!("Gus Kit: {}", session_trouble(port, e));std::process::exit(1)});
    }
    let mut title = if win.is_some() { "Gus Kit".into() } else { app.title() };
    let mut win = win.unwrap_or_else(|| new_window(&title));
    let mut menu = menu_among(app.group.is_some());
    let mut font = win.take_display_font();
    let mut font_size = win.display_size();
    let mut redraw = true;
    let mut asked = false;
    let mut pace = breengel::pace::Pace::default();
    let mut losses = libgfx::surface::losses();
    let mut menu_width = 0;
    let mut checked = false;
    let (mut sidebar, mut layers) = (false, false);
    let mut shape = Followed::default();
    let mut told = in_hand::Told::default();
    let window = win.id();
    let point = |shape| breengel::drag::pointer(window, shape).is_ok();
    // Readable while the window has an event, from the first session on.
    let mut events = None;
    loop {
        // The menu bar, and the rule under it, span the window.
        let window = app.logical_window();
        let width = window.w;
        if width != menu_width {
            menu.set_rect(Rect::new(0, 0, width, menu.height()));
            menu.layout(Theme::active());
            menu_width = width;
        }
        if app.sounds.on != checked { checked = app.sounds.on; menu.set_checked(SOUNDS, checked); }
        if let Some(group) = app.group.as_ref().filter(|group| group.shown != sidebar) { sidebar = group.shown; menu.set_checked(SIDEBAR, sidebar); }
        if app.layers.shown != layers { layers = app.layers.shown; menu.set_checked(layers::LAYERS, layers); }
        // Its menus stay inside the client however the window is sized.
        menu.set_area(window);
        if app.settle() | app.fill_sheet() | app.fill_tub() | app.follow_swaps() { app.tree_stale = true; invalidate(&mut app, &mut redraw, None); }
        // Nothing is taken in any more after the last copies were written (`all_kept`).
        if app.quit { break; }
        // The drawing in front can be another one now, and so can what the tabs say.
        if let Some(part) = app.follow_tabs() { invalidate(&mut app, &mut redraw, Some(part)); }
        retitle(&mut title, app.title(), win.id(), libbreenix::window::set_title)
            .unwrap_or_else(|e| { eprintln!("Gus Kit title: {e}"); std::process::exit(1) });
        menu.set_enabled(HOST_SESSION, app.can_host()); menu.set_enabled(JOIN_SESSION, app.can_join());
        menu.set_enabled(UNDO, app.can_undo()); menu.set_enabled(REDO, app.redo_depth() > 0);
        // The view goes on, and the others' pointers stay on the drawing with it.
        let now = Instant::now();
        if app.go_on(now) {
            let part = app.follow_pointers(now, &mut font).into_iter().fold(union(part_of(app.layout.view), part_of(app.layout.zoom_control())), union);
            invalidate(&mut app, &mut redraw, Some(part));
            app.tree_stale = true;
        }
        if app.follow_layers(now) { let part = app.layers_damage(); if part.is_some() { invalidate(&mut app, &mut redraw, part); } }
        // What moves goes on to its next moment, unless nobody can see it.
        app.feel(now);
        let (mut shown, trouble) = match app.show() { Ok(parts) => (parts, None), Err(e) => (Vec::new(), Some(e)) };
        app.tree_stale |= !shown.is_empty();
        // The tool in the hand is where the pointer was last, and nothing in the window's tree. The desktop's own pointer comes
        // back before the frame without the tool, and goes after the first one with it.
        shown.extend(app.carry(now, menu.is_open(), told.wanted));
        if app.pointer_shows() { told.tell(false, point); }
        let (living, wobbles) = (!app.moving().is_empty(), app.wobbles(now).is_some());
        let behind = app.behind;
        let moves = (living || wobbles) && !app.living.away(now, || behind || win.hidden());
        let due = living && app.beating().due(now) || app.wobbles(now).is_some_and(|wait| wait.is_zero());
        let presentation_failed = if redraw || !shown.is_empty() || trouble.is_some() || moves && due {
            match trouble.map_or_else(|| present_frame(&mut win, &mut app, &menu, &mut font, font_size, redraw, shown), Err) {
                Ok(()) => { pace.worked(); if redraw { app.tree_stale = false; } app.start_file_io() }
                Err(e) => {
                    if pace.refused() { eprintln!("Gus Kit presentation refused: {e}"); }
                    app.start_over(win.pausing() || libgfx::surface::losses() != losses);
                    losses = libgfx::surface::losses();
                    pace.wait();
                    true
                }
            }
        } else { false };
        if !app.pointer_shows() && !presentation_failed { told.tell(true, point); }
        // After the frame, which so waits for no sound.
        app.hear();
        if redraw && !presentation_failed { app.said.clone_from(&app.message); }
        redraw = presentation_failed;
        app.damage = None;
        let mut pointer_motion = false;
        let mut reload_font = false;
        let mut resize = None;
        let connected = app.has_sockets();
        // A folder being read or made, a file being read or saved, or a sheet with pictures to draw wakes
        // the loop soon to show it.
        let working = app.file_busy() || app.reads_again() || app.pictures.own.working() || app.tub.working() || app.hold.rack.working() || app.sheet.as_ref().is_some_and(|sheet| !app.pictures.ready(sheet.picture_size(app.layout.scale))) || app.picker.as_ref().is_some_and(|picker| picker.loading() || app.picking.glimpses.working());
        let wait = Duration::from_millis(if working { 16 } else { 100 });
        let now = Instant::now();
        // The first frame with something that moves has drawn it by now.
        let next = (living && moves || !app.moving().is_empty() && !app.living.is_away()).then(|| app.beating().wake(now));
        let wobble = app.wobbles(now).into_iter().chain(app.slosh.wake(now)).min().filter(|_| !app.living.is_away());
        let behind = app.screen.is_behind().then_some(Duration::ZERO);
        let wait = app.cursors.wake(now).into_iter().chain(next).chain(wobble).chain(behind).chain(app.layers.wake(now)).chain(app.go_wake(now)).chain(app.hold.wake(now)).fold(wait, Duration::min);
        let wait_ns = wait.as_nanos() as u64;
        // One wait for this window's events, the session's sockets, and the next thing due.
        let mut waits = connected.then(|| {
            let events = events.get_or_insert_with(|| win.event_fd().unwrap_or_else(|e| { eprintln!("Gus Kit events: {e}"); std::process::exit(1) })).fd();
            app.waits(events)
        });
        let mut dispatch = |delivered: &breengel::Delivered| {
            // What comes after the last copies were written is on none of them.
            if app.quit { return Handled::NoChange; }
            pointer_motion |= matches!(delivered.event, Event::MouseMove { .. });
            match delivered.event {
                Event::FocusLost => app.behind = true,
                Event::FocusGained => { app.behind = false; app.update.comes_to_front(); }
                Event::ResizeRequested { width, height } => { resize = Some((width, height)); app.damage = None; redraw = true; return Handled::Redraw; }
                Event::Resized { width, height } => {
                    app.resize_view(width, height);
                    app.damage = None; redraw = true; return Handled::Redraw;
                }
                _ => {}
            }
            if matches!(delivered.event, Event::FontChanged) { reload_font = true; app.controls = None; app.damage = None; redraw = true; return Handled::Redraw; }
            let of_pointer = matches!(delivered.event, Event::MouseMove { .. } | Event::MouseButton { button: breengel::buttons::LEFT, .. } | Event::PointerLeave { .. });
            libbui::pointer::take();
            let mut handled = deliver(&mut app, &mut menu, delivered, &mut redraw);
            // On a Mac a key's text comes with the key alone, and here it is read where Breenix sends it again.
            if let Event::KeyPress { text, modifiers, .. } = &delivered.event {
                if cfg!(target_os = "macos") && !modifiers.ctrl && !modifiers.logo && !text.is_empty() && !text.chars().all(char::is_control) {
                    let typed = breengel::Delivered { event: Event::Text { text: text.clone() }, ..delivered.clone() };
                    if deliver(&mut app, &mut menu, &typed, &mut redraw) == Handled::Redraw { handled = Handled::Redraw; }
                }
            }
            asked |= matches!(delivered.event, Event::CloseRequested);
            shape.after(of_pointer, || {
                let still = breengel::Delivered { event: Event::MouseMove { x: app.pointed.0, y: app.pointed.1 }, ..delivered.clone() };
                deliver(&mut app, &mut menu, &still, &mut redraw);
            });
            if redraw { Handled::Redraw } else { handled }
        };
        let result = match &mut waits { Some(waits) => win.wait_dispatch_or(wait_ns, waits, &mut dispatch), None => win.wait_dispatch(wait_ns, &mut dispatch) };
        let count=result.unwrap_or_else(|e| { if matches!(e, libbreenix::error::Error::Os(libbreenix::errno::Errno::ETIMEDOUT)) { 0 } else { eprintln!("Gus Kit dispatch: {e}"); std::process::exit(1) } });
        if app.quit { break; }
        // The user was asked about unsaved work, and goes on.
        if asked && !app.covered() && !app.file_busy() { asked = false; win.stay(); }
        if let Some(shape) = shape.news() { told.wanted = shape; if app.pointer_shows() { told.tell(false, point); } }
        if let Some(delay_ms) = app.panel.tooltip.wake() { win.timer(TIP, delay_ms, 0); }
        if let Some(delay_ms) = app.sheet.as_mut().and_then(Sheet::wake) { win.timer(CARDS, delay_ms, 0); }
        if let Some(delay_ms) = app.layers.tooltip.wake() { win.timer(layers::TIP, delay_ms, 0); }
        if let Some(delay_ms) = app.layers.scroll.wake() { win.timer(layers::BAR, delay_ms, 0); }
        if let Some(delay_ms) = app.group.as_mut().and_then(|group| group.bar.scroll.wake()) { win.timer(PEOPLE, delay_ms, 0); }
        if let Some((width, height)) = resize {
            match win.apply_resize(width, height) {
                Ok(()) => app.resize_view(width, height),
                Err(e) => eprintln!("Gus Kit resize refused: {width}x{height}: {e}"),
            }
        }
        if reload_font {
            win.put_display_font(font.take());
            font = win.take_display_font();
            font_size = win.display_size();
            // The menus and an open dialog or picker measured their text in the old font.
            menu_width = 0;
            let (width, height) = app.window;
            app.resize_view(width, height);
        }
        // The others' turn, once what this user draws and points at can leave with it.
        let now = Instant::now();
        if app.group.is_some() && app.looked.is_none_or(|at| now.duration_since(at) >= LOOKS) { (app.hidden, app.looked) = (win.hidden(), Some(now)); }
        app.tell(now, app.pointed, menu.is_open());
        let sight = app.sight();
        let said = app.session.as_mut().map(|session| { session.core.look(sight); session.core.model.status.clone() });
        app.attend(now);
        app.converse(now);
        if app.mind_the_rest(now) | app.end_visits(now) { app.bring_up(); invalidate(&mut app, &mut redraw, None); }
        if let Some(joining) = &mut app.joining {
            let status = joining.status.clone();
            joining.session.poll(0);
            if app.join_on(Instant::now()) { invalidate(&mut app, &mut redraw, None); }
            else if app.joining.as_ref().is_some_and(|j| j.status != status) { let part = app.content_damage(); invalidate(&mut app, &mut redraw, Some(part)); }
        }
        if app.mind_update(now) { invalidate(&mut app, &mut redraw, None); }
        if app.follow_people() { let part = app.people_damage(); if part.is_some() { invalidate(&mut app, &mut redraw, part); } }
        let mut session_changed = false;
        let mut ended = false;
        if let Some(session)=&mut app.session {
            session.poll(0);
            session_changed = session.news();
            ended = session_changed && session.core.model.state == "disconnected";
            if said.is_some_and(|said| said != session.core.model.status) { app.message.clear(); }
        }
        session_changed |= app.take_refused();
        // The last state of a drawing that somebody else hosted.
        if ended { app.keep(); }
        if session_changed {
            app.bring_up();
            let delta = if menu.is_open() || app.covered() { None }
                else { Some(app.content_damage()) };
            invalidate(&mut app,&mut redraw,delta);
        }
        app.tree_stale |= redraw;
        if let Some(delta) = app.follow(Instant::now(), &mut font) { invalidate(&mut app, &mut redraw, Some(delta)); }
        // MAP_TREE is passive. Its attach probe needs a freshly sealed tree
        // page, which is published with a pixel commit, even on idle motion.
        if pointer_motion && win.tree_reader_count() != 0 && !redraw {
            invalidate(&mut app,&mut redraw,Some(Clip::new(0,0,1,1)));
        }
        if count != 0 && !redraw { let _ = win.commit_no_change(); }
    }
    end(app, win);
}
/// The end of Gus Kit with its window. All that was drawn is written once it returns.
fn end(mut app: App, window: impl Sized) {
    // What came until now is on a drawing that others had open, too, and in its copy. What this user did on another's that its
    // owner did not answer becomes a drawing of this user's.
    for i in 0..app.tabs.pages.len() { app.leave_page(i); app.keep_at(i); }
    if let Some(group) = &mut app.group { group.lines.finish(); }
    // The user knows of what is lost here.
    if let Err(lost) = app.keeper.finish() { eprintln!("Gus Kit: {}", lost.why); }
    app.close_book();
    app.tub.finish();
    // A new Gus Kit waits for the end of this one, which so has let go of everything before.
    let new = app.update.leave();
    drop((window, app));
    drop(new);
}

#[cfg(test)]
mod tests {
    use super::*;
    use asking::SAVED;
    use breengel::{Delivered, Modifiers};
    use canvas::Canvas;
    use libbui::widget::dialog::replace;

    /// The layout of the smallest client a first window gets.
    fn smallest(scale: u32) -> Layout { Layout::new(scale, dimensions::MIN_WIDTH * scale, dimensions::MIN_HEIGHT * scale) }

    /// The part of a drawing that these tests look at, from its middle on.
    const WIDE: i32 = 800;
    const HIGH: i32 = 424;
    pub trait Looks { fn seen(&self) -> Canvas; fn digest(&self) -> [u8; 32]; fn same(&self, other: &Self) -> bool; fn color(&self, x: usize, y: usize) -> [u8; 3]; }
    impl Looks for Drawing {
        fn seen(&self) -> Canvas { self.part(Area::new(0, 0, WIDE, HIGH)) }
        fn digest(&self) -> [u8; 32] { self.seen().digest() }
        fn same(&self, other: &Self) -> bool { self.seen().same(&other.seen()) }
        fn color(&self, x: usize, y: usize) -> [u8; 3] { self.seen().color(x, y) }
    }
    /// A drawing with those on it, and one with more of them.
    fn drawn(ops: Vec<DrawOp>) -> Drawing { with(&Drawing::default(), ops) }
    fn with(drawing: &Drawing, ops: Vec<DrawOp>) -> Drawing { let mut d = drawing.clone(); for op in &ops { d.act_alone(op); } d }
    /// The drawing as the window shows it, with what this user has in hand.
    fn in_window(app: &mut App) -> Drawing {
        let change = app.select.changes().map(|(thing, change)| DrawOp::Change { thing, change: change.clone() });
        let shown = if app.text.is_some() { app.picture() } else { app.whole().clone() };
        with(&shown, change.into_iter().collect())
    }
    /// What the pen draws through some points.
    pub fn pen(points: &[Point], color: [u8; 3]) -> Vec<DrawOp> { collab::stroke(0, 1, Style::Outline, canvas::textures::Paint { texture: 0, color }, points) }
    pub fn canvas_area_app(scale: u32) -> App {
        let mut app = App::new(smallest(scale), (4096, 4096));
        app.stage = Some((WIDE, HIGH));
        app.look_home();
        app
    }

    #[test]
    fn session_title_updates_the_registered_window_once_per_new_name() {
        for (name, file, previous, expected) in [
            (None, None, "Gus Kit", None),
            (None, Some("/home/gus/fish.gus"), "Gus Kit", Some("fish.gus")),
            (None, Some("/home/gus/a\u{1}b.gus"), "fish.gus", Some("a\u{fffd}b.gus")),
            (None, None, "fish.gus", Some("Gus Kit")),
            (Some("Host"), Some("/home/gus/fish.gus"), "fish.gus", Some("Gus Kit (Host)")),
            (Some("Peer"), None, "Gus Kit (Host)", Some("Gus Kit (Peer)")),
            (Some("Host"), None, "Gus Kit (Host)", None),
        ] {
            let mut title = previous.to_string();
            let mut requests = Vec::new();
            retitle(&mut title, window_title(name, file.map(Path::new)), 42, |id, bytes| {
                requests.push((id, bytes.to_vec()));
                Ok::<u64, ()>(0)
            }).unwrap();
            let wanted: Vec<_> = expected.into_iter().map(|s| (42, s.as_bytes().to_vec())).collect();
            assert_eq!(requests, wanted);
            assert_eq!(title, expected.unwrap_or(previous));
        }

        assert_eq!(window_title(Some(&"x".repeat(64)), None), format!("Gus Kit ({})", "x".repeat(54)));
        let unicode = window_title(Some(&"\u{1f3a8}".repeat(16)), None);
        assert_eq!(unicode, format!("Gus Kit ({})", "\u{1f3a8}".repeat(13)));
        assert!(unicode.len() <= libbreenix::window::abi::limits::MAX_TITLE);
    }

    #[test]
    fn every_look_keeps_the_palette_s_controls_apart_inside_it_and_the_picker_beside_it() {
        // Each control lies inside its container, clear of the others there, and inside the
        // visible client.
        fn apart_inside(parts: &[Rect], within: Rect, client: (i32, i32), what: &str) {
            for (i, a) in parts.iter().enumerate() {
                assert!(a.w > 0 && a.h > 0 && a.x >= within.x && a.y >= within.y && a.x + a.w <= within.x + within.w
                    && a.y + a.h <= within.y + within.h, "{what}: {a:?} outside {within:?}");
                assert!(a.x + a.w <= client.0 && a.y + a.h <= client.1, "{what}: {a:?} outside the visible client {client:?}");
                for b in &parts[i + 1..] {
                    assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{what}: {a:?} overlaps {b:?}");
                }
            }
        }
        // The smallest first window, and the narrower client a resize can leave.
        for (name, theme) in [("current", Theme::current()), ("fixture", Theme::fixture()), ("alt", Theme::alt())] {
            for (scale, (width, height)) in [1, 2].into_iter().flat_map(|s| [(s, (640, 600)), (s, (800, 600))]) {
                let what = format!("{name} at scale {scale} in {width}x{height}");
                let s = scale as i32;
                let (right, foot) = (width * s, height * s);
                let l = Layout::with_theme(scale, &theme, right as u32, foot as u32);
                let all = |l: Layout| {
                    let mut controls = vec![l.tools_header, l.sizes_header, l.colors_header, l.well, l.textures_header, l.texture_well];
                    controls.extend(l.tools); controls.extend(l.sizes); controls.push(l.slider); controls.extend(l.paints); controls.push(l.styles_header); controls.extend(l.styles);
                    controls
                };
                let controls = all(l);
                apart_inside(&controls, l.sidebar, (right, foot), &what);
                // A lower client shows fewer of them, and they are apart there, too.
                for height in [240, 320, 400, 480] { let low = Layout::with_theme(scale, &theme, right as u32, height * scale); apart_inside(&all(low), low.sidebar, (right, i32::MAX), &format!("{what}, {height} high")); }
                // The largest brush's disc fits its button, and the picker opens clear of the
                // palette's controls and the status line, inside the client, and each swatch is
                // a target there.
                let d = layout::LINES[2] * s;
                assert!(l.sizes.iter().all(|r| r.w >= d && r.h >= d));
                let side = l.sidebar;
                assert!(l.view.x >= side.x + side.w && (l.view.right(), l.view.bottom()) == (right, foot));
                // The two sides of the choice between color and texture are large enough for a finger, and have the panel's width.
                assert!(l.paints.iter().all(|r| r.h >= 24 * s && 2 * r.w >= l.well.w - 6 * s), "{what}: {:?}", l.paints);
                // The zoom's buttons are large enough for a child, beside the status line.
                assert!(l.zoom.iter().all(|r| r.w >= 32 * s && r.h >= 32 * s), "{what}: {:?}", l.zoom);
                apart_inside(&[&[l.status][..], &l.zoom].concat(), Rect::new(0, 0, right, foot), (right, foot), &what);
                assert!(controls.iter().all(|r| r.right() < l.popover.x), "{what}: {:?}", l.popover);
                assert!(l.popover.y >= l.status.y + l.status.h && l.popover.x + l.popover.w <= right
                    && l.popover.y + l.popover.h <= foot, "{what}: {:?}", l.popover);
                let mut parts = vec![l.hue, l.sv, l.preview, l.presets_label, l.recent_label];
                parts.extend(l.presets); parts.extend(l.recent);
                apart_inside(&parts, l.popover, (right, foot), &what);
                assert!(controls.iter().all(|r| r.right() < l.texture_popover.x), "{what}: {:?}", l.texture_popover);
                apart_inside(&l.textures, l.texture_popover, (right, foot), &what);
                assert!(controls.iter().all(|r| r.right() < l.letters_popover.x) && l.letters_popover.y >= l.status.y + l.status.h, "{what}: {:?}", l.letters_popover);
                apart_inside(&[&l.fonts[..], &l.letters].concat(), l.letters_popover, (right, foot), &what);
                apart_inside(&[l.letters_popover], Rect::new(0, 0, right, foot), (right, foot), &what);
                // Each of the 360 hues has a column of the bar the client shows, and a third of the
                // way along is green.
                let hues: std::collections::BTreeSet<u16> = (l.hue.x..(l.hue.x + l.hue.w).min(right)).map(|x| l.hue_at(x)).collect();
                assert_eq!((hues.len(), hues.first(), hues.last()), (360, Some(&0), Some(&359)), "{what}");
                assert_eq!(l.hue_at(l.hue.x + l.hue.w / 3), 120, "{what}: a third of the bar is green");
                // A client of 400 by 320 keeps the picker off the well (#4484).
                let least = Layout::with_theme(scale, &theme, 400 * scale, 320 * scale);
                let covered = least.popover.intersection(least.well);
                assert!(covered.w <= 0 || covered.h <= 0, "{name} at scale {scale}: {:?} covers {:?}", least.popover, least.well);
                // Too short a client for the full picker gets a shorter one, its parts apart too.
                let foot = l.view.y + l.popover.h - s;
                let short = Layout::with_theme(scale, &theme, right as u32, foot as u32);
                assert!(short.popover.h < l.popover.h, "{what}, shorter: {:?}", short.popover);
                let mut parts = vec![short.hue, short.sv, short.preview, short.presets_label, short.recent_label];
                parts.extend(short.presets); parts.extend(short.recent);
                apart_inside(&parts, short.popover, (right, foot), &format!("{what}, shorter"));
            }
        }
    }

    #[test]
    fn a_pull_is_play_and_leaves_the_drawing_and_its_undo_alone() {
        let mut app = canvas_area_app(1);
        let (l, mut pointer) = (app.layout, Pointer::new());
        app.put(collab::stroke(4, 1, Style::Filled, canvas::textures::Paint { texture: 10, color: [60, 200, 70] }, &[(100, 100), (150, 100)]));
        let (digest, undo, at) = (app.canvas().digest(), app.undo_depth(), |x: i32, y: i32| (l.view.x + x, l.view.y + y));
        pointer.key(&mut app, 35, "h", Modifiers::default());
        assert_eq!(app.tool, PULL);
        let mut now = Instant::now();
        let mut frame = |app: &mut App| { now += std::time::Duration::from_millis(16); app.feel(now); app.wobble(now) };
        pointer.button(&mut app, true, at(130, 100));
        frame(&mut app);
        pointer.move_to(&mut app, at(260, 120));
        let moved = (0..20).filter_map(|_| frame(&mut app)).last().expect("the window shows the piece pulled");
        assert!(moved.x + moved.w > at(250, 0).0 && moved.x <= at(60, 0).0, "{moved:?}");
        // Past the window's edge the hand goes on along that.
        pointer.move_to(&mut app, (-500, 90_000));
        assert_eq!(app.jiggle.held, Some(((130, 100), (0, l.view.h - 1))));
        pointer.button(&mut app, false, at(260, 120));
        assert_eq!(app.jiggle.held, None);
        let frames = (0..600).take_while(|_| { frame(&mut app); app.jiggle.busy() }).count();
        assert!((20..600).contains(&frames), "{frames} frames");
        // A press beside the piece gives a splash, and nothing else.
        pointer.click(&mut app, at(300, 300));
        pointer.button(&mut app, true, at(300, 300));
        assert!(frame(&mut app).is_some() && app.jiggle.busy());
        pointer.button(&mut app, false, at(300, 300));
        assert!((0..60).any(|_| { frame(&mut app); !app.jiggle.busy() }));
        assert_eq!((app.canvas().digest(), app.undo_depth(), app.stroke.is_none()), (digest, undo, true));
    }

    /// The window's pointer events, as main's loop delivers them.
    pub struct Pointer { menu: MenuBar, redraw: bool, now_ms: u64 }
    impl Pointer {
        pub fn new() -> Self { Self { menu: menu(), redraw: false, now_ms: 1000 } }
        pub fn send(&mut self, app: &mut App, event: Event) -> Handled {
            app.damage = None;
            self.redraw = false;
            self.now_ms += 10;
            deliver(app, &mut self.menu, &Delivered { serial: 1, time_ns: self.now_ms * 1_000_000, clicks: 1, modifiers: breengel::Modifiers::default(), num_lock: false, event }, &mut self.redraw)
        }
        pub fn button(&mut self, app: &mut App, pressed: bool, (x, y): (i32, i32)) { self.send(app, Event::MouseButton { button: breengel::buttons::LEFT, pressed, x, y }); }
        pub fn click(&mut self, app: &mut App, at: (i32, i32)) { for pressed in [true, false] { self.button(app, pressed, at); } }
        /// A key as bwm sends it: its press, and the text it types.
        pub fn key(&mut self, app: &mut App, keycode: u32, text: &str, modifiers: Modifiers) {
            self.send(app, Event::KeyPress { ascii: text.bytes().next().unwrap_or(0), keycode, modifiers, text: text.into(), repeat: false });
            if !text.is_empty() { self.send(app, Event::Text { text: text.into() }); }
        }
        pub fn move_to(&mut self, app: &mut App, (x, y): (i32, i32)) -> Handled { self.send(app, Event::MouseMove { x, y }) }
    }
    fn centre(r: Rect) -> (i32, i32) { (r.x + r.w / 2, r.y + r.h / 2) }

    #[test]
    fn a_press_outside_the_colour_popover_only_closes_it() {
        let mut app = canvas_area_app(2);
        let (l, mut pointer) = (app.layout, Pointer::new());
        pointer.click(&mut app, centre(l.hue));
        assert_eq!(app.hue, 0, "the closed popover takes no press");
        app.stroke = None;
        let session = libbui::widget::Widget::tree_nodes(&pointer.menu, "m", None, Rect::new(0, 0, 4096, 4096), Theme::active())
            .into_iter().find(|n| n.key == "m/1").unwrap().bounds.map(|v| v as i32 * l.scale);
        let digest = app.canvas().digest();
        for (what, at) in [("a tool", centre(l.tools[1])), ("the well", centre(l.well)), ("the menu bar", (session[0] + session[2] / 2, session[1] + session[3] / 2)),
            ("the image", (l.popover.right() + 60, l.view.y + 39))] {
            pointer.click(&mut app, centre(l.well));
            assert!(app.panel.is_open(), "the well opens it");
            pointer.click(&mut app, centre(l.presets[5]));
            assert!(app.panel.is_open() && app.color() == node::preset(5), "a swatch is chosen inside it");
            pointer.click(&mut app, at);
            assert!(!app.panel.is_open(), "{what}: a press outside closes it");
            assert_eq!((app.tool, pointer.menu.is_open(), app.canvas().digest()), (0, false, digest), "{what}: and does nothing else");
        }
        pointer.click(&mut app, centre(l.tools[1]));
        assert_eq!(app.tool, 1, "the next press acts");
    }

    #[test]
    fn the_hue_and_the_shade_follow_a_drag_until_its_release() {
        let mut app = canvas_area_app(2);
        let (l, mut pointer) = (app.layout, Pointer::new());
        pointer.click(&mut app, centre(l.well));
        let (y, green) = (centre(l.hue).1, l.hue.x + l.hue.w / 3);
        pointer.button(&mut app, true, (l.hue.x, y));
        assert_eq!(app.hue, 0);
        assert_eq!(pointer.move_to(&mut app, (green, y)), Handled::Redraw);
        assert_eq!(app.hue, 120);
        let popover = l.popover;
        assert!(app.damage.is_some_and(|d| d.x <= popover.x && d.x + d.w >= popover.right() && d.y <= popover.y && d.y + d.h >= popover.bottom()), "{:?}", app.damage);
        // Off the bar and past the window's edge the drag goes on, at the nearest hue.
        for (at, hue) in [((green, l.sv.bottom()), 120), ((9000, y), 359), ((-50, -50), 0), ((green, y), 120)] {
            pointer.move_to(&mut app, at);
            assert_eq!((app.hue, app.panel.is_open()), (hue, true), "{at:?}");
        }
        pointer.button(&mut app, false, (green, y));
        pointer.move_to(&mut app, (l.hue.x, y));
        assert_eq!(app.hue, 120, "the release ends the drag");
        pointer.button(&mut app, true, centre(l.sv));
        pointer.move_to(&mut app, (l.sv.right() + 500, l.sv.y - 500));
        pointer.button(&mut app, false, (l.sv.right() + 500, l.sv.y - 500));
        assert_eq!((app.color(), app.panel.is_open()), (node::hsv_to_rgb(120, 254, 254), true), "the square's corner");
    }

    /// An app with the fonts of the Breenix that this is checked out in and the Text tool chosen.
    pub fn writing_app() -> (App, Pointer) {
        let mut app = canvas_area_app(1);
        app.faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        let mut pointer = Pointer::new();
        pointer.key(&mut app, 20, "t", Modifiers::default());
        assert_eq!((app.tool, app.faces.list().len()), (TEXT, app.layout.fonts.len()));
        (app, pointer)
    }
    #[test]
    fn a_text_in_a_session_shows_while_one_looks_at_ones_own_work() {
        let (mut app, mut pointer) = writing_app();
        app.share(Some("Sam"));
        app.layers.veil = Some(std::sync::Arc::new(scene::tree::Veil::new(libcollab::wire::By::Made, &[b"Sam".to_vec()])));
        let at = (app.layout.view.x + 200, app.layout.view.y + 200);
        pointer.click(&mut app, at);
        pointer.key(&mut app, 48, "b", Modifiers::default());
        assert!(app.layers.veil.is_some() && app.picture().used().is_some());
        app.place_all();
        assert!(app.text.is_none() && app.picture().used().is_some());
    }
    #[test]
    fn a_text_shows_as_it_will_be_drawn_and_one_undo_takes_it_back() {
        let (mut app, mut pointer) = writing_app();
        let l = app.layout;
        let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        let blank = app.canvas().digest();
        pointer.click(&mut app, at(40, 60));
        // The letters are tools' keys too, and 2 is a size's.
        for (key, text) in [(48, "b"), (18, "e"), (3, "2"), (28, "\r"), (38, "l"), (38, "l")] { pointer.key(&mut app, key, text, Modifiers::default()); }
        assert_eq!((app.tool, app.widths[TEXT], app.text.as_ref().unwrap().text().as_str()), (TEXT, 1, "be2\nll"));
        // Up from the end of the second line, and a letter there.
        pointer.key(&mut app, 103, "", Modifiers::default());
        pointer.key(&mut app, 45, "x", Modifiers::default());
        let written = app.text.as_ref().unwrap().text();
        assert!(written.ends_with("\nll") && written.find('x').is_some_and(|i| i < 4), "{written:?}");
        pointer.key(&mut app, 44, "z", Modifiers { logo: true, ..Modifiers::default() });
        assert_eq!(app.text.as_ref().unwrap().text(), "be2\nll");
        // Every font and size, and lava: still a picture of its own beside the drawing.
        pointer.click(&mut app, centre(l.letters_well));
        for i in 0..l.fonts.len() {
            let before = app.picture().digest();
            pointer.click(&mut app, centre(l.fonts[i]));
            assert!(app.font == i && (i == 0 || app.picture().digest() != before), "font {i}");
        }
        pointer.click(&mut app, centre(l.letters[5]));
        app.choose(Choice::Texture(9));
        assert_eq!((app.letters, app.canvas().digest()), (5, blank));
        // It goes with the pointer, and stays on the image when its edge does not.
        pointer.click(&mut app, at(400, 400));
        let from = app.text.as_ref().unwrap().frame(text::PAD);
        pointer.button(&mut app, true, at(60, 70));
        pointer.move_to(&mut app, at(90, 75));
        pointer.button(&mut app, false, at(90, 75));
        let to = app.text.as_ref().unwrap().frame(text::PAD);
        assert_eq!((to.x - from.x, to.y - from.y), (30, 5));
        let shown = app.picture();
        assert!(shown.moves() && app.canvas().digest() == blank);
        // A click beside it places it, and starts no other one.
        let far = at(600, 400);
        pointer.click(&mut app, far);
        assert!(app.text.is_none() && app.canvas().same(&shown));
        pointer.key(&mut app, 44, "z", Modifiers { logo: true, ..Modifiers::default() });
        assert_eq!((app.canvas().digest(), app.undo_depth()), (blank, 0));
        // Escape gives one up; another tool places it, and has the keyboard again.
        pointer.click(&mut app, at(40, 60));
        pointer.key(&mut app, 48, "b", Modifiers::default());
        pointer.key(&mut app, 1, "\x1b", Modifiers::default());
        assert!(app.text.is_none() && app.canvas().digest() == blank);
        pointer.click(&mut app, at(40, 60));
        pointer.key(&mut app, 48, "b", Modifiers::default());
        pointer.click(&mut app, centre(l.tools[0]));
        assert!(app.text.is_none() && app.canvas().digest() != blank);
        pointer.key(&mut app, 48, "b", Modifiers::default());
        assert_eq!(app.tool, 1);
    }
    /// Carry what `from` has to say to `to`, whose connection `from` is.
    pub(super) fn carry(from: &mut collab::Core, conn: u32, to: &mut collab::Core, back: u32) {
        use libcollab::queue::{SendError, Transport};
        struct Wire<'a>(&'a mut collab::Core, u32);
        impl Transport for Wire<'_> {
            type Error = ();
            fn send(&mut self, _: u32, bytes: &[u8]) -> Result<usize, SendError<()>> { self.0.receive(self.1, bytes); Ok(bytes.len()) }
        }
        while from.pending(conn) { from.flush(conn, &mut Wire(to, back)); }
    }
    /// In somebody else's session a text is the host's to put in its place. What is saved before the
    /// host's answer has it, and so has the drawing of a session that ends before one.
    #[test]
    fn a_text_that_the_host_has_not_answered_is_saved_and_outlives_the_session() {
        let dir = std::env::temp_dir().join(format!("guskit-unanswered-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mut app, mut pointer) = writing_app();
        let l = app.layout;
        let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        let mut host = collab::Core::host("Father", Drawing::default());
        host.connect(7);
        app.session = Some(collab::session_fixture(collab::Core::join("Child")));
        let sync = |app: &mut App, host: &mut collab::Core| for _ in 0..3 {
            let core = &mut app.session.as_mut().unwrap().core;
            carry(core, 1, host, 7);
            carry(host, 7, core, 1);
        };
        sync(&mut app, &mut host);
        assert!(!app.dirty());
        let write = |app: &mut App, pointer: &mut Pointer, y: i32| {
            pointer.click(app, at(40, y));
            for (key, text) in [(35, "h"), (23, "i")] { pointer.key(app, key, text, Modifiers::default()); }
            app.picture().digest()
        };
        let saved = |app: &mut App, name: &str| {
            app.start_file_io();
            while app.file_busy() { app.settle(); std::thread::yield_now(); }
            let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(dir.join(name)).run() else { panic!("{name}: {}", app.status()) };
            image.digest()
        };
        let first = write(&mut app, &mut pointer, 60);
        app.file = Some(dir.join("a.gus"));
        pointer.key(&mut app, 31, "s", Modifiers { logo: true, ..Modifiers::default() });
        assert_eq!((saved(&mut app, "a.gus"), app.dirty()), (first, false));
        sync(&mut app, &mut host);
        assert_eq!((app.canvas().digest(), host.model.canvas.digest(), app.dirty()), (first, first, false));

        // A close, which asks nothing about another's drawing, places one, and the end of the session leaves it there.
        let second = write(&mut app, &mut pointer, 160);
        app.request_quit();
        assert!(std::mem::take(&mut app.quit) && app.confirm.is_none() && app.text.is_none());
        app.session.as_mut().unwrap().core.closed(1, "disconnected");
        assert_eq!(app.canvas().digest(), second);
        // What it left is this user's own, to write on and to save.
        pointer.click(&mut app, at(40, 260));
        pointer.key(&mut app, 35, "h", Modifiers::default());
        let third = app.picture().digest();
        pointer.key(&mut app, 31, "s", Modifiers { logo: true, ..Modifiers::default() });
        assert_eq!((saved(&mut app, "a.gus"), third != second), (third, true));
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// What cannot be drawn stays where it can be made smaller, and nothing goes on without it.
    #[test]
    fn a_text_that_is_too_much_stops_what_would_leave_it_behind() {
        let (mut app, _) = writing_app();
        (app.font, app.letters) = (6, 7);
        let mut text = Text::new((0, 0), 3000, &app.faces, app.font, app.letters).unwrap();
        text.type_in(&"MW@g&".repeat(100), &app.faces);
        assert!(text.ops(app.paint(), text::SENT, app.canvas()).is_err());
        app.text = Some(text);
        for action in [SAVE, QUIT, NEW, SAVE_AS] {
            app.message.clear();
            app.action(action);
            assert!(app.text.is_some() && !app.quit && !app.file_busy() && app.picker.is_none() && app.status().contains("too much text"), "{action}: {}", app.status());
        }
        app.request_quit();
        app.choose(Choice::Tool(1));
        assert!(app.text.is_some() && !app.quit && app.tool == TEXT);
    }
    /// A long text goes to a drawing in parts. With room for the first ones alone it stays in hand, and what was asked for
    /// waits. A guest whose host has no room any more has it in hand again.
    #[test]
    fn a_text_has_room_for_all_of_it_or_stays_in_hand() {
        let (mut app, _) = writing_app();
        (app.font, app.letters) = (6, 7);
        let mut text = Text::new((0, 0), 3000, &app.faces, app.font, app.letters).unwrap();
        text.type_in(&"MW@g&".repeat(20), &app.faces);
        let parts = text.ops(app.paint(), text::SENT, app.canvas()).unwrap();
        assert!(parts.len() > 2);
        let mut start = Drawing::default();
        start.act_alone(&figure(3, 1, Style::Filled, [200, 0, 0], &[(-900, -900), (4000, 4000)]));
        let hide = |on| DrawOp::Rows { gesture: 1, rows: [libcollab::wire::Id { peer: libcollab::wire::BEFORE, local: 1 }].into(), row: libcollab::wire::Row::Hide(on) };
        start.act_alone(&hide(true));
        // Strokes that take 48 MiB, but for so much as the first part does.
        let long = |points: usize| DrawOp::Stroke { gesture: 1, part: 0, tool: 0, look: collab::look(1, Style::Outline, canvas::textures::Paint::plain([0; 3])), points: (0..points as i32).map(|i| (i % 2, 5)).collect() };
        let room = letters::sent(&parts[..1]) + 4000;
        let left = (48 << 20) - room;
        for _ in 0..left / 800_160 { start.act_alone(&long(100_000)); }
        start.act_alone(&long(left % 800_160 / 8));
        let after = |ops: &[DrawOp]| { let mut new = start.clone(); for op in ops { new.act_alone(op); } new };
        assert!(!after(&parts[..1]).outgrows(&start, scene::BEGINS) && after(&parts).outgrows(&start, scene::BEGINS));

        app.history = History::new(start.clone());
        app.text = Some(text);
        for action in [SAVE, QUIT, NEW] {
            app.message.clear();
            app.action(action);
            assert!(app.text.is_some() && !app.quit && app.picker.is_none() && app.status() == layers::FULL && app.whole().state() == start.state(), "{action}: {}", app.status());
        }
        // A guest hears the same at once, and after somebody else was faster gets it back.
        let mut host = collab::Core::host("Father", after(&[DrawOp::Change { thing: libcollab::wire::Id { peer: libcollab::wire::BEFORE, local: 3 }, change: Change::Remove }]));
        host.connect(7);
        app.session = Some(collab::session_fixture(collab::Core::join("Child")));
        let sync = |app: &mut App, host: &mut collab::Core| for _ in 0..3 {
            let core = &mut app.session.as_mut().unwrap().core;
            carry(core, 1, host, 7);
            carry(host, 7, core, 1);
        };
        sync(&mut app, &mut host);
        let before = host.model.canvas.state();
        let DrawOp::Stroke { points, .. } = long((800_160 + room / 2) / 8) else { unreachable!() };
        assert!(host.submit_stroke(collab::stroke(0, 1, Style::Outline, canvas::textures::Paint::plain([0; 3]), &points)));
        assert!(app.place_all() && app.text.is_none());
        sync(&mut app, &mut host);
        assert!(app.take_refused() && app.text.is_some() && app.status() == layers::FULL && app.tool == TEXT);
        assert!(!app.place_all() && app.text.is_some());
        host.submit(DrawOp::Undo);
        sync(&mut app, &mut host);
        assert!(host.model.canvas.state() == before && app.place_all() && app.status() != layers::FULL);
        sync(&mut app, &mut host);
        assert!(!app.take_refused() && app.text.is_none() && app.sent.is_none());
        assert!(host.model.canvas.count() == app.canvas().count() && host.model.canvas.state() == app.canvas().state() && host.model.canvas.state() != before);
    }
    /// An app with the Polygon tool in a red pen five pixels wide, and three corners clicked, the pointer
    /// at a fourth place.
    fn polygon_app() -> (App, Pointer, impl Fn(i32, i32) -> (i32, i32)) {
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        let l = app.layout;
        let at = move |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        pointer.key(&mut app, 34, "g", Modifiers::default());
        (app.widths[POLYGON], app.selected_color) = (5, Some([200, 30, 60]));
        for (x, y) in [(50, 50), (150, 60), (120, 140)] { pointer.move_to(&mut app, at(x, y)); pointer.click(&mut app, at(x, y)); }
        pointer.move_to(&mut app, at(60, 120));
        (app, pointer, at)
    }
    fn polygon(app: &App, corners: &[Point]) -> Drawing { drawn(collab::stroke(POLYGON, 5, Style::Outline, app.paint(), corners)) }
    #[test]
    fn a_polygon_grows_by_clicks_and_closes_by_its_first_corner_a_double_click_or_return() {
        const THREE: [Point; 3] = [(50, 50), (150, 60), (120, 140)];
        const FOUR: [Point; 4] = [(50, 50), (150, 60), (120, 140), (60, 120)];
        for way in 0..4 {
            let (mut app, mut pointer, at) = polygon_app();
            let open = app.polygon.as_ref().unwrap();
            assert_eq!((open.corners(), open.points(), open.closes(), app.undo_depth()), (&THREE[..], &FOUR[..], false, 0));
            match way {
                0 => {
                    pointer.move_to(&mut app, at(55, 53));
                    assert!(app.polygon.as_ref().unwrap().closes());
                    pointer.click(&mut app, at(55, 53));
                }
                1 => for _ in 0..2 { pointer.click(&mut app, at(60, 120)); },
                2 => pointer.key(&mut app, 28, "", Modifiers::default()),
                // Taken back one by one, by Backspace or Undo, it is gone, and so is its hint.
                _ => {
                    for (left, key, text, ctrl) in [(2, 44, "z", true), (1, 14, "", false)] {
                        pointer.key(&mut app, key, text, Modifiers { ctrl, ..Modifiers::default() });
                        assert_eq!(app.polygon.as_ref().unwrap().corners(), &THREE[..left]);
                    }
                    pointer.key(&mut app, 14, "", Modifiers::default());
                }
            }
            let shown = match way { 0 | 2 => polygon(&app, &THREE), 1 => polygon(&app, &FOUR), _ => Drawing::default() };
            assert!(app.polygon.is_none() && app.canvas().same(&shown) && app.message.is_empty(), "way {way}");
            assert_eq!(app.undo_depth(), usize::from(way < 3), "way {way}");
        }
    }
    /// A window with those on its drawing and the arrow chosen, and where the window shows a pixel of the image.
    fn select_app(ops: Vec<DrawOp>) -> (App, Pointer, impl Fn(i32, i32) -> (i32, i32)) {
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        for op in ops { app.put(vec![op]); }
        let l = app.layout;
        pointer.key(&mut app, 47, "v", Modifiers::default());
        assert_eq!(app.tool, SELECT);
        (app, pointer, move |x: i32, y: i32| (l.view.x + x, l.view.y + y))
    }
    pub(super) fn drag(app: &mut App, pointer: &mut Pointer, from: (i32, i32), to: (i32, i32)) {
        pointer.move_to(app, from);
        pointer.button(app, true, from);
        for i in 1..=4 { pointer.move_to(app, (from.0 + (to.0 - from.0) * i / 4, from.1 + (to.1 - from.1) * i / 4)); }
        pointer.button(app, false, to);
    }
    fn figure(tool: usize, width: i32, style: Style, color: [u8; 3], points: &[Point]) -> DrawOp { collab::stroke(tool, width, style, canvas::textures::Paint { texture: 0, color }, points).remove(0) }
    fn chosen_place(app: &App) -> [i32; 4] { let a = app.shown(app.selected().unwrap()).unwrap().place(); [a.x, a.y, a.w, a.h] }
    #[test]
    fn a_shape_is_moved_and_resized_by_every_part_of_it_and_each_drag_is_one_undo() {
        let red = figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (199, 179)]);
        let line = figure(2, 5, Style::Outline, [20, 20, 220], &[(150, 60), (150, 240)]);
        let (mut app, mut pointer, at) = select_app(vec![red, line]);
        let (depth, before) = (app.undo_depth(), app.canvas().clone());
        // The outline, by the side or the corner that is nearest, before anything is selected; then handles, whose
        // opposite sides stay; and the inside, which moves it.
        for (from, to, place) in [
            ((199, 140), (219, 150), [100, 100, 120, 80]), ((100, 100), (90, 85), [90, 85, 110, 95]), ((120, 140), (140, 170), [120, 130, 100, 80]),
        ] {
            let (from, to) = (at(from.0, from.1), at(to.0, to.1));
            drag(&mut app, &mut pointer, from, to);
            assert_eq!((chosen_place(&app), app.undo_depth()), (place, depth + 1));
            assert!(app.select.hold.is_none() && app.hands.is_empty());
            // The line stays over it, and what it lay on shows again.
            assert_eq!(app.canvas().color(150, 140), [20, 20, 220]);
            app.action(UNDO);
            assert!(app.canvas().same(&before) && chosen_place(&app) == [100, 100, 100, 80]);
        }
        // It still moves by a place where the line lies over it, and a press there that moves nothing takes the line.
        drag(&mut app, &mut pointer, at(150, 140), at(160, 140));
        assert_eq!(chosen_place(&app), [110, 100, 100, 80]);
        app.action(UNDO);
        pointer.click(&mut app, at(150, 140));
        assert_eq!((chosen_place(&app), app.undo_depth()), ([150, 60, 1, 181], depth));
        pointer.click(&mut app, at(120, 140));
        // Its box has a handle at each corner and side.
        let handles = |app: &App| { let (thing, f) = app.in_frame().unwrap(); select::handles(thing, f, 1, app.select.sets) };
        assert_eq!(handles(&app).len(), 8);
        for ((x, y), grip) in handles(&app) {
            let select::Grip::Pull(gx, gy) = grip else { panic!() };
            drag(&mut app, &mut pointer, (x, y), (x + 30 * gx + 7, y + 20 * gy + 9));
            let [_, _, w, h] = chosen_place(&app);
            assert_eq!((w, h), (100 + if gx == 0 { 0 } else { 30 + 7 * gx }, 80 + if gy == 0 { 0 } else { 20 + 9 * gy }), "{grip:?}");
            app.action(UNDO);
            // With Shift it keeps its proportions.
            pointer.send(&mut app, Event::KeyPress { ascii: 0, keycode: 42, modifiers: Modifiers { shift: true, ..Modifiers::default() }, text: String::new(), repeat: false });
            drag(&mut app, &mut pointer, (x, y), (x + 50 * gx, y + 40 * gy));
            assert_eq!(chosen_place(&app)[2..], [150, 120], "{grip:?}");
            pointer.send(&mut app, Event::KeyRelease { keycode: 42, modifiers: Modifiers::default() });
            app.action(UNDO);
        }
        // Escape in the middle of a drag puts it back, and the rest of the drag does nothing.
        pointer.button(&mut app, true, at(120, 140));
        pointer.move_to(&mut app, at(160, 160));
        assert!(!app.hands.is_empty() && !in_window(&mut app).same(&before));
        pointer.key(&mut app, 1, "", Modifiers::default());
        assert!(app.hands.is_empty() && in_window(&mut app).same(&before) && app.selected().is_some());
        pointer.move_to(&mut app, at(170, 170));
        pointer.button(&mut app, false, at(170, 170));
        assert!(app.canvas().same(&before) && app.undo_depth() == depth);
        // An arrow key goes on until its release, in one step of undo, and Shift makes it a longer one.
        for _ in 0..5 { pointer.key(&mut app, 106, "", Modifiers::default()); }
        assert_eq!((chosen_place(&app), app.undo_depth()), ([105, 100, 100, 80], depth));
        pointer.send(&mut app, Event::KeyRelease { keycode: 106, modifiers: Modifiers::default() });
        assert_eq!((chosen_place(&app), app.undo_depth()), ([105, 100, 100, 80], depth + 1));
        app.action(UNDO);
        // A press on nothing lets go of it, and Delete takes the next one off.
        pointer.click(&mut app, at(400, 300));
        assert!(app.selected().is_none() && app.canvas().same(&before));
        pointer.click(&mut app, at(150, 80));
        assert_eq!(chosen_place(&app), [150, 60, 1, 181]);
        pointer.key(&mut app, 111, "", Modifiers::default());
        assert!(app.selected().is_none() && !app.canvas().same(&before));
        app.action(UNDO);
        assert!(app.canvas().same(&before));
        // Another tool lets go of it too, and paints.
        pointer.click(&mut app, at(120, 140));
        pointer.key(&mut app, 25, "p", Modifiers::default());
        assert!(app.selected().is_none() && app.marks_bounds().is_none());
    }
    /// A shape that went behind a larger one is on the drawing, though no pixel shows it: without it, there is something
    /// to save, and the file that is saved then does not have it.
    #[test]
    fn a_hidden_shape_that_is_removed_is_something_to_save() {
        let dir = std::env::temp_dir().join(format!("guskit-hidden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (blue, red) = (figure(3, 5, Style::Filled, [20, 20, 220], &[(300, 100), (339, 139)]), figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (199, 179)]));
        let (mut app, mut pointer, at) = select_app(vec![blue, red]);
        app.keeper = Keeper::new(dir.join(versions::FOLDER));
        app.file = Some(dir.join("cat.gus"));
        let save = |app: &mut App| { app.action(SAVE); app.start_file_io(); while app.file_busy() { app.settle(); std::thread::yield_now(); } };
        drag(&mut app, &mut pointer, at(320, 120), at(150, 140));
        assert_eq!(chosen_place(&app), [130, 120, 40, 40]);
        save(&mut app);
        assert!(!app.dirty() && app.asking.is_none(), "{}", app.status());
        let (shown, first) = (app.canvas().clone(), std::fs::read(dir.join("cat.gus")).unwrap());
        pointer.key(&mut app, 111, "", Modifiers::default());
        assert!(app.canvas().same(&shown) && app.dirty() && app.selected().is_none());
        app.keep();
        app.keeper.finish().unwrap();
        assert_eq!(std::fs::read_dir(dir.join(versions::FOLDER)).unwrap().count(), 1, "a copy is kept");
        save(&mut app);
        assert!(!app.dirty() && app.asking.is_none() && std::fs::read(dir.join("cat.gus")).unwrap() != first);
        // Opened again, there is nothing behind the larger one.
        app.open_file(dir.join("cat.gus"));
        app.start_file_io();
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        app.choose(Choice::Tool(SELECT));
        drag(&mut app, &mut pointer, at(150, 140), at(450, 140));
        assert_eq!(app.canvas().color(150, 140), [255; 3]);
        // A file with another picture's things asks, though it looks the same.
        std::fs::write(dir.join("dog.gus"), &first).unwrap();
        app.action(UNDO);
        app.save_named(dir.join("dog.gus"), Over::Ask);
        app.start_file_io();
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        assert!(app.asking.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// A shape in the color of what it lies on is a shape of its own, as in a session: it is taken, and Undo takes back
    /// that one alone.
    #[test]
    fn a_shape_in_the_color_under_it_can_be_taken_and_undone_by_itself() {
        let red = |points: &[Point]| figure(3, 5, Style::Filled, [220, 20, 20], points);
        let (mut app, mut pointer, at) = select_app(vec![red(&[(100, 100), (299, 279)]), red(&[(150, 150), (199, 189)])]);
        assert_eq!(app.undo_depth(), 2);
        pointer.click(&mut app, at(170, 170));
        assert_eq!(chosen_place(&app), [150, 150, 50, 40]);
        app.action(UNDO);
        assert_eq!((app.undo_depth(), app.canvas().color(170, 170)), (1, [220, 20, 20]));
        // An eraser on bare paper still does nothing.
        app.put(collab::stroke(6, 5, Style::Outline, canvas::textures::Paint { texture: 0, color: [0; 3] }, &[(400, 300), (420, 300)]));
        assert_eq!(app.undo_depth(), 1);
    }
    /// The step of a held arrow key ends with that key, and not with Shift.
    #[test]
    fn shift_let_go_before_the_arrow_key_leaves_one_step_of_undo() {
        let (mut app, mut pointer, at) = select_app(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (199, 179)])]);
        pointer.click(&mut app, at(150, 140));
        let (depth, shift, plain) = (app.undo_depth(), Modifiers { shift: true, ..Modifiers::default() }, Modifiers::default());
        pointer.key(&mut app, 42, "", shift);
        for _ in 0..2 { pointer.key(&mut app, 106, "", shift); }
        pointer.send(&mut app, Event::KeyRelease { keycode: 42, modifiers: plain });
        assert_eq!((chosen_place(&app), app.undo_depth()), ([120, 100, 100, 80], depth));
        pointer.key(&mut app, 106, "", plain);
        pointer.send(&mut app, Event::KeyRelease { keycode: 106, modifiers: plain });
        assert_eq!((chosen_place(&app), app.undo_depth()), ([121, 100, 100, 80], depth + 1));
        app.action(UNDO);
        assert_eq!(chosen_place(&app), [100, 100, 100, 80]);
    }
    /// Every template in a view of every size is the same drawing after a save, for a guest, and after an Undo.
    #[test]
    fn every_template_comes_back_from_a_file_and_takes_an_undo_in_a_session() {
        let faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        for size in [(300, 200), (1000, 600), (1148, 654), (2400, 1600)] { for template in &templates::TEMPLATES {
            let drawing = sheet::picture(template, size, &faces);
            let same = Drawing::from_bytes(&drawing.to_bytes()).unwrap_or_else(|| panic!("{} at {size:?}", template.name));
            assert!(same.state() == drawing.state() && same.same(&drawing), "{} at {size:?}", template.name);
            let mut host = collab::Core::host("Father", drawing.clone());
            host.submit_stroke(pen(&[(5, 5), (9, 9)], [1, 2, 3]));
            host.submit(DrawOp::Undo);
            assert!(host.model.canvas.state() == drawing.state());
        } }
    }
    #[test]
    fn a_point_of_a_polygon_moves_alone_and_an_empty_shape_is_taken_by_its_edge_or_from_inside() {
        let corners = [(100, 100), (200, 110), (170, 220)];
        let (mut app, mut pointer, at) = select_app(vec![figure(9, 5, Style::Outline, [220, 20, 20], &corners), figure(1, 7, Style::Outline, [0, 90, 0], &[(150, 140), (160, 145)])]);
        // The stroke inside it is what shows there; beside it is the polygon's inside.
        pointer.click(&mut app, at(155, 143));
        assert_eq!(app.shown(app.selected().unwrap()).unwrap().tool(), Some(1));
        pointer.click(&mut app, at(160, 190));
        assert_eq!(app.shown(app.selected().unwrap()).unwrap().points().unwrap(), corners);
        drag(&mut app, &mut pointer, at(200, 110), at(240, 90));
        assert_eq!(app.shown(app.selected().unwrap()).unwrap().points().unwrap(), [(100, 100), (240, 90), (170, 220)]);
        // It becomes the very polygon that somebody would have drawn there.
        let (other, ..) = select_app(vec![figure(9, 5, Style::Outline, [220, 20, 20], &[(100, 100), (240, 90), (170, 220)]), figure(1, 7, Style::Outline, [0, 90, 0], &[(150, 140), (160, 145)])]);
        assert!(app.canvas().same(other.canvas()));
        // A small one still moves by its middle, between its marks.
        let sail = [(300, 100), (330, 160), (290, 160)];
        app.put(vec![figure(9, 4, Style::Both, [20, 20, 220], &sail)]);
        pointer.click(&mut app, at(302, 150));
        drag(&mut app, &mut pointer, at(302, 150), at(312, 180));
        assert_eq!(app.shown(app.selected().unwrap()).unwrap().points().unwrap(), sail.map(|(x, y)| (x + 10, y + 30)));
        app.action(UNDO);
        app.action(UNDO);
        pointer.click(&mut app, at(160, 190));
        // A press beside everything, inside its box, still holds it.
        drag(&mut app, &mut pointer, at(230, 200), at(240, 205));
        assert_eq!(app.shown(app.selected().unwrap()).unwrap().points().unwrap(), [(110, 105), (250, 95), (180, 225)]);
    }
    #[test]
    fn a_choice_in_the_palette_changes_the_selected_thing_and_the_own_color_comes_back() {
        let (mut app, mut pointer, at) = select_app(vec![figure(4, 5, Style::Both, [220, 20, 20], &[(150, 150), (190, 150)])]);
        (app.widths[0], app.selected_color) = (1, Some([1, 2, 3]));
        let look = |app: &App| app.shown(app.selected().unwrap()).unwrap().look();
        let l = app.layout;
        pointer.click(&mut app, at(150, 150));
        assert_eq!((app.color(), app.chosen().of, app.chosen().width, app.chosen().style), ([220, 20, 20], 4, 5, Style::Both));
        let depth = app.undo_depth();
        // A color with the outline in its shade, a texture, a size by its key, and a style are a step each.
        pointer.click(&mut app, centre(l.well));
        pointer.click(&mut app, centre(l.presets[8]));
        pointer.key(&mut app, 1, "", Modifiers::default());
        let blue = canvas::textures::Paint { texture: 0, color: node::preset(8) };
        assert_eq!((look(&app).inside, look(&app).line), (Some(blue.into()), Some(canvas::textures::Paint::plain(canvas::textures::edge(blue)).into())));
        pointer.click(&mut app, centre(l.texture_well));
        pointer.click(&mut app, centre(l.textures[2]));
        assert_eq!(look(&app).inside.unwrap().texture, 3);
        pointer.key(&mut app, 4, "3", Modifiers::default());
        assert_eq!(i32::from(look(&app).width), layout::LINES[2]);
        pointer.click(&mut app, centre(l.styles[1]));
        // The dim well turned the control over, which is a step of its own.
        assert_eq!((look(&app).line, app.undo_depth()), (None, depth + 5));
        // The slider changes it all the time, in one step.
        pointer.click(&mut app, centre(l.styles[2]));
        let (from, to) = (centre(l.slider), (l.slider.right() - 4, l.slider.y + l.slider.h / 2));
        drag(&mut app, &mut pointer, from, to);
        assert!(i32::from(look(&app).width) > 40 && app.undo_depth() == depth + 7, "{} {}", look(&app).width, app.undo_depth());
        // What was chosen for it stays chosen, and without a choice the own color comes back.
        pointer.click(&mut app, at(500, 300));
        assert_eq!((app.color(), app.texture), (node::preset(8), 3));
        app.selected_color = Some([1, 2, 3]);
        pointer.click(&mut app, at(150, 150));
        assert_ne!(app.color(), [1, 2, 3]);
        pointer.click(&mut app, at(500, 300));
        assert_eq!(app.color(), [1, 2, 3]);
        assert_eq!(app.widths, FIRST_WIDTHS, "the tools keep their own sizes");
        // The control repaints it in one step each way, with the texture that it had, and the tools' own paint comes back after it.
        let depth = app.undo_depth();
        pointer.click(&mut app, at(150, 150));
        for (side, texture) in [(0, 0), (0, 0), (1, 3)] {
            pointer.click(&mut app, centre(l.paints[side]));
            assert_eq!((look(&app).inside.unwrap().texture, app.chosen().textured), (texture, texture != 0));
        }
        assert_eq!(app.undo_depth(), depth + 2);
        app.action(UNDO);
        app.check_selection();
        assert!(!app.chosen().textured && look(&app).inside.unwrap().texture == 0, "the control follows what is selected");
        app.deselect();
        (app.texture, app.selected_color) = (9, Some([1, 2, 3]));
        pointer.click(&mut app, at(150, 150));
        assert!(!app.chosen().textured);
        pointer.click(&mut app, at(500, 300));
        assert_eq!(app.paint(), canvas::textures::Paint { texture: 9, color: [1, 2, 3] });
    }
    /// In a session what is in hand shows on the other side while the hand moves, and the two never show another
    /// picture once it lets go; the thing does not jump back while the host has not answered.
    #[test]
    fn a_drag_in_a_session_shows_on_the_other_side_as_it_goes() {
        let (mut app, mut pointer, at) = select_app(Vec::new());
        let mut host = joined(&mut app);
        host.submit_stroke(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (199, 179)])]);
        exchange(&mut app, &mut host);
        app.bring_up();
        pointer.button(&mut app, true, at(150, 140));
        pointer.move_to(&mut app, at(190, 150));
        app.tell(Instant::now(), at(190, 150), false);
        let held = app.session.as_ref().unwrap().core.model.id.unwrap();
        exchange(&mut app, &mut host);
        let (id, change) = host.model.pointers[&held].held.clone().unwrap();
        let shown = in_window(&mut app);
        assert!(with(&host.model.canvas, vec![DrawOp::Change { thing: id, change }]).same(&shown));
        pointer.button(&mut app, false, at(190, 150));
        assert!(!app.hands.is_empty() && in_window(&mut app).same(&shown) && !app.canvas().same(&shown), "the host has not answered yet");
        exchange(&mut app, &mut host);
        app.bring_up();
        assert!(app.select.hold.is_none() && app.hands.is_empty() && app.canvas().same(&shown) && host.model.canvas.same(&shown));
        // The other one takes it away in the middle of a drag: nothing is left of it, on either side.
        pointer.button(&mut app, true, at(190, 150));
        pointer.move_to(&mut app, at(250, 150));
        host.submit(DrawOp::Change { thing: id, change: Change::Remove });
        exchange(&mut app, &mut host);
        app.bring_up();
        pointer.move_to(&mut app, at(260, 150));
        pointer.button(&mut app, false, at(260, 150));
        exchange(&mut app, &mut host);
        app.bring_up();
        assert!(app.selected().is_none() && in_window(&mut app).is_empty() && host.model.canvas.is_empty());
    }
    #[test]
    fn an_unfinished_polygon_is_placed_by_what_would_lose_it_and_stays_open_through_the_rest() {
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
        let corners = [(50, 50), (150, 60), (120, 140)];
        for way in 0..5 {
            let (mut app, mut pointer, at) = polygon_app();
            // A color, a width, a style, and a pointer that leaves the window keep it as it is.
            for choice in [Choice::Swatch(6), Choice::Size(0), Choice::Style(Style::Outline)] { app.choose(choice); }
            let (x, y) = at(-300, 0);
            pointer.send(&mut app, Event::PointerLeave { x, y });
            assert_eq!(app.polygon.as_ref().map(Polygon::corners), Some(&corners[..]));
            match way {
                0 => pointer.key(&mut app, 48, "b", Modifiers::default()),
                1 => pointer.key(&mut app, 31, "s", ctrl),
                2 => { pointer.send(&mut app, Event::CloseRequested); }
                3 => app.action(HOST_SESSION),
                // A side that is dragged when the tool changes is one of its sides.
                _ => {
                    pointer.button(&mut app, true, at(60, 120));
                    pointer.move_to(&mut app, at(20, 100));
                    pointer.key(&mut app, 25, "p", Modifiers::default());
                }
            }
            let shown = if way < 4 { polygon(&app, &corners) } else { polygon(&app, &[&corners[..], &[(60, 120), (20, 100)]].concat()) };
            assert!(app.polygon.is_none() && app.canvas().same(&shown) && app.undo_depth() == 1, "way {way}");
            assert_eq!((app.confirm.is_some(), app.session_dialog.is_some(), app.quit), (way == 2, way == 3, false), "way {way}");
        }
        // One corner alone is no polygon, and a stroke whose button is down is saved with the rest.
        let (mut app, mut pointer, at) = polygon_app();
        pointer.key(&mut app, 1, "", Modifiers::default());
        assert!(app.polygon.is_none() && !app.dirty());
        pointer.key(&mut app, 25, "p", Modifiers::default());
        pointer.button(&mut app, true, at(10, 10));
        pointer.move_to(&mut app, at(40, 10));
        pointer.send(&mut app, Event::CloseRequested);
        assert!(app.confirm.is_some() && app.dirty() && app.undo_depth() == 1);
    }
    /// An app in somebody else's session, and the host's side of it.
    fn joined(app: &mut App) -> collab::Core {
        let mut host = collab::Core::host("Father", Drawing::default());
        host.connect(7);
        app.session = Some(collab::session_fixture(collab::Core::join("Child")));
        exchange(app, &mut host);
        host
    }
    pub(super) fn exchange(app: &mut App, host: &mut collab::Core) {
        for _ in 0..3 {
            let core = &mut app.session.as_mut().unwrap().core;
            carry(core, 1, host, 7);
            carry(host, 7, core, 1);
        }
    }
    /// Command Shift N, and a click on that template's card.
    fn open_template(app: &mut App, pointer: &mut Pointer, i: usize) {
        pointer.key(app, 49, "n", Modifiers { logo: true, shift: true, ..Modifiers::default() });
        let card = app.sheet_nodes().into_iter().find(|n| n.key == format!("template-{i}")).unwrap();
        let [x, y, w, h] = card.bounds.map(|v| v as i32);
        pointer.click(app, (x + w / 2, y + h / 2));
        assert!(app.sheet.is_none());
    }
    #[test]
    fn every_template_draws_at_any_size_and_fits_a_session_and_none_of_its_outlines_leaks() {
        let (app, _) = writing_app();
        for size in [(800, 424), (584, 520), (1400, 860)] {
            for template in &templates::TEMPLATES {
                let (area, whole) = (Area::new(0, 0, size.0, size.1), size.0 * size.1);
                let ops = template.ops(area, &app.faces);
                assert!(letters::sent(&ops) < text::SENT && !ops.is_empty(), "{} at {size:?}: {} bytes", template.name, letters::sent(&ops));
                if template.name != "Color Me In" { continue; }
                // The sun, the dinosaur, a cloud, and the butterfly's wing: each keeps its color to itself.
                for (x, y) in [(120, 82), (445, 392), (382, 72), (650, 142)] {
                    let page = drawn(ops.clone());
                    let bare = |d: &Drawing| d.part(area).pixels().chunks_exact(3).filter(|&p| p == [255; 3]).count() as i32;
                    let filled = bare(&page) - bare(&with(&page, collab::stroke(5, 1, Style::Outline, canvas::textures::Paint { texture: 0, color: [200, 30, 30] }, &[(x * size.0 / 1000, y * size.1 / 600)])));
                    assert!((50..whole / 6).contains(&filled), "{x}, {y} at {size:?}: {filled}");
                }
            }
        }
    }
    /// A template opens as a new drawing with no name. What is drawn on it and saved is that drawing's alone:
    /// the template opens again as it was.
    #[test]
    fn a_template_opens_the_same_again_after_it_was_drawn_on_and_saved() {
        let dir = std::env::temp_dir().join(format!("guskit-template-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mut app, mut pointer) = writing_app();
        let l = app.layout;
        open_template(&mut app, &mut pointer, 1);
        let first = app.canvas().clone();
        assert!(!first.is_empty() && first.moves() && !app.dirty() && app.file.is_none());
        pointer.key(&mut app, 25, "p", Modifiers::default());
        let paint = |app: &mut App, pointer: &mut Pointer| for (pressed, x) in [(true, 20), (false, 60)] { pointer.button(app, pressed, (l.view.x + x, l.view.y + 20)); };
        paint(&mut app, &mut pointer);
        app.save_to(Some(dir.join("mine.gus")), Over::Ask);
        app.start_file_io();
        while app.file_busy() { app.poll_file_io(); std::thread::yield_now(); }
        assert!(!app.dirty() && app.file.is_some() && !app.canvas().same(&first));
        open_template(&mut app, &mut pointer, 1);
        assert!(app.canvas().same(&first) && app.file.is_none() && app.confirm.is_none());
        // What was drawn since stays in its tab, as with New.
        paint(&mut app, &mut pointer);
        let drawn = app.canvas().digest();
        open_template(&mut app, &mut pointer, 0);
        assert!(app.confirm.is_none() && app.canvas().digest() != drawn && !app.canvas().same(&first) && app.tabs.pages.len() == 3);
        assert!(app.turn_to(1) && app.canvas().digest() == drawn && app.dirty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// A template is a drawing of its own also while the one in front is somebody else's: that one stays as it is, and in its
    /// tab. Once its host is gone it is this user's own, from the first thing that is done to it.
    #[test]
    fn a_template_leaves_a_shared_drawing_to_the_others() {
        let (mut app, mut pointer) = writing_app();
        let mut host = joined(&mut app);
        app.put(pen(&[(5, 5), (60, 9)], [1, 2, 3]));
        exchange(&mut app, &mut host);
        let shared = host.model.canvas.digest();
        open_template(&mut app, &mut pointer, 2);
        let alone = sheet::picture(&templates::TEMPLATES[2], (WIDE as usize, HIGH as usize), &app.faces);
        assert!(app.session.is_none() && app.canvas().same(&alone) && !app.dirty() && app.tabs.pages.len() == 2);
        app.put(pen(&[(5, 5), (60, 9)], [1, 2, 3]));
        assert!(app.dirty() && app.turn_to(0) && app.live().is_some() && !app.dirty());
        exchange(&mut app, &mut host);
        assert!(app.canvas().digest() == shared && host.model.canvas.digest() == shared);
        app.session.as_mut().unwrap().core.closed(1, "disconnected");
        app.put(pen(&[(5, 50), (60, 90)], [1, 2, 3]));
        assert!(app.session.is_none() && app.dirty() && app.canvas().digest() != shared);
        app.action(UNDO);
        assert_eq!(app.canvas().digest(), shared);
    }
    /// An empty home folder, and an app that keeps its templates and versions there.
    fn shelf_app(name: &str) -> (PathBuf, App, Pointer) {
        let home = std::env::temp_dir().join(format!("guskit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let (mut app, mut pointer) = writing_app();
        app.pictures.own = shelf::Shelf::new(home.join(shelf::FOLDER));
        pointer.key(&mut app, 47, "v", Modifiers::default());
        (home, app, pointer)
    }
    /// Let the file worker finish, and the thread that reads the templates.
    fn let_work_end(app: &mut App) {
        loop {
            app.start_file_io();
            app.poll_file_io();
            app.take_templates();
            if !app.file_busy() && !app.pictures.own.working() { return; }
            std::thread::yield_now();
        }
    }
    fn sheet_node(app: &App, key: &str) -> breengel::tree::Node { app.sheet_nodes().into_iter().find(|n| n.key == key).unwrap_or_else(|| panic!("no {key}")) }
    fn press_node(app: &mut App, pointer: &mut Pointer, key: &str) {
        let [x, y, w, h] = sheet_node(app, key).bounds.map(|v| v as i32);
        pointer.click(app, (x + w / 2, y + h / 2));
    }
    fn open_sheet(app: &mut App) { app.action(FROM_TEMPLATE); let_work_end(app); }
    /// Everything in the field goes, and `name` comes.
    fn name_it(app: &mut App, pointer: &mut Pointer, name: &str) {
        pointer.key(app, 30, "a", Modifiers { ctrl: true, ..Modifiers::default() });
        pointer.key(app, 14, "", Modifiers::default());
        if !name.is_empty() { pointer.key(app, 48, name, Modifiers::default()); }
        pointer.key(app, 28, "\r", Modifiers::default());
    }
    fn picture_in(path: &Path) -> Drawing {
        let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(path.into()).run() else { panic!("{}", path.display()) };
        image
    }
    /// A square of lava, and a line.
    fn lava_and_line() -> Vec<DrawOp> {
        let lava = canvas::textures::Paint { texture: 9, color: [232, 84, 20] };
        vec![collab::stroke(3, 5, Style::Filled, lava, &[(100, 100), (199, 179)]).remove(0), figure(2, 5, Style::Outline, [20, 20, 220], &[(300, 60), (300, 240)])]
    }
    /// A photo, which is far larger than a message, with shapes on it.
    fn photo() -> Drawing {
        let mut seed = 7u32;
        let noise: Vec<u8> = (0..300 * 200 * 3).map(|_| { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 24) as u8 }).collect();
        let mut page = Drawing::on_paper(&Canvas::from_pixels(300, 200, &noise).unwrap());
        for op in lava_and_line() { page.act_alone(&op); }
        page
    }
    /// A drawing becomes a template and stays as it is itself: its name, and whether it is saved. What starts from the
    /// template has the shapes as shapes, no name, and nothing to lose, and what is done to it stays its own.
    #[test]
    fn a_drawing_becomes_a_template_that_every_new_one_starts_from_the_same() {
        let (home, mut app, mut pointer) = shelf_app("own-template");
        for op in lava_and_line() { app.put(vec![op]); }
        let (drawn, clean) = (app.canvas().clone(), app.clean);
        app.action(SAVE_AS_TEMPLATE);
        name_it(&mut app, &mut pointer, " . ");
        assert_eq!(app.pictures.own.asking.as_ref().unwrap().0.error(), Some("Give it a name first."));
        // What no share takes in a name, and an ending that somebody typed.
        name_it(&mut app, &mut pointer, "Miez: 1/2 \u{1f431}.PNG");
        let_work_end(&mut app);
        assert_eq!((app.status(), app.status_kind()), (shelf::SAVED, StatusKind::Success));
        assert!(app.file.is_none() && app.known.is_none() && app.clean == clean && app.dirty() && app.canvas().same(&drawn));
        app.put(pen(&[(5, 5), (9, 9)], [1, 2, 3]));
        assert!(app.status().is_empty(), "what is drawn after that is in no template");
        app.action(UNDO);
        let path = home.join(shelf::FOLDER).join("Miez- 1-2 \u{1f431}.gus");
        assert!(picture_in(&path).same(&drawn));

        open_sheet(&mut app);
        assert_eq!((sheet_node(&app, "own-0").name.as_str(), &sheet_node(&app, "own-0").value["drawn"]), ("Miez- 1-2 \u{1f431}", &libjson::json!(true)));
        press_node(&mut app, &mut pointer, "own-0");
        let_work_end(&mut app);
        assert!(app.unsaved_at(0) && app.tabs.front == 1, "the other drawing is in its tab");
        assert!(app.canvas().same(&drawn) && app.canvas().moves() && app.file.is_none() && !app.dirty() && app.message.is_empty());
        let l = app.layout;
        let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        drag(&mut app, &mut pointer, at(150, 140), at(250, 160));
        assert_eq!(chosen_place(&app), [200, 120, 100, 80]);
        assert!(app.dirty() && picture_in(&path).same(&drawn));
        app.action(UNDO);
        assert!(app.canvas().same(&drawn));

        // The name is taken: Cancel leaves the template, and Replace puts the old one where replaced drawings go.
        app.put(vec![figure(3, 5, Style::Filled, [0, 90, 0], &[(400, 100), (450, 150)])]);
        let other = app.canvas().clone();
        for (answer, there, versions) in [(replace::CANCEL, &drawn, 0), (replace::REPLACE, &other, 1)] {
            app.action(SAVE_AS_TEMPLATE);
            name_it(&mut app, &mut pointer, "Miez- 1-2 \u{1f431}");
            let_work_end(&mut app);
            assert!(app.pictures.own.asking.as_ref().unwrap().0.title().contains("already exists"));
            app.answer(DialogEvent::Chose(answer));
            let_work_end(&mut app);
            assert!(app.pictures.own.asking.is_none() && picture_in(&path).same(there) && app.canvas().same(&other) && app.dirty() && app.file.is_none());
            let kept: Vec<_> = std::fs::read_dir(home.join(versions::FOLDER)).into_iter().flatten().map(|e| e.unwrap().path()).collect();
            assert!(kept.len() == versions && kept.iter().all(|path| picture_in(path).same(&drawn)), "{kept:?}");
        }
        std::fs::remove_dir_all(home).unwrap();
    }
    /// What lies in the folder is a template, and what cannot be read there stops nothing. The sheet scrolls to any of
    /// fifty, and what it renames and deletes is that very one.
    #[test]
    fn the_sheet_has_whatever_is_in_the_folder_and_renames_and_deletes_the_one_that_was_meant() {
        let (home, mut app, mut pointer) = shelf_app("shelf");
        // The smallest window, where fifty never fit.
        app.window = (dimensions::MIN_WIDTH, dimensions::MIN_HEIGHT);
        open_sheet(&mut app);
        assert!(app.sheet_nodes().iter().all(|n| !n.key.starts_with("own-")));
        app.sheet = None;

        let folder = home.join(shelf::FOLDER);
        std::fs::create_dir_all(folder.join("a folder.gus")).unwrap();
        let mut page = Drawing::default();
        for op in lava_and_line() { page.act_alone(&op); }
        let file = file_io::pack(&page, file_io::Look::default()).unwrap();
        // One is still a picture, as Gus Kit saved them before.
        std::fs::write(folder.join("Picture 00.png"), include_bytes!("../../tests/fixtures/guskit_moving.png")).unwrap();
        for i in 1..50 { std::fs::write(folder.join(format!("Picture {i:02}.gus")), &file).unwrap(); }
        for (name, bytes) in [("Broken.gus", &file[..file.len() / 2]), ("Empty.gus", b""), ("notes.txt", b"\x89PNG"), ("letter.gus", b"Dear cat"), (".hidden.gus", &file)] { std::fs::write(folder.join(name), bytes).unwrap(); }
        open_sheet(&mut app);
        let own: Vec<_> = app.sheet_nodes().into_iter().filter(|n| n.key.starts_with("own-") && !n.key.ends_with("-more")).collect();
        assert_eq!((own.len(), own[0].name.as_str(), &own[0].value["damaged"]), (51, "Broken", &libjson::json!(true)));
        assert!(own[1..].iter().all(|n| n.value["drawn"] == true));
        // The damaged one opens nothing.
        press_node(&mut app, &mut pointer, "own-0");
        assert!(app.sheet.is_some() && !app.file_busy());

        // The last one is out of sight, and End and the arrow keys bring it there.
        let shows = |app: &App, key: &str| { let n = sheet_node(app, key); n.bounds[1] >= n.clip[1] && n.bounds[1] + n.bounds[3] <= n.clip[1] + n.clip[3] };
        assert!(!shows(&app, "own-50"));
        pointer.key(&mut app, 107, "", Modifiers::default());
        while app.sheet.as_ref().unwrap().chosen > 50 { pointer.key(&mut app, 105, "", Modifiers::default()); }
        assert!(shows(&app, "own-50") && !shows(&app, "own-0"));
        // Its menu: Rename, and a name that is taken.
        press_node(&mut app, &mut pointer, "own-50-more");
        press_node(&mut app, &mut pointer, "templates-menu/1");
        name_it(&mut app, &mut pointer, "Picture 07");
        assert!(app.pictures.own.asking.as_ref().unwrap().0.error().is_some());
        name_it(&mut app, &mut pointer, "Aunt");
        let_work_end(&mut app);
        assert!(app.pictures.own.asking.is_none() && folder.join("Aunt.gus").exists() && !folder.join("Picture 49.gus").exists());
        assert_eq!((sheet_node(&app, "own-0").name, app.sheet.as_ref().unwrap().chosen), ("Aunt".into(), 0));
        // Delete asks, and Return keeps it.
        pointer.key(&mut app, 111, "", Modifiers::default());
        assert!(app.pictures.own.asking.as_ref().unwrap().0.title().contains("Aunt"));
        pointer.key(&mut app, 28, "\r", Modifiers::default());
        assert!(app.pictures.own.asking.is_none() && folder.join("Aunt.gus").exists() && app.sheet.is_some());
        pointer.key(&mut app, 111, "", Modifiers::default());
        app.answer(DialogEvent::Chose(shelf::DO));
        let_work_end(&mut app);
        assert!(!folder.join("Aunt.gus").exists() && app.sheet.is_some());
        assert_eq!(app.sheet_nodes().iter().filter(|n| n.key.ends_with("-more")).count(), 50);
        assert_eq!(std::fs::read_dir(home.join(versions::FOLDER)).unwrap().count(), 1);
        std::fs::remove_dir_all(home).unwrap();
    }
    /// A picture that comes in parts is there with its last one, and not at all if one of them is missing or is none.
    #[test]
    fn a_picture_in_parts_is_there_whole_or_not_at_all() {
        let page = photo();
        let parts = collab::whole(&page);
        assert!(parts.len() > 2 && drawn(parts.clone()).same(&page));
        let mut drawing = drawn(parts[1..].to_vec());
        drawing.act_alone(&DrawOp::Put { gesture: 1, part: 0, rest: libcollab::wire::Rest::Paper, bytes: [1, 2, 3].into() });
        assert!(drawing.is_bare());
    }
    /// What somebody saves as a template while another one deletes the one of that name is not what was to be deleted.
    #[test]
    fn a_delete_takes_only_the_template_that_was_asked_about() {
        let (home, mut app, mut pointer) = shelf_app("shelf-delete");
        let path = home.join(shelf::FOLDER).join("Cat.gus");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let (old, new) = (file_io::pack(&drawn(lava_and_line()), file_io::Look::default()).unwrap(), file_io::pack(&photo(), file_io::Look::default()).unwrap());
        std::fs::write(&path, old).unwrap();
        let ask = |app: &mut App, pointer: &mut Pointer| {
            pointer.key(app, 111, "", Modifiers::default());
            assert!(app.pictures.own.asking.as_ref().unwrap().0.title().contains("Cat"));
        };
        open_sheet(&mut app);
        ask(&mut app, &mut pointer);
        std::fs::write(&path, &new).unwrap();
        for _ in 0..2 {
            app.answer(DialogEvent::Chose(shelf::DO));
            let_work_end(&mut app);
            assert!(app.pictures.own.asking.as_ref().unwrap().0.error().unwrap().contains("another template"));
            assert!(std::fs::read(&path).unwrap() == new && !home.join(versions::FOLDER).read_dir().is_ok_and(|mut dir| dir.next().is_some()));
        }
        // Its card shows it by now, and so it can be deleted too.
        app.answer(DialogEvent::Chose(shelf::CANCEL));
        ask(&mut app, &mut pointer);
        app.answer(DialogEvent::Chose(shelf::DO));
        let_work_end(&mut app);
        let kept: Vec<_> = home.join(versions::FOLDER).read_dir().unwrap().map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect();
        assert!(app.pictures.own.asking.is_none() && !path.exists() && kept == [new]);
        std::fs::remove_dir_all(home).unwrap();
    }
    /// A template of one's own opens in its own size with all of it in the view, wherever it lies.
    #[test]
    fn a_template_from_far_away_shows_whole() {
        let far = drawn(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(50_000, -9_000), (58_000, -4_000)])]);
        let used = far.used().unwrap();
        let shows = |app: &App| app.view.area().shared(used) == used;
        let mut app = canvas_area_app(1);
        app.stage = None;
        app.view.show((7, 7), 400.0);
        app.begin_own(far.clone());
        assert!(shows(&app) && app.canvas().state() == far.state());
    }
    /// The night is a background: no press of the arrow takes any of it, and what is drawn on it is taken alone.
    #[test]
    fn the_night_sky_stays_where_it_is() {
        let (mut app, mut pointer) = writing_app();
        open_template(&mut app, &mut pointer, templates::TEMPLATES.iter().position(|t| t.name == "Saturn Night").unwrap());
        let sky = app.canvas().clone();
        pointer.key(&mut app, 47, "v", Modifiers::default());
        let l = app.layout;
        let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        for (x, y) in [(40, 40), (WIDE * 7 / 10, HIGH * 2 / 5), (200, HIGH - 10)] {
            drag(&mut app, &mut pointer, at(x, y), at(x + 60, y + 9));
            assert!(app.selected().is_none() && app.canvas().same(&sky) && !app.dirty(), "{x}, {y}");
        }
        app.put(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (199, 179)])]);
        drag(&mut app, &mut pointer, at(150, 140), at(170, 150));
        assert_eq!(chosen_place(&app), [120, 110, 100, 80]);
    }
    /// A join leaves the window alone until the host's whole drawing is here, and one that fails says why
    /// and leaves it alone for good.
    #[test]
    fn a_join_shows_that_the_drawing_comes_and_gives_up_when_nothing_does() {
        use libcollab::wire::{encode, Message};
        let started = Instant::now();
        let at = |ms: u64| started + Duration::from_millis(ms);
        let begin = |app: &mut App| app.joining = Some(Joining::new(collab::session_fixture(collab::Core::join("Child")), started));
        let hear = |app: &mut App, bytes: &[u8]| app.joining.as_mut().unwrap().session.core.receive(1, bytes);
        let (mut app, _) = unsaved_app(PathBuf::from("/nowhere/cat.gus"));
        let was = (app.canvas().digest(), app.title(), app.undo_depth(), app.file.clone());
        let unchanged = |app: &App| (app.canvas().digest(), app.title(), app.undo_depth(), app.file.clone()) == was && app.dirty();

        // Nothing at all, and a drawing that stops coming.
        begin(&mut app);
        assert_eq!((app.status(), app.status_kind()), ("Joining: waiting for the host", StatusKind::Note));
        assert!(!app.can_join() && app.takes_strokes(), "the drawings that are here can be drawn on");
        assert!(!app.join_on(at(14_999)) && app.join_on(at(15_000)) && app.joining.is_none());
        assert_eq!((app.status(), app.status_kind()), ("Could not join: no answer for 15 seconds", StatusKind::Error));
        app.message.clear();
        begin(&mut app);
        hear(&mut app, &encode(&Message::Welcome { peer: 1, sight: Sight::default(), bytes: 300 }).unwrap());
        let chunk = encode(&Message::SyncChunk { offset: 0, data: vec![255; 300] }).unwrap();
        // Half a message is no error, and each byte starts the wait again.
        for (part, ms) in chunk.chunks(chunk.len() / 2).zip([14_000, 28_000]) {
            hear(&mut app, part);
            assert!(!app.join_on(at(ms)));
        }
        assert_eq!(app.status(), "Joining: 99% of the drawing is here");
        assert!(app.canvas().digest() == was.0 && !app.join_on(at(42_999)) && app.join_on(at(43_000)));
        assert_eq!(app.status(), "Could not join: the drawing stopped coming 15 seconds ago");
        assert!(unchanged(&app) && app.can_join() && app.takes_strokes() && app.can_undo());

        // What the other end says, and what the network does.
        for (reason, words) in [("receive", "nobody answers at that address"), ("disconnected", "nobody hosts a session there")] {
            begin(&mut app);
            app.joining.as_mut().unwrap().session.core.closed(1, reason);
            assert!(app.join_on(started) && app.status() == format!("Could not join: {words}"), "{}", app.status());
        }
        begin(&mut app);
        hear(&mut app, &encode(&Message::JoinRefused { reason: b"full".to_vec() }).unwrap());
        assert!(app.join_on(started) && app.status() == "Could not join: it has no room for another person" && unchanged(&app));
        app.message.clear();

        // The drawing comes while a question about this one is open, which is answered first.
        let blank = Drawing::default().to_bytes();
        let welcome = encode(&Message::Welcome { peer: 1, sight: Sight::default(), bytes: blank.len() as u32 }).unwrap();
        begin(&mut app);
        for bytes in [welcome, encode(&Message::SyncChunk { offset: 0, data: blank.clone() }).unwrap(), encode(&Message::SyncEnd).unwrap()] { hear(&mut app, &bytes); }
        app.request_quit();
        assert!(app.confirm.is_some() && !app.join_on(started) && app.canvas().digest() == was.0);
        app.confirm = None;
        assert!(app.join_on(started) && app.joining.is_none());
        assert_eq!((app.canvas().is_empty(), app.title().as_str(), &app.file, app.tabs.front), (true, "Gus Kit (Child)", &None, 1));
        // Nobody has drawn on it, so closing it asks nothing, and its name goes with the session.
        assert!(!app.dirty());
        app.session.as_mut().unwrap().core.closed(1, "disconnected");
        assert_eq!((app.status(), app.title().as_str()), ("The session has ended", "Gus Kit"));
        app.request_close(1);
        app.message.clear();
        assert!(app.confirm.is_none() && !app.quit && unchanged(&app), "the other drawing is as it was");
    }
    /// A host's drawing is whole with the last of what was drawn in its session, and no sooner. It is shown
    /// then and kept, also when the host closes right behind it or while a dialog here keeps it waiting.
    #[test]
    fn a_joined_drawing_is_shown_whole_and_outlives_its_host() {
        let dir = std::env::temp_dir().join(format!("guskit-joined-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let started = Instant::now();
        let mut host = collab::Core::host("Father", Drawing::default());
        for x in 1..9 { host.submit_stroke(pen(&[(x, 2), (x, 7)], [x as u8, 0, 0])); }
        let mut hello = collab::Core::join("Child");
        host.connect(7);
        carry(&mut hello, 1, &mut host, 7);
        let mut sent = Sent::default();
        while host.pending(7) { host.flush(7, &mut sent); }
        let begin = |app: &mut App, bytes: &[u8]| {
            let mut core = collab::Core::join("Child");
            core.receive(1, bytes);
            app.joining = Some(Joining::new(collab::session_fixture(core), started));
        };
        let own = |file: &str| unsaved_app(PathBuf::from(file)).0;

        // All of the picture and all but the last of what was drawn on it.
        let mut app = own("/nowhere/cat.gus");
        let was = app.canvas().digest();
        begin(&mut app, &sent.0[..sent.0.len() - 1]);
        assert!(!app.join_on(started));
        assert_eq!(app.status(), "Joining: 99% of the drawing is here");
        assert!(app.join_on(started + joining::PATIENCE) && app.canvas().digest() == was);
        assert_eq!(app.status(), "Could not join: the drawing stopped coming 15 seconds ago");

        for (waits, reason, status) in [(false, "disconnected", "The session has ended"), (true, "disconnected", "The session has ended"), (true, "receive", "The session has ended: the connection broke")] {
            let mut app = own("/nowhere/cat.gus");
            app.keeper = Keeper::new(dir.join(versions::FOLDER));
            begin(&mut app, &sent.0);
            if waits {
                app.action(SAVE_AS);
                assert!(app.picker.is_some() && !app.join_on(started));
            }
            app.joining.as_mut().unwrap().session.core.closed(1, reason);
            if waits {
                assert!(!app.join_on(started) && app.joining.is_some() && app.canvas().digest() == was);
                app.picker_event(PickerEvent::Cancel);
            }
            assert!(app.join_on(started) && app.joining.is_none());
            assert_eq!((app.canvas().digest(), app.status(), app.title().as_str()), (host.model.canvas.digest(), status, "Gus Kit"));
            assert!(app.dirty() && app.can_join());
            app.keep();
            app.keeper.finish().unwrap();
            let kept: Vec<_> = std::fs::read_dir(dir.join(versions::FOLDER)).unwrap().map(|e| {
                let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(e.unwrap().path()).run() else { panic!() };
                image.digest()
            }).collect();
            assert!(kept.len() == 2 && kept.contains(&was) && kept.contains(&host.model.canvas.digest()));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
    /// What a side of a session sent.
    #[derive(Default)]
    struct Sent(Vec<u8>);
    impl libcollab::queue::Transport for Sent {
        type Error = ();
        fn send(&mut self, _: u32, bytes: &[u8]) -> Result<usize, libcollab::queue::SendError<()>> { self.0.extend_from_slice(bytes); Ok(bytes.len()) }
    }
    /// What was begun in a session and finished after its end is a step of undo like any other, and so
    /// is what this user drew before that.
    #[test]
    fn what_is_finished_after_a_session_ends_can_be_undone() {
        let undo = Modifiers { ctrl: true, ..Modifiers::default() };
        for what in ["polygon", "stroke", "text"] {
            let (mut app, mut pointer) = writing_app();
            let l = app.layout;
            let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
            let mut host = joined(&mut app);
            app.choose(Choice::Tool(1));
            pointer.click(&mut app, at(300, 300));
            exchange(&mut app, &mut host);
            // The host has not answered this one when the session ends.
            pointer.click(&mut app, at(400, 300));
            let before = app.whole().digest();
            match what {
                "polygon" => {
                    app.choose(Choice::Tool(POLYGON));
                    app.choose(Choice::Style(Style::Filled));
                    for (x, y) in [(50, 50), (150, 60), (120, 140)] { pointer.move_to(&mut app, at(x, y)); pointer.click(&mut app, at(x, y)); }
                }
                "stroke" => {
                    pointer.button(&mut app, true, at(20, 20));
                    for x in 21..60 { pointer.move_to(&mut app, at(x, 20)); }
                }
                _ => {
                    app.choose(Choice::Tool(TEXT));
                    pointer.click(&mut app, at(40, 60));
                    for (key, text) in [(35, "h"), (23, "i")] { pointer.key(&mut app, key, text, Modifiers::default()); }
                }
            }
            app.session.as_mut().unwrap().core.closed(1, "disconnected");
            assert_eq!(app.canvas().digest(), before, "{what}");
            match what {
                "polygon" => pointer.key(&mut app, 28, "", Modifiers::default()),
                "stroke" => pointer.button(&mut app, false, at(60, 20)),
                _ => pointer.click(&mut app, at(400, 200)),
            }
            assert!(app.polygon.is_none() && app.stroke.is_none() && app.text.is_none() && app.canvas().digest() != before, "{what}");
            let blank = Drawing::default().digest();
            for (left, digest) in [(2, Some(before)), (1, None), (0, Some(blank))] {
                assert!(app.can_undo(), "{what}");
                pointer.key(&mut app, 44, "z", undo);
                assert!(digest.is_none_or(|digest| app.canvas().digest() == digest), "{what}: an undo with {left} left");
                assert_eq!(app.undo_depth(), left, "{what}");
            }
            assert!(!app.can_undo(), "Undo is offered only while there is something to take back");
        }
    }
    fn tab_node(app: &App, name: &str) -> breengel::tree::Node { app.tab_nodes().into_iter().find(|n| n.name == name).unwrap_or_else(|| panic!("no {name}: {:?}", app.tab_nodes())) }
    fn names(app: &App) -> Vec<String> { (0..app.tabs.pages.len()).map(|i| app.name_at(i)).collect() }
    /// The keys and the pointer change, add, move, and close tabs, at either scale, and the tools take no part in it.
    #[test]
    fn tabs_change_by_keys_and_by_the_pointer() {
        let command = Modifiers { logo: true, ..Modifiers::default() };
        for scale in [1, 2] {
            let (mut app, mut pointer) = (canvas_area_app(scale), Pointer::new());
            app.lay_out_tabs();
            let at = |app: &App, name: &str| centre(app.layout.device({ let b = tab_node(app, name).bounds.map(|v| v as i32); Rect::new(b[0], b[1], b[2], b[3]) }));
            pointer.key(&mut app, 20, "t", command);
            assert_eq!((names(&app), app.tool), (vec!["Untitled".to_owned(), "Untitled 2".into()], 0), "Command T is no text and chooses no tool");
            app.put(pen(&[(5, 5), (60, 60)], [200, 0, 0]));
            pointer.key(&mut app, 20, "t", command);
            app.follow_tabs();
            assert!(tab_node(&app, "Untitled 2").value == "unsaved" && app.tabs.front == 2);
            for (key, text, front) in [(2, "1", 0), (3, "2", 1), (9, "8", 1), (10, "9", 2)] { pointer.key(&mut app, key, text, command); assert_eq!(app.tabs.front, front, "Command {text}"); }
            for (shift, front) in [(false, 0), (false, 1), (true, 0), (true, 2)] { pointer.key(&mut app, 15, "", Modifiers { ctrl: true, shift, ..Modifiers::default() }); assert_eq!(app.tabs.front, front); }
            // The pointer: another tab, a new one, and one that is dragged past its neighbor.
            let (first, second) = (at(&app, "Untitled"), at(&app, "Untitled 2"));
            pointer.click(&mut app, first);
            assert_eq!((app.tabs.front, app.canvas().is_empty()), (0, true));
            pointer.button(&mut app, true, first);
            pointer.move_to(&mut app, second);
            let over = (second.0 + 9 * scale as i32, app.layout.view.y + 90);
            pointer.move_to(&mut app, over);
            pointer.button(&mut app, false, over);
            assert_eq!((names(&app), app.tabs.front), (vec!["Untitled 2".to_owned(), "Untitled".into(), "Untitled 3".into()], 1));
            assert!(app.canvas().is_empty() && !app.whole_at(0).is_empty(), "a release over the drawing draws nothing");
            // The close buttons: one with nothing on it goes at once, one with work asks and shows it.
            for name in ["Untitled 3", "Untitled 2"] {
                let over = at(&app, name);
                pointer.move_to(&mut app, over);
                let close = at(&app, &format!("Close {name}"));
                pointer.click(&mut app, close);
            }
            assert!(app.confirm.is_some() && app.tabs.front == 0 && names(&app) == ["Untitled 2", "Untitled"]);
            app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
            assert!(names(&app) == ["Untitled"] && !app.quit);
            pointer.key(&mut app, 17, "w", command);
            assert!(app.quit && app.tabs.closed, "the window closes with the last one");
        }
    }
    /// Run the file worker, the keeper, and the reader of what was open until all of them rest.
    fn work_ends(app: &mut App) {
        for _ in 0..4000 {
            app.start_file_io();
            app.settle();
            if !app.reads_again() && !app.file_busy() { return app.keeper.finish().unwrap(); }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the work goes on");
    }
    fn strip_point(app: &App, name: &str) -> (i32, i32) { let b = tab_node(app, name).bounds.map(|v| v as i32); centre(app.layout.device(Rect::new(b[0], b[1], b[2], b[3]))) }
    /// What a key begins is about the drawing in front, so a press on the strip that was there before it does nothing any more:
    /// no new tab takes the file that is being saved, or the question.
    #[test]
    fn a_press_on_the_strip_ends_when_a_key_begins_something() {
        let command = Modifiers { logo: true, ..Modifiers::default() };
        let dir = std::env::temp_dir().join(format!("guskit-strip-press-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (key, text) in [(31, "s"), (17, "w"), (24, "o")] {
            let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
            app.lay_out_tabs();
            let path = dir.join(format!("{text}.gus"));
            app.file = Some(path.clone());
            app.put(pen(&[(5, 5), (60, 60)], [200, 0, 0]));
            let plus = strip_point(&app, "New Tab");
            pointer.button(&mut app, true, plus);
            pointer.key(&mut app, key, text, command);
            assert!(app.file_busy() || app.covered(), "Command {text}");
            pointer.button(&mut app, false, plus);
            assert_eq!((app.tabs.pages.len(), app.file.as_ref()), (1, Some(&path)), "Command {text}");
            app.picker = None;
            work_ends(&mut app);
            assert_eq!((app.dirty(), path.exists()), (text != "s", text == "s"));
            // The same press does what it says once nothing else goes on.
            app.confirm = None;
            pointer.click(&mut app, plus);
            assert_eq!(app.tabs.pages.len(), 2);
        }
        // What was saved is said of the drawing that it was, wherever that is by then.
        let mut app = canvas_area_app(1);
        app.put(pen(&[(5, 5), (60, 60)], [200, 0, 0]));
        app.save_named(dir.join("fish.gus"), Over::Ask);
        app.new_page(false);
        work_ends(&mut app);
        assert!(app.file.is_none() && app.known.is_none() && names(&app) == ["fish.gus", "Untitled 2"] && !app.unsaved_at(0));
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// A key brings another tab to the front while the pointer has one. Whatever the drag does then, each drawing stays in its tab,
    /// and the strip shows which one is in front.
    #[test]
    fn a_drag_after_a_key_leaves_each_drawing_in_its_tab() {
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        app.lay_out_tabs();
        app.put(pen(&[(5, 5), (60, 60)], [200, 0, 0]));
        app.action(NEW);
        app.put(pen(&[(5, 90), (60, 90)], [0, 0, 200]));
        let states = [app.whole_at(0).state(), app.whole_at(1).state()];
        let (first, second) = (strip_point(&app, "Untitled"), strip_point(&app, "Untitled 2"));
        app.follow_tabs();
        pointer.button(&mut app, true, first);
        assert!(app.follow_tabs().is_some() && app.follow_tabs().is_none());
        pointer.key(&mut app, 15, "", Modifiers { ctrl: true, ..Modifiers::default() });
        // The strip has another tab in front, which no label says.
        let part = app.follow_tabs().expect("the strip is drawn again");
        assert!(app.tabs.front == 1 && union(part, app.tabs_damage()) == part && union(part, part_of(app.layout.zoom_control())) == part);
        pointer.move_to(&mut app, (second.0 + 9, second.1));
        assert_eq!((names(&app), app.tabs.front, app.tabs.bar.selected()), (vec!["Untitled 2".to_owned(), "Untitled".into()], 0, 0));
        assert!(app.canvas().state() == states[1] && app.whole_at(1).state() == states[0]);
        let over = (second.0, app.layout.view.y + 90);
        pointer.button(&mut app, false, over);
        for i in [1, 0] { app.turn_to(i); assert!(app.canvas().state() == states[1 - i] && app.tabs.bar.selected() == i); }
    }
    /// Somebody draws on a drawing that Save All saved already, while the next one is being saved.
    #[test]
    fn save_all_asks_again_about_what_changed_meanwhile() {
        let dir = std::env::temp_dir().join(format!("guskit-save-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = canvas_area_app(1);
        for (i, name) in ["a.gus", "b.gus"].into_iter().enumerate() {
            if i > 0 { app.action(NEW); }
            app.put(pen(&[(5, 5), (60, 60)], [200, 0, 0]));
            app.file = Some(dir.join(name));
        }
        app.request_quit();
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::SAVE));
        while app.tabs.front == 0 { app.start_file_io(); app.settle(); }
        assert!(app.file_busy() && !app.unsaved_at(0));
        let (saved, known) = (app.whole_at(0).clone(), app.known_at(0));
        let more = with(&saved, pen(&[(9, 90), (60, 99)], [0, 0, 200]));
        app.set_drawing(0, History::new(more.clone()), saved.state(), known);
        while app.file_busy() { app.start_file_io(); app.settle(); }
        assert_eq!((app.quit, app.confirm.as_ref().map(|q| q.dialog.title())), (false, Some("Save changes to \u{201c}a.gus\u{201d}?")));
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::SAVE));
        while app.file_busy() { app.start_file_io(); app.settle(); }
        assert!(app.quit && picture_in(&dir.join("a.gus")).state() == more.state());
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// The copy of unsaved work that somebody opens, draws on, and saves is that drawing's from then on. The one that it was made
    /// of gets another copy, and never takes the other's work for its own.
    #[test]
    fn a_copy_that_was_saved_over_is_not_taken_for_the_drawing_it_was_made_of() {
        let home = std::env::temp_dir().join(format!("guskit-copy-over-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let begin = || {
            let mut app = canvas_area_app(1);
            (app.stage, app.keeper, app.book) = (None, Keeper::new(home.join(versions::FOLDER)), restore::Book::of(&home));
            app.open_again();
            work_ends(&mut app);
            app
        };
        let mut app = begin();
        app.put(pen(&[(5, 5), (60, 9)], [200, 0, 0]));
        app.save_named(home.join("boat.gus"), Over::Ask);
        work_ends(&mut app);
        let saved = app.whole().state();
        app.put(pen(&[(9, 90), (60, 99)], [0, 0, 200]));
        app.keep();
        app.keeper.finish().unwrap();
        let (boat, id) = (app.whole().state(), app.page().id);
        let copy = app.keeper.copy(id).unwrap().to_path_buf();
        app.close_book();
        let list = std::fs::read_to_string(home.join(restore::FILE)).unwrap();
        app.book = restore::Book::of(&home);

        app.open_file(copy.clone());
        work_ends(&mut app);
        app.put(pen(&[(9, 190), (60, 199)], [0, 200, 0]));
        let other = app.whole().state();
        app.save();
        work_ends(&mut app);
        assert!(!app.dirty() && app.asking.is_none() && picture_in(&copy).state() == other);
        // The other tab's work has a file of its own again, without a change to it.
        app.settle();
        app.keeper.finish().unwrap();
        let new = app.keeper.copy(id).unwrap().to_path_buf();
        assert!(new != copy && picture_in(&new).state() == boat);
        app.request_quit();
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
        app.keeper.finish().unwrap();
        app.close_book();
        drop(app);
        let mut app = begin();
        assert_eq!((names(&app), app.whole_at(0).state(), app.unsaved_at(0)), (vec!["boat.gus".to_owned(), copy.file_name().unwrap().to_string_lossy().into_owned()], boat, true));
        app.close_book();
        drop(app);

        // One that ended before it could make the new copy: what is in the old one goes into no file of the first drawing.
        std::fs::write(home.join(restore::FILE), list).unwrap();
        let mut app = begin();
        app.settle();
        app.keeper.finish().unwrap();
        assert_eq!((names(&app), app.whole().state(), app.dirty(), app.file.as_ref(), app.known), (vec!["boat (copy)".to_owned()], other, true, None, None));
        assert_eq!((app.status(), app.status_kind()), ("The copy of unsaved work on \u{201c}boat.gus\u{201d} was changed since. This copy is yours, not saved yet", StatusKind::Note));
        assert!(picture_in(&home.join("boat.gus")).state() == saved && app.keeper.copy(app.page().id).is_some_and(|path| path != copy));
        std::fs::remove_dir_all(home).unwrap();
    }
    /// A drawing that somebody else hosted at an address is this user's own once that session has ended, also when nothing was
    /// done to it since: what Host Session begins with, and what is open again the next time.
    #[test]
    fn a_drawing_whose_session_ended_stays_when_its_tab_leaves_the_session() {
        let mut app = canvas_area_app(1);
        let mut host = joined(&mut app);
        app.put(pen(&[(1, 6), (50, 60)], [0; 3]));
        exchange(&mut app, &mut host);
        app.session.as_mut().unwrap().core.closed(1, "disconnected");
        let (state, i) = (app.whole().state(), app.tabs.front);
        app.leave_page(i);
        assert!(app.session.is_none() && app.canvas().state() == state && app.dirty() && app.undo_depth() == 1);
    }
    /// A guest saves the drawing, and Gus Kit ends, or its tab closes, once the host has answered everything. The next Gus Kit
    /// opens the file as it was saved, and no copy of an empty drawing takes its place.
    #[test]
    fn a_drawing_that_a_guest_saved_is_open_again_as_it_was_saved() {
        let home = std::env::temp_dir().join(format!("guskit-guest-saved-{}", std::process::id()));
        for (draws_on, closes) in [(false, false), (true, false), (false, true)] {
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(&home).unwrap();
            let begin = || {
                let mut app = canvas_area_app(1);
                (app.stage, app.keeper, app.book) = (None, Keeper::new(home.join(versions::FOLDER)), update::soon(|| restore::Book::of(&home)));
                assert!(app.book.is_some());
                app.open_again();
                work_ends(&mut app);
                app
            };
            let mut app = begin();
            app.action(NEW);
            let mut host = joined(&mut app);
            app.put(pen(&[(5, 5), (60, 9)], [200, 0, 0]));
            app.save_named(home.join("boat.gus"), Over::Ask);
            work_ends(&mut app);
            let saved = app.whole().state();
            if draws_on { app.put(pen(&[(9, 90), (60, 99)], [0, 0, 200])); }
            exchange(&mut app, &mut host);
            assert!(app.is_visit(1) && !app.unanswered_at(1) && app.file.is_some());
            if closes { app.close_page(1); }
            end(app, ());
            let copies = std::fs::read_dir(home.join(versions::FOLDER)).map_or(0, Iterator::count);
            assert_eq!(copies, 0, "the host has all of it");
            assert!(picture_in(&home.join("boat.gus")).state() == saved);
            let mut app = begin();
            if closes { assert_eq!(names(&app), ["Untitled"]); } else { assert_eq!((names(&app), app.whole().state(), app.dirty()), (vec!["boat.gus".to_owned()], saved, false)); }
            app.close_book();
        }
        std::fs::remove_dir_all(home).unwrap();
    }
    /// More tabs than there is room for: the one in front shows whole, and the wheel brings the others.
    #[test]
    fn every_one_of_thirty_tabs_is_within_reach() {
        let mut app = canvas_area_app(1);
        app.lay_out_tabs();
        for _ in 1..30 { app.action(NEW); }
        app.follow_tabs();
        let whole = |app: &App, name: &str| app.tab_nodes().iter().any(|n| n.name == name && n.bounds == n.clip);
        assert!(whole(&app, "Untitled 30") && !whole(&app, "Untitled"));
        let (mut pointer, strip) = (Pointer::new(), centre(app.layout.tabs));
        pointer.move_to(&mut app, strip);
        for _ in 0..30 { pointer.send(&mut app, Event::Scroll { delta_x: 0, delta_y: 1 }); }
        assert!(whole(&app, "Untitled") && !whole(&app, "Untitled 30"));
        app.turn_to(17);
        assert!(whole(&app, "Untitled 18"));
    }
    /// What was open when Gus Kit ended is open again in the same order: files, work that is on no file, and where one looked.
    /// It makes no difference whether it ended by itself or was killed, as long as the last copy was made.
    #[test]
    fn what_was_open_is_open_again() {
        let home = std::env::temp_dir().join(format!("guskit-again-{}", std::process::id()));
        for killed in [false, true] {
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(&home).unwrap();
            let begin = || {
                let mut app = canvas_area_app(1);
                app.stage = None;
                app.keeper = Keeper::new(home.join(versions::FOLDER));
                // A program that another test starts has the lock, too, for a moment.
                app.book = update::soon(|| restore::Book::of(&home));
                assert!(app.book.is_some());
                app.open_again();
                app
            };
            let settle = |app: &mut App| for _ in 0..4000 {
                app.start_file_io();
                app.settle();
                if !app.reads_again() && !app.file_busy() { return; }
                std::thread::sleep(Duration::from_millis(1));
            };
            let mut app = begin();
            assert_eq!((app.tabs.pages.len(), app.canvas().is_empty()), (1, true), "nothing was open yet");
            // One that is saved, one with changes since, one without a file, and one with nothing on it.
            for (n, name) in ["boat.gus", "cat.gus", ""].into_iter().enumerate() {
                if n > 0 { app.action(NEW); }
                app.put(pen(&[(5, 5 + n as i32), (60, 9)], [200, 0, 0]));
                if !name.is_empty() { app.save_named(home.join(name), Over::Ask); settle(&mut app); assert!(!app.dirty()); }
                if n == 1 { app.put(pen(&[(9, 90), (60, 99)], [0, 0, 200])); }
            }
            app.action(NEW);
            app.turn_to(1);
            app.view.show((-40, 700), 200.0);
            let states: Vec<_> = (0..3).map(|i| app.whole_at(i).state()).collect();
            // A second Gus Kit of this user begins with nothing, and leaves the list alone.
            assert!(restore::Book::of(&home).is_none());
            if killed {
                app.keep();
                app.keeper.finish().unwrap();
                // The list is written a moment later, without an end.
                assert!(!app.keep_book(Instant::now() + Duration::from_secs(9)));
                let list = home.join(restore::FILE);
                for _ in 0..4000 { if std::fs::read_to_string(&list).is_ok_and(|text| text.matches("copy=").count() == 2) { break; } app.keep_book(Instant::now() + Duration::from_secs(9)); std::thread::sleep(Duration::from_millis(1)); }
            } else {
                app.request_quit();
                app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
                assert!(app.quit);
                app.keeper.finish().unwrap();
                app.close_book();
            }
            drop(app);

            let mut app = begin();
            assert_eq!((names(&app), app.tabs.front, app.takes_strokes()), (vec!["boat.gus".to_owned(), "cat.gus".into(), "Untitled".into()], 1, false));
            assert!(app.status() == COMING && !app.dirty());
            settle(&mut app);
            assert_eq!((0..3).map(|i| app.whole_at(i).state()).collect::<Vec<_>>(), states, "killed: {killed}");
            assert_eq!((0..3).map(|i| app.unsaved_at(i)).collect::<Vec<_>>(), [false, true, true]);
            assert_eq!((app.view.middle(), app.takes_strokes(), app.status()), (((-40, 700), 200.0), true, ""));
            // Its file is still its own: a save asks nothing. And a copy goes on in the same file.
            app.save();
            settle(&mut app);
            assert!(app.asking.is_none() && !app.dirty() && app.status() == SAVED, "{}", app.status());
            app.turn_to(2);
            let copies = || std::fs::read_dir(home.join(versions::FOLDER)).unwrap().count();
            let before = copies();
            app.put(pen(&[(9, 90), (60, 99)], [0, 200, 0]));
            app.keep();
            app.keeper.finish().unwrap();
            assert_eq!(copies(), before);
            // A file that is gone keeps its tab, says why, and is tried again when it is chosen.
            app.close_book();
            drop(app);
            std::fs::rename(home.join("boat.gus"), home.join("away.gus")).unwrap();
            let mut app = begin();
            settle(&mut app);
            app.turn_to(0);
            assert!(matches!(app.page().load, restore::Load::Waits(_)), "it is tried again");
            settle(&mut app);
            assert!(app.status().contains("boat.gus") && app.status_kind() == StatusKind::Error && !app.takes_strokes(), "{}", app.status());
            std::fs::rename(home.join("away.gus"), home.join("boat.gus")).unwrap();
            app.turn_to(1);
            app.turn_to(0);
            settle(&mut app);
            assert!(app.takes_strokes() && app.canvas().state() == states[0] && app.status().is_empty());
        }
        std::fs::remove_dir_all(home).unwrap();
    }
    /// What is in hand when another tab comes to the front is a part of the drawing that it was begun on, and none of it comes
    /// to the other one.
    #[test]
    fn what_is_in_hand_stays_with_the_drawing_it_was_begun_on() {
        let command = Modifiers { logo: true, ..Modifiers::default() };
        for what in ["polygon", "stroke", "text", "drag"] {
            let (mut app, mut pointer) = writing_app();
            let l = app.layout;
            let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
            app.choose(Choice::Tool(1));
            pointer.click(&mut app, at(300, 300));
            let before = app.canvas().digest();
            match what {
                "drag" => {
                    app.choose(Choice::Tool(SELECT));
                    pointer.button(&mut app, true, at(300, 300));
                    pointer.move_to(&mut app, at(340, 320));
                    assert!(app.select.changes().is_some());
                }
                "polygon" => {
                    app.choose(Choice::Tool(POLYGON));
                    for (x, y) in [(50, 50), (150, 60), (120, 140)] { pointer.move_to(&mut app, at(x, y)); pointer.click(&mut app, at(x, y)); }
                }
                "stroke" => {
                    pointer.button(&mut app, true, at(20, 20));
                    pointer.move_to(&mut app, at(60, 30));
                }
                _ => {
                    app.choose(Choice::Tool(TEXT));
                    pointer.click(&mut app, at(40, 60));
                    for (key, text) in [(35, "h"), (23, "i")] { pointer.key(&mut app, key, text, Modifiers::default()); }
                }
            }
            let tool = app.tool;
            pointer.key(&mut app, 20, "t", command);
            assert!(app.polygon.is_none() && app.stroke.is_none() && app.text.is_none() && app.select.changes().is_none() && app.message.is_empty(), "{what}");
            assert!(app.canvas().is_empty() && app.tabs.front == 1 && app.tool == tool, "{what} came to the new drawing");
            pointer.button(&mut app, false, at(70, 40));
            assert!(app.canvas().is_empty() && app.turn_to(0) && app.canvas().digest() != before, "{what}");
            app.action(UNDO);
            assert_eq!((app.canvas().digest(), app.undo_depth()), (before, 1), "{what}");
        }
    }
    /// A Shift that comes with or after Command is a part of a shortcut and turns nothing. What an earlier
    /// one made regular is saved as it showed.
    #[test]
    fn a_shortcut_leaves_what_is_being_drawn_as_it_shows() {
        let of = |shift, logo| Modifiers { shift, logo, ..Modifiers::default() };
        // The keys of Command Shift S, each with what is held then.
        let first = [(125, of(false, true)), (42, of(true, true)), (31, of(true, true))];
        let last = [(42, of(true, false)), (125, of(true, true)), (31, of(true, true))];
        // One whose Command key somebody else took.
        let unheard = [(42, of(true, false)), (31, of(true, true))];
        for (keys, square) in [(&first[..], false), (&last[..], true), (&unheard[..], true)] {
            for (tool, turned) in [(2, (300, 100)), (3, (300, 300)), (POLYGON, (300, 100))] {
                let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
                let l = app.layout;
                let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
                app.choose(Choice::Tool(tool));
                pointer.button(&mut app, true, at(100, 100));
                pointer.move_to(&mut app, at(300, 130));
                for &(key, modifiers) in keys { pointer.key(&mut app, key, if key == 31 { "s" } else { "" }, modifiers); }
                let as_shown = drawn(collab::stroke(tool, 1, Style::Outline, app.paint(), &[(100, 100), if square { turned } else { (300, 130) }]));
                assert!(app.picker.is_some() && app.canvas().same(&as_shown), "tool {tool}, {keys:?}");
            }
        }
        // Let go of, Command leaves Shift to the shape again.
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        let l = app.layout;
        app.choose(Choice::Tool(3));
        pointer.button(&mut app, true, (l.view.x + 100, l.view.y + 100));
        pointer.move_to(&mut app, (l.view.x + 200, l.view.y + 130));
        for (key, modifiers) in &first[..2] { pointer.key(&mut app, *key, "", *modifiers); }
        assert_eq!(app.stroke.as_deref(), Some(&[(100, 100), (200, 130)][..]));
        pointer.send(&mut app, Event::KeyRelease { keycode: 125, modifiers: of(true, false) });
        assert_eq!(app.stroke.as_deref(), Some(&[(100, 100), (200, 200)][..]));
    }
    /// A pointer that is taken away in the middle of a stroke, as when the window is minimized, ends the
    /// stroke where it is.
    #[test]
    fn a_stroke_whose_pointer_is_taken_away_stays() {
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        let l = app.layout;
        pointer.button(&mut app, true, (l.view.x + 10, l.view.y + 10));
        pointer.move_to(&mut app, (l.view.x + 40, l.view.y + 10));
        pointer.send(&mut app, Event::PointerCancel);
        assert!(app.stroke.is_none() && app.undo_depth() == 1 && app.dirty());
    }
    #[test]
    fn shift_keeps_sides_at_steps_of_45_degrees_and_a_rectangle_square() {
        let l = canvas_area_app(1).layout;
        let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        let shift = Modifiers { shift: true, ..Modifiers::default() };
        for (tool, to, square) in [(2, (180, 110), (180, 100)), (2, (90, 180), (100, 180)), (2, (160, 150), (155, 155)), (2, (60, 50), (55, 55)),
            (3, (180, 130), (180, 180)), (3, (60, 90), (60, 60)), (3, (600, 400), (600, 600))] {
            let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
            app.tool = tool;
            pointer.button(&mut app, true, at(100, 100));
            pointer.move_to(&mut app, at(to.0, to.1));
            assert_eq!(app.stroke.as_deref(), Some(&[(100, 100), to][..]));
            // It turns as the key goes down and up, without the pointer.
            pointer.send(&mut app, Event::KeyPress { ascii: 0, keycode: 42, modifiers: shift, text: String::new(), repeat: false });
            assert_eq!(app.stroke.as_deref(), Some(&[(100, 100), square][..]), "tool {tool} to {to:?}");
            pointer.send(&mut app, Event::KeyRelease { keycode: 42, modifiers: Modifiers::default() });
            assert_eq!(app.stroke.as_deref(), Some(&[(100, 100), to][..]));
        }
    }
    /// A key for another tool ends the stroke as the button's release does, with the tool it was
    /// begun with.
    #[test]
    fn a_tool_s_key_in_the_middle_of_a_stroke_finishes_the_stroke() {
        let l = canvas_area_app(1).layout;
        let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
        for (texture, key) in [0, 4].into_iter().flat_map(|t| [None, Some((20, "t")), Some((35, "h"))].map(|key| (t, key))) {
            let mut pointer = Pointer::new();
            let mut app = canvas_area_app(1);
            app.put(collab::stroke(5, 1, Style::Outline, canvas::textures::Paint { texture: 0, color: [90, 160, 250] }, &[(0, 0)]));
            let ground = app.canvas().clone();
            (app.texture, app.selected_color) = (texture, Some([200, 30, 60]));
            pointer.button(&mut app, true, at(50, 50));
            pointer.move_to(&mut app, at(90, 60));
            if let Some((code, text)) = key { pointer.key(&mut app, code, text, Modifiers::default()); }
            pointer.button(&mut app, false, at(90, 60));
            let line = collab::stroke(0, if texture == 0 { 1 } else { 5 }, Style::Outline, canvas::textures::Paint { texture, color: [200, 30, 60] }, &[(50, 50), (90, 60)]);
            assert!(app.canvas().same(&with(&ground, line)), "texture {texture}, key {key:?}");
            assert_eq!(app.undo_depth(), 2);
        }
    }
    #[test]
    fn a_text_s_lines_end_where_the_view_does_and_it_takes_a_paste_as_far_as_it_fits() {
        let (mut app, mut pointer) = writing_app();
        let l = app.layout;
        pointer.click(&mut app, (l.view.x + 90, l.view.bottom() - 9));
        let (faces, paint) = (std::mem::take(&mut app.faces), app.paint());
        let text = app.text.as_mut().unwrap();
        let paste = "one\ttwo\r\nthree \u{7}and ".to_owned() + &"many more words ".repeat(150);
        let chord = libbui::KeyInput::text("v").with_modifiers(false, false, false, true);
        assert_eq!(text.key(&chord, &faces, || Some(paste), |_| true), Wrote::Changed);
        assert!(text.text().starts_with("one two\nthree and many") && text.text().len() == 2000);
        let frame = text.frame(text::PAD);
        assert!(frame.x >= 80 && frame.w > l.view.w / 2 && frame.x + frame.w <= l.view.w, "{frame:?}");
        // All of it goes to the clipboard, and then it goes anywhere with the hand.
        for (key, copied) in [("a", 0), ("x", 2000)] {
            let mut taken = 0;
            text.key(&libbui::KeyInput::text(key).with_modifiers(false, false, false, true), &faces, || None, |t| { taken = t.len(); true });
            assert_eq!(taken, copied);
        }
        assert_eq!(text.text(), "");
        text.type_in("end", &faces);
        let f = text.frame(text::PAD);
        text.press(5000, (f.x + 9, f.y + 9), false, 0);
        for to in [(-90000, -90000), (90000, 90000)] {
            text.drag(to, 0);
            assert!(!text.ops(paint, text::SENT, &Drawing::default()).unwrap().is_empty(), "{:?}", text.frame(text::PAD));
        }
    }
    #[test]
    fn saved_lasts_until_an_edit() {
        let dir = std::env::temp_dir().join(format!("guskit-saved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = unsaved_app(dir.join("cat.gus")).0;
        app.save();
        app.start_file_io();
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        assert_eq!((app.status(), app.title().as_str()), ("Saved", "cat.gus"));
        app.stroke = Some(vec![(2, 2)]);
        app.finish_stroke();
        assert_eq!(app.status(), "", "the drawing has changed since");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// #4469: a drag across a field of the session form selects its text, and the caret's node
    /// names the field's published node.
    #[test]
    fn a_drag_across_the_session_address_selects_it() {
        let mut app = canvas_area_app(2);
        let mut pointer = Pointer::new();
        app.action(JOIN_SESSION);
        pointer.send(&mut app, Event::Text { text: "10.0.2.2".into() });
        let r = session_node(&app, "session-address").bounds.map(|v| v as i32);
        let y = r[1] + r[3] / 2;
        pointer.button(&mut app, true, (r[0] + 2, y));
        assert_eq!(pointer.move_to(&mut app, (r[0] + r[2] - 2, y)), Handled::Redraw);
        pointer.button(&mut app, false, (r[0] + r[2] - 2, y));
        let caret = session_node(&app, "session-address/caret");
        assert_eq!((caret.parent.as_deref(), &caret.value["selection"]), (Some("session-address"), &libjson::json!([0, 8])));
        pointer.send(&mut app, Event::Text { text: "h".into() });
        assert_eq!(app.session_dialog.as_ref().unwrap().address(), "h", "typing replaces what was selected");
    }

    #[test]
    fn a_tool_s_tooltip_shows_after_half_a_second_and_a_key_hides_it() {
        let mut app = canvas_area_app(1);
        let (l, mut pointer) = (app.layout, Pointer::new());
        let tip = |app: &App| app.panel.nodes(app.chosen(), Rect::new(0, 0, 4096, 4096), Theme::active()).into_iter().find(|n| n.key == "tooltip").map(|n| (n.name, n.value));
        pointer.move_to(&mut app, centre(l.tools[1]));
        let delay = app.panel.tooltip.wake().expect("resting on a tool starts the timer");
        pointer.now_ms += delay;
        assert_eq!(pointer.send(&mut app, Event::Timer { id: TIP, missed: 0 }), Handled::Redraw);
        assert_eq!(tip(&app), Some(("Brush".into(), "B".into())));
        let shown = app.damage.expect("only the tooltip is painted");
        assert!(shown.h < 60, "{shown:?}");
        assert_eq!(pointer.send(&mut app, Event::Scroll { delta_x: 0, delta_y: 0 }), Handled::Redraw);
        assert_eq!((tip(&app), app.damage), (None, Some(shown)), "what it covered is painted again");
    }

    #[test]
    fn a_resize_lays_the_picker_out_again_so_its_last_hue_and_swatches_take_presses() {
        for scale in [1, 2] {
            let mut app = canvas_area_app(scale);
            app.recent = core::array::from_fn(|i| [i as u8 + 1; 3]);
            let mut menu = menu();
            let click = |app: &mut App, menu: &mut MenuBar, x: i32, y: i32| for pressed in [true, false] {
                handle(app, menu, &Delivered { serial:1, time_ns:1, clicks:1, modifiers: breengel::Modifiers::default(), num_lock: false,
                    event: Event::MouseButton { button: breengel::buttons::LEFT, pressed, x, y } });
            };
            // Narrower, wider again, and a client too narrow for the picker beside the palette,
            // which then opens over the palette's edge, or below the well. A shorter client has
            // no room there for its full height either.
            for (width, height) in [(640, 600), (800, 600), (640, 600), (500, 600), (400, 600), (400, 480), (400, 400), (400, 320), (640, 300)] {
                let (right, foot) = (width * scale as i32, height * scale as i32);
                app.resize_view(right as u32, foot as u32);
                let l = app.layout;
                assert_eq!(l.popover, Layout::new(scale, right as u32, foot as u32).popover, "{width}x{height} at {scale}");
                let (x, y) = centre(l.well);
                if !app.panel.is_open() { click(&mut app, &mut menu, x, y); }
                assert!(app.panel.is_open());
                // The bar's last column inside the client picks the last hue.
                let last = (l.hue.x + l.hue.w).min(right) - 1;
                click(&mut app, &mut menu, last, l.hue.y + l.hue.h / 2);
                assert_eq!(app.hue, 359, "{width}x{height} at {scale}: the last hue");
                for (i, &r) in l.presets.iter().enumerate() {
                    let (x, y) = centre(r);
                    assert!(x < right && y < foot);
                    click(&mut app, &mut menu, x, y);
                    assert_eq!(app.selected_color, Some(node::preset(i)), "{width}x{height} at {scale}: swatch {i}");
                    assert_eq!(node::hsv_to_rgb(app.hue, app.sat, app.val), node::preset(i), "the bar and the square move to swatch {i}");
                }
                for (i, &r) in l.recent.iter().enumerate() {
                    let (x, y) = centre(r);
                    assert!(x < right && y < foot);
                    click(&mut app, &mut menu, x, y);
                    assert_eq!(app.selected_color, Some(app.recent[i]), "{width}x{height} at {scale}: recent {i}");
                }
                // The well stays clear of the picker, so a click on it closes the picker and
                // keeps the color; the next opens it for the next size.
                let color = app.color();
                click(&mut app, &mut menu, x, y);
                assert_eq!((app.panel.is_open(), app.color()), (false, color), "{width}x{height} at {scale}: the well closes the picker");
                click(&mut app, &mut menu, x, y);
                assert!(app.panel.is_open());
            }
        }
    }

    #[test]
    fn a_larger_window_shows_more_of_the_same_drawing_where_it_was() {
        for scale in [1, 2] {
            let mut app = canvas_area_app(scale);
            app.put(pen(&[(17, 19), (900, 700)], [3, 4, 5]));
            let state = app.canvas().state();
            for (w, h) in [(1800, 1400), (1000, 700), (2400, 1000)] {
                app.resize_view(w * scale, h * scale);
                let (l, s) = (app.layout, scale as i32);
                assert_eq!((l.view.right(), l.view.bottom()), ((w * scale) as i32, (h * scale) as i32));
                assert_eq!((app.point(l.view.x, l.view.y), app.point(l.view.right() - 1, l.view.bottom() - 1)), (Some((0, 0)), Some((l.view.w / s - 1, l.view.h / s - 1))));
                assert_eq!((app.point(l.view.x - 1, l.view.y), app.canvas().state()), (None, state));
            }
        }
    }

    #[test]
    fn canvas_area_pointer_paints_the_logical_pixel_at_scale_two() {
        let mut app=canvas_area_app(2);
        let (x,y)=(app.layout.view.x+35,app.layout.view.y+39);
        let mut menu=menu();
        for pressed in [true,false] {
            handle(&mut app,&mut menu,&Delivered {serial:1,time_ns:1,clicks:1, modifiers: breengel::Modifiers::default(), num_lock: false,
                event:Event::MouseButton {button:breengel::buttons::LEFT,pressed,x,y}});
        }
        assert_eq!(app.canvas().digest(),drawn(pen(&[(17,19)],[0;3])).digest(),"35 and 39 device pixels into the canvas is its pixel (17,19)");
    }

    #[test]
    fn the_first_window_leaves_a_tenth_of_what_each_look_s_chrome_leaves() {
        // The size once held the old chrome's (4, 100), giving 1148x630 in every look.
        for name in ["current", "fixture", "alt"] {
            let look = bwm_look::Look::named(name).unwrap();
            let frame = 2 * look.border_width;
            let room = (1280 - frame as u32, 800 - (look.taskbar_height + look.appbar_height + look.title_bar_height + frame) as u32);
            assert_eq!(dimensions::initial_window(1280, 800, 1, room::chrome_room(look)), (room.0 * 9 / 10, room.1 * 9 / 10), "{name}");
        }
    }

    // ---- Going about on the canvas ----

    const COMMAND: Modifiers = Modifiers { shift: false, ctrl: false, alt: false, logo: true };
    /// Let the window go on for so many frames, or until its view rests.
    fn go_on(app: &mut App, frames: usize) {
        let mut now = Instant::now();
        for i in 0..400 {
            now += Duration::from_millis(16);
            app.go_on(now);
            if i + 1 >= frames && !app.view.moves() { return; }
        }
        panic!("the view never rests");
    }
    fn hold(app: &mut App, pointer: &mut Pointer, keycode: u32, modifiers: Modifiers) { pointer.send(app, Event::KeyPress { ascii: 0, keycode, modifiers, text: String::new(), repeat: false }); }
    fn let_up(app: &mut App, pointer: &mut Pointer, keycode: u32) { pointer.send(app, Event::KeyRelease { keycode, modifiers: Modifiers::default() }); }
    fn scroll(app: &mut App, pointer: &mut Pointer, delta_x: i32, delta_y: i32) { pointer.send(app, Event::Scroll { delta_x, delta_y }); go_on(app, 1); }
    /// The pixel of the drawing in the view's upper left corner.
    fn corner(app: &App) -> Point { app.point(app.layout.view.x, app.layout.view.y).unwrap() }

    #[test]
    fn the_wheel_the_space_bar_and_the_keys_move_the_view_every_way_and_nothing_else() {
        for scale in [1, 2] {
            let (mut app, mut pointer, s) = (canvas_area_app(scale), Pointer::new(), scale as i32);
            let l = app.layout;
            let middle = centre(l.view);
            app.put(pen(&[(100, 100)], [1, 2, 3]));
            let (state, sees) = (app.canvas().state(), app.view.percent());
            pointer.move_to(&mut app, middle);
            scroll(&mut app, &mut pointer, 0, -2);
            assert_eq!(corner(&app), (0, 80));
            hold(&mut app, &mut pointer, 42, Modifiers { shift: true, ..Modifiers::default() });
            scroll(&mut app, &mut pointer, 0, -1);
            let_up(&mut app, &mut pointer, 42);
            assert_eq!(corner(&app), (40, 80));
            // Past where the drawing began, to the left and up.
            scroll(&mut app, &mut pointer, -3, 4);
            assert_eq!(corner(&app), (-80, -80));
            hold(&mut app, &mut pointer, travel::SPACE, Modifiers::default());
            pointer.button(&mut app, true, middle);
            pointer.move_to(&mut app, (middle.0 + 30 * s, middle.1 - 20 * s));
            assert!(app.stroke.is_none() && corner(&app) == (-110, -60));
            pointer.button(&mut app, false, middle);
            let_up(&mut app, &mut pointer, travel::SPACE);
            pointer.key(&mut app, 106, "", Modifiers::default());
            go_on(&mut app, 1);
            assert_eq!(corner(&app), (-70, -60));
            // The palette has the wheel to itself, and a stroke stays under the pointer.
            pointer.move_to(&mut app, centre(l.tools[1]));
            scroll(&mut app, &mut pointer, 0, -2);
            pointer.button(&mut app, true, middle);
            scroll(&mut app, &mut pointer, 0, -2);
            assert!(corner(&app) == (-70, -60) && app.stroke.is_some());
            app.stroke = None;
            assert_eq!((app.canvas().state(), app.undo_depth(), app.view.percent()), (state, 1, sees));
        }
    }

    /// Every way to zoom, from 5% to 1600%, toward the pointer. What is painted lands under the pointer at each, as wide as
    /// the drawing's pixels say, and the zoom is no part of the drawing.
    #[test]
    fn the_zoom_goes_to_the_pointer_and_every_stroke_lands_there() {
        for scale in [1, 2] {
            let (mut app, mut pointer) = (canvas_area_app(scale), Pointer::new());
            let l = app.layout;
            let at = (l.view.x + 301, l.view.y + 207);
            pointer.move_to(&mut app, at);
            let under = app.point(at.0, at.1).unwrap();
            let near = |app: &App| { let p = app.point(at.0, at.1).unwrap(); (p.0 - under.0).abs().max((p.1 - under.1).abs()) };
            hold(&mut app, &mut pointer, 125, COMMAND);
            scroll(&mut app, &mut pointer, 0, 60);
            assert!(app.view.percent() == 1600 && near(&app) <= 1, "{} {}", app.view.percent(), near(&app));
            scroll(&mut app, &mut pointer, 0, -90);
            assert!(app.view.percent() == 5 && near(&app) <= 20, "{} {}", app.view.percent(), near(&app));
            let_up(&mut app, &mut pointer, 125);
            for (key, text, percent) in [(11, "0", 100), (13, "=", 150), (13, "+", 200), (12, "-", 150), (11, "0", 100)] {
                pointer.key(&mut app, key, text, COMMAND);
                go_on(&mut app, 1);
                assert_eq!(app.view.percent(), percent, "Command {text}");
            }
            assert!(near(&app) <= 1 && app.canvas().is_empty() && !app.can_undo());
            // The buttons and the number between them.
            for (part, percent) in [(0, 67), (0, 50), (2, 67), (1, 100)] {
                pointer.click(&mut app, centre(l.zoom[part]));
                go_on(&mut app, 1);
                assert_eq!(app.view.percent(), percent);
            }
            for percent in [5, 25, 50, 100, 400, 1600] {
                app.view.show((-3000, 700), percent.into());
                app.history.push(Drawing::default());
                (app.tool, app.widths[1]) = (1, 40);
                let to = (at.0 + 60, at.1 + 10);
                let ends = [at, to].map(|(x, y)| app.point(x, y).unwrap());
                pointer.button(&mut app, true, at);
                pointer.move_to(&mut app, to);
                pointer.button(&mut app, false, to);
                assert_eq!(app.canvas().state(), drawn(collab::stroke(1, 40, Style::Outline, app.paint(), &ends)).state(), "{percent}%");
            }
        }
    }

    /// Plus and minus alone zoom toward the pointer, on and on while they are held, and are typed wherever one writes.
    #[test]
    fn plus_and_minus_zoom_except_where_one_writes() {
        let (mut app, mut pointer) = writing_app();
        let (l, plain) = (app.layout, Modifiers::default());
        let at = (l.view.x + 301, l.view.y + 207);
        pointer.move_to(&mut app, at);
        let under = app.point(at.0, at.1).unwrap();
        let shift = Modifiers { shift: true, ..plain };
        for (key, text, modifiers, percent) in [(13, "=", plain, 150), (13, "+", shift, 200), (12, "-", plain, 150), (12, "_", shift, 100), (travel::PAD[0], "", plain, 150), (travel::PAD[1], "", plain, 100)] {
            pointer.key(&mut app, key, text, modifiers);
            go_on(&mut app, 1);
            assert_eq!(app.view.percent(), percent, "{key} {text}");
        }
        for _ in 0..3 { pointer.send(&mut app, Event::KeyPress { ascii: b'=', keycode: 13, modifiers: plain, text: "=".into(), repeat: true }); }
        go_on(&mut app, 1);
        let there = app.point(at.0, at.1).unwrap();
        assert!(app.view.percent() == 300 && (there.0 - under.0).abs().max((there.1 - under.1).abs()) <= 1, "{} {there:?}", app.view.percent());
        let every = |app: &mut App, pointer: &mut Pointer| for (key, text, modifiers) in [(13, "=", plain), (13, "+", shift), (12, "-", plain), (12, "_", shift), (travel::PAD[0], "", plain)] { pointer.key(app, key, text, modifiers); };
        // A text on the canvas.
        pointer.click(&mut app, at);
        every(&mut app, &mut pointer);
        assert_eq!(app.text.as_ref().unwrap().text(), "=+-_");
        app.place_all();
        // The name of a file.
        app.command(SAVE_AS);
        every(&mut app, &mut pointer);
        assert!(app.picker.as_ref().unwrap().name().contains("=+-_"));
        app.picker = None;
        go_on(&mut app, 1);
        assert_eq!(app.view.percent(), 300);
    }

    /// A stroke, a shape, a polygon's corner, and a thing in the hand each go on past the edge of the window, which follows.
    #[test]
    fn a_hand_at_the_edge_takes_the_view_along() {
        for tool in [1, 3, POLYGON, SELECT] {
            let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
            let l = app.layout;
            let at = |x: i32, y: i32| (l.view.x + x, l.view.y + y);
            app.put(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (199, 179)])]);
            app.choose(Choice::Tool(tool));
            // Up and to the left, where no picture had any place.
            pointer.move_to(&mut app, at(150, 140));
            pointer.button(&mut app, true, at(150, 140));
            if tool == POLYGON { pointer.button(&mut app, false, at(150, 140)); }
            go_on(&mut app, 1);
            let out = if tool == POLYGON { at(4, 3) } else { at(-40, -40) };
            pointer.move_to(&mut app, out);
            go_on(&mut app, 60);
            let (x, y) = corner(&app);
            assert!(x < -300 && y < -300, "tool {tool}: {x}, {y}");
            match tool {
                SELECT => { assert_eq!(chosen_place(&app), [100 + x - 150, 100 + y - 140, 100, 80]); }
                POLYGON => { assert_eq!(app.polygon.as_ref().unwrap().points().last(), Some(&(x + 4, y + 3))); }
                _ => { assert_eq!(app.stroke.as_ref().unwrap().last(), Some(&(x, y))); }
            }
            // A step back into the window, and it rests.
            pointer.move_to(&mut app, at(300, 200));
            let before = corner(&app);
            go_on(&mut app, 20);
            assert_eq!(corner(&app), before);
            pointer.button(&mut app, tool == POLYGON, at(300, 200));
            app.place_all();
            assert_eq!(app.undo_depth(), 2, "one step of undo");
            app.action(UNDO);
            assert_eq!(app.canvas().used(), Some(Area::new(100, 100, 100, 80)));
        }
        // A stroke that begins at the edge does not start it off.
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        let l = app.layout;
        for x in 2..8 { if x == 2 { pointer.button(&mut app, true, (l.view.x + 2, l.view.y + 200)); } pointer.move_to(&mut app, (l.view.x + x, l.view.y + 200)); go_on(&mut app, 5); }
        assert_eq!(corner(&app), (0, 0));
    }

    /// Far from the drawing an arrow points back to it, and a click there goes.
    #[test]
    fn an_arrow_and_the_view_menu_lead_back_to_the_drawing() {
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        let l = app.layout;
        app.put(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(-90, -80), (60, 50)])]);
        let arrow = |app: &App| app.travel_nodes().into_iter().find(|n| n.key == "arrow-drawing").map(|n| n.bounds.map(|v| v as i32));
        app.point_back();
        assert!(arrow(&app).is_none(), "some of it shows");
        for far in [(100_000, 0), (-70_000, 3_000_000), (0, -travel_far())] {
            for click in [true, false] {
                app.view.show(far, 100.0);
                assert!(app.point_back().is_some());
                let [x, y, w, h] = arrow(&app).unwrap();
                assert!(x >= l.view.x && y >= l.view.y && x + w <= l.view.right() && y + h <= l.view.bottom());
                if click { pointer.click(&mut app, (x + w / 2, y + h / 2)); } else { app.look_about(travel::GO_THERE, (0, 0)); }
                app.point_back();
                assert!(arrow(&app).is_none() && app.view.area().has((-90, -80)) && app.view.area().has((60, 50)) && app.stroke.is_none(), "{far:?}");
            }
        }
        app.put(pen(&[(9000, 9)], [0; 3]));
        app.look_about(travel::SHOW_ALL, (0, 0));
        assert!(app.view.area().has((-90, -80)) && app.view.area().has((9000, 9)) && app.view.percent() < 10);
        // As far off as one can be, not all of a wider one shows, but some of it does.
        app.put(pen(&[(400_000, 9)], [0; 3]));
        app.look_about(travel::SHOW_ALL, (0, 0));
        assert!(app.point_back().is_none() && arrow(&app).is_none() && app.view.percent() == 5);
        assert_eq!(app.undo_depth(), 3);
    }
    fn travel_far() -> i32 { view::FARTHEST }

    /// Whoever joins starts where the host looks, also where numbers are negative. The host's pointer outside the view is an
    /// arrow with the name, and a click there goes to it.
    #[test]
    fn a_guest_starts_where_the_host_looks_and_follows_the_arrow_to_him() {
        let (mut app, mut pointer) = (canvas_area_app(1), Pointer::new());
        app.stage = None;
        let mut host = collab::Core::host("Father", drawn(vec![figure(4, 5, Style::Both, [20, 20, 220], &[(-5000, -900), (-4950, -900)])]));
        host.look(Sight { at: (-5000, -900), zoom: 64 });
        host.connect(7);
        app.joining = Some(Joining::new(collab::session_fixture(collab::Core::join("Child")), Instant::now()));
        for _ in 0..3 {
            let core = &mut app.joining.as_mut().unwrap().session.core;
            carry(core, 1, &mut host, 7);
            carry(&mut host, 7, core, 1);
        }
        assert!(app.join_on(Instant::now()));
        assert_eq!((app.view.middle().0, app.view.percent(), app.canvas().state()), ((-5000, -900), 25, host.model.canvas.state()));
        // Each draws where the other one does not look.
        app.view.show((-90_000, -7), 100.0);
        let l = app.layout;
        pointer.click(&mut app, centre(l.view));
        host.show(Presence { at: Some((30_000, 800)), tool: 1, width: 5, ..Presence::default() });
        exchange(&mut app, &mut host);
        assert!(app.canvas().state() == host.model.canvas.state() && host.model.canvas.used().unwrap().x <= -90_000);
        app.follow_pointers(Instant::now(), &mut None);
        let node = app.travel_nodes().into_iter().find(|n| n.key == "arrow-0").expect("the host's arrow");
        let [x, y, w, h] = node.bounds.map(|v| v as i32);
        assert!(node.name == "Father" && l.view.contains(x, y) && l.view.contains(x + w - 1, y + h - 1), "{node:?}");
        pointer.click(&mut app, (x + w / 2, y + h / 2));
        assert!(app.view.area().has((30_000, 800)) && app.view.percent() == 100);
        app.follow_pointers(Instant::now(), &mut None);
        assert!(!app.travel_nodes().iter().any(|n| n.key == "arrow-0"));
    }

    /// A picture opens as a drawing, also with what a Gus Kit of before put beside the pixels. Its first save goes to a file
    /// beside it, whose name the tab and the title have from then on, and the picture stays as it was. What is drawn after
    /// New is not saved over a drawing that is there already, and a picture that is too large to open leaves the drawing
    /// as it is.
    #[test]
    fn a_picture_is_saved_as_a_drawing_beside_it_and_stays_as_it_was() {
        let dir = std::env::temp_dir().join(format!("guskit-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let finish = |app: &mut App| { app.start_file_io(); while app.file_busy() { app.settle(); std::thread::yield_now(); } };
        let bmp = gus_image::bmp::encode_bmp_24(904, 710, &[90; 904 * 710 * 3]);
        for (name, photo, moves) in [("Boat.PNG", &include_bytes!("../../tests/fixtures/guskit_moving.png")[..], true), ("photo.bmp", &bmp, false)] {
            let (path, beside) = (dir.join(name), dir.join(name).with_extension("gus"));
            std::fs::write(&path, photo).unwrap();
            let mut app = canvas_area_app(1);
            app.open_file(path.clone());
            finish(&mut app);
            assert_eq!((app.file.as_deref(), app.status(), app.dirty(), app.title().as_str()), (Some(path.as_path()), "", false, name));
            assert!(app.canvas().moves() == moves);
            app.put(pen(&[(-90, 1), (40, 9)], [12, 34, 56]));
            let state = app.canvas().state();
            app.save();
            finish(&mut app);
            let now = beside.file_name().unwrap().to_str().unwrap().to_owned();
            assert_eq!((app.status(), app.status_kind()), (format!("Saved as \u{201c}{now}\u{201d}. \u{201c}{name}\u{201d} stays as it was").as_str(), StatusKind::Success));
            assert_eq!((app.file.as_deref(), app.dirty(), app.title(), names(&app)), (Some(beside.as_path()), false, now.clone(), vec![now]));
            assert!(std::fs::read(&path).unwrap() == photo && picture_in(&beside).state() == state);
            app.put(pen(&[(-90, 9), (40, 1)], [12, 34, 56]));
            app.save();
            finish(&mut app);
            assert_eq!((app.status(), app.dirty(), app.asking.is_some()), ("Saved", false, false));
            app.action(NEW);
            assert!(app.file.is_none() && app.canvas().is_empty());
            app.put(pen(&[(5, 5), (7, 5)], [7, 8, 9]));
            let (state, undo) = (app.canvas().state(), app.undo_depth());
            // Only the header of a picture of 30 megapixels.
            let mut large = vec![0; 54];
            large[..2].copy_from_slice(b"BM");
            for (at, n) in [(14, 40u32), (18, 6000), (22, 5000)] { large[at..at + 4].copy_from_slice(&n.to_le_bytes()); }
            std::fs::write(dir.join("large.bmp"), &large).unwrap();
            app.open_file(dir.join("large.bmp"));
            finish(&mut app);
            assert!(app.status().contains("too large"), "{}", app.status());
            assert_eq!((app.canvas().state(), app.undo_depth(), app.file.is_none(), app.dirty()), (state, undo, true, true));
            // Beside the photo is a drawing by now, which is asked about.
            let there = std::fs::read(&beside).unwrap();
            app.save_named(path.clone(), Over::Ask);
            finish(&mut app);
            assert!(app.asking.is_some() && app.dirty() && std::fs::read(&beside).unwrap() == there && std::fs::read(&path).unwrap() == photo);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// The middle of each button is where the page says it is, at either scale, and chooses what it says.
    #[test]
    fn every_tool_is_chosen_by_the_middle_of_its_button_at_either_scale() {
        for scale in [1, 2] {
            let (mut app, mut pointer) = (canvas_area_app(scale), Pointer::new());
            let nodes = app.panel.nodes(app.chosen(), app.logical_window(), Theme::active());
            for (i, name) in NAMES.iter().enumerate() {
                let b = nodes.iter().find(|n| n.key == format!("tool-{name}")).unwrap().bounds.map(|v| v as i32 * scale as i32);
                assert_eq!([b[0], b[1], b[2], b[3]], [app.layout.tools[i].x, app.layout.tools[i].y, app.layout.tools[i].w, app.layout.tools[i].h]);
                app.tool = (i + 1) % NAMES.len();
                pointer.click(&mut app, (b[0] + b[2] / 2, b[1] + b[3] / 2));
                assert_eq!(app.tool, i, "{name} at scale {scale}");
            }
        }
    }

    #[test]
    fn nothing_is_not_saved_and_too_much_for_a_picture_is_saved_whole_and_exported_smaller() {
        let dir = std::env::temp_dir().join(format!("guskit-large-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let finish = |app: &mut App| { app.start_file_io(); while app.file_busy() { app.settle(); std::thread::yield_now(); } };
        let mut app = canvas_area_app(1);
        // What was drawn and wiped out leaves nothing either.
        for ops in [Vec::new(), pen(&[(50, 50), (90, 60)], [9; 3])] {
            app.put(ops);
            if !app.canvas().is_empty() { app.put(collab::stroke(ERASER, 40, Style::Outline, app.canvas().base(), &[(50, 50), (90, 60)])); }
            for action in [SAVE, SAVE_AS, EXPORT] {
                app.message.clear();
                app.action(action);
                assert!(app.status() == NOTHING && app.status_kind() == StatusKind::Note && app.picker.is_none() && !app.file_busy() && !app.dirty());
            }
        }
        app.put(pen(&[(-20_000, 3)], [200, 0, 0]));
        app.put(pen(&[(80_000, 500)], [0, 0, 200]));
        let state = app.canvas().state();
        let export = |app: &mut App| { app.action(EXPORT); app.picker_event(PickerEvent::Save(dir.join("dots.png").into_os_string().into_vec())); finish(app); };
        export(&mut app);
        let asking = app.asking.as_ref().expect("it says that the drawing is too large");
        let says = format!("{:?}", asking.dialog.tree_nodes("asking", None, app.logical_window()));
        assert!(says.contains("100,001 by 498") && says.contains("Export Smaller Picture"), "{says}");
        app.answer(DialogEvent::Chose(Asking::CANCEL));
        assert!(app.asking.is_none() && std::fs::read_dir(&dir).unwrap().count() == 0 && app.dirty());
        export(&mut app);
        app.answer(DialogEvent::Chose(Asking::DO));
        finish(&mut app);
        // An export is no save.
        assert_eq!((app.file.as_deref(), app.status(), app.status_kind(), app.dirty()), (None, "Exported \u{201c}dots.png\u{201d}", StatusKind::Success, true));
        let png = std::fs::read(dir.join("dots.png")).unwrap();
        let image = gus_image::png::decode(&png).unwrap();
        assert!(image.width > 8000 && image.width <= 16_384, "{}", image.width);
        // Another file there is asked about in the picker, and kept as a version.
        app.put(pen(&[(80_000, 90)], [0, 0, 200]));
        app.action(EXPORT);
        app.picker_event(PickerEvent::Save(dir.join("dots.png").into_os_string().into_vec()));
        finish(&mut app);
        app.answer(DialogEvent::Chose(Asking::DO));
        finish(&mut app);
        assert!(app.picker.as_ref().is_some_and(FilePicker::asking) && std::fs::read(dir.join("dots.png")).unwrap() == png);
        app.picker_event(PickerEvent::Cancel);
        assert!(app.picker.is_none() && app.dirty() && app.file.is_none());
        app.action(UNDO);

        app.save_named(dir.join("dots.gus"), Over::Ask);
        finish(&mut app);
        assert_eq!((app.file.as_deref(), app.status(), app.dirty()), (Some(dir.join("dots.gus").as_path()), "Saved", false));
        app.action(NEW);
        app.close_page(0);
        app.open_file(dir.join("dots.gus"));
        finish(&mut app);
        assert_eq!(app.canvas().state(), state);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// What can be read of a damaged file is offered, and opens as a new drawing, so that no save goes over the file.
    #[test]
    fn what_is_left_of_a_damaged_drawing_opens_as_a_new_one() {
        let dir = std::env::temp_dir().join(format!("guskit-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cat.gus");
        let mut file = file_io::pack(&photo(), file_io::Look::default()).unwrap();
        // The last part, which says how many things there are.
        file.truncate(file.len() - 21);
        std::fs::write(&path, &file).unwrap();
        let mut app = canvas_area_app(1);
        for choice in [Asking::CANCEL, Asking::DO] {
            app.open_file(path.clone());
            app.start_file_io();
            while app.file_busy() { app.settle(); std::thread::yield_now(); }
            assert_eq!(app.asking.as_ref().map(|asking| asking.dialog.title()), Some("\u{201c}cat.gus\u{201d} is damaged"));
            app.answer(DialogEvent::Chose(choice));
        }
        assert!(app.canvas().same(&photo()) && app.file.is_none() && app.dirty() && names(&app) == ["cat (what is left)"]);
        assert_eq!(app.status_kind(), StatusKind::Note);
        assert!(std::fs::read(&path).unwrap() == file);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_others_hear_of_the_pointer_and_the_stroke_at_most_every_33_ms() {
        use libcollab::{host::VERSION, queue::{SendError, Transport}, wire::{decode, encode, Message}};
        struct Sent(Vec<u8>);
        impl Transport for Sent {
            type Error = ();
            fn send(&mut self, _: u32, bytes: &[u8]) -> Result<usize, SendError<()>> { self.0.extend_from_slice(bytes); Ok(bytes.len()) }
        }
        let mut app = canvas_area_app(1);
        app.session = Some(collab::session_fixture(collab::Core::host("Host", Drawing::default())));
        let start = Instant::now();
        let tell = |app: &mut App, ms: u64, at: (i32, i32), over: bool| {
            let at = (app.layout.view.x + at.0, app.layout.view.y + at.1);
            app.tell(start + std::time::Duration::from_millis(ms), at, over);
            let core = &mut app.session.as_mut().unwrap().core;
            let mut sent = Sent(Vec::new());
            while core.pending(7) { core.flush(7, &mut sent); }
            core.queues.seen(7, 0);
            let mut told = Vec::new();
            while let Some((message, used)) = decode(&sent.0).unwrap() {
                sent.0.drain(..used);
                if let Message::Presence { peer: 0, presence } = message { told.push((presence.at, presence.points)); }
            }
            told
        };
        assert_eq!(tell(&mut app, 0, (5, 6), false), []);
        let core = &mut app.session.as_mut().unwrap().core;
        core.connect(7);
        core.receive(7, &encode(&Message::Hello { version: VERSION, name: b"Guest".to_vec() }).unwrap());
        assert_eq!(tell(&mut app, 100, (5, 6), false), [], "a join brings no news of a pointer that rests");
        assert_eq!(tell(&mut app, 110, (7, 6), false), [(Some((7, 6)), vec![])]);
        assert_eq!(tell(&mut app, 120, (8, 6), false), []);
        assert_eq!(tell(&mut app, 130, (9, 6), false), []);
        assert_eq!(tell(&mut app, 143, (9, 6), false), [(Some((9, 6)), vec![])]);
        app.stroke = Some(vec![(9, 6), (10, 6), (12, 6)]);
        assert_eq!(tell(&mut app, 180, (12, 6), false), [(Some((12, 6)), vec![(9, 6), (10, 6), (12, 6)])]);
        app.stroke = None;
        assert_eq!(tell(&mut app, 181, (12, 6), false), [(Some((12, 6)), vec![])], "a stroke's end does not wait");
        assert_eq!(tell(&mut app, 300, (12, 6), true), [(None, vec![])], "a menu lies over the image");
        assert_eq!(tell(&mut app, 400, (12, 6), true), []);
        // Where a hand took hold, and where it is now.
        (app.tool, app.jiggle.held) = (PULL, Some(((3, 4), (12, 6))));
        assert_eq!(tell(&mut app, 500, (12, 6), false), [(Some((12, 6)), vec![(3, 4), (12, 6)])]);
        app.jiggle.held = None;
        // A stroke of any length fits a message, from its press to where it is now.
        let long: Vec<Point> = (0..5000).map(|i| (i % 300, i / 300)).collect();
        let points = collab::in_progress(1, &long);
        assert!(points.len() <= libcollab::wire::MAX_POINTS && points[0] == (0, 0) && points.last() == Some(&(199, 16)));
    }

    #[test]
    fn ended_sessions_allow_another_one_without_losing_the_canvas() {
        for end in [None, Some(libcollab::wire::Message::Bye)] {
            let mut app = canvas_area_app(1);
            app.joining = Some(Joining::new(collab::session_fixture(collab::Core::join("Peer")), Instant::now()));
            app.action(JOIN_SESSION);
            assert!(app.session_dialog.is_none(), "one join at a time");
            app.joining = None;
            let mut host = joined(&mut app);
            app.action(HOST_SESSION);
            assert!(app.session_dialog.is_none(), "nobody hosts another's drawing");
            app.put(pen(&[(1, 1)], [3, 4, 5]));
            exchange(&mut app, &mut host);
            let digest = app.canvas().digest();
            let core = &mut app.session.as_mut().unwrap().core;
            match end {
                None => core.closed(1, "send"),
                Some(message) => core.receive(1, &libcollab::wire::encode(&message).unwrap()),
            }
            assert_eq!(core.model.state, "disconnected");
            for action in [HOST_SESSION, JOIN_SESSION] {
                app.action(action);
                assert!(app.session_dialog.take().is_some() && app.canvas().digest() == digest);
            }
        }
    }

    #[test]
    fn session_dialog_scaled_centres_focus_the_drawn_fields() {
        let mut app = canvas_area_app(2);
        let mut menu = menu();
        app.action(JOIN_SESSION);
        // A press at the centre of a field's published (device) bounds focuses that field.
        for key in ["session-name", "session-address"] {
            let r = session_node(&app, key).bounds;
            let event = Delivered { serial:1, time_ns:1, clicks:1, modifiers: breengel::Modifiers::default(), num_lock: false, event:Event::MouseButton {
                button:breengel::buttons::LEFT, pressed:true, x:(r[0]+r[2]/2) as i32, y:(r[1]+r[3]/2) as i32 } };
            handle(&mut app, &mut menu, &event);
            for other in ["session-name", "session-address"] {
                assert_eq!(session_node(&app, other).flags.contains(&breengel::tree::Flag::Focused), other == key, "{key}: {other}");
            }
        }
    }

    /// A published node of the open session dialog.
    fn session_node(app: &App, key: &str) -> breengel::tree::Node {
        let dialog = app.session_dialog.as_ref().unwrap();
        dialog.nodes(&app.message, app.logical_window(), app.layout.scale).into_iter().find(|n| n.key == key).unwrap()
    }

    #[test]
    fn session_dialog_inserts_physical_printable_keys_once() {
        let mut app = canvas_area_app(1);
        let mut menu = menu();
        app.action(JOIN_SESSION);
        // bwm sends KeyPress, Text and KeyRelease for a physical printable key.
        for (keycode, ascii) in [(2, b'1'), (11, b'0'), (52, b'.'), (11, b'0'),
            (52, b'.'), (3, b'2'), (52, b'.'), (3, b'2'), (15, b'\t'),
            (25, b'P'), (18, b'e'), (18, b'e'), (19, b'r')]
        {
            let modifiers = Modifiers { shift: ascii.is_ascii_uppercase(), ..Modifiers::default() };
            for event in [
                Event::KeyPress { keycode, ascii, text:(ascii as char).to_string(), modifiers, repeat:false },
                Event::Text { text:(ascii as char).to_string() },
                Event::KeyRelease { keycode, modifiers },
            ] {
                handle(&mut app, &mut menu, &Delivered { serial:1,time_ns:1,clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false, event });
            }
        }
        let dialog = app.session_dialog.as_mut().unwrap();
        let (address, name) = (dialog.address().to_owned(), dialog.name().to_owned());
        assert_eq!((address.as_str(), name.as_str()), ("10.0.2.2", "Peer"));
        assert_eq!(dialog.model.submit(&address, &name),
            session_dialog::Outcome::Start(false, [10, 0, 2, 2], 7890, "Peer".into()));
    }

    #[test]
    fn session_dialog_rejects_bad_address_after_tab_and_enter_text() {
        let mut app = canvas_area_app(1);
        let mut menu = menu();
        app.action(JOIN_SESSION);
        // App::type_text sends one TEXT source (libuitest app.rs/pointer_live.rs).
        // bwm/input_keys.rs emits Key, Text, then KeyRelease for key(15/28).
        // breengel/event.rs decodes CR's KeyPress ascii as 0, keeping its text.
        let events = [
            Event::Text { text: "bad address".into() },
            Event::KeyPress { keycode:15,ascii:b'\t',text:"\t".into(),modifiers:Modifiers::default(),repeat:false },
            Event::Text { text: "\t".into() },
            Event::KeyRelease { keycode:15,modifiers:Modifiers::default() },
            Event::Text { text: "Peer".into() },
            Event::KeyPress { keycode:28,ascii:0,text:"\r".into(),modifiers:Modifiers::default(),repeat:false },
            Event::Text { text: "\r".into() },
            Event::KeyRelease { keycode:28,modifiers:Modifiers::default() },
        ];
        for (index, event) in events.into_iter().enumerate() {
            handle(&mut app, &mut menu, &Delivered { serial:index as u64 + 1,time_ns:1,clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false, event });
        }
        let dialog = app.session_dialog.as_ref().unwrap();
        assert_eq!(session_node(&app, "session-dialog").value["status"], "Enter a valid IPv4 address",
            "address={:?}, name={:?}", dialog.address(), dialog.name());
        assert_eq!(dialog.dialog.error(), Some("Enter a valid IPv4 address"), "the reason shows in the dialog");
        assert_eq!((dialog.address(), dialog.name()), ("bad address", "Peer"));
        assert!(session_node(&app, "session-name").flags.contains(&breengel::tree::Flag::Focused));
        assert!(app.session.is_none());
    }

    /// Escape gives up an image that is still being read, which then does not arrive. It does not
    /// stop a save.
    #[test]
    fn escape_gives_up_an_open_and_never_a_save() {
        let dir = std::env::temp_dir().join(format!("guskit-give-up-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("drawing.gus");
        let mut app = unsaved_app(path.clone()).0;
        let mut menu = menu();
        let mut escape = |app: &mut App| handle(app, &mut menu, &Delivered { serial: 1, time_ns: 1, clicks: 0, modifiers: breengel::Modifiers::default(), num_lock: false,
            event: Event::KeyPress { keycode: 1, ascii: 27, text: "\u{1b}".into(), modifiers: Modifiers::default(), repeat: false } });
        app.save();
        app.start_file_io();
        escape(&mut app);
        assert!(app.file_busy(), "the save goes on");
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        assert_eq!(app.status_kind(), StatusKind::Success);
        app.stroke = Some(vec![(2, 2)]);
        app.finish_stroke();
        let digest = app.canvas().digest();
        std::fs::copy(path, dir.join("other.gus")).unwrap();
        app.open_file(dir.join("other.gus"));
        assert_eq!((app.status(), app.status_kind()), ("Loading", StatusKind::Note));
        app.start_file_io();
        assert!(escape(&mut app) == Handled::Redraw && !app.file_busy());
        assert!(!app.settle() && app.canvas().digest() == digest && app.status().is_empty());
        // The file comes in a tab of its own, and the one that said so is done with it.
        app.open_file(dir.join("other.gus"));
        app.start_file_io();
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        assert!(app.tabs.front == 1 && app.turn_to(0) && app.canvas().digest() == digest && app.status().is_empty(), "{}", app.status());
        app.open_file(dir.join("missing.gus"));
        app.start_file_io();
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        assert_eq!(app.status_kind(), StatusKind::Error);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An app with a drawn-on image saved as `file`, its keys sent as bwm sends them, with the
    /// file worker driven to completion after each.
    fn unsaved_app(file: PathBuf) -> (App, MenuBar) {
        let mut app = App::new(Layout::new(2, 1600, 1200), (1600, 1200));
        (app.stage, app.file) = (Some((8, 8)), Some(file));
        app.look_home();
        app.history.push(drawn(pen(&[(1, 1)], [9, 9, 9])));
        (app, menu())
    }
    /// A key press with the text the compositor attaches: Command D's "d", Control D's 0x04.
    fn press(app: &mut App, menu: &mut MenuBar, keycode: u32, modifiers: Modifiers, text: &str) {
        let event = Delivered { serial:1, time_ns:1, clicks:0, modifiers, num_lock: false, event:Event::KeyPress { ascii:0, keycode, modifiers, text:text.into(), repeat:false } };
        handle(app, menu, &event);
        app.start_file_io();
        while app.file_busy() { app.poll_file_io(); std::thread::yield_now(); }
        app.settle_question();
    }

    /// Escape is Cancel and keeps the window; Command D is Don't Save and quits
    /// without writing; Return is Save, which writes the file and then quits.
    #[test]
    fn unsaved_changes_answer_cancel_dont_save_and_save() {
        let dir = std::env::temp_dir().join(format!("guskit-unsaved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("drawing.gus");
        let command = Modifiers { logo: true, ..Modifiers::default() };
        let (mut app, mut menu) = unsaved_app(path.clone());
        app.request_quit();
        let asked = app.confirm.as_ref().expect("a dirty drawing asks before quitting");
        assert_eq!(asked.dialog.title(), "Save changes to \u{201c}drawing.gus\u{201d}?");
        press(&mut app, &mut menu, 1, Modifiers::default(), "");
        assert!(app.confirm.is_none() && !app.quit, "Cancel keeps the drawing open");
        app.request_quit();
        press(&mut app, &mut menu, 32, command, "d");
        assert!(app.quit && !path.exists(), "Don't Save quits without writing");
        let (mut app, mut menu) = unsaved_app(path.clone());
        app.request_quit();
        press(&mut app, &mut menu, 28, Modifiers::default(), "");
        assert!(app.quit, "Save then quits");
        assert!(std::fs::read(&path).unwrap().starts_with(b"\x89GUS"));
        assert!(!app.dirty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A new drawing nobody has touched closes with no question, and a name the
    /// person chose not to give is no error.
    #[test]
    fn an_untouched_new_drawing_and_a_cancelled_name_bring_no_complaint() {
        let (mut app, mut menu) = unsaved_app(PathBuf::from("/nowhere/drawing.gus"));
        app.action(NEW);
        app.close_page(0);
        assert!(app.confirm.is_none() && app.file.is_none() && !app.dirty());
        app.history.push(drawn(pen(&[(1, 1)], [9, 9, 9])));
        app.request_quit();
        press(&mut app, &mut menu, 28, Modifiers::default(), "");
        assert!(app.picker.is_some(), "Save asks for a name");
        app.picker_event(PickerEvent::Cancel);
        let q = app.confirm.as_ref().expect("the question is back");
        assert!(q.shown() && q.dialog.error().is_none(), "{:?}", q.dialog.error());
        app.step(unsaved::Step::Dismiss);
        app.action(NEW);
        app.close_page(0);
        app.request_quit();
        assert!(app.quit && app.confirm.is_none(), "an untouched new drawing closes at once");
    }

    /// Save over a file that holds another drawing asks. Cancel brings back the question that asked
    /// for the save, Return keeps both and goes on under the new name, and Replace keeps the old
    /// drawing among the versions.
    #[test]
    fn save_asks_before_it_replaces_another_drawing_and_keeps_both_by_default() {
        let dir = std::env::temp_dir().join(format!("guskit-save-asks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cat.gus");
        std::fs::write(&path, b"theirs").unwrap();
        let plain = Modifiers::default();
        let command = Modifiers { logo: true, ..plain };
        let (mut app, mut menu) = unsaved_app(path.clone());
        app.request_quit();
        press(&mut app, &mut menu, 28, plain, "");
        let asked = |app: &App| app.asking.as_ref().map(|asking| asking.dialog.title().to_owned());
        assert_eq!(asked(&app).as_deref(), Some("\u{201c}cat.gus\u{201d} already exists. Do you want to replace it?"));
        press(&mut app, &mut menu, 1, plain, "");
        assert!(asked(&app).is_none() && !app.quit && app.confirm.as_ref().is_some_and(|q| q.shown() && q.dialog.error().is_none()));
        press(&mut app, &mut menu, 1, plain, "");
        assert!(app.confirm.is_none(), "Cancel again keeps the drawing open");

        press(&mut app, &mut menu, 31, command, "s");
        press(&mut app, &mut menu, 28, plain, "");
        assert_eq!((app.file.as_deref(), app.status(), app.dirty()), (Some(dir.join("cat 2.gus").as_path()), "Saved", false));
        assert_eq!(std::fs::read(&path).unwrap(), b"theirs");

        let (mut app, mut menu) = unsaved_app(path.clone());
        app.request_quit();
        press(&mut app, &mut menu, 28, plain, "");
        app.answer(DialogEvent::Chose(replace::REPLACE));
        app.start_file_io();
        while app.file_busy() { app.settle(); std::thread::yield_now(); }
        app.settle();
        assert!(app.quit, "the save it asked for is done: {}", app.status());
        let kept: Vec<_> = std::fs::read_dir(dir.join(versions::FOLDER)).unwrap().map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect();
        assert_eq!(kept, [b"theirs"]);
        assert!(std::fs::read(&path).unwrap().starts_with(b"\x89GUS"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Save over the file this window opened or saved asks nothing while the file holds that, and
    /// keeps the opened drawing among the versions, once for each time it is opened. A file somebody
    /// else saved and another drawing's file ask.
    #[test]
    fn save_over_its_own_file_asks_nothing_and_keeps_the_opened_drawing_once() {
        let dir = std::env::temp_dir().join(format!("guskit-own-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, other) = (dir.join("cat.gus"), dir.join("dog.gus"));
        let finish = |app: &mut App| { app.start_file_io(); while app.file_busy() { app.settle(); std::thread::yield_now(); } };
        // Each stroke is a pixel no other has drawn.
        let mut drawn = 0;
        let mut draw = |app: &mut App| { drawn += 1; app.stroke = Some(vec![(drawn % 8, drawn / 8)]); app.finish_stroke(); };
        let save = |app: &mut App| { app.action(SAVE); finish(app); app.asking.is_none() && !app.dirty() };
        let names = |dir: &Path| { let mut n: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); n.sort(); n };
        let versions = || names(&dir.join(versions::FOLDER)).len();
        let holds = |path: &Path, app: &App| {
            let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(path.into()).run() else { panic!("{path:?}") };
            image.state() == app.canvas().state()
        };

        let (mut app, _) = unsaved_app(path.clone());
        assert!(save(&mut app));
        for _ in 0..3 {
            draw(&mut app);
            assert!(save(&mut app), "a save over our own save asked");
            assert_eq!((names(&dir), holds(&path, &app)), (vec!["cat.gus".to_owned()], true));
        }

        for opened in 1..3 {
            let before = std::fs::read(&path).unwrap();
            app.action(NEW);
            app.close_page(0);
            app.open_file(path.clone());
            finish(&mut app);
            assert!(save(&mut app), "the opened drawing, unchanged");
            assert_eq!(std::fs::read(&path).unwrap(), before);
            for _ in 0..2 {
                draw(&mut app);
                assert!(save(&mut app), "a save over the opened file asked");
                assert_eq!((versions(), names(&dir).len(), holds(&path, &app)), (opened, 2, true));
            }
            let kept: Vec<_> = names(&dir.join(versions::FOLDER)).iter().map(|n| std::fs::read(dir.join(versions::FOLDER).join(n)).unwrap()).collect();
            assert!(kept.contains(&before), "the opened drawing was not kept");
        }

        // Somebody else saves there; Cancel, and the next save asks again.
        let ours = std::fs::read(&path).unwrap();
        std::fs::write(&path, b"theirs").unwrap();
        draw(&mut app);
        for _ in 0..2 {
            assert!(!save(&mut app));
            app.answer(DialogEvent::Chose(replace::CANCEL));
        }
        assert_eq!((std::fs::read(&path).unwrap(), versions()), (b"theirs".to_vec(), 2));

        // Another drawing's file asks, also when it holds the bytes this one's file held.
        std::fs::write(&path, &ours).unwrap();
        std::fs::write(&other, &ours).unwrap();
        app.save_named(other.clone(), Over::Ask);
        finish(&mut app);
        assert!(app.asking.is_some() && std::fs::read(&other).unwrap() == ours);
        app.answer(DialogEvent::Chose(replace::CANCEL));
        assert!(save(&mut app), "its own file is as it was");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A drawing nobody saved has one file among the versions, written at once and then at most once
    /// a minute, and the last state of each drawing stays there. An empty canvas leaves nothing.
    #[test]
    fn unsaved_drawings_leave_their_last_state_among_the_versions() {
        let dir = std::env::temp_dir().join(format!("guskit-keeper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = dir.join(versions::FOLDER);
        let (mut app, _) = unsaved_app(PathBuf::from("/nowhere/cat.gus"));
        app.keeper = Keeper::new(folder.clone());
        let finish = |app: &mut App| app.keeper.finish().unwrap();
        let states = || -> Vec<(String, [u8; 32])> {
            let mut found: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().map(|e| {
                let path = e.unwrap().path();
                let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(path.clone()).run() else { panic!("{path:?}") };
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name.split(" (").next().unwrap().to_owned(), image.digest())
            }).collect();
            found.sort();
            found
        };
        let draw = |app: &mut App, y: i32| { app.stroke = Some(vec![(2, y)]); app.finish_stroke(); app.canvas().digest() };
        let first = app.canvas().digest();
        app.settle();
        finish(&mut app);
        assert_eq!(states(), [("cat".into(), first)], "the first unsaved change");
        let second = draw(&mut app, 3);
        app.settle();
        finish(&mut app);
        assert_eq!(states(), [("cat".into(), first)], "not again within the minute");
        app.action(NEW);
        finish(&mut app);
        assert_eq!(states(), [("cat".into(), second)], "the last state is in the same file once another tab comes to the front");
        app.settle();
        app.action(NEW);
        finish(&mut app);
        assert_eq!(states().len(), 1, "an empty canvas leaves nothing");
        // Each tab has a copy of its own, and Don't Save leaves the last state there.
        app.put(pen(&[(1, 5)], [0; 3]));
        let third = app.canvas().digest();
        app.action(CLOSE);
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
        finish(&mut app);
        assert_eq!((states(), app.tabs.pages.len()), (vec![("Unsaved drawing".into(), third), ("cat".into(), second)], 2));

        // What somebody else hosted is kept once the session ends.
        let mut host = joined(&mut app);
        app.put(pen(&[(1, 6)], [0; 3]));
        exchange(&mut app, &mut host);
        app.settle();
        finish(&mut app);
        assert_eq!(states().len(), 2, "another's drawing is not this user's to keep");
        let last = app.canvas().digest();
        app.session.as_mut().unwrap().core.closed(1, "disconnected");
        app.keep();
        finish(&mut app);
        let mut expected = vec![("Unsaved drawing".to_owned(), third), ("Unsaved drawing".to_owned(), last), ("cat".to_owned(), second)];
        expected.sort();
        assert_eq!(states(), expected);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// White slime on white paper is a drawing, though its pixels are as white as the paper's. Its version
    /// goes on moving, and is a drawing's file also when the drawing was opened from a picture.
    #[test]
    fn white_slime_on_white_paper_is_kept() {
        let dir = std::env::temp_dir().join(format!("guskit-white-slime-{}", std::process::id()));
        for (file, version) in [(None, "Unsaved drawing ("), (Some("cat.bmp"), "cat ("), (Some("cat.PNG"), "cat (")] {
            let _ = std::fs::remove_dir_all(&dir);
            let mut app = canvas_area_app(1);
            app.file = file.map(|name| dir.with_file_name(name));
            app.keeper = Keeper::new(dir.clone());
            app.put(collab::stroke(4, 1, Style::Filled, canvas::textures::Paint { texture: 10, color: [255; 3] }, &[(100, 100), (150, 100)]));
            app.request_quit();
            app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
            app.keeper.finish().unwrap();
            let kept: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().map(|e| e.unwrap().path()).collect();
            assert!(app.quit && kept.len() == 1, "{kept:?}");
            let name = kept[0].file_name().unwrap().to_str().unwrap();
            assert!(name.starts_with(version) && name.ends_with(".gus"), "{name}");
            let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(kept[0].clone()).run() else { panic!("{kept:?}") };
            assert!(image.same(app.canvas()), "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The last state of a drawing that closed is nowhere but in its copy. While that cannot be written, as on a full disk, it
    /// waits in memory, and Quit does not take it along unasked.
    #[test]
    fn a_closed_drawing_whose_copy_cannot_be_written_is_written_later() {
        let dir = std::env::temp_dir().join(format!("guskit-no-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let folder = dir.join(versions::FOLDER);
        std::fs::write(&folder, "in its place").unwrap();
        let (mut app, _) = unsaved_app(PathBuf::from("/nowhere/cat.gus"));
        app.keeper = Keeper::new(folder.clone());
        let drawn = app.canvas().state();
        let settled = |app: &mut App, said: &str| while !app.status().contains(said) { app.settle(); std::thread::yield_now(); };
        app.action(NEW);
        app.request_close(0);
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
        assert_eq!(app.tabs.pages.len(), 1);
        settled(&mut app, "waits here");
        app.request_quit();
        assert!(!app.quit && app.status().contains("Quit again") && app.status_kind() == StatusKind::Error, "{}", app.status());
        // Another one that came before that was on the screen is no answer to it.
        app.request_quit();
        assert!(!app.quit);
        // What is drawn after that is nowhere either, and Gus Kit has not said so yet.
        app.said.clone_from(&app.message);
        app.put(pen(&[(2, 5)], [0; 3]));
        for _ in 0..2 {
            app.request_quit();
            app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
            assert!(!app.quit);
        }
        for way in [NEW, CLOSE] {
            if way == NEW { app.request_quit(); } else { app.put(pen(&[(5, 2)], [0; 3])); app.action(CLOSE); }
            app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
            assert!(!app.quit && app.tabs.pages.len() == 1 && app.status().contains("Quit again"), "{}", app.status());
        }
        let more = app.canvas().state();
        // It can be written now.
        std::fs::remove_file(&folder).unwrap();
        app.request_quit();
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
        assert!(app.quit);
        assert_eq!(copies(&folder), [("Unsaved drawing".into(), more), ("cat".into(), drawn)]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// The names and the states of the drawings in a folder of versions.
    fn copies(folder: &Path) -> Vec<(String, [u8; 32])> {
        let mut found: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| {
            let path = e.unwrap().path();
            let Ok(file_io::Completion::Opened { image, .. }) = file_io::Request::Open(path.clone()).run() else { panic!("{path:?}") };
            (path.file_name().unwrap().to_string_lossy().split(" (").next().unwrap().to_owned(), image.state())
        }).collect();
        found.sort();
        found
    }
    /// The user hears of a copy for which there is no thread, and the end of the program writes it all the same: that of a
    /// closed drawing, and that of an open one.
    #[test]
    fn a_copy_without_a_thread_is_written_before_the_end() {
        let dir = std::env::temp_dir().join(format!("guskit-no-thread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut app, _) = unsaved_app(PathBuf::from("/nowhere/cat.gus"));
        app.keeper = Keeper::new(dir.clone());
        let drawn = app.canvas().state();
        keeper::NO_THREAD.set(true);
        app.action(NEW);
        app.request_close(0);
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
        while !app.status().contains("waits here") { app.settle(); }
        app.put(pen(&[(2, 5)], [0; 3]));
        let more = app.canvas().state();
        app.request_quit();
        app.answer(DialogEvent::Chose(libbui::widget::dialog::unsaved::DONT_SAVE));
        assert!(app.quit, "{}", app.status());
        assert_eq!(copies(&dir), [("Unsaved drawing".into(), more), ("cat".into(), drawn)]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A save that fails keeps the window open, and the question shows why.
    #[test]
    fn a_failed_save_keeps_the_window_and_shows_the_reason() {
        let dir = std::env::temp_dir().join(format!("guskit-unsaved-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut app, mut menu) = unsaved_app(dir.join("missing/drawing.gus"));
        app.request_quit();
        press(&mut app, &mut menu, 28, Modifiers::default(), "");
        assert!(!app.quit, "a failed save keeps the window");
        let q = app.confirm.as_ref().expect("the question stays");
        assert!(q.shown() && q.phase == unsaved::Phase::Asking);
        assert!(q.dialog.error().is_some_and(|e| e.contains("drawing.gus")), "{:?}", q.dialog.error());
        // The question still answers: Control D, Don't Save on a PC keyboard, now quits.
        press(&mut app, &mut menu, 32, Modifiers { ctrl: true, ..Modifiers::default() }, "\u{4}");
        assert!(app.quit);
    }

    /// Join leaves unsaved work in its tab and so asks nothing. A close over the Host form asks, and the question, not the
    /// form, takes Return.
    #[test]
    fn a_close_over_the_session_form_asks_and_the_question_takes_the_keys() {
        let dir = std::env::temp_dir().join(format!("guskit-join-ask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("drawing.gus");
        let (mut app, mut menu) = unsaved_app(path.clone());
        app.action(JOIN_SESSION);
        assert!(app.session_dialog.take().is_some_and(|d| d.dialog.title() == "Join a Session") && app.confirm.is_none());
        app.action(HOST_SESSION);
        handle(&mut app, &mut menu, &Delivered { serial:1, time_ns:1, clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false, event:Event::CloseRequested });
        assert!(app.confirm.is_some() && app.session_dialog.is_none(), "the question takes the form's place");
        press(&mut app, &mut menu, 28, Modifiers::default(), "");
        assert!(app.quit && app.session.is_none(), "Return answered the question: Save, then quit");
        assert!(std::fs::read(&path).unwrap().starts_with(b"\x89GUS"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A picker that listed ~/Shared by the link itself would show the share as a file.
    #[test]
    fn picker_starts_at_home_and_lists_a_folder_link_as_a_folder() {
        let dir = std::env::temp_dir().join(format!("guskit-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("share")).unwrap();
        std::os::unix::fs::symlink(dir.join("share"), dir.join("home-Shared")).unwrap();
        std::os::unix::fs::symlink(dir.join("missing"), dir.join("dangling")).unwrap();
        assert_eq!(App::start_directory(None, Some(dir.clone().into())), dir);
        assert_eq!(App::start_directory(Some(Path::new("/elsewhere/a.gus")), Some(dir.clone().into())), Path::new("/elsewhere"));
        assert_eq!(App::start_directory(Some(Path::new("a.gus")), None), Path::new("."));
        let entries = breengel::folders::read(dir.as_os_str().as_bytes()).unwrap();
        let is_dir = |name: &[u8]| entries.iter().find(|e| e.name == name).map(|e| e.is_dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((is_dir(b"home-Shared"), is_dir(b"dangling")), (Some(true), Some(false)));
    }

    /// Save As through the window's own events, as bwm sends them: a key press, then its text.
    /// The name's stem is selected, so typing replaces it and keeps the extension; a name with a
    /// slash saves into that folder; an existing name asks first; another extension is refused.
    #[test]
    fn save_as_keeps_the_extension_asks_before_replacing_and_refuses_other_kinds() {
        let dir = std::env::temp_dir().join(format!("guskit-save-as-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let mut app = canvas_area_app(1);
        app.put(pen(&[(1, 1)], [9, 9, 9]));
        app.file = Some(dir.join("a.gus"));
        let mut menu = menu();
        // The main loop's work between events: the picker's folder reads, then the file write.
        let settle = |app: &mut App| {
            for _ in 0..2000 {
                app.poll_picker();
                if !app.picker.as_ref().is_some_and(FilePicker::loading) { break; }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            app.poll_picker();
            app.start_file_io();
            while app.file_busy() { app.poll_file_io(); std::thread::yield_now(); }
        };
        let key = |app: &mut App, menu: &mut MenuBar, keycode, text: &str, modifiers| {
            let press = Event::KeyPress { ascii: text.bytes().next().unwrap_or(0), keycode, modifiers, text: text.into(), repeat: false };
            handle(app, menu, &Delivered { serial:1, time_ns:1, clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false, event: press });
            if !text.is_empty() { handle(app, menu, &Delivered { serial:2, time_ns:1, clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false, event: Event::Text { text: text.into() } }); }
            settle(app);
        };
        let typed = |app: &mut App, menu: &mut MenuBar, text: &str| {
            handle(app, menu, &Delivered { serial:3, time_ns:1, clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false, event: Event::Text { text: text.into() } });
            settle(app);
        };
        let plain = Modifiers::default();
        let save_as = |app: &mut App, menu: &mut MenuBar| key(app, menu, 31, "\x13", Modifiers { ctrl:true, shift:true, ..Modifiers::default() });

        save_as(&mut app, &mut menu);
        assert_eq!(app.picker.as_ref().map(FilePicker::name), Some("a.gus"), "Save As offers the drawing's name");
        typed(&mut app, &mut menu, "sub/b");
        key(&mut app, &mut menu, 28, "\r", plain);
        let saved = dir.join("sub/b.gus");
        assert!(app.picker.is_none(), "{:?}", app.picker.as_ref().and_then(FilePicker::error));
        assert!(std::fs::read(&saved).unwrap().starts_with(b"\x89GUS"));
        assert_eq!((app.file.as_ref(), app.message.as_str()), (Some(&saved), "Saved"));

        // Save As again starts in the folder last used; the same name asks, and Escape answers Cancel.
        std::fs::write(&saved, b"keep").unwrap();
        save_as(&mut app, &mut menu);
        assert_eq!(app.picker.as_ref().map(FilePicker::name), Some("b.gus"));
        key(&mut app, &mut menu, 28, "\r", plain);
        assert!(app.picker.as_ref().is_some_and(FilePicker::asking), "an existing name asks before replacing it");
        key(&mut app, &mut menu, 1, "\x1b", plain);
        assert!(app.picker.as_ref().is_some_and(|p| !p.asking()), "Cancel keeps the picker open");
        assert_eq!(std::fs::read(&saved).unwrap(), b"keep");

        // A Command chord's letter is not typed into the name; another extension is refused.
        key(&mut app, &mut menu, 30, "a", Modifiers { logo:true, ..Modifiers::default() });
        typed(&mut app, &mut menu, "bad.txt");
        assert_eq!(app.picker.as_ref().map(FilePicker::name), Some("bad.txt"), "Command A selects the whole name");
        key(&mut app, &mut menu, 28, "\r", plain);
        assert!(app.picker.as_ref().and_then(FilePicker::error).is_some_and(|e| e.contains(".gus")));
        key(&mut app, &mut menu, 1, "\x1b", plain);
        assert!(app.picker.is_none());
        assert!(!dir.join("bad.txt").exists() && !dir.join("sub/bad.txt").exists());
        assert_eq!(app.file.as_ref(), Some(&saved));

        // A file made after the picker listed the folder is kept: the save finds it, and the
        // picker comes back there and asks. Cancel keeps the file; Replace writes over it.
        save_as(&mut app, &mut menu);
        let late = dir.join("sub/c.gus");
        std::fs::write(&late, b"other").unwrap();
        typed(&mut app, &mut menu, "c");
        key(&mut app, &mut menu, 28, "\r", plain);
        assert!(app.picker.as_ref().is_some_and(FilePicker::asking), "a file the listing missed asks before replacing it");
        assert_eq!(app.picker.as_ref().map(|p| (p.folder(), p.name())), Some((dir.join("sub").as_os_str().as_bytes(), "c.gus")));
        assert_eq!(std::fs::read(&late).unwrap(), b"other");
        key(&mut app, &mut menu, 1, "\x1b", plain);
        assert!(app.picker.as_ref().is_some_and(|p| !p.asking()), "Cancel keeps the picker open");
        assert_eq!(std::fs::read(&late).unwrap(), b"other");
        app.picker_event(PickerEvent::Replace(late.clone().into_os_string().into_vec()));
        settle(&mut app);
        assert!(std::fs::read(&late).unwrap().starts_with(b"\x89GUS"), "Replace writes over it");
        assert_eq!(app.file.as_ref(), Some(&late));

        // A picture's ending makes no picture: the drawing is saved, under its own ending.
        save_as(&mut app, &mut menu);
        key(&mut app, &mut menu, 30, "a", Modifiers { logo:true, ..Modifiers::default() });
        typed(&mut app, &mut menu, "fish.PNG");
        key(&mut app, &mut menu, 28, "\r", plain);
        let fish = dir.join("sub/fish.gus");
        assert!(app.picker.is_none() && !dir.join("sub/fish.PNG").exists() && std::fs::read(&fish).unwrap().starts_with(b"\x89GUS"));
        // Export offers the drawing's name and folder.
        app.picking.last = Some(dir.clone().into_os_string().into_vec());
        key(&mut app, &mut menu, 18, "\x05", Modifiers { ctrl:true, shift:true, ..Modifiers::default() });
        assert_eq!(app.picker.as_ref().map(|p| (p.folder(), p.name())), Some((dir.join("sub").as_os_str().as_bytes(), "fish.png")));
        key(&mut app, &mut menu, 28, "\r", plain);
        assert_eq!((app.file.as_ref(), app.message.as_str()), (Some(&fish), "Exported \u{201c}fish.png\u{201d}"));
        assert!(std::fs::read(dir.join("sub/fish.png")).unwrap().starts_with(b"\x89PNG"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn escape_closes_the_colour_popover_and_a_tool_s_key_leaves_it_open() {
        let mut app = canvas_area_app(2);
        let (well, mut pointer) = (centre(app.layout.well), Pointer::new());
        pointer.click(&mut app, well);
        let mut key = |app: &mut App, keycode, ascii| pointer.send(app, Event::KeyPress { keycode, ascii, text: (ascii as char).to_string(), modifiers: Modifiers::default(), repeat: false });
        key(&mut app, 48, b'b');
        assert!(app.panel.is_open() && app.tool == 1);
        key(&mut app, 1, 0x1b);
        assert!(!app.panel.is_open());
    }

    #[test]
    fn a_texture_s_swatch_chooses_it_and_leaves_the_tool_and_the_color_alone() {
        let mut app = canvas_area_app(2);
        let (l, mut pointer) = (app.layout, Pointer::new());
        (app.tool, app.selected_color) = (3, Some([40, 90, 200]));
        for (i, texture) in TEXTURES.iter().enumerate().skip(1).rev() {
            pointer.click(&mut app, centre(l.texture_well));
            assert!(app.panel.shows(Well::Texture));
            pointer.click(&mut app, centre(l.textures[i - 1]));
            assert_eq!((app.texture, app.tool, app.color(), app.panel.is_open()), (i as u8, 3, [40, 90, 200], false), "{}", texture.name);
        }
        app.texture = 10;
        // The next press draws with it, and the drawing is one to save.
        for (pressed, at) in [(true, (20, 20)), (false, (60, 50))] {
            let (x, y) = (l.view.x + at.0 * l.scale, l.view.y + at.1 * l.scale);
            pointer.button(&mut app, pressed, (x, y));
        }
        assert_eq!(app.canvas().seen().materials().map(|m| m.iter().filter(|&&m| m != 0).count()), Some(41 * 31));
        assert!(app.dirty() && app.undo_depth() == 1);
    }

    /// One press goes from the texture to the color, one goes back, and neither is lost. A color that the texture would not show is
    /// one to paint with.
    #[test]
    fn color_and_texture_are_one_press_apart_and_neither_is_lost() {
        use canvas::{brew, recipe, textures::{Paint, SLIME}};
        let mut app = canvas_area_app(1);
        let (l, mut pointer) = (app.layout, Pointer::new());
        let blue = [40, 90, 200];
        (app.tool, app.selected_color) = (3, Some(blue));
        let press = |app: &mut App, pointer: &mut Pointer, side: usize| pointer.click(app, centre(l.paints[side]));
        press(&mut app, &mut pointer, 1);
        assert_eq!((app.paint(), app.panel.is_open()), (Paint { texture: SLIME, color: blue }, false), "slime is the first one");
        let own = brew::make(recipe::first(2)).1;
        for (paint, takes) in [(Paint { texture: 9, color: blue }, false), (own, false), (Paint { texture: 4, color: blue }, true), (Paint { texture: SLIME, color: blue }, true)] {
            app.selected_color = Some(blue);
            app.choose(if paint.is_own() { Choice::Own(paint) } else { Choice::Texture(paint.texture.into()) });
            for _ in 0..2 {
                press(&mut app, &mut pointer, 0);
                assert_eq!((app.paint(), app.texture(), app.chosen().textured), (Paint::plain(blue), paint, false));
                assert_eq!(app.chosen().style, Style::Filled, "a shape stays as full as it was");
                press(&mut app, &mut pointer, 1);
                assert_eq!((app.paint(), app.chosen().textured, app.panel.is_open()), (paint, true, false));
            }
            pointer.click(&mut app, centre(l.well));
            pointer.click(&mut app, centre(l.presets[8]));
            pointer.key(&mut app, 1, "", Modifiers::default());
            let color = node::preset(8);
            assert_eq!(app.paint(), if takes { Paint { color, ..paint } } else { Paint::plain(color) });
            assert_eq!(app.texture(), if paint.is_own() { paint } else { Paint { color, ..paint } });
        }
        // The dim well goes back to the texture, too, and opens the others.
        press(&mut app, &mut pointer, 0);
        pointer.click(&mut app, centre(l.texture_well));
        assert!(app.panel.shows(Well::Texture) && app.texture == SLIME);
    }

    /// A slime is made with a few presses, paints, and is in the list of who made it, also the next time. What is changed later changes the
    /// drawing only when its user says so, in one step that Undo takes back, and the file of before stays beside the new one.
    #[test]
    fn a_slime_of_one_s_own_is_made_used_changed_and_there_the_next_time() {
        let home = std::env::temp_dir().join(format!("guskit-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let folder = home.join(tub::FOLDER);
        let start = || { let mut app = canvas_area_app(1); app.tub = tub::Tub::new(folder.clone()); app };
        let read = |app: &mut App| { app.fill_tub(); while app.tub.working() { app.fill_tub(); std::thread::yield_now(); } };
        let files = || std::fs::read_dir(&folder).unwrap().flatten().filter(|e| e.path().is_file()).count();
        let (mut app, mut pointer) = (start(), Pointer::new());
        let press = |app: &mut App, pointer: &mut Pointer, key: &str| {
            let nodes = app.maker.as_ref().unwrap().nodes();
            let [x, y, w, h] = nodes.iter().find(|n| n.key == key).unwrap_or_else(|| panic!("no {key}")).bounds.map(|v| v as i32);
            pointer.click(app, (x + w / 2, y + h / 2));
        };
        let l = app.layout;
        pointer.click(&mut app, centre(l.texture_well));
        pointer.click(&mut app, centre(l.make));
        // One that nobody finished is there again.
        press(&mut app, &mut pointer, "maker-surprise");
        let made = app.maker.as_ref().unwrap().recipe.clone();
        press(&mut app, &mut pointer, "maker-cancel");
        assert!(app.maker.is_none() && !app.paint().is_own());
        app.open_maker(None);
        assert!(app.maker.as_ref().unwrap().recipe.is_like(&made));
        press(&mut app, &mut pointer, "maker-save");
        let old = app.paint();
        assert!(old.is_own() && app.maker.is_none() && canvas::brew::recipe(old).unwrap().is_like(&made));
        app.tool = 3;
        for (pressed, at) in [(true, (20, 20)), (false, (60, 50))] { pointer.button(&mut app, pressed, (l.view.x + at.0, l.view.y + at.1)); }
        let used = |app: &App| app.canvas().made().into_iter().collect::<Vec<_>>();
        let key = |paint: canvas::textures::Paint| (paint.texture, paint.color);
        assert_eq!(used(&app), [key(old)]);
        read(&mut app);
        assert!(files() == 1 && app.tub.all.len() == 1 && app.tub.all[0].paint == old);
        // Another drawing in the folder is no texture, also with a texture in it, and so nothing is ever saved over it.
        let other = folder.join("My picture.gus");
        file_io::Request::Save { path: Some(other.clone()), image: app.canvas().clone(), look: file_io::Look::default(), over: file_io::Over::Ask, known: None }.run().unwrap();
        app.tub = tub::Tub::new(folder.clone());
        read(&mut app);
        assert!(files() == 2 && app.tub.all.len() == 1 && app.tub.all[0].paint == old);
        std::fs::remove_file(other).unwrap();

        // Changed for the tools alone, and then for the drawing, too.
        app.open_maker(Some(old));
        press(&mut app, &mut pointer, "maker-swatch-3");
        press(&mut app, &mut pointer, "maker-save");
        let new = app.paint();
        assert!(new != old && new.family() == old.family() && used(&app) == [key(old)]);
        read(&mut app);
        app.open_maker(Some(new));
        press(&mut app, &mut pointer, "maker-swatch-8");
        press(&mut app, &mut pointer, "maker-repaint");
        assert_eq!(used(&app), [key(app.paint())]);
        app.action(UNDO);
        assert_eq!(used(&app), [key(old)]);
        // The drawing can take it later as it is, in one step. What is selected and has nothing to do with it stays, and so does what that shows.
        read(&mut app);
        let latest = app.tub.all[0].paint;
        app.put(vec![figure(3, 5, Style::Filled, [220, 20, 20], &[(100, 100), (140, 140)])]);
        let red = app.canvas().rows().map(|(id, ..)| id).find(|id| app.canvas().thing(*id).is_some_and(|thing| !thing.paint().is_own())).unwrap();
        app.choose(Choice::Tool(SELECT));
        app.select_thing(red);
        let (depth, shown) = (app.undo_depth(), app.paint());
        app.open_maker(Some(latest));
        press(&mut app, &mut pointer, "maker-repaint");
        assert!(used(&app) == [key(latest)] && app.undo_depth() == depth + 1 && app.canvas().thing(red).unwrap().paint() == shown && app.paint() == shown);
        app.deselect();
        assert_eq!(app.paint(), latest);
        app.tub.finish();
        assert_eq!(files(), 1, "the ones before are in the folder with the versions");
        let mut later = start();
        read(&mut later);
        assert!(later.tub.all.len() == 1 && later.tub.all[0].paint == latest);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn passive_events_acknowledge_without_repainting_and_strokes_still_preview() {
        let mut app = canvas_area_app(1);
        let mut menu = menu();
        let l = app.layout;
        let (x, y) = (l.view.x + 20, l.view.y + 10);
        let status = part_of(l.status);
        let mut redraw = false;
        let mut event = Delivered { serial:1,time_ns:1,clicks:0, modifiers: breengel::Modifiers::default(), num_lock: false,
            event:Event::KeyRelease { keycode:25,modifiers:Modifiers::default() } };
        assert_eq!(dispatch_input(&mut app, &mut menu, &event, &mut redraw), Handled::NoChange);
        event.event = Event::Text { text:"p".into() };
        assert_eq!(dispatch_input(&mut app, &mut menu, &event, &mut redraw), Handled::NoChange);
        event.event = Event::MouseMove { x,y };
        assert_eq!(dispatch_input(&mut app, &mut menu, &event, &mut redraw), Handled::NoChange);
        event.event = Event::MouseButton { button:breengel::buttons::LEFT,pressed:true,x,y };
        assert_eq!(dispatch_input(&mut app, &mut menu, &event, &mut redraw), Handled::Redraw);
        assert!(redraw);
        assert_eq!(app.damage, Some(union(status, Clip::new(x-2,y-2,5,5))), "press redraws the status and the dot");
        redraw = false;
        event.event = Event::MouseMove { x:x+20,y };
        assert_eq!(dispatch_input(&mut app, &mut menu, &event, &mut redraw), Handled::Redraw);
        assert_eq!(app.damage, Some(Clip::new(x-2,y-2,25,5)), "motion damage is the union of the old and new preview");
        assert_eq!(app.undo_depth(), 0, "preview must not commit the stroke");
        event.event = Event::MouseButton { button:breengel::buttons::LEFT,pressed:false,x:x+20,y };
        assert_eq!(dispatch_input(&mut app, &mut menu, &event, &mut redraw), Handled::Redraw);
        assert!(redraw);
        assert_eq!(app.damage, Some(union(status, Clip::new(x-2,y-2,25,5))), "release redraws the status and what was in hand");
        assert_eq!(app.undo_depth(), 1);
    }
}
