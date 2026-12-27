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

## What is written again

A piece that has no log, or that follows an old and well-known method too closely to
tell, is written again by an agent that has not seen the old one. That is still going on, and
this section says so until it is done. From February, only a crate's name, the bones of its
manifest, and some braces stay.
