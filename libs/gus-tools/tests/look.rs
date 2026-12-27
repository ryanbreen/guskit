//! The pictures of the tools, on a host. With GUSKIT_TOOLS=DIRECTORY each also goes there as a PNG on white paper, to look at.
use gus_tools::{Grasp, Paint, Picture, Piece, Side, LEANS, SWINGS, TIPS};

const S: i32 = 2;
const BLUE: [u8; 3] = [40, 110, 220];
const YELLOW: [u8; 3] = [244, 178, 28];

fn all() -> Vec<(String, Picture)> {
    let paint = Paint { color: BLUE, cloth: None };
    let mut pieces: Vec<(String, Piece)> = Vec::new();
    for side in [Side::Below, Side::Right] {
        for grasp in Grasp::ALL { pieces.push((format!("hand-{side:?}-{grasp:?}"), Piece::Hand { grasp, side })); }
        pieces.push((format!("cuff-{side:?}"), Piece::Cuff { color: [208, 48, 48], side }));
        pieces.push((format!("cloth-{side:?}"), Piece::Cloth { color: [208, 48, 48], side }));
    }
    for lean in [-LEANS, 0, LEANS] {
        pieces.push((format!("pencil{lean}"), Piece::Pencil { lean, lead: BLUE, lacquer: YELLOW }));
        pieces.push((format!("eraser{lean}"), Piece::Eraser { lean, lacquer: YELLOW }));
        pieces.push((format!("brush{lean}"), Piece::Brush { lean, paint, lacquer: [110, 24, 26] }));
    }
    for tip in [0, TIPS / 2, TIPS] { pieces.push((format!("bucket{tip}"), Piece::Bucket { tip, paint })); }
    for swing in 0..=SWINGS { pieces.push((format!("typebar{swing}"), Piece::Typebar { swing })); }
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
        if name.starts_with("cuff") || name.starts_with("cloth") { continue; }
        let (left, up): (Vec<_>, Vec<_>) = (solid.iter().filter(|p| p.0 < -46 * S).collect(), solid.iter().filter(|p| p.1 < -112 * S).collect());
        assert!(left.is_empty() && up.is_empty(), "{name} reaches {} and {} pixels too far", left.len(), up.len());
        // Only the fingers of a hand reach above the place, and nothing covers what is to the upper left of it.
        let before = solid.iter().filter(|p| p.0 < -14 * S && p.1 < -14 * S).count();
        assert!(before == 0 || name.starts_with("hand"), "{name} covers {before} pixels before its point");
    }
}
