# Make your own slime

**Make your own slime** is the large button at the top of **Texture**, in the side panel. It opens the maker: a blob of slime in the
middle that moves all the time, textures to start from at its left, and what changes it at its right.

![The maker, with a green slime in the middle](images/maker.png)

Poke the blob, and it wobbles. Drag it, and it stretches. Whatever a control does shows on the blob while the control
moves. When it is good, give it a name and press **Use It**. The tools paint with it from then on, and it stands in the list
under Texture, beside those that come with Gus Kit.

| | |
|---|---|
| The pictures at the left | Twelve textures to begin with, among them a slime, a lava, a fur, and a galaxy, then a plain one, and a tile to draw yourself |
| Two colors | The texture's own, and that of the pattern on it. Press one, and then a color below, or anywhere on the bar of all colors |
| The row of small pictures | The pattern: plain, bubbles, cracks, waves, stripes, dots, stars, scales, or fur, in the colors chosen |
| **Size** and **Bumpy** | How large the pattern is, and how far it stands out |
| **Fast** | How fast it moves, down to not at all |
| **Squishy** | How far and how long it sloshes when somebody pulls it, moves its shape, or resizes that |
| **Shiny** and **Glow** | How much light lies on it, and how much comes out of it. The glow comes and goes slowly |
| **More** | How much of what lies on it there is: bubbles, drips, or glitter |
| **High** | How high it sounds |
| The first four pictures below | Whether it sways, or flows down, up, or to the side |
| The other four | What comes and goes on it: nothing, bubbles, drips, or glitter |
| The button with the loudspeaker | What it sounds like. Each press is the next sound, and lets you hear it |
| **Surprise Me** | A new one by chance, in colors that go together |
| **A Bit Different** | The one that is there, with small changes |
| **Step Back** | The one before, as far back as the maker was opened. Command-Z does the same |

## Draw a tile

The last picture at the left, a flower with a pencil, opens a tile of 64 by 64 pixels to draw on, with a pen, a brush, a line, a rectangle, a circle, and a
fill. The blob shows many of the tile side by side. A line that leaves the tile on one side comes in at the other, so there is never a seam,
and a pale border shows how it goes on. A tile flows, shines, squishes, has bubbles, drips, or glitter on it, and sounds like any other texture. It has at most 16 colors: of more,
the rarest become the nearest of the others.

## Change one

A texture that somebody made has a pencil in the corner of its picture in the list. The pencil opens it in the maker.

- **Use It** keeps the change under the same name. What is painted with it already stays as it was.
- **Change the Drawing Too** changes everything in the open drawing that is painted with it, at once, also what is hidden. What is
  [locked](guskit-layers.md) stays as it is. Undo takes that back. The button is there when the drawing uses the texture, and it also
  works later, for one that you changed with Use It before. An outline in the texture's own shade changes with it.
- With another name, it becomes a new texture, and the old one stays as well.
- One that somebody else made can be changed, too. That makes one of your own, and leaves theirs alone.
- **Delete** takes your own out of the list. Drawings that use it keep it.

**Cancel** leaves everything as it was. A new texture that you did not finish is there again when you open the maker the next time.

## Where they are

Each of your textures is a small drawing of a blob in the folder `Gus Kit Textures` of your home, called as you called the texture. It is saved as
a drawing is: a texture that you change keeps the one before it in `Gus Kit Versions` in that folder, a file that somebody else changed meanwhile stays beside yours, and
Delete moves the file there, too ([Saving in Gus Kit](guskit-saving.md)). Give the file to somebody, who puts it into their own
folder, and they have the texture. Any other drawing in the folder is only a drawing, whatever it is painted with: it is not in the
list, and nothing is saved over it.

A drawing's file has all the textures that it is painted with, so it looks the same on every computer, and they show in the list
while that drawing is open. An older Gus Kit cannot draw them, and says that a newer one made the file. A drawing without any still
opens there ([The format of a .gus file](guskit-format.md)).

In a session the others see your texture as soon as you point at the drawing with it or paint with it, with your name on it in their list,
and they can paint with it. When two people change the same texture at the same moment, everybody ends with the one that reached the
host last.

