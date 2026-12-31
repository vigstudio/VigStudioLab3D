use super::{blood, model::Mesh, parts};
use anyhow::{Result, ensure};
use glam::Vec3;
use serde_json::{Value, json};

/// Steps along the longest side when rebuilding.
const STEPS: f32 = 224.;
/// Smallest separate body worth keeping, in cubic steps.
const CRUMB: f64 = 8.;
fn step(m: &Mesh) -> f32 {
    let (lo, hi) = m.bounds();
    (hi - lo).max_element() / STEPS
}
/// Null for a sound mesh. Edges shared by four faces are common where two parts
/// touch and harmless as long as the solid modeller accepts them.
pub fn check(m: &Mesh) -> Value {
    let (closed, r) = m.mend();
    let needed = r.open + r.turned + r.inverted > 0
        || (r.crowded + r.double + r.flat > 0 && parts::solid(m).is_err());
    if !needed {
        return Value::Null;
    }
    json!({"open":r.open,"crowded":r.crowded,"joined":r.joined,"turned":r.turned,"holes":r.holes,
        "inverted":r.inverted,"invented":r.invented,"shells":r.shells,"empty":closed.i.is_empty(),"steps":STEPS})
}
pub fn close(m: &Mesh) -> Result<Mesh> {
    let (mut out, _) = m.mend();
    ensure!(!out.i.is_empty(), "Lưới không còn mặt nào sau khi vá.");
    out.custom = true;
    Ok(out)
}
/// One closed skin around everything, bridging gaps up to five steps wide. Finer
/// detail than a step is lost and inner cavities fill up.
pub fn rebuild(m: &Mesh) -> Result<Mesh> {
    let (src, _) = m.mend();
    ensure!(!src.i.is_empty(), "Lưới không còn mặt nào để dựng lại.");
    let (lo, hi) = src.bounds();
    let step = step(&src);
    ensure!(step > 0., "Mẫu không có kích thước.");
    let n = ((hi - lo) / step).to_array().map(|x| (x + 2. * blood::CLEAR).ceil() as usize + 1);
    let v: Vec<_> = src.v.iter().map(|p| ((Vec3::from(*p) - lo) / step + blood::CLEAR).to_array()).collect();
    let (skin, near) = blood::crust(&v, &src.i, n);
    ensure!(!skin.is_empty(), "Không dựng được khối từ lưới này.");
    let corners: Vec<u32> = (0..skin.len() as u32).collect();
    let (i, keep) = blood::weld(&skin, &corners);
    // Filled gaps take the colour of the previous face, which lies beside them.
    let mut last = src.paint[0];
    let paint = near
        .iter()
        .map(|f| {
            last = f.map_or(last, |f| src.paint[f as usize]);
            last
        })
        .collect();
    let grid = Mesh { v: keep.iter().map(|&k| skin[k as usize]).collect(), i, paint, transform: None, ..m.clone() };
    // Still in grid steps: far fewer faces, none moved by more than a tenth.
    let mut body = parts::solid(&grid)?.simplify(0.1);
    // Crumbs of a few steps would count as separate parts and block splitting.
    let bodies = body.decompose();
    if bodies.iter().any(|b| b.volume() < CRUMB) {
        body = bodies.iter().filter(|b| b.volume() >= CRUMB).fold(manifold3d::Manifold::empty(), |a, b| a.union(b));
    }
    let mut out = parts::output(&body, &grid, 2)?;
    out.v.iter_mut().for_each(|p| *p = ((Vec3::from(*p) - blood::CLEAR) * step + lo).to_array());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use manifold3d::Manifold;
    fn block(w: f64, d: f64, h: f64) -> Mesh {
        parts::output(&Manifold::cube(w, d, h, false), &Mesh::default(), 2).unwrap()
    }
    fn drop(m: &mut Mesh, gone: impl Fn([Vec3; 3]) -> bool) {
        let at = |k: u32| Vec3::from(m.v[k as usize]);
        let keep: Vec<_> = m.i.chunks_exact(3).map(|t| !gone([at(t[0]), at(t[1]), at(t[2])])).collect();
        m.i = m.i.chunks_exact(3).zip(&keep).filter(|k| *k.1).flat_map(|k| k.0.to_vec()).collect();
        m.paint.truncate(m.i.len() / 3);
    }
    #[test]
    fn open_box_can_be_cut_after_mending() {
        let mut m = block(40., 30., 20.);
        assert!(check(&m).is_null());
        drop(&mut m, |t| t.iter().all(|p| p.z > 19.9));
        assert!(parts::solid(&m).is_err());
        let r = check(&m);
        assert_eq!((r["open"].as_u64(), r["holes"].as_u64()), (Some(4), Some(1)));
        let fixed = close(&m).unwrap();
        assert!(check(&fixed).is_null());
        assert!((parts::solid(&fixed).unwrap().volume() - 24000.).abs() < 0.1);
    }
    #[test]
    fn rebuild_keeps_shape_and_colour() {
        // Two overlapping blocks as separate shells, one of them another colour.
        let mut m = block(40., 30., 20.);
        let other = block(10., 10., 40.);
        m.paint.fill(1);
        let base = m.v.len() as u32;
        m.v.extend(other.v.iter().map(|p| [p[0] + 15., p[1] + 10., p[2]]));
        m.i.extend(other.i.iter().map(|k| k + base));
        m.paint.extend(vec![3; other.paint.len()]);
        let r = rebuild(&m).unwrap();
        let body = parts::solid(&r).unwrap();
        assert!(parts::connected(&body) && check(&r).is_null());
        // The true union, grown by the known margin on every side.
        let grow = (step(&m) * blood::GROW) as f64;
        let area = 2. * (40. * 30. + 40. * 20. + 30. * 20.) + 4. * 10. * 20.;
        let want = 40. * 30. * 20. + 10. * 10. * 20. + area * grow;
        assert!((body.volume() - want).abs() < want * 0.004, "{} {want}", body.volume());
        let (lo, hi) = r.bounds();
        assert!((lo + grow as f32).length() < 0.05 && (hi - Vec3::new(40., 30., 40.) - grow as f32).length() < 0.05);
        for (t, c) in r.i.chunks_exact(3).zip(&r.paint) {
            let z = t.iter().map(|&k| r.v[k as usize][2]).sum::<f32>() / 3.;
            if z > 22. {
                assert_eq!(*c, 3);
            } else if z < 19. {
                assert_eq!(*c, 1);
            }
        }
        assert!(r.i.len() / 3 < 20000, "{}", r.i.len() / 3);
    }
    #[test]
    #[ignore]
    fn rebuild_library() {
        for f in std::env::var("VIG_MEND").unwrap().split(':') {
            let (m, _) = crate::model::load(f.as_ref()).unwrap();
            let t = std::time::Instant::now();
            let bad = check(&m);
            let checked = t.elapsed().as_millis();
            let closed = close(&m).unwrap();
            let one = parts::solid(&closed).map(|s| (s.volume(), s.decompose().len()));
            let t = std::time::Instant::now();
            let r = rebuild(&m).unwrap();
            let ms = t.elapsed().as_millis();
            let s = parts::solid(&r).unwrap();
            for b in s.decompose() {
                assert!(b.volume() / (step(&m) as f64).powi(3) > CRUMB * 0.9);
            }
            println!("REBUILD {f} check {checked} ms {bad} | raw solid {} closed {one:?} | rebuilt {} faces {ms} ms volume {:.1} bodies {}", parts::solid(&m).is_ok(), r.i.len() / 3, s.volume(), s.decompose().len());
            if let Ok(dir) = std::env::var("VIG_OUT") {
                let name = std::path::Path::new(f).file_stem().unwrap().to_string_lossy();
                for (tag, m) in [("raw", &m), ("closed", &closed), ("rebuilt", &r)] {
                    let mut b = vec![0u8; 80];
                    b.extend((m.i.len() as u32 / 3).to_le_bytes());
                    for t in m.i.chunks_exact(3) {
                        b.extend([0; 12]);
                        t.iter().for_each(|&k| m.v[k as usize].iter().for_each(|x| b.extend(x.to_le_bytes())));
                        b.extend([0; 2]);
                    }
                    std::fs::write(format!("{dir}/{name}-{tag}.stl"), b).unwrap();
                }
            }
        }
    }
}
