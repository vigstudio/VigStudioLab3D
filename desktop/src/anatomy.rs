use super::*;
use super::limbs::{Turn, attach};
const Z: [f64; 3] = [0., 0., 1.];
const X: [f64; 3] = [1., 0., 0.];
// Height, area, width, middle between the legs, legs seen.
type Level = [f64; 5];
const AREA: usize = 1;
const WIDTH: usize = 2;
fn profile(s: &Manifold, z: f64) -> Level {
    let f = s.slice_to_cross_section(z);
    let width = f.bounds().max()[0] - f.bounds().min()[0];
    let mut lobes: Vec<_> = f
        .decompose()
        .into_iter()
        .filter(|p| p.area() > f.area() * 0.05)
        .collect();
    lobes.sort_by(|a, b| a.bounds().min()[0].total_cmp(&b.bounds().min()[0]));
    let pair = if let [a, b] = lobes.as_slice() {
        let l = a.bounds().max()[0];
        let r = b.bounds().min()[0];
        (r > l && (0.45..2.2).contains(&(a.area() / b.area()))).then_some((l + r) * 0.5)
    } else {
        None
    };
    [z, f.area(), width, pair.unwrap_or(0.), pair.is_some() as u8 as f64]
}
// In front of the shoulders, look for a persistent valley between the
// fingertips and an object. A single isolated notch isn't enough evidence.
fn grip(
    s: &Manifold,
    levels: &[Level],
    waist: usize,
    neck: usize,
    cx: f64,
    w: f64,
    side: f64,
) -> Option<(f64, f64)> {
    let mut votes = [0usize; 21];
    let mut depth = [0.; 21];
    for f in &levels[waist + 2..neck - 2] {
        let mut front = [f64::INFINITY; 21];
        for ring in s.slice_to_cross_section(f[0]).to_polygons() {
            geometry::front(&ring, cx, side * w, &mut front);
        }
        geometry::valley(&front, w, &mut votes, &mut depth);
    }
    let i = (5..=10).max_by_key(|&i| votes[i])?;
    (votes[i] >= 3).then(|| (cx + side * w * i as f64 / 50., depth[i] / votes[i] as f64))
}

