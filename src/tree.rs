// Descend from overhang contacts. Branch centres are continuous grid coordinates;
// their per-layer displacement is bounded by the requested branch angle.
use super::*;
pub(super) fn grow(
    g: &Grid,
    masks: &mut [Vec<u8>],
    c: &Value,
    h: f32,
    clear: usize,
    roof: usize,
    plate: bool,
) {
    let n = |k, d| num(c, k, d);
    let style = c["support_style"].as_str().unwrap_or("default");
    // Scale branch spacing, tip size, trunk size and search radius separately.
    let (pitch, nose, trunk, attraction) = match style {
        "tree_slim" => (1.2, 0.85, 0.85, 2.0),
        "tree_strong" => (0.8, 1.35, 1.4, 1.1),
        "tree_organic" => (1.0, 0.8, 1.0, 1.8),
        _ => (1., 1., 1., 1.5),
    };
    let spacing = (n("tree_support_branch_distance", 5.).clamp(1., 15.) * pitch / g.w).max(3.);
    let run = (n("tree_support_branch_angle", 45.)
        .clamp(0., 65.)
        .to_radians()
        .tan()
        * h
        / g.w)
        .min(0.8);
    let tip = (n("tree_support_tip_diameter", 0.8).clamp(0.3, 5.) * nose / g.w * 0.5)
        .max(if style == "tree_organic" { 1.1 } else { 1.55 });
    let diameter =
        (n("tree_support_branch_diameter", 2.).clamp(0.8, 10.) * trunk / g.w * 0.5).max(tip);
    let growth = n("tree_support_branch_diameter_angle", 5.)
        .clamp(0., 20.)
        .to_radians()
        .tan()
        * h
        / g.w;
    // Hybrid trees keep straight columns under broad, coplanar ceilings.
    let broad = if style == "tree_hybrid" {
        (2.0 / g.w).ceil() as usize
    } else {
        0
    };
    crate::blood::grow(
        &g.frame(),
        masks,
        [spacing, run, tip, diameter, growth, attraction],
        [clear, roof, broad],
    );
    // Remove disconnected branches. Require overlap with a supported lower island.
    crate::blood::prune(&g.frame(), masks, plate);
}

#[test]
fn merge_and_anchor() {
    let g = Grid {
        nx: 50,
        ny: 50,
        w: 0.4,
        origin: Vec2::ZERO,
    };
    let mut masks = vec![vec![0u8; 2500]; 45];
    for m in &mut masks {
        for x in [16, 27] {
            m[25 * 50 + x] = 8;
        }
    }
    grow(
        &g,
        &mut masks,
        &serde_json::json!({"tree_support_branch_distance":"5"}),
        0.2,
        1,
        2,
        true,
    );
    assert!(masks[44].iter().any(|v| v & 16 != 0));
    assert!(masks[0][25 * 50 + 21] & 8 != 0);
    assert!(masks.iter().all(|m| m.iter().any(|v| v & 24 != 0)));
}
