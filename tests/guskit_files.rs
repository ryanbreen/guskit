#![allow(dead_code)]
extern crate alloc;
#[path = "../app/src/guskit/canvas.rs"]
mod canvas;
#[path = "../app/src/guskit/files.rs"]
mod files;
#[path = "../app/src/guskit/scene.rs"]
mod scene;
#[path = "fixtures/guskit_ops.rs"]
mod ops;
use canvas::{textures::Paint, Canvas};
use files::{Look, Picture, Trouble};
use libcollab::wire::Area;
use scene::Drawing;
use std::time::{Duration, Instant};

const RED: Paint = Paint { texture: 0, color: [200, 0, 0] };
const SLIME: Paint = Paint { texture: 10, color: [40, 200, 60] };
const LAVA: Paint = Paint { texture: 9, color: [7; 3] };
const LOOK: Look = Look { at: (-30, 12), zoom: 300 };
/// What a part of a drawing's file says of itself.
const MUST: u8 = 1;
const PACKED: u8 = 2;
fn drawing(ops: impl IntoIterator<Item = libcollab::wire::DrawOp>) -> Drawing { let mut d = Drawing::default(); for op in ops { d.act_alone(&op); } d }
fn encode(drawing: &Drawing) -> Vec<u8> { files::pack(drawing, LOOK).unwrap() }
fn decode(file: &[u8]) -> Drawing { files::decode(file).unwrap_or_else(|why| panic!("{why}")).drawing }
/// What every other program sees of a PNG: its size and its RGB pixels.
fn seen(png: &[u8]) -> ((usize, usize), Vec<u8>) {
    let image = gus_image::png::decode(png).unwrap();
    ((image.width as usize, image.height as usize), image.pixels.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect())
}
/// Slime with an outline, lava, and a line through them, on both sides of the middle, with a strip erased.
fn moving() -> Drawing {
    drawing([ops::shape(3, 3, Some(Paint::plain([9; 3])), Some(SLIME), &[(-40, -15), (-10, 10)]), ops::shape(4, 1, None, Some(LAVA), &[(20, 5), (30, 5)]), ops::stroke(5, RED, &[(-20, -5), (20, 20)]), ops::erase(4, &[(-30, -25), (-30, 24)])])
}
/// A picture from elsewhere under all that a user can do, with letters, a polygon, and paper in a color of its own.
fn everything() -> Drawing {
    let pixels: Vec<u8> = (0..40 * 30 * 3).map(|i| (i * 7 % 251) as u8).collect();
    let mut d = Drawing::of_picture(Canvas::from_pixels(40, 30, &pixels).unwrap().into()).unwrap();
    let mut dice = ops::Dice(11, true, (-60, -40));
    for _ in 0..120 { let op = ops::some_op(&mut dice, (200, 120), &d); d.act_alone(&op); }
    for op in [ops::shape(9, 3, Some(RED), Some(SLIME), &[(150, 90), (190, 60), (230, 95), (200, 130)]), ops::fill((-3000, 500), Paint::plain([120, 170, 250]))] { d.act_alone(&op); }
    d
}
/// Each thing by itself, as a file has it.
fn things(drawing: &Drawing) -> Vec<Vec<u8>> { drawing.things_to_bytes(1).collect() }
fn assert_same(a: &Drawing, b: &Drawing) {
    assert!(things(a) == things(b) && a.paper_to_bytes() == b.paper_to_bytes() && a.state() == b.state());
    assert_eq!(a.used(), b.used());
    let used = a.used().unwrap().wider(20);
    assert!(a.part(used).same(&b.part(used)));
}

/// The parts of a drawing's file: what each is, what it says of itself, and its body unpacked.
fn parts(file: &[u8]) -> Vec<([u8; 4], u8, Vec<u8>)> {
    assert_eq!(&file[..5], b"\x89GUS\x01");
    let (mut at, mut all) = (5, Vec::new());
    let word = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap());
    while at < file.len() {
        let (how, end) = (file[at + 4], at + 13 + word(at + 5) as usize);
        assert_eq!(word(end), gus_image::crc::crc32(&file[at..end]));
        let body = if how & PACKED != 0 { gus_image::inflate::zlib_decompress_exact(&file[at + 13..end], word(at + 9) as usize).unwrap() } else { file[at + 13..end].to_vec() };
        assert_eq!(body.len(), word(at + 9) as usize);
        all.push((file[at..at + 4].try_into().unwrap(), how, body));
        at = end + 4;
    }
    all
}
/// A part under the right checksum, whose body is `length` bytes long by its own account.
fn claims(kind: &[u8], how: u8, body: &[u8], length: usize) -> Vec<u8> {
    let part = [kind, &[how], &(body.len() as u32).to_be_bytes(), &(length as u32).to_be_bytes(), body].concat();
    [&part[..], &gus_image::crc::crc32(&part).to_be_bytes()].concat()
}
fn file_of<'a>(parts: impl IntoIterator<Item = (&'a [u8; 4], u8, &'a [u8])>) -> Vec<u8> {
    parts.into_iter().fold(b"\x89GUS\x01".to_vec(), |file, (kind, how, body)| [file, claims(kind, how & !PACKED, body, body.len())].concat())
}
fn body(file: &[u8], kind: &[u8; 4]) -> Vec<u8> { parts(file).into_iter().find(|part| part.0 == *kind).unwrap().2 }

