use super::{blood, model::Mesh, parts};
use anyhow::{Result, ensure};
use manifold3d::{CrossSection, Manifold};

/// A change made directly on the model. Shapes are centred on their own origin;
/// `matrix` (column-major 4x3) places them on the plate, model centre at 128, 128.
#[derive(serde::Deserialize)]
pub struct EditShape {
    pub index: usize,
    rotation: [f32; 3],
    /// 0 box, 1 cylinder, 2 drawn outline, 3 resize, 4 ball, 5 cone.
    kind: i32,
    #[serde(default)]
    cut: bool,
    /// Millimetres, or percent per axis when resizing.
    size: [f32; 3],
    #[serde(default)]
    matrix: [f64; 12],
    #[serde(default)]
    points: Vec<[f32; 2]>,
}
fn shape(op: &EditShape) -> Result<Manifold> {
    let [w, d, h] = op.size.map(f64::from);
    let body = match op.kind {
        4 => Manifold::sphere(1., 96).scale(w / 2., d / 2., h / 2.),
        // A cut points inwards, like a countersink.
        5 => Manifold::cylinder(h, !op.cut as i32 as f64, op.cut as i32 as f64, 96, true)
            .scale(w / 2., d / 2., 1.),
        _ => {
            let mut path = match op.kind {
                0 => vec![[0.; 2]; 4],
                1 => vec![[0.; 2]; 96],
                _ => op.points.clone(),
            };
            let area = blood::profile(op.kind, [op.size[0], op.size[1]], [0.; 2], &mut path);
            ensure!(area.abs() > 0.001, "Nét vẽ cần bao quanh một vùng.");
            if area < 0. {
                path.reverse();
            }
            let polygon: Vec<_> = path.iter().map(|p| p.map(f64::from)).collect();
            CrossSection::from_polygons(&[polygon])
                .extrude(h)
                .translate(0., 0., -h / 2.)
        }
    };
    Ok(body.transform(&op.matrix))
}
pub fn modify(src: &Mesh, op: &EditShape) -> Result<Mesh> {
    ensure!(
        op.rotation.iter().all(|v| v.is_finite()),
        "Góc xoay không hợp lệ"
    );
    let mut m = src.clone();
    m.orient(&src.v, op.rotation);
    if op.kind == 3 {
        // Files in metres or kilometres need very large factors. Bound the result instead.
        let f = op.size.map(|v| v / 100.);
        let (lo, hi) = m.bounds();
        let size = (hi - lo) * glam::Vec3::from(f);
        ensure!(
            f.iter().all(|v| *v > 0.) && (0.1..=1500.).contains(&size.max_element()),
            "Cỡ mới phải từ 0,1 đến 1500 mm."
        );
        let [x, y, z] = f;
        let old = std::mem::take(&mut m.v);
        blood::place(&old, [x, 0., 0., 0., y, 0., 0., 0., z, 0., 0., 0.], &mut m.v);
        return Ok(parts::print_pose(&m, 2));
    }
    ensure!(
        (0..=5).contains(&op.kind)
            && op.size.iter().all(|v| (0.01..=6000.).contains(v))
            && op.matrix.iter().all(|v| v.abs() < 10000.)
            && op.points.len() <= 1024
            && op.points.iter().flatten().all(|p| p.abs() < 2000.),
        "Kích thước không hợp lệ"
    );
    let shape = shape(op)?;
    let body = parts::solid(&m)?;
    ensure!(
        shape.intersection(&body).volume() > 0.00001,
        "Khối chưa chạm mẫu. Kéo khối vào mặt mẫu."
    );
    let result = if op.cut {
        body.difference(&shape)
    } else {
        body.union(&shape)
    };
    ensure!(
        (result.volume() - body.volume()).abs() > 0.00001 && parts::connected(&result),
        "Khối không đổi hình hoặc làm mẫu rời ra. Thử cỡ hay vị trí khác."
    );
    Ok(parts::print_pose(&parts::output(&result, &m, 2)?, 2))
}
#[test]
fn model_tools() {
    // 20 x 20 x 10 mm block. Its centre sits at 128, 128 on the plate.
    let blank = Manifold::cube(20., 20., 10., false);
    let m = parts::output(&blank, &Mesh::default(), 2).unwrap();
    let at = |z: f64| [1., 0., 0., 0., 1., 0., 0., 0., 1., 128., 128., z];
    let mut o = EditShape {
        index: 0,
        rotation: [0.; 3],
        kind: 0,
        cut: true,
        size: [4., 4., 12.],
        matrix: at(5.),
        points: vec![],
    };
    let vol = |op: &EditShape| parts::solid(&modify(&m, op).unwrap()).unwrap().volume();
    assert!((vol(&o) - 3840.).abs() < 0.1);
    o.kind = 1;
    assert!((vol(&o) - 3874.4).abs() < 0.3);
    o.kind = 2;
    o.points = vec![[0., 0.], [4., 0.], [0., 4.]];
    o.cut = false;
    o.size[2] = 3.;
    o.matrix = at(10.5);
    assert!((vol(&o) - 4016.).abs() < 0.1);
    o.matrix = at(20.);
    assert!(modify(&m, &o).is_err());
    // Half a ball above the top face, then a sideways hole through X.
    o.kind = 4;
    o.size = [6.; 3];
    o.matrix = at(10.);
    assert!((vol(&o) - 4056.5).abs() < 0.3);
    o.kind = 1;
    o.cut = true;
    o.size = [4., 4., 30.];
    o.matrix = [0., 0., -1., 0., 1., 0., 1., 0., 0., 128., 128., 5.];
    assert!((vol(&o) - 3748.8).abs() < 0.5);
    // A countersink widens towards the surface.
    o.kind = 5;
    o.size = [6., 6., 3.];
    o.matrix = at(8.5);
    assert!((vol(&o) - 3971.7).abs() < 0.3);
    o.kind = 3;
    o.size = [50.; 3];
    assert!((vol(&o) - 500.).abs() < 0.1);
    o.size = [100., 50., 200.];
    assert!((vol(&o) - 4000.).abs() < 0.1);
    for bad in [0., -50., f32::NAN, 1e6] {
        o.size[0] = bad;
        assert!(modify(&m, &o).is_err());
    }
}
