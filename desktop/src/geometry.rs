// Checked calls into blood/split.blood. Only the desktop app splits models.
#[rustfmt::skip]
unsafe extern "C" {
    fn vig_moment(v: *const f32, idx: *const u32, tris: usize, out: *mut f64);
    fn vig_margin(ring: *const f64, n: usize, x: f64, y: f64, limit: f64) -> f64;
    fn vig_rank(v: *const f32, nv: usize, idx: *const u32, tris: usize, x: f32, y: f32, z: f32) -> f32;
    fn vig_spots(rings: *const f64, lens: *const usize, count: usize, work: *mut f64, out: *mut f64, cap: usize) -> usize;
    fn vig_pick(spots: *const f64, n: usize, pins: *const f64, placed: usize, goal: usize, cx: f64, cy: f64, r: f64) -> usize;
    fn vig_sector(x: f64, y: f64, n: usize) -> usize;
    fn vig_smooth(ring: *mut f64, n: usize);
    fn vig_rim(ring: *const f64, m: usize, cx: f64, cy: f64, out: *mut f64, n: usize);
    fn vig_surface(ring: *const f64, rises: *const f64, n: usize, pins: *const f64, np: usize, opt: *const f64, side: usize, verts: *mut f64, tris: *mut u64) -> f64;
    fn vig_front(ring: *const f64, m: usize, x0: f64, step: f64, out: *mut f64, n: usize);
    fn vig_cycle(v: *mut f32, n: usize, by: usize);
    fn vig_spin(v: *mut f32, n: usize, x: f32, y: f32, z: f32, w: f32);
    fn vig_facets(v: *const f32, idx: *const u32, tris: usize, dirs: *mut f32, have: usize, most: usize) -> usize;
    fn vig_station(i: usize, p: *const f64, out: *mut f64) -> i32;
    fn vig_flat_score(p: *const f64) -> f64;
    fn vig_neck_score(p: *const f64) -> f64;
    fn vig_folds(v: *const f32, idx: *const u32, tris: usize, paint: *const u8, p: *const f64, rim: *const f64, scores: *mut f64, rise: *mut f64, n: usize) -> usize;
    fn vig_figure(levels: *const f64, out: *mut usize) -> i32;
    fn vig_valley(front: *const f64, w: f64, votes: *mut usize, depth: *mut f64);
    fn vig_changes(lines: *const Line, n: usize, out: *mut usize);
    fn vig_records(lines: *const Line, n: usize, out: *mut f32);
    fn vig_replay(lines: *const Line, n: usize, z: f32, h: f32, widths: *const f32, out: *mut u8);
    fn vig_props(lines: *const Line, n: usize, z: f32, out: *mut f32) -> usize;
}
use crate::engine::{Layer, Line};
type Point = [f64; 2];
fn check(v: &[[f32; 3]], i: &[u32]) {
    assert!(i.iter().all(|&i| (i as usize) < v.len()));
}
/// Centre of mass of a closed mesh.
pub fn centre(v: &[[f32; 3]], i: &[u32]) -> [f64; 3] {
    check(v, i);
    let mut m = [0.; 4];
    unsafe { vig_moment(v.as_ptr().cast(), i.as_ptr(), i.len() / 3, m.as_mut_ptr()) }
    [0, 1, 2].map(|k| m[k] / (4. * m[3]))
}
/// Smallest distance from `p` to the edges of a convex ring, starting at `limit`.
pub fn margin(ring: &[Point], p: Point, limit: f64) -> f64 {
    unsafe { vig_margin(ring.as_ptr().cast(), ring.len(), p[0], p[1], limit) }
}
/// Estimated support cost when `d` points up. None without a usable foot.
pub fn rank(v: &[[f32; 3]], i: &[u32], d: [f32; 3]) -> Option<f32> {
    check(v, i);
    let r = unsafe { vig_rank(v.as_ptr().cast(), v.len(), i.as_ptr(), i.len() / 3, d[0], d[1], d[2]) };
    (r >= 0.).then_some(r)
}
/// Candidate pin positions with their clearance.
pub fn spots(rings: &[Vec<Point>]) -> Vec<[f64; 3]> {
    let flat = rings.concat();
    let lens: Vec<_> = rings.iter().map(Vec::len).collect();
    let mut work = vec![0.; flat.len() + 1];
    // Each of 31 scan lines yields nine positions per pair of crossings.
    let mut out = vec![[0.; 3]; 31 * 9 * (flat.len() / 2 + 1)];
    let n = unsafe {
        vig_spots(flat.as_ptr().cast(), lens.as_ptr(), lens.len(), work.as_mut_ptr(), out.as_mut_ptr().cast(), out.len())
    };
    out.truncate(n);
    out
}
pub fn pick(spots: &[[f64; 3]], pins: &[Point], goal: usize, c: Point, r: f64) -> Option<usize> {
    (!spots.is_empty()).then(|| unsafe {
        vig_pick(spots.as_ptr().cast(), spots.len(), pins.as_ptr().cast(), pins.len(), goal, c[0], c[1], r)
    })
}
pub fn sector(x: f64, y: f64, n: usize) -> usize {
    assert!(n > 0);
    unsafe { vig_sector(x, y, n) }
}
pub fn smooth(ring: &mut [f64]) {
    unsafe { vig_smooth(ring.as_mut_ptr(), ring.len()) }
}
pub fn rim(ring: &[Point], c: Point, out: &mut [f64]) {
    assert!(!out.is_empty());
    unsafe { vig_rim(ring.as_ptr().cast(), ring.len(), c[0], c[1], out.as_mut_ptr(), out.len()) }
}
/// Curved cutter as vertices and triangles, plus its largest rise.
pub fn surface(rim: &[f64], rise: &[f64], pins: &[Point], opt: [f64; 11], side: usize) -> (Vec<f64>, Vec<u64>, f64) {
    assert!(rim.len() == rise.len() && side > 0);
    let mut v = vec![0.; (side + 1).pow(2) * 6];
    let mut t = vec![0; side * side * 12 + side * 24];
    let peak = unsafe {
        vig_surface(
            rim.as_ptr(), rise.as_ptr(), rim.len(), pins.as_ptr().cast(), pins.len(), opt.as_ptr(), side,
            v.as_mut_ptr(), t.as_mut_ptr(),
        )
    };
    (v, t, peak)
}
/// Lower each front value to the nearest crossing on scan lines from `x0`.
pub fn front(ring: &[Point], x0: f64, step: f64, out: &mut [f64]) {
    unsafe { vig_front(ring.as_ptr().cast(), ring.len(), x0, step, out.as_mut_ptr(), out.len()) }
}
/// Turn the axes so that old axis `by` becomes the first one.
pub fn cycle(v: &mut [[f32; 3]], by: usize) {
    unsafe { vig_cycle(v.as_mut_ptr().cast(), v.len(), by) }
}
pub fn spin(v: &mut [[f32; 3]], [x, y, z, w]: [f32; 4]) {
    unsafe { vig_spin(v.as_mut_ptr().cast(), v.len(), x, y, z, w) }
}
/// Extend `dirs` with the largest hull faces, up to `most` distinct directions.
pub fn facets(v: &[f32], i: &[u32], dirs: &mut Vec<[f32; 3]>, most: usize) {
    assert!(i.iter().all(|&i| (i as usize) < v.len() / 3));
    let have = dirs.len();
    dirs.resize(most.max(have), [0.; 3]);
    let n = unsafe {
        vig_facets(v.as_ptr(), i.as_ptr(), i.len() / 3, dirs.as_mut_ptr().cast(), have, most)
    };
    dirs.truncate(n);
}
/// Shift and height of the 41 cut candidates that leave both pieces thick enough.
/// `p`: target, step, floor, top, first layer, layer, pin depth, gap, last cut.
pub fn stations(p: [f64; 9]) -> Vec<[f64; 2]> {
    (0..=40)
        .filter_map(|i| {
            let mut out = [0.; 2];
            (unsafe { vig_station(i, p.as_ptr(), out.as_mut_ptr()) } == 1).then_some(out)
        })
        .collect()
}
/// Area, hull area, eroded share, overlap, growth, loose parts, shift.
pub fn flat_score(p: [f64; 7]) -> f64 {
    unsafe { vig_flat_score(p.as_ptr()) }
}
/// Area, eroded share, area below, area above, retained share, shift.
pub fn neck_score(p: [f64; 6]) -> f64 {
    unsafe { vig_neck_score(p.as_ptr()) }
}
/// Best fold in each sector around `p` (centre, height, range): how many sectors
/// have one, and how far it lies above the height.
pub fn folds(m: &crate::model::Mesh, p: [f64; 4], rim: &[f64]) -> (usize, Vec<f64>) {
    check(&m.v, &m.i);
    assert!(m.paint.len() == m.i.len() / 3 && !rim.is_empty());
    let (mut scores, mut rise) = (vec![0.; rim.len()], vec![0.; rim.len()]);
    let n = unsafe {
        vig_folds(
            m.v.as_ptr().cast(), m.i.as_ptr(), m.paint.len(), m.paint.as_ptr(), p.as_ptr(),
            rim.as_ptr(), scores.as_mut_ptr(), rise.as_mut_ptr(), rim.len(),
        )
    };
    (n, rise)
}
/// Section heights of the feet, neck, waist, shoulders and hips.
/// A section is height, area, width, middle between the legs, legs seen.
pub fn figure(levels: &[[f64; 5]; 100]) -> Result<[usize; 5], &'static str> {
    let mut out = [0; 5];
    match unsafe { vig_figure(levels.as_ptr().cast(), out.as_mut_ptr()) } {
        0 => Ok(out),
        1 => Err("Chưa thấy hai chân riêng biệt. Đặt tượng đứng, mặt hướng −Y."),
        2 => Err("Chưa thấy vùng cổ hẹp."),
        3 => Err("Chưa xác định được hai vai."),
        _ => Err("Chưa thấy chỗ nối chân với thân."),
    }
}
pub fn valley(front: &[f64; 21], w: f64, votes: &mut [usize; 21], depth: &mut [f64; 21]) {
    unsafe { vig_valley(front.as_ptr(), w, votes.as_mut_ptr(), depth.as_mut_ptr()) }
}
/// Filament changes over the whole print and the slots it uses.
pub fn changes(layers: &[Layer]) -> (usize, [bool; 4]) {
    let mut out = [0; 6];
    for l in layers {
        assert!(l.lines.iter().all(|l| l.slot < 4));
        unsafe { vig_changes(l.lines.as_ptr(), l.lines.len(), out.as_mut_ptr()) }
    }
    (out[0], std::array::from_fn(|i| out[i + 2] > 0))
}
/// Both ends, kind and slot of every line, for the layer view.
pub fn records(lines: &[Line]) -> Vec<[f32; 6]> {
    let mut out = vec![[0.; 6]; lines.len()];
    unsafe { vig_records(lines.as_ptr(), lines.len(), out.as_mut_ptr().cast()) }
    out
}
/// Append 16 bytes per line for the simulation.
pub fn replay(l: &Layer, widths: &[f32; 6], out: &mut Vec<u8>) {
    let at = out.len();
    out.resize(at + l.lines.len() * 16, 0);
    unsafe {
        vig_replay(l.lines.as_ptr(), l.lines.len(), l.z, l.h, widths.as_ptr(), out[at..].as_mut_ptr())
    }
}
/// Append the support lines of a layer as pairs of 3D points.
pub fn props(l: &Layer, out: &mut Vec<f32>) {
    let at = out.len();
    let run = |p: *mut f32| unsafe { vig_props(l.lines.as_ptr(), l.lines.len(), l.z, p) };
    out.resize(at + 6 * run(std::ptr::null_mut()), 0.);
    if out.len() > at {
        run(out[at..].as_mut_ptr());
    }
}

