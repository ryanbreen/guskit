//! What Gus Kit's files are made of: PNG and BMP, Deflate, CRC-32, and SHA-256. It needs no system.
#![no_std]
#[macro_use]
extern crate alloc;

pub mod bmp;
pub mod crc;
pub mod deflate;
pub mod encode;
pub mod inflate;
pub mod png;
pub mod sha256;
pub mod work;