/// The parts are in the order and of the kinds that docs/guskit-format.md says, and all of the drawing is in them.
#[test]
fn a_drawing_comes_back_thing_by_thing_and_pixel_by_pixel() {
    let mut drawn = everything();
    let file = encode(&drawn);
    println!("{} things: {} bytes", drawn.count(), file.len());
    let kinds: Vec<_> = parts(&file).iter().map(|(kind, how, _)| (*kind, how & MUST != 0)).collect();
    assert_eq!(kinds, [(*b"VIEW", false), (*b"TINY", false), (*b"PAPR", true), (*b"THNG", true), (*b"DONE", true)]);
    let opened = files::decode(&file).unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(opened.look, Some(LOOK));
    let mut opened = opened.drawing;
    assert_same(&opened, &drawn);
    assert!(things(&drawn).len() > 40 && encode(&opened) == file);
    // It goes on where it was.
    let id = |d: &Drawing| d.shows((190, 95), 0).unwrap();
    let place = opened.thing(id(&opened)).unwrap().place();
    for d in [&mut opened, &mut drawn] { let id = id(d); d.settle(); d.act_alone(&ops::place(d.shows((190, 95), 0).unwrap_or(id), place.moved((40, -80)), (40, -80))); }
    assert_same(&opened, &drawn);
}

/// A text keeps its words in a file and for a guest, where it was moved to as well, unless somebody poured into it. They take
/// little beside its letters. A file from before has none, and so has what another Gus Kit would make of this one: there it is
/// the same drawing. Words that make no sense give a drawing without them, or none.
#[test]
fn a_file_has_the_words_of_its_texts_and_does_without() {
    use libcollab::wire::{Change, DrawOp, Words};
    let words = |text: &str, at: i32| Words { text: text.into(), font: "Ubuntu Mono".into(), size: 24, room: 400, area: Area::new(at, 5, 400, 90) };
    let write = |text: &str, at: i32| {
        let levels: Vec<u8> = (0..400 * 80).map(|i| if i / 7 % 5 == 0 { 15 } else { 0 }).collect();
        DrawOp::Text { gesture: 1, part: 0, of: None, paint: SLIME.into(), words: Some(words(text, at).into()), area: Area::new(at, 10, 400, 80), coverage: libcollab::coverage::pack(&levels).into() }
    };
    let mut drawn = moving();
    for op in [write("first", 100), write("poured over", 600), ops::stroke(5, RED, &[(5, 200), (9, 300)]), write("last\none", 1100)] { drawn.act_alone(&op); }
    let ids: Vec<_> = [100, 600, 1100].map(|x| drawn.shows((x, 10), 0).unwrap()).into();
    drawn.act_alone(&ops::fill((600, 10), RED));
    drawn.act_alone(&ops::place(ids[0], Area::new(130, -40, 400, 80), (30, -50)));
    let says = |drawing: &Drawing| [(130, -40), (600, 10), (1100, 10)].map(|at| drawing.thing(drawing.shows(at, 0).unwrap()).unwrap().words());
    let expected = [Some(Words { area: Area::new(130, -45, 400, 90), ..words("first", 100) }), None, Some(words("last\none", 1100))];
    assert_eq!(says(&drawn), expected);
    let file = encode(&drawn);
    let all = parts(&file);
    let (at, word) = all.iter().enumerate().find(|(_, part)| part.0 == *b"WORD").unwrap();
    println!("words of {} bytes in a file of {}", word.2.len(), file.len());
    assert!(word.1 & MUST == 0 && word.2.len() < 90);
    let opened = decode(&file);
    assert_same(&opened, &drawn);
    assert_eq!(says(&opened), expected);
    assert_eq!(Drawing::from_bytes(&drawn.to_bytes()).map(|guest| says(&guest)), Some(expected));

    let with = |body: Option<&[u8]>| file_of(all.iter().enumerate().filter_map(|(i, part)| if i == at { Some((&part.0, part.1, body?)) } else { Some((&part.0, part.1, &part.2[..])) }));
    let before = decode(&with(None));
    assert_eq!(says(&before), [None, None, None]);
    assert!(before.part(before.used().unwrap()).same(&drawn.part(drawn.used().unwrap())) && !parts(&encode(&before)).iter().any(|part| part.0 == *b"WORD"));
    let mut change = |to: &dyn Fn(&mut Vec<u8>)| { let mut body = word.2.clone(); to(&mut body); files::decode(&with(Some(&body))) };
    // A newer one says more of a text than this one knows, and that text alone does without.
    let extra = change(&|body| { body[3] += 1; let end = 4 + usize::from(word.2[3]); body.insert(end, 7); });
    assert_eq!(says(&extra.unwrap_or_else(|why| panic!("{why}")).drawing), [None, None, Some(words("last\none", 1100))]);
    for i in 0..word.2.len() { for flip in [1, 0x40, 0x80, 0xff] { if let Ok(opened) = change(&|body| body[i] ^= flip) { assert_eq!(opened.drawing.count(), drawn.count()); } } }
    // And it can go on without them by being pulled, which leaves none that would be wrong.
    drawn.act_alone(&DrawOp::Change { thing: ids[2], change: Change::Place { to: Area::new(1100, 10, 500, 100), shift: (0, 0) } });
    assert_eq!(says(&drawn)[2], None);
}

