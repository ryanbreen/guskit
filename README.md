# Gus Kit

Gus Kit is a drawing app for [Breenix](https://github.com/ryanbreen/breenix), the operating
system I've been fooling around with for a decade. It has slime you can pull, lava that
glows, sounds for each of them, and a canvas with no edges. It's written in Rust, with no
outside crates.

Gus Kit is extensively tested by my son, and it passes his eye test. He and I
are its entire global power user community. We hold user group meetings.

![A hand pulls at the slime monster in Gus Kit](docs/images/slime-monster.png)

The Slime Monster, one of the pictures you can start from. The slime moves.

![Twelve pictures to start from, among them a volcano, a rocket, and a robot](docs/images/templates.png)

New from Template, with a page for coloring in at the end.

## What it does

- It draws with a pencil, a brush, lines, rectangles, ovals, polygons, and paint that fills an
  area. [Shapes](docs/guskit-shapes.md)
- Anything can be made of slime, lava, wood, and other things, not only of a color.
  [Textures](docs/guskit-textures.md) · [Pulling slime](docs/guskit-jiggle.md) ·
  [Sounds](docs/guskit-sounds.md)
- You see and hear the tool in your hand: a hand that grabs the slime, a pencil that rubs out,
  a bucket that pours, and a typewriter for text. [The tool in your hand](docs/guskit-tools.md)
- You can make your own slime: choose its colors, how it flows, how squishy it is, and what it
  sounds like, or draw a tile. [Make your own](docs/guskit-own-textures.md)
- What you drew stays a thing that you can pick up, move, and make bigger, and so does text.
  [Selecting](docs/guskit-select.md) · [Text](docs/guskit-text.md)
- Everything you drew is in a tree of layers, with groups, and with who made and changed each.
  [Layers](docs/guskit-layers.md)
- The canvas goes on in every direction, and each drawing has a tab.
  [The canvas](docs/guskit-canvas.md) · [Tabs](docs/guskit-tabs.md)
- A drawing is a `.gus` file. Saving over one keeps the old one, too.
  [Saving](docs/guskit-saving.md) · [The format](docs/guskit-format.md) ·
  [Templates](docs/guskit-templates.md)
- Several of you can draw on one canvas, each on your own computer. The user group is a config
  file with a line for each of you. [Sharing](docs/guskit-sharing.md)

## Build and test

Some parts need no Breenix: the drawings, files, textures, sounds, and the messages of a
shared canvas. Their tests run on a Mac, with nothing but the Rust toolchain that
`rust-toolchain.toml` names:

```sh
cargo test --workspace --release
```

The app itself is in `app/`, and runs on Breenix. Its window and widgets come from
[BreenGL](https://github.com/ryanbreen/breengel), at the commit that Breenix takes, and its
sound and network from Breenix's own library, so it builds from a Breenix checkout that is [set up to
build](https://github.com/ryanbreen/breenix#build-and-boot-arm64), which takes more than the
Rust toolchain, with this repository beside it. Breenix's `guskit` is a link to a checkout of
this one, which `scripts/lanes.py guskit` puts at your branch, commit, or path. Commit first.

```sh
cd ../breenix
scripts/lanes.py guskit ../guskit
userspace/programs/build.sh --arch aarch64 -p guskit
```

`bdev sync-userland guskit` puts it on a running Breenix
([bdev](https://github.com/ryanbreen/breenix/blob/main/tools/bdev/README.md)), and a new
Breenix image has it. The app's own tests run on the Mac, from the same place:

```sh
cargo test --release --manifest-path guskit/app/Cargo.toml --target-dir target/guskit
(cd guskit/app/tests && python3 -m unittest discover -p '*_test.py')
```

`app/Cargo.toml` names the oldest Breenix commit that Gus Kit needs. When a change needs
something new from Breenix, that lands there first. The tests that drive the app on Breenix
itself are in Breenix, in its `gui-apps` suite.

| Path | Contents |
| --- | --- |
| `app/` | The app, and two small programs that test sharing between computers |
| `src/` | The app's own drawings, files, and sounds, as a library that builds without Breenix |
| `libs/libcollab/` | What members of a shared canvas say to each other |
| `libs/gus-image/` | PNG and BMP files |
| `libs/gus-tools/` | The pictures of the tools in your hand |
| `docs/` | How each part works |
| `tests/` | Tests that need no Breenix |

## Contributing

Fork away, and do what you like with it. But it's hard to imagine a world in which I would
accept code contributions. It's just easier to write the code than to find a stopping point
to review and merge it.

I'd love to hear about it if you draw something, or if something breaks. Don't worry about
the format, just [open an issue](https://github.com/ryanbreen/guskit/issues/new). Leave out
the source of other drawing programs, because [the agents aren't allowed to see
it](CLEAN-ROOM.md). Nothing here picks up an issue by itself, and I decide what goes in.

## License

Gus Kit is under MIT OR Apache-2.0, whichever you like ([MIT](LICENSE-MIT),
[Apache-2.0](LICENSE-APACHE)). The [NOTICE](NOTICE) names its fonts, which come with Breenix.

The app links Breenix's libraries. They're under version 2 of the GPL, with [an
exception](https://github.com/ryanbreen/breenix/blob/main/EXCEPTIONS.md) for programs that link
them, so a binary that you give out can stay MIT OR Apache-2.0, too.
