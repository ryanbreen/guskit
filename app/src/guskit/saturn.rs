//! The template Saturn Night: a night sky to draw on. It is a background, and so all of it is pressed into the paper
//! (`Easel::press`): Select takes what is drawn on it, and never the sky.
//!
//! The sky is the drawing's paper: one color with stars, which are a function of their place (`textures::night`) and go on
//! without an end. The light over the horizon and the land go over into that color, and the paper's own stars show on both of
//! them, less and less toward the middle, so that the picture has no edge on paper that goes on.
use super::super::{canvas::textures::NIGHT, easel::{of, plain, Easel, Spot}};

/// The sky far from the horizon, and what it goes through down to there, each with how far down that is, of 1000.
const SKY: [(i32, u32); 5] = [(0, 0x05060E), (480, 0x080D26), (720, 0x131E54), (880, 0x2C2C72), (1000, 0x553C80)];
/// The light over the horizon: its middle, and how far it reaches across and up: so far that all of the sky on the stage is of
/// it, and one Fill takes it.
const GLOW: (Spot, Spot) = ((500, 640), (1450, 800));
/// The dark land below it, which reaches as far to the sides.
const LAND: (Spot, Spot) = (GLOW.0, (GLOW.1.0, 300));
/// The lines of hills on it, from the far one on: how far down each is, how high its hills are, and its color.
const HILLS: [(i32, i32, u32); 2] = [(556, 9, 0x0D1030), (577, 6, 0x070818)];

/// Numbers that look like chance and are the same every time.
pub struct Dice(pub u32);
impl Dice {
    pub fn next(&mut self, below: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((u64::from(self.0) * below as u64) >> 32) as i32
    }
}
/// `part` of 1000 of the way from one color to the other.
pub fn mix(from: u32, to: u32, part: i32) -> u32 {
    let part = part.clamp(0, 1000);
    [16, 8, 0].iter().fold(0, |color, by| {
        let (a, b) = ((from >> by & 255) as i32, (to >> by & 255) as i32);
        color | (((a * 1000 + (b - a) * part + 500) / 1000) as u32) << by
    })
}
/// The color between those that have places on the way from 0 to 1000.
pub fn between(colors: &[(i32, u32)], at: i32) -> u32 {
    let next = colors.iter().position(|(place, _)| *place >= at).unwrap_or(colors.len() - 1).max(1);
    let ((from, a), (to, b)) = (colors[next - 1], colors[next]);
    mix(a, b, (at - from) * 1000 / (to - from))
}
/// How far a place is from the middle of an oval, of 1000 that its edge is.
pub fn away((x, y): Spot, ((x0, y0), (across, up)): (Spot, Spot)) -> i32 {
    (((x - x0) as f32 / across as f32).hypot((y - y0) as f32 / up as f32) * 1000.0) as i32
}
/// Half of an oval, on from an angle, in the color of each place by how far it is from the middle.
pub fn half(e: &mut Easel, (middle, (across, up)): (Spot, Spot), from: f32, color: impl Fn(i32) -> u32) {
    // So many that no step between two of them can be seen, and each only what the next one leaves of it.
    const STEPS: i32 = 120;
    let arch = |i: i32| {
        let part = (STEPS - i) as f32 / STEPS as f32;
        (0..=60).map(move |n| round((middle.0 as f32, middle.1 as f32), (across as f32 * part, up as f32 * part), from + n as f32 * 3.0))
    };
    for i in 1..STEPS { e.area(&arch(i).chain(arch(i + 1).rev()).collect::<Vec<Spot>>(), plain(color(1000 - 1000 * i / STEPS))); }
}
/// The color of the sky at a place of the stage.
fn sky(at: Spot) -> u32 { between(&SKY, 1000 - away(at, GLOW)) }

