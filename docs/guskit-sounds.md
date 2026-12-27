# Sounds in Gus Kit

Gus Kit makes a soft sound of what the hands do. **Edit > Sounds** turns that off and on, with a check mark, and
Gus Kit remembers it in the line `sounds=off` or `sounds=on` of `~/.config/breenix/guskit`. A machine without
[/dev/sound](https://github.com/ryanbreen/breenix/blob/main/docs/devices/sound.md) is silent, and nothing says so.

| What | Sounds like |
| --- | --- |
| Pencil | Graphite on paper: thin, high, and dry, and it catches at a fiber now and then |
| Brush | Wet hairs: soft, with a lick and a drop |
| Eraser | A rubber that rubs back and forth: low and dull, and it judders where it grips |
| Plain color | A light rustle of paper |
| Crayon | Waxy and gripping |
| Chalk | Dry, with small clicks |
| Spray | An even hiss |
| Bricks | Stone that grinds on stone |
| Stripes | A stick along a fence, one tick for each stripe |
| Dots | A little marimba |
| Grass | Dry blades that rustle |
| Wood | Knocks, and creaks now and then |
| Lava | A deep rumble, with glugs |
| Slime | Fat bubbles that climb and pop, over a low gurgle that sloshes |

- The pencil and the brush sound like themselves. With bricks, wood, or slime as the texture, that is heard along with
  them. Crayon, chalk, and spray are tools too, and take their place.
- A shape sounds like what it is filled with, while it is drawn, while [Select](guskit-select.md) moves or resizes it,
  and while [Pull](guskit-jiggle.md) stretches it. Let go, and it lands with a small thud or a plop of the same.
- A [texture that somebody made](guskit-own-textures.md) sounds like slime, lava, paint, grass, crayon, bricks, or spray, whichever its maker chose, higher or lower,
  and as loud as that.
- The faster slime moves or wobbles, the more bubbles there are, and the sooner each one pops.
- What is heard of slime and lava goes by what moves in them and not by the hand: it is wet where they are squashed, and
  each time all of it runs up against a side there is a slap. So a shape whose slime still sloshes is heard after the hand has stopped.
- Slime and lava sound for as long as they move. Everything else is silent as soon as the hand is still.
- A fill pours out of its bucket, with some glugs, and so does somebody else's. Undo and Redo each have a small sound, and so has a press of Pull beside every piece.
- A quick hand sounds louder and brighter than a slow one, a wide brush lower than a narrow one, and the left side of
  the drawing a little more to the left.
- [Text](guskit-text.md) sounds like a typewriter: the strike of a letter, a duller one for Space, the ratchet for Backspace, the
  carriage for Return, and a little bell when a line nears its end. No two strikes are quite the same. A key that is held
  strikes softly, eight times a second at most, and a paste strikes once.

In a session the others are heard too, at about a third of the strength. That comes from
[what they send of their pointers](guskit-sharing.md#where-the-others-point), so nothing more goes over the network.
Their Undo makes no sound here.

## How it works

`app/src/guskit/sounds.rs` looks once in each turn of the window's loop at where the hands are, and tells a
thread. That thread runs the synthesizer (`sounds/synth.rs`), stays at most 16 ms ahead of what is heard, and sleeps
while there is nothing to hear. The drawing never waits for it.

No sound is a recording or a loop. Noise through a few resonances gets its strength and its brightness from the
speed of the hand. Ticks, knocks, and bubbles lie along the hand's way, a few pixels or a few dozen apart, so a wait
holds them up, and no two strokes sound the same. A key of the typewriter is some ticks, thuds, and rings, one after the other (`strikes`). A bubble of slime swells while its pitch climbs, slowly at first and then
faster, and pops at the end. All of it goes through one soft limit, and more hands are not
louder than one.

For a new texture, add what it sounds like to `OF` in `sounds.rs`, and, if that is new, an entry to `stuff` in `synth.rs`.
Until then it sounds like paper.

## Listen to it on a host

```sh
mkdir -p /tmp/sounds
GUSKIT_SOUNDS=/tmp/sounds cargo test --release --test guskit_sounds
```

This writes each sound to a WAV file, a few seconds long, as a hand would make it. The same test checks that each
starts and ends softly, without a click, that a hand that waits is silent, that many are no louder than one, and that no
two materials are alike.
