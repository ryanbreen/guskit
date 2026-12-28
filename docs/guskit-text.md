# Text in Gus Kit

The **Text** tool (T) writes on the canvas. A click puts a caret there, and typing shows the letters exactly as
they will be drawn, with a frame round them. A click outside the frame, another tool, a menu item, or closing the
window makes them part of the drawing. One Undo then takes back the whole text. Escape gives the text up.

While a text is being written, the keyboard is the text's own: no letter chooses a tool, and Command Z takes back
typing. Return, the arrow keys, Home, End, Backspace, Shift with the arrows, a double-click on a word, and copy,
cut, and paste work as in the desktop's text fields. A drag from inside the frame moves the text. A line goes on
below once it is as long as the window was wide when the text was begun. A text has at most 2,000 letters.

## Change it later

A text on the drawing stays a text.

| To | Do |
|---|---|
| Give it another width | Choose it with [Select](guskit-select.md), and drag a handle at its left, its right, or a corner. The lines break anew while the hand moves, and the letters keep their shape and their size |
| Get larger letters, or another font | Choose it with Select, and then a size or a font under **Letters** in the side panel. The text is set anew in its box |
| Go on writing | Double-click on it with Select, or click on it with Text. The caret stands where the click was. Escape leaves the text as it was, one Undo takes back all that was changed, and a text without a letter left is removed |

A box is as high as its lines, so it has no handle at the top or at the foot. It is at least as wide as its widest letter, and a word that
is longer than the box goes on in the next line. The text keeps its color, its texture, and its place among
[the layers](guskit-layers.md), and slime in its letters goes on moving.

Some texts keep their proportions instead: a handle makes all of the picture larger or smaller, and never stretches a letter. One
that was made so small that whole pixels cannot say its proportions still has them when it is made larger again.

- One that was poured into, or that somebody erased a part of. Such a mark is a place on the letters, and in another line
  the letters are elsewhere. Undo the mark, and the text can get other lines again.
- One from a file of an older Gus Kit, or from a template. Its words are not known.

A machine that lacks the font of a text can move it, color it, and remove it, and nothing else, for it could not set it as it was.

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

A text on the drawing has its letters as pixels, and beside them its words, its font, its size, and its box (`Words` in
`libs/libcollab/src/wire.rs`). While a hand pulls at the box, `Setter` in `guskit/text.rs` sets the letters anew for each frame. It measures the words
once, and a frame then only breaks the lines and puts the letters there. Measured with 2,000 letters in a window of 4112 by 2516
pixels, on an Apple silicon laptop, the program's own work for a frame with another width:

| | Setting the letters | The whole frame, in the median | Frames within a 60th of a second |
|---|---|---|---|
| 24 pixels, plain | 1.5 ms | 9 ms | 90 of 90 |
| 24 pixels, slime | 1.6 ms | 10 ms | 90 of 90 |
| 48 pixels, plain, which fills most of the window | 3.3 ms | 9 ms | 82 of 90 |
| 48 pixels, slime | 3 to 4 ms | 18 to 22 ms | 6 to 17 of 90 |

The rest of a frame paints the pieces of the drawing in which the letters are others now. A text that needs more time than a frame has shows
whole a frame or two later.

A dent lies over the drawing and is no part of it. `libs/gus-tools/src/press.rs` works it out from the letter's coverage, in six depths,
as rectangles of a few tones, which takes less than a tenth of a millisecond for most letters. So it needs no thread and is never late. On a light
ground the shade does most of it, and on a dark one the light. The color of the letter tells which: a bright letter is for a dark ground. A letter
that fills most of a large screen leaves none.

## In a session

The machine that sets the letters draws them and sends how much of each pixel they cover (`DrawOp::Text`), so the
other side needs no such font and both pictures are the same. The coverage goes as runs of one value
(`libs/libcollab/src/coverage.rs`). One operation carries at most 32 KiB of it. A larger text goes as several
operations that one Undo takes back together, and Gus Kit declines a text of more than 512 KiB:
it stays open to be made smaller or given up, and until then no save, no close, and no other tab goes on without it.

The words go with the last of these operations, so the others can do all with the text that its writer can. They are about 1% of
it: 2,000 letters of 24 pixels take 189 KB, and with their words 2 KB more. A text that was changed names the one whose place it
takes, and appears there at once when its last part has come. When two people change the same text, the last one in the host's order stays,
for everybody, as with [a shape](guskit-select.md#in-a-session).

While somebody pulls at a box, the message with the pointer says how wide it is, and the others see the lines break if they have the font.
If not, they see the text as it was until the hand lets go.

The receiver checks everything before it draws: the runs must fill exactly the area, the texture must be a known one, and the words must keep
to [the limits that a file has](guskit-format.md#the-words-of-the-texts). Anything else ends the connection and changes nothing.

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