pub(super) fn person(m: &Mesh, s: &Manifold, o: &Options, cfg: &Value) -> Result<Assembly> {
    ensure!(connected(s), "Cần một khối kín.");
    let (lo, hi) = m.bounds();
    let h = (hi.z - lo.z) as f64;
    let f: &[Level; 100] =
        &std::array::from_fn(|i| profile(s, lo.z as f64 + h * (i as f64 + 0.5) / 100.));
    let [start, neck, waist, shoulder, end] = geometry::figure(f).map_err(anyhow::Error::msg)?;
    let mid = f[start + 1][3];
    let foot = f[start][0];
    let hip = if f[end - 1][4] > 0. {
        f[end - 1][0] - 0.007 * h
    } else {
        f[end - 1][0]
    };
    let layer = crate::engine::num(cfg, "layer_height", 0.2) as f64;
    let first = crate::engine::num(cfg, "initial_layer_print_height", layer as f32) as f64;
    ensure!((0.04..=1.).contains(&layer), "Chiều cao lớp không hợp lệ");
    let align = |z: f64, top: f64| top - first - ((top - z - first) / layer).round() * layer;
    let pedestal = start > 0 && f[start - 1][AREA] > f[start][AREA] * 1.6;
    ensure!(start == 0 || pedestal, "Không xác định được mặt đế.");
    let (neck, mut head, rest) = (neck..=neck + 4)
        .find_map(|i| {
            let (a, b) = s.split_by_plane(Z, align(f[i][0], hi.z as f64));
            (connected(&a) && connected(&b)).then_some((i, a, b))
        })
        .ok_or_else(|| anyhow::anyhow!("Tượng · cổ vướng chi tiết khác."))?;
    let (mut trunk, bottom) = rest.split_by_plane(Z, hip);
    let (legs, mut base) = if pedestal {
        bottom.split_by_plane(Z, foot)
    } else {
        (bottom, Manifold::empty())
    };
    let (left, right) = legs.split_by_plane(X, mid);
    ensure!(
        [&head, &trunk, &left, &right].into_iter().all(connected),
        "Tượng · mặt cắt cổ hoặc chân làm rời chi tiết. Hãy chọn tách theo trục."
    );
    let mut joints = vec![attach(
        &mut trunk,
        &mut head,
        Turn::default(),
        align(f[neck][0], hi.z as f64),
        o,
        "Cổ",
        true,
    )?];
    let mut out = vec![];
    let mut short = o.clone();
    short.depth = o.depth.min(((hip - foot - 3.) * 10.).floor() / 10.);
    ensure!(
        !pedestal || o.pins == 0 || short.depth >= 2.,
        "Tượng · chân quá ngắn để đặt ngàm."
    );
    for (mut leg, side, name) in [(left, 1., "Chân trái"), (right, -1., "Chân phải")] {
        if pedestal {
            joints.push(attach(
                &mut base,
                &mut leg,
                Turn::default(),
                foot,
                &short,
                &format!("Đế – {name}"),
                true,
            )?);
        }
        joints.push(attach(&mut leg, &mut trunk, Turn::default(), hip, o, name, true)?);
        out.push((leg, name, [side * 0.65, 0., -1.], 2));
    }
    let center = s.slice_to_cross_section(f[neck][0]).bounds();
    let cx = (center.min()[0] + center.max()[0]) * 0.5;
    let shoulder_stock = trunk.trim_by_plane(Z, f[waist][0]);
    let bounds = shoulder_stock
        .bounding_box()
        .ok_or_else(|| anyhow::anyhow!("Tượng · không xác định được vùng vai."))?;
    for (side, name) in [(1., "Tay trái"), (-1., "Tay phải")] {
        let mut found = None;
        let hand = grip(s, f, waist, neck, cx, f[shoulder][WIDTH], side);
        for follow in [true, false] {
            if follow && hand.is_none() {
                continue;
            }
            // Move the cut before giving up the magnet.
            let tries = [false, true].into_iter().filter(|&relaxed| relaxed || o.magnets > 0);
            for (relaxed, k) in tries.flat_map(|r| [0.29, 0.26, 0.32, 0.23].map(|k| (r, k))) {
                let outer = if side > 0. {
                    bounds.max()[0]
                } else {
                    -bounds.min()[0]
                };
                let x = side * align(side * cx + f[shoulder][WIDTH] * k, outer);
                let height = if follow {
                    f[(shoulder + 1..neck)
                        .find(|&i| f[i][AREA] < f[shoulder][AREA] * 0.55)
                        .unwrap_or(neck)][0] - f[waist][0]
                } else {
                    h + 2.
                };
                let region = Manifold::cube(
                    (hi.x - lo.x) as f64 + 2.,
                    (hi.y - lo.y) as f64 + 2.,
                    height,
                    false,
                )
                .translate(lo.x as f64 - 1., lo.y as f64 - 1., f[waist][0]);
                let mut mask = region.trim_by_plane([side, 0., 0.], side * x);
                if let Some((finger, y)) = hand.filter(|_| follow) {
                    let slope = 0.75;
                    let norm = 1.25;
                    let lip = region
                        .trim_by_plane([side, 0., 0.], side * finger)
                        .trim_by_plane(
                            [side / norm, -slope / norm, 0.],
                            (side * finger - slope * (y + 0.055 * f[shoulder][WIDTH])) / norm,
                        );
                    mask = mask.union(&lip);
                }
                let (mut arm, mut core) = trunk.split(&mask);

                if !connected(&arm) || arm.volume() < h.powi(3) * 0.00025 {
                    continue;
                }

                if let Ok(j) = attach(&mut core, &mut arm, Turn { phi: 0., theta: 90. * side }, side * x, o, name, relaxed) {
                    let mut j = j;
                    j["grip"] = json!(follow);
                    found = Some((core, arm, j));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some((core, arm, j)) = found else {
            bail!("Tượng · không tách được {name} liền khối có ngàm. Thử giảm chiều dài chốt.")
        };
        trunk = core;
        joints.push(j);
        out.push((arm, name, [side, 0., 0.], 0));
    }
    out.insert(0, (trunk, "Thân", [0.; 3], 2));
    out.insert(1, (head, "Đầu", [0., 0., 1.], 2));
    if pedestal {
        out.push((base, "Đế", [0., 0., -2.], 2));
    }
    let mut pieces = vec![];
    let mut sizes = vec![];
    let mut names = vec![];
    let mut directions = vec![];
    let mut axes = vec![];
    for (part, name, d, axis) in out {
        let p = piece(&part, m, 2)?;
        let (a, b) = p.bounds();
        sizes.push((b - a).to_array());
        pieces.push(p);
        names.push(name);
        directions.push(d);
        axes.push(axis);
    }
    Ok(Assembly {
        pieces,
        report: json!({"axis":2,"axes":axes,"names":names,"directions":directions,"joints":joints,"sizes":sizes,"method":"Tượng đứng · trái/phải theo nhân vật nhìn về −Y"}),
    })
}
