# Layers in Gus Kit

Everything that you draw is a layer: each stroke, shape, and text. **View, Layers** (Command L) opens a panel at the right with all of
them, the topmost first and the paper last. The panel stays as you left it the next time. A window that is too narrow for it and a
drawing beside it keeps it closed, and the status line says so.

![The layers of a house and a tree that two people drew](images/layers.png)

## A row

A row has a small picture of the layer, its name, an eye, and a lock. The name says what the layer is, such as "Slime circle", or "Unicorn goo circle" for a texture
of your own, until you give it another one. Below it is the avatar of whoever made the layer and, when somebody else has changed it since, of whoever did last,
with the time of the last change. The pointer over an avatar shows who it is.

Many strokes in a row by one person are one row, "12 strokes", which the arrow at its left opens.

| To | Do |
|---|---|
| Choose a layer | Click its row, or the thing on the drawing with [Select](guskit-select.md). Each chooses it in both places |
| Choose more | Shift and a click takes all rows up to that one, and Control and a click one more, or one less |
| Move a layer up or down | Drag its row. A blue line shows where it lands |
| Put it into a group | Drop it on the group, which lights up. A closed group opens after a moment, for a place in it |
| Take it out | Drag it past the group. Under the last row of a group, further to the left means outside |
| Group what is chosen | Command G, or the button Group. With nothing chosen the new group is empty |
| Move all of a group on the drawing | Choose its row, and drag anything in it with [Select](guskit-select.md). What is locked stays |
| Take a group away and keep what is in it | Command Shift G, or the button Ungroup |
| Hide a layer or a group, or show it | Click its eye |
| Lock it, so that nobody changes it by accident | Click its lock |
| Give it a name | Double-click the row, or press Return, and type. A name for a row of many strokes makes a group of them |
| Remove what is chosen | Delete or Backspace, or the button Delete. What is locked stays, and so does what the filter below hides |

Near the upper or the lower edge the list goes on by itself while you drag. Each of these is one step of Undo, however many rows it is for.

While a group is chosen, what you draw goes into it, and its row says "Drawing in here".

**The eye is part of the drawing.** Everybody in a session sees what is hidden disappear, Undo brings it back, and an exported picture is
without it. The eraser, Fill, and Select don't touch what is hidden or locked, and a fill ends at what is locked, also where that has the same color. What is locked can't be removed either, until somebody
clicks the lock again. Anybody can. Its row can still be dragged, hidden, and named.

## Whose work it is

Below the title are the avatars of the user group and of everybody who is named in this drawing. A click on one shows that person's work
alone, in the list and on the drawing, and a click on more of them shows the work of all those. Four buttons say what counts:

| | |
|---|---|
| **Made** | What one of them drew |
| **Changed** | What one of them changed after it was drawn |
| **Touched** | Both |
| **Not touched** | What none of them made or changed |

A sign on the drawing says so for as long as this lasts, such as "Only what Sam touched", and its button **Show All** ends it. This is your own view. It changes neither the
drawing, a file, nor an exported picture, and nobody else sees it. What it hides is safe from Fill, the eraser, Select, and Delete, and a
row that was chosen is not chosen any more once the filter hides it. When you begin
to draw something that it would hide, it ends by itself.

A long stroke of the eraser goes on with what it began on, also when "Not touched" would hide that from then on.

A change is anything that is done to a layer: another place, size, or color, a fill, something erased, a texture that somebody changed for the whole drawing, a name, the eye, the lock, or another place in the
tree. Only the rows that somebody moved count as changed, not those that they went past, and what you draw into a chosen group is not changed by that.

Gus Kit knows who somebody is by the name that they joined a session with. Whoever draws alone has the name that the user group's file has
beside `localhost` ([Sharing](guskit-sharing.md)). Without one, and for what was drawn before Gus Kit kept names, it says "unknown". The names go into
the drawing's `.gus` file, and never into an exported PNG.

## Together

Everybody in a session has the same tree, in the order in which the host takes what they do. When two people drag the same row, it
ends where the later one put it. What somebody draws into a group that another one removes at that moment stays on the drawing. A group that is removed takes what is in
it along, and Undo brings all of that back.

## How it works

`guskit/tree.rs` is the tree. The drawing keeps its things in one list, from the lowest to the topmost, as before there were groups. A group is
a thing that paints nothing and lies right over what is in it, and each thing knows its group. So the order in which a drawing is painted is that of
the list, and a drawing from before looks the same. All that is done to rows is one operation, `DrawOp::Rows`, with the
numbers of the rows. One that names a row which is gone leaves that out, and one that would put a group into itself does nothing.

A drawing with more than 20,000 things makes the lowest that shows a part of the paper. That names nobody as having changed anything.
What is hidden is never made a part of it, because the paper has no eye. What lies over something hidden stays too, for otherwise it would
lie under that once it shows again. So with something hidden a drawing can have up to twice as many, or twice the memory. What
would go beyond that is refused as a whole, whether a stroke, a long text, or an Undo, and the status line says to show or delete what is
hidden. A text that finds no room stays in hand. In a session the host decides before anything is in the log, so whatever somebody saw there
stays, and a guest whose text came too late has it in hand again.

`guskit/rows.rs` says which lines the list has, and `guskit/layers.rs` draws the panel. The graphics card has the pictures of 64 rows on one
surface. A frame spends at most about 3 ms on making new ones, and none while a hand draws. They show slime, lava, and [textures of one's own](guskit-own-textures.md) at rest.

Names in a file or a session come from outside. One has at most 64 bytes, and characters that would break a line or turn the direction of
the writing are replaced.

## Measured

With 5,000 strokes, on Breenix in QEMU with a window of 1,148 by 639, with a move of the pointer every 8 ms or so. The numbers are the time from the
pointer's event to its frame: the median of a run, and the slowest of 100 frames. The first two are the medians of four pairs of runs, with the panel closed and open in turn:

| | Panel closed | Panel open |
|---|---|---|
| A stroke of the brush | 1.0 ms, 3.5 ms | 1.1 ms, 4.2 ms |
| Moving a thing | 2.1 ms, 4.2 ms | 2.0 ms, 9.6 ms |
| The wheel over the list | | 7.4 ms, 10 ms |
| The list's scroll bar | | 8.4 ms, 13 ms |
| A dragged row at the edge, while the list goes on | | 8.1 ms, 12 ms |

With the panel open the slow frames are those of the press and of the release, two or three in a run, which draw the panel too. They took at most
15 ms for a move and 16 ms for a stroke. The frames between them take as long as without the panel. At 60 pictures a second a frame has 16.7 ms.
