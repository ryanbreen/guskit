use libcollab::coverage;
use libcollab::host::VERSION;
use libcollab::wire::{decode, encode, TELLS, Area, By, Change, DecodeError, DrawOp, Id, Look, Looks, Message, Open, Paint, Place, Point, Presence, Reader, Rest, Row, Sight, Words, BEFORE, FAR, MAX_LETTERS, MAX_POINTS, MAX_ROOM, MAX_ROWS, MAX_SIZE, TEXTURES};

const RED: Paint = Paint { texture: 0, color: [200, 1, 2] };
const SLIME: Paint = Paint { texture: 10, color: [6, 7, 8] };
const LINE: Look = Look { width: 5, line: Some(RED), inside: None, edge: None };
fn words() -> Words { Words { text: "Dear Gus,\nn\u{e4}chstes \u{1f600}".into(), font: "Ubuntu Mono".into(), size: 48, room: 300, area: Area::new(-5, 9, 300, 120) } }
fn text(part: u32, of: Option<Id>, words: Option<Words>) -> DrawOp { DrawOp::Text { gesture: 7, part, of, paint: SLIME, words: words.map(Into::into), area: Area::new(0, 0, 4, 5), coverage: [0xff, 4].into() } }

fn ops() -> Vec<DrawOp> {
    let thing = Id { peer: BEFORE, local: 70_000 };
    let change = |change| DrawOp::Change { thing, change };
    let rows = |row| DrawOp::Rows { gesture: 6, rows: [thing, Id { local: 3, ..thing }, Id { peer: 0, local: u32::MAX }].into(), row };
    vec![
        rows(Row::Lay(Place::Into(thing))), rows(Row::Lay(Place::Over(thing))), rows(Row::Lay(Place::Under(thing))), rows(Row::Group([b'x'; 64].into())),
        rows(Row::Hide(true)), rows(Row::Lock(false)), rows(Row::Name([][..].into())), rows(Row::Remove), rows(Row::Move((-5, FAR))), DrawOp::Rows { gesture: 1, rows: [][..].into(), row: Row::Group(b"sky"[..].into()) },
        DrawOp::Veil { gesture: 300, by: By::Untouched, names: vec![b"Eve".to_vec(), vec![b'y'; 64]] }, DrawOp::Sign { name: b"Bob".to_vec(), time: u32::MAX },
        DrawOp::Stroke { gesture: 3, part: 2, tool: 1, look: LINE, points: [(1, 2), (-300, 4), (FAR, -FAR), (-FAR, FAR)].into() },
        DrawOp::Shape { gesture: 200, tool: 9, look: Look { width: 100, line: Some(RED), inside: Some(SLIME), edge: Some((3, RED)) }, points: [(1, 2), (30, 4), (5, 60)].into() },
        DrawOp::Shape { gesture: 4, tool: 3, look: Look { width: 1, line: None, inside: Some(SLIME), edge: None }, points: [(-1, -2), (3, 4)].into() },
        DrawOp::Fill { gesture: 5, at: (-7, 900), paint: SLIME },
        DrawOp::Letters { gesture: 3, part: 1, paint: SLIME, area: Area::new(-1, 2, 100, 3), coverage: coverage::pack(&[[0; 98], [15; 98], [7; 98]].concat().iter().copied().chain([1, 2, 2, 0, 0, 0]).collect::<Vec<u8>>()).into() },
        text(0, None, None), text(300, Some(thing), Some(words())), text(0, None, Some(words())),
        change(Change::Place { to: Area::new(-40, 5, 300, 1), shift: (-41, 0) }), change(Change::Move { to: (-FAR, 5), shift: (300, -2) }),
        change(Change::Points([(0, 0), (64, -64)].into())),
        change(Change::Look(LINE)), change(Change::Remove),
        DrawOp::Put { gesture: 9, part: 0, rest: Rest::More, bytes: [1, 2, 3].into() },
        DrawOp::Put { gesture: 9, part: 300, rest: Rest::Paper, bytes: [5].into() },
        DrawOp::Begin { gesture: 9 }, DrawOp::Undo,
    ]
}
fn messages() -> Vec<Message> {
    let presence = Presence { at: Some((-7, 8)), tool: 10, width: 2, style: 1, paint: SLIME, points: vec![(4, 5), (7, 8)], held: Some((Id { peer: 1, local: 4 }, Change::Place { to: Area::new(1, 2, 3, 4), shift: (5, 6) })), hold: 200, beat: 0x3F };
    let mut messages = vec![
        Message::Hello { version: 1, name: b"Alice".to_vec() },
        Message::Welcome { peer: 2, sight: Sight { at: (-64, 1 << 23), zoom: 4096 }, bytes: 1 << 24 },
        Message::JoinRefused { reason: b"full".to_vec() },
        Message::SyncChunk { offset: 42, data: vec![1, 2, 3] }, Message::SyncEnd,
        Message::Ack { local: 3, global: 4 }, Message::Refused { local: 3, reason: b"no".to_vec() },
        Message::PeerJoined { peer: 2, name: b"Bob".to_vec() },
        Message::PeerLeft { peer: 2, reason: b"bye".to_vec() }, Message::Bye,
        Message::Presence { peer: 2, presence: Presence { at: None, ..presence.clone() } }, Message::Presence { peer: 2, presence: presence.clone() },
        Message::Presence { peer: 2, presence: Presence { held: Some((Id { peer: 1, local: 4 }, Change::Box { at: (-9, 300), width: MAX_ROOM })), ..presence } },
        Message::Presence { peer: 2, presence: Presence::default() }, Message::Seen { peer: 2 },
        Message::Ask { version: VERSION, ready: true, key: u64::MAX - 1, name: b"Alex".to_vec() }, Message::Answer { version: VERSION, ready: false, shirt: 0, key: 0, looks: Looks::Nowhere, drawings: Vec::new() },
        Message::Answer { version: VERSION, ready: true, shirt: 7, key: 5, looks: Looks::Mine(300), drawings: vec![Open { id: 1, name: b"fish.png".to_vec() }, Open { id: 300, name: vec![b'x'; 64] }] },
        Message::Answer { version: VERSION, ready: false, shirt: 7, key: 5, looks: Looks::Yours(2), drawings: Vec::new() }, Message::Answer { version: VERSION, ready: false, shirt: 7, key: 5, looks: Looks::Of(b"Robin".to_vec(), 200), drawings: Vec::new() },
        Message::On { own: true, visit: 300, drawing: 1 }, Message::On { own: false, visit: 1, drawing: 300 },
    ];
    for op in ops() { messages.push(Message::Op { local: 3, op: op.clone() }); messages.push(Message::Apply { global: 4, peer: 2, local: 3, op }); }
    messages
}