/// Letters that an older Gus Kit stretched keep the proportions that they had then, also when they were saved so small that whole
/// pixels say those that they were drawn with as well. An older file, and one that says it wrong, is the same drawing.
#[test]
fn a_file_has_the_proportions_of_letters_that_are_too_small_to_say_them() {
    use libcollab::wire::{DrawOp, Words};
    let levels = vec![15; 400 * 100];
    let words = Words { text: "Gus".into(), font: "Ubuntu Mono".into(), size: 100, room: 400, area: Area::new(100, 10, 400, 100) };
    let write = DrawOp::Text { gesture: 1, part: 0, of: None, paint: SLIME.into(), words: Some(words.into()), area: Area::new(100, 10, 400, 100), coverage: libcollab::coverage::pack(&levels).into() };
    let mut drawn = drawing([ops::stroke(5, RED, &[(5, 200), (9, 300)]), write]);
    let letters = |d: &Drawing| d.rows().map(|(id, thing)| (id, thing.clone())).find(|(_, thing)| thing.is_letters()).unwrap();
    let place = |d: &mut Drawing, w: i32, h: i32| { let id = letters(d).0; d.act_alone(&ops::place(id, Area::new(100, 10, w, h), (0, 0))); };
    let has = |file: &[u8]| parts(file).iter().position(|part| part.0 == *b"SIZE");
    place(&mut drawn, 300, 100);
    // As an older one wrote it: the two boxes say all.
    let file = encode(&drawn);
    assert!(has(&file).is_none());
    let mut drawn = decode(&file);
    place(&mut drawn, 6, 2);
    let file = encode(&drawn);
    for mut opened in [decode(&file), Drawing::from_bytes(&drawn.to_bytes()).unwrap()] {
        assert_same(&opened, &drawn);
        let (across, down) = letters(&opened).1.proportions();
        assert_eq!(((across, down), scene::beside(300, across, down)), ((300, 100), 100));
        // And they have them for good.
        place(&mut opened, 300, 100);
        assert_eq!(letters(&decode(&encode(&opened))).1.proportions(), (300, 100));
    }
    let (all, at) = (parts(&file), has(&file).unwrap());
    assert!(all[at].1 & MUST == 0);
    let with = |body: Option<&[u8]>| files::decode(&file_of(all.iter().enumerate().filter_map(|(i, part)| if i == at { Some((&part.0, part.1, body?)) } else { Some((&part.0, part.1, &part.2[..])) })));
    let seen = |d: &Drawing| d.part(d.used().unwrap());
    assert!(seen(&with(None).unwrap_or_else(|why| panic!("{why}")).drawing).same(&seen(&drawn)));
    for i in 0..all[at].2.len() { for flip in [1, 0x40, 0x80, 0xff] {
        let mut body = all[at].2.clone();
        body[i] ^= flip;
        // Whatever it says, they are proportions of the box that the letters have.
        if let Ok(opened) = with(Some(&body)) { let (w, h) = letters(&opened.drawing).1.proportions(); assert!(w > 0 && h > 0 && (scene::beside(6, w, h) == 2 || scene::beside(2, h, w) == 6), "{w} by {h}"); }
    } }
}

