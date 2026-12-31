//! Lõi cắt lớp của VigStudio Lab. Ứng dụng nằm ở `desktop/`.
pub mod a1;
pub mod blood;
pub mod engine;
pub mod model;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, time::Instant};
    /// Mọi thông số trong cấu hình A1 đều có nhãn tiếng Việt.
    #[test]
    fn translated_labels() {
        let read =
            |s| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(s).unwrap();
        let labels = read(include_str!("../vi.json"));
        let cfg = read(include_str!("../a1.json"));
        assert!(cfg.keys().all(|k| labels.contains_key(k)));
        assert_eq!(labels.len(), 647);
    }
    /// Closed for any solid modeller: each edge runs as often one way as the other.
    fn closed(m: &model::Mesh) -> bool {
        let mut edges = std::collections::HashMap::<(u32, u32), i32>::new();
        for t in m.i.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
        }
        edges.values().all(|&n| n == 0)
    }
    fn volume(m: &model::Mesh) -> f64 {
        let at = |k: u32| glam::Vec3::from(m.v[k as usize]).as_dvec3();
        m.i.chunks_exact(3).map(|t| at(t[0]).dot(at(t[1]).cross(at(t[2]))) / 6.).sum()
    }
    /// A tessellated box, 10 mm wide, with `n` cells along each side.
    fn block(n: usize) -> model::Mesh {
        let mut m = model::Mesh::default();
        let s = 10. / n as f32;
        for axis in 0..3 {
            for side in [0., 10.] {
                for i in 0..n {
                    for j in 0..n {
                        let at = |a: usize, b: usize| {
                            let mut p = [0.; 3];
                            p[axis] = side;
                            p[(axis + 1) % 3] = a as f32 * s;
                            p[(axis + 2) % 3] = b as f32 * s;
                            p
                        };
                        let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                        let order = if side > 0. { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                        m.v.extend(order.map(|k| q[k]));
                    }
                }
            }
        }
        m.i = (0..m.v.len() as u32).collect();
        m.paint = vec![1; m.i.len() / 3];
        m
    }
    fn without(m: &model::Mesh, drop: impl Fn(usize) -> bool) -> model::Mesh {
        let mut out = m.clone();
        out.i = m.i.chunks_exact(3).enumerate().filter(|(k, _)| !drop(*k)).flat_map(|(_, t)| t.to_vec()).collect();
        out.paint.truncate(out.i.len() / 3);
        out
    }
    #[test]
    fn mend_leaves_sound_meshes_alone() {
        let m = block(6);
        let (r, report) = m.mend();
        assert!(closed(&r) && (volume(&r) - 1000.).abs() < 0.01);
        assert_eq!(r.i.len(), m.i.len());
        let corner = |m: &model::Mesh| m.i.iter().map(|&k| m.v[k as usize]).collect::<Vec<_>>();
        assert_eq!(corner(&r), corner(&m));
        assert_eq!((report.open, report.holes, report.turned, report.inverted, report.shells), (0, 0, 0, 0, 1));
    }
    #[test]
    fn mend_closes_holes_of_every_size() {
        for (n, side) in [(3, 1), (6, 4), (30, 28), (70, 68)] {
            // Open one face of the box, leaving a rim of one cell. The largest ring
            // has 272 corners and goes through the ear cutter.
            let m = block(n);
            let m = without(&m, |k| {
                let (i, j) = (k / 2 / n, k / 2 % n);
                k < n * n * 2 && (1..=side).contains(&i) && (1..=side).contains(&j)
            });
            let (r, report) = m.mend();
            assert!(closed(&r), "{n}");
            assert_eq!((report.holes, report.open), (1, side * 4));
            assert!((volume(&r) - 1000.).abs() < 0.05, "{n}: {}", volume(&r));
            assert!(r.paint.iter().all(|&c| c == 1));
            let share = (side as f64 / n as f64).powi(2) / 6.;
            assert!((report.invented - share).abs() < 1e-3);
        }
        // An L-shaped opening must not be bridged across its notch.
        let m = without(&block(40), |k| {
            let (i, j) = (k / 80, k / 2 % 40);
            k < 3200 && (1..39).contains(&i) && (1..39).contains(&j) && (i < 8 || j < 8)
        });
        let (r, report) = m.mend();
        assert!(closed(&r) && (volume(&r) - 1000.).abs() < 0.01);
        assert!((report.invented - (38. * 38. - 31. * 31.) / 1600. / 6.).abs() < 1e-3);
    }
    #[test]
    fn mend_turns_faces_and_shells() {
        let turn = |m: &mut model::Mesh, k: usize| m.i.swap(k * 3 + 1, k * 3 + 2);
        let sound = block(5);
        let mut m = sound.clone();
        (0..60).for_each(|k| turn(&mut m, k * 3));
        let (r, report) = m.mend();
        assert!(closed(&r) && (volume(&r) - 1000.).abs() < 0.01);
        assert_eq!(report.turned, 60);
        // Inside out as a whole.
        let mut m = sound.clone();
        (0..m.i.len() / 3).for_each(|k| turn(&mut m, k));
        let (r, report) = m.mend();
        assert!((volume(&r) - 1000.).abs() < 0.01 && report.inverted == 1);
        // A void keeps facing inwards, a stray inverted block beside it does not.
        let mut m = sound.clone();
        for (scale, at, inverted) in [(0.5, 2.5, true), (0.5, 20., true), (0.3, 40., false)] {
            let base = m.v.len() as u32;
            m.v.extend(sound.v.iter().map(|p| p.map(|x| x * scale + at)));
            m.i.extend(sound.i.iter().map(|k| k + base));
            m.paint.extend(&sound.paint);
            if inverted {
                let n = sound.i.len() / 3;
                (m.i.len() / 3 - n..m.i.len() / 3).for_each(|k| turn(&mut m, k));
            }
        }
        let (r, report) = m.mend();
        assert!(closed(&r) && (report.shells, report.inverted) == (4, 1));
        assert!((volume(&r) - (1000. - 125. + 125. + 27.)).abs() < 0.05);
    }
    #[test]
    fn mend_cleans_cracks_doubles_and_loose_corners() {
        let mut m = block(4);
        // Every triangle has its own corners, a hair apart.
        m.v.iter_mut().enumerate().for_each(|(k, p)| p[k % 3] += (k % 5) as f32 * 4e-4);
        // A face twice, a face with its reverse, and one without area.
        let [a, b, c] = [m.i[0], m.i[1], m.i[2]];
        let far = m.v.len() as u32;
        m.v.extend([[50.; 3], [51., 50., 50.], [50., 51., 50.]]);
        m.i.extend([a, b, c, far, far + 1, far + 2, far, far + 2, far + 1, a, b, b]);
        m.paint.extend([1; 4]);
        let (r, report) = m.mend();
        assert!(closed(&r), "{report:?}");
        assert!((volume(&r) - 1000.).abs() < 0.5 && report.holes == 0);
        assert!(report.joined > 0 && report.double == 3 && report.flat == 1, "{report:?}");
        // A corner resting on the side of its neighbour's edge.
        let mut m = block(1);
        let t = m.i[..3].to_vec();
        let [p, q] = [m.v[t[0] as usize], m.v[t[1] as usize]];
        let mid = m.v.len() as u32;
        m.v.push([0, 1, 2].map(|k| (p[k] + q[k]) / 2.));
        m.i.splice(..3, [t[0], mid, t[2], mid, t[1], t[2]]);
        m.paint.push(1);
        let (r, report) = m.mend();
        assert!(closed(&r) && (volume(&r) - 1000.).abs() < 0.01);
        assert_eq!((report.holes, report.added), (1, 1));
        // Nothing left at all is still an answer.
        let mut m = block(1);
        m.i.truncate(3);
        m.i[1] = m.i[0];
        m.paint.truncate(1);
        assert!(m.mend().0.i.is_empty());
    }
    fn welded(m: &model::Mesh) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (i, keep) = blood::weld(&m.v, &m.i);
        (keep.iter().map(|&k| m.v[k as usize]).collect(), i)
    }
    #[test]
    fn fill_stops_at_folds_on_any_mesh() {
        // One side of a box, coarse and fine.
        for n in [1, 4, 40] {
            let (v, i) = welded(&block(n));
            let paint = vec![0; i.len() / 3];
            let faces = blood::region(&v, &i, &paint, 0, 0.1, Some(35.));
            assert_eq!(faces, (0..2 * n as u32 * n as u32).collect::<Vec<_>>(), "{n}");
            assert_eq!(blood::region(&v, &i, &paint, 0, 0.1, Some(95.)).len(), paint.len());
            assert_eq!(blood::region(&v, &i, &paint, 0, 0.1, None).len(), paint.len());
        }
        // The same box with its edges rounded over 0.6 mm: no single step is sharp, yet
        // each side ends about half way round the bend.
        let mut m = block(100);
        for p in &mut m.v {
            let core = p.map(|x| x.clamp(0.6, 9.4));
            let d = glam::Vec3::from(*p) - glam::Vec3::from(core);
            if d.length() > 0. {
                *p = (glam::Vec3::from(core) + d.normalize() * 0.6).to_array();
            }
        }
        let (v, i) = welded(&m);
        let paint = vec![0; i.len() / 3];
        let faces = blood::region(&v, &i, &paint, 100 * 101, 0.6, Some(35.));
        let own = faces.iter().filter(|&&f| f < 20000).count();
        assert!(own > 18000 && faces.len() - own < 1500, "{own} {}", faces.len());
    }
    #[test]
    fn fill_stops_at_painted_borders() {
        let (v, i) = welded(&block(20));
        // A closed ring drawn on one side.
        let mut paint = vec![0; i.len() / 3];
        for k in 0..800 {
            let (a, b) = (k / 40, k / 2 % 20);
            if (5..15).contains(&a) && (5..15).contains(&b) && !((6..14).contains(&a) && (6..14).contains(&b)) {
                paint[k] = 2;
            }
        }
        let inside = blood::region(&v, &i, &paint, 2 * (10 * 20 + 10), 0.1, None);
        assert_eq!(inside.len(), 2 * 8 * 8);
        assert_eq!(blood::region(&v, &i, &paint, 0, 0.1, None).len(), paint.len() - 200);
    }
    #[test]
    #[ignore]
    fn mend_library() {
        let mut files: Vec<PathBuf> = std::env::var("VIG_MEND").unwrap().split(':').map(PathBuf::from).collect();
        files.sort();
        for f in files {
            let (m, _) = model::load(&f).unwrap();
            let t = Instant::now();
            let (r, report) = m.mend();
            let ms = t.elapsed().as_millis();
            println!("MEND {} {} -> {} faces {ms} ms volume {:.1} -> {:.1} closed {} {report:?}", f.file_name().unwrap().display(), m.i.len() / 3, r.i.len() / 3, volume(&m), volume(&r), closed(&r));
            assert!(closed(&r));
        }
    }
    #[test]
    fn stl_roundtrip() {
        let dir = std::env::temp_dir().join(format!("lop-in-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let src = dir.join("mesh.stl");
        let dst = dir.join("mesh.3mf");
        std::fs::write(
            &src,
            "solid\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendsolid",
        )
        .unwrap();
        let (mut m, c) = model::load(&src).unwrap();
        m.paint[0] = 3;
        m.custom = true;
        m.palette = Some([[45, 72, 88]; 4]);
        model::save(&src, &dst, &m, &c).unwrap();
        assert!(model::save(&src, &dst, &m, &c).is_err());
        let (n, d) = model::load(&dst).unwrap();
        assert_eq!(n.v, m.v);
        assert_eq!(m.palette, n.palette);
        assert_eq!(m.paint, n.paint);
        assert_eq!(d, c);
        let copy = dir.join("copy.3mf");
        model::save(&dst, &copy, &n, &d).unwrap();
        assert_eq!(model::load(&copy).unwrap().1, c);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    #[ignore]
    fn local_slice() {
        let p = PathBuf::from("../Nhim-Chibi/Nhim-Chibi.stl");
        let (m, c) = model::load(&p).unwrap();
        let t = Instant::now();
        let plan = engine::run(&m, &c).unwrap();
        println!(
            "{} lớp, {} mm đỡ, {} mm tổng, {:?}, {} hở",
            plan.layers.len(),
            plan.support_mm,
            plan.total,
            t.elapsed(),
            plan.layers.iter().map(|l| l.open).sum::<usize>()
        );
        assert!(plan.layers.len() > 600);
        assert!(plan.support_mm > 0.);
        plan.write(std::io::sink()).unwrap();
    }
    #[test]
    #[ignore]
    fn dragon_copy() {
        let src = PathBuf::from("../Crystal-Dragon-A1/V4/Crystal-Dragon-A1-V4.3mf");
        let (m, mut c) = model::load(&src).unwrap();
        assert_eq!(m.i.len() / 3, 1707523);
        c["layer_height"] = "0.2".into();
        let dst = std::env::temp_dir().join(format!("lop-dragon-{}.3mf", std::process::id()));
        model::save(&src, &dst, &m, &c).unwrap();
        let (n, d) = model::load(&dst).unwrap();
        assert_eq!(n.i, m.i);
        assert_eq!(n.v, m.v);
        assert_eq!(m.palette, n.palette);
        assert_eq!(m.paint, n.paint);
        assert_eq!(d["layer_height"], "0.2");
        fn entries(p: &std::path::Path) -> Vec<(String, u32)> {
            let mut z = zip::ZipArchive::new(std::fs::File::open(p).unwrap()).unwrap();
            (0..z.len())
                .map(|i| {
                    let f = z.by_index(i).unwrap();
                    (f.name().to_string(), f.crc32())
                })
                .filter(|e| e.0 != model::CONFIG)
                .collect()
        }
        assert_eq!(entries(&src), entries(&dst));
        std::fs::remove_file(dst).unwrap();
    }
}
