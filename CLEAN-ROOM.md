# Where the code comes from

Every line of Gus Kit was written by AI agents, from the ground up, in the
[Breenix](https://github.com/ryanbreen/breenix) repository until December 2026, and here
since. The history came along.

## The rule

No agent that works on Gus Kit reads the source of another drawing program, GUI toolkit, sound
library, JSON library, operating system, or C library. Published standards, papers, and formats are
fine, and so is running another program to see what it does.

## What was traced

Before the move, the code from before November 27, 2026 was traced, line by line, to the
commit that brought it, and from there to the log of the session that wrote it.

- For nearly all of it there is a log. Those sessions read our own repository, plan, and
  rulings, and no other drawing program's source. One of them read parts of Rust's standard
  library, which is MIT OR Apache-2.0.
- The code for pictures, in `libs/gus-image`, was written from the standards: RFC 1950 and RFC
  1951, the PNG specification, FIPS 180-4, and Microsoft's description of BMP. Other
  decoders were used only to check its results.
- The sessions of February 2026, when Gus Kit began, are gone. All that is left is the request
  that started them: "All of this needs to be written from the ground up, no external
  dependencies." It says what was wanted, not what was read. No session was found for the
  plan of October 15, 2026, either.

## What was written again

A piece that has no log, or that follows an old and well-known method too closely to tell, was
taken out and written again. One agent took out whole functions, and left a list of what each
has to do, who calls it, and which tests it has to pass. Another, which had not seen the old
text or its history, wrote them from that list, our documents, and the tests:

- the color picker's mapping, in `app/src/guskit/node.rs`: the hue at a column of the bar
  (`hue_at`), the saturation and the value at a pixel of the square (`sv_at`), and the color
  that the three make (`hsv_to_rgb`), whose rounding follows the formula in the picker's test,
  in `app/tests/guskit_paint.rs`;
- the line one pixel wide, in `app/src/guskit/shape.rs` (`trace`): at each step, the pixel
  nearest to the true line, by a division; and
- the circle one pixel wide, in the same file (`round`): the edge of the disc that the fill
  makes, row by row, by a square root.

The tests are the same as before, and the saved pictures among them still match. Side by side
with the program from before, on one shared drawing, the lines are the same, pixel for pixel. A
circle one pixel wide is not always: some of its pixels are one farther out, because it now
follows the edge of the filled disc everywhere. Older drawings and older copies work with it
as they did.

From February, these stay: a crate's name, the bones of its manifest, some braces, the byte
that begins each message between the members of a session (0xBC), and the numbers of the first
seven tools (0 to 6). The two last are values of our own format, and a session with an older
copy depends on them. The old text is still in the history.
