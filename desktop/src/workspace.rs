use crate::{import, model::Mesh};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};

#[derive(serde::Deserialize)]
pub struct Object {
    index: usize,
    center: [f32; 2],
    rotation: [f32; 3],
    slot: Option<u8>,
}
/// Models on the plates, with earlier versions of each one for undo.
#[derive(Default)]
pub struct Models {
    pub now: Vec<Arc<Mesh>>,
    old: Vec<Vec<Option<Arc<Mesh>>>>,
}
const KEEP: usize = 40;
impl Models {
    pub fn push(&mut self, m: Arc<Mesh>) {
        self.old.push(vec![Some(m.clone())]);
        self.now.push(m);
    }
    pub fn get(&self, index: usize) -> Result<&Arc<Mesh>> {
        self.now.get(index).context("Thiếu vật thể")
    }
    /// Store the next version. Versions count up from 0, the model as added.
    pub fn update(&mut self, index: usize, m: Mesh) -> Result<&Mesh> {
        self.get(index)?;
        let old = &mut self.old[index];
        self.now[index] = Arc::new(m);
        old.push(Some(self.now[index].clone()));
        if old.len() > KEEP {
            let last = old.len() - KEEP;
            old[last] = None;
        }
        Ok(&self.now[index])
    }
    pub fn restore(&mut self, index: usize, version: usize) -> Result<&Mesh> {
        self.now[index] = self
            .old
            .get(index)
            .and_then(|v| v.get(version)?.clone())
            .context("Bước này đã quá cũ để hoàn tác")?;
        Ok(&self.now[index])
    }
}
/// Recolour whole triangles. `base` first replaces a single AMS slot.
pub fn paint(m: &Mesh, base: Option<u8>, faces: &[(usize, u8)]) -> Result<Mesh> {
    let mut m = m.clone();
    if let Some(slot) = base {
        ensure!(slot < 4, "Sai khe AMS");
        m.paint.fill(slot);
    }
    for &(i, slot) in faces {
        ensure!(slot < 4 && i < m.paint.len(), "Sai dữ liệu cọ");
        m.paint[i] = slot;
    }
    Ok(m)
}
/// Fill the region around a face, up to folds sharper than `fold` degrees and other
/// colours. Returns the new mesh and the faces that changed.
pub fn fill(m: &Mesh, base: Option<u8>, face: usize, slot: u8, fold: Option<f64>) -> Result<(Mesh, Vec<u32>)> {
    ensure!(slot < 4 && face < m.paint.len() && fold.is_none_or(|a| (1. ..180.).contains(&a)), "Sai dữ liệu tô");
    let mut m = paint(m, base, &[])?;
    let (ids, keep) = crate::blood::weld(&m.v, &m.i);
    let v: Vec<_> = keep.iter().map(|&k| m.v[k as usize]).collect();
    let (lo, hi) = m.bounds();
    let faces = if m.paint[face] == slot {
        vec![]
    } else {
        crate::blood::region(&v, &ids, &m.paint, face, (hi - lo).max_element() as f64 * 0.01, fold)
    };
    faces.iter().for_each(|&f| m.paint[f as usize] = slot);
    Ok((m, faces))
}
/// `palette` holds the filaments in use; colours of a new file go to the closest.
pub fn append(data: &mut Models, paths: Vec<PathBuf>, palette: [[u8; 3]; 4]) -> Result<Value> {
    ensure!(
        paths.len() + data.now.len() <= 200,
        "Tối đa 200 vật thể trong một dự án."
    );
    let mut added = vec![];
    let mut names = vec![];
    for path in paths {
        let (mut m, _) = import::load(&path)?;
        let project = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("3mf"));
        if let Some(own) = m.palette.filter(|_| !project) {
            let to = import::closest(&own, &palette);
            m.paint.iter_mut().for_each(|c| *c = to[*c as usize]);
        }
        names.push(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        );
        added.push(Arc::new(m));
    }
    added.into_iter().for_each(|m| data.push(m));
    Ok(json!(names))
}
pub fn buffer(m: &Mesh) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(bytemuck::cast_slice(&[m.v.len() as u32, m.i.len() as u32]));
    data.extend_from_slice(bytemuck::cast_slice(&m.v));
    data.extend_from_slice(bytemuck::cast_slice(&m.i));
    data.extend_from_slice(&m.paint);
    data
}
pub fn compose(
    models: &[Arc<Mesh>],
    objects: &[Object],
    mut cfg: Value,
    palette: [[u8; 3]; 4],
) -> Result<(Mesh, Value)> {
    ensure!(
        !objects.is_empty() && objects.len() <= 48,
        "Chọn tấm có vật thể."
    );
    let mut mesh = Mesh {
        palette: Some(palette),
        custom: true,
        ..Default::default()
    };
    let mut rects: Vec<[f32; 4]> = vec![];
    let mut slots = vec![];
    let mut seen = std::collections::HashSet::new();
    for obj in objects {
        let src = models.get(obj.index).context("Không tìm thấy vật thể.")?;
        ensure!(
            seen.insert(obj.index)
                && obj.rotation.iter().all(|n| n.is_finite())
                && obj.slot.is_none_or(|s| s < 4),
            "Vật thể hoặc khe AMS không hợp lệ."
        );
        let mut m = Mesh::clone(src);
        m.orient(&src.v, obj.rotation);
        let (lo, hi) = m.bounds();
        let dx = obj.center[0] - 128.;
        let dy = obj.center[1] - 128.;
        let r = [lo.x + dx, lo.y + dy, hi.x + dx, hi.y + dy];
        ensure!(crate::blood::fits(r, hi.z), "Vật thể vượt vùng in A1.");
        for b in &rects {
            ensure!(
                crate::blood::separated(&r, b),
                "Cần cách nhau ít nhất 6 mm. Hãy tự xếp lại."
            );
        }
        rects.push(r);
        let base = mesh.v.len() as u32;
        let at = [1., 0., 0., 0., 1., 0., 0., 0., 1., dx, dy, 0.];
        crate::blood::place(&m.v, at, &mut mesh.v);
        crate::blood::rebase(&m.i, base, &mut mesh.i);
        if let Some(slot) = obj.slot {
            slots.push((mesh.paint.len(), m.paint.len(), slot));
            m.paint.fill(slot);
        } else if !m.paint.contains(&0) {
            // Painted all over without slot 1. Its inside follows the main colour,
            // or every layer would need a change for the infill.
            let mut faces = [0usize; 4];
            m.paint.iter().for_each(|&c| faces[c as usize] += 1);
            let main = (0..4).max_by_key(|&i| faces[i]).unwrap();
            slots.push((mesh.paint.len(), m.paint.len(), main as u8 + 4));
        }
        mesh.paint.extend(m.paint);
    }
    cfg["vig_object_slots"] = json!(slots);
    Ok((mesh, cfg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{a1, engine, model};
    fn cube() -> Mesh {
        let s = manifold3d::Manifold::cube(32., 16., 4., false);
        let (v, _, i) = s.to_mesh_f32();
        Mesh {
            v: v.chunks_exact(3).map(|q| [q[0], q[1], q[2]]).collect(),
            paint: vec![0; i.len() / 3],
            i,
            ..Default::default()
        }
    }
    fn item(index: usize, x: f32, slot: u8) -> Object {
        Object {
            index,
            center: [x, 128.],
            rotation: [0., 0., 90.],
            slot: Some(slot),
        }
    }
    #[test]
    fn a1_size_and_slot_roundtrip() {
        let cfg: Value = serde_json::from_str(include_str!("../../a1.json")).unwrap();
        let models = [cube(), cube()].map(Arc::new);
        let palette = [[70, 80, 90]; 4];
        let build = |list: &[Object]| compose(&models, list, cfg.clone(), palette);
        assert!(build(&[item(0, 7., 1)]).is_err());
        assert!(build(&[item(0, 249., 1)]).is_err());
        assert!(build(&[item(0, 50., 1), item(1, 70., 3)]).is_err());
        assert!(build(&[item(0, 100., 4)]).is_err());
        let (m, c) = build(&[item(0, 90., 2), item(1, 166., 3)]).unwrap();
        let (a, b) = m.bounds();
        assert!(
            (a.x - 82.).abs() < 0.001
                && (b.x - 174.).abs() < 0.001
                && (a.y - 112.).abs() < 0.001
                && (b.y - 144.).abs() < 0.001
                && a.z.abs() < 0.001
        );
        let file = std::env::temp_dir().join(format!("vig-models-{}.3mf", std::process::id()));
        model::save_mesh(&file, &m, &c).unwrap();
        let (round, config) = model::load(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(round.paint, m.paint);
        let p = engine::run(&round, &config).unwrap();
        let mut filled = 0;
        for line in p.layers.iter().flat_map(|l| &l.lines) {
            if matches!(line.kind, engine::Kind::Support | engine::Kind::Contact) {
                continue;
            }
            if matches!(line.kind, engine::Kind::Fill) {
                filled += 1
            }
            assert_eq!(line.slot, if line.a.x < 128. { 2 } else { 3 });
        }
        assert!(filled > 0);
        a1::validate(&p).unwrap();
    }
    // A piece in one colour must print in it completely, supports included.
    #[test]
    fn one_colour_never_swaps() {
        let mut cfg: Value = serde_json::from_str(include_str!("../../a1.json")).unwrap();
        cfg["enable_support"] = json!("1");
        let table = manifold3d::Manifold::cube(8., 8., 6., false)
            .union(&manifold3d::Manifold::cube(30., 12., 3., false).translate(0., 0., 6.));
        let mut m = crate::parts::output(&table, &Mesh::default(), 2).unwrap();
        m.paint.fill(2);
        m.seat();
        for slot in [None, Some(1)] {
            let object = Object { slot, ..item(0, 128., 0) };
            let (mesh, c) = compose(&[Arc::new(m.clone())], &[object], cfg.clone(), [[0; 3]; 4]).unwrap();
            let p = engine::run(&mesh, &c).unwrap();
            assert!(p.support_mm > 0.);
            let (swaps, used) = crate::geometry::changes(&p.layers);
            assert_eq!((swaps, used[slot.unwrap_or(2) as usize]), (0, true));
        }
    }
    #[test]
    fn versions_and_paint() {
        let mut data = Models::default();
        data.push(Arc::new(cube()));
        let red = paint(data.get(0).unwrap(), Some(1), &[(0, 3)]).unwrap();
        assert_eq!(red.paint[..2], [3, 1]);
        assert!(paint(&red, None, &[(99, 0)]).is_err() && paint(&red, Some(4), &[]).is_err());
        data.update(0, red).unwrap();
        assert_eq!(data.restore(0, 0).unwrap().paint[0], 0);
        assert_eq!(data.restore(0, 1).unwrap().paint[0], 3);
        for _ in 0..KEEP {
            data.update(0, cube()).unwrap();
        }
        // The original always stays reachable, unlike the oldest edits.
        assert!(data.restore(0, 0).is_ok() && data.restore(0, 1).is_err());
        assert!(data.update(1, cube()).is_err());
    }
    #[test]
    #[ignore]
    fn import_two_models() {
        let mut data = Models::default();
        let names = append(
            &mut data,
            vec![
                "../../Nhim-Chibi/Nhim-Chibi.stl".into(),
                "../../Nhim-A1/VigStudio-7-manh/02-Đầu.3mf".into(),
            ],
            [[255; 3]; 4],
        )
        .unwrap();
        assert_eq!(names.as_array().unwrap().len(), 2);
        let cfg: Value = serde_json::from_str(include_str!("../../a1.json")).unwrap();
        let (m, c) = compose(
            &data.now,
            &[item(0, 83., 2), item(1, 166., 3)],
            cfg,
            [[255, 255, 255], [44, 48, 63], [245, 96, 87], [55, 135, 238]],
        )
        .unwrap();
        let p = engine::run(&m, &c).unwrap();
        println!("{} layers, {} floating", p.layers.len(), p.floating.len());
        for line in p.layers.iter().flat_map(|l| &l.lines) {
            if !matches!(line.kind, engine::Kind::Support | engine::Kind::Contact) {
                assert_eq!(line.slot, if line.a.x < 128. { 2 } else { 3 })
            }
        }
    }
}
