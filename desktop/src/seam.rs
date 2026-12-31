// A single-valued height field permits straight insertion along the pin axis.
// Detect local constrictions on the main body independently of adjacent limbs.
use super::*;
use manifold3d::CrossSection;
const N: usize = 48;
fn largest(s: &Manifold, z: f64) -> Option<CrossSection> {
    s.slice_to_cross_section(z)
        .decompose()
        .into_iter()
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}
pub(super) fn score(s: &Manifold, z: f64, shift: f64, o: &Options) -> Option<f64> {
    let main = largest(s, z)?;
    let a = main.area();
    if a < (o.diameter + o.gap * 2. + 2.4).powi(2) * o.pins as f64 + o.magnet_area()
        || a / main.hull().area() < 0.63
    {
        return None;
    }
    let core = main.offset(-1.25, JoinType::Round, 2., 12).area() / a;
    if core < 0.46 {
        return None;
    }
    let spread = (a.sqrt() * 0.22).clamp(4., 9.);
    let below = largest(s, z - spread)?;
    let above = largest(s, z + spread)?;
    let retained = above.intersection(&main).area() / a;
    // A recess must continue into the same body, not a nearby ornament.
    if retained < 0.48 {
        return None;
    }
    let p = [a, core, below.area(), above.area(), retained, shift];
    Some(geometry::neck_score(p))
}
pub(super) fn curved(
    m: &Mesh,
    s: &Manifold,
    z: f64,
    seats: &Seats,
    o: &Options,
) -> Option<(Manifold, Manifold, f64)> {
    let pins = &[&seats.pins[..], &seats.magnets].concat();
    let main = largest(s, z)?;
    let b = main.bounds();
    let (l, h) = (b.min(), b.max());
    let [cx, cy] = [(l[0] + h[0]) * 0.5, (l[1] + h[1]) * 0.5];
    let radius = main.area().sqrt() / std::f64::consts::PI.sqrt();
    let range = (radius * 0.19).clamp(1.2, 4.5);
    let mut rim = [0f64; N];
    for ring in main.to_polygons() {
        geometry::rim(&ring, [cx, cy], &mut rim);
    }
    if pins
        .iter()
        .any(|&[x, y]| (x - cx).hypot(y - cy) > rim[geometry::sector(x - cx, y - cy, N)] + 0.2)
    {
        return None;
    }
    for r in &mut rim {
        if *r == 0. {
            *r = radius
        }
    }
    geometry::smooth(&mut rim);
    // Follow concave folds and material boundaries around the circumference.
    let (clear, mut rise) = geometry::folds(m, [cx, cy, z, range], &rim);
    if clear < 3 {
        return None;
    }
    for _ in 0..2 {
        geometry::smooth(&mut rise)
    }
    let (lo, hi) = m.bounds();
    let side = (((hi.x - lo.x).max(hi.y - lo.y) as f64 + 6.) / 1.1)
        .ceil()
        .clamp(24., 160.) as usize;
    let (verts, tris, peak) = geometry::surface(
        &rim,
        &rise,
        pins,
        [
            cx,
            cy,
            z,
            radius,
            o.widest(),
            lo.x as f64,
            lo.y as f64,
            hi.x as f64 - lo.x as f64 + 6.,
            hi.y as f64 - lo.y as f64 + 6.,
            lo.z as f64,
            o.gap,
        ],
        side,
    );
    if peak < 0.12 {
        return None;
    }
    let cutter = Manifold::from_mesh_f64(&verts, 3, &tris).ok()?;
    let (lower, upper) = s.split(&cutter);
    if !connected(&upper) || !connected(&lower) {
        return None;
    }
    Some((upper, lower, peak))
}