pub fn night(e: &mut Easel) {
    e.stage().ground(of(NIGHT, SKY[0].1));
    half(e, GLOW, 180.0, |away| between(&SKY, 1000 - away));
    let mut dice = Dice(7);
    milky_way(e, &mut dice);
    // The nearer to the horizon, the less of their light comes through.
    let ((middle, foot), (across, up)) = GLOW;
    let above = |at: Spot| at.1 < ridge(HILLS[0], at.0).min(ridge(HILLS[1], at.0));
    e.stars(((middle - across, foot - up), (middle + across, foot)), |at| if above(at) { (90 + 207 * away(at, GLOW) / 1000).min(256) } else { 0 });
    for (at, size, tint) in [((84, 84), 20, 0xDCE6FF), ((610, 42), 14, 0xFFF3DC), ((934, 400), 17, 0xD2E0FF), ((56, 330), 12, 0xFFE2C4), ((476, 452), 11, 0xE6ECFF), ((884, 48), 12, 0xFFF0E0)] { shining(e, at, size, tint); }
    shooting_star(e);
    saturn(e);
    half(e, LAND, 0.0, |away| faded(HILLS[1].2, away));
    for line in HILLS { hills(e, line); }
    e.stars(((middle - across, HILLS[0].0 - 20), (middle + across, LAND.0.1 + LAND.1.1)), |at| {
        if above(at) { return 0; }
        ((away((at.0, at.1.max(foot)), LAND) - 320) * 256 / 680).clamp(0, 256)
    });
    e.press();
}
/// What the land's color is so far from its middle, of 1000: at its end it is the sky's. It is that long before the light
/// over it is, or a fill of the light would go on into the hills there, where the two differ little.
fn faded(color: u32, away: i32) -> u32 { mix(color, SKY[0].1, (away - 320) * 1000 / 300) }
/// How far down a line of hills is at a place across.
fn ridge((y, high, _): (i32, i32, u32), x: i32) -> i32 {
    let on = (x + y * 7) as f32;
    y - (((on / 61.0).sin() * 0.55 + (on / 27.0).sin() * 0.25 + (on / 139.0).sin() * 0.6 + (on / 11.0).sin() * 0.07) * high as f32).round() as i32
}
/// A dark line of hills far away, as wide as the light behind it, in upright parts that fade toward its ends.
fn hills(e: &mut Easel, line: (i32, i32, u32)) {
    let ((middle, foot), (across, _)) = GLOW;
    const WIDE: i32 = 50;
    for x in (middle - across..middle + across).step_by(WIDE as usize) {
        let mut points: Vec<Spot> = (0..=10).map(|i| (x + i * WIDE / 10, ridge(line, x + i * WIDE / 10))).collect();
        points.extend([(x + WIDE, foot), (x, foot)]);
        e.stage().area(&points, plain(faded(line.2, away((x + WIDE / 2, foot), LAND))));
    }
}

