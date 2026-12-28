//! A drawing as a `.gus` file, and back. docs/guskit-format.md has the format byte by byte.
//!
//! After four bytes that name the format and its version come parts, each with its type, its length, and a checksum: where
//! somebody looked, a small picture, the textures that people made, the paper, its background, the things (`super::scene::pack`),
//! the tree of layers (`super::scene::tree`), the words of the texts, the proportions of letters, and one that ends the file. A reader
//! passes over a part that it does not know, unless the part says that it must be known.
//!
//! What a file unpacks to and how many pixels it gives are limited by how long it is (`allowed`), so that a small file from
//! a stranger takes no large memory. A drawing that needs more gets a part that only makes its file longer.
use super::{super::scene::{pack::{self, Gathered}, Drawing}, tiny, Error, Look, Opened};
use gus_image::{crc::crc32, deflate::zlib_compact, inflate::zlib_decompress_exact};

/// The first byte is no letter, so that nothing takes the file for a text.
const MAGIC: [u8; 4] = *b"\x89GUS";
const VERSION: u8 = 1;

const VIEW: &[u8; 4] = b"VIEW";
const TINY: &[u8; 4] = b"TINY";
const PAPER: &[u8; 4] = b"PAPR";
const THINGS: &[u8; 4] = b"THNG";
/// A background as it was before somebody drew on it, for the eraser. A Gus Kit that does not know it shows the same
/// drawing, and its eraser bares the paper there.
const BACK: &[u8; 4] = b"BACK";
/// The textures that people made and that the drawing uses. One without them would show gray in their place, so a Gus Kit that
/// does not know it says that it needs the newer one.
const MADE: &[u8; 4] = b"TXTR";
/// The groups, the names, what is hidden and locked, and who made and changed each thing. An older Gus Kit would show what is
/// hidden, and a save by it would lose the groups, so with any of that it must know the part. Without, it opens the file.
const TREE: &[u8; 4] = b"TREE";
/// What the texts say, with their fonts and sizes. A Gus Kit that does not know it shows the same drawing, and cannot set the
/// letters again.
const WORDS: &[u8; 4] = b"WORD";
/// The proportions of letters whose boxes say others: they were stretched, and then made so small that whole pixels do not say it
/// any more. A Gus Kit that does not know it shows the same drawing.
const SIZE: &[u8; 4] = b"SIZE";
/// Says that Gus Kit wrote this copy of unsaved work by itself. A save over it has none, so the next run knows a copy that
/// somebody opened and saved from one that is still what it was.
const COPY: &[u8; 4] = b"COPY";
const SPACE: &[u8; 4] = b"ROOM";
/// The last one: how many things there are.
const DONE: &[u8; 4] = b"DONE";

/// What a part says of itself: that a reader that does not know it cannot open the file, and that its body is packed.
const MUST: u8 = 1;
const PACKED: u8 = 2;
/// The bytes of a part before its body: its type, that, its length in the file, and its length unpacked.
const HEAD: usize = 13;
/// How many bytes of things go into one part, at the least. Damage in one leaves the others whole.
const LARGE: usize = 1 << 20;

/// Why a file does not open.
pub enum Trouble {
    /// It has something that this Gus Kit does not know.
    Newer,
    TooLarge,
    /// It is damaged, and this is what can still be read, if anything can.
    Damaged(Option<Opened>),
    /// What is wrong with a picture.
    Other(String),
}
impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Newer => "A newer Gus Kit made this file, and this one cannot open it",
            Self::TooLarge => "This drawing needs more memory than Gus Kit gives it",
            Self::Damaged(_) => "This file is damaged",
            Self::Other(why) => why,
        })
    }
}

/// How many bytes the parts of a file of that length may have unpacked, and how many pixels its drawing.
fn allowed(length: usize) -> (i64, i64) { (length as i64 * 64 + (1 << 24), pack::room(length)) }

pub fn is_ours(file: &[u8]) -> bool { file.starts_with(&MAGIC) }

fn put(kind: &[u8; 4], how: u8, body: &[u8], file: &mut Vec<u8>) {
    let packed = (how & PACKED != 0).then(|| zlib_compact(body)).filter(|packed| packed.len() < body.len());
    let how = if packed.is_some() { how } else { how & !PACKED };
    let start = file.len();
    file.extend_from_slice(kind);
    file.push(how);
    for length in [packed.as_ref().map_or(body.len(), Vec::len), body.len()] { file.extend_from_slice(&(length as u32).to_be_bytes()); }
    file.extend_from_slice(packed.as_deref().unwrap_or(body));
    let sum = crc32(&file[start..]);
    file.extend_from_slice(&sum.to_be_bytes());
}

/// The bytes of a file with all of a drawing. `copy` says that it is one of unsaved work, which can be that nothing is left.
pub fn write(drawing: &Drawing, look: Look, copy: bool) -> Result<Vec<u8>, Error> {
    if drawing.is_bare() && !copy { return Err(Error::Empty); }
    let mut file = MAGIC.to_vec();
    file.push(VERSION);
    if copy { put(COPY, 0, &[], &mut file); }
    put(VIEW, 0, &[look.at.0 as u32, look.at.1 as u32, look.zoom].map(u32::to_be_bytes).concat(), &mut file);
    if let Some(picture) = tiny(drawing, look) { put(TINY, 0, &picture, &mut file); }
    let mut unpacked = 0;
    let mut part = |kind, how, body: Vec<u8>| { unpacked += body.len() as i64; put(kind, how | PACKED, &body, &mut file); };
    if let Some(made) = drawing.textures_to_bytes() { part(MADE, MUST, made); }
    part(PAPER, MUST, drawing.paper_to_bytes());
    if let Some(back) = drawing.back_to_bytes() { part(BACK, 0, back); }
    for things in drawing.things_to_bytes(LARGE) { part(THINGS, MUST, things); }
    if let Some((tree, must)) = drawing.tree_to_bytes() { part(TREE, if must { MUST } else { 0 }, tree); }
    if let Some(words) = drawing.words_to_bytes() { part(WORDS, 0, words); }
    if let Some(shapes) = drawing.shapes_to_bytes() { part(SIZE, 0, shapes); }
    let (bytes, pixels) = allowed(file.len());
    let missing = (unpacked - bytes).max(drawing.pixels() - pixels);
    if missing > 0 { put(SPACE, 0, &vec![0; missing as usize / 64 + 1], &mut file); }
    put(DONE, MUST, &(drawing.count() as u32).to_be_bytes(), &mut file);
    Ok(file)
}

