//! Keeps a drawing nobody saved: while it has unsaved changes a copy goes to the home folder's
//! "Gus Kit Versions", at most once a minute, and its last state goes there when another one comes to the front, when it
//! closes, and when Gus Kit does. Each drawing has one file, written on a thread of its own. The copy has all of the
//! drawing, and a small picture of it.
//!
//! A drawing that closed is in no other place than its copy. So one that cannot be written stays in memory and is written
//! again every few seconds, until it can be.
use super::{scene::Drawing, file_io::{self, Look}, versions::{self, Publish, Stat}};
use breengel::job::Job;
use libbreenix::atomic_file::{self, SaveResult, StdOperations};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(60);
/// How often the copies are looked at, whether they are still there.
const LOOK: Duration = Duration::from_secs(2);
/// How long the copy of a closed drawing that could not be written waits for the next try.
const AGAIN: Duration = Duration::from_secs(10);

/// A copy to write: whose drawing, under what name, and what it holds.
struct Copy { drawing: u32, name: String, image: Drawing, look: Look }
/// What the user has to hear about the copies.
#[derive(Debug, PartialEq, Eq)]
pub enum News { Fails(String), /** They are written again: what `Fails` said is over. */ Works(String) }
type Done = (Option<Written>, Result<(), String>);
/// What the end of the program would lose.
#[derive(Debug, PartialEq, Eq)]
pub struct Lost {
    pub why: String,
    /// Whether the user was told of all of it already.
    pub known: bool,
}
/// The file that holds a drawing's copy, as this program last wrote it.
#[derive(Clone)]
struct Written { path: PathBuf, stat: Stat }
/// What is known of a drawing's copy.
#[derive(Default)]
struct Kept {
    /// The last image handed over, and when.
    last: Option<[u8; 32]>,
    at: Option<Instant>,
    written: Option<Written>,
    /// It is in no tab any more.
    closed: bool,
}

