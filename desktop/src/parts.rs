#[path = "seam.rs"]
mod seam;
#[path = "magnet.rs"]
pub mod magnet;
use magnet::Seats;
use crate::{geometry, model::Mesh};
use anyhow::{Result, bail, ensure};
use manifold3d::{JoinType, Manifold, MeshGL, MeshGLOptions};
use serde_json::{Value, json};

#[derive(serde::Deserialize, Clone)]
pub struct Options {
    axis: usize,
    count: usize,
    pins: usize,
    diameter: f64,
    depth: f64,
    gap: f64,
    hex: bool,
    bias: f64,
    #[serde(default)]
    natural: bool,
    /// Magnets per joint, their diameter and thickness, and the extra bore width.
    #[serde(default)]
    magnets: usize,
    #[serde(default = "common_magnet")]
    magnet: [f64; 2],
    #[serde(default)]
    fit: f64,
    /// Most pieces when splitting at necks.
    #[serde(default = "common_most")]
    most: usize,
}
fn common_most() -> usize {
    6
}
fn common_magnet() -> [f64; 2] {
    [6., 3.]
}
pub struct Assembly {
    pub pieces: Vec<Mesh>,
    pub report: Value,
}
const COLOR: u32 = 0x70000000;
pub(crate) fn solid(m: &Mesh) -> Result<Manifold> {
    let ids: Vec<_> = m.paint.iter().map(|&c| COLOR + c as u32).collect();
    let input = MeshGL::new_with_options(
        m.v.as_flattened(),
        3,
        &m.i,
        MeshGLOptions::new().face_id(&ids),
    )?;
    let s = Manifold::from_meshgl(&input)
        .or_else(|_| Manifold::from_meshgl(&input.merge(0.0001)))
        .map_err(|_| {
            anyhow::anyhow!("Lưới của mẫu bị hở. Bấm Vá lưới trong tab Vật thể rồi thử lại.")
        })?;
    ensure!(
        s.volume() > 0.001,
        "Không xác định được khối kín có thể tích dương."
    );
    Ok(s)
}
/// New faces, such as an added shape, take the first AMS slot.
pub(crate) fn output(s: &Manifold, m: &Mesh, axis: usize) -> Result<Mesh> {
    export(s, m, axis, |_, _| 0)
}
/// Cut faces, pins and pockets take the colour that covers most of the piece, so
/// a single-colour piece stays single-colour.
fn piece(s: &Manifold, m: &Mesh, axis: usize) -> Result<Mesh> {
    export(s, m, axis, |known, v| {
        let mut area = [0f32; 4];
        for (slot, t) in known.iter().zip(v.chunks_exact(3)) {
            if let Some(slot) = slot {
                let [a, b, c] = [0, 1, 2].map(|k| glam::Vec3::from(t[k]));
                area[*slot as usize] += (b - a).cross(c - a).length();
            }
        }
        (0..4u8).rev().max_by(|a, b| area[*a as usize].total_cmp(&area[*b as usize])).unwrap()
    })
}
fn export(
    s: &Manifold,
    m: &Mesh,
    axis: usize,
    fresh: impl Fn(&[Option<u8>], &[[f32; 3]]) -> u8,
) -> Result<Mesh> {
    s.status()?;
    ensure!(
        !s.is_empty() && s.volume() > 0.001,
        "Mặt cắt tạo ra mảnh rỗng."
    );
    let raw = s.to_meshgl();
    let mut v: Vec<[f32; 3]> = raw
        .vert_properties()
        .chunks_exact(3)
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    geometry::cycle(&mut v, (5 - axis) % 3);
    let i = raw.tri_verts();
    let mut known: Vec<_> = raw
        .face_id()
        .iter()
        .map(|id| id.checked_sub(COLOR).filter(|x| *x < 4).map(|x| x as u8))
        .collect();
    known.resize(i.len() / 3, None);
    let corners: Vec<_> = i.iter().map(|&k| v[k as usize]).collect();
    let fresh = fresh(&known, &corners);
    let paint = known.into_iter().map(|slot| slot.unwrap_or(fresh)).collect();
    Ok(Mesh {
        v,
        i,
        paint,
        custom: true,
        palette: m.palette,
        transform: None,
    })
}
fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

