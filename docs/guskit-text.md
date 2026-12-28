# Text in Gus Kit

The **Text** tool (T) writes on the canvas. A click puts a caret there, and typing shows the letters exactly as
they will be drawn, with a frame round them. A click outside the frame, another tool, a menu item, or closing the
window makes them part of the drawing. One Undo then takes back the whole text. Escape gives the text up.

While a text is being written, the keyboard is the text's own: no letter chooses a tool, and Command Z takes back
typing. Return, the arrow keys, Home, End, Backspace, Shift with the arrows, a double-click on a word, and copy,
cut, and paste work as in the desktop's text fields. A drag from inside the frame moves the text. A line goes on
below once it is as long as the window was wide when the text was begun.

Each letter lands as metal type does on paper. It is there at once in its full color, and lies in the print of its block, with one wall in
the shade and one in the light. The first frame has the deepest dent. The paper comes up again within a third of a second, for each letter by itself, so quick typing leaves a short
trail. The frame gives a little, and the strike is [heard](guskit-sounds.md). A bell rings when a line nears its end, and Return brings the carriage back. The
letters never wait for any of it. Typing, a paste, and a key that is held are as quick as without. A paste leaves one dent, and a key that
is held leaves shallow ones.

**Letters**, which takes the place of Size while Text is chosen, has twelve fonts, each name written in its own,
and eight sizes from 16 to 240 pixels. The current color and texture apply, so letters can be brick, or lava that
moves.

| Every day | For fun |
|---|---|
| Poppins, Merriweather, Playfair Display, Ubuntu Mono | Bangers, Chewy, Rubik Bubbles, Schoolbell, Permanent Marker, Creepster, Rubik Wet Paint, Press Start 2P |

## How it is drawn

`guskit/text.rs` holds the text, `guskit/letters.rs` sets it in lines and draws its letters, and the picture that
shows while it is written is the drawing with the very operations done that the end of the writing sends. Letters
have smooth edges in a still color, with 16 levels of coverage. A moving texture belongs to a pixel whole, so
there a letter's edge is a pixel's edge.

A dent lies over the drawing and is no part of it. `libs/gus-tools/src/press.rs` works it out from the letter's coverage, in six depths,
as rectangles of a few tones, which takes less than a tenth of a millisecond for most letters. So it needs no thread and is never late. On a light
ground the shade does most of it, and on a dark one the light. The color of the letter tells which: a bright letter is for a dark ground. A letter
that fills most of a large screen leaves none.

## In a session

The machine that writes draws the letters and sends how much of each pixel they cover (`DrawOp::Letters`), so the
other side needs no such font and both pictures are the same. The coverage goes as runs of one value
(`libs/libcollab/src/coverage.rs`). One operation carries at most 32 KiB of it. A larger text goes as several
operations that one Undo takes back together, and Gus Kit declines a text of more than 512 KiB:
it stays open to be made smaller or given up, and until then no save, no close, and no other tab goes on without it.

The receiver checks everything before it draws: the runs must fill exactly the area, and the texture must be a known one. Anything else ends the connection and changes nothing.

The others see a text
once it is done. While it is written they see your pointer where the letters land, and the bar of a typewriter there for a moment at each letter. The host puts it in its place among what the others draw. A save before
the host's answer has the text too. An Undo takes the letters out of the session's log, so texts that were tried
and taken back leave next to nothing there.

## Fonts

The fonts are files in Breenix's `fonts/`, which a machine keeps in `/usr/share/fonts`. A new image has them, and
`bdev sync-userland` brings those that a running machine lacks
([The development VM](https://github.com/ryanbreen/breenix/blob/main/docs/dev-vm.md#update-the-userland)). Gus Kit reads its twelve when Text is first chosen and
offers those that are there. A letter that the chosen font lacks comes from the next one that has it. Their
licenses are in the [NOTICE](../NOTICE).
