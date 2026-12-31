// Validated slice lengths bound every kernel read and write.
unsafe extern "C" {
    fn vig_overhang(t: *const f32, limit: f32) -> f32;
    fn vig_count(top: f32, first: f32, h: f32) -> usize;
    fn vig_planes(top: f32, first: f32, h: f32, out: *mut f32, count: usize) -> usize;
    fn vig_fit(x: f32, y: f32, r: f32, t: f32, h: f32) -> i32;
    fn vig_spacing(a: *const f32, b: *const f32) -> i32;
    fn vig_purge(vol: f32, multiplier: f32) -> f32;
}
#[allow(dead_code)]
pub fn overhang(t: [[f32; 3]; 3], limit: f32) -> f32 {
    unsafe { vig_overhang(t.as_flattened().as_ptr(), limit) }
}
pub fn count(top: f32, first: f32, h: f32) -> usize {
    unsafe { vig_count(top, first, h) }
}
pub fn planes(top: f32, first: f32, h: f32, count: usize) -> Vec<[f32; 3]> {
    let mut v = vec![[0.; 3]; count];
    let n = unsafe { vig_planes(top, first, h, v.as_mut_ptr().cast(), count) };
    v.truncate(n);
    v
}
pub fn fits(r: [f32; 4], h: f32) -> bool {
    unsafe { vig_fit(r[0], r[1], r[2], r[3], h) == 1 }
}
pub fn separated(a: &[f32; 4], b: &[f32; 4]) -> bool {
    unsafe { vig_spacing(a.as_ptr(), b.as_ptr()) == 1 }
}
pub fn purge(vol: f32, m: f32) -> f32 {
    unsafe { vig_purge(vol, m) }
}
unsafe extern "C" {
    fn vig_stl(b: *const u8, size: usize, out: *mut f32, cap: usize) -> usize;
    fn vig_pose(src: *const f32, dst: *mut f32, n: usize, m: *const f32, shift: *mut f32);
    fn vig_profile(kind: i32, w: f32, h: f32, x: f32, y: f32, path: *mut f32, n: usize) -> f32;
}
pub fn decode(b: &[u8], v: &mut [[f32; 3]]) -> usize {
    unsafe { vig_stl(b.as_ptr(), b.len(), v.as_mut_ptr().cast(), v.len() * 3) }
}
pub fn pose(src: &[[f32; 3]], dst: &mut [[f32; 3]], m: [f32; 9]) -> [f32; 3] {
    assert_eq!(src.len(), dst.len());
    let mut shift = [0.; 3];
    unsafe {
        vig_pose(
            src.as_ptr().cast(),
            dst.as_mut_ptr().cast(),
            src.len(),
            m.as_ptr(),
            shift.as_mut_ptr(),
        )
    }
    shift
}
pub fn profile(k: i32, d: [f32; 2], p: [f32; 2], v: &mut [[f32; 2]]) -> f32 {
    unsafe { vig_profile(k, d[0], d[1], p[0], p[1], v.as_mut_ptr().cast(), v.len()) }
}
#[rustfmt::skip]
unsafe extern "C" {
    fn vig_raster(pts: *const f32, lens: *const usize, paths: usize, ox: f32, oy: f32, w: f32, nx: usize, rows: usize, mask: *mut u8, bit: i32) -> i32;
    fn vig_islands(below: *const u8, cur: *const u8, nx: usize, area: usize, layer: usize, seen: *mut usize, cells: *mut usize, ends: *mut usize) -> usize;
    fn vig_bottom_skin(rows: *const usize, count: usize, area: usize, run: *mut usize, bottom: usize);
    fn vig_bridges(rows: *const usize, count: usize, nx: usize, ny: usize, limit: usize, seen: *mut u8, queue: *mut usize);
    fn vig_project(rows: *const usize, count: usize, o: *const usize, run: *mut usize, target: *mut usize);
    fn vig_widen(rows: *const usize, count: usize, nx: usize, ny: usize, radius: usize, gap: usize, clear: usize, ceiling: *mut usize, seeds: *mut usize);
    fn vig_from_plate(rows: *const usize, count: usize, area: usize, blocked: *mut usize);
    fn vig_landing(rows: *const usize, count: usize, nx: usize, ny: usize, plate: i32, below: usize, layers: usize, first: usize, last: *mut usize);
    fn vig_prune(rows: *const usize, count: usize, nx: usize, area: usize, plate: i32, held: *mut usize, stack: *mut usize);
    fn vig_infill(mask: *const u8, nx: usize, ny: usize, ox: f32, oy: f32, w: f32, vert: i32, gyroid: i32, dense: f32, surface: f32, out: *mut Line) -> usize;
    fn vig_hatch(mask: *const u8, nx: usize, ny: usize, ox: f32, oy: f32, w: f32, vert: i32, contact: i32, first: i32, pitch: usize, lower: usize, out: *mut Line) -> usize;
    fn vig_gyroid(mask: *const u8, area: usize, nx: usize, ox: f32, oy: f32, w: f32, o: *const f32, out: *mut f32) -> usize;
}
// Emitted by the Blood compiler before integer division. Divisors are grid
// sizes and pitches, which the wrappers below reject when they are zero.
#[unsafe(no_mangle)]
extern "C" fn blood_panic_div_zero() -> ! {
    eprintln!("Blood kernel: division by zero");
    std::process::abort()
}
#[derive(Clone, Copy)]
pub struct Frame {
    pub nx: usize,
    pub ny: usize,
    pub origin: [f32; 2],
    pub w: f32,
}
impl Frame {
    pub fn area(&self) -> usize {
        self.nx * self.ny
    }
    fn check(&self, len: usize) {
        assert!(self.nx > 0 && self.ny > 0 && self.w > 0. && len == self.area());
    }
}
/// Exclusive view of every layer mask for the duration of one kernel call.
struct Rows<'a>(Vec<usize>, std::marker::PhantomData<&'a mut [Vec<u8>]>);
fn rows<'a>(f: &Frame, masks: &'a mut [Vec<u8>]) -> Rows<'a> {
    Rows(
        masks
            .iter_mut()
            .map(|m| {
                f.check(m.len());
                m.as_mut_ptr() as usize
            })
            .collect(),
        std::marker::PhantomData,
    )
}
/// Rasterize closed paths (millimetres). Sets `bit` on covered cells.
pub fn raster(f: &Frame, pts: &[[f32; 2]], lens: &[usize], mask: &mut [u8], bit: u8) {
    f.check(mask.len());
    assert_eq!(lens.iter().sum::<usize>(), pts.len());
    let ok = unsafe {
        vig_raster(
            pts.as_ptr().cast(),
            lens.as_ptr(),
            lens.len(),
            f.origin[0],
            f.origin[1],
            f.w,
            f.nx,
            f.ny,
            mask.as_mut_ptr(),
            bit as i32,
        )
    };
    assert_eq!(ok, 1, "Không đủ bộ nhớ để quét tiết diện");
}
/// Islands that start in mid-air, in print order.
pub fn islands(f: &Frame, masks: &[Vec<u8>]) -> Islands {
    let area = f.area();
    let (mut seen, mut cells, mut ends) = (vec![0; area], vec![0; area], vec![0; area]);
    let mut out = Islands { f: *f, at: vec![], ends: vec![], cells: vec![] };
    for i in 1..masks.len() {
        f.check(masks[i - 1].len());
        f.check(masks[i].len());
        let n = unsafe {
            vig_islands(
                masks[i - 1].as_ptr(),
                masks[i].as_ptr(),
                f.nx,
                area,
                i,
                seen.as_mut_ptr(),
                cells.as_mut_ptr(),
                ends.as_mut_ptr(),
            )
        };
        let base = out.cells.len();
        out.at.resize(out.at.len() + n, i);
        out.ends.extend(ends[..n].iter().map(|e| e + base));
        out.cells.extend_from_slice(&cells[..ends[..n].last().copied().unwrap_or(0)]);
    }
    out
}
pub fn bottom_skin(f: &Frame, masks: &mut [Vec<u8>], layers: usize) {
    let (n, r) = (masks.len(), rows(f, masks));
    let mut run = vec![0; f.area()];
    unsafe { vig_bottom_skin(r.0.as_ptr(), n, f.area(), run.as_mut_ptr(), layers) }
}
pub struct Projection {
    pub top: usize,
    pub support: bool,
    pub gap: usize,
    pub enforce: usize,
    pub critical: bool,
    pub reach: usize,
    pub clear: usize,
    pub roof: usize,
    pub skip_small: bool,
}
/// Flag short closed ceilings that print without support. `limit` 0 clears the flags.
pub fn bridges(f: &Frame, masks: &mut [Vec<u8>], limit: usize) {
    let (n, r) = (masks.len(), rows(f, masks));
    let (mut seen, mut queue) = (vec![0; f.area()], vec![0; f.area()]);
    unsafe {
        vig_bridges(
            r.0.as_ptr(),
            n,
            f.nx,
            f.ny,
            limit,
            seen.as_mut_ptr(),
            queue.as_mut_ptr(),
        )
    }
}
pub fn project(f: &Frame, masks: &mut [Vec<u8>], p: &Projection) {
    let (n, r) = (masks.len(), rows(f, masks));
    let (mut run, mut target) = (vec![0; f.area()], vec![0; f.area()]);
    let o = [
        f.nx,
        f.ny,
        p.top,
        p.support as usize,
        p.gap,
        p.enforce,
        p.critical as usize,
        p.reach,
        p.clear,
        p.roof,
        p.skip_small as usize,
    ];
    unsafe {
        vig_project(
            r.0.as_ptr(),
            n,
            o.as_ptr(),
            run.as_mut_ptr(),
            target.as_mut_ptr(),
        )
    }
}
pub fn widen(f: &Frame, masks: &mut [Vec<u8>], radius: usize, gap: usize, clear: usize) {
    let (n, r) = (masks.len(), rows(f, masks));
    let (mut a, mut b) = (vec![0; f.area()], vec![0; f.area()]);
    unsafe {
        vig_widen(
            r.0.as_ptr(),
            n,
            f.nx,
            f.ny,
            radius,
            gap,
            clear,
            a.as_mut_ptr(),
            b.as_mut_ptr(),
        )
    }
}
pub fn from_plate(f: &Frame, masks: &mut [Vec<u8>]) {
    let (n, r) = (masks.len(), rows(f, masks));
    let mut blocked = vec![0; f.area()];
    unsafe { vig_from_plate(r.0.as_ptr(), n, f.area(), blocked.as_mut_ptr()) }
}
pub fn landing(
    f: &Frame,
    masks: &mut [Vec<u8>],
    plate: bool,
    below: usize,
    layers: usize,
    first: usize,
) {
    let (n, r) = (masks.len(), rows(f, masks));
    let mut last = vec![0; f.area()];
    unsafe {
        vig_landing(
            r.0.as_ptr(),
            n,
            f.nx,
            f.ny,
            plate as i32,
            below,
            layers,
            first,
            last.as_mut_ptr(),
        )
    }
}
pub fn prune(f: &Frame, masks: &mut [Vec<u8>], plate: bool) {
    let (n, r) = (masks.len(), rows(f, masks));
    let (mut held, mut stack) = (vec![0; f.area()], vec![0; f.area()]);
    unsafe {
        vig_prune(
            r.0.as_ptr(),
            n,
            f.nx,
            f.area(),
            plate as i32,
            held.as_mut_ptr(),
            stack.as_mut_ptr(),
        )
    }
}
// A run needs at least one cell, so one record per cell is always enough.
pub fn infill(
    f: &Frame,
    mask: &[u8],
    vert: bool,
    gyroid: bool,
    dense: f32,
    surface: f32,
) -> Vec<Line> {
    f.check(mask.len());
    let mut out = Vec::<Line>::with_capacity(f.area());
    let n = unsafe {
        vig_infill(
            mask.as_ptr(),
            f.nx,
            f.ny,
            f.origin[0],
            f.origin[1],
            f.w,
            vert as i32,
            gyroid as i32,
            dense,
            surface,
            out.as_mut_ptr(),
        )
    };
    unsafe { out.set_len(n) };
    out
}
pub fn hatch(
    f: &Frame,
    mask: &[u8],
    vert: bool,
    contact: bool,
    first: bool,
    pitch: usize,
    lower: usize,
) -> Vec<Line> {
    f.check(mask.len());
    assert!(pitch > 0 && lower > 0);
    let mut out = Vec::<Line>::with_capacity(f.area());
    let n = unsafe {
        vig_hatch(
            mask.as_ptr(),
            f.nx,
            f.ny,
            f.origin[0],
            f.origin[1],
            f.w,
            vert as i32,
            contact as i32,
            first as i32,
            pitch,
            lower,
            out.as_mut_ptr(),
        )
    };
    unsafe { out.set_len(n) };
    out
}
/// `wave` is sin/cos of the pattern angle, sin/cos of the Z phase, frequency.
pub fn gyroid(f: &Frame, mask: &[u8], wave: [f32; 5]) -> Vec<[f32; 4]> {
    f.check(mask.len());
    // A cell has four edges, so at most two segments.
    let cells = mask.iter().filter(|&&m| m & 6 == 2).count();
    let mut out = vec![[0.; 4]; cells * 2];
    let n = unsafe {
        vig_gyroid(
            mask.as_ptr(),
            f.area(),
            f.nx,
            f.origin[0],
            f.origin[1],
            f.w,
            wave.as_ptr(),
            out.as_mut_ptr().cast(),
        )
    };
    out.truncate(n);
    out
}

