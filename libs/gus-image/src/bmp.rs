//! Reading and writing BMP files of 24 bits per pixel without compression, from Microsoft's description of the format.
use alloc::vec::Vec;

/// The length of BITMAPFILEHEADER, which begins every file.
const FILE_HEADER: usize = 14;
/// The length of BITMAPCOREHEADER, the older of the two headers that may follow.
const CORE_HEADER: usize = 12;
/// The length of BITMAPINFOHEADER. Later headers are longer, and begin with the same fields.
const INFO_HEADER: usize = 40;
const MAX_SIDE: u32 = 16_384;
const MAX_PIXELS: u32 = 16_777_216;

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

/// Reads a BMP file. A size that is refused is refused before any memory is taken for it.
pub fn decode_bmp(data: &[u8]) -> Result<Bmp, BmpError> {
    // The header's own length, at 14, is the last field that every file has.
    let header = long(data, FILE_HEADER)? as usize;
    if !data.starts_with(b"BM") {
        return Err(BmpError::BadSignature);
    }
    if long(data, 2)? as usize > data.len() {
        return Err(BmpError::Truncated);
    }
    let offset = long(data, 10)? as usize;
    if header != CORE_HEADER && header < INFO_HEADER {
        return Err(BmpError::BadHeader);
    }
    if header > data.len() - FILE_HEADER {
        return Err(BmpError::Truncated);
    }
    if offset < FILE_HEADER + header {
        return Err(BmpError::BadHeader);
    }

    let (width, height, planes, bpp, compression) = if header == CORE_HEADER {
        (word(data, 18)?.into(), i32::from(word(data, 20)?), word(data, 22)?, word(data, 24)?, 0)
    } else {
        (long(data, 18)?, long(data, 22)? as i32, word(data, 26)?, word(data, 28)?, long(data, 30)?)
    };
    if planes != 1 || bpp != 24 || compression != 0 {
        return Err(BmpError::Unsupported { bpp, compression });
    }
    if width == 0 || height == 0 {
        return Err(BmpError::BadHeader);
    }
    let top_down = height < 0;
    let height = height.unsigned_abs();
    let stride = stride(width).ok_or(BmpError::SizeOverflow)?;
    let size = stride.checked_mul(height).ok_or(BmpError::SizeOverflow)?;
    if !within_limits(width, height) {
        return Err(BmpError::TooLarge);
    }
    let pixels = data.get(offset..).and_then(|rest| rest.get(..size as usize)).ok_or(BmpError::Truncated)?;

    let row_bytes = width as usize * 3;
    let mut rgb = Vec::with_capacity(row_bytes * height as usize);
    let mut push = |row: &[u8]| rgb.extend(row[..row_bytes].chunks_exact(3).flat_map(|p| [p[2], p[1], p[0]]));
    let rows = pixels.chunks_exact(stride as usize);
    if top_down {
        rows.for_each(&mut push);
    } else {
        rows.rev().for_each(&mut push);
    }
    Ok(Bmp { width, height, rgb })
}

/// Writes top-down RGB rows as a BMP file. The answer is empty when a side is 0, the picture is larger than
/// `decode_bmp` reads, or `rgb_data` is not exactly three bytes for each pixel.
pub fn encode_bmp_24(width: u32, height: u32, rgb_data: &[u8]) -> Vec<u8> {
    if width == 0 || height == 0 || !within_limits(width, height) {
        return Vec::new();
    }
    let row_bytes = width as usize * 3;
    if rgb_data.len() != row_bytes * height as usize {
        return Vec::new();
    }
    let Some(stride) = stride(width) else { return Vec::new() };
    let offset = (FILE_HEADER + INFO_HEADER) as u32;
    let size = stride * height;

    let mut file = Vec::with_capacity((offset + size) as usize);
    file.extend_from_slice(b"BM");
    // The file's size, two reserved words, and where the pixels begin.
    for field in [offset + size, 0, offset] {
        file.extend_from_slice(&field.to_le_bytes());
    }
    // A height above 0 says that the bottom row comes first. One plane, 24 bits: two words in one.
    // Then no compression, the pixels' size, two resolutions, and two counts of colors.
    for field in [INFO_HEADER as u32, width, height, 24 << 16 | 1, 0, size, 0, 0, 0, 0] {
        file.extend_from_slice(&field.to_le_bytes());
    }
    let padding = stride as usize - row_bytes;
    for row in rgb_data.chunks_exact(row_bytes).rev() {
        file.extend(row.chunks_exact(3).flat_map(|p| [p[2], p[1], p[0]]));
        file.extend_from_slice(&[0; 3][..padding]);
    }
    file
}

/// The bytes of a row in the file, with its padding to a multiple of four, if 32 bits hold them.
fn stride(width: u32) -> Option<u32> {
    width.checked_mul(3)?.checked_next_multiple_of(4)
}

fn within_limits(width: u32, height: u32) -> bool {
    width <= MAX_SIDE && height <= MAX_SIDE && width * height <= MAX_PIXELS
}

fn word(data: &[u8], at: usize) -> Result<u16, BmpError> {
    data.get(at..).and_then(|rest| rest.first_chunk()).map(|b| u16::from_le_bytes(*b)).ok_or(BmpError::Truncated)
}

fn long(data: &[u8], at: usize) -> Result<u32, BmpError> {
    data.get(at..).and_then(|rest| rest.first_chunk()).map(|b| u32::from_le_bytes(*b)).ok_or(BmpError::Truncated)
}