#[test]
fn round_trip_and_stream_boundaries() {
    let messages = messages();
    let mut stream = Vec::new();
    for message in &messages {
        let frame = encode(message).unwrap();
        assert_eq!(frame[0], 0xbc);
        assert_eq!(u16::from_le_bytes([frame[2], frame[3]]) as usize, frame.len() - 4);
        for end in 0..frame.len() { assert_eq!(decode(&frame[..end]), Ok(None)); }
        assert_eq!(decode(&frame), Ok(Some((message.clone(), frame.len()))));
        stream.extend(frame);
    }
    let mut offset = 0;
    for expected in messages { let (actual, used) = decode(&stream[offset..]).unwrap().unwrap(); assert_eq!(actual, expected); offset += used; }
    assert_eq!(offset, stream.len());
}

/// The most rows of an operation fit in a message, whatever their numbers are.
#[test]
fn the_most_rows_fit_in_a_message() {
    let ids: Vec<Id> = (0..MAX_ROWS as u32).map(|i| Id { peer: (i % 2) as u8, local: if i % 4 < 2 { 0 } else { 1 << 31 } }).collect();
    let op = DrawOp::Rows { gesture: u32::MAX, rows: ids.into(), row: Row::Group([b'x'; 64].into()) };
    assert!(op.valid() && encode(&Message::Apply { global: 1, peer: 1, local: 1, op: op.clone() }).is_ok());
    let DrawOp::Rows { rows, row, .. } = op else { unreachable!() };
    let more: Vec<Id> = rows.iter().chain(&rows[..1]).copied().collect();
    let more = DrawOp::Rows { gesture: 1, rows: more.into(), row };
    assert!(!more.valid());
    assert_eq!(after_the_wire(more), Err(DecodeError::BadValue));
}

fn after_the_wire(op: DrawOp) -> Result<(), DecodeError> { decode(&encode(&Message::Op { local: 1, op }).unwrap()).map(|_| ()) }