#[rustfmt::skip]
unsafe extern "C" {
    fn vig_stitch(work: *mut usize, n: usize, size: usize, points: *mut i64, lens: *mut usize, result: *mut usize);
    fn vig_chain(work: *mut usize, n: usize, size: usize, points: *mut i64, lens: *mut usize) -> usize;
    fn vig_grow(rows: *const usize, levels: usize, nx: usize, ny: usize, p: *const f32, o: *const usize);
}
/// Micrometre points, split by the lengths in the second field.
pub struct Paths(Vec<[i64; 2]>, Vec<usize>);
impl Paths {
    pub fn iter(&self) -> impl Iterator<Item = &[[i64; 2]]> {
        let mut at = 0;
        self.1.iter().map(move |&n| {
            at += n;
            &self.0[at - n..at]
        })
    }
}
fn links(edges: impl ExactSizeIterator<Item = [i64; 4]>) -> (Vec<usize>, usize, usize) {
    let n = edges.len();
    let size = (4 * n).next_power_of_two();
    let mut work = vec![0usize; 30 * n + size];
    for (w, e) in work.chunks_exact_mut(4).zip(edges) {
        w.copy_from_slice(&e.map(|v| v as usize));
    }
    (work, n, size)
}
/// Join unordered segments into closed loops. Also counts the open ones.
pub fn stitch(edges: impl ExactSizeIterator<Item = [i64; 4]>) -> (Paths, usize) {
    let (mut work, n, size) = links(edges);
    if n == 0 {
        return (Paths(vec![], vec![]), 0);
    }
    let mut pts = vec![[0; 2]; 2 * n + 1];
    let mut lens = vec![0; 2 * n];
    let mut res = [0; 2];
    unsafe {
        vig_stitch(work.as_mut_ptr(), n, size, pts.as_mut_ptr().cast(), lens.as_mut_ptr(), res.as_mut_ptr())
    }
    lens.truncate(res[0]);
    (Paths(pts, lens), res[1])
}
/// Join unordered segments into the longest open polylines.
pub fn chain(edges: impl ExactSizeIterator<Item = [i64; 4]>) -> Paths {
    let (mut work, n, size) = links(edges);
    if n == 0 {
        return Paths(vec![], vec![]);
    }
    let mut pts = vec![[0; 2]; 2 * n];
    let mut lens = vec![0; n];
    let count =
        unsafe { vig_chain(work.as_mut_ptr(), n, size, pts.as_mut_ptr().cast(), lens.as_mut_ptr()) };
    lens.truncate(count);
    Paths(pts, lens)
}
/// `p`: spacing, step, tip, diameter, growth, attraction.
/// `o`: clearance, roof layers, broad ceiling radius (0 keeps branches only).
pub fn grow(f: &Frame, masks: &mut [Vec<u8>], p: [f32; 6], o: [usize; 3]) {
    // A cell of at least three beads keeps the routing grid inside its table.
    assert!(p[0] >= 3. && p.iter().all(|v| v.is_finite()) && f.area() < i32::MAX as usize);
    let (n, r) = (masks.len(), rows(f, masks));
    unsafe { vig_grow(r.0.as_ptr(), n, f.nx, f.ny, p.as_ptr(), o.as_ptr()) }
}

