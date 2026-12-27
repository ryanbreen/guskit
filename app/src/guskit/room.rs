//! The room bwm's chrome takes, for Gus Kit's first window.
use bwm_look::Look;

/// The logical width and height the bars and a window's frame take from a screen: what an
/// app sizing its first window leaves for them.
pub const fn chrome_room(look: &Look) -> [u32; 2] {
    let frame = 2 * look.border_width as u32;
    [frame, (look.taskbar_height + look.appbar_height + look.title_bar_height) as u32 + frame]
}