// Intersect inset sections throughout the socket. Scan with even/odd parity so
// cavities remain excluded. Verify the entire envelope with a solid difference.
fn ranking(body: &Manifold, z: f64, shift: f64, o: &Options) -> Option<f64> {
    let face = body.slice_to_cross_section(z);
    let area = face.area();
    // Reject cuts through separated limbs or a pleated shell. The footprint
    // above the cut must survive erosion by the socket and its side wall.
    if area < (o.pins as f64 * (o.diameter + 2. * o.gap + 2.4).powi(2) + o.magnet_area()) * 0.76
        || face.decompose().len() != 1
    {
        return None;
    }
    let hull = face.hull().area().max(area);
    let core = face.offset(-1.25, JoinType::Round, 2., 16).area() / area;
    let compact = area / hull;
    let top = body.slice_to_cross_section(z + o.reach() + 1.);
    let overlap = face.intersection(&top).area() / area;
    let growth = top
        .difference(&face.offset(o.reach(), JoinType::Round, 2., 16))
        .area()
        / area;
    if core < 0.42 || compact < 0.55 {
        return None;
    }
    let loose = top.decompose().len().saturating_sub(1) as f64;
    Some(geometry::flat_score([area, hull, core, overlap, growth, loose, shift]))
}
// `r` is the radius to keep inside solid material, `under` and `end` how far
// that must hold below and above the face.
fn seats(
    s: &Manifold,
    top: &Manifold,
    z: f64,
    [r, under, end]: [f64; 3],
    count: usize,
    taken: &[[f64; 2]],
    apart: f64,
) -> Vec<[f64; 2]> {
    if count == 0 {
        return vec![];
    }
    let mut section = s.slice_to_cross_section(z - under);
    for dz in [0., end / 3., end * 0.66, end] {
        section = section.intersection(&top.slice_to_cross_section(z + dz.max(0.001)));
        if section.is_empty() {
            return vec![];
        }
    }
    let rings = section.offset(-r, JoinType::Round, 2., 32).to_polygons();
    if rings.is_empty() {
        return vec![];
    }
    let mut candidates = geometry::spots(&rings);
    if candidates.is_empty() {
        return vec![];
    }
    let centre = candidates
        .iter()
        .fold([0., 0.], |p, q| [p[0] + q[0], p[1] + q[1]])
        .map(|x| x / candidates.len() as f64);
    candidates.retain(|p| taken.iter().all(|t| dist([p[0], p[1]], *t) > r + apart));
    let mut pins = taken.to_vec();
    let shield = Manifold::cylinder(end + under, r, r, 48, false);
    for _ in 0..count * 5 {
        let Some(idx) = geometry::pick(&candidates, &pins, count, centre, r) else {
            break;
        };
        let [x, y, _] = candidates.swap_remove(idx);
        let outside = if std::ptr::eq(s, top) {
            shield.translate(x, y, z - under).difference(s)
        } else {
            let lower = Manifold::cylinder(under - 0.001, r, r, 48, false)
                .translate(x, y, z - under)
                .difference(s);
            if lower.is_empty() && lower.status().is_ok() {
                Manifold::cylinder(end, r, r, 48, false)
                    .translate(x, y, z + 0.001)
                    .difference(top)
            } else {
                lower
            }
        };
        if outside.status().is_ok() && outside.is_empty() {
            pins.push([x, y]);
            if pins.len() == taken.len() + count {
                break;
            }
            candidates.retain(|p| dist([p[0], p[1]], [x, y]) > 2. * r)
        } else {
            candidates.retain(|p| dist([p[0], p[1]], [x, y]) > r * 0.6)
        }
    }
    pins.split_off(taken.len())
}
pub(crate) fn connected(body: &Manifold) -> bool {
    // An enclosed void has its own oppositely oriented boundary.
    body.status().is_ok()
        && body
            .decompose()
            .iter()
            .filter(|s| s.volume() > 1e-6)
            .count()
            == 1
}
#[cfg(test)]
fn build(m: Mesh, o: &Options) -> Result<Assembly> {
    plan_cuts(m, o, &Value::Null)
}
#[path = "anatomy.rs"]
mod anatomy;
#[path = "limbs.rs"]
mod limbs;
fn tools(o: &Options, [x, y]: [f64; 2], z: f64) -> (Manifold, Manifold) {
    let radius = o.diameter / 2.;
    let sides = if o.hex { 6 } else { 48 };
    let socket = radius
        + o.gap
            / if o.hex {
                (std::f64::consts::PI / 6.).cos()
            } else {
                1.
            };
    // A lead-in helps the two pins find both sockets without forcing a sharp rim.
    let bevel = (radius * 0.25).min(0.55);
    let pin = Manifold::cylinder(o.depth + 0.4 - bevel, radius, radius, sides, false)
        .union(
            &Manifold::cylinder(bevel + 0.01, radius, radius - bevel, sides, false).translate(
                0.,
                0.,
                o.depth + 0.39 - bevel,
            ),
        )
        .translate(x, y, z - 0.4);
    let hole = Manifold::cylinder(o.depth + o.gap + 0.6, socket, socket, sides, false).translate(
        x,
        y,
        z - 0.4,
    );
    (pin, hole)
}
fn validate(o: &Options) -> Result<()> {
    ensure!(
        o.axis < 4
            && (2..=6).contains(&o.count)
            && o.pins <= 4
            && o.magnets <= 4
            && o.pins + o.magnets > 0
            && (0.0..=0.6).contains(&o.fit)
            && (2.0..=12.).contains(&o.diameter)
            && (2.0..=15.).contains(&o.depth)
            && (0.05..=0.6).contains(&o.gap)
            && o.bias.abs() <= 0.2,
        "Thông số ngàm ngoài phạm vi."
    );
    if o.magnets > 0 {
        magnet::check(o.magnet)?;
    }
    Ok(())
}
fn separate(m: &Mesh, bodies: Vec<Manifold>) -> Result<Assembly> {
    ensure!(
        bodies.len() <= 7 && bodies.iter().all(|p| p.volume() > 0.001),
        "Chỉ tách tự động 2–7 khối rời không có vỏ lồng nhau."
    );
    let mut pieces = vec![];
    let mut names = vec![];
    let mut sizes = vec![];
    let mut directions = vec![];
    let (lo, hi) = m.bounds();
    for (i, s) in bodies.iter().enumerate() {
        for prev in &bodies[..i] {
            let common = s.intersection(prev);
            common.status()?;
            ensure!(
                common.is_empty(),
                "Các khối giao nhau. Hãy kiểm tra lưới trước khi tách."
            );
        }
        let p = piece(s, m, 2)?;
        let (a, b) = p.bounds();
        let d = b - a;
        let kind = if d.z < d.x.min(d.y) * 0.08 {
            "Tấm mỏng"
        } else if d.z < d.x.min(d.y) * 0.35
            && s.slice_to_cross_section((a.z + d.z * 0.6) as f64).area() < (d.x * d.y) as f64 * 0.4
        {
            "Khối có thành"
        } else {
            "Khối"
        };
        names.push(format!("{kind} {}", i + 1));
        sizes.push(d.to_array());
        pieces.push(p);
        directions.push((a + b - lo - hi).normalize_or_zero().to_array());
    }
    Ok(Assembly {
        pieces,
        report: json!({"axis":2,"names":names,"directions":directions,"sizes":sizes,"joints":[],"method":"Các khối đã rời nhau · giữ nguyên bề mặt và kích thước"}),
    })
}
pub fn adaptive(m: Mesh, o: &Options, cfg: &Value, mode: &str) -> Result<Assembly> {
    validate(o)?;
    if mode == "linear" {
        return plan_cuts(m, o, cfg);
    }
    if mode == "neck" {
        return limbs::split(&m, &solid(&m)?, o);
    }
    let (a, b) = m.bounds();
    let size = b - a;
    let body = solid(&m)?;
    if mode == "auto" {
        let bodies = body.decompose();
        if bodies.iter().filter(|p| p.volume() > 0.001).count() > 1 {
            return separate(&m, bodies);
        }
    }
    if mode == "person" || size.z > size.x.max(size.y) * 1.15 {
        match anatomy::person(&m, &body, o, cfg) {
            Ok(v) => return Ok(v),
            Err(e) if mode == "person" || e.to_string().starts_with("Tượng") => return Err(e),
            _ => {}
        }
    }
    let flat = size.z < size.x.max(size.y) * 0.3;
    // A plate that stays flat needs no joints at odd angles.
    if !flat
        && let Ok(v) = limbs::split(&m, &body, o)
        && v.pieces.iter().all(|p| (p.bounds().1 - p.bounds().0).max_element() < 250.)
    {
        return Ok(v);
    }
    drop(body);
    let mut out = plan_cuts(m, o, cfg)?;
    if flat {
        out.report["axes"] = json!(vec![2; out.pieces.len()]);
        out.report["method"] = json!("Mẫu dẹt · ưu tiên đáy gốc");
    } else {
        out.report["method"] = json!("Tách theo trục · chưa nhận diện được bộ phận");
    }
    Ok(out)
}
pub fn plan_cuts(mut m: Mesh, o: &Options, cfg: &Value) -> Result<Assembly> {
    let h = crate::engine::num(cfg, "layer_height", 0.16) as f64;
    let first = crate::engine::num(cfg, "initial_layer_print_height", h as f32) as f64;
    ensure!((0.039..=1.).contains(&h), "Chiều cao lớp không hợp lệ");
    validate(o)?;
    let (lo, hi) = m.bounds();
    let size = hi - lo;
    let axis = if o.axis == 3 {
        (0..3).max_by(|&a, &b| size[a].total_cmp(&size[b])).unwrap()
    } else {
        o.axis
    };
    let span = size[axis] as f64;
    let step = span / o.count as f64;
    ensure!(
        step > o.reach() + o.gap + 3. && (o.magnets == 0 || step > 2. * o.pocket() + 3.),
        "Mảnh quá mỏng. Giảm số mảnh, giảm chiều sâu hoặc đổi trục."
    );
    geometry::cycle(&mut m.v, (axis + 1) % 3);
    let mut rest = solid(&m)?;
    ensure!(
        connected(&rest),
        "Mẫu có nhiều khối rời. Hãy tách riêng từng khối trước khi tạo ngàm."
    );
    let mut pieces = vec![];
    let mut joints = vec![];
    for n in 1..o.count {
        let target = lo[axis] as f64 + (n as f64 + o.bias) * step;
        let mut choice = None;
        let mut curved = vec![];
        let floor = lo[axis] as f64
            + joints
                .last()
                .and_then(|j: &Value| j["height"].as_f64())
                .unwrap_or(0.);
        let last = (n == o.count - 1) as u8 as f64;
        let p = [target, step, floor, hi[axis] as f64, first, h, o.reach(), o.gap, last];
        let mut planes: Vec<_> = geometry::stations(p)
            .into_iter()
            .filter_map(|[shift, z]| {
                if o.natural
                    && let Some(score) = seam::score(&rest, z, shift, o)
                {
                    curved.push((score, z));
                }
                ranking(&rest, z, shift, o).map(|score| (score, z))
            })
            .collect();
        planes.sort_by(|a, b| b.0.total_cmp(&a.0));
        curved.sort_by(|a, b| b.0.total_cmp(&a.0));

        for (_score, z) in curved.into_iter().take(6) {
            let pins = magnet::place(&rest, &rest, z, o);
            if !o.complete(&pins) {
                continue;
            }

            if let Some((upper, lower, peak)) = seam::curved(&m, &rest, z, &pins, o) {
                choice = Some((z, pins, upper, lower, peak));
                break;
            }
        }
        for (_, z) in planes {
            if choice.is_some() {
                break;
            }
            let pins = magnet::place(&rest, &rest, z, o);
            if o.complete(&pins) {
                let (upper, lower) = rest.split_by_plane([0., 0., 1.], z);
                if !connected(&upper) || !connected(&lower) {
                    continue;
                }
                choice = Some((z, pins, upper, lower, 0.));
                break;
            }
        }
        let Some((z, Seats { pins, magnets }, mut upper, mut lower, peak)) = choice else {
            bail!(
                "Không tìm được mặt cắt liền khối đủ dày cho mối {}. Thử ít chốt hoặc nam châm hơn, giảm đường kính, đổi trục hoặc dịch mặt cắt.",
                n
            )
        };

        for &[x, y] in &pins {
            let (pin, hole) = tools(o, [x, y], z);
            lower = lower.union(&pin);
            upper = upper.difference(&hole);
        }
        for &p in &magnets {
            let (low, high) = magnet::pockets(o, p, z);
            lower = lower.difference(&low);
            upper = upper.difference(&high);
        }
        ensure!(
            connected(&upper) && connected(&lower),
            "Ngàm làm tách rời chi tiết. Hãy thử đổi trục."
        );
        let mut joint = json!({"height":z-lo[axis] as f64,"pins":pins,"rise":peak});
        if o.magnets > 0 {
            joint["magnets"] = json!(magnets);
        }
        joints.push(joint);
        pieces.push(piece(&lower, &m, axis)?);
        rest = upper;
    }
    pieces.push(piece(&rest, &m, axis)?);

    let sizes: Vec<_> = pieces
        .iter()
        .map(|p| {
            let (a, b) = p.bounds();
            (b - a).to_array()
        })
        .collect();
    Ok(Assembly {
        pieces,
        report: json!({"axis":axis,"joints":joints,"sizes":sizes}),
    })
}
// A cyclic permutation puts the female joint on the bed, pins upright.
pub fn print_pose(p: &Mesh, axis: usize) -> Mesh {
    let mut out = p.clone();
    geometry::cycle(&mut out.v, (axis + 1) % 3);
    out.seat();
    out
}
fn stability(m: &Mesh, foot: f64) -> Result<Value> {
    let p = print_pose(m, 2);
    let body = solid(&p)?;
    let base = body.slice_to_cross_section(foot);
    let center = geometry::centre(&p.v, &p.i);
    let mut margin = f64::INFINITY;
    for ring in base.hull().to_polygons() {
        margin = geometry::margin(&ring, [center[0], center[1]], margin);
    }
    ensure!(
        margin.is_finite() && margin > 0. && base.area() > 1.,
        "Trọng tâm nằm ngoài chân đế hoặc đáy quá nhỏ. Đổi trục hay xoay mẫu trước khi tách."
    );
    Ok(json!({"base":base.area(),"margin":margin,"center":center}))
}
#[path = "poses.rs"]
mod poses;
pub struct Check {
    pub pose: Mesh,
    pub cfg: Value,
    pub result: Value,
    pub support: Vec<f32>,
}
pub fn check(
    p: &Mesh,
    axis: usize,
    c: &Value,
    auto: bool,
    optimize: bool,
    light: bool,
) -> Result<Check> {
    poses::choose(p, axis, c, auto, optimize, light)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn defaults() -> Options {
        Options {
            axis: 3,
            count: 3,
            pins: 2,
            diameter: 4.,
            depth: 5.,
            gap: 0.2,
            hex: true,
            bias: 0.,
            natural: false,
            magnets: 0,
            magnet: common_magnet(),
            fit: 0.15,
            most: 6,
        }
    }
    #[test]
    fn upright_without_base() {
        let block = |x: f64, z: f64, w: f64, h: f64| {
            Manifold::cube(w, 18., h, false).translate(x - w / 2., -9., z)
        };
        let trunk = block(0., 36., 26., 35.);
        let m = output(&trunk, &Mesh::default(), 2).unwrap();
        assert!(adaptive(m, &defaults(), &Value::Null, "person").is_err());
        let statue = trunk
            .union(&block(-7., 0., 11., 37.))
            .union(&block(7., 0., 11., 37.))
            .union(&block(0., 53., 52., 16.))
            .union(&block(0., 68., 14., 13.))
            .union(&block(0., 80., 29., 20.));
        let m = output(&statue, &Mesh::default(), 2).unwrap();
        let a = adaptive(m, &defaults(), &Value::Null, "auto").unwrap();
        assert_eq!(
            a.report["names"],
            json!([
                "Thân",
                "Đầu",
                "Chân trái",
                "Chân phải",
                "Tay trái",
                "Tay phải"
            ])
        );
        assert_eq!(a.report["joints"].as_array().unwrap().len(), 5);
        assert!(a.pieces.iter().all(|p| connected(&solid(p).unwrap())));
    }
    #[test]
    fn fit() {
        let blank = Manifold::cube(40., 35., 90., false);
        let (v, _, i) = blank.to_mesh_f32();
        let m = Mesh {
            v: v.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect(),
            paint: vec![2; i.len() / 3],
            i,
            ..Default::default()
        };
        for axis in 0..=3 {
            let a = build(
                m.clone(),
                &Options {
                    axis,
                    hex: axis % 2 == 0,
                    ..defaults()
                },
            )
            .unwrap();
            assert_eq!(a.pieces.len(), 3);
            for p in &a.pieces {
                assert!(p.paint.contains(&2));
            }
            for pair in a.pieces.windows(2) {
                let a = solid(&pair[0]).unwrap();
                let b = solid(&pair[1]).unwrap();
                assert!(a.intersection(&b).volume().abs() < 0.001);
            }
        }
        assert!(
            build(
                m,
                &Options {
                    axis: 1,
                    count: 6,
                    ..defaults()
                }
            )
            .is_err()
        );
    }
    #[test]
    fn magnets_share_an_axis() {
        let m = output(&Manifold::cube(40., 35., 90., false), &Mesh::default(), 2).unwrap();
        for (pins, magnets, axis) in [(2, 1, 2), (1, 2, 0), (0, 1, 1), (0, 3, 2)] {
            let o = Options { pins, magnets, axis, count: 2, ..defaults() };
            let a = build(m.clone(), &o).unwrap();
            let joint = &a.report["joints"][0];
            assert_eq!(joint["pins"].as_array().unwrap().len(), pins);
            let at: Vec<[f64; 2]> = serde_json::from_value(joint["magnets"].clone()).unwrap();
            assert_eq!(at.len(), magnets);
            // Work in the cutting frame, where the joint is horizontal.
            let [low, high] = [0, 1].map(|i| {
                let mut p = a.pieces[i].clone();
                geometry::cycle(&mut p.v, (axis + 1) % 3);
                solid(&p).unwrap()
            });
            assert!(low.intersection(&high).volume().abs() < 0.001);
            let z = joint["height"].as_f64().unwrap();
            for [x, y] in at {
                // Real magnets drop in, stay below the face and touch nothing.
                let body = Manifold::cylinder(3., 3., 3., 64, false);
                let below = body.translate(x, y, z - 3.1);
                let above = body.translate(x, y, z + 0.1);
                assert!(low.intersection(&below).volume() < 1e-6);
                assert!(high.intersection(&above).volume() < 1e-6);
                // Solid walls surround and back both pockets.
                for (piece, side) in [(&low, -1.), (&high, 1.)] {
                    let ring = Manifold::cylinder(1., 4.5, 4.5, 64, true)
                        .difference(&Manifold::cylinder(2., 3.1, 3.1, 64, true))
                        .difference(&Manifold::cube(7.6, 1.1, 2., true));
                    let wall = ring.translate(x, y, z + side * 2.);
                    assert!((piece.intersection(&wall).volume() - wall.volume()).abs() < 0.01);
                    let back = Manifold::cylinder(0.9, 4., 4., 64, true).translate(x, y, z + side * 3.75);
                    assert!((piece.intersection(&back).volume() - back.volume()).abs() < 0.01);
                }
                // One notch below, two above.
                let notch = |p: &Manifold, side: f64, dz: f64| {
                    let probe = Manifold::cube(0.2, 0.2, 0.2, true);
                    p.intersection(&probe.translate(x + side * 3.5, y, z + dz)).volume() < 1e-6
                };
                assert!(notch(&low, 1., -0.3) && !notch(&low, -1., -0.3));
                assert!(notch(&high, 1., 0.3) && notch(&high, -1., 0.3));
            }
        }
    }
    #[test]
    fn cut_faces_take_the_main_colour() {
        let mut m = output(&Manifold::cube(40., 35., 90., false), &Mesh::default(), 2).unwrap();
        m.paint.fill(3);
        let o = Options { magnets: 1, axis: 2, count: 2, ..defaults() };
        let a = build(m.clone(), &o).unwrap();
        assert!(a.pieces.iter().all(|p| p.paint.iter().all(|&c| c == 3)));
        // Real colours stay. One face of another colour does not win.
        m.paint[0] = 1;
        let a = build(m, &o).unwrap();
        let count = |c| a.pieces.iter().flat_map(|p| &p.paint).filter(|&&x| x == c).count();
        assert!(count(1) > 0 && count(3) > count(1) && count(0) == 0);
    }
    // Which colours does each piece of a painted figure really carry?
    #[test]
    #[ignore]
    fn piece_colours() {
        for (path, mode) in [
            ("Nhim-A1/Nhim-A1-4-mau.3mf", "auto"),
            ("Nhim-A1/Nhim-A1-4-mau.3mf", "linear"),
            ("Sumatra-Coffee/Sumatra.3mf", "auto"),
        ] {
            let (m, cfg) = crate::model::load(std::path::Path::new("../..").join(path).as_ref()).unwrap();
            let a = adaptive(m, &defaults(), &cfg, mode).unwrap();
            for (i, p) in a.pieces.iter().enumerate() {
                let mut area = [0f32; 4];
                for (t, &c) in p.i.chunks_exact(3).zip(&p.paint) {
                    let [a, b, c2] = [0, 1, 2].map(|k| glam::Vec3::from(p.v[t[k] as usize]));
                    area[c as usize] += (b - a).cross(c2 - a).length() / 2.;
                }
                println!("COLOURS {path} {mode} {} {:.2?} mm2", a.report["names"][i], area);
            }
        }
    }
    #[test]
    fn magnet_trial_plate() {
        for size in [[2., 1.], [6., 3.], [20., 10.]] {
            let m = magnet::trial(size).unwrap();
            assert!(connected(&solid(&m).unwrap()));
            assert!(m.bounds().0.z.abs() < 1e-4);
        }
        assert!(magnet::trial([1., 3.]).is_err());
        assert!(magnet::trial([f64::NAN, 3.]).is_err());
    }
    #[test]
    fn avoid_detached_arms() {
        // Above 28 mm the two arms are disconnected. The nominal cut at
        // 30 mm must move into the base while keeping both bores in material.
        let base = Manifold::cube(80., 30., 28., false);
        let arm = Manifold::cube(32., 30., 33., false).translate(0., 0., 27.);
        let shape = base.union(&arm).union(&arm.translate(48., 0., 0.));
        let m = output(&shape, &Mesh::default(), 2).unwrap();
        let a = build(
            m,
            &Options {
                axis: 2,
                count: 2,
                pins: 1,
                ..defaults()
            },
        )
        .unwrap();
        assert!(a.report["joints"][0]["height"].as_f64().unwrap() < 28.);
        assert!(a.pieces.iter().all(|p| connected(&solid(p).unwrap())));
    }
    #[test]
    #[ignore]
    fn sample() {
        let input = std::env::var("VIG_TEST_MODEL")
            .unwrap_or_else(|_| "../../Nhim-A1/Nhim-A1-4-mau.3mf".into());
        let (mut m, cfg) = crate::model::load(std::path::Path::new(&input)).unwrap();

        m.palette.get_or_insert_with(|| {
            std::array::from_fn(|i| {
                let hex = cfg["filament_colour"][i]
                    .as_str()
                    .unwrap()
                    .trim_start_matches('#');
                std::array::from_fn(|j| u8::from_str_radix(&hex[2 * j..2 * j + 2], 16).unwrap())
            })
        });
        let a = plan_cuts(
            m,
            &Options {
                count: 3,
                natural: true,
                ..defaults()
            },
            &cfg,
        )
        .unwrap();
        println!("{}", a.report);
        assert!(
            a.report["joints"]
                .as_array()
                .unwrap()
                .iter()
                .all(|j| j["rise"].as_f64().unwrap() > 0.1)
        );
        for pair in a.pieces.windows(2) {
            let overlap = solid(&pair[0])
                .unwrap()
                .intersection(&solid(&pair[1]).unwrap())
                .volume()
                .abs();
            println!("overlap {overlap}");
            assert!(overlap < 0.01);
        }
        for (i, mut p) in a.pieces.into_iter().enumerate() {
            let check = check(&p, 2, &cfg, true, true, true).unwrap();
            println!("check {}", check.result);
            assert_eq!(check.result["floating"], json!([]));
            let body = solid(&p).unwrap();
            println!(
                "Mảnh {i}: {} khối, {} mặt màu",
                body.decompose().len(),
                p.paint.iter().filter(|&&c| c != 0).count()
            );
            let path =
                std::env::temp_dir().join(format!("vig-check-{}-{i}.3mf", std::process::id()));
            p = check.pose;
            crate::model::save_mesh(&path, &p, &check.cfg).unwrap();
            let loaded = crate::model::load(&path);
            std::fs::remove_file(path).unwrap();
            let (piece, c) = loaded.unwrap();
            assert_eq!(piece.paint, p.paint);
            assert_eq!(piece.palette, p.palette);
            assert_eq!(c, check.cfg);
            assert_eq!(piece.bounds().0.z, 0.);
            let plan = crate::engine::run(&piece, &c).unwrap();
            assert!(plan.total > 0.);
            assert!(plan.floating.is_empty());
            assert!(
                plan.layers
                    .iter()
                    .all(|l| l.open == 0 && !l.lines.is_empty() && l.h >= 0.039)
            );
            if let Some(dir) = std::env::var_os("VIG_EXAMPLE_DIR") {
                let dest = std::path::PathBuf::from(dir).join(format!("Nhim-{}.3mf", i + 1));
                crate::model::save_mesh(&dest, &p, &check.cfg).unwrap();
            }
            println!("floating {:?} support {}", plan.floating, plan.support_mm);
            println!(
                "{} lớp, {} lớp hở",
                plan.layers.len(),
                plan.layers.iter().filter(|l| l.open > 0).count()
            );
        }
    }
    #[test]
    #[ignore]
    fn separate_models() {
        let (m, cfg) =
            crate::model::load(std::path::Path::new("../../Sumatra-Coffee/Sumatra.3mf")).unwrap();
        let a = adaptive(m, &defaults(), &cfg, "auto").unwrap();
        assert_eq!(a.pieces.len(), 2);
        assert_eq!(a.report["joints"], json!([]));
        println!("{}", a.report);
        for p in a.pieces {
            let c = check(&p, 2, &cfg, true, true, true).unwrap();
            assert_eq!(c.result["errors"], json!([]));
            assert_eq!(c.result["floating"], json!([]));
        }
    }
    #[test]
    #[ignore]
    fn corpus() {
        let paths = std::env::var("VIG_CASES").unwrap_or_else(|_| {
            "Nhim-Chibi/Nhim-Chibi-A1.3mf;Nhim-A1/Nhim-A1-4-mau-VigStudio.3mf".into()
        });
        for path in paths.split(';') {
            let file = std::path::Path::new("../../").join(path);
            let (mut m, cfg) = crate::model::load(&file).unwrap();
            m.palette.get_or_insert_with(|| {
                std::array::from_fn(|i| {
                    let hex = cfg["filament_colour"][i]
                        .as_str()
                        .unwrap_or("#808080")
                        .trim_start_matches('#');
                    std::array::from_fn(|j| {
                        hex.get(j * 2..j * 2 + 2)
                            .and_then(|v| u8::from_str_radix(v, 16).ok())
                            .unwrap_or(128)
                    })
                })
            });
            println!("MODEL {path}");
            let assembly = adaptive(m, &defaults(), &cfg, "auto").unwrap();
            assert_eq!(
                assembly.report["names"],
                json!([
                    "Thân",
                    "Đầu",
                    "Chân trái",
                    "Chân phải",
                    "Tay trái",
                    "Tay phải",
                    "Đế"
                ])
            );
            assert_eq!(assembly.pieces.len(), 7);
            assert_eq!(assembly.report["joints"].as_array().unwrap().len(), 7);
            println!("JOINTS {}", assembly.report["joints"]);
            let folder = std::env::var("VIG_EXAMPLE_DIR")
                .ok()
                .map(|d| file.parent().unwrap().join(d));
            if let Some(d) = &folder {
                std::fs::create_dir(d).unwrap();
            }
            for (ix, first) in assembly.pieces.iter().enumerate() {
                for other in &assembly.pieces[ix + 1..] {
                    let overlap = solid(first).unwrap().intersection(&solid(other).unwrap());
                    overlap.status().unwrap();
                    println!("INTERSECTION {:.5}", overlap.volume());
                    assert!(overlap.volume().abs() < 0.01);
                }
            }
            for (i, p) in assembly.pieces.iter().enumerate() {
                assert!(connected(&solid(p).unwrap()));
                let c = check(
                    p,
                    assembly.report["axes"][i].as_u64().unwrap() as usize,
                    &cfg,
                    true,
                    true,
                    true,
                )
                .unwrap();
                println!("PIECE {} {}", i + 1, c.result);
                let dest =
                    std::env::temp_dir().join(format!("vig-corpus-{}-{i}.3mf", std::process::id()));
                crate::model::save_mesh(&dest, &c.pose, &c.cfg).unwrap();
                let loaded = crate::model::load(&dest);
                std::fs::remove_file(dest).unwrap();
                let (round, config) = loaded.unwrap();
                assert_eq!(round.paint, c.pose.paint);
                assert_eq!(config, c.cfg);
                assert!(round.bounds().0.z.abs() < 0.001);
                let sliced = crate::engine::run(&round, &config).unwrap();
                assert_eq!(
                    sliced.layers.len(),
                    c.result["layers"].as_u64().unwrap() as usize
                );
                assert_eq!(json!(sliced.floating), c.result["floating"]);
                assert!(sliced.floating.is_empty());
                crate::a1::validate(&sliced).unwrap();
                if let Some(d) = &folder {
                    let label = assembly.report["names"][i].as_str().unwrap();
                    crate::model::save_mesh(
                        &d.join(format!("{:02}-{label}.3mf", i + 1)),
                        &c.pose,
                        &c.cfg,
                    )
                    .unwrap();
                }
            }
        }
    }
    #[test]
    #[ignore]
    fn magnet_figure() {
        let path = std::path::Path::new("../../Nhim-Chibi/Nhim-Chibi-A1.3mf");
        let (m, cfg) = crate::model::load(path).unwrap();
        let run = |o: Options, mode: &str| {
            let name = format!("{mode} {} chốt {} nam châm {:?}", o.pins, o.magnets, o.magnet);
            let a = match adaptive(m.clone(), &o, &cfg, mode) {
                Ok(a) => a,
                Err(e) => return println!("MAGNET {name}: {e}"),
            };
            println!("MAGNET {name}");
            for j in a.report["joints"].as_array().unwrap() {
                println!("  {} nam châm {} chốt {} plain {}", j["name"], j["magnets"], j["pins"], j["plain"]);
            }
            let s: Vec<_> = a.pieces.iter().map(|p| solid(p).unwrap()).collect();
            assert!(s.iter().all(connected));
            for (i, a) in s.iter().enumerate() {
                assert!(s[i + 1..].iter().all(|b| a.intersection(b).volume().abs() < 0.01));
            }
            for (i, p) in a.pieces.iter().enumerate() {
                let axis = a.report["axes"][i].as_u64().unwrap_or(2) as usize;
                let c = check(p, axis, &cfg, true, true, false).unwrap();
                println!("  piece {i} support {} floating {} errors {}", c.result["support"], c.result["floating"], c.result["errors"]);
            }
        };
        std::thread::scope(|t| {
            for (pins, magnets, size, mode) in [
                (1, 0, [6., 3.], "auto"),
                (1, 1, [6., 3.], "auto"),
                (1, 1, [5., 2.], "auto"),
                (0, 1, [5., 2.], "auto"),
                (2, 1, [6., 3.], "linear"),
            ] {
                let run = &run;
                t.spawn(move || run(Options { pins, magnets, magnet: size, natural: true, ..defaults() }, mode));
            }
        });
    }
    // No support may grow inside a pocket: it would spoil the fit.
    #[test]
    fn magnet_pocket_supports() {
        let m = output(&Manifold::cube(40., 35., 60., false), &Mesh::default(), 2).unwrap();
        let mut cfg: Value = serde_json::from_str(include_str!("../../a1.json")).unwrap();
        cfg["enable_support"] = json!("1");
        cfg["bridge_no_support"] = json!("1");
        for d in [4., 6., 8., 10.] {
            let o = Options { pins: 0, magnets: 1, magnet: [d, 3.], axis: 2, count: 2, ..defaults() };
            let a = build(m.clone(), &o).unwrap();
            for (i, p) in a.pieces.iter().enumerate() {
                let plan = crate::engine::run(&print_pose(p, 2), &cfg).unwrap();
                assert_eq!((plan.support_mm, plan.floating.len()), (0., 0), "{d} mm, piece {i}");
            }
        }
    }
    // Split reports, meshes and chosen poses. Compare two builds.
    fn digest_split(name: &str, path: &str, mode: &str, o: Options, pose: bool) {
        let (mut m, cfg) = crate::model::load(std::path::Path::new("../..").join(path).as_ref()).unwrap();
        m.palette.get_or_insert([[128; 3]; 4]);
        let a = match adaptive(m, &o, &cfg, mode) {
            Ok(a) => a,
            Err(e) => return println!("DIGEST {name} {e}"),
        };
        let mut text = a.report.to_string();
        for (i, p) in a.pieces.iter().enumerate() {
            text += &format!("{:?}{:?}{:?}", p.v, p.i, p.paint);
            if pose {
                let axis = a.report["axes"][i].as_u64().unwrap_or(2) as usize;
                match check(p, axis, &cfg, true, true, true) {
                    Ok(c) => text += &format!("{}{:?}{:?}", c.result, c.pose.v, c.support),
                    Err(e) => text += &e.to_string(),
                }
            }
        }
        let h = text.bytes().fold(0xcbf29ce484222325u64, |h, v| (h ^ v as u64).wrapping_mul(0x100000001b3));
        println!("DIGEST {name} {h:016x} {} {}", a.pieces.len(), text.len());
    }
    #[test]
    #[ignore]
    fn digest_person() {
        digest_split("person-chibi", "Nhim-Chibi/Nhim-Chibi-A1.3mf", "auto", defaults(), true);
    }
    #[test]
    #[ignore]
    fn digest_person_book() {
        digest_split("person-nhim", "Nhim-A1/Nhim-A1-4-mau.3mf", "auto", defaults(), false);
    }
    #[test]
    #[ignore]
    fn digest_seam() {
        digest_split("seam-nhim", "Nhim-A1/Nhim-A1-4-mau.3mf", "linear", Options { natural: true, ..defaults() }, true);
    }
    #[test]
    #[ignore]
    fn digest_linear() {
        for (i, o) in [
            Options { count: 2, pins: 1, hex: false, ..defaults() },
            Options { count: 2, pins: 3, diameter: 3., axis: 2, ..defaults() },
            Options { count: 4, natural: true, bias: 0.1, axis: 2, ..defaults() },
        ].into_iter().enumerate() {
            digest_split(&format!("linear-{i}"), "Nhim-Chibi/Nhim-Chibi-A1.3mf", "linear", o, false);
        }
    }
}