#[rustfmt::skip]
unsafe extern "C" {
    fn vig_moves(lines: *const Line, count: usize, p: *const f32, s: *mut f32, out: *mut u8) -> usize;
    fn vig_weigh(lines: *const Line, count: usize, h: f32, widths: *const f32, slots: *const f32, purge: *const f32, t: *mut f32);
}
/// Append the G-code for one run of lines. See vig_moves for the parameters.
#[allow(dead_code)]
pub fn moves(lines: &[Line], p: &[f32; 39], state: &mut [f32; 4], out: &mut Vec<u8>) {
    check_slots(lines);
    let at = out.len();
    out.resize(at + lines.len() * 400, 0);
    let n = unsafe {
        vig_moves(lines.as_ptr(), lines.len(), p.as_ptr(), state.as_mut_ptr(), out[at..].as_mut_ptr())
    };
    out.truncate(at + n);
}
#[allow(dead_code)]
pub fn weigh(
    lines: &[Line],
    h: f32,
    widths: &[f32; 6],
    slots: &[[f32; 3]; 4],
    purge: &[[f32; 4]; 4],
    totals: &mut [f32; 4],
) {
    check_slots(lines);
    unsafe {
        vig_weigh(
            lines.as_ptr(),
            lines.len(),
            h,
            widths.as_ptr(),
            slots.as_ptr().cast(),
            purge.as_ptr().cast(),
            totals.as_mut_ptr(),
        )
    }
}
fn check_slots(lines: &[Line]) {
    assert!(lines.iter().all(|l| l.slot < 4));
}
#[allow(dead_code)]
pub fn md5(data: &[u8]) -> [u8; 16] {
    unsafe extern "C" {
        fn vig_md5(data: *const u8, n: usize, table: *const u32, out: *mut u32);
    }
    let table: [u32; 64] =
        std::array::from_fn(|i| (((i + 1) as f64).sin().abs() * 4294967296.) as u32);
    let mut out = [0u32; 4];
    unsafe { vig_md5(data.as_ptr(), data.len(), table.as_ptr(), out.as_mut_ptr()) }
    let mut bytes = [0; 16];
    for (b, v) in bytes.chunks_exact_mut(4).zip(out) {
        b.copy_from_slice(&v.to_le_bytes());
    }
    bytes
}

