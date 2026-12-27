//! What of Gus Kit runs without a window and without Breenix: the drawing with its shapes and textures, the files
//! that hold one, and the sounds. The program in `app/` compiles the same sources.
#![allow(dead_code)] // The program uses what is not used here.
extern crate alloc;

#[path = "../app/src/guskit/canvas.rs"]
pub mod canvas;
pub use canvas::Canvas;
#[path = "../app/src/guskit/files.rs"]
pub mod files;
#[path = "../app/src/guskit/scene.rs"]
pub mod scene;
#[path = "../app/src/guskit/sounds/synth.rs"]
pub mod synth;
