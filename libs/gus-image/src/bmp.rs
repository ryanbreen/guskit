use alloc::vec::Vec;

/// A decoded BMP with top-down, straight RGB rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bmp {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmpError {
    Truncated,
    BadSignature,
    BadHeader,
    Unsupported { bpp: u16, compression: u32 },
    TooLarge,
    SizeOverflow,
}
