// Splitting at necks: small flat cuts, at any tilt, that free a large part.
use super::*;
use crate::blood::{self, Neck};
use manifold3d::CrossSection;

/// Turns a direction upright: about Z first, then about Y, in degrees.
#[derive(Clone, Copy, Default)]
pub(super) struct Turn {
    pub phi: f64,
    pub theta: f64,
}
impl Turn {
    fn upright([x, y, z]: [f64; 3]) -> Self {
        let side = x.hypot(y);
        let phi = if side < 1e-9 { 0. } else { y.atan2(x).to_degrees() };
        Self { phi, theta: side.atan2(z).to_degrees() }
    }
    fn to(self, m: &Manifold) -> Manifold {
        if self.phi == 0. {
            m.rotate(0., -self.theta, 0.)
        } else {
            m.rotate(0., 0., -self.phi).rotate(0., -self.theta, 0.)
        }
    }
    fn from(self, m: &Manifold) -> Manifold {
        let m = m.rotate(0., self.theta, 0.);
        if self.phi == 0. { m } else { m.rotate(0., 0., self.phi) }
    }
    fn point(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (s, c) = self.phi.to_radians().sin_cos();
        let (x, y) = (x * c + y * s, y * c - x * s);
        let (s, c) = self.theta.to_radians().sin_cos();
        [x * c - z * s, y, x * s + z * c]
    }
}
// Work in joint coordinates. Only the two mating solids may supply material.
pub(super) fn attach(
    root: &mut Manifold,
    part: &mut Manifold,
    turn: Turn,
    z: f64,
    o: &Options,
    label: &str,
    // Some faces are too narrow for a magnet. Then a pin alone is an option.
    relaxed: bool,
) -> Result<Value> {
    let a = turn.to(root);
    let b = turn.to(part);
    let (opt, seats, fits) = choose(&a, &b, z, o, relaxed);
    fasten(root, part, turn, z, &opt, &seats);
    ensure!(
        fits && connected(root) && connected(part),
        "Tượng · {label} không đủ chỗ cho {}. Thử giảm chiều dài hoặc đường kính.",
        if opt.pins == 0 { "nam châm" } else { "chốt" }
    );
    Ok(described(label, o, &opt, &seats))
}
/// One pin and one magnet at most, or the pin alone if that is all that fits.
fn choose(a: &Manifold, b: &Manifold, z: f64, o: &Options, relaxed: bool) -> (Options, Seats, bool) {
    let mut opt = o.clone();
    opt.pins = o.pins.min(1);
    opt.magnets = o.magnets.min(1);
    let mut seats = magnet::place(a, b, z, &opt);
    if !opt.complete(&seats) && relaxed && opt.pins > 0 && opt.magnets > 0 {
        opt.magnets = 0;
        seats = magnet::place(a, b, z, &opt);
    }
    let fits = opt.complete(&seats);
    (opt, seats, fits)
}
fn fasten(root: &mut Manifold, part: &mut Manifold, turn: Turn, z: f64, opt: &Options, seats: &Seats) {
    for &p in &seats.pins {
        let (pin, hole) = tools(opt, p, z);
        *root = root.union(&turn.from(&pin));
        *part = part.difference(&turn.from(&hole));
    }
    for &p in &seats.magnets {
        let (low, high) = magnet::pockets(opt, p, z);
        *root = root.difference(&turn.from(&low));
        *part = part.difference(&turn.from(&high));
    }
}
fn described(label: &str, o: &Options, opt: &Options, seats: &Seats) -> Value {
    let mut out = json!({"name":label,"pins":seats.pins,"depth":opt.depth});
    if o.magnets > 0 {
        out["magnets"] = json!(seats.magnets);
        out["plain"] = json!(o.pins > 0 && opt.magnets == 0);
    }
    out
}