/// A file that was cut off or changed anywhere is refused, and what is whole in it is there to be offered.
#[test]
fn a_cut_or_changed_drawing_is_refused_and_what_is_whole_in_it_is_offered() {
    let drawn = moving();
    let file = encode(&drawn);
    println!("{} bytes", file.len());
    for end in 0..file.len() {
        let Err(why) = files::decode(&file[..end]) else { panic!("cut to {end} bytes") };
        assert!(if end < 4 { matches!(why, Trouble::Other(_)) } else { matches!(why, Trouble::Damaged(_)) }, "cut to {end} bytes: {why}");
    }
    let mut changed = file.clone();
    for at in 0..file.len() { for flip in [1, 0x20, 0xff] {
        changed[at] ^= flip;
        assert!(files::decode(&changed).is_err(), "byte {at} by {flip}");
        changed[at] = file[at];
    } }
    assert!(files::decode(&[&file[..], b"more"].concat()).is_err());

    // Each thing in a part of its own, as the parts of a large drawing have many: one is damaged.
    let (paper, each) = (drawn.paper_to_bytes(), things(&drawn));
    let count = (each.len() as u32).to_be_bytes();
    let whole = file_of([(b"PAPR", MUST, &paper[..])].into_iter().chain(each.iter().map(|thing| (b"THNG", MUST, &thing[..]))).chain([(b"DONE", MUST, &count[..])]));
    assert_same(&decode(&whole), &drawn);
    let mut torn = whole.clone();
    torn[5 + 17 + paper.len() + 13 + 2] ^= 4;
    for (file, left) in [(&torn[..], &each[1..]), (&whole[..whole.len() - 21], &each), (&whole[..whole.len() - 22], &each[..each.len() - 1])] {
        let Err(Trouble::Damaged(Some(what))) = files::decode(file) else { panic!("nothing is left") };
        assert!(things(&what.drawing) == left);
    }
}

/// Bytes that somebody made on purpose, under right checksums, give a drawing or a message, soon, and in little memory.
#[test]
fn a_hostile_drawing_is_refused_without_harm() {
    let file = file_of(parts(&encode(&moving())).iter().filter(|part| part.0 != *b"TINY").map(|(kind, how, body)| (kind, *how, &body[..])));
    let all = parts(&file);
    for (i, (.., body)) in all.iter().enumerate() { for at in 0..body.len() { for flip in [1, 0x40, 0x80, 0xff] {
        let mut body = body.clone();
        body[at] ^= flip;
        if let Ok(opened) = files::decode(&file_of(all.iter().enumerate().map(|(j, part)| (&part.0, part.1, if i == j { &body[..] } else { &part.2[..] })))) { opened.drawing.used(); }
    } } }

    let start = Instant::now();
    let paper = Drawing::default().paper_to_bytes();
    let refused = |parts: &[Vec<u8>]| matches!(files::decode(&[&b"\x89GUS\x01"[..], &parts.concat()].concat()), Err(Trouble::TooLarge));
    // A part that says it is huge, and many that are large in turn.
    let zeros = gus_image::deflate::zlib_compact(&vec![0; 6 << 20]);
    assert!(refused(&[claims(b"PAPR", MUST | PACKED, &zeros, u32::MAX as usize)]));
    assert!(refused(&vec![claims(b"THNG", MUST | PACKED, &zeros, 6 << 20); 8]));
    // Three pictures of the largest size in few bytes.
    let picture = things(&Drawing::of_picture(Canvas::new(4096, 4096).into()).unwrap()).remove(0);
    assert!(refused(&[claims(b"PAPR", MUST, &paper, paper.len()), claims(b"THNG", MUST | PACKED, &gus_image::deflate::zlib_compact(&picture), picture.len()).repeat(3)]));
    println!("three that want much memory: {:?}", start.elapsed());
    assert!(start.elapsed() < Duration::from_secs(10));
}

/// A part that a reader does not know is passed over or makes the file a newer Gus Kit's, as the part itself says; and so
/// does a texture that it does not know.
#[test]
fn a_file_of_a_newer_gus_kit_says_so() {
    let drawn = moving();
    let mut file = encode(&drawn);
    let done = file.split_off(file.len() - 21);
    let with = |how: u8| [&file[..], &claims(b"SONG", how, b"la la", 5), &done].concat();
    assert_same(&decode(&with(0)), &drawn);
    // Bits that nobody has yet, and packed in another way.
    assert_same(&decode(&with(0x84)), &drawn);
    let newer = |file: &[u8]| matches!(files::decode(file), Err(why @ Trouble::Newer) if why.to_string() == "A newer Gus Kit made this file, and this one cannot open it");
    assert!(newer(&with(MUST)));
    file.extend_from_slice(&done);
    let mut all = parts(&file);
    let things = &mut all.iter_mut().find(|part| part.0 == *b"THNG").unwrap().2;
    let at = things.windows(4).position(|w| w == [0, 200, 0, 0]).unwrap();
    // Up to 252 they are those that people made.
    things[at] = 253;
    assert!(newer(&file_of(all.iter().map(|(kind, how, body)| (kind, *how, &body[..])))));
    file[4] = 2;
    assert!(newer(&file));
}

