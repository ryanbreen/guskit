//! The pictures of the tools, on a host. With GUSKIT_TOOLS=DIRECTORY each also goes there as a PNG on white paper, to look at.
use gus_tools::{Grasp, Paint, Picture, Piece, Side, LEANS, OPENS, TIPS};

const S: i32 = 2;
const BLUE: [u8; 3] = [40, 110, 220];
const YELLOW: [u8; 3] = [244, 178, 28];

fn all() -> Vec<(String, Picture)> {
    let paint = Paint { color: BLUE, cloth: None };
    let mut pieces: Vec<(String, Piece)> = Vec::new();
    for side in [Side::Below, Side::Right] {
        for grasp in Grasp::ALL { pieces.push((format!("hand-{side:?}-{grasp:?}"), Piece::Hand { grasp, side })); }
        pieces.push((format!("arm-{side:?}"), Piece::Arm { color: [208, 48, 48], side }));
        for open in 0..OPENS.len() { pieces.push((format!("hole-{side:?}-{open}"), Piece::Hole { color: [208, 48, 48], side, open })); }
    }
    for lean in [-LEANS, 0, LEANS] {
        pieces.push((format!("pencil{lean}"), Piece::Pencil { lean, lead: BLUE, lacquer: YELLOW }));
        pieces.push((format!("eraser{lean}"), Piece::Eraser { lean, lacquer: YELLOW }));
        pieces.push((format!("brush{lean}"), Piece::Brush { lean, paint, lacquer: [110, 24, 26] }));
    }
    for tip in [0, TIPS / 2, TIPS] { pieces.push((format!("bucket{tip}"), Piece::Bucket { tip, paint })); }
    pieces.push(("typebar".into(), Piece::Typebar));
    pieces.into_iter().map(|(name, piece)| (name, piece.make(S).picture)).collect()
}

/// Each picture shows something, keeps its colors within their coverage, and lies to the lower right of the place that the
/// tool works at, so that this is never hidden: at most a finger's breadth of it reaches beyond.
#[test]
fn a_tool_lies_to_the_lower_right_of_its_point() {
    let to = std::env::var_os("GUSKIT_TOOLS").map(std::path::PathBuf::from);
    for (name, p) in all() {
        if let Some(to) = &to {
            let mut pixels = p.pixels.clone();
            for px in pixels.chunks_exact_mut(4) { let a = 255 - px[3]; for v in &mut px[..3] { *v = v.saturating_add(a); } px[3] = 255; }
            let image = gus_image::png::Image { width: p.w as u32, height: p.h as u32, pixels };
            std::fs::write(to.join(format!("{name}.png")), gus_image::encode::encode(&image).unwrap()).unwrap();
        }
        assert!(p.w * p.h * 4 <= 1_800_000, "{name} is {} by {}", p.w, p.h);
        let solid: Vec<(i32, i32)> = (0..p.h).flat_map(|y| (0..p.w).map(move |x| (x, y))).filter(|(x, y)| p.pixels[((y * p.w + x) * 4 + 3) as usize] > 200).map(|(x, y)| (x - p.at.0, y - p.at.1)).collect();
        assert!(solid.len() > 2000, "{name} shows {} pixels", solid.len());
        assert!(p.pixels.chunks_exact(4).all(|px| px[..3].iter().all(|v| *v <= px[3])), "{name} is brighter than it covers");
        // Behind the wrist there is no more of an arm than one and a half hands, which are 180 millimeters long.
        let long = solid.iter().map(|p| (p.0 as f32).hypot(p.1 as f32)).fold(0.0, f32::max) / (1.1 * S as f32);
        assert!(!name.starts_with("arm") || long < 1.5 * 180.0 + 35.0, "{name} is {long} millimeters long");
        if name.starts_with("arm") || name.starts_with("hole") { continue; }
        let (left, up): (Vec<_>, Vec<_>) = (solid.iter().filter(|p| p.0 < -46 * S).collect(), solid.iter().filter(|p| p.1 < -112 * S).collect());
        assert!(left.is_empty() && up.is_empty(), "{name} reaches {} and {} pixels too far", left.len(), up.len());
        // Only the fingers of a hand reach above the place, and nothing covers what is to the upper left of it.
        let before = solid.iter().filter(|p| p.0 < -14 * S && p.1 < -14 * S).count();
        assert!(before == 0 || name.starts_with("hand"), "{name} covers {before} pixels before its point");
    }
}
