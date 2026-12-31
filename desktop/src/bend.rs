// Posing: pins on a model hold a spot, drag it somewhere else or turn it, and the
// solid in between bends.
use crate::{blood::{Bent, Cells}, model::Mesh};
use anyhow::{Result, ensure};
use rayon::prelude::*;
use std::{sync::Arc, time::{Duration, Instant}};

#[derive(serde::Deserialize, Clone, Copy, Debug)]
pub struct Pin {
    /// Spot on the original surface and where it should be, in the frame of the mesh.
    at: [f64; 3],
    to: [f64; 3],
    /// Turn asked for, x y z w. Without one a moved pin turns as the solid likes.
    turn: Option<[f64; 4]>,
    /// A pin that only holds has not been moved.
    moved: bool,
    /// Radius of the part it takes along as one stiff piece, in millimetres.
    size: f64,
}
#[derive(serde::Deserialize, Clone, Copy)]
pub struct Rules {
    /// How far from a moved pin the solid may bend, in millimetres along the solid.
    reach: Option<f64>,
    /// Keep the part standing on the plate where it is.
    base: bool,
}
pub struct Pose {
    pub index: usize,
    mesh: Arc<Mesh>,
    /// Distinct vertices in grid steps, and the faces and full list in terms of them.
    points: Vec<[f32; 3]>,
    faces: Vec<u32>,
    same: Vec<u32>,
    cells: Cells,
    now: Bent,
    step: f64,
    lo: [f64; 3],
    foot: Vec<usize>,
    /// Middle cell of each pin in the last call.
    middles: Vec<usize>,
}
const CELLS: f64 = 12_000.;
const RIM: f64 = 5.;
const STILL: [f64; 4] = [0., 0., 0., 1.];
/// Smallest radius of a pin, in grid steps.
const GRIP: f64 = 2.3;
fn turned([x, y, z, w]: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    (glam::DQuat::from_xyzw(x, y, z, w) * glam::DVec3::from(v)).to_array()
}
fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    glam::DVec3::from(a).distance(b.into())
}
impl Pose {
    /// `up` points away from the plate, in the frame of the mesh.
    pub fn new(index: usize, mesh: Arc<Mesh>, up: [f64; 3]) -> Result<Self> {
        let up = glam::DVec3::from(up);
        ensure!(!mesh.i.is_empty() && (up.length() - 1.).abs() < 1e-3, "Không có mẫu để chỉnh dáng.");
        let (a, b) = mesh.bounds();
        let size = (b - a).as_dvec3();
        ensure!(size.min_element() >= 0. && size.max_element() > 0., "Mẫu quá mỏng để chỉnh dáng.");
        // Thin or hollow models fill few cells, so try once and then correct the step.
        let mut step = (size.x.max(0.1) * size.y.max(0.1) * size.z.max(0.1) / CELLS / 3.).cbrt().max(size.max_element() / 300.);
        let lo = a.as_dvec3().to_array();
        let (faces, keep) = crate::blood::weld(&mesh.v, &mesh.i);
        let distinct: Vec<_> = keep.iter().map(|&k| mesh.v[k as usize]).collect();
        let mut same = vec![0u32; mesh.v.len()];
        mesh.i.iter().zip(&faces).for_each(|(&k, &f)| same[k as usize] = f);
        let mut built = None;
        for _ in 0..3 {
            let grid = [0, 1, 2].map(|k| (size[k] / step + 2. * RIM).ceil() as usize);
            let points: Vec<[f32; 3]> =
                distinct.par_iter().map(|p| [0, 1, 2].map(|k| ((p[k] as f64 - lo[k]) / step + RIM) as f32)).collect();
            let cells = Cells::new(&points, &faces, grid);
            let n = cells.len() as f64;
            built = Some((points, cells, step));
            if (0.6..1.6).contains(&(n / CELLS)) {
                break;
            }
            step = (step * (n / CELLS).powf(0.4)).max(size.max_element() / 300.);
        }
        let (points, mut cells, step) = built.unwrap();
        ensure!(cells.len() >= 8, "Mẫu quá nhỏ để chỉnh dáng.");
        connect(&mut cells);
        let high = |p: &[f64; 3]| glam::DVec3::from(*p).dot(up);
        let floor = cells.rest.iter().map(high).fold(f64::INFINITY, f64::min);
        let foot = (0..cells.len()).filter(|&i| high(&cells.rest[i]) < floor + 1.6).collect();
        let now = Bent { x: cells.rest.clone(), q: vec![STILL; cells.len()] };
        Ok(Self { index, mesh, points, faces, same, cells, now, step, lo, foot, middles: vec![] })
    }
    fn local(&self, p: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| (p[k] - self.lo[k]) / self.step + RIM)
    }
    /// Bend towards the pins for at most `time`. Returns whether it has come to rest.
    pub fn solve(&mut self, pins: &[Pin], rules: Rules, time: Duration) -> Result<bool> {
        let sane = |v: &[f64]| v.iter().all(|x| x.is_finite() && x.abs() < 1e5);
        ensure!(
            pins.len() <= 64 && pins.iter().all(|p| p.size >= 0. && sane(&[p.size]) && sane(&p.at) && sane(&p.to) && p.turn.is_none_or(|q| sane(&q) && (q.iter().map(|x| x * x).sum::<f64>() - 1.).abs() < 1e-3)),
            "Sai dữ liệu ghim."
        );
        let start = Instant::now();
        let n = self.cells.len();
        let rest = &self.cells.rest;
        let lumps: Vec<(Pin, [f64; 3], [f64; 3], Vec<usize>)> = pins
            .iter()
            .map(|p| {
                let (at, to) = (self.local(p.at), self.local(p.to));
                let near = (0..n).min_by(|&a, &b| dist(rest[a], at).total_cmp(&dist(rest[b], at))).unwrap();
                // Grow over the solid, so a pin never grabs a limb that is only close by.
                let mut lump = vec![near];
                let mut seen = vec![false; n];
                seen[near] = true;
                let wide = GRIP.max(p.size / self.step);
                let mut next = 0;
                while next < lump.len() {
                    for j in self.cells.neighbours(lump[next]) {
                        if !seen[j] && dist(rest[j], rest[near]) <= wide {
                            seen[j] = true;
                            lump.push(j);
                        }
                    }
                    next += 1;
                }
                (*p, at, to, lump)
            })
            .collect();
        self.middles = lumps.iter().map(|l| l.3[0]).collect();
        let movers: Vec<usize> = lumps.iter().filter(|l| l.0.moved).map(|l| l.3[0]).collect();
        let mut hold = vec![0u8; n];
        let mut grip = vec![0u32; n];
        if movers.is_empty() {
            hold.fill(1);
        } else if let Some(reach) = rules.reach {
            let far = self.cells.spread(&movers);
            (0..n).filter(|&i| far[i] * self.step > reach).for_each(|i| hold[i] = 1);
        }
        if rules.base {
            self.foot.iter().for_each(|&i| hold[i] = 1);
        }
        for i in 0..n {
            if hold[i] == 1 {
                (self.now.x[i], self.now.q[i]) = (rest[i], STILL);
            }
        }
        // Later pins win where two overlap; moved ones win over all others.
        for pass in [false, true] {
            for (k, (.., lump)) in lumps.iter().enumerate().filter(|(_, l)| l.0.moved == pass) {
                lump.iter().for_each(|&i| (grip[i], hold[i]) = (k as u32 + 1, 1));
            }
        }
        // Every pin is a stiff lump. Moved ones lean as the solid around them likes,
        // unless the turn is given.
        let mut lumps: Vec<_> = lumps
            .into_iter()
            .enumerate()
            .map(|(k, (pin, at, to, cells))| {
                let q = pin.turn.unwrap_or(if pin.moved { self.now.q[cells[0]] } else { STILL });
                let own: Vec<u32> = cells.iter().filter(|&&i| grip[i] == k as u32 + 1).map(|&i| i as u32).collect();
                (k as u32 + 1, pin.moved && pin.turn.is_none(), [at, to], own, q)
            })
            .collect();
        let mut calm = 0;
        // Each round alone creeps; carrying some of the last move along gets there
        // many times sooner. Start over when it runs past the goal.
        let (mut last, mut pace) = (self.now.x.clone(), 1f64);
        loop {
            let from = self.now.x.clone();
            let next = (1. + (1. + 4. * pace * pace).sqrt()) / 2.;
            let push = ((pace - 1.) / next).min(0.97);
            pace = next;
            for i in (0..n).filter(|&i| hold[i] == 0) {
                self.now.x[i] = [0, 1, 2].map(|k| from[i][k] + push * (from[i][k] - last[i][k]));
            }
            let ahead = self.now.x.clone();
            let mut swing = 0f64;
            for (id, free, [at, to], own, q) in &mut lumps {
                if *free {
                    self.cells.lean(&self.now, &grip, *id, own, [*at, *to], q);
                }
                for &i in own.iter() {
                    let i = i as usize;
                    let arm = turned(*q, [0, 1, 2].map(|k| self.cells.rest[i][k] - at[k]));
                    let x = [0, 1, 2].map(|k| to[k] + arm[k]);
                    swing = swing.max(dist(x, from[i]));
                    (self.now.x[i], self.now.q[i]) = (x, *q);
                }
            }
            self.cells.relax(&mut self.now, &hold, 16);
            let (mut moved, mut along) = (swing, 0f64);
            for i in 0..n {
                let to = self.now.x[i];
                moved = moved.max(dist(to, from[i]));
                along += (0..3).map(|k| (ahead[i][k] - to[k]) * (to[k] - from[i][k])).sum::<f64>();
            }
            if along > 0. {
                pace = 1.;
            }
            last = from;
            calm = if moved < 0.004 { calm + 1 } else { 0 };
            if calm >= 3 {
                return Ok(true);
            }
            if start.elapsed() >= time {
                return Ok(false);
            }
        }
    }
    /// Places of the distinct vertices in the present pose.
    pub fn places(&self) -> Vec<[f32; 3]> {
        let mut out = vec![[0f32; 3]; self.points.len()];
        out.par_chunks_mut(8192).zip(self.points.par_chunks(8192)).for_each(|(o, p)| {
            self.cells.carry(&self.now, p, o);
            o.iter_mut().for_each(|p| *p = [0, 1, 2].map(|k| ((p[k] as f64 - RIM) * self.step + self.lo[k]) as f32));
        });
        out
    }
    /// Counts, distinct vertices and faces for the window.
    pub fn outline(&self) -> Vec<u8> {
        let v = self.places();
        let mut data = bytemuck::cast_slice::<u32, u8>(&[v.len() as u32, self.faces.len() as u32]).to_vec();
        data.extend_from_slice(bytemuck::cast_slice(&v));
        data.extend_from_slice(bytemuck::cast_slice(&self.faces));
        data
    }
    pub fn reply(&self, rest: bool) -> Vec<u8> {
        let mut data = bytemuck::cast_slice::<u32, u8>(&[rest as u32, self.middles.len() as u32]).to_vec();
        for &i in &self.middles {
            data.extend_from_slice(bytemuck::cast_slice(&self.now.q[i].map(|x| x as f32)));
        }
        data.extend_from_slice(bytemuck::cast_slice(&self.places()));
        data
    }
    pub fn mesh(&self) -> Mesh {
        let places = self.places();
        Mesh { v: self.same.iter().map(|&k| places[k as usize]).collect(), transform: None, ..Mesh::clone(&self.mesh) }
    }
}
/// Loose shells go with the nearest solid part, or they would be left behind.
fn connect(cells: &mut Cells) {
    let n = cells.len();
    for _ in 0..200 {
        let mut group = vec![usize::MAX; n];
        let mut sizes = vec![];
        for s in 0..n {
            if group[s] != usize::MAX {
                continue;
            }
            let mut list = vec![s];
            group[s] = sizes.len();
            let mut next = 0;
            while next < list.len() {
                for j in cells.neighbours(list[next]) {
                    if group[j] == usize::MAX {
                        group[j] = sizes.len();
                        list.push(j);
                    }
                }
                next += 1;
            }
            sizes.push(list.len());
        }
        if sizes.len() < 2 {
            return;
        }
        let least = (0..sizes.len()).min_by_key(|&g| sizes[g]).unwrap();
        let (own, other): (Vec<_>, Vec<_>) = (0..n).partition(|&i| group[i] == least);
        let mut pairs: Vec<_> = own
            .par_iter()
            .map(|&a| {
                let b = *other.iter().min_by(|&&b, &&c| dist(cells.rest[a], cells.rest[b]).total_cmp(&dist(cells.rest[a], cells.rest[c]))).unwrap();
                (dist(cells.rest[a], cells.rest[b]), a, b)
            })
            .collect();
        pairs.sort_by(|p, q| p.0.total_cmp(&q.0));
        // A few links, so the shell cannot spin around a single one.
        let joined = pairs.into_iter().take(8).filter(|&(_, a, b)| cells.join(a, b)).count();
        if joined == 0 {
            return;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts;
    use manifold3d::Manifold;
    const LONG: Duration = Duration::from_secs(20);
    fn made(m: &Manifold) -> Arc<Mesh> {
        Arc::new(parts::output(&m.refine_to_length(2.), &Mesh::default(), 2).unwrap())
    }
    fn pin(at: [f64; 3], to: [f64; 3]) -> Pin {
        Pin { at, to, turn: None, moved: at != to, size: 0. }
    }
    fn volume(m: &Mesh) -> f64 {
        parts::solid(m).unwrap().volume()
    }
    const FREE: Rules = Rules { reach: None, base: true };
    #[test]
    fn a_bar_bends_without_stretching() {
        let m = made(&Manifold::cube(12., 12., 90., false).translate(-6., -6., 0.));
        let mut p = Pose::new(0, m.clone(), [0., 0., 1.]).unwrap();
        // Nothing moved: nothing changes.
        assert!(p.solve(&[pin([0., 0., 90.], [0., 0., 90.])], FREE, LONG).unwrap());
        for (a, b) in p.mesh().v.iter().zip(&m.v) {
            assert!(glam::Vec3::from(*a).distance((*b).into()) < 1e-3);
        }
        let goal = [45., 0., 70.];
        assert!(p.solve(&[pin([0., 0., 90.], goal)], FREE, LONG).unwrap());
        let out = p.mesh();
        assert!((volume(&out) / volume(&m) - 1.).abs() < 0.04, "{}", volume(&out) / volume(&m));
        let mut middle = vec![[0f64; 4]; 19];
        for (a, b) in out.v.iter().zip(&m.v) {
            if b[2] < 0.5 {
                assert!(glam::Vec3::from(*a).distance((*b).into()) < 0.01);
            }
            let row = &mut middle[(b[2] / 5.).round() as usize];
            (0..3).for_each(|k| row[k] += a[k] as f64);
            row[3] += 1.;
        }
        let line: Vec<_> = middle.iter().map(|r| [0, 1, 2].map(|k| r[k] / r[3])).collect();
        assert!(dist(*line.last().unwrap(), goal) < 1.5, "{:?}", line.last());
        let length: f64 = line.windows(2).map(|w| dist(w[0], w[1])).sum();
        assert!((length / 90. - 1.).abs() < 0.05, "{length}");
        // Moving the pin back restores the shape.
        assert!(p.solve(&[Pin { moved: true, ..pin([0., 0., 90.], [0., 0., 90.]) }], FREE, LONG).unwrap());
        let worst = p.mesh().v.iter().zip(&m.v).map(|(a, b)| glam::Vec3::from(*a).distance((*b).into())).fold(0., f32::max);
        assert!(worst < 0.6, "{worst}");
    }
    #[test]
    fn a_pin_can_turn_its_part() {
        let head = Manifold::sphere(12., 48).translate(0., 0., 52.);
        let m = made(&Manifold::cylinder(44., 5., 5., 48, false).union(&head));
        let mut p = Pose::new(0, m.clone(), [0., 0., 1.]).unwrap();
        let q = glam::DQuat::from_rotation_z(1.);
        let at = [0., 0., 64.];
        assert!(p.solve(&[Pin { at, to: at, turn: Some(q.to_array()), moved: true, size: 20. }], FREE, LONG).unwrap());
        for (a, b) in p.mesh().v.iter().zip(&m.v).filter(|(_, b)| b[2] > 58.) {
            let goal = q * glam::Vec3::from(*b).as_dvec3();
            assert!(goal.distance(glam::Vec3::from(*a).as_dvec3()) < 1.2, "{a:?} {goal}");
        }
    }
    #[test]
    fn far_parts_and_near_limbs_stay() {
        // Two posts 6 mm apart on one base. Pull the first one away.
        let post = |x: f64| Manifold::cube(8., 8., 60., false).translate(x, -4., 6.);
        let m = made(&Manifold::cube(60., 30., 8., false).translate(-30., -15., 0.).union(&post(-11.)).union(&post(3.)));
        let mut p = Pose::new(0, m.clone(), [0., 0., 1.]).unwrap();
        let rules = Rules { reach: Some(50.), base: true };
        assert!(p.solve(&[pin([-7., 0., 66.], [-35., 0., 58.])], rules, LONG).unwrap());
        let mut lean: f32 = 0.;
        for (a, b) in p.mesh().v.iter().zip(&m.v) {
            let moved = glam::Vec3::from(*a).distance((*b).into());
            if b[0] > 2. || b[2] < 7. {
                assert!(moved < 0.05, "{b:?} {moved}");
            } else {
                lean = lean.max(moved);
            }
        }
        assert!(lean > 25.);
    }
    #[test]
    fn loose_shells_follow() {
        let bar = Manifold::cube(12., 12., 80., false).translate(-6., -6., 0.);
        let m = made(&bar.union(&Manifold::sphere(4., 24).translate(0., -14., 70.)));
        let mut p = Pose::new(0, m.clone(), [0., 0., 1.]).unwrap();
        assert!(p.solve(&[pin([0., 0., 80.], [30., 0., 68.])], FREE, LONG).unwrap());
        let ball: Vec<_> = p.mesh().v.iter().zip(&m.v).filter(|(_, b)| b[1] < -9.).map(|(a, _)| a[0]).collect();
        assert!(!ball.is_empty() && ball.iter().all(|&x| x > 10.), "{ball:?}");
    }
    #[test]
    fn bad_input_is_refused() {
        let m = made(&Manifold::cube(10., 10., 10., false));
        assert!(Pose::new(0, m.clone(), [0., 0., 0.]).is_err());
        let mut p = Pose::new(0, m, [0., 0., 1.]).unwrap();
        assert!(p.solve(&[pin([f64::NAN; 3], [0.; 3])], FREE, LONG).is_err());
        assert!(p.solve(&[Pin { turn: Some([0.; 4]), ..pin([0.; 3], [1.; 3]) }], FREE, LONG).is_err());
    }
    // VIG_BEND: file|x y z|dx dy dz|reach, coordinates as shares of the size of the model.
    #[test]
    #[ignore]
    fn bend_file() {
        let text = std::env::var("VIG_BEND").unwrap();
        let f: Vec<_> = text.split('|').collect();
        let three = |s: &str| -> [f64; 3] { s.split(' ').map(|x| x.parse().unwrap()).collect::<Vec<_>>().try_into().unwrap() };
        let (mut m, _) = crate::import::load(f[0].as_ref()).unwrap();
        m.seat();
        let (a, b) = m.bounds();
        let (a, size) = (a.as_dvec3(), (b - a).as_dvec3());
        let m = Arc::new(m);
        let t = Instant::now();
        let mut p = Pose::new(0, m.clone(), [0., 0., 1.]).unwrap();
        println!("BEND {} {} faces, {} cells of {:.2} mm in {:.0?}", f[0], m.i.len() / 3, p.cells.len(), p.step, t.elapsed());
        // The vertex nearest to the asked spot.
        let want = a + glam::DVec3::from(three(f[1])) * size;
        let at = m.v.iter().map(|p| glam::Vec3::from(*p).as_dvec3()).min_by(|p, q| p.distance(want).total_cmp(&q.distance(want))).unwrap();
        let by = glam::DVec3::from(three(f[2])) * size.max_element();
        let rules = Rules { reach: f[3].parse::<f64>().ok().map(|r| r * size.max_element()), base: true };
        // As if dragged with the mouse, then let go.
        for k in 1..=10 {
            let t = Instant::now();
            let goal = [Pin { size: size.max_element() * 0.08, ..pin(at.into(), (at + by * k as f64 / 10.).into()) }];
            p.solve(&goal, rules, Duration::from_millis(50)).unwrap();
            let s = t.elapsed();
            let v = p.places();
            if k % 5 == 0 {
                println!("BEND   drag {k}: solve {s:.0?} surface {:.0?} {}", t.elapsed() - s, v.len());
            }
        }
        let before = p.places();
        let t = Instant::now();
        let done = p.solve(&[Pin { size: size.max_element() * 0.08, ..pin(at.into(), (at + by).into()) }], rules, LONG).unwrap();
        let after = p.places();
        let gap = before.iter().zip(&after).map(|(a, b)| glam::Vec3::from(*a).distance((*b).into())).fold(0., f32::max);
        println!("BEND   settled {done} in {:.0?}, moved another {gap:.2} mm", t.elapsed());
        let out = p.mesh();
        let (v0, v1) = (parts::solid(&m).map(|s| s.volume()), parts::solid(&out).map(|s| s.volume()));
        println!("BEND   volume {v0:?} -> {v1:?}");
        if let Ok(file) = std::env::var("VIG_OUT") {
            let mut s = String::new();
            for (n, m) in [&*m, &out].into_iter().enumerate() {
                for t in m.i.chunks_exact(3) {
                    s += &(n * 2).to_string();
                    for &k in t {
                        let p = m.v[k as usize];
                        s += &format!(" {:.3} {:.3} {:.3}", p[0] as f64 + n as f64 * size.x * 1.6, p[1], p[2]);
                    }
                    s.push('\n');
                }
            }
            std::fs::write(file, s).unwrap();
        }
    }
}