/// A drawing opens again however few bytes it packs to: its file is as long as its memory asks for.
#[test]
fn a_large_drawing_that_packs_well_opens_again() {
    let mut sky = Drawing::of_picture(Canvas::new(4096, 4096).into()).unwrap();
    let picture = things(&sky).remove(0);
    let paper = sky.paper_to_bytes();
    // Three of them, after a corner and no texture that somebody made, which `Drawing::from_bytes` takes from a session if the bytes are as many as their memory asks for.
    let mut bytes = [&[0, 0, 0][..], &paper, &[3], &picture[1..], &picture[1..], &picture[1..]].concat();
    assert!(Drawing::from_bytes(&bytes).is_none());
    bytes.resize(bytes.len() + (1 << 18), 0);
    sky = Drawing::from_bytes(&bytes).unwrap();
    assert_eq!((sky.count(), sky.pixels()), (3, 3 << 24));
    let sent = sky.to_bytes();
    assert!(sent.len() < bytes.len() && Drawing::from_bytes(&sent).is_some_and(|guest| guest.state() == sky.state()));
    let file = encode(&sky);
    println!("three flat pictures of 4096 by 4096: {} KiB", file.len() >> 10);
    assert!(parts(&file).iter().any(|part| part.0 == *b"ROOM") && file.len() < 2 << 20);
    assert!(decode(&file).state() == sky.state());
    assert!(!parts(&encode(&moving())).iter().any(|part| part.0 == *b"ROOM"));
}

/// A drawing's file has a small picture of itself near its beginning, and a copy of unsaved work says that it is one.
#[test]
fn a_drawing_s_file_has_a_small_picture_and_a_copy_says_what_it_is() {
    let wide = drawing([ops::stroke(200, RED, &[(-9000, 0), (9000, 0)]), ops::stroke(200, SLIME, &[(-9000, 4000), (9000, 4000)])]);
    for (drawn, size) in [(&moving(), None), (&wide, Some((480, 112)))] {
        let file = encode(drawn);
        let (pixels, (w, h)) = files::glimpse(&file[..file.len() - 100]).unwrap();
        let used = drawn.used().unwrap();
        assert_eq!((w, h), size.unwrap_or((used.w as usize, used.h as usize)));
        assert_eq!(pixels.len(), w * h * 3);
        if size.is_none() { assert_eq!(pixels, drawn.part(used).still()); } else { assert_eq!((pixels[(2 * w + 240) * 3], pixels[(h / 2 * w + 240) * 3]), (200, 255)); }
        let copy = files::pack_copy(drawn, LOOK).unwrap();
        assert!(files::is_copy(&copy) && !files::is_copy(&file) && decode(&copy).state() == drawn.state());
    }
}

/// What a list of files shows of one that nobody chose takes little of it, however long it is: of a drawing only its
/// beginning, and of a picture nothing once it is longer than any that is shown. A picture is shown as it is, and one of
/// before without the white paper round what is drawn.
#[test]
fn a_small_picture_of_any_file_takes_little_memory() {
    /// A file that begins so and never ends.
    struct Endless<'a> { first: &'a [u8], read: usize }
    impl std::io::Read for Endless<'_> {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            for (i, b) in to.iter_mut().enumerate() { *b = self.first.get(self.read + i).copied().unwrap_or(0); }
            self.read += to.len();
            Ok(to.len())
        }
    }
    let mut white = Canvas::new(60, 40);
    white.pencil(&[(10, 12), (20, 12)], [1, 2, 3]);
    let page = files::export(&Drawing::of_picture(white.into()).unwrap(), LOOK, Picture::Whole).unwrap();
    let bare = file_of(parts(&encode(&moving())).iter().filter(|part| part.0 != *b"TINY").map(|(kind, how, body)| (kind, *how, &body[..])));
    for (first, most) in [(&bare[..], 1 << 20), (&page[..page.len() - 12], (32 << 20) + 1), (b"BM", (32 << 20) + 1), (b"some text", 1 << 20)] {
        let mut file = Endless { first, read: 0 };
        assert!(files::glimpse(&mut file).is_none());
        assert!(file.read <= most, "{} bytes", file.read);
    }
    let glimpse = |file: &[u8]| files::glimpse(file).map(|(pixels, size)| (size, pixels));
    let moving = &include_bytes!("fixtures/guskit_moving.png")[..];
    assert!(glimpse(&bare).is_none() && glimpse(&page) == Some(seen(&page)) && glimpse(moving) == Some(seen(moving)));
    let (at, end) = (chunk(moving, b"gkOB").unwrap(), page.len() - 12);
    let before = [&page[..end], &moving[at], &page[end..]].concat();
    assert!(glimpse(&before) == Some(((11, 1), [1, 2, 3].repeat(11))));
}
/// A drawing's file has no more in it than a drawing keeps, so that somebody who joins has every thing that the one with
/// the file has.
#[test]
fn a_file_with_more_than_a_drawing_keeps_is_refused() {
    // 2.4 MB each in memory, of 25.2.
    let long: Vec<(i32, i32)> = (0..300_000).map(|i| (i % 2, i % 3)).collect();
    let one = things(&drawing([ops::stroke(1, RED, &long)])).remove(0);
    let paper = Drawing::default().paper_to_bytes();
    let file = |many: usize| file_of([(b"PAPR", MUST, &paper[..])].into_iter().chain(std::iter::repeat_n((b"THNG", MUST, &one[..]), many)).chain([(b"DONE", MUST, &(many as u32).to_be_bytes()[..])]));
    let host = decode(&file(10));
    let guest = Drawing::from_bytes(&host.to_bytes()).unwrap();
    assert!((host.count(), guest.count()) == (10, 10) && guest.state() == host.state());
    assert!(matches!(files::decode(&file(11)), Err(Trouble::TooLarge)));
}