#[derive(Default)]
pub struct Keeper {
    /// Without a folder, as in most tests, nothing is kept.
    folder: Option<PathBuf>,
    /// By the numbers of the open drawings.
    kept: BTreeMap<u32, Kept>,
    /// What there is to write, and from when on.
    queue: VecDeque<(Arc<Copy>, Option<Instant>)>,
    /// The copy under way. Without a thread for it, it failed at once.
    job: Option<(Arc<Copy>, Result<Job<Done>, Done>)>,
    /// What the user was told about a copy that failed, until the next good one.
    told: Option<String>,
    /// The drawings that the last `finish` could not write, each with its state: what the user knows would be lost.
    warned: Vec<(u32, [u8; 32])>,
    looked: Option<Instant>,
}
impl Keeper {
    pub fn new(folder: PathBuf) -> Self { Self { folder: Some(folder), ..Self::default() } }
    pub fn folder(&self) -> Option<&Path> { self.folder.as_deref() }
    /// Whether the minute since a drawing's last copy is over.
    pub fn due(&self, drawing: u32, now: Instant) -> bool {
        self.folder.is_some() && self.kept.get(&drawing).and_then(|kept| kept.at).is_none_or(|at| now.duration_since(at) >= EVERY)
    }
    /// The file with a drawing's copy.
    pub fn copy(&self, drawing: u32) -> Option<&Path> { self.kept.get(&drawing)?.written.as_ref().map(|w| w.path.as_path()) }
    /// A drawing was opened from its copy, which goes on as such.
    pub fn resume(&mut self, drawing: u32, path: PathBuf, state: [u8; 32]) {
        let written = Stat::of(&path).ok().map(|stat| Written { path, stat });
        self.kept.insert(drawing, Kept { last: Some(state), at: Some(Instant::now()), written, closed: false });
    }
    /// Give up each copy that somebody else wrote over or took away, as when one was opened and saved there: what its
    /// drawing has is in no file now, and is due for a new one.
    pub fn check(&mut self) {
        let under_way = self.job.as_ref().map(|(copy, _)| copy.drawing);
        for (_, kept) in self.kept.iter_mut().filter(|(drawing, _)| Some(**drawing) != under_way) {
            if kept.written.as_ref().is_some_and(|w| !Stat::of(&w.path).is_ok_and(|now| now == w.stat)) { *kept = Kept { closed: kept.closed, ..Kept::default() }; }
        }
    }
    /// The same every now and then, and another try with what could not be written.
    pub fn look(&mut self, now: Instant) {
        if self.looked.is_none_or(|at| now.duration_since(at) >= LOOK) { self.looked = Some(now); self.check(); self.start(now); }
    }
    /// A drawing closed. Its copy stays where it is, or is still to come there.
    pub fn close(&mut self, drawing: u32) {
        if let Some(kept) = self.kept.get_mut(&drawing) { kept.closed = true; }
        self.clear_away();
    }
    /// Nothing more is to be known of a drawing that closed, once its copy is written.
    fn clear_away(&mut self) {
        let (queue, job) = (&self.queue, &self.job);
        self.kept.retain(|drawing, kept| !kept.closed || queue.iter().map(|(copy, _)| copy).chain(job.iter().map(|(copy, _)| copy)).any(|copy| copy.drawing == *drawing));
    }
    /// Keep `image`, the unsaved state of the drawing saved as `file`, on which its user looks there. A state already kept leaves
    /// nothing, and neither does an empty canvas without a file. With one, that all of it was removed is work, too.
    pub fn keep(&mut self, drawing: u32, image: &Drawing, look: Look, file: Option<&Path>, now: Instant) {
        if self.folder.is_none() { return; }
        let kept = self.kept.entry(drawing).or_default();
        if kept.last.replace(image.state()) == Some(image.state()) || file.is_none() && image.is_bare() { return; }
        kept.at = Some(now);
        // A newer state takes the place of one still waiting.
        self.queue.retain(|(copy, _)| copy.drawing != drawing);
        let name = file_io::drawing_beside(file.and_then(Path::file_name).unwrap_or("Unsaved drawing".as_ref()).into()).to_string_lossy().into_owned();
        self.queue.push_back((Arc::new(Copy { drawing, name, image: image.clone(), look }), None));
        self.start(now);
    }
    /// Begin to write the first copy whose time has come, unless one is under way.
    fn start(&mut self, now: Instant) {
        if self.job.is_some() { return; }
        let (Some(folder), Some(i)) = (self.folder.clone(), self.queue.iter().position(|(_, from)| from.is_none_or(|from| now >= from))) else { return };
        let Some((copy, _)) = self.queue.remove(i) else { return };
        let written = self.kept.get(&copy.drawing).and_then(|kept| kept.written.clone());
        let (work, earlier) = (copy.clone(), written.clone());
        self.job = Some((copy, thread(move || write(&folder, &work, written)).map_err(|why| (earlier, Err(why.to_string())))));
    }
    /// An open drawing gives a new copy with the next minute. One that closed has no other place than this one.
    fn fail(&mut self, copy: Arc<Copy>, now: Instant) {
        let Some(kept) = self.kept.get_mut(&copy.drawing) else { return };
        kept.last = None;
        if kept.closed && !self.queue.iter().any(|(newer, _)| newer.drawing == copy.drawing) { self.queue.push_back((copy, Some(now + AGAIN))); }
    }
    /// Take in a finished copy and start the next. Returns why it failed, if it did.
    fn take(&mut self, now: Instant) -> Option<Result<(), String>> {
        let (copy, result) = self.taken()?;
        if result.is_err() { self.fail(copy, now); }
        self.start(now);
        self.clear_away();
        Some(result)
    }
    /// The copy that was under way, once it is written or has failed.
    fn taken(&mut self) -> Option<(Arc<Copy>, Result<(), String>)> {
        let (copy, job) = self.job.take()?;
        let (written, result) = match job {
            Ok(mut job) => match job.poll() {
                Some(done) => done.unwrap_or_else(|_| (None, Err("the copy did not finish".into()))),
                None => { self.job = Some((copy, Ok(job))); return None; }
            },
            Err(done) => done,
        };
        if let Some(kept) = self.kept.get_mut(&copy.drawing) { kept.written = written; }
        Some((copy, result))
    }
    /// Whether a closed drawing waits for another try.
    fn waits(&self) -> bool { self.queue.iter().any(|(_, from)| from.is_some()) }
    /// The same, for what the user has to hear of it: once why copies fail, and that they do no more.
    pub fn poll(&mut self, now: Instant) -> Option<News> {
        match self.take(now)? {
            Ok(()) => if self.waits() { None } else { self.told.take().map(News::Works) },
            Err(why) => {
                if self.told.is_some() { return None; }
                let text = if self.waits() { format!("The copy of a closed drawing waits here until it can be written: {why}") } else { format!("Unsaved work is not being kept: {why}") };
                self.told = Some(text.clone());
                Some(News::Fails(text))
            }
        }
    }
    /// Write all copies before the program ends, with one more try for each that failed before. The one under way comes to its
    /// end, and the others are written here, for which it takes no thread. Returns what is in no file then.
    pub fn finish(&mut self) -> Result<(), Lost> {
        while self.job.is_some() {
            match self.taken() {
                Some((copy, Err(_))) if !self.queue.iter().any(|(newer, _)| newer.drawing == copy.drawing) => self.queue.push_front((copy, None)),
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        }
        let Some(folder) = self.folder.clone() else { return Ok(()) };
        let (mut failed, mut lost) = (None, Vec::new());
        for (copy, _) in std::mem::take(&mut self.queue) {
            let (written, result) = write(&folder, &copy, self.kept.get(&copy.drawing).and_then(|kept| kept.written.clone()));
            if let Some(kept) = self.kept.get_mut(&copy.drawing) { kept.written = written; }
            let Err(why) = result else { continue };
            lost.push((copy.drawing, copy.image.state()));
            failed = Some(why);
            self.fail(copy, Instant::now());
        }
        self.clear_away();
        let known = lost.iter().all(|one| self.warned.contains(one));
        self.warned = lost;
        failed.map_or(Ok(()), |why| Err(Lost { why, known }))
    }
}

#[cfg(test)]
thread_local! { pub static NO_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Run it on a thread, unless there is none to have, as a test can say.
fn thread(work: impl FnOnce() -> Done + Send + 'static) -> std::io::Result<Job<Done>> {
    #[cfg(test)] if NO_THREAD.get() { return Err(std::io::ErrorKind::WouldBlock.into()); }
    Job::start("guskit-keeper", move |_| work())
}

/// Write `copy` over the drawing's earlier copy, or to a new file if there is none or somebody
/// changed it since. Returns the drawing's file, and why the write failed.
fn write(folder: &Path, copy: &Copy, written: Option<Written>) -> Done {
    let encode = || file_io::pack_copy(&copy.image, copy.look).map_err(|e| e.to_string());
    let done = |path: PathBuf, result: SaveResult| match result {
        SaveResult::Saved => match Stat::of(&path) {
            Ok(stat) => (Some(Written { path, stat }), Ok(())),
            Err(e) => (None, Err(e.to_string())),
        },
        SaveResult::Failed(e) | SaveResult::Unconfirmed(e) => (None, Err(e.to_string())),
    };
    // A PNG that a Gus Kit of before made stays as it is.
    if let Some(Written { path, stat }) = written.filter(|w| file_io::is_drawing(&w.path) && Stat::of(&w.path).is_ok_and(|now| now == w.stat)) {
        return match encode() {
            Ok(bytes) => match atomic_file::save(&path, &bytes) {
                // The earlier copy is still whole; the next try writes over it.
                SaveResult::Failed(e) => (Some(Written { path, stat }), Err(e.to_string())),
                result => done(path, result),
            },
            Err(e) => (Some(Written { path, stat }), Err(e)),
        };
    }
    let bytes = match encode() { Ok(bytes) => bytes, Err(e) => return (None, Err(e)) };
    if let Err(e) = std::fs::create_dir_all(folder) { return (None, Err(e.to_string())); }
    let when = breengel::local_time::in_file_name(breengel::local_time::now());
    for name in versions::version_names(&copy.name, &when) {
        let path = folder.join(name);
        if path.symlink_metadata().is_ok() { continue; }
        let mut publish = Publish::new(StdOperations, None, String::new());
        let result = atomic_file::save_with(&mut publish, &path, &bytes);
        if !publish.taken { return done(path, result); }
    }
    (None, Err("no free file name".into()))
}