/// The closed outline a neck makes on its plane, out of all outlines there.
fn outline(whole: &Manifold, n: &Neck, [x, y]: [f64; 2], z: f64) -> Option<(usize, Vec<CrossSection>)> {
    let regions = whole.slice_to_cross_section(z).decompose();
    let reach = (n.area / std::f64::consts::PI).sqrt();
    let near = |r: &CrossSection| {
        let b = r.bounds();
        let (lo, hi) = (b.min(), b.max());
        let gap = |v: f64, a: f64, b: f64| (a - v).max(v - b).max(0.);
        gap(x, lo[0], hi[0]).hypot(gap(y, lo[1], hi[1])) < reach * 0.5
    };
    let off = |i: usize| (regions[i].area() / n.area).ln().abs();
    let own = (0..regions.len())
        .filter(|&i| near(&regions[i]) && (0.4..1.7).contains(&(regions[i].area() / n.area)))
        .min_by(|&a, &b| off(a).total_cmp(&off(b)))?;
    Some((own, regions))
}
/// Where the joint goes, from the material close to the neck. Looks a little to
/// either side for a face wide enough, then takes a thinner pin.
fn seat(whole: &Manifold, n: &Neck, at: [f64; 3], sizes: &[Options]) -> Option<(f64, Options, Seats)> {
    let [x, y, z] = at;
    let room = sizes[0].reach() + sizes[0].gap + 5.;
    let near = whole.trim_by_plane([0., 0., 1.], z - room).trim_by_plane([0., 0., -1.], -(z + room));
    let faces: Vec<_> = [0., 0.8, -0.8, 1.6, -1.6, 2.4, -2.4]
        .into_iter()
        .filter_map(|shift| {
            let z = z + shift;
            let (own, mut regions) = outline(&near, n, [x, y], z)?;
            // Only material straight above and below this outline takes part.
            let face = regions.swap_remove(own);
            let core = face.extrude(2. * room).translate(0., 0., z - room).intersection(&near);
            Some((z, core))
        })
        .collect();
    sizes.iter().find_map(|o| {
        faces.iter().find_map(|(z, core)| {
            let (opt, seats, fits) = choose(core, core, *z, o, true);
            fits.then_some((*z, opt, seats))
        })
    })
}
/// Cut through one neck only. Other limbs that the plane happens to cross stay whole.
/// The result is in joint coordinates, root below and part above.
fn cut(whole: &Manifold, n: &Neck, [x, y, z]: [f64; 3]) -> Option<(Manifold, Manifold, usize)> {
    let (own, regions) = outline(whole, n, [x, y], z)?;
    let (upper, lower) = whole.split_by_plane([0., 0., 1.], z);
    let solids = |m: &Manifold| -> Vec<_> { m.decompose().into_iter().filter(|p| p.volume() > DUST).collect() };
    let (up, low) = (solids(&upper), solids(&lower));
    // Which solids meet at each region of the plane.
    let meets = |list: &[Manifold], z: f64| -> Vec<Option<usize>> {
        let faces: Vec<_> = list.iter().map(|p| p.slice_to_cross_section(z)).collect();
        regions
            .iter()
            .map(|r| {
                let shared: Vec<_> = faces.iter().map(|f| f.intersection(r).area()).collect();
                (0..shared.len()).filter(|&i| shared[i] > 0.).max_by(|&a, &b| shared[a].total_cmp(&shared[b]))
            })
            .collect()
    };
    let (above, below) = (meets(&up, z + 0.01), meets(&low, z - 0.01));
    // Join solids through the other regions, widest first, but never the two sides
    // of the neck. Strands left over are cut too, as long as they are thin.
    let mut set: Vec<usize> = (0..up.len() + low.len()).collect();
    let (part, root) = (above[own]?, up.len() + below[own]?);
    let mut order: Vec<_> = (0..regions.len()).filter(|&i| i != own).collect();
    order.sort_by(|&a, &b| regions[b].area().total_cmp(&regions[a].area()));
    let (mut strands, mut thin) = (0, 0.);
    for i in order {
        let (Some(a), Some(b)) = (above[i], below[i]) else { continue };
        let (a, b) = (set[a], set[up.len() + b]);
        let ends = [set[part], set[root]];
        if a != b && ends.contains(&a) && ends.contains(&b) {
            strands += 1;
            thin += regions[i].area();
            if regions[i].area() > STRAND || thin > n.area * STRANDS {
                return None;
            }
        } else {
            set.iter_mut().filter(|s| **s == b).for_each(|s| *s = a);
        }
    }
    if up.len() == 1 && low.len() == 1 {
        return Some((lower, upper, strands));
    }
    let mut mask = Manifold::empty();
    for (p, _) in up.iter().chain(&low).zip(&set).filter(|(_, s)| **s == set[part]) {
        mask = mask.union(p);
    }
    Some((whole.difference(&mask), whole.intersection(&mask), strands))
}
/// Volume of leftovers too small to print. They do not count as a separate body.
const DUST: f64 = 1e-3;
/// Widest strand, such as hair, that may be cut along with a neck, in mm2, and
/// all strands together as a share of the neck.
const STRAND: f64 = 3.2;
const STRANDS: f64 = 0.15;
/// Without the specks that a cut or the file itself left floating around.
fn clean(m: Manifold) -> Manifold {
    let mut all = m.decompose();
    if all.len() < 2 || all.iter().any(|p| p.volume() < -DUST) {
        return m;
    }
    let main = (0..all.len()).max_by(|&a, &b| all[a].volume().total_cmp(&all[b].volume())).unwrap();
    all.swap_remove(main)
}
fn whole(m: &Manifold) -> bool {
    m.status().is_ok() && m.decompose().iter().filter(|p| p.volume() > DUST).count() == 1
}
struct Joint {
    neck: Neck,
    root: usize,
    part: usize,
    info: Value,
}
/// How many cells the solid should fill on the search grid.
const CELLS: f64 = 150_000.;
/// A part must have this many times the area of its cut, by the scale of its volume.
const NEED: f64 = 1.15;
pub(super) fn find(m: &Mesh, body: &Manifold, most: usize) -> Vec<Neck> {
    let total = body.volume();
    let (lo, hi) = m.bounds();
    let size = (hi - lo).as_dvec3() + 1.;
    let box_step = (size.x * size.y * size.z / 1.2e7).cbrt();
    let step = (total / CELLS).cbrt().max(box_step);
    blood::necks(&m.v, &m.i, &m.paint, step, [(total * 0.008).max(60.), 20., NEED], most)
}
/// One solid out of shells that overlap, as sculpted and generated files often have.
fn fuse(body: &Manifold) -> Manifold {
    let mut all: Vec<_> = body.decompose().into_iter().filter(|p| p.volume() > DUST).collect();
    // Join in pairs, so no step carries the whole model more often than needed.
    while all.len() > 1 {
        all = all.chunks(2).map(|c| if let [a, b] = c { a.union(b) } else { c[0].clone() }).collect();
    }
    all.pop().unwrap_or_else(Manifold::empty)
}
pub(super) fn split(m: &Mesh, body: &Manifold, o: &Options) -> Result<Assembly> {
    let hollow = body.decompose().iter().any(|p| p.volume() < -DUST);
    if !whole(body) && !hollow {
        let one = fuse(body);
        if whole(&one) {
            let m = output(&one, m, 2)?;
            return divide(&m, &one, o);
        }
    }
    divide(m, body, o)
}
fn divide(m: &Mesh, body: &Manifold, o: &Options) -> Result<Assembly> {
    ensure!(
        whole(body),
        "Mẫu gồm nhiều khối không chạm nhau. Nếu là mẫu khớp động thì cứ in liền; nếu không, chọn Theo hình dáng để tách từng khối."
    );
    let most = o.most.clamp(2, 7);
    let mut parts = vec![body.clone()];
    let mut joints: Vec<Joint> = vec![];
    let mut tight = 0;
    let mut sizes = vec![o.clone()];
    if o.pins > 0 {
        for d in [3., 2.5, 2.] {
            if d < o.diameter {
                sizes.push(Options { diameter: d, depth: o.depth.min(d * 1.5), ..o.clone() });
            }
        }
    }
    for mut neck in find(m, body, 2 * most) {
        if parts.len() == most {
            break;
        }
        // The lower piece carries the pin, so the upper one can stand on its cut.
        if neck.way[2] < -0.3 {
            neck.way = neck.way.map(|x| -x);
        }
        let turn = Turn::upright(neck.way);
        let [x, y, z] = turn.point(neck.at);
        let Some((k, turned)) = (0..parts.len()).find_map(|k| {
            let turned = turn.to(&parts[k]);
            outline(&turned, &neck, [x, y], z).map(|_| (k, turned))
        }) else {
            continue;
        };
        let Some((z, opt, seats)) = seat(&turned, &neck, [x, y, z], &sizes) else {
            tight += 1;
            continue;
        };
        let Some((mut root, mut part, strands)) = cut(&turned, &neck, [x, y, z]) else {
            continue;
        };
        fasten(&mut root, &mut part, Turn::default(), z, &opt, &seats);
        if !whole(&root) || !whole(&part) {
            continue;
        }
        let mut info = described("", o, &opt, &seats);
        info["diameter"] = json!(opt.diameter);
        info["strands"] = json!(strands);
        let (root, part) = (turn.from(&root), turn.from(&part));
        let new = parts.len();
        for j in &mut joints {
            for (end, side) in [(&mut j.root, -1.5), (&mut j.part, 1.5)] {
                if *end == k {
                    let at: [f64; 3] = std::array::from_fn(|i| j.neck.at[i] + side * j.neck.way[i]);
                    let probe = Manifold::sphere(2., 16).translate(at[0], at[1], at[2]);
                    if part.intersection(&probe).volume() > root.intersection(&probe).volume() {
                        *end = new;
                    }
                }
            }
        }
        parts[k] = root;
        parts.push(part);
        joints.push(Joint { neck, root: k, part: new, info });
    }
    ensure!(
        parts.len() > 1,
        "{}",
        if tight > 0 {
            "Các chỗ thắt quá nhỏ cho mối ghép đã chọn. Giảm đường kính chốt, dùng nam châm nhỏ hơn hoặc phóng to mẫu."
        } else {
            "Không thấy chỗ thắt rõ như cổ, tay hoặc đuôi. Hãy chọn Theo trục."
        }
    );
    let parts = parts.into_iter().map(clean).collect();
    report(m, parts, joints, tight)
}
fn report(m: &Mesh, parts: Vec<Manifold>, joints: Vec<Joint>, tight: usize) -> Result<Assembly> {
    // Largest first, the others in the order they hang on it.
    let main = (0..parts.len()).max_by(|&a, &b| parts[a].volume().total_cmp(&parts[b].volume())).unwrap();
    let mut order = vec![main];
    let mut ways = vec![[0f64; 3]; parts.len()];
    let mut next = 0;
    while next < order.len() {
        let k = order[next];
        for j in &joints {
            for (from, to, side) in [(j.root, j.part, 1.), (j.part, j.root, -1.)] {
                if from == k && !order.contains(&to) {
                    ways[to] = std::array::from_fn(|i| ways[k][i] + side * j.neck.way[i]);
                    order.push(to);
                }
            }
        }
        next += 1;
    }
    ensure!(order.len() == parts.len(), "Không xếp được thứ tự các mảnh.");
    let meshes = order.iter().map(|&k| piece(&parts[k], m, 2)).collect::<Result<Vec<_>>>()?;
    let middle = |p: &Mesh| (p.bounds().0 + p.bounds().1) / 2.;
    let centre = middle(&meshes[0]);
    let mut names: Vec<String> = vec!["Thân chính".into()];
    for p in &meshes[1..] {
        let d = middle(p) - centre;
        let axis = (0..3).max_by(|&a, &b| d[a].abs().total_cmp(&d[b].abs())).unwrap();
        let name = [["Phần phải", "Phần trái"], ["Phần trước", "Phần sau"], ["Phần dưới", "Phần trên"]]
            [axis][(d[axis] > 0.) as usize];
        let same = names.iter().filter(|n| n.starts_with(name)).count();
        names.push(if same > 0 { format!("{name} {}", same + 1) } else { name.into() });
    }
    let place = |k: usize| order.iter().position(|&i| i == k).unwrap();
    let joints: Vec<_> = joints
        .into_iter()
        .map(|mut j| {
            let (a, b) = (place(j.root), place(j.part));
            j.info["name"] = json!(names[a.max(b)]);
            j.info["pair"] = json!([a, b]);
            j.info["at"] = json!(j.neck.at);
            j.info["area"] = json!(j.neck.area);
            j.info["score"] = json!(j.neck.score);
            j.info
        })
        .collect();
    let sizes: Vec<_> = meshes.iter().map(|p| (p.bounds().1 - p.bounds().0).to_array()).collect();
    let ways: Vec<_> = order.iter().map(|&k| ways[k]).collect();
    let mut method = "Cắt tại chỗ thắt · trái/phải theo mẫu nhìn về −Y".to_string();
    if tight > 0 {
        method += &format!(" · bỏ qua {tight} chỗ quá nhỏ cho mối ghép");
    }
    Ok(Assembly {
        report: json!({"axis":2,"axes":vec![2; meshes.len()],"names":names,"directions":ways,"joints":joints,"sizes":sizes,"method":method}),
        pieces: meshes,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn options() -> Options {
        serde_json::from_value(json!({"axis":3,"count":2,"pins":1,"diameter":4,"depth":5,"gap":0.2,"hex":true,"bias":0})).unwrap()
    }
    fn ball(r: f64, x: f64, y: f64, z: f64) -> Manifold {
        Manifold::sphere(r, 64).translate(x, y, z)
    }
    fn rod(r: f64, h: f64, way: [f64; 3]) -> Manifold {
        Turn::upright(way).from(&Manifold::cylinder(h, r, r, 48, false))
    }
    fn made(body: &Manifold) -> Mesh {
        output(body, &Mesh::default(), 2).unwrap()
    }
    #[test]
    fn turns_come_back() {
        for way in [[0., 0., 1.], [0., 0., -1.], [1., 0., 0.], [0., -1., 0.], [0.6, -0.48, 0.64]] {
            let t = Turn::upright(way);
            let up = t.point(way);
            assert!(up[0].hypot(up[1]) < 1e-9 && (up[2] - 1.).abs() < 1e-9);
            let body = Manifold::cube(1., 2., 3., false).translate(4., 5., 6.);
            let there = t.to(&body);
            let b = body.difference(&t.from(&there)).volume();
            assert!(b.abs() < 1e-6);
            // Mesh and point turn the same way.
            let dot = Manifold::cube(0.1, 0.1, 0.1, true);
            let [x, y, z] = way.map(|x| x * 20.);
            let c = t.to(&dot.translate(x, y, z)).bounding_box().unwrap();
            assert!((c.min()[2] + c.max()[2] - 40.).abs() < 1e-6);
        }
    }
    #[test]
    fn cuts_every_limb_at_its_neck() {
        // A body with a head and two arms, each on a thin stalk at its own tilt.
        let ways = [[0., 0., 1.], [0.8, 0., 0.6], [-0.6, -0.64, 0.48]];
        let mut body = ball(18., 0., 0., 0.);
        for w in ways {
            let [x, y, z] = w.map(|x| x * 36.);
            body = body.union(&rod(5., 30., w)).union(&ball(11., x, y, z));
        }
        let m = made(&body);
        let a = split(&m, &solid(&m).unwrap(), &options()).unwrap();
        assert_eq!(a.pieces.len(), 4);
        assert_eq!(a.report["names"][0], "Thân chính");
        let bodies: Vec<_> = a.pieces.iter().map(|p| solid(p).unwrap()).collect();
        for (i, b) in bodies.iter().enumerate() {
            assert!(whole(b));
            assert!(bodies[..i].iter().all(|c| b.intersection(c).volume() < 1e-3));
        }
        for j in a.report["joints"].as_array().unwrap() {
            assert_eq!(j["pins"].as_array().unwrap().len(), 1);
            assert!((60.0..100.).contains(&j["area"].as_f64().unwrap()), "{j}");
        }
        // Fewer pieces when asked, starting with the clearest neck.
        let o = Options { most: 2, ..options() };
        assert_eq!(split(&m, &solid(&m).unwrap(), &o).unwrap().pieces.len(), 2);
    }
    #[test]
    fn overlapping_shells_become_one() {
        // Loose shells in one mesh, as many downloaded figures are.
        let mut m = Mesh::default();
        for part in [ball(18., 0., 0., 0.), rod(5., 30., [0., 0., 1.]), ball(11., 0., 0., 36.)] {
            let p = made(&part);
            let n = m.v.len() as u32;
            m.v.extend(p.v);
            m.i.extend(p.i.iter().map(|k| k + n));
            m.paint.extend(p.paint);
        }
        let body = solid(&m).unwrap();
        assert!(!whole(&body));
        let a = split(&m, &body, &options()).unwrap();
        assert_eq!(a.pieces.len(), 2);
        assert!(a.pieces.iter().all(|p| whole(&solid(p).unwrap())));
        // Shells that do not touch are still refused.
        let far = made(&ball(5., 90., 0., 0.).union(&ball(18., 0., 0., 0.)));
        assert!(split(&far, &solid(&far).unwrap(), &options()).is_err());
    }
    #[test]
    fn shapes_without_a_neck_stay_whole() {
        let ring = ball(30., 0., 0., 0.).difference(&Manifold::cylinder(80., 18., 18., 96, true));
        for body in [Manifold::cube(40., 30., 50., true), ball(20., 0., 0., 0.), ring] {
            let m = made(&body);
            assert!(split(&m, &solid(&m).unwrap(), &options()).is_err());
        }
    }
    #[test]
    fn other_limbs_on_the_plane_stay_whole() {
        // Two balls on stalks side by side. Each plane also crosses the other stalk.
        let base = Manifold::cube(70., 30., 16., true);
        let limb = |x: f64| rod(4.5, 30., [0., 0., 1.]).translate(x, 0., 0.).union(&ball(12., x, 0., 32.));
        let m = made(&base.union(&limb(-20.)).union(&limb(20.)));
        let a = split(&m, &solid(&m).unwrap(), &options()).unwrap();
        assert_eq!(a.pieces.len(), 3);
        // A thin strand from ball to base is cut along; a thick bar is not.
        for (r, pieces) in [(0.3, 2), (3.5, 1)] {
            let one = base.union(&limb(-20.)).union(&rod(r, 30., [0., 0., 1.]).translate(-10.5, 0., 0.));
            let m = made(&one);
            // The ball may still come off above both supports, never at the stalk alone.
            let got = split(&m, &solid(&m).unwrap(), &options());
            let stalk = got.is_ok_and(|a| a.report["joints"][0]["area"].as_f64().unwrap() < 100.);
            assert_eq!(stalk, pieces == 2, "{r}");
        }
    }
    #[test]
    fn narrow_necks_take_a_thinner_pin() {
        let shape = |r: f64| made(&ball(14., 0., 0., 0.).union(&rod(r, 30., [0., 0., 1.])).union(&ball(10., 0., 0., 28.)));
        let pin = |r: f64| {
            let m = shape(r);
            split(&m, &solid(&m).unwrap(), &options()).map(|a| a.report["joints"][0]["diameter"].as_f64().unwrap())
        };
        assert_eq!(pin(4.).unwrap(), 4.);
        assert_eq!(pin(3.).unwrap(), 3.);
    }
    // Necks and pieces of real files. VIG_NECKS is a colon-separated list.
    #[test]
    #[ignore]
    fn necks_of() {
        for f in std::env::var("VIG_NECKS").unwrap().split(':') {
            let (mut m, _) = crate::import::load(f.as_ref()).unwrap();
            let (a, b) = m.bounds();
            let big = (b - a).max_element();
            if big < 10. {
                m.v.iter_mut().for_each(|p| *p = p.map(|x| x * 80. / big));
            }
            // The same way as Vá lưới in the app.
            let mut m = if solid(&m).is_ok() { m } else { crate::mend::close(&m).unwrap() };
            m.seat();
            println!("NECK {f} {} faces {:.0?}", m.i.len() / 3, (m.bounds().1 - m.bounds().0).to_array());
            let body = match solid(&m) {
                Ok(b) => b,
                Err(e) => { println!("NECK   {e}"); continue }
            };
            let t = std::time::Instant::now();
            for n in find(&m, &body, 12) {
                println!("NECK   {:.1?} way {:.2?} area {:.0} score {:.2}", n.at, n.way, n.area, n.score);
            }
            println!("NECK   found in {:.1?}", t.elapsed());
            let o: Options = serde_json::from_value(json!({"axis":3,"count":2,"pins":1,"diameter":4,"depth":5,"gap":0.2,"hex":true,"bias":0,"magnets":1})).unwrap();
            let t = std::time::Instant::now();
            let a = match split(&m, &body, &o) {
                Ok(a) => a,
                Err(e) => { println!("NECK   {e} {:?}", fuse(&body).decompose().iter().map(|p| p.volume() as i64).collect::<Vec<_>>()); continue }
            };
            println!("NECK   split in {:.1?}: {}", t.elapsed(), a.report["method"]);
            for j in a.report["joints"].as_array().unwrap() {
                println!("NECK   {} pin {} magnets {} plain {} pair {}", j["name"], format!("{} strands {}", j["diameter"], j["strands"]), j["magnets"].as_array().unwrap().len(), j["plain"], j["pair"]);
            }
            let bodies: Vec<_> = a.pieces.iter().map(|p| solid(p).unwrap()).collect();
            let sum: f64 = bodies.iter().map(|b| b.volume()).sum();
            for (i, b) in bodies.iter().enumerate() {
                assert!(whole(b));
                println!("NECK   {} {:.0} mm3 {} faces way {:.1?}", a.report["names"][i], b.volume(), a.pieces[i].i.len() / 3, a.report["directions"][i].to_string());
                for c in &bodies[..i] {
                    assert!(b.intersection(c).volume() < 0.01);
                }
            }
            println!("NECK   bodies {}", body.decompose().iter().filter(|p| p.volume().abs() > DUST).map(|p| format!("{:.1}", p.volume())).collect::<Vec<_>>().join(" "));
            println!("NECK   total {:.4}", sum / body.volume());
            let cfg = json!({"layer_height":"0.2","enable_support":"1","support_type":"tree(auto)"});
            for (i, p) in a.pieces.iter().enumerate() {
                let t = std::time::Instant::now();
                match check(p, 2, &cfg, true, true, true) {
                    Ok(c) => println!("NECK   pose {} {} in {:.1?}", a.report["names"][i], c.result, t.elapsed()),
                    Err(e) => println!("NECK   pose {} FAILS {e}", a.report["names"][i]),
                }
            }
            if let Ok(dir) = std::env::var("VIG_OUT") {
                let name = std::path::Path::new(f).file_stem().unwrap().to_string_lossy();
                let mut out = String::new();
                for (k, p) in a.pieces.iter().enumerate() {
                    let d: [f32; 3] = serde_json::from_value(a.report["directions"][k].clone()).unwrap();
                    for t in p.i.chunks_exact(3) {
                        out += &k.to_string();
                        for &v in t {
                            for c in 0..3 {
                                out += &format!(" {:.3}", p.v[v as usize][c] + d[c] * big.max(80.) * 0.12);
                            }
                        }
                        out.push('\n');
                    }
                }
                std::fs::write(format!("{dir}/{name}.tri"), out).unwrap();
            }
        }
    }
}