/// The picture is exactly what is drawn, with nothing else in its file, and a picture from elsewhere opens as one thing
/// with paper round it, which moves.
#[test]
fn an_export_is_the_used_rectangle_and_nothing_else_and_opens_as_a_thing() {
    let drawn = drawing([ops::stroke(1, RED, &[(-5, 3)]), ops::stroke(3, Paint::plain([17, 42, 201]), &[(20, 40), (30, 40)])]);
    let used = Area::new(-5, 3, 37, 39);
    assert_eq!(drawn.used(), Some(used));
    let png = files::export(&drawn, LOOK, Picture::Whole).unwrap();
    assert_eq!(seen(&png), ((37, 39), drawn.part(used).pixels().to_vec()));
    for png in [&png, &files::export(&moving(), LOOK, Picture::Whole).unwrap()] {
        let (mut at, mut kinds) = (8, Vec::new());
        while at < png.len() { kinds.push(&png[at + 4..at + 8]); at += 12 + u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize; }
        kinds.dedup();
        assert_eq!(kinds, [b"IHDR", b"IDAT", b"IEND"]);
    }
    let opened = files::decode(&png).unwrap_or_else(|why| panic!("{why}"));
    assert!(opened.look.is_none() && opened.drawing.used() == Some(Area::new(0, 0, 37, 39)));
    let mut opened = opened.drawing;
    assert_eq!(opened.part(Area::new(0, 0, 37, 39)).pixels(), drawn.part(used).pixels());
    let id = opened.shows((0, 0), 0).unwrap();
    opened.act_alone(&ops::place(id, Area::new(-900, 70, 37, 39), (-900, 70)));
    assert_eq!((opened.used(), opened.part(Area::new(-900, 70, 37, 39)).pixels()), (Some(Area::new(-900, 70, 37, 39)), drawn.part(used).pixels()));
    assert_eq!(opened.part(Area::new(0, 0, 1, 1)).pixels(), [255; 3]);
}
#[test]
fn malformed_unknown_and_empty_are_refused() {
    for bytes in [&b""[..], b"not an image", b"BM", b"\x89PNG\r\n\x1a\n", b"\x89GUS"] { assert!(files::decode(bytes).is_err()); }
    assert_eq!(files::pack(&Drawing::default(), LOOK), Err(files::Error::Empty));
    assert_eq!(files::export(&Drawing::default(), LOOK, Picture::Smaller), Err(files::Error::Empty));
}
/// The largest picture that is written opens again, and what is larger is written only as a smaller one, which has the
/// first and the last of what is drawn, wherever a pixel of it starts.
#[test]
fn the_largest_picture_opens_again_and_a_smaller_one_has_both_ends() {
    let mut page = Canvas::new(4096, 4096);
    page.pencil(&[(0, 0), (4095, 4095)], [1, 2, 3]);
    let shape = drawing([ops::shape(3, 5, None, Some(RED), &[(100, 100), (16_483, 1123)])]);
    for (drawing, (w, h)) in [(Drawing::of_picture(page.into()).unwrap(), (4096, 4096)), (shape, (16_384, 1024))] {
        let png = files::export(&drawing, LOOK, Picture::Whole).unwrap();
        assert_eq!((seen(&png).0, decode(&png).used()), ((w, h), Some(Area::new(0, 0, w as i32, h as i32))));
    }
    for (left, right) in [(1, 16_386), (0, 16_385), (-3, 16_384), (-16_385, 1)] {
        let wide = drawing([left, right].map(|x| ops::stroke(1, RED, &[(x, 0)])));
        assert!(matches!(files::export(&wide, LOOK, Picture::Whole), Err(files::Error::TooLarge(..))) == (right - left >= 16_384));
        let ((w, h), pixels) = seen(&files::export(&wide, LOOK, Picture::Smaller).unwrap());
        let shows = |x: usize| (0..h).any(|y| pixels[(y * w + x) * 3..][..3] != [255; 3]);
        assert!(shows(0) && shows(w - 1) && w <= 16_384, "{left} to {right}: {w} by {h}");
    }
}
/// Paper in a color of its own fills what lies between, also with nothing on it, and comes back without an end.
#[test]
fn the_paper_fills_what_lies_between_and_comes_back() {
    for paper in [Paint::plain([120, 170, 250]), LAVA, Paint { texture: canvas::textures::NIGHT, color: [5, 6, 14] }] {
        let bare = drawing([ops::fill((0, 0), paper)]);
        let dots = drawing([ops::stroke(1, RED, &[(-50, 0)]), ops::stroke(1, RED, &[(49, 9)]), ops::fill((0, 0), paper)]);
        for (d, size) in [(bare, (640, 400)), (dots, (100, 10))] {
            assert_eq!(seen(&files::export(&d, LOOK, Picture::Whole).unwrap()).0, size);
            let opened = decode(&encode(&d));
            assert!(opened.state() == d.state() && opened.moves() == (paper == LAVA));
            let far = Area::new(5_000_000, -3_000_000, 40, 40);
            assert!(opened.part(far).same(&d.part(far)) && opened.part(far).still() != vec![255; 4800]);
        }
    }
}
/// The small picture of a night with marks very far apart is made as fast as any other: unsaved work waits for it, too.
#[test]
fn a_night_with_marks_far_apart_has_a_small_picture_soon() {
    let night = Paint { texture: canvas::textures::NIGHT, color: [5, 6, 14] };
    for far in [(1_000_000, 1_000_000), (2_000_000, 0), (16_000_000, 16_000_000)] {
        let d = drawing([ops::fill((0, 0), night), ops::stroke(9, RED, &[(0, 0)]), ops::stroke(9, RED, &[far])]);
        let begun = Instant::now();
        let (pixels, _) = files::glimpse(&encode(&d)[..]).unwrap();
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?} for {far:?}", begun.elapsed());
        assert!(pixels.chunks_exact(3).filter(|p| **p == night.color).count() * 4 > pixels.len(), "{far:?}");
    }
}