// Kernels in blood/plan.blood and blood/shape.blood. Lines cross the border as they
// are, so their layout is part of the contract.
use crate::engine::{Layer, Line};
const _: () = assert!(size_of::<Line>() == 20 && std::mem::offset_of!(Line, kind) == 16);
const _: () = assert!(std::mem::offset_of!(Line, slot) == 17);
#[rustfmt::skip]
unsafe extern "C" {
    fn vig_levels(v: *const f32, idx: *const u32, tris: usize, planes: *const f32, count: usize, ends: *mut usize, ids: *mut u32, most: usize) -> usize;
    fn vig_slice(v: *const f32, idx: *const u32, paint: *const u8, ids: *const u32, n: usize, z: f32, edges: *mut i64, slots: *mut u8) -> usize;
    fn vig_colour(rows: *const usize, planes: *const f32, count: usize, nx: usize, ny: usize, v: *const f32, idx: *const u32, paint: *const u8, tris: usize, ox: f32, oy: f32, w: f32);
    fn vig_footprint(v: *const f32, idx: *const u32, paint: *const u8, from: usize, to: usize, slot: i32, out: *mut f32) -> i32;
    fn vig_walls(pts: *const i64, lens: *const usize, kinds: *const u8, rings: usize, edges: *const i64, slots: *const u8, n: usize, step: f32, cell: f32, out: *mut Line) -> usize;
    fn vig_border(mask: *const u8, nx: usize, ny: usize, ox: f32, oy: f32, w: f32, bit: i32, side: i32, edges: *mut i64, list: *mut usize) -> usize;
    fn vig_unmark(mask: *mut u8, list: *const usize, n: usize, bit: i32, side: i32);
    fn vig_mark(rows: *const usize, at: *const usize, ends: *const usize, n: usize, cells: *const usize, on: i32);
    fn vig_posts(rows: *const usize, at: *const usize, ends: *const usize, n: usize, cells: *const usize, nx: usize, area: usize, gap: usize, plate: i32, out: *mut usize) -> usize;
    fn vig_raise(rows: *const usize, posts: *const usize, n: usize, roof: usize);
    fn vig_anchor(rows: *const usize, at: *const usize, ends: *const usize, n: usize, cells: *const usize, nx: usize, ny: usize, ox: f32, oy: f32, w: f32, gap: usize, roof: usize, clear: usize, first: usize);
    fn vig_floating(at: *const usize, ends: *const usize, n: usize, cells: *const usize, nx: usize, ny: usize, ox: f32, oy: f32, w: f32, gap: usize, layers: *const usize, count: usize, out: *mut usize) -> usize;
    fn vig_finish(layers: *const usize, count: usize, slots: *const usize, boxes: *const f32, nb: usize, infill: i32, sum: *mut f32);
    fn vig_inside(lines: *const Line, n: usize, used: *mut u8) -> i32;
    fn vig_extent(lines: *const Line, n: usize, out: *mut f32);
    fn vig_length(lines: *const Line, n: usize) -> f32;
    fn vig_usage(lines: *const Line, n: usize, h: f32, speeds: *const f32, widths: *const f32, sum: *mut f32);
    fn vig_sim(lines: *const Line, n: usize, p: *const f32, s: *mut f32, out: *mut u8) -> usize;
    fn vig_bounds(v: *const f32, n: usize, out: *mut f32);
    fn vig_sound(v: *const f32, nv: usize, idx: *const u32, ni: usize) -> i32;
    fn vig_shift(v: *mut f32, n: usize, x: f32, y: f32, z: f32);
    fn vig_place(src: *const f32, dst: *mut f32, n: usize, m: *const f32);
    fn vig_rebase(idx: *mut u32, n: usize, base: u32);
    fn vig_weld(v: *const f32, idx: *const u32, n: usize, ids: *mut u32, keep: *mut u32) -> usize;
    fn vig_crust(v: *const f32, idx: *const u32, tris: usize, nx: usize, ny: usize, nz: usize, reach: f64, grow: f64, field: *mut f32, near: *mut u32);
    fn vig_tets(field: *const f32, nx: usize, ny: usize, nz: usize, out: *mut f32, cap: usize) -> usize;
    fn vig_region(v: *const f32, nv: usize, idx: *const u32, tris: usize, paint: *const u8, seed: usize, reach: f64, limit: f64, mark: *mut u8) -> usize;
    fn vig_necks(v: *const f32, idx: *const u32, tris: usize, paint: *const u8, nx: usize, ny: usize, nz: usize, volume: f64, thin: f64, need: f64, out: *mut f64, cap: usize) -> usize;
    fn vig_cells(v: *const f32, nv: usize, idx: *const u32, tris: usize, nx: usize, ny: usize, nz: usize, ids: *mut u32) -> usize;
    fn vig_links(ids: *const u32, nx: usize, ny: usize, nz: usize, n: usize, rest: *mut f64, near: *mut u32);
    fn vig_spread(rest: *const f64, near: *const u32, n: usize, dist: *mut f64);
    fn vig_turns(rest: *const f64, near: *const u32, hold: *const u8, n: usize, x: *const f64, q: *mut f64, from: usize, to: usize);
    fn vig_places(rest: *const f64, near: *const u32, hold: *const u8, n: usize, x: *mut f64, q: *const f64, rounds: usize) -> f64;
    fn vig_lean(rest: *const f64, near: *const u32, grip: *const u32, id: usize, cells: *const u32, count: usize, n: usize, x: *const f64, at: *const f64, to: *const f64, q: *mut f64);
    fn vig_carry(v: *const f32, n: usize, ids: *const u32, nx: usize, ny: usize, nz: usize, rest: *const f64, x: *const f64, q: *const f64, out: *mut f32);
    fn vig_lab(rgb: *const f32, n: usize, out: *mut f32);
    fn vig_sample(uv: *const f32, n: usize, image: *const u8, w: usize, h: usize, wu: usize, wv: usize, out: *mut f32);
    fn vig_refine(src: *const f32, n: usize, most: f64, out: *mut f32, source: *mut u32, cap: usize) -> usize;
    fn vig_palette(lab: *const f32, area: *const f32, n: usize, most: usize, bias: f64, pal: *mut f32, label: *mut u8) -> usize;
    fn vig_calm(v: *const f32, nv: usize, idx: *const u32, tris: usize, lab: *const f32, pal: *const f32, colours: usize, pull: f64, least: f64, label: *mut u8);
    fn vig_mend(v: *const f32, nv: usize, tris: *mut u32, n: usize, source: *mut u32, eps: f64, out: *mut usize, area: *mut f64) -> usize;
}
/// Triangles that passed the index check, with an optional slot per face.
pub struct Faces<'a> {
    v: &'a [[f32; 3]],
    i: &'a [u32],
    paint: &'a [u8],
}
impl<'a> Faces<'a> {
    pub fn new(v: &'a [[f32; 3]], i: &'a [u32], paint: &'a [u8]) -> Self {
        assert!(sound(v, i) && (paint.is_empty() || paint.len() == i.len() / 3));
        Self { v, i, paint }
    }
    fn colours(&self) -> *const u8 {
        if self.paint.is_empty() { std::ptr::null() } else { self.paint.as_ptr() }
    }
    /// Triangles crossing each layer, as one list and the end of every layer in it.
    pub fn levels(&self, planes: &[[f32; 3]], most: usize) -> Option<(Vec<u32>, Vec<usize>)> {
        let mut ends = vec![0; planes.len()];
        let mut run = |ids: *mut u32| unsafe {
            vig_levels(
                self.v.as_ptr().cast(), self.i.as_ptr(), self.i.len() / 3,
                planes.as_ptr().cast(), planes.len(), ends.as_mut_ptr(), ids, most,
            )
        };
        let hits = run(std::ptr::null_mut());
        if hits >= most {
            return None;
        }
        let mut ids = vec![0; hits + 1];
        run(ids.as_mut_ptr());
        ids.truncate(hits);
        Some((ids, ends))
    }
    /// Segments in micrometres and their slots where the listed triangles meet z.
    pub fn slice(&self, ids: &[u32], z: f32) -> (Vec<[i64; 4]>, Vec<u8>) {
        assert!(ids.iter().all(|&t| (t as usize) < self.i.len() / 3));
        let (mut edges, mut slots) = (vec![[0; 4]; ids.len()], vec![0; ids.len()]);
        let n = unsafe {
            vig_slice(
                self.v.as_ptr().cast(), self.i.as_ptr(), self.colours(), ids.as_ptr(), ids.len(), z,
                edges.as_mut_ptr().cast(), slots.as_mut_ptr(),
            )
        };
        edges.truncate(n);
        slots.truncate(n);
        (edges, slots)
    }
    pub fn colour(&self, f: &Frame, masks: &mut [Vec<u8>], planes: &[[f32; 3]]) {
        assert!(!planes.is_empty() && planes.len() == masks.len() && !self.paint.is_empty());
        let r = rows(f, masks);
        unsafe {
            vig_colour(
                r.0.as_ptr(), planes.as_ptr().cast(), planes.len(), f.nx, f.ny,
                self.v.as_ptr().cast(), self.i.as_ptr(), self.paint.as_ptr(), self.paint.len(),
                f.origin[0], f.origin[1], f.w,
            )
        }
    }
    /// XY bounds of some faces, if all of them use this slot, or none
    /// of them slot 0 when `slot` is 4 or more.
    pub fn footprint(&self, faces: std::ops::Range<usize>, slot: u8) -> Option<[f32; 4]> {
        assert!(faces.end <= self.paint.len());
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let ok = unsafe {
            vig_footprint(
                self.v.as_ptr().cast(), self.i.as_ptr(), self.paint.as_ptr(), faces.start, faces.end,
                slot as i32, b.as_mut_ptr(),
            )
        };
        (ok == 1).then_some(b)
    }
}
/// Closed rings in micrometres, each with the line kind it becomes.
#[derive(Default)]
pub struct Rings {
    pts: Vec<[i64; 2]>,
    lens: Vec<usize>,
    kinds: Vec<u8>,
}
impl Rings {
    pub fn push(&mut self, ring: impl Iterator<Item = [i64; 2]>, kind: crate::engine::Kind) {
        let at = self.pts.len();
        self.pts.extend(ring);
        self.lens.push(self.pts.len() - at);
        self.kinds.push(kind as u8);
    }
    /// Without segments every side is one line. Otherwise sides are split into
    /// steps that take the slot of the nearest segment.
    pub fn lines(&self, edges: &[[i64; 4]], slots: &[u8], step: f32, cell: f32) -> Vec<Line> {
        assert!(edges.len() == slots.len() && step > 0. && cell > 0. && slots.iter().all(|&s| s < 4));
        let run = |out: *mut Line| unsafe {
            vig_walls(
                self.pts.as_ptr().cast(), self.lens.as_ptr(), self.kinds.as_ptr(), self.lens.len(),
                edges.as_ptr().cast(), slots.as_ptr(), edges.len(), step, cell, out,
            )
        };
        let size = run(std::ptr::null_mut());
        let mut out = Vec::with_capacity(size + 1);
        let n = run(out.as_mut_ptr());
        assert!(n <= size);
        unsafe { out.set_len(n) };
        out
    }
}
/// Outline of the cells with `bit`: edges in micrometres and the border cells.
/// `side`: 0 all of them, 1 upper contact only, 2 lower contact only.
pub fn border(f: &Frame, mask: &[u8], bit: u8, side: i32) -> (Vec<[i64; 4]>, Vec<usize>) {
    f.check(mask.len());
    let run = |edges: *mut i64, list: *mut usize| unsafe {
        vig_border(
            mask.as_ptr(), f.nx, f.ny, f.origin[0], f.origin[1], f.w, bit as i32, side, edges, list,
        )
    };
    let n = run(std::ptr::null_mut(), std::ptr::null_mut());
    if n == 0 {
        return (vec![], vec![]);
    }
    let (mut edges, mut list) = (vec![[0; 4]; n], vec![0; n]);
    let cells = run(edges.as_mut_ptr().cast(), list.as_mut_ptr());
    list.truncate(cells);
    (edges, list)
}
/// Clear `bit` on the listed cells, or everywhere on that side without a list.
pub fn unmark(mask: &mut [u8], list: Option<&[usize]>, bit: u8, side: i32) {
    let (p, n) = list.map_or((std::ptr::null(), mask.len()), |l| (l.as_ptr(), l.len()));
    assert!(list.is_none_or(|l| l.iter().all(|&j| j < mask.len())));
    unsafe { vig_unmark(mask.as_mut_ptr(), p, n, bit as i32, side) }
}
/// Cells where the model starts in mid-air, grouped by layer and island.
pub struct Islands {
    f: Frame,
    at: Vec<usize>,
    ends: Vec<usize>,
    cells: Vec<usize>,
}
/// Vertical load paths found by [`Islands::posts`].
pub struct Posts(Vec<[usize; 3]>);
impl Islands {
    fn rows<'a>(&self, masks: &'a mut [Vec<u8>]) -> Rows<'a> {
        assert!(self.at.last().is_none_or(|&i| i < masks.len()));
        rows(&self.f, masks)
    }
    pub fn mark(&self, masks: &mut [Vec<u8>], on: bool) {
        let r = self.rows(masks);
        unsafe {
            vig_mark(
                r.0.as_ptr(), self.at.as_ptr(), self.ends.as_ptr(), self.at.len(), self.cells.as_ptr(),
                on as i32,
            )
        }
    }
    pub fn posts(&self, masks: &mut [Vec<u8>], gap: usize, plate: bool) -> Posts {
        let r = self.rows(masks);
        let mut out = vec![[0; 3]; self.cells.len() * 5];
        let n = unsafe {
            vig_posts(
                r.0.as_ptr(), self.at.as_ptr(), self.ends.as_ptr(), self.at.len(), self.cells.as_ptr(),
                self.f.nx, self.f.area(), gap, plate as i32, out.as_mut_ptr().cast(),
            )
        };
        out.truncate(n);
        Posts(out)
    }
    pub fn raise(&self, masks: &mut [Vec<u8>], posts: &Posts, roof: usize) {
        let r = self.rows(masks);
        unsafe { vig_raise(r.0.as_ptr(), posts.0.as_ptr().cast(), posts.0.len(), roof) }
    }
    pub fn anchor(&self, masks: &mut [Vec<u8>], gap: usize, roof: usize, clear: usize, first: usize) {
        let (r, f) = (self.rows(masks), &self.f);
        unsafe {
            vig_anchor(
                r.0.as_ptr(), self.at.as_ptr(), self.ends.as_ptr(), self.at.len(), self.cells.as_ptr(),
                f.nx, f.ny, f.origin[0], f.origin[1], f.w, gap, roof, clear, first,
            )
        }
    }
    /// Layers, counted from one, whose printed lines start without support.
    pub fn floating(&self, layers: &mut [Layer], gap: usize) -> Vec<usize> {
        let (t, f) = (table(layers), &self.f);
        let mut out = vec![0; self.at.len()];
        let n = unsafe {
            vig_floating(
                self.at.as_ptr(), self.ends.as_ptr(), self.at.len(), self.cells.as_ptr(), f.nx, f.ny,
                f.origin[0], f.origin[1], f.w, gap, t.as_ptr().cast(), t.len(), out.as_mut_ptr(),
            )
        };
        out.truncate(n);
        out
    }
}
fn table(layers: &mut [Layer]) -> Vec<[usize; 2]> {
    layers.iter_mut().map(|l| [l.lines.as_mut_ptr() as usize, l.lines.len()]).collect()
}
/// Assign filaments and sort for printing. Returns total and support length.
/// `boxes`: x0, y0, x1, y1 and slot of objects printed in one filament.
pub fn finish(layers: &mut [Layer], slots: [u8; 6], boxes: &[[f32; 5]], infill_first: bool) -> [f32; 2] {
    let (t, slots) = (table(layers), slots.map(usize::from));
    let mut sum = [0.; 2];
    unsafe {
        vig_finish(
            t.as_ptr().cast(), t.len(), slots.as_ptr(), boxes.as_ptr().cast(), boxes.len(),
            infill_first as i32, sum.as_mut_ptr(),
        )
    }
    sum
}
/// Marks the slots in use. Err(true) if a line leaves the bed, Err(false) for a bad slot.
pub fn inside(lines: &[Line], used: &mut [bool; 4]) -> Result<(), bool> {
    match unsafe { vig_inside(lines.as_ptr(), lines.len(), used.as_mut_ptr().cast()) } {
        0 => Ok(()),
        n => Err(n == 1),
    }
}
/// Lowest and highest X and Y, within the given start values.
pub fn extent(lines: &[Line], mut b: [f32; 4]) -> [f32; 4] {
    unsafe { vig_extent(lines.as_ptr(), lines.len(), b.as_mut_ptr()) }
    b
}
pub fn length(lines: &[Line]) -> f32 {
    unsafe { vig_length(lines.as_ptr(), lines.len()) }
}
/// Adds seconds of extrusion, then millimetres of filament per slot.
#[allow(dead_code)]
pub fn usage(lines: &[Line], h: f32, speeds: &[f32; 6], widths: &[f32; 6], sum: &mut [f32; 5]) {
    check_slots(lines);
    unsafe {
        vig_usage(lines.as_ptr(), lines.len(), h, speeds.as_ptr(), widths.as_ptr(), sum.as_mut_ptr())
    }
}
/// Append simulation G-code. See vig_sim for the parameters.
pub fn simulate(lines: &[Line], p: &[f32; 23], state: &mut [f32; 4], out: &mut Vec<u8>) {
    check_slots(lines);
    let at = out.len();
    out.resize(at + lines.len() * 240, 0);
    let n = unsafe {
        vig_sim(lines.as_ptr(), lines.len(), p.as_ptr(), state.as_mut_ptr(), out[at..].as_mut_ptr())
    };
    out.truncate(at + n);
}
pub fn bounds(v: &[[f32; 3]]) -> [[f32; 3]; 2] {
    let mut b = [[f32::MAX; 3], [f32::MIN; 3]];
    unsafe { vig_bounds(v.as_ptr().cast(), v.len(), b.as_mut_ptr().cast()) }
    b
}
/// Every index is in range and every coordinate finite and below ten kilometres.
pub fn sound(v: &[[f32; 3]], i: &[u32]) -> bool {
    unsafe { vig_sound(v.as_ptr().cast(), v.len(), i.as_ptr(), i.len()) == 1 }
}
pub fn shift(v: &mut [[f32; 3]], [x, y, z]: [f32; 3]) {
    unsafe { vig_shift(v.as_mut_ptr().cast(), v.len(), x, y, z) }
}
/// Append `src` moved by three matrix columns and a translation.
pub fn place(src: &[[f32; 3]], m: [f32; 12], out: &mut Vec<[f32; 3]>) {
    let at = out.len();
    out.resize(at + src.len(), [0.; 3]);
    unsafe { vig_place(src.as_ptr().cast(), out[at..].as_mut_ptr().cast(), src.len(), m.as_ptr()) }
}
/// Append indices that count from `base`.
pub fn rebase(src: &[u32], base: u32, out: &mut Vec<u32>) {
    let at = out.len();
    out.extend_from_slice(src);
    unsafe { vig_rebase(out[at..].as_mut_ptr(), src.len(), base) }
}
/// Share coincident vertices: new index per corner, and an old index per new vertex.
pub fn weld(v: &[[f32; 3]], i: &[u32]) -> (Vec<u32>, Vec<u32>) {
    assert!(i.iter().all(|&k| (k as usize) < v.len()));
    let (mut ids, mut keep) = (vec![0; i.len()], vec![0; i.len()]);
    let n = unsafe {
        vig_weld(v.as_ptr().cast(), i.as_ptr(), i.len(), ids.as_mut_ptr(), keep.as_mut_ptr())
    };
    keep.truncate(n);
    (ids, keep)
}

