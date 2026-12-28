# The format of a .gus file

A `.gus` file is one drawing of Gus Kit, with all of it: the paper, every line, shape, text, and picture in its order, with
textures, and where somebody last looked. A PNG is what Gus Kit exports for other programs, and [Saving in Gus
Kit](guskit-saving.md) says when it writes which.

`app/src/guskit/gus.rs` writes and reads the file, and `app/src/guskit/pack.rs` the paper and the things in it. `tests/guskit_files.rs` checks
both.

## The file

| Bytes | |
|---|---|
| 4 | `89 47 55 53`: the byte 137, which is no letter, and `GUS` |
| 1 | The format's version, 1 |
| the rest | Parts, one after another |

All numbers of the file and of its parts' heads are whole numbers without a sign, with the highest byte first. Each part is:

| Bytes | |
|---|---|
| 4 | Its type, four letters |
| 1 | What it says of itself. Bit 0: a reader that does not know the part cannot open the file. Bit 1: the body is packed, as zlib (RFC 1950). The others are 0 |
| 4 | How long the body is in the file |
| 4 | How long the body is unpacked, which for one that is not packed is the same |
| as many as it says | The body |
| 4 | The CRC-32 of all of the part before it, as in a PNG |

A part is packed when that makes it shorter. The parts are, in this order:

