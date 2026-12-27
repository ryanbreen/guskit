# Pulling slime and lava in Gus Kit

The **Pull** tool (H), the hand among the tools, stretches a piece of slime or lava. Press on one and drag, and a
[hand](guskit-tools.md) closes on it, and it goes along. It draws out into a neck, the rest of the piece leans after it, and a large piece comes along
whole. Let go, and it flows back, a little past its place, until it rests as it was drawn.
Slime is soft and moves for three or four seconds. Lava is thick, comes along slowly, and rests in about one. A slow pull
flows, and a fast one snaps back. A press beside every piece makes a small splash. All of it can be heard
([Sounds in Gus Kit](guskit-sounds.md)).

Slime and lava also flow in a thing that [Select moves or resizes](guskit-select.md#slime-and-lava-in-a-thing).

[What somebody made](guskit-own-textures.md) can be pulled, too, and is as soft or as stiff as it was made.

It is play. The drawing, its Undo, and what is saved stay as they are, and Pull has nothing to undo.

- A piece is all the pixels of one material that touch, and what lies enclosed in it, such as a slime monster's
  eyes, comes along. Slime is one material in all of its colors, and each texture that somebody made is one of its
  own. A press up to 6 pixels beside a piece takes hold of it too.
- What shows in the place that a piece leaves is the paper under it, with a background's sky or ground, where the paper is
  most of what lies round the piece. Round a piece that lies on other things, or that was poured on the paper itself, it is
  the nearest of the colors common there, taken from beyond an outline. Where all colors are rare, as in a sky, the
  quarter that differs the most from the rest does not count, so the sun beside a piece does not spread into its place.
- When the drawing changes under a piece that still wobbles, the piece goes on as it is there now, or stops when
  it is gone. What somebody draws away from the piece costs it nothing.
- Up to eight pieces wobble at once.

## Two people

In a session both can pull at the same piece, and it stretches between them. Where a hand took hold and where it is
now travel with the pointers ([Sharing a Gus Kit canvas](guskit-sharing.md#where-the-others-point)): only the newest
counts, and none of it is in the session's log. Each side works out the wobble by itself, so the two show the same
piece in the same hands, but not every wave at the same moment.

Both sides need a Gus Kit that has the tool, and an older one is refused when it joins.

## How it works

| File in `app/src/guskit/` | |
|---|---|
| `piece.rs` | Finds the piece at a press, and what shows in its place |
| `lattice.rs` | How the piece gives way, flows, and comes back |
| `bend.rs` | Which pixels go where |
| `relief.rs` | The light on thick places and the shade behind them |
| `jiggle.rs` | Who holds what, when the next frame is due, and the drawing |

The lattice is a grid of masses over the piece, with about 42 squares along it, so a large piece moves as a small one does.
What lies between four masses keeps its amount: pulled long it gets thin, and pushed together it makes way. The masses
beside each other pull as bands do, but a band that is held stretched gives, and is as long as that from then on. Those
are the two halves of Maxwell's model of a liquid that is also elastic. A weaker pull holds each mass to its own place. Time goes in steps of 1/240 of a second, however late a frame comes, and one
frame makes up for at most 50 ms. A piece can't fly apart or stay folded:

- The step is short beside the fastest swing that there can be, at every size of piece, and speeds, distances, and pressures
  have a limit.
- What the bands gave mends once nobody holds the piece, and no mass is ever let go of from its place, so a piece comes
  to rest just where it was drawn.
- A piece rests once every mass is within half a pixel of its place and slower than 6 pixels a second. Then it is
  forgotten, with its pictures on the GPU, and Pull has no timer.

`SLIME` and `LAVA` in `lattice.rs`, and `MADE` for the steps of what people make, hold how fast each swings, how quickly it slows down, how soon it gives, and
how closely it follows the hand.

The GPU draws a bent piece as copies of rectangles of its pixels, which still move by themselves (`bend.rs`). A rectangle grows
from a block of 4 by 4 pixels as far as all of it came nearly equally far, so it is large where the piece is hardly bent. A
block that is bent too much for that is strips along the way in which it is bent the least, and they go on through the
blocks beside it. Only at a fold and past the edge of the lattice is each pixel looked up by itself.
A frame aims at no more than 3,500 copies. A large piece that is pulled about wildly needs more, so its inside is then drawn a
little more roughly, up to 4 pixels from where it belongs.

A copy costs the program and the graphics card between one and two microseconds together, and that was most of a frame. These
are the medians for a piece that is most of a window of 1020 by 548 pixels and is held and pulled about, in three
alternating runs on ARM64 in QEMU:

| | With blocks halved down to 2 pixels | With rectangles that grow, and strips |
|---|---|---|
| Copies in a frame of slime, about | 7,000 to 10,000 | 4,400 to 5,800 |
| Work in a frame of slime | 21.7, 21.6, and 21.6 ms | 11.8, 12.0, and 11.7 ms |
| Work in a frame of lava | 28.6, 28.3, and 27.8 ms | 17.3, 17.2, and 17.1 ms |
| The frame of the press, slime | 48, 47, and 45 ms | 18, 16, and 16 ms |
| The frame of the press, lava | 51, 50, and 51 ms | 20, 20, and 20 ms |

At the press the program finds the piece and its place, which the compiler now makes fast instead of small (`Cargo.toml`). In
the first seconds of lava each frame also draws a few blocks of its pattern ahead ([Textures](guskit-textures.md)).

The flow, the patterns, and the window have one clock, so one frame shows all three.
