# The tool in your hand

Over the drawing Gus Kit shows what you hold, in place of the pointer, and you hear it work.

| Tool | What you see | What it does |
| --- | --- | --- |
| [Pull](guskit-jiggle.md) | An open hand and its forearm, in a sleeve that comes out of a little black hole | It closes on the slime, stretches with it, strains when you pull far, and springs open when you let go |
| Eraser | The back end of a pencil | It rubs |
| Pencil, line, rectangle, ellipse, polygon | A pencil, its lead in your color | It writes with its point, and leans with the stroke |
| Brush | A brush, its hairs wet with your color or texture | The hairs bend behind the stroke |
| Fill | A bucket of your color or texture | It tips and pours |
| [Select](guskit-select.md) | A hand that points | It takes hold of what you drag |
| Drag with the space bar | A flat hand | It pushes the paper |
| [Text](guskit-text.md) | A dent round each letter, as metal type leaves it | The paper comes up again within a third of a second |

The work happens at the tool's tip, which is exactly where the pointer is. The tool lies to the lower right of it and never covers it. A tool is as large at every zoom.

The arm of a hand is as long as a forearm. It reaches out of a small black hole that floats over the paper, with some stars in it and a rim of
light in the color of the sleeve. The hole opens as the hand comes, stays a little behind when the hand moves, and closes after the hand has slipped
back into it. Either way takes less than a sixth of a second, and the hand works from the first moment on. The arm points to the lower edge or to the
right one, whichever is nearer that way.

The plain pointer is there wherever a tool would be in the way: over the panels, the menus, the dialogs, and the bars,
over the handles and the points of what Select has chosen, and outside the window. It is there, too, at the lower and the right edge
of the drawing, where next to nothing of the tool would be in view.

In a session the others see your tool too, with your name, and your sleeve and your pencil have your color
([Where the others point](guskit-sharing.md#where-the-others-point)). None of it is part of the drawing. It is in no file, no export, no copy,
and no step of Undo. The [sounds](guskit-sounds.md) have their switch in the Edit menu, and the tools show with or without them.

## Shirt color

**Edit > Shirt Color...** shows eight round swatches: the usual color, blue, red, green, purple, orange, yellow, and teal. The one
that you wear has a ring and a check mark. A click changes the sleeve at once, for you and for everybody who draws with you. The
arrow keys do the same. Escape or a click beside the swatches closes them. The hand itself keeps its own color.

The shirt goes with you into every session, whoever hosts it, and somebody who joins later sees it, too. Your name, your pointer, your round
avatar, and the pencil that the others see in your hand have its color. The usual color is the one that Gus Kit
[gives each person](guskit-sharing.md#the-user-group).

The choice belongs to you and not to the drawing, and Undo leaves it alone. Gus Kit keeps it in the line `shirt=blue` of
`~/.config/breenix/guskit`, with the name of one of the swatches in lower case, and reads that when it starts. `shirt=usual`, no
such line, or a name that it does not know is the usual color.

In a session an older Gus Kit, back to the one that first had version 15 of the protocol, draws along as before. It shows the usual color
for everybody.

## How it works

`libs/gus-tools` makes the pictures, with nothing but arithmetic. Each thing is a few solids in millimeters over the paper: rods with
smooth joins for a hand, hexagons, cones, and shells for the rest. For every pixel a ray goes down to the first of them, and the light comes from the upper left. So they are as
sharp as the screen is. The thumb is no fifth finger: it has a bone in the palm that moves, two that bend, a turn that shows its nail
from above in an open hand and from the side in a grip, and a web of skin to the index finger, which is a fold when the thumb lies beside
that finger. A tool has some pictures for how far it leans, and a hand has one for each of the ways that it holds.

`app/src/guskit/hold.rs` has a thread draw a picture when it is first wanted, and what is likely to follow it. That takes some tens of
milliseconds, and until then the nearest picture that is there does. They stay on the graphics card, in at most 24 MB.
Each frame says anew which pictures everybody's tools want, and that takes the place of what still waited. So whoever goes through
a hundred colors in a second leaves no pile of brushes to draw.
`Carried` says which picture shows where: a lean follows the hand's speed with a lag, and rests with the hand. A tool that rests asks for no frame.

`in_hand.rs` decides whether a tool shows, right before each frame and from the newest place of the pointer. While one shows, Gus Kit asks the desktop
for no pointer over its window (`Shape::Hidden`). It asks after the first frame with the tool, and asks for the pointer again before the first one without it,
so there is never a moment with neither. When the desktop did not get that, Gus Kit says it again a moment later.
The shape belongs to the window: when the pointer leaves it, or the program ends, the desktop has its own pointer at once.

Measured in an ARM64 virtual machine with four processors and a screen of 1280 by 800, against the program without tools.
"With" is commit d4d4751, "Without" is 8e22aa1, and both also wrote down their times. What came later was not measured:

| | Without | With |
|---|---|---|
| From a move of the pointer to the frame that shows it, with nothing drawn | 1.5 ms | 4.0 ms |
| The same while a pencil draws | 4.1 ms | 4.6 ms |
| Processor, with a tool at rest | 0.0% | 0.0% |
| Processor, brush strokes without a pause | 10% | 13% |
| Processor, a pull of a large slime | 48% | 53% |
| Processor, a pull on a page of 24 slimes | 24% | 39% |

In 93 to 96 of 100 of the desktop's frames the tool is at the very pixel where the desktop has its pointer. A pull costs more because the hand
moves with each message about the pointer, and what flows under it is drawn again for that. The slime itself moves as often as before.

To look at every picture on a Mac:

```sh
mkdir -p /tmp/tools
GUSKIT_TOOLS=/tmp/tools cargo test --release -p gus-tools
```