/// A part of a file. `sound` is whether its checksum is right.
struct Part<'a> { kind: &'a [u8], how: u8, length: usize, body: &'a [u8], sound: bool }
impl<'a> Part<'a> {
    /// The first one of some bytes, and those after it.
    fn first(bytes: &'a [u8]) -> Option<(Self, &'a [u8])> {
        let head = bytes.get(..HEAD)?;
        let end = HEAD.checked_add(word(&head[5..9])? as usize)?;
        let (part, sum) = (bytes.get(..end)?, bytes.get(end..end.checked_add(4)?)?);
        Some((Self { kind: &head[..4], how: head[4], length: word(&head[9..])? as usize, body: &part[HEAD..], sound: crc32(part).to_be_bytes() == *sum }, &bytes[end + 4..]))
    }
    fn unpack(&self) -> Option<std::borrow::Cow<'a, [u8]>> {
        if self.how & PACKED == 0 { return (self.length == self.body.len()).then_some(self.body.into()); }
        zlib_decompress_exact(self.body, self.length).ok().map(Into::into)
    }
}
fn word(b: &[u8]) -> Option<u32> { Some(u32::from_be_bytes(b.try_into().ok()?)) }
/// The parts of a file from its beginning, up to one that it has not whole.
fn parts(file: &[u8]) -> impl Iterator<Item = Part<'_>> {
    let mut rest = file.get(MAGIC.len() + 1..).unwrap_or(&[]);
    std::iter::from_fn(move || { let (part, after) = Part::first(rest)?; rest = after; Some(part) })
}
fn view(body: &[u8]) -> Option<Look> { Some(Look { at: (word(body.get(..4)?)? as i32, word(body.get(4..8)?)? as i32), zoom: word(body.get(8..12)?)? }) }

/// The drawing in a file that `is_ours`.
pub fn read(file: &[u8]) -> Result<Opened, Trouble> {
    match file.get(MAGIC.len()) { Some(&VERSION) => {} Some(_) => return Err(Trouble::Newer), None => return Err(Trouble::Damaged(None)) }
    let (mut bytes, pixels) = allowed(file.len());
    let mut all = Gathered::new(pixels);
    let (mut look, mut paper, mut done) = (None, false, None);
    let (mut length, mut whole, mut newer) = (MAGIC.len() + 1, true, false);
    for part in parts(file) {
        length += HEAD + part.body.len() + 4;
        // Damage, or something after the end.
        if !part.sound || done.is_some() { whole = false; continue; }
        let mine = [VIEW, MADE, PAPER, BACK, THINGS, TREE, WORDS, SIZE, DONE].into_iter().find(|kind| part.kind == *kind).filter(|_| part.how & !(MUST | PACKED) == 0);
        let Some(kind) = mine else {
            newer |= part.how & MUST != 0;
            continue;
        };
        bytes -= part.length as i64;
        if bytes < 0 { return Err(Trouble::TooLarge); }
        let Some(body) = part.unpack() else { whole = false; continue };
        // A part whose checksum is right and that says what nobody here knows is a newer one's: a texture, or a tool.
        newer |= match kind {
            VIEW => { look = view(&body); false }
            MADE => all.textures(&body).is_none(),
            PAPER => { whole &= !std::mem::replace(&mut paper, true); all.paper(&body).is_none() }
            BACK => { whole &= all.back(&body).is_some(); false }
            THINGS => all.things(&body).is_none(),
            // It can be right and not fit, where some of the things are lost.
            TREE => { let fits = all.tree(&body).is_some(); whole &= fits || part.how & MUST != 0; !fits && part.how & MUST != 0 }
            WORDS => { whole &= all.words(&body).is_some(); false }
            SIZE => { whole &= all.shapes(&body).is_some(); false }
            _ => { done = Some(word(&body)); false }
        };
        if all.room < 0 { return Err(Trouble::TooLarge); }
    }
    if !all.fits() { return Err(Trouble::TooLarge); }
    whole &= length == file.len() && paper && done.is_some();
    if whole && newer { return Err(Trouble::Newer); }
    whole &= done == Some(Some(all.count() as u32));
    let opened = Opened { drawing: all.drawing(), look };
    if whole { Ok(opened) } else { Err(Trouble::Damaged((!opened.drawing.is_bare()).then_some(opened))) }
}
/// Whether a file is a copy of unsaved work, and nobody saved over it since.
pub fn is_copy(file: &[u8]) -> bool { is_ours(file) && parts(file).any(|part| part.sound && part.kind == COPY) }
/// The small picture in a file, a PNG, of which the beginning is enough.
pub fn small(file: &[u8]) -> Option<&[u8]> { parts(file).find(|part| part.sound && part.kind == TINY).map(|part| part.body) }