/// A band of faint light and many small stars from the lower left to the top, with dark clouds along its middle.
fn milky_way(e: &mut Easel, dice: &mut Dice) {
    // Where its middle is at a height of the stage, and how far a place lies beside that, as a part of its width.
    let middle = |y: f32| { let t = (590.0 - y) / 640.0; 40.0 + 430.0 * t + 50.0 * (t * 3.0).sin() };
    let beside = |x: f32, y: f32| (x - middle(y)) / 150.0;
    // Clouds: smooth between the numbers of a grid.
    let mut chance = [[0f32; 32]; 32];
    for row in &mut chance { for n in row { *n = dice.next(1000) as f32 / 1000.0; } }
    let smooth = |x: f32, y: f32| {
        let soft = |f: f32| f * f * (3.0 - 2.0 * f);
        let (i, j, u, v) = (x as usize, y as usize, soft(x.fract()), soft(y.fract()));
        let n = |i: usize, j: usize| chance[j % 32][i % 32];
        (n(i, j) * (1.0 - u) + n(i + 1, j) * u) * (1.0 - v) + (n(i, j + 1) * (1.0 - u) + n(i + 1, j + 1) * u) * v
    };
    let light = |x: f32, y: f32| {
        let s = beside(x, y);
        // The clouds lie along the band.
        let (a, b) = ((x + y) * 0.7 + 700.0, x - y + 900.0);
        let clouds = 0.6 * smooth(a / 42.0, b / 90.0) + 0.4 * smooth(a / 17.0, b / 34.0);
        let ends = ((620.0 - y) / 260.0).clamp(0.0, 1.0) * ((y + 60.0) / 160.0).clamp(0.0, 1.0);
        let lane = (-(s - 0.12 - 0.16 * (y / 70.0).sin()).powi(2) * 60.0).exp() * (0.25 + smooth(b / 170.0, a / 90.0 + 9.0));
        (ends * ((-s * s * 5.0).exp() - 0.03) * (0.30 + 1.1 * clouds) * (1.0 - 0.8 * lane)).max(0.0)
    };
    // Low rows of rectangles, each one step brighter or darker than the one beside it, and so small that no two differ by more
    // than a fill goes over.
    const HIGH: i32 = 2;
    let step = |x: i32, y: i32| (light(x as f32 + 1.0, y as f32 + 1.0) * 27.0) as i32;
    e.stage();
    for y in (-60..600).step_by(HIGH as usize) {
        let mut x = -200;
        while x < 1000 {
            let (part, from) = (step(x, y), x);
            while x < 1000 && x < from + 60 && step(x, y) == part { x += 2; }
            if part > 0 { e.rect((from, y), (x, y + HIGH), plain(mix(sky(((from + x) / 2, y + 1)), 0x7A84C6, part * 13))); }
        }
    }
    for _ in 0..1100 {
        let (x, y) = (dice.next(620), dice.next(560));
        let bright = (light(x as f32, y as f32) * 1000.0) as i32;
        if bright > 60 + dice.next(500) { star(e, (x, y), 1, mix(sky((x, y)), tint(dice), 260 + dice.next(450))); }
    }
}
fn tint(dice: &mut Dice) -> u32 { [0xC8D8FF, 0xDCE6FF, 0xFFFFFF, 0xFFF6E8, 0xFFE6C8, 0xFFD0B0, 0xE4DCFF][dice.next(7) as usize] }
fn star(e: &mut Easel, at: Spot, width: i32, color: u32) { e.stage().line(&[at, at], width, plain(color)); }
/// A bright star with four points that fade.
fn shining(e: &mut Easel, at: Spot, size: i32, tint: u32) {
    let back = sky(at);
    // In steps that a fill goes over, so that it leaves the star alone.
    e.at(at.0, at.1, 10);
    for (r, light) in [(60, 30), (53, 60), (46, 90), (39, 120), (32, 150), (25, 180)] { e.disc((0, 0), size * r / 10, plain(mix(back, tint, light))); }
    e.at(at.0, at.1, 100);
    for (long, light) in [(size, 330), (size * 7 / 10, 620), (size * 4 / 10, 900)] {
        e.line(&[(-long, 0), (long, 0)], 1, plain(mix(back, tint, light))).line(&[(0, -long), (0, long)], 1, plain(mix(back, tint, light)));
    }
    e.stage().disc(at, size / 6, plain(0xFFFFFF));
}
fn shooting_star(e: &mut Easel) {
    // From its head on back, in tenths.
    let head = (156, 212);
    const PARTS: i32 = 24;
    e.at(head.0, head.1, 10).turn(-27);
    for i in (0..PARTS).rev() {
        let (near, far) = (i * 1450 / PARTS, (i + 1) * 1450 / PARTS);
        let (thick, thin) = (15 - 13 * i / PARTS, 15 - 13 * (i + 1) / PARTS);
        let light = 25 + 880 * (PARTS - i) * (PARTS - i) / PARTS / PARTS;
        let back = sky((head.0 + near / 11, head.1 - near / 22));
        e.area(&[(near, -thick), (far, -thin), (far, thin), (near, thick)], plain(mix(back, 0xE8F0FF, light)));
    }
    e.stage().disc(head, 4, plain(mix(sky(head), 0xBFD4FF, 380))).disc(head, 2, plain(0xFFFFFF));
}