## How it works

A texture that somebody makes is a recipe (`guskit/recipe.rs`): a version, a name, a maker, two colors, 13 small numbers, and the pixels of
a tile if somebody drew one. It has no program in it. Each number has a few steps, and none ever lies beyond them.
A file with bytes that are no recipe is not opened, and what a session paints with such ones is gray. So
none can stop Gus Kit, hold up the screen, or be loud, and every place of every control is a texture that is fine to look at.

**The same everywhere.** A recipe is drawn by `guskit/brew.rs` with whole numbers and the four operations on fractions, which every
computer rounds alike. It makes a tile of 256 by 256 pixels in 64 pictures, which the screen shows as it does those of slime and
lava ([What moves](guskit-textures.md#what-moves)): the same blocks, and the same copies on the GPU. Slime and lava themselves are as
they were, to the pixel.

**Many at once.** A whole loop of one takes 16 MiB on the graphics card. Up to three in a drawing keep all of theirs, up to six every second
picture, and with more each keeps every fourth, which leaves room for a pull. While the maker is open, the drawing behind it
stands still and leaves its room to the blob.

**Nothing flashes.** Glow and gloss go round once in about four seconds. The finer a pattern is, the slower it flows, so that
no place on it turns from one color to the other and back more than about once in a second. `tests/guskit_textures.rs` goes
through all patterns with the most light and speed.

**A recipe never changes.** The paint of a shape is one byte for the texture and three for the color. For a texture that somebody
made, all four are its name, one of about two billion, from a hash of the recipe. So shapes,
pixels, files, and messages need nothing new to carry it. One that somebody changed is another recipe of the same family, a number that both
have in them. Change the Drawing Too paints everything of the family with the new one.

Gus Kit finds the name of every recipe that comes from a file or a session itself, and refuses one that comes under another name. What a
name stands for never changes while Gus Kit runs, so nobody's file or message can change a texture in a drawing that is open. There is no
limit to how many recipes it knows.

A session sends a recipe once, before the first message that paints with it (`DrawOp::Texture`), and Change the Drawing Too as one operation
(`DrawOp::Swap`). Both lie in the session's log, in the order of the host, so every side ends with the same drawing, also who joins later.

| File in `app/src/guskit/` | |
|---|---|
| `recipe.rs` | The numbers, their bounds, their bytes, the ones to start from, and Surprise Me |
| `brew.rs` | How a recipe looks, and which recipes this Gus Kit knows |
| `made.rs` | Which of them a drawing is painted with, and changing one for another in all of it |
| `maker.rs` | The maker |
| `tub.rs` | The folder, the list, and what the maker's buttons do |

## Measured

In a guest on ARM64 in QEMU, in a window of 1724 by 999 pixels, for four seconds each, in turns, on a Mac that was busy with other
work. Work is the time that a frame takes in the median.

| | Slime | Textures that people made |
|---|---|---|
| All of the canvas, which nobody touches | 30 frames a second, 4.2 to 6.7 ms of work in each | 30, with 2.4 to 5.9 ms; 17 for those that look different only so often |
| The same while somebody pulls at it | 34 to 56, 17 to 26 ms | 45 to 61, 14 to 20 ms |
| Twelve circles, each in another color or texture | 28 to 30, 14 to 21 ms | 30, 3.4 to 5.3 ms |
| The same while somebody pulls at one | 48 to 58, 12 to 16 ms | 56 to 60, 10 to 15 ms |

What a drawing that nobody touches costs the Mac, as parts of one of its processors, for all of QEMU. Before is with 60 frames a
second for everything that moves:

| | Before | Now |
|---|---|---|
| No Gus Kit | | 3% to 5% |
| Lava and two shapes of slime | 28% to 45% | 18% to 29% |
| Twelve circles of slime | 83% to 110% | 50% to 66% |
| Twelve circles of textures that people made | 58% to 68% | 29% to 37% |
| A picture that fills the canvas with ten textures that people made | 89% to 97% | 33% to 52% |
| The same behind another window | | 5% |
