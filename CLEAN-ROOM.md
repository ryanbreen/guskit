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
  nearest to the true line, by a division;
- the circle one pixel wide, in the same file (`round`): at each column of an eighth of it, the
  row nearest to the true circle, by a square root; and
- the reading and the writing of BMP files, in `libs/gus-image/src/bmp.rs` (`decode_bmp` and
  `encode_bmp_24`), from Microsoft's description of the format. A second reader,
  `decode_bmp_24`, had no caller, and did not come back.

The tests that were there still pass, and the saved pictures among them still match. The first
new circle followed the edge of the filled disc, which put some pixels one farther out, so an
eraser saved in an older drawing, or sent by an older copy, could take all of one circle and not
of the other. It was written once more, again without a look at the old text. The old program was
then run beside the new one: every circle with a radius up to 4,096 pixels, and a few up to 20
million, has the same pixels, and so does every line to a point at most 62 pixels away on each
axis. A test holds two small circles to the pixels that they always had.

The old BMP reader was run beside the new one too, over 924 good files and 4,000 damaged ones: each
gives the same pixels, or the same error. Of the good ones, the reader opens those with 24 bits
for each pixel and no compression, as before, and refuses the other depths.

With that, no piece is left that waits to be written again.

From February, these stay: a crate's name, the bones of its manifest, some braces, the byte
that begins each message between the members of a session (0xBC), and the numbers of the first
seven tools (0 to 6). The two last are values of our own format, and a session with an older
copy depends on them. The old text is still in the history.