/// What was wrong with a mesh and what closing it took.
#[allow(dead_code)]
#[derive(Default, Clone, Copy, Debug)]
pub struct Mended {
    /// Edges with one face, and with more than two.
    pub open: usize,
    pub crowded: usize,
    /// Faces without area, and faces lying twice in one place.
    pub flat: usize,
    pub double: usize,
    pub joined: usize,
    pub turned: usize,
    pub holes: usize,
    pub added: usize,
    pub shells: usize,
    pub inverted: usize,
    /// Share of the final surface that was made up to close holes.
    pub invented: f64,
}
/// Close and orient a mesh with shared vertices. Returns its faces and, for each,
/// the face it came from (a neighbour for new ones). Every edge ends up balanced.
pub fn mend(v: &[[f32; 3]], i: &[u32], eps: f64) -> (Vec<u32>, Vec<u32>, Mended) {
    assert!(i.len() % 3 == 0 && i.iter().all(|&k| (k as usize) < v.len()));
    let n = i.len() / 3;
    let mut tris = vec![0; n * 12];
    tris[..n * 3].copy_from_slice(i);
    let mut source: Vec<u32> = (0..n as u32 * 4).collect();
    let (mut o, mut area) = ([0; 10], [0.; 2]);
    let m = unsafe {
        vig_mend(
            v.as_ptr().cast(), v.len(), tris.as_mut_ptr(), n, source.as_mut_ptr(), eps,
            o.as_mut_ptr(), area.as_mut_ptr(),
        )
    };
    tris.truncate(m * 3);
    source.truncate(m);
    let [open, crowded, flat, double, joined, turned, holes, added, shells, inverted] = o;
    let invented = if area[1] > 0. { area[0] / area[1] } else { 0. };
    (tris, source, Mended { open, crowded, flat, double, joined, turned, holes, added, shells, inverted, invented })
}