/// Where a chunk of that name begins, with the four bytes of its length, and where it ends.
fn chunk(png: &[u8], name: &[u8; 4]) -> Option<std::ops::Range<usize>> {
    let at = png.windows(4).position(|w| w == name)? - 4;
    Some(at..at + 12 + u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize)
}
fn chunk_body(png: &[u8], name: &[u8; 4]) -> Vec<u8> { let at = chunk(png, name).unwrap(); png[at.start + 8..at.end - 4].to_vec() }
/// The file with that chunk's body changed, under the right checksum.
fn with(png: &[u8], name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let (at, chunk) = (chunk(png, name).unwrap(), [name, body].concat());
    [&png[..at.start], &(body.len() as u32).to_be_bytes(), &chunk, &gus_image::crc::crc32(&chunk).to_be_bytes(), &png[at.end..]].concat()
}
/// The pictures that Gus Kit saved before it had files of its own open as the drawings that they are: with a chunk of
/// everything, and with the one of a copy of unsaved work, whose picture is smaller than the drawing.
#[test]
fn a_picture_of_before_with_a_drawing_in_it_opens_as_that_drawing() {
    let wide = drawing([ops::stroke(3, RED, &[(-600, 3), (590, 21)]), ops::shape(4, 1, None, Some(LAVA), &[(20, 5), (60, 35)])]);
    for (png, drawn, look, copy) in [
        (&include_bytes!("fixtures/guskit_moving.png")[..], moving(), Some(LOOK), false),
        (include_bytes!("fixtures/guskit_everything.png"), everything(), None, false),
        (include_bytes!("fixtures/guskit_copy.png"), wide, None, true),
    ] {
        let opened = files::decode(png).unwrap_or_else(|why| panic!("{why}"));
        assert!(opened.look.is_some() && (look.is_none() || opened.look == look));
        assert_same(&opened.drawing, &drawn);
        assert_same(&decode(&encode(&opened.drawing)), &drawn);
        assert_eq!(files::is_copy(png), copy);
        if copy { continue; }
        // What moves has other colors now than when these pictures were made. All the rest is as it is there.
        let part = drawn.part(drawn.used().unwrap());
        let (now, there, moves) = (part.still(), seen(png).1, part.materials().unwrap());
        assert!((0..moves.len()).all(|i| moves[i] != 0 || now[i * 3..i * 3 + 3] == there[i * 3..i * 3 + 3]));
    }
}
/// When another program has changed the picture of such a file, or its chunk is damaged, the picture opens as one thing.
#[test]
fn a_damaged_or_foreign_chunk_leaves_the_picture() {
    let png = &include_bytes!("fixtures/guskit_moving.png")[..];
    let still = seen(png);
    let body = chunk_body(png, b"gkOB");
    let opens = |file: &[u8]| { let d = decode(file); let used = d.used().unwrap(); (((used.w as usize, used.h as usize), d.part(used).still()) == still, d.moves()) };
    assert!(decode(&with(png, b"gkOB", &body)).moves());
    let mut bad = vec![Vec::new(), body[..body.len() - 1].to_vec(), [&body[..], &[0]].concat()];
    for (at, to) in [(0, 3), (3, body[3] ^ 1)] { let mut b = body.clone(); b[at] = to; bad.push(b); }
    for body in bad { assert_eq!(opens(&with(png, b"gkOB", &body)), (true, false)); }
    // Damage on the disk, which its checksum shows, and a file that was cut off.
    let mut torn = png.to_vec();
    torn[chunk(png, b"gkOB").unwrap().start + 30] ^= 8;
    assert_eq!(opens(&torn), (true, false));
    for end in (0..png.len()).step_by(7) { let _ = files::decode(&png[..end]); }
    // The chunk of one picture in another, as a program leaves it there that knows no better.
    let mixed = with(include_bytes!("fixtures/guskit_everything.png"), b"gkOB", &body);
    assert!(!decode(&mixed).moves() && seen(&mixed) == seen(include_bytes!("fixtures/guskit_everything.png")));
    // A few bytes that say many pieces with a color for each pixel take no large memory.
    let mut paper = [&body[..18], &[0, 0, 0, 255, 255, 255]].concat();
    libcollab::wire::put_count(40_000, &mut paper);
    for i in 0..40_000 { for n in [i % 200, i / 200] { libcollab::wire::put_int(n, &mut paper); } libcollab::wire::put_count(4096 << 3 | 2, &mut paper); paper.extend_from_slice(&[9, 9, 9]); }
    paper.push(0);
    assert!(files::decode(&with(png, b"gkOB", &paper)).is_err_and(|why| why.to_string() == Trouble::TooLarge.to_string()));
    // Whatever is in it, some drawing opens.
    for at in 18..body.len() { for flip in [1, 0x80, 0xff] {
        let mut body = body.clone();
        body[at] ^= flip;
        let _ = decode(&with(png, b"gkOB", &body));
    } }
}

