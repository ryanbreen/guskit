//! One's own textures: a drawing of a blob of each in the folder "Gus Kit Textures" of the user's home, called as its texture
//! is. They are as File, Save writes them, so one from somebody else that is put there is a texture too, and Open shows it.
//!
//! The folder is read and written on a thread of its own, which no save of a drawing waits for. The list of textures has them first, and then those that others made and the
//! open drawing is painted with (`App::list_textures`). What somebody makes or changes in the maker (`super::maker`) comes here.
use super::{canvas::{brew, recipe::Recipe, textures::Paint}, file_io::{Completion, Look, Over, Request, ENDING}, jiggle, living::Living, maker::{self, Answer, Maker}, libgfx, panel::{self, icon}, part_of, scene::Drawing, draw_label, versions::{self, Publish, Seen, Stat}, App, CachedFont, Clip, Color, DrawOp, Duration, Instant, Rect, Surface, Theme};
use breengel::job::Job;
use libbui::widget::{button::{draw_button, ButtonState}, dialog::Kind};
use libbreenix::atomic_file::StdOperations;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::SystemTime;

pub const FOLDER: &str = "Gus Kit Textures";
/// A file with more bytes is no blob of one texture.
const LARGEST: u64 = 4 << 20;
/// How large the blob in a file is, from its middle.
const BLOB: i32 = 150;

/// A texture on its way to its file: a new one, or one that replaces what was in it.
#[derive(Clone)]
struct Save { path: PathBuf, image: Drawing, over: Over }
impl Save {
    fn write(self) -> Result<Completion, String> {
        let Self { path, image, over } = self;
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|why| format!("{FOLDER}: {why}"))?;
        let save = |over| Request::Save { path: Some(path.clone()), image: image.clone(), look: Look { at: (0, 0), zoom: 256 }, over, known: None }.run();
        // A file that came there meanwhile, or that somebody changed, stays, and this one lies beside it.
        match save(over)? { Completion::Exists { .. } => save(Over::KeepBoth), done => Ok(done) }
    }
}
/// A texture in the folder, and when it was made.
#[derive(Clone)]
pub struct Own { pub recipe: Recipe, pub paint: Paint, path: PathBuf, stat: Stat, at: SystemTime }
#[derive(Default)]
pub struct Tub {
    /// Without one, as in most tests, there are none.
    folder: Option<PathBuf>,
    /// The newest first.
    pub all: Vec<Own>,
    /// The thread that wrote and reads, and what it found, with why it could not write one.
    reader: Option<(Job<()>, Receiver<(Vec<Own>, Option<String>)>)>,
    stale: bool,
    saves: Vec<Save>,
    /// What somebody made and did not use, for the maker to show it the next time.
    unfinished: Option<Recipe>,
}
impl Tub {
    pub fn new(folder: PathBuf) -> Self { Self { folder: Some(folder), stale: true, ..Self::default() } }
    pub fn working(&self) -> bool { self.reader.is_some() }
    /// Take in what came from the folder, and look into it if somebody asked to. Returns whether what is there changed, or why it could not.
    fn fill(&mut self) -> Result<bool, String> {
        let new = match self.reader.as_ref().map(|(_, news)| news.try_recv()) { Some(Err(TryRecvError::Empty)) => return Ok(false), Some(Ok(all)) => Some(all), _ => None };
        self.reader = None;
        if self.stale { self.read(); }
        let Some((new, why)) = new else { return Ok(false) };
        let same = self.all.iter().map(|own| (&own.path, own.paint)).eq(new.iter().map(|own| (&own.path, own.paint)));
        self.all = new;
        why.map_or(Ok(!same), Err)
    }
    /// Before the program ends: wait until all of them are written.
    pub fn finish(&mut self) {
        for _ in 0..2 {
            if let Some((_job, news)) = self.reader.take() { let _ = news.recv(); }
            if self.saves.is_empty() { return; }
            self.read();
        }
    }
    fn read(&mut self) {
        self.stale = false;
        let (Some(folder), known, saves) = (self.folder.clone(), self.all.clone(), self.saves.clone()) else { return };
        let (to, news) = channel();
        // Without a thread there are none, and the next time tries again.
        self.reader = Job::start("guskit-textures", move |_| {
            let why = saves.into_iter().filter_map(|save| save.write().err()).last();
            let _ = to.send((look(&folder, &known), why));
        }).ok().map(|job| (job, news));
        if self.reader.is_some() { self.saves.clear(); }
    }
    /// A name that no other one of them has.
    fn free(&self, name: &str, mine: Option<&Path>) -> String {
        let taken = |name: &str| self.all.iter().any(|own| Some(&*own.path) != mine && own.recipe.name.eq_ignore_ascii_case(name));
        if !taken(name) { return name.into(); }
        versions::next_names(name).find(|next| !taken(next)).unwrap_or_else(|| name.into())
    }
}
fn look(folder: &Path, known: &[Own]) -> Vec<Own> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut all: Vec<Own> = files.filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ENDING)) && !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))).filter_map(|path| {
        let (stat, meta) = (Stat::of(&path).ok()?, std::fs::metadata(&path).ok()?);
        if let Some(own) = known.iter().find(|own| own.path == path && own.stat == stat) { return Some(own.clone()); }
        if !meta.is_file() || meta.len() > LARGEST { return None; }
        let Ok(Completion::Opened { image, .. }) = Request::Open(path.clone()).run() else { return None };
        let (texture, color) = image.made().into_iter().next()?;
        let paint = Paint { texture, color };
        // Any other drawing stays what it is: a texture that somebody changes takes the place of all that its file has.
        if image.state() != maker::blob(paint, BLOB).state() { return None; }
        Some(Own { recipe: brew::recipe(paint)?, paint, path, stat, at: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH) })
    }).collect();
    all.sort_by(|a, b| (b.at, &a.path).cmp(&(a.at, &b.path)));
    all
}
/// What a texture is called in the list: its name, and who made it.
pub fn title(recipe: &Recipe) -> String {
    let name = if recipe.name.is_empty() { "A texture" } else { &recipe.name };
    if recipe.maker.is_empty() { name.into() } else { format!("{name}, by {}", recipe.maker) }
}