// ---- Saturn ----

/// The planet's radius across and down, in tenths of the stage's unit.
const R: (f32, f32) = (900.0, 826.0);
/// How far the rings are open, as the part of their width that they are high.
const OPEN: f32 = 0.33;
/// The rings from the inside out: where each begins and ends, of the planet's radius in 1000ths, and its color.
const RINGS: [(i32, i32, u32); 17] = [
    (1240, 1320, 0x3A3438), (1320, 1410, 0x4A4142), (1410, 1520, 0x5E5250),
    (1525, 1580, 0x9A8468), (1580, 1640, 0xB59B78), (1640, 1680, 0xA88E6C), (1680, 1740, 0xCDB38C), (1740, 1790, 0xDCC49C),
    (1790, 1820, 0xC4AA82), (1820, 1880, 0xE4CFA8), (1880, 1920, 0xD6BE94), (1920, 1950, 0xBCA27C),
    (2030, 2080, 0x9C8A72), (2080, 2140, 0xAE9A7E), (2140, 2185, 0xA08C72), (2200, 2240, 0x94826A), (2240, 2270, 0x6E6254),
];
/// The planet's belts from the south to the north: from which latitude on, in degrees, and its color.
const BELTS: [(i32, u32); 14] = [
    (-90, 0xB89A6C), (-62, 0xC8A878), (-46, 0xDABB88), (-34, 0xC6A271), (-24, 0xE6CB9A), (-12, 0xD9B982), (-4, 0xF4E0B4),
    (9, 0xECD2A0), (17, 0xCFAA76), (25, 0xE2C390), (36, 0xD2B07E), (47, 0xDDC092), (60, 0xBFA27A), (72, 0xA08A70),
];
/// A place on an oval: 0 degrees is right of its middle, and 90 below it.
pub fn round(middle: (f32, f32), radii: (f32, f32), degrees: f32) -> Spot {
    let (sin, cos) = degrees.to_radians().sin_cos();
    ((middle.0 + radii.0 * cos).round() as i32, (middle.1 + radii.1 * sin).round() as i32)
}
/// A part of a ring between two angles, where its outside begins and where its inside does: 0 is right of the planet, and
/// 90 before it.
fn ring(e: &mut Easel, (inner, outer): (i32, i32), (from, within): (f32, f32), to: f32, color: u32) {
    const STEPS: i32 = 60;
    let along = |r: i32, from: f32, i: i32| { let r = r as f32 * R.0 / 1000.0; round((0.0, 0.0), (r, r * OPEN), from + (to - from) * i as f32 / STEPS as f32) };
    let points: Vec<Spot> = (0..=STEPS).map(|i| along(outer, from, i)).chain((0..=STEPS).rev().map(|i| along(inner, within, i))).collect();
    e.area(&points, plain(color));
}
/// Half of the rings, from an angle on: the far one or the near one, with a dim edge that makes their outlines softer.
fn rings(e: &mut Easel, from: f32) {
    let night = SKY[1].1;
    let mut half = |rim: (i32, i32), more: f32, color: u32| ring(e, rim, (from - more, from - more), from + 180.0 + more, color);
    for (inner, outer) in [(1235, 1955), (2024, 2276)] { half((inner - 4, outer + 6), 0.0, mix(night, 0x9A8468, 260)); }
    half((1956, 2024), 0.0, 0x0A0B18);
    // A little further, for no line to show where the halves meet.
    for (inner, outer, color) in RINGS { half((inner, outer), 1.5, color); }
    half((2185, 2200), 1.5, 0x2A2628);
}
fn saturn(e: &mut Easel) {
    let place = |e: &mut Easel| { e.at(690, 218, 10).turn(-17); };
    place(e);
    rings(e, 180.0);
    // The planet's shadow on the far side of the rings, which has a soft edge.
    for (width, light) in [(1150.0, 700), (1125.0, 480), (1100.0, 290), (1075.0, 130)] {
        let from = |r: i32| 180.0 + f32::acos(width / r as f32).to_degrees();
        // A little wider than the rings, for none of them to shine through where two meet.
        for (inner, outer, color) in RINGS { ring(e, (inner - 9, outer + 9), (from(outer), from(inner)), 275.0, mix(0x05060E, color, light)); }
        ring(e, (1944, 2036), (from(2036), from(1944)), 275.0, 0x0A0B18);
    }
    // The globe, from its dark edge to where the sun stands: each time a smaller part of it, and lighter.
    const SHADES: i32 = 28;
    for shade in 0..=SHADES {
        let part = shade as f32 / SHADES as f32;
        let size = 1.0 - 0.62 * part * part - 0.004 * part;
        let (middle, radii) = ((R.0 * 0.30 * (1.0 - size), -R.1 * 0.34 * (1.0 - size)), (R.0 * size, R.1 * size));
        let light = 210 + (790.0 * (part * std::f32::consts::FRAC_PI_2).sin()) as i32;
        for (latitude, color) in BELTS { belt(e, latitude, middle, radii, mix(0x0E0A14, color, light)); }
    }
    // The rings' shadow on it, and then their near side.
    let shadow = |r: i32| { let r = r as f32 * R.0 / 1000.0; (r, r * OPEN * 0.62) };
    for (inner, outer, dark) in [(1500, 2010, 430)] {
        let edge = |r: i32| (0..=40).filter_map(move |i| {
            let (x, y) = round((0.0, 0.0), shadow(r), i as f32 * 4.5);
            let within = 1.0 - (x as f32 / R.0).powi(2);
            (within > 0.0).then(|| (x, y.min((R.1 * within.sqrt()) as i32)))
        }).collect::<Vec<Spot>>();
        let points: Vec<Spot> = edge(outer).into_iter().chain(edge(inner).into_iter().rev()).collect();
        if points.len() > 2 { e.area(&points, plain(mix(0xB89A6C, 0x1A1218, 1000 - dark))); }
    }
    rings(e, 0.0);
    // Two of its moons.
    for (at, r, color) in [((472, 262), 6, 0xD8B078), ((872, 122), 4, 0xC8CCD8)] {
        e.stage().disc(at, r, plain(mix(sky(at), color, 420))).disc((at.0 + 1, at.1 - 1), r - 1, plain(color)).disc((at.0 + 2, at.1 - 2), r / 3, plain(mix(color, 0xFFFFFF, 400)));
    }
}
/// The part of the globe north of a latitude that lies in an oval in it.
fn belt(e: &mut Easel, latitude: i32, middle: (f32, f32), radii: (f32, f32), color: u32) {
    let (sin, cos) = (latitude as f32).to_radians().sin_cos();
    let tilt = (1.0 - OPEN * OPEN).sqrt();
    const STEPS: i32 = 72;
    let across = |i: i32| -((i as f32 / STEPS as f32) * std::f32::consts::PI).cos();
    let high = |u: f32| radii.1 * (1.0 - u * u).max(0.0).sqrt();
    // Where the latitude's circle runs before the globe.
    let edge = |x: f32| {
        let x = x / R.0;
        if x.abs() >= cos { return if latitude < 0 { f32::MAX } else { f32::MIN }; }
        R.1 * (-sin * tilt + (cos * cos - x * x).sqrt() * OPEN)
    };
    let low = (0..=STEPS).map(|i| { let (x, h) = (middle.0 + radii.0 * across(i), high(across(i))); (x, edge(x).clamp(middle.1 - h, middle.1 + h)) });
    let top = (0..=STEPS).map(|i| (middle.0 + radii.0 * across(i), middle.1 - high(across(i))));
    // Not where the belt ends in the globe's outline.
    let all: Vec<_> = low.zip(top).collect();
    let is = |((_, low), (_, top)): &((f32, f32), (f32, f32))| low > top;
    let (Some(first), Some(last)) = (all.iter().position(is), all.iter().rposition(is)) else { return };
    let part = &all[first.saturating_sub(1)..=(last + 1).min(all.len() - 1)];
    let points: Vec<Spot> = part.iter().map(|p| p.0).chain(part.iter().rev().map(|p| p.1)).map(|(x, y)| (x.round() as i32, y.round() as i32)).collect();
    e.area(&points, plain(color));
}