#[test]
fn screen_views() {
    use crate::engine::Kind;
    let line = |x: f32, kind, slot| Line {
        a: glam::Vec2::new(x, 2.005),
        b: glam::Vec2::new(-1., 700.),
        kind,
        slot,
    };
    let l = Layer {
        z: 0.2,
        h: 0.16,
        open: 0,
        lines: vec![line(1., Kind::Outer, 0), line(3., Kind::Contact, 3), line(4., Kind::Fill, 3)],
    };
    assert_eq!(records(&l.lines)[1], [3., 2.005, -1., 700., 5., 3.]);
    let mut raw = vec![7];
    replay(&l, &[0.42, 0.45, 0.5, 0.4, 0.3, 0.35], &mut raw);
    assert_eq!(raw.len(), 1 + 3 * 16);
    let word = |i: usize| u16::from_le_bytes([raw[1 + 2 * i], raw[2 + 2 * i]]);
    // Rounded to hundredths. Values outside 16 bits stop at its ends.
    let expect = [300, 201, 0, u16::MAX, 20, 16, 35, 5 + 8 * 3];
    assert_eq!(std::array::from_fn(|i| word(8 + i)), expect);
    let mut points = vec![];
    props(&l, &mut points);
    assert_eq!(points, [3., 2.005, 0.2, -1., 700., 0.2]);
    assert_eq!(changes(&[l]), (1, [true, false, false, true]));
}
