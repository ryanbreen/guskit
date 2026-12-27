# Textures in Gus Kit

The side panel has a control with two sides, **Color** and **Texture**, that says what the tools paint with. One press goes from a
texture to the plain color, and one goes back: the color and the texture chosen last are both kept. It begins at Color, and the first
texture is slime.

Under it are two wells. The one named **Texture** opens the list: crayon, chalk, spray paint, bricks, stripes, dots, grass, wood,
lava, slime, and night sky. Lava and slime move. Above them is the button for [slime and other textures of your own](guskit-own-textures.md),
and below them are those that people made. On Color this well shows the last texture dimmed, and a press on it turns the control to Texture.

A color chosen while the texture has colors of its own, as lava and the ones that people made do, turns the control to Color. The color's
well is dim with such a texture, for it makes no difference then. With any other the texture stays, in the new color. Choosing a texture or a
color leaves the tool as it is.

| Tool | With a texture |
|---|---|
| Pen, brush, and line | As wide as **Size** says, and at least 5 pixels, because less shows nothing of a texture; crayon, chalk, and spray paint leave specks of the paper bare |
| Fill | The area of one paint round the press: a wall of bricks is one area, whichever of its shades was pressed |
| Rectangle, circle, and polygon | Painted whole, until **Shape** says otherwise ([Lines and shapes in Gus Kit](guskit-shapes.md)) |
| Text | Letters of it ([Text in Gus Kit](guskit-text.md)) |
| Eraser | No difference |
| Pull | Stretches slime and lava that are there, and paints nothing ([Pulling slime and lava](guskit-jiggle.md)) |

A texture takes the color chosen, with lighter and darker shades of it. Lava always looks like lava. Slime is a glossy
green while the color is black, white, a gray, or nearly one of them, and in a green it is more vivid than that. In any
other color it has that color, so there is purple slime too. The night sky has white and faintly tinted stars on the color chosen,
and dark ones on a light color.

A pattern belongs to the canvas, not to the stroke, so two strokes side by side join without a seam. Fill on open paper gives
the texture to all of the paper ([The endless canvas](guskit-canvas.md#fill)).

## What stays still

A still texture's pixel is an integer function of its place, the color, and the texture (`guskit/textures.rs`),
and is written into the picture like any other pixel. Every side of a session computes the same bytes. A new
texture is one entry at the end of `TEXTURES` and one function, and `TEXTURES` in `libs/libcollab/src/wire.rs`
goes up by one, and with it the version of the session protocol in `host.rs`, for an older copy would draw another texture. What it sounds like is one entry more ([Sounds in Gus Kit](guskit-sounds.md#how-it-works)).

From far off a pixel shows a square of the drawing. Most patterns are then one color, the mean of them. The night sky
(`textures::night`) has in each pixel the mean of that very square, so its larger stars show at every zoom, and a picture with
the same stars meets it without an edge. There are four kinds of stars. For each kind a hash of a square's place says whether
there is a star in it, where, and how bright, so a pixel asks for one square of each kind, and from far off for four at most.
Where a pixel shows more than a kind's square, the stars of that kind are too faint to see, and nothing asks for them.

## What moves

Each piece of the drawing that is made for the view holds a second layer beside its pixels, one material number for each
(0 stays still), and there is no layer while nothing moves. The pixel under a material holds the color it was painted with.

How a material looks is a function of place, color, and time (`guskit/materials.rs`). It is drawn for the screen and never
stored: under green slime painted with black the drawing holds black, and so do a file and a session. A new built-in material is one
entry in `BUILT` and one function, which knows nothing of the shape it fills. It draws a square tile that repeats
without a seam, in the pictures that the moments of a loop show, 60 of them a second.

Lava has a tile of 256 by 256 pixels with a picture for each moment. Each tile on the canvas is a quarter or a half of
the loop ahead of the one beside it, so four in a row differ. Slime's tile is 512 pixels wide and high, and each column
of its tiles lies 192 pixels lower than the one to its left, so nothing comes back at the same height. Its skin only
sways, so 16 pictures are enough, and its bubbles are not on the tile at all: where the canvas's own place says that
there is one, a frame copies its shape over the skin, and none of them repeat.

`guskit/living.rs` puts it on the screen:

- The CPU computes a tile in blocks of 64 by 64 pixels, each once in each picture, and only where the drawing shows
  it. A frame computes up to 12 of them, and where one is not there yet it shows the picture of up to 24 moments before.
  Every fourth picture comes first, so that lava moves in larger steps for a second or two and then in the small ones.
  When all of a loop is there a frame is copies on the GPU.
- Tiles that keep a whole loop take at most 80 MiB, of which lava takes 64, and none more than half of the memory that
  the machine has left. A material that this leaves no room for moves in steps four times as large and keeps a quarter of
  the pictures. So does each one where a pixel of the drawing is smaller than one of the screen: a step is too small to see
  there, and the drawing itself needs the room, for
  the kernel gives a program 192 MiB for the GPU.
- A frame that the GPU has no room for is made again whole, with smaller tiles from then on.
- What moves most in a piece of the view is copied over all of it, and the still pixels go over that from a picture with
  holes. So a frame costs about the same however the lava is cut up.
- From far off, bubbles are too many to copy each, and a tile shows as a few pixels. A frame then draws one tile with its
  bubbles, makes it as small as it shows, and lays that side by side. So lava and slime move at every zoom.
- Only the parts of the window where something moves are drawn again, 30 times a second while nobody touches it: only what somebody pulls,
  moves, or resizes shows all 60 moments. With the list of textures open it is 15 times a second, and never more often than
  something looks different.
- In a thing that somebody moves or resizes the pattern flows as a thick liquid does ([Slime and lava in a thing](guskit-select.md#slime-and-lava-in-a-thing)).
- A drawing where nothing moves has no timer, no layer, and no tile of its own. The panel shows a texture still, from one small tile if it is slime, lava, or one that somebody made; in the
  open list lava, slime, and the textures that people made move.
- While another window is in front, nothing moves. While the window is minimized, or nothing of it shows on the screen, nothing is drawn. Gus Kit asks four times a
  second whether that is so (`Window::hidden`), and only while something moves.
- At most 24 combinations of material and color move at once. An area of one more shows its plain color.

## In a session

A drawing operation carries the texture with the color. A built-in one that this Gus Kit does not know is refused before it is used. Each side runs its own clock, so the lava is the same shape on both but not at the same moment.

## In a file

A drawing's file has the texture of each paint by its number, and so slime and lava move again when it is opened ([The format of a
.gus file](guskit-format.md)). An exported PNG holds one moment, and the status line says so after the export.

The PNGs from before Gus Kit remembered shapes have what moves in a chunk `gkMT`, and still open. It is ancillary,
private, and unsafe to copy, so a program that changes the picture drops it. All numbers are big-endian:

| Bytes | |
|---|---|
| 1 | The chunk's version, 1 |
| 4, 4 | Width and height |
| 4 | The CRC-32 of the picture's RGB bytes |
| 5 or 8, repeated | A run of pixels, row by row: the material, the count in 4 bytes, and unless the material is 0 its color in 3 |

A chunk that is damaged, that was made for another picture, or that names an unknown material is ignored, and the
still picture opens.