#[cfg(test)]
mod tests {
    use super::{*, super::{super::{canvas::textures::Paint, collab, canvas::shape::Style, scene::Drawing, text::Faces}, TEMPLATES}};
    use libcollab::wire::{Area, DrawOp};

    /// The sky is the drawing's paper: where the picture ends it has the paper's color and the paper's stars, what is erased on
    /// it shows the picture again, and Fill beside it colors the paper and leaves the picture.
    #[test]
    fn the_night_is_paper_and_the_picture_has_no_edge_on_it() {
        let faces = Faces::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fonts"));
        let night = Paint { texture: NIGHT, color: [5, 6, 14] };
        let (w, h) = (1020, 548);
        let mut drawing = Drawing::default();
        for op in TEMPLATES.iter().find(|t| t.name == "Saturn Night").unwrap().ops(Area::new(37, -21, w, h), &faces) { drawing.act_alone(&op); }
        assert!(drawing.base() == night);
        let all = drawing.used().unwrap().wider(9);
        let seen = drawing.part(all);
        let mut stars = 0;
        for y in 0..all.h { for x in 0..all.w {
            let at = (all.x + x, all.y + y);
            let spot = ((at.0 - 37) * 1000 / w, (at.1 + 21) * 600 / h);
            // On the stage there is more, and the faint band fades by itself.
            let stage = (0..1000).contains(&spot.0) && (0..600).contains(&spot.1) || (-200..600).contains(&spot.0) && spot.1 < 0;
            if stage || away(spot, if spot.1 < GLOW.0.1 { GLOW } else { LAND }) < 985 { continue; }
            let (color, paper) = (seen.color(x as usize, y as usize), night.fill(at.0, at.1));
            assert!(color.iter().zip(paper).all(|(a, b)| a.abs_diff(b) <= 9), "{color:?} on {paper:?} at {at:?}");
            stars += i32::from(paper[1] > 60);
        } }
        assert!(stars > 500, "{stars}");
        for op in collab::stroke(6, 21, Style::Outline, night, &[(100, 60), (900, 200)]) { drawing.act_alone(&op); }
        for i in 0..=100 { let at = (100 + i * 8, 60 + i * 14 / 10); assert_eq!(drawing.part(Area::new(at.0, at.1, 1, 1)).color(0, 0), seen.color((at.0 - all.x) as usize, (at.1 - all.y) as usize), "{at:?}"); }
        let saturn = Area::new(700, 200, 40, 40);
        let was = drawing.part(saturn);
        drawing.act_alone(&DrawOp::Fill { gesture: 0, at: (-90_000, 7), paint: Paint::plain([240, 190, 210]).into() });
        assert!(drawing.base() == Paint::plain([240, 190, 210]) && drawing.part(saturn).same(&was));
        // Beside the light, above it.
        assert_eq!(drawing.part(Area::new(100, -230, 1, 1)).color(0, 0), [240, 190, 210]);
        // No star of the night stays in the sky beside it.
        let seen = drawing.part(all);
        let mut beside = 0;
        for y in 0..all.h { for x in 0..all.w {
            let spot = ((all.x + x - 37) * 1000 / w, (all.y + y + 21) * 600 / h);
            if (-230..1010).contains(&spot.0) || spot.1 > HILLS[0].0 - 2 * HILLS[0].1 || away(spot, GLOW) < 1005 { continue; }
            assert_eq!(seen.color(x as usize, y as usize), [240, 190, 210], "{spot:?}");
            beside += 1;
        } }
        assert!(beside > 100_000, "{beside}");
    }
}