/// A file of the Gus Kit before the endless canvas, and one of an older one that knew no things, open as they were: a
/// picture's worth of colored paper, with white round it now, and what can be taken can be taken still.
#[test]
fn files_of_before_open_as_they_were() {
    let png = include_bytes!("fixtures/guskit_before.png");
    let whole = Area::new(0, 0, 90, 50);
    let mut same = drawing([
        ops::shape(3, 3, Some(Paint::plain([9; 3])), Some(SLIME), &[(10, 10), (40, 35)]), ops::stroke(5, RED, &[(30, 20), (70, 45)]),
        ops::erase(4, &[(20, 0), (20, 49)]), ops::fill((80, 5), Paint::plain([120, 170, 250])),
    ]);
    let opened = files::decode(png).unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(opened.look, Some(Look { at: (45, 25), zoom: 256 }));
    let mut opened = opened.drawing;
    assert!(opened.used() == Some(whole) && opened.part(whole).same(&same.part(whole)));
    assert_eq!((opened.part(Area::new(90, 0, 1, 1)).pixels(), opened.part(Area::new(-1, 0, 1, 1)).pixels()), (&[255; 3][..], &[255; 3][..]));
    let id = opened.shows((12, 30), 0).unwrap();
    let place = opened.thing(id).unwrap().place();
    let as_drawn = opened.part(whole);
    for d in [&mut opened, &mut same] { d.settle(); d.act_alone(&ops::place(id, place.moved((30, 5)), (30, 5))); }
    assert!(opened.part(whole).same(&same.part(whole)), "the slime moved, and the paper under it is blue");
    // Saved again, it is a file of now.
    assert_same(&decode(&encode(&opened)), &opened);

    let at = chunk(png, b"gkOB").unwrap();
    let older = [&png[..at.start], &png[at.end..]].concat();
    let flat = decode(&older);
    assert!(flat.moves() && flat.used() == Some(whole) && flat.shows((12, 30), 0).is_none());
    // Slime is greener than in the picture in the file, which is from before that. All the rest is as it is there.
    let (now, there, slime) = (flat.part(whole).still(), seen(png).1, as_drawn.materials().unwrap());
    assert_eq!(now, as_drawn.still());
    assert!((0..slime.len()).all(|i| slime[i] != 0 || now[i * 3..i * 3 + 3] == there[i * 3..i * 3 + 3]));
    // Its chunk with a run or a sum that is wrong is left out, and the still picture opens.
    let body = chunk_body(&older, b"gkMT");
    let changed = |i: usize, to: u8| { let mut b = body.clone(); b[i] = to; b };
    for body in [Vec::new(), changed(0, 2), changed(4, 91), changed(12, body[12] ^ 1), changed(13, 77), changed(14, 255), body[..body.len() - 3].to_vec(), [&body[..], &[0, 0, 0, 0, 1]].concat()] {
        let still = decode(&with(&older, b"gkMT", &body));
        assert!(!still.moves() && still.used() == Some(whole) && still.part(whole).pixels() == seen(png).1);
    }
}