/// Room the grid needs around the model, in steps.
pub const CLEAR: f32 = REACH as f32 + 3.;
const REACH: f64 = 2.5;
/// Half the thickness an open sheet ends up with, in steps.
pub const GROW: f32 = 0.6;
/// The solid a small ball cannot enter from outside, on a grid of unit steps.
/// Returns loose triangles, and the source face nearest to each.
pub fn crust(v: &[[f32; 3]], i: &[u32], [nx, ny, nz]: [usize; 3]) -> (Vec<[f32; 3]>, Vec<Option<u32>>) {
    let all = nx * ny * nz;
    assert!(i.iter().all(|&k| (k as usize) < v.len()) && nx.min(ny).min(nz) > 8 && all < 1 << 27);
    let room = [nx, ny, nz].map(|n| n as f32 - CLEAR + 0.01);
    assert!(v.iter().all(|p| (0..3).all(|k| p[k] >= CLEAR - 0.01 && p[k] <= room[k])));
    let (mut field, mut near) = (vec![0f32; all], vec![0u32; all]);
    unsafe {
        vig_crust(
            v.as_ptr().cast(), i.as_ptr(), i.len() / 3, nx, ny, nz, REACH, GROW as f64,
            field.as_mut_ptr(), near.as_mut_ptr(),
        );
        let n = vig_tets(field.as_ptr(), nx, ny, nz, std::ptr::null_mut(), 0);
        let mut out = vec![[0f32; 3]; n];
        vig_tets(field.as_ptr(), nx, ny, nz, out.as_mut_ptr().cast(), n);
        let faces = out
            .chunks_exact(3)
            .map(|t| {
                let [x, y, z] = [0, 1, 2].map(|k| ((t[0][k] + t[1][k] + t[2][k]) / 3.).round() as usize);
                Some(near[(z * ny + y) * nx + x]).filter(|&f| f != u32::MAX)
            })
            .collect();
        (out, faces)
    }
}