impl App {
    /// What this user is called for the others: among the members, in a session, or not at all.
    fn signature(&self) -> String { self.group.as_ref().map(|group| group.name().to_owned()).or_else(|| self.live().map(|s| s.core.model.name.clone())).unwrap_or_default() }
    /// The list of textures shows one's own, and those of others that the drawing has.
    pub(super) fn list_textures(&mut self) {
        let mut all: Vec<(Paint, String)> = self.tub.all.iter().map(|own| (own.paint, title(&own.recipe))).collect();
        for (texture, color) in self.whole().made() {
            let paint = Paint { texture, color };
            if all.iter().any(|(own, _)| *own == paint) { continue; }
            if let Some(recipe) = brew::recipe(paint) { all.push((paint, title(&recipe))); }
        }
        self.panel.set_own(all);
    }
    /// Draw what the list of textures has beside its swatches: the button of the maker, the pencils on the textures that people made, and what
    /// stands over those, with the buttons that turn their pages.
    pub(super) fn draw_list(&self, fb: &mut Surface, font: Option<&mut CachedFont>, theme: &Theme, quiet: Color, seen: &dyn Fn(Rect) -> bool) {
        let (l, over, own, pages) = (&self.layout, self.panel.over(), self.panel.own().len(), self.panel.pages());
        let button = |fb: &mut Surface, r: Rect, label: &str, kind: Kind, part: usize| draw_button(fb, l.logical(r), label, kind, ButtonState { hovered: over == Some(part), pressed: false, focused: false, enabled: true }, theme);
        if seen(l.make) {
            button(fb, l.make, "Make your own slime", Kind::Default, panel::MAKE);
            let r = l.logical(l.make);
            maker::still(fb, super::canvas::recipe::first(0), Rect::new(r.x + 6, r.y + 6, r.h - 12, r.h - 12), theme.radius, l.scale);
        }
        for (i, r) in l.changes.into_iter().take(own).enumerate().filter(|(_, r)| seen(*r)) {
            let on = over == Some(panel::CHANGE + i);
            libgfx::smooth::disc(fb, r.x, r.y, r.w, if on { theme.accent } else { Color::rgb(255, 255, 255) });
            icon(fb, 0, l.logical(r).inset(5), if on { theme.text_active } else { Color::rgb(40, 40, 40) });
        }
        let mut row = l.own_label;
        if pages == 1 { row.w = l.make.w; }
        let said = match (own, pages) { (0, _) => "The textures you make are kept here".into(), (_, 1) => "Made by people".into(), _ => format!("Made by people, {} of {pages}", self.panel.page() + 1) };
        draw_label(fb, font, theme.strip.text_size, &said, row.x, part_of(row), quiet);
        for (i, r) in l.pages.into_iter().enumerate().filter(|_| pages > 1) {
            button(fb, r, "", Kind::Plain, panel::PAGES + i);
            icon(fb, 47 + i, l.logical(r).inset(6), theme.text_primary);
        }
    }
    /// Take in what the folder has by now; returns whether something shows that changed.
    pub(super) fn fill_tub(&mut self) -> bool {
        let new = self.tub.fill();
        if new == Ok(false) { return false; }
        self.list_textures();
        if let Err(why) = new { self.message = why; return true; }
        self.panel.shows(super::Well::Texture)
    }
    /// Open the maker, with a texture to change, or to make a new one.
    pub(super) fn open_maker(&mut self, change: Option<Paint>) {
        let from = change.and_then(|paint| {
            let file = self.tub.all.iter().find(|own| own.paint == paint).map(|own| (own.path.clone(), own.stat.seen()));
            let family = paint.family();
            let used = self.whole().made().into_iter().any(|(texture, color)| family.is_some() && Paint { texture, color }.family() == family);
            Some(maker::From { recipe: brew::recipe(paint)?, paint, file, used })
        });
        let recipe = from.as_ref().map(|from| from.recipe.clone()).or_else(|| self.tub.unfinished.take()).unwrap_or_else(|| super::canvas::recipe::first(0));
        let chance = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |t| t.as_micros() as u32);
        let mut maker = Maker::new(self.logical_window(), self.layout.scale, recipe, from, chance, Theme::active());
        maker.greet(Instant::now());
        self.maker = Some(maker);
    }
    /// Close it. What was new in it is there again the next time.
    pub(super) fn close_maker(&mut self) {
        if let Some(maker) = self.maker.take() { if maker.from.is_none() { let mut recipe = maker.recipe.clone(); recipe.name = maker.called(); self.tub.unfinished = Some(recipe); } }
    }
    pub(super) fn maker_answer(&mut self, answer: Answer) {
        match answer {
            Answer::Stay => {}
            Answer::Close => self.close_maker(),
            Answer::Hear => if let Some(paint) = self.maker.as_ref().map(Maker::paint) { self.hear_texture(paint); },
            Answer::Delete => self.delete_texture(),
            Answer::Save { repaint } => self.keep_texture(repaint),
        }
    }
    /// The texture in the maker is done: it goes to one's own ones, the tools paint with it, and with `repaint` what the drawing has
    /// of the one it was before becomes it too.
    fn keep_texture(&mut self, repaint: bool) {
        let Some(mut maker) = self.maker.take() else { return };
        let (called, me, from) = (maker.called(), self.signature(), maker.from.take());
        // One of one's own that keeps its name is the same one, changed. Any other is a new one, and the old one stays.
        let same = from.as_ref().filter(|from| from.file.is_some() && from.recipe.name == called);
        // One that somebody took as it is stays what it is, and one of somebody else's is one's own then, too.
        if let Some(from) = from.as_ref().filter(|from| from.recipe.name == called && from.recipe.is_like(&maker.recipe)) {
            self.paint_with(from.paint, repaint);
            return if from.file.is_none() { self.save_texture(&from.recipe, from.paint, None) };
        }
        let file = same.and_then(|from| from.file.clone());
        let mut recipe = maker.recipe.clone();
        recipe.name = self.tub.free(&called, file.as_ref().map(|(path, _)| &**path));
        (recipe.family, recipe.maker) = match from.as_ref().filter(|_| repaint || same.is_some()) {
            Some(from) => (from.recipe.family, from.recipe.maker.clone()),
            None => (std::iter::repeat_with(|| Recipe::family_of(maker.dice())).find(|family| !brew::is_family(*family)).unwrap_or(0), me),
        };
        recipe.salt = 0;
        let (recipe, paint) = brew::make(recipe);
        self.paint_with(paint, repaint);
        self.save_texture(&recipe, paint, file);
    }
    /// The tools paint with a texture from now on. It is a choice for what is selected, too, or with `repaint` one for all that the drawing
    /// has of the texture as it was, and for nothing else.
    fn paint_with(&mut self, paint: Paint, repaint: bool) {
        if !repaint { return self.choose(super::Choice::Own(paint)); }
        if !self.whole().others_of(paint).is_empty() { self.put(vec![DrawOp::Swap { gesture: 0, to: paint.into() }]); }
        // While something is selected, the palette shows what that has, and the tools' own comes back after it.
        if self.select.id.is_some() || self.text.as_ref().is_some_and(|text| text.of.is_some()) { self.select.own.get_or_insert((self.hue, self.sat, self.val, self.selected_color, self.texture, self.key)); }
        self.take_up(paint);
    }
    /// Give the tools a paint, and leave what is selected as it is.
    fn take_up(&mut self, paint: Paint) {
        let (texture, key) = match &mut self.select.own { Some((.., texture, key)) => (texture, key), None => (&mut self.texture, &mut self.key) };
        (*texture, *key) = (paint.texture, paint.color);
        self.last = (paint.texture, paint.color);
    }
    fn save_texture(&mut self, recipe: &Recipe, paint: Paint, file: Option<(PathBuf, Seen)>) {
        let Some(folder) = self.tub.folder.clone() else { return };
        let (path, over) = match file {
            Some((path, seen)) => (path, Over::Replace(seen)),
            None => (folder.join(versions::file_name(&recipe.name, &format!(".{ENDING}")).unwrap_or_else(|| format!("Texture.{ENDING}"))), Over::Ask),
        };
        self.tub.saves.push(Save { path, image: maker::blob(paint, BLOB), over });
        self.tub.stale = true;
    }
    /// The texture in the maker goes from one's own. What is painted with it stays.
    fn delete_texture(&mut self) {
        let Some((path, seen)) = self.maker.take().and_then(|maker| maker.from).and_then(|from| from.file) else { return };
        let mut publish = Publish::new(StdOperations, Some(seen), breengel::local_time::in_file_name(breengel::local_time::now()));
        match publish.move_old(&path) {
            Ok(_) => { self.tub.all.retain(|own| own.path != path); self.list_textures(); }
            Err(why) => self.message = format!("Delete {}: {why}", path.display()),
        }
        self.tub.stale = true;
    }
    /// Go on painting with a texture as somebody else in the session has changed it. Returns whether there is one.
    pub(super) fn follow_swaps(&mut self) -> bool {
        let Some(session) = &mut self.session else { return false };
        let new = std::mem::take(&mut session.core.model.swapped);
        if new.is_empty() { return false; }
        for to in new {
            let mine = self.select.own.map_or_else(|| self.paint(), |(.., texture, color)| Paint { texture, color });
            let last = Paint { texture: self.last.0, color: self.last.1 };
            if mine.family().is_some_and(|family| to.family() == Some(family)) { self.take_up(to); }
            else if last.family().is_some_and(|family| to.family() == Some(family)) { self.last = (to.texture, to.color); }
        }
        self.list_textures();
        true
    }

    // ---- The window's loop, while the maker is open ----

    /// What says when the next moment of what moves is: the maker's own, while it is open.
    pub(super) fn beating(&mut self) -> &mut Living { match &mut self.maker { Some(maker) => maker.living(), None => &mut self.living } }
    /// How long until something wobbles on, on the drawing or in the maker.
    pub(super) fn wobbles(&self, now: Instant) -> Option<Duration> { self.jiggle.wake(now).into_iter().chain(self.maker.as_ref().and_then(|maker| maker.wake(now))).min() }
    /// Let it, where it is due. Returns the parts of the window to draw again.
    pub(super) fn wobble_on(&mut self, now: Instant) -> Vec<Clip> {
        let due = |wait: Option<Duration>| wait.is_some_and(|wait| wait.is_zero());
        let own = if due(self.jiggle.wake(now)) { self.wobble(now) } else { None };
        own.into_iter().chain(self.maker.as_mut().filter(|maker| due(maker.wake(now))).and_then(|maker| maker.go_on(now))).collect()
    }
    /// What sways in the maker, for the ears.
    pub(super) fn maker_sways(&mut self) -> Vec<jiggle::Sway> { self.maker.as_mut().map_or_else(Vec::new, |maker| maker.jiggle.sways().collect()) }
}