#[test]
fn malformed_frames_return_typed_errors() {
    assert_eq!(decode(&[0, 1, 0, 0]), Err(DecodeError::BadMagic));
    assert_eq!(decode(&[0xbc, 2, 0, 0]), Err(DecodeError::BadLength));
    assert_eq!(decode(&[0xbc, 255, 0, 0]), Err(DecodeError::UnknownType(255)));
    let mut presence = encode(&Message::Presence { peer: 1, presence: Presence { points: vec![(0, 0); 100], ..Presence::default() } }).unwrap();
    presence[4 + 1] = 4; // Neither on the image, nor with a thing in hand.
    assert_eq!(decode(&presence), Err(DecodeError::BadValue));
    presence[4 + 1] = 0;
    presence[4 + 7] = TEXTURES;
    assert_eq!(decode(&presence), Err(DecodeError::BadValue));
    presence[4 + 7] = 0;
    presence[4 + 11] = 99; // One point less than there are, and then one more.
    assert_eq!(decode(&presence), Err(DecodeError::BadLength));
    presence[4 + 11] = 101;
    assert_eq!(decode(&presence), Err(DecodeError::BadLength));

    let look = |look| after_the_wire(DrawOp::Stroke { gesture: 1, part: 0, tool: 1, look, points: [(0, 0)].into() });
    assert_eq!(look(LINE), Ok(()));
    for wrong in [Look { line: Some(Paint { texture: TEXTURES, color: [0; 3] }), ..LINE }, Look { width: 0, ..LINE }, Look { line: None, ..LINE }, Look { edge: Some((0, RED)), ..LINE }] {
        assert_eq!(look(wrong), Err(DecodeError::BadValue), "{wrong:?}");
    }
    let points = |points: Vec<Point>| after_the_wire(DrawOp::Shape { gesture: 1, tool: 9, look: LINE, points: points.into() });
    assert_eq!(points(vec![(0, 0); MAX_POINTS]), Ok(()));
    for wrong in [vec![(0, 0); MAX_POINTS + 1], vec![(0, FAR + 1)], vec![(0, 0), (-FAR - 1, 0)], vec![(i32::MIN, i32::MAX)]] {
        assert_eq!(points(wrong), Err(DecodeError::BadValue));
    }
    let place = |to| after_the_wire(DrawOp::Change { thing: Id { peer: 0, local: 1 }, change: Change::Place { to, shift: (0, 0) } });
    assert_eq!((place(Area::new(0, 0, 1, 1)), place(Area::new(0, 0, 0, 1)), place(Area::new(0, 0, 5, -5))), (Ok(()), Err(DecodeError::BadValue), Err(DecodeError::BadValue)));
    // Letters come with a value for each pixel, and for no more, in no more bytes than may be.
    let letters = |texture, w, h, coverage: &[u8]| after_the_wire(DrawOp::Letters { gesture: 1, part: 0, paint: Paint { texture, color: [0; 3] }, area: Area::new(0, 0, w, h), coverage: coverage.into() });
    assert_eq!(letters(9, 4, 5, &[0xff, 4]), Ok(()));
    let long = vec![0; coverage::MAX_BYTES + 1];
    for (texture, width, height, bytes) in [(TEXTURES, 4, 5, &[0xff, 4][..]), (9, 4, 5, &[0xff, 3]), (9, 4, 5, &[0xff, 4, 0]), (9, 4, 5, &[0x03, 0xff]), (9, 0, 5, &[]), (9, 1 << 17, 1, &[0]), (9, 1, long.len() as i32, &long)] {
        assert_eq!(letters(texture, width, height, bytes), Err(DecodeError::BadValue), "{width} by {height}");
    }
}

/// A text says no more than a person can write, and the longest one fits in a message. The width of a box is only ever in
/// somebody's hand: the drawing gets the letters.
#[test]
fn a_text_claims_no_more_than_it_can_be() {
    let long = |n: usize| "\u{1f600}".repeat(n).into();
    let after = |words: Words| after_the_wire(text(0, None, Some(words)));
    assert_eq!(after(Words { text: long(MAX_LETTERS), font: "x".repeat(64).into(), size: MAX_SIZE, room: MAX_ROOM, area: Area::new(0, 0, MAX_ROOM, FAR / 2) }), Ok(()));
    let full = DrawOp::Text { gesture: u32::MAX, part: u32::MAX, of: Some(Id { peer: 0, local: u32::MAX }), paint: SLIME, words: Some(Words { text: long(MAX_LETTERS), ..words() }.into()), area: Area::new(0, 0, 1, coverage::MAX_BYTES as i32 - 1), coverage: vec![0x01; coverage::MAX_BYTES - 1].into() };
    assert!(encode(&Message::Apply { global: u64::MAX, peer: 1, local: u32::MAX, op: full }).is_ok());
    for wrong in [
        Words { text: "".into(), ..words() }, Words { text: long(MAX_LETTERS + 1), ..words() }, Words { text: "a\u{7}".into(), ..words() }, Words { font: "".into(), ..words() },
        Words { size: 0, ..words() }, Words { size: MAX_SIZE + 1, ..words() }, Words { room: MAX_ROOM + 1, ..words() }, Words { room: 299, ..words() }, Words { area: Area::new(0, 0, 9, 0), ..words() },
    ] { assert_eq!(after(wrong.clone()), Err(DecodeError::BadValue), "{wrong:?}"); }
    let change = Change::Box { at: (0, 0), width: 50 };
    assert!(change.valid() && !Change::Box { at: (0, 0), width: 0 }.valid() && !Change::Box { at: (FAR, 0), width: 50 }.valid());
    assert!(!DrawOp::Change { thing: Id { peer: 0, local: 1 }, change }.valid());
}

