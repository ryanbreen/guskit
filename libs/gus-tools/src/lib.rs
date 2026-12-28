//! What a hand in Gus Kit holds, as pictures: the hand itself, its arm in a sleeve and the hole that this comes from,
//! a pencil and its rubber end, a brush, a bucket, the bar of a typewriter, and the dent that a letter leaves. All of it is shapes and light, worked out for the screen it is for,
//! and none of it a picture that somebody made. It needs no Breenix, so a host can look at it too (`tests/look.rs`).
//!
//! `make` takes some tens of milliseconds, so the program does that on a thread of its own and keeps what comes out.
#![forbid(unsafe_code)]
mod clay;
mod gear;
mod hand;
mod press;
mod sleeve;

pub use clay::Picture;
pub use gear::{Paint, LEANS, TIPS};
pub use press::{Mark, Type, DEPTHS, PALETTE, TABLE};
pub use sleeve::{Hole, OPENS};
use clay::V;
use hand::{At, Pose};

/// The edge of the view that an arm points to, away from its hand. Both arms lie to the lower right of the hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side { Below, Right }
impl Side {
    /// The way that the arm goes, to the right and down, on a screen with `s` pixels to a unit.
    pub fn step(self, s: i32) -> (i32, i32) { match self { Self::Below => (84 * s, 215 * s), Self::Right => (170 * s, 150 * s) } }
}
/// What a hand does. A pull goes from `Hovers` through `Closes` to `Holds`, on to `Pulls` and `Strains` the farther it goes, and over
/// `Opens` and `Lets` back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grasp { Hovers, Closes, Nears, Holds, Pulls, Strains, Opens, Lets, Points, Pushes }
impl Grasp {
    pub const ALL: [Self; 10] = [Self::Hovers, Self::Holds, Self::Closes, Self::Nears, Self::Pulls, Self::Strains, Self::Opens, Self::Lets, Self::Points, Self::Pushes];
    fn pose(self) -> Pose {
        const fn pose(fingers: [[f32; 4]; 4], thumb: [f32; 5], [roll, pitch, side]: [f32; 3], at: At) -> Pose { Pose { fingers, thumb, roll, pitch, side, at } }
        const HOVERS: Pose = pose([[20.0, -9.0, 26.0, 12.0], [22.0, -1.0, 30.0, 14.0], [27.0, 6.0, 33.0, 16.0], [30.0, 15.0, 36.0, 18.0]], [36.0, 26.0, 30.0, 8.0, 8.0], [24.0, 22.0, -8.0], At::Grip);
        const HOLDS: Pose = pose([[63.6, -1.0, 47.0, 13.8], [59.0, -3.0, 49.0, 20.0], [63.0, -1.0, 54.0, 23.0], [66.0, 2.0, 55.0, 25.0]], [29.4, 46.1, 92.0, 4.0, 22.0], [31.0, 27.0, -5.0], At::Grip);
        const STRAINS: Pose = pose([[68.9, 0.0, 43.1, 12.7], [66.0, -2.0, 50.0, 22.0], [70.0, -1.0, 63.0, 32.0], [73.0, 1.0, 64.0, 32.0]], [32.7, 55.5, 112.6, 4.0, 32.0], [35.0, 22.0, 3.0], At::Grip);
        const LETS: Pose = pose([[8.0, -13.0, 16.0, 8.0], [9.0, -2.0, 18.0, 10.0], [16.0, 8.0, 22.0, 13.0], [19.0, 18.0, 24.0, 15.0]], [42.0, 16.0, 16.0, 8.0, 2.0], [18.0, 26.0, -1.0], At::Grip);
        const POINTS: Pose = pose([[14.0, -4.0, 14.0, 8.0], [66.0, -1.0, 84.0, 46.0], [72.0, 2.0, 86.0, 48.0], [76.0, 5.0, 84.0, 46.0]], [24.0, 6.0, 55.0, 14.0, 8.0], [22.0, 4.0, -10.0], At::Index);
        const PUSHES: Pose = pose([[4.0, -10.0, 8.0, 4.0], [4.0, -2.0, 8.0, 4.0], [5.0, 7.0, 9.0, 5.0], [6.0, 17.0, 10.0, 6.0]], [43.0, 9.0, 20.0, 8.0, 0.0], [6.0, 4.0, 0.0], At::Middle);
        match self {
            Self::Hovers => HOVERS, Self::Closes => HOVERS.toward(&HOLDS, 0.4), Self::Nears => HOVERS.toward(&HOLDS, 0.75), Self::Holds => HOLDS,
            Self::Pulls => HOLDS.toward(&STRAINS, 0.5), Self::Strains => STRAINS, Self::Opens => HOLDS.toward(&LETS, 0.55), Self::Lets => LETS, Self::Points => POINTS, Self::Pushes => PUSHES,
        }
    }
}