fn faces(v: &[[f32; 3]], i: &[u32]) {
    assert!(i.len() % 3 == 0 && i.iter().all(|&k| (k as usize) < v.len()));
}
/// Faces reached from `seed` within its colour. `fold` is the sharpest turn to
/// cross, in degrees, measured over `reach` to either side; None ignores folds.
pub fn region(v: &[[f32; 3]], i: &[u32], paint: &[u8], seed: usize, reach: f64, fold: Option<f64>) -> Vec<u32> {
    faces(v, i);
    assert!(paint.len() == i.len() / 3 && seed < paint.len());
    let limit = fold.map_or(-2., |a| a.to_radians().cos());
    let mut mark = vec![0u8; paint.len()];
    unsafe {
        vig_region(
            v.as_ptr().cast(), v.len(), i.as_ptr(), paint.len(), paint.as_ptr(), seed, reach, limit,
            mark.as_mut_ptr(),
        )
    };
    (0..mark.len() as u32).filter(|&f| mark[f as usize] == 1).collect()
}
/// A place where a small flat cut frees a large part.
#[derive(Clone, Copy, Debug)]
pub struct Neck {
    /// Middle of the cut, and the unit direction of the freed part.
    pub at: [f64; 3],
    pub way: [f64; 3],
    pub area: f64,
    /// How much larger the freed part is than the cut.
    pub score: f64,
}
/// Necks of a closed mesh, best first. `step` is the grid size, `volume` and `area`
/// the smallest part and cut worth making, all in the units of the mesh.
pub fn necks(v: &[[f32; 3]], i: &[u32], paint: &[u8], step: f64, [volume, area, need]: [f64; 3], most: usize) -> Vec<Neck> {
    faces(v, i);
    assert!(step > 0. && need > 0. && (paint.is_empty() || paint.len() == i.len() / 3));
    if i.is_empty() || most == 0 {
        return vec![];
    }
    const RIM: f64 = 4.;
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in v {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] as f64);
            hi[k] = hi[k].max(p[k] as f64);
        }
    }
    let [nx, ny, nz] = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / step + 2. * RIM).ceil() as usize);
    assert!(nx.saturating_mul(ny).saturating_mul(nz) < 1 << 27);
    let grid: Vec<[f32; 3]> =
        v.iter().map(|p| [0, 1, 2].map(|k| ((p[k] as f64 - lo[k]) / step + RIM) as f32)).collect();
    let plain = vec![0; if paint.is_empty() { i.len() / 3 } else { 0 }];
    let paint = if paint.is_empty() { &plain } else { paint };
    let mut out = vec![[0f64; 8]; most];
    let n = unsafe {
        vig_necks(
            grid.as_ptr().cast(), i.as_ptr(), i.len() / 3, paint.as_ptr(), nx, ny, nz,
            volume / step.powi(3), area / step.powi(2), need, out.as_mut_ptr().cast(), most,
        )
    };
    out[..n]
        .iter()
        .map(|c| Neck {
            at: [0, 1, 2].map(|k| (c[k] - RIM) * step + lo[k]),
            way: [c[3], c[4], c[5]],
            area: c[6] * step * step,
            score: c[7],
        })
        .collect()
}
/// Cells of a coarse grid in and on a mesh, joined to their neighbours. All places
/// are in grid steps.
pub struct Cells {
    size: [usize; 3],
    ids: Vec<u32>,
    /// Up to 26 neighbours of each cell; the cell count marks an empty place.
    near: Vec<u32>,
    pub rest: Vec<[f64; 3]>,
}
/// Where the cells are now, and how they are turned (x y z w).
#[derive(Clone)]
pub struct Bent {
    pub x: Vec<[f64; 3]>,
    pub q: Vec<[f64; 4]>,
}
impl Cells {
    /// `v` in grid steps, at least 4 steps inside the grid.
    pub fn new(v: &[[f32; 3]], i: &[u32], size: [usize; 3]) -> Self {
        faces(v, i);
        let [nx, ny, nz] = size;
        assert!(v.iter().all(|p| (0..3).all(|k| p[k] >= 3. && p[k] <= size[k] as f32 - 3.)));
        assert!(nx * ny * nz < 1 << 27);
        let mut ids = vec![0u32; nx * ny * nz];
        let n = unsafe { vig_cells(v.as_ptr().cast(), v.len(), i.as_ptr(), i.len() / 3, nx, ny, nz, ids.as_mut_ptr()) };
        let mut rest = vec![[0.; 3]; n];
        let mut near = vec![0u32; n * 26];
        unsafe { vig_links(ids.as_ptr(), nx, ny, nz, n, rest.as_mut_ptr().cast(), near.as_mut_ptr()) };
        Self { size, ids, near, rest }
    }
    pub fn len(&self) -> usize {
        self.rest.len()
    }
    pub fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.near[i * 26..][..26].iter().map(|&j| j as usize).filter(|&j| j < self.len())
    }
    /// Join two cells that do not touch, if both have a place left.
    pub fn join(&mut self, a: usize, b: usize) -> bool {
        let n = self.len() as u32;
        let free = |i: usize| self.near[i * 26..][..26].iter().position(|&j| j == n).map(|k| i * 26 + k);
        let (Some(p), Some(q)) = (free(a), free(b)) else { return false };
        (self.near[p], self.near[q]) = (b as u32, a as u32);
        true
    }
    /// Way through the cells from the nearest seed; infinite where none leads.
    pub fn spread(&self, seeds: &[usize]) -> Vec<f64> {
        let mut dist = vec![f64::INFINITY; self.len()];
        seeds.iter().for_each(|&i| dist[i] = 0.);
        unsafe { vig_spread(self.rest.as_ptr().cast(), self.near.as_ptr(), self.len(), dist.as_mut_ptr()) };
        dist
    }
    /// One round: turn every free cell to fit its neighbours, then move them all.
    /// Returns the largest move.
    pub fn relax(&self, now: &mut Bent, hold: &[u8], rounds: usize) -> f64 {
        let n = self.len();
        assert!([now.x.len(), now.q.len(), hold.len()].iter().all(|&l| l == n));
        let (rest, near) = (self.rest.as_ptr().cast(), self.near.as_ptr());
        unsafe {
            vig_turns(rest, near, hold.as_ptr(), n, now.x.as_ptr().cast(), now.q.as_mut_ptr().cast(), 0, n);
            vig_places(rest, near, hold.as_ptr(), n, now.x.as_mut_ptr().cast(), now.q.as_ptr().cast(), rounds)
        }
    }
    /// Turn `q` of a stiff lump that is held at one point, so that it best meets the
    /// cells around it. `grip` is `id` for exactly the cells of the lump.
    pub fn lean(&self, now: &Bent, grip: &[u32], id: u32, lump: &[u32], [at, to]: [[f64; 3]; 2], q: &mut [f64; 4]) {
        let n = self.len();
        assert!(grip.len() == n && now.x.len() == n && lump.iter().all(|&i| (i as usize) < n));
        unsafe {
            vig_lean(
                self.rest.as_ptr().cast(), self.near.as_ptr(), grip.as_ptr(), id as usize, lump.as_ptr(), lump.len(), n,
                now.x.as_ptr().cast(), at.as_ptr(), to.as_ptr(), q.as_mut_ptr(),
            )
        }
    }
    /// Carry points of the mesh along with the cells.
    pub fn carry(&self, now: &Bent, v: &[[f32; 3]], out: &mut [[f32; 3]]) {
        assert!(v.len() == out.len() && now.x.len() == self.len() && now.q.len() == self.len());
        let [nx, ny, nz] = self.size;
        unsafe {
            vig_carry(
                v.as_ptr().cast(), v.len(), self.ids.as_ptr(), nx, ny, nz, self.rest.as_ptr().cast(),
                now.x.as_ptr().cast(), now.q.as_ptr().cast(), out.as_mut_ptr().cast(),
            )
        }
    }
}
/// Linear RGB to OKLab.
pub fn lab(rgb: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut out = vec![[0.; 3]; rgb.len()];
    unsafe { vig_lab(rgb.as_ptr().cast(), rgb.len(), out.as_mut_ptr().cast()) }
    out
}
/// Mean linear colour of the texture under each face. Wrap: 0 repeat, 1 clamp, 2 mirror.
pub fn sample(uv: &[[f32; 6]], image: &[u8], [w, h]: [usize; 2], wrap: [usize; 2]) -> Vec<[f32; 3]> {
    assert!(w > 0 && h > 0 && image.len() == w * h * 3);
    let mut out = vec![[0.; 3]; uv.len()];
    unsafe { vig_sample(uv.as_ptr().cast(), uv.len(), image.as_ptr(), w, h, wrap[0], wrap[1], out.as_mut_ptr().cast()) }
    out
}
/// Position and texture coordinate of the three corners of a face.
pub type Corners = [[f32; 5]; 3];
/// Cut faces until no edge is longer than `most`, or None if that takes more than `cap`.
pub fn refine(src: &[Corners], most: f64, cap: usize) -> Option<(Vec<Corners>, Vec<u32>)> {
    unsafe {
        let n = vig_refine(src.as_ptr().cast(), src.len(), most, std::ptr::null_mut(), std::ptr::null_mut(), 0);
        if n > cap {
            return None;
        }
        let (mut out, mut from) = (vec![[[0.; 5]; 3]; n], vec![0; n]);
        vig_refine(src.as_ptr().cast(), src.len(), most, out.as_mut_ptr().cast(), from.as_mut_ptr(), n);
        Some((out, from))
    }
}
/// Up to four colours for the faces of a mesh, and which one each face gets.
/// Patches smaller than `least` disappear.
pub fn palette(v: &[[f32; 3]], i: &[u32], lab: &[[f32; 3]], least: f64) -> Vec<u8> {
    // Shading baked into a texture changes lightness far more than hue. Of the values
    // tried on a hand-sorted figurine these agreed best, 91% against 81% at 0.6.
    let (light, bias) = (0.3, 0.3);
    let lab: Vec<_> = lab.iter().map(|c| [c[0] * light, c[1], c[2]]).collect();
    faces(v, i);
    assert!(lab.len() == i.len() / 3);
    let at = |k: u32| glam::Vec3::from(v[k as usize]);
    let area: Vec<f32> = i.chunks_exact(3).map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length()).collect();
    let (mut pal, mut label) = ([[0f32; 3]; 4], vec![0u8; lab.len()]);
    unsafe {
        let n = vig_palette(lab.as_ptr().cast(), area.as_ptr(), lab.len(), 4, bias, pal.as_mut_ptr().cast(), label.as_mut_ptr());
        vig_calm(
            v.as_ptr().cast(), v.len(), i.as_ptr(), lab.len(), lab.as_ptr().cast(), pal.as_ptr().cast(), n, 0.02, least,
            label.as_mut_ptr(),
        );
    }
    label
}