/// Numbers take as many bytes as they need, in one way only, whatever their sign; and the longest stroke fits in a
/// message wherever its points lie.
#[test]
fn an_answer_holds_no_more_than_it_says_and_another_version_s_is_only_its_number() {
    let none = |version, ready| Message::Answer { version, ready, shirt: 0, key: 0, looks: Looks::Nowhere, drawings: Vec::new() };
    let answer = |version: u16, ready: u8, rest: &[u8]| {
        let mut frame = vec![0xbc, 16, (2 + 1 + 8 + rest.len()) as u8, 0];
        frame.extend_from_slice(&version.to_le_bytes());
        frame.push(ready);
        frame.extend_from_slice(&[0; 8]);
        frame.extend_from_slice(rest);
        decode(&frame).map(|m| m.unwrap().0)
    };
    for (wrong, error) in [(&[0, 65][..], DecodeError::BadValue), (&[0, 1, 1, 65], DecodeError::BadValue), (&[4, 0], DecodeError::BadValue),
        (&[0, 2, 1, 0], DecodeError::BadLength), (&[0, 1, 1, 3, b'a'], DecodeError::BadLength), (&[0, 0, 0], DecodeError::BadLength)] {
        assert_eq!(answer(VERSION, 0, wrong), Err(error), "{wrong:?}");
        // Beside its number it says whether a new Gus Kit lies there. Before `TELLS` that byte was another one.
        assert_eq!(answer(VERSION + 1, 0, wrong), Ok(none(VERSION + 1, false)));
        assert_eq!(answer(VERSION + 1, 1, wrong), Ok(none(VERSION + 1, true)));
        assert_eq!(answer(TELLS - 1, 1, wrong), Ok(none(TELLS - 1, false)));
    }
}

/// Version 15 is older than the shirts. A side from then reads the first bit of the byte with `ready` alone, so the shirt may
/// change no other one, nor add any; and the answer of such a side has no shirt.
#[test]
fn a_side_from_before_the_shirts_reads_the_same_answer() {
    let frame = |ready, shirt| encode(&Message::Answer { version: VERSION, ready, shirt, key: 9, looks: Looks::Mine(1), drawings: Vec::new() }).unwrap();
    for ready in [false, true] {
        let (plain, blue) = (frame(ready, 0), frame(ready, 1));
        assert_eq!(plain[6], u8::from(ready), "as it always was");
        assert!(plain.len() == blue.len() && blue[6] & 1 == plain[6] && (0..plain.len()).all(|i| i == 6 || plain[i] == blue[i]));
    }
}

#[test]
fn places_are_signed_and_as_long_as_they_need() {
    for n in [0, 1, -1, 63, -64, 64, 8191, -8192, FAR, -FAR, i32::MAX, i32::MIN] {
        let mut bytes = Vec::new();
        libcollab::wire::put_int(n, &mut bytes);
        assert_eq!(bytes.len(), match n { -64..=63 => 1, -8192..=8191 => 2, -1048576..=1048575 => 3, -134217728..=134217727 => 4, _ => 5 }, "{n}");
        let mut r = Reader::new(&bytes);
        assert!(r.int() == Ok(n) && r.is_done());
    }
    for long in [&[255, 255, 255, 255, 16][..], &[128, 128, 128, 128, 128, 0]] { assert_eq!(Reader::new(long).count(), Err(DecodeError::BadValue)); }
    let far: Vec<Point> = (0..MAX_POINTS as i32).map(|i| if i % 2 == 0 { (FAR, -FAR) } else { (-FAR, FAR) }).collect();
    assert_eq!(after_the_wire(DrawOp::Stroke { gesture: u32::MAX, part: u32::MAX, tool: 1, look: Look { inside: Some(RED), edge: Some((1, RED)), ..LINE }, points: far.into() }), Ok(()));
}