/// One picture. `lean` goes from `-LEANS` to `LEANS`, and `tip` from 0 to `TIPS`.
#[derive(Clone, Copy)]
pub enum Piece<'a> {
    Hand { grasp: Grasp, side: Side },
    /// The arm in a sleeve of a color, which begins at the hand's `wrist`.
    Arm { color: [u8; 3], side: Side },
    /// The hole that it comes from, as far open as `OPENS` has it: what is behind the arm, and to the right of that what is
    /// before it. `Hole` says where it goes.
    Hole { color: [u8; 3], side: Side, open: usize },
    Pencil { lean: i32, lead: [u8; 3], lacquer: [u8; 3] },
    Eraser { lean: i32, lacquer: [u8; 3] },
    Brush { lean: i32, paint: Paint<'a>, lacquer: [u8; 3] },
    Bucket { tip: i32, paint: Paint<'a> },
    /// The bar of a typewriter, as it strikes.
    Typebar,
}
/// How many pixels a millimeter of a hand has: it is as large as a small one that lies on the screen.
fn own(s: i32) -> f32 { 1.1 * s as f32 }
/// A picture whose point of work is `picture.at`, and how far from that the wrist of a hand is.
pub struct Made { pub picture: Picture, pub wrist: (i32, i32) }
impl Piece<'_> {
    /// Draw it for a screen with `s` pixels to a unit. The things are larger than they are, as from nearer.
    pub fn make(&self, s: i32) -> Made {
        let (own, near) = (own(s), 2.2 * s as f32);
        let picture = match *self {
            Self::Hand { grasp, side } => {
                let step = side.step(s);
                let way = V(step.0 as f32, step.1 as f32, 0.0).unit();
                let (size, at) = match side { Side::Below => ((360 * s, 500 * s), (110 * s, 130 * s)), Side::Right => ((470 * s, 470 * s), (120 * s, 130 * s)) };
                let (picture, wrist) = hand::picture(&grasp.pose(), way, own, size, at);
                return Made { picture: picture.trimmed(), wrist };
            }
            Self::Arm { color, side } => sleeve::arm(color, side, s),
            Self::Hole { color, side, open } => sleeve::hole(color, side, s, OPENS[open]),
            Self::Pencil { lean, lead, lacquer } => gear::pencil(near, lean, lead, lacquer),
            Self::Eraser { lean, lacquer } => gear::eraser(near, lean, lacquer),
            Self::Brush { lean, paint, lacquer } => gear::brush(near, lean, paint, lacquer),
            Self::Bucket { tip, paint } => gear::bucket(near, tip, paint),
            Self::Typebar => gear::typebar(near),
        };
        Made { picture, wrist: (0, 0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On every way that a hand goes, the thumb moves in small steps and never through a finger, and what grips something has
    /// it between the thumb and the index finger, whose pads are soft and give 2.5 millimeters.
    #[test]
    fn the_thumb_meets_the_index_finger_and_goes_through_none() {
        const WAY: [Grasp; 10] = [Grasp::Hovers, Grasp::Closes, Grasp::Nears, Grasp::Holds, Grasp::Pulls, Grasp::Strains, Grasp::Holds, Grasp::Opens, Grasp::Lets, Grasp::Hovers];
        let mut last = None::<V>;
        for (from, to, part) in WAY.windows(2).flat_map(|pair| (0..=10).map(move |i| (pair[0], pair[1], i as f32 / 10.0))) {
            let (gaps, tip) = hand::thumb(&from.pose().toward(&to.pose(), part));
            assert!(gaps.iter().all(|gap| *gap > -2.5), "{from:?} to {to:?}, {part}: {gaps:?} mm from the thumb to the fingers");
            if let Some(last) = last { assert!((tip - last).long() < 6.0, "{from:?} to {to:?}, {part}: the thumb jumps {} mm", (tip - last).long()); }
            last = Some(tip);
        }
        for grasp in [Grasp::Holds, Grasp::Pulls, Grasp::Strains] {
            let gap = hand::thumb(&grasp.pose()).0[0];
            assert!(gap < 1.0, "{grasp:?}: {gap} mm between the thumb and the index finger");
        }
        for grasp in Grasp::ALL { assert!(hand::thumb(&grasp.pose()).0.iter().all(|gap| *gap > -2.5), "{grasp:?}: {:?}", hand::thumb(&grasp.pose()).0); }
    }
}