| Type | Must be known | Body |
|---|---|---|
| `COPY` | no | Nothing. It marks a copy of unsaved work that Gus Kit made by itself, and nobody saved over |
| `VIEW` | no | 4, 4, and 4 bytes: the place in the middle of the view, across and down, each with a sign, and the zoom in 256ths of true size |
| `TINY` | no | A PNG of the drawing, at most 480 pixels wide and high, for lists of files. It is not packed again |
| `TXTR` | yes | The [textures that people made](guskit-own-textures.md) and that the drawing is painted with, [below](#textures-that-people-made) |
| `PAPR` | yes | The paper, below. There is exactly one |
| `BACK` | no | The background as it was before somebody drew on it, below, for the eraser. Without it a drawing looks the same, and the eraser bares the paper there |
| `THNG` | yes | Some of the things, below. A part ends with the thing that brings it to 1 MiB or more, so a large drawing has several, and damage in one leaves the others |
| `TREE` | see below | The groups, the names, and who made and changed each thing, [below](#the-tree). An older Gus Kit does not know it. It must be known if there is a group, a name for a layer, or something hidden or locked, for that Gus Kit would show what is hidden and lose the rest when it saves. With only people in it, the file opens there without them |
| `WORD` | no | What the texts say, with their fonts and sizes, [below](#the-words-of-the-texts). An older Gus Kit does not know it. The drawing looks the same there, and once that Gus Kit has saved it, its texts have no words |
| `SIZE` | no | The proportions of letters whose boxes say others, [below](#the-proportions-of-letters). An older Gus Kit does not know it, and the drawing looks the same there |
| `ROOM` | no | Zeros, which only make the file longer ([Memory](#memory)) |
| `DONE` | yes | 4 bytes: how many things the drawing has. It is the last part, and nothing follows it |

`COPY`, `VIEW`, `TINY`, and `ROOM` can be missing, a drawing without a background has no `BACK`, one without things has
no `THNG`, one without a texture that somebody made has no `TXTR`, one in which nobody is known and nothing has a
group, a name, an eye that is shut, or a lock has no `TREE`, one without a text that has words has no `WORD`, and few
have a `SIZE`.

## What a reader does

- **The version is another one:** a newer Gus Kit made the file, and this one says so.
- **A part has a type or a bit that it does not know:** it passes over the part, unless bit 0 says that it must be known. Then
  a newer Gus Kit made the file.
- **A part has the right checksum, but says something that the reader does not know,** such as a texture: the same.
- **A checksum is wrong, a part is cut off, `PAPR` or `DONE` is missing, the number in `DONE` is another one, or
  something follows `DONE`:** the file is damaged. Gus Kit offers what it can read of it as a new drawing.

So something new that an older Gus Kit can do without goes into a part of its own without bit 0. Something that changes how the
drawing looks goes into one with bit 0, or into what is there already with a new number. The version changes only when the
parts themselves do.

## Memory

A small file can unpack to a very large one. So a file of *n* bytes may have at most 64 *n* + 16,777,216 bytes in its unpacked
parts, and at most 64 *n* + 33,554,432 pixels that have a color for each: those of its pictures from elsewhere, and
those of the pieces of paper on which something is, and those of a background that differ from these. A reader stops at the first part that goes beyond that, before it
unpacks the part. Few drawings need more, such as several large pictures of one color. For those the writer adds a `ROOM` as
long as it takes, so whatever is saved opens again.

A drawing has at most 20,000 things, and if there is more than one, they take at most 25,165,824 bytes in memory. A thing takes
160 bytes there, and 8 for each of its points, 40 for each part of its letters and the bytes of that, 64 for its words and the bytes of those, 64 for each mark, 8
for each point of an eraser, and 12 for each stretch that was poured. Gus Kit itself makes the lowest things a part of
the paper before there is more, so it writes no such file, and it refuses one. Otherwise somebody who joins a session would have
fewer things than the one who opened the file. Only a drawing with something hidden can have up to three times of both, for what lies over that
does not become paper. Gus Kit begins nothing new beyond twice of them, so only the end of a long stroke or text is ever there.

## The paper and the things

What is packed into `PAPR`, `BACK`, and `THNG` is written in the same way as in a message of a session (`libs/libcollab/src/wire.rs`):

| Name here | Bytes |
|---|---|
| count | A whole number from 0, in as few bytes as it needs: seven bits in each, the lowest first, and the highest bit says that another byte follows. At most 32 bits |
| int | One with a sign, as a count: twice the number, or for one below 0 twice what it lies below 0, less 1 |
| place | Two ints, across and down, each from -16,777,216 to 16,777,216 |
| box | The place of its upper left corner, and its width and height as another place |
| points | A count, and each point as a place, by how far it lies from the one before. The first lies from (0, 0) |
| paint | 1 byte for the texture, 0 for a plain color, and 3 for red, green, and blue ([Textures](guskit-textures.md)). Texture 11, the night sky, came last: a Gus Kit from before says that a newer one made the file. From 128 to 251 the texture is one that somebody made, and the three bytes say which, and no color |
| ink | A paint, and a place: how far the thing had been moved when it got the paint, so that a texture goes along with it |

**`PAPR`** has a paint, which is the paper's own and goes on without an end. Then come the pieces of 64 by 64 pixels on which
something else was poured or is left from an older file: a count, and for each its place, in pieces and not in pixels, and
its runs.

A run is a count, which is 8 times its pixels plus its kind, and what the kind needs. The runs of a piece go row by row and
cover its 4,096 pixels exactly:

| Kind | | Then |
|---|---|---|
| 0 | The paper shows | |
| 2 | One color | 3 bytes |
| 3 | Something that moves | 1 byte for the material, 3 for the color, and a place where its pattern begins |
| 4 | A color for each | 3 bytes for each pixel |
| 5 | All of the piece in one paint, as its only run | A paint, and a place where its pattern begins |
| 6 | Only in `BACK`, for all of the piece: the same as the paper's piece at that place | |

**`BACK`** has the pieces of the background in the same way as `PAPR` has its own: a count, and for each its place and its runs.

**`THNG`** has a count, and as many things, the lowest first. The things of the next `THNG` lie over those. A thing is:

| | |
|---|---|
| 1 byte | Its form: 0 a stroke, 2 a line, 3 a rectangle, 4 a circle, 7 letters, 8 a picture from elsewhere, or 9 a polygon |
| what the form needs | For 0, 2, 3, 4, and 9: points, of which 2, 3, and 4 have two. For 7: a count, and for each part a box, a count of bytes, and those, which say how much a letter covers of each pixel (`libs/libcollab/src/coverage.rs`). For 8: the width and the height as a place, and the runs of its pieces of 64 by 64 pixels, row by row, as those of the paper |
| 1 byte | How thick its line is, from 1 |
| 1 byte | What it has. Bit 0: a line. Bit 1: an inside. Bit 2: an edge round its letters. Bit 3: a fill went over the line, so that it leaves no specks of the paper bare. A picture has 0 here, and every other thing bit 0 or 1 |
| what it has | The ink of the line, the ink of the inside, and for the edge 1 byte for how thick it is, and its ink |
| a box | Where it lies now, which for one that was resized is another box than round its points |
| a place | How far it was moved in all |
| a count, and marks | What was erased from it and poured into it, in order |

A mark begins with the box that the thing lay in at that time, and 1 byte:

| | Then |
|---|---|
| 0, erased | 1 byte for how thick the eraser was, and points |
| 1, poured into what is bare of it, or 2, poured over its line | An ink, a count, and as many stretches of pixels, by rows: for each a place, by how far it lies from the one before, and a count for its length |

Letters are pixels, so a drawing looks the same where the font is another. What they say is in `WORD`.

## The words of the texts

`WORD` has the number of things in the file as a count, without the groups, and how many of them have words, as another. Then come these, in the
order of the things, each with a count for how many things without words lie between it and the one before, a count of bytes, and those bytes:

| | |
|---|---|
| a count, and as many bytes | The text in UTF-8, at most 2,000 characters and 8,000 bytes. A new line is byte 10, and no other control character is allowed |
| 1, and as many as it says | The name of the font, such as `Poppins` |
| a count | The size of the letters in pixels, 1 to 256 |
| a count | How long a line gets, in pixels, 1 to 16,000 |
| a box | The box round the lines, where the text was set first. It is as wide as a line gets if somebody chose that, and otherwise as wide as the longest line |

A text has words only while its letters are as they were set. One that was poured into, that somebody erased a part of, or that has another size than it was
set in has none, and neither has one from before Gus Kit wrote them.

The pixels of the letters stay what counts: a reader shows them, and goes by the words only when somebody changes the text. Words beyond these limits, words of
something that is no text, and words with more after them than this are passed over, so a newer Gus Kit can say more here.

## The proportions of letters

A handle makes letters that cannot be set again larger or smaller and keeps their proportions. A reader finds these from the two boxes of the
thing: the one round its parts, if the box where it lies now is that one in another size, as near as whole pixels come to it, and else
the box where it lies now. Sometimes that is wrong: letters of 400 by 100 pixels that an older Gus Kit stretched to 300 by 100, and that somebody then
made 6 by 2, could be either. `SIZE` has the width and the height as a place for each of those, in the same way as `WORD` has the
words: how many things there are, how many of them it has, and for each a count for how many lie between, a count of bytes, and those bytes. One
that does not fit the box where the letters lie, or that has more after it, is passed over.

## Textures that people made

`TXTR` has a count, and for each texture its paint, a count of bytes, at most 2,300, and those bytes, which are its recipe:

| Bytes | |
|---|---|
| 1 | The version, 1. Another one is a newer Gus Kit's |
| 3 | Its family, the lowest byte first, below 1,048,576. A texture and what somebody changed it to have the same |
| 1 | 0, or another number if another recipe had its paint |
| 1, and as many as it says | Its name in UTF-8, at most 48 bytes |
| 1, and as many as it says | Who made it, in the same way, or nothing |
| 3 and 3 | Its color, and that of its pattern: red, green, and blue |
| 1 | How many numbers follow, 13 |
| 13 | Its pattern, 0 to 8; its size, how bumpy, and how shiny it is, each 0 to 4; how it glows, 0 to 3; where it goes, 0 to 3; how fast, 0 to 4; what comes and goes on it, 0 to 3, and how much of that, 0 to 2; how squishy it is, 0 to 4; its sound, 0 to 6; how high that is, 0 to 4; and a number by which two that are alike in all this still differ, 0 to 254 |
| 1 | 0, or how many colors its tile has, at most 16 |
| 3 for each, and 2,048 | The colors of the tile, and its 64 by 64 pixels, row by row, two in a byte, the left one in the lower half: the place of each one's color |

The paint of a texture is a hash of its recipe: the 64-bit FNV-1a of the bytes above, whose upper half is then combined with the lower
one by exclusive or, and of which the remainder by 2,080,374,784 is taken. The highest of the four bytes of that and 128 are the byte for the
texture, and the others are the three of the color. A recipe under any other paint counts as something that the reader does not know, and so does
one with a number beyond its last step.

A thing whose texture is not in the file is gray.

## The tree

`TREE` says what [the layers](guskit-layers.md) are beside what they paint. Its bytes, which a session sends in the same way:

| | |
|---|---|
| a count, and names | Everybody who is named: for each a count of bytes, 1 to 64, and those in UTF-8 |
| a count, and groups | At most 2,000, the lowest first |
| a count, and notes | The number of all things, and for each its note, in the order of `THNG` |

A group is a count for how many rows of the tree lie under it, things and groups, a count for how many of those right under it are in it,
also in others there, and its note. No group has a part of another one, and at most 16 lie in each other.

A note is 1 byte, and what its bits say, in this order:

| Bit | Then |
|---|---|
| 0, somebody made it | A person |
| 1, somebody changed it | A count of at most 16, and as many people, whoever did last at the end |
| 2, it has a name | A count of bytes, 1 to 64, and those in UTF-8 |
| 3, it is hidden | |
| 4, it is locked | |

The other bits are 0. A person is a count, the place in the list of names from 0, and an int: the time in seconds since 1970, by how much later it is than the last
time that the part has. A thing of which nobody knows who made it has no bit 0, and Gus Kit says "unknown".

## Pictures of before

Before it had files of its own, Gus Kit saved PNGs, with the drawing beside the picture in a chunk `gkOB`. The oldest have only
what moves, in one called `gkMT`. Each still opens as the drawing that it is, and `guskit/files.rs` has their
bytes. One of *n* bytes may have at most 64 *n* + 33,554,432 pixels with a color for each beside those of its picture, and one
that has more is refused as too large. Gus Kit writes neither any more.
