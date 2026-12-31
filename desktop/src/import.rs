//! Coloured meshes: OBJ with materials or vertex colours, and binary glTF.
use super::{blood, model::{self, Mesh}};
use anyhow::{Context, Result, bail, ensure};
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;
use std::{collections::HashMap, io::Cursor, path::Path, sync::Arc};

/// Faces a textured mesh may be cut into, so its picture keeps its shape.
const MOST: usize = 1_200_000;
struct Image {
    size: [usize; 2],
    rgb: Vec<u8>,
}
#[derive(Clone, Default)]
struct Material {
    /// Linear.
    tint: Option<[f32; 3]>,
    image: Option<Arc<Image>>,
    wrap: [usize; 2],
}
#[derive(Default)]
struct Raw {
    faces: Vec<blood::Corners>,
    material: Vec<u32>,
    /// Linear vertex colour, averaged per face. Empty if the file has none.
    shade: Vec<[f32; 3]>,
    materials: Vec<Material>,
}
/// Any supported file. Colours come back as slots 1 to 4 and their palette.
pub fn load(path: &Path) -> Result<(Mesh, Value)> {
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let raw = match kind.as_str() {
        "obj" => obj(path)?,
        "glb" => glb(&std::fs::read(path)?)?,
        "stl" | "3mf" => return model::load(path),
        _ => bail!("Chọn tệp STL, 3MF, OBJ hoặc GLB."),
    };
    Ok((finish(raw)?, serde_json::from_str(include_str!("../../a1.json"))?))
}
fn linear(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}
fn byte(x: f32) -> u8 {
    let s = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1. / 2.4) - 0.055 };
    (s * 255.).round().clamp(0., 255.) as u8
}
/// For each of these colours, the slot of `palette` that looks most like it.
pub fn closest(own: &[[u8; 3]], palette: &[[u8; 3]]) -> Vec<u8> {
    let lab = |c: &[[u8; 3]]| blood::lab(&c.iter().map(|c| c.map(|x| linear(x as f32 / 255.))).collect::<Vec<_>>());
    let goal: Vec<Vec3> = lab(palette).into_iter().map(Vec3::from).collect();
    let near = |c: Vec3| (0..goal.len()).min_by(|&a, &b| goal[a].distance(c).total_cmp(&goal[b].distance(c)));
    lab(own).into_iter().map(|c| near(c.into()).unwrap_or(0) as u8).collect()
}
fn finish(mut raw: Raw) -> Result<Mesh> {
    ensure!(!raw.faces.is_empty(), "Tệp không có mặt nào. Có thể tệp tải về bị thiếu; hãy tải lại.");
    ensure!(raw.faces.len() <= 6_000_000, "Mẫu có quá nhiều mặt.");
    ensure!(raw.faces.iter().flatten().flatten().all(|x| x.abs() < 1e7), "Tọa độ trong tệp không hợp lệ.");
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for p in raw.faces.iter().flatten() {
        let p = Vec3::new(p[0], p[1], p[2]);
        (lo, hi) = (lo.min(p), hi.max(p));
    }
    let long = (hi - lo).max_element();
    ensure!(long > 0., "Mẫu không có kích thước.");
    if raw.materials.iter().any(|m| m.image.is_some()) {
        let mut most = long as f64 / 256.;
        let mut tries = 0;
        while raw.faces.len() < MOST && tries < 12 {
            if let Some((faces, from)) = blood::refine(&raw.faces, most, MOST) {
                raw.material = from.iter().map(|&f| raw.material[f as usize]).collect();
                if !raw.shade.is_empty() {
                    raw.shade = from.iter().map(|&f| raw.shade[f as usize]).collect();
                }
                raw.faces = faces;
                break;
            }
            most *= 1.4;
            tries += 1;
        }
    }
    // Both formats are drawn with Y up.
    let corners: Vec<[f32; 3]> = raw.faces.iter().flatten().map(|p| [p[0], -p[2], p[1]]).collect();
    let (i, keep) = blood::weld(&corners, &(0..corners.len() as u32).collect::<Vec<_>>());
    let mut m = Mesh { v: keep.iter().map(|&k| corners[k as usize]).collect(), i, ..Default::default() };
    drop(corners);
    m.paint = vec![0; raw.faces.len()];
    if let Some(rgb) = colours(&raw) {
        // A file made for a few filaments keeps its faces as they are.
        let key = |c: &[f32; 3]| c.map(byte);
        let mut few: Vec<([u8; 3], usize)> = vec![];
        for c in &rgb {
            let c = key(c);
            match few.iter_mut().find(|f| f.0 == c) {
                Some(f) => f.1 += 1,
                None => few.push((c, 1)),
            }
            if few.len() > 4 {
                break;
            }
        }
        few.sort_by_key(|f| std::cmp::Reverse(f.1));
        if few.len() <= 4 {
            m.paint = rgb.iter().map(|c| few.iter().position(|f| f.0 == key(c)).unwrap() as u8).collect();
        } else {
            m.paint = blood::palette(&m.v, &m.i, &blood::lab(&rgb), (long as f64 * 0.006).powi(2));
        }
        let mut sum = [[0f64; 4]; 4];
        for ((c, slot), t) in rgb.iter().zip(&m.paint).zip(m.i.chunks_exact(3)) {
            let [a, b, d] = [0, 1, 2].map(|k| Vec3::from(m.v[t[k] as usize]));
            let area = (b - a).cross(d - a).length() as f64 + 1e-12;
            let s = &mut sum[*slot as usize];
            (0..3).for_each(|k| s[k] += c[k] as f64 * area);
            s[3] += area;
        }
        let spare = [[255, 255, 255], [30, 30, 32], [215, 40, 40], [60, 140, 230]];
        m.palette = Some(std::array::from_fn(|k| match sum[k] {
            [.., 0.] => spare[k],
            [r, g, b, a] => [r, g, b].map(|x| byte((x / a) as f32)),
        }));
        m.custom = true;
    }
    m.seat();
    Ok(m)
}
/// Linear colour per face, or None when the file says nothing about colour.
fn colours(raw: &Raw) -> Option<Vec<[f32; 3]>> {
    if raw.shade.is_empty() && raw.materials.iter().all(|m| m.tint.is_none() && m.image.is_none()) {
        return None;
    }
    let mut out: Vec<[f32; 3]> = raw.material.iter().map(|&k| raw.materials.get(k as usize).and_then(|m| m.tint).unwrap_or([1.; 3])).collect();
    for (k, m) in raw.materials.iter().enumerate() {
        let Some(image) = &m.image else { continue };
        let own: Vec<usize> = (0..out.len()).filter(|&f| raw.material[f] as usize == k).collect();
        let uv: Vec<[f32; 6]> = own.iter().map(|&f| { let t = &raw.faces[f]; [t[0][3], t[0][4], t[1][3], t[1][4], t[2][3], t[2][4]] }).collect();
        for (f, c) in own.into_iter().zip(blood::sample(&uv, &image.rgb, image.size, m.wrap)) {
            (0..3).for_each(|k| out[f][k] *= c[k]);
        }
    }
    for (c, s) in out.iter_mut().zip(&raw.shade) {
        (0..3).for_each(|k| c[k] *= s[k]);
    }
    Some(out)
}
fn decode(data: &[u8]) -> Result<Image> {
    let (w, h, n, px) = if data.starts_with(b"\x89PNG") {
        let mut d = png::Decoder::new(Cursor::new(data));
        d.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = d.read_info()?;
        let mut buf = vec![0; r.output_buffer_size().context("Ảnh quá lớn")?];
        let info = r.next_frame(&mut buf)?;
        (info.width as usize, info.height as usize, info.color_type.samples(), buf)
    } else if data.starts_with(&[0xff, 0xd8]) {
        use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
        let px = d.decode()?;
        let (w, h) = d.dimensions().context("Ảnh hỏng")?;
        (w, h, 3, px)
    } else {
        bail!("Ảnh màu trong tệp không phải PNG hoặc JPEG.")
    };
    ensure!(w * h > 0 && px.len() >= w * h * n, "Ảnh màu trong tệp bị hỏng.");
    // One or two channels are grey, with or without transparency.
    let rgb = px[..w * h * n].chunks_exact(n).flat_map(|p| if n < 3 { [p[0]; 3] } else { [p[0], p[1], p[2]] }).collect();
    Ok(Image { size: [w, h], rgb })
}
// ---------------------------------------------------------------------------
fn obj(path: &Path) -> Result<Raw> {
    ensure!(path.metadata()?.len() < 1_500_000_000, "OBJ quá lớn");
    let data = std::fs::read(path)?;
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut raw = Raw { materials: vec![Material::default()], ..Default::default() };
    let mut names: HashMap<String, u32> = HashMap::new();
    let (mut v, mut c, mut uv) = (vec![], vec![], vec![]);
    let mut now = 0;
    let mut shaded = false;
    let mut ring: Vec<(usize, Option<usize>)> = vec![];
    for line in data.split(|&b| b == b'\n') {
        let line = line.trim_ascii();
        let (key, rest) = line.split_at(line.iter().position(u8::is_ascii_whitespace).unwrap_or(line.len()));
        let text = || String::from_utf8_lossy(rest.trim_ascii()).into_owned();
        let numbers = || -> Result<Vec<f32>> {
            std::str::from_utf8(rest)?.split_ascii_whitespace().map(|x| x.parse().context("Số trong OBJ không hợp lệ")).collect()
        };
        match key {
            b"v" => {
                let n = numbers()?;
                ensure!(n.len() >= 3, "Thiếu tọa độ trong OBJ");
                v.push([n[0], n[1], n[2]]);
                // Colours after the position are common, though not in the standard.
                shaded |= n.len() >= 6;
                c.push(if n.len() >= 6 { [n[3], n[4], n[5]].map(|x| linear(x.clamp(0., 1.))) } else { [1.; 3] });
            }
            b"vt" => {
                let n = numbers()?;
                uv.push([n.first().copied().unwrap_or(0.), 1. - n.get(1).copied().unwrap_or(0.)]);
            }
            b"f" => {
                ring.clear();
                for w in std::str::from_utf8(rest)?.split_ascii_whitespace() {
                    let mut w = w.split('/');
                    let mut index = |len: usize| -> Result<Option<usize>> {
                        let Some(w) = w.next().filter(|w| !w.is_empty()) else { return Ok(None) };
                        let k: i64 = w.parse().context("Mặt trong OBJ không hợp lệ")?;
                        let k = if k < 0 { len as i64 + k } else { k - 1 };
                        ensure!(k >= 0 && (k as usize) < len, "Mặt trong OBJ trỏ tới đỉnh không có");
                        Ok(Some(k as usize))
                    };
                    ring.push((index(v.len())?.context("Mặt trong OBJ thiếu đỉnh")?, index(uv.len())?));
                }
                for k in 2..ring.len() {
                    let t = [ring[0], ring[k - 1], ring[k]];
                    raw.faces.push(t.map(|(p, q)| {
                        let ([x, y, z], [a, b]) = (v[p], q.map_or([0.; 2], |q| uv[q]));
                        [x, y, z, a, b]
                    }));
                    raw.material.push(now);
                    raw.shade.push([0, 1, 2].map(|k| t.iter().map(|q| c[q.0][k]).sum::<f32>() / 3.));
                }
            }
            b"usemtl" => {
                now = *names.entry(text()).or_insert_with(|| {
                    raw.materials.push(Material::default());
                    raw.materials.len() as u32 - 1
                })
            }
            b"mtllib" => {
                // A missing library only costs the colour.
                if let Ok(lib) = std::fs::read(dir.join(text())) {
                    mtl(&String::from_utf8_lossy(&lib), dir, &mut names, &mut raw.materials)?
                }
            }
            _ => {}
        }
    }
    if !shaded {
        raw.shade.clear();
    }
    Ok(raw)
}
fn mtl(text: &str, dir: &Path, names: &mut HashMap<String, u32>, all: &mut Vec<Material>) -> Result<()> {
    let mut now = None;
    for line in text.lines() {
        let line = line.trim();
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if key == "newmtl" {
            now = Some(*names.entry(rest.into()).or_insert_with(|| {
                all.push(Material::default());
                all.len() as u32 - 1
            }) as usize);
        }
        let Some(m) = now.map(|k| &mut all[k]) else { continue };
        if key == "Kd" {
            let n: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            if n.len() >= 3 {
                m.tint = Some([n[0], n[1], n[2]].map(|x| linear(x.clamp(0., 1.))));
            }
        } else if key == "map_Kd" {
            // Options come first; the name may hold spaces.
            let file = [rest, rest.rsplit(' ').next().unwrap_or(rest)].into_iter().map(|f| dir.join(f.replace('\\', "/"))).find(|f| f.is_file());
            if let Some(file) = file {
                m.image = Some(Arc::new(decode(&std::fs::read(file)?)?));
                // Exporters write a grey Kd beside a picture that already has the colour.
                m.tint = None;
            }
        }
    }
    for m in all.iter_mut().filter(|m| m.image.is_some()) {
        m.tint = None;
    }
    Ok(())
}
// ---------------------------------------------------------------------------
struct Glb<'a> {
    json: Value,
    bin: &'a [u8],
}
impl Glb<'_> {
    fn view(&self, index: &Value) -> Result<(&[u8], usize)> {
        let v = &self.json["bufferViews"][index.as_u64().context("GLB thiếu dữ liệu")? as usize];
        ensure!(v["extensions"].is_null(), "GLB này nén lưới. Hãy xuất lại, tắt nén Draco hoặc Meshopt.");
        ensure!(v["buffer"].as_u64() == Some(0), "GLB dùng dữ liệu nằm ngoài tệp.");
        let at = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = v["byteLength"].as_u64().context("GLB thiếu dữ liệu")? as usize;
        let data = self.bin.get(at..at.saturating_add(len)).context("GLB bị thiếu dữ liệu. Hãy tải lại tệp.")?;
        Ok((data, v["byteStride"].as_u64().unwrap_or(0) as usize))
    }
    /// Numbers of an accessor, integers scaled to 0..1 when normalised.
    fn read<const N: usize>(&self, index: &Value) -> Result<Vec<[f64; N]>> {
        let a = &self.json["accessors"][index.as_u64().context("GLB thiếu dữ liệu")? as usize];
        ensure!(a["sparse"].is_null(), "GLB dùng dữ liệu thưa, chưa đọc được.");
        let count = a["count"].as_u64().context("GLB thiếu dữ liệu")? as usize;
        let have = match a["type"].as_str() { Some("SCALAR") => 1, Some("VEC2") => 2, Some("VEC3") => 3, Some("VEC4") => 4, _ => 0 };
        ensure!(have >= N && count < 30_000_000, "GLB có dữ liệu lạ.");
        let kind = a["componentType"].as_u64().unwrap_or(0);
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => bail!("GLB có kiểu số lạ.") };
        let norm = a["normalized"].as_bool() == Some(true);
        let (data, stride) = self.view(&a["bufferView"]).context("GLB không kèm dữ liệu lưới, có thể đã nén Draco.")?;
        let stride = if stride == 0 { size * have } else { stride };
        let from = a["byteOffset"].as_u64().unwrap_or(0) as usize;
        ensure!(count == 0 || from + stride * (count - 1) + size * N <= data.len(), "GLB bị thiếu dữ liệu. Hãy tải lại tệp.");
        Ok((0..count)
            .map(|k| {
                std::array::from_fn(|c| {
                    let b = &data[from + k * stride + c * size..];
                    let (x, top) = match kind {
                        5120 => (b[0] as i8 as f64, 127.),
                        5121 => (b[0] as f64, 255.),
                        5122 => (i16::from_le_bytes([b[0], b[1]]) as f64, 32767.),
                        5123 => (u16::from_le_bytes([b[0], b[1]]) as f64, 65535.),
                        5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64, 4294967295.),
                        _ => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64, 1.),
                    };
                    if norm { (x / top).max(-1.) } else { x }
                })
            })
            .collect())
    }
    fn material(&self, m: &Value, images: &mut HashMap<u64, Arc<Image>>) -> Result<Material> {
        let p = &m["pbrMetallicRoughness"];
        let mut out = Material { tint: floats(&p["baseColorFactor"]), ..Default::default() };
        let t = &self.json["textures"][p["baseColorTexture"]["index"].as_u64().unwrap_or(u64::MAX) as usize];
        if let Some(k) = t["source"].as_u64() {
            if !images.contains_key(&k) {
                let (data, _) = self.view(&self.json["images"][k as usize]["bufferView"])?;
                images.insert(k, Arc::new(decode(data)?));
            }
            out.image = images.get(&k).cloned();
            let s = &self.json["samplers"][t["sampler"].as_u64().unwrap_or(u64::MAX) as usize];
            out.wrap = ["wrapS", "wrapT"].map(|k| match s[k].as_u64() { Some(33071) => 1, Some(33648) => 2, _ => 0 });
        }
        Ok(out)
    }
    fn node(&self, index: usize, parent: Mat4, depth: usize, raw: &mut Raw) -> Result<()> {
        ensure!(depth < 64, "GLB có cây vật thể lặp vòng.");
        let n = &self.json["nodes"][index];
        let own = if let Some(m) = floats::<16>(&n["matrix"]) {
            Mat4::from_cols_array(&m)
        } else {
            Mat4::from_scale_rotation_translation(
                floats(&n["scale"]).unwrap_or([1.; 3]).into(),
                Quat::from_array(floats(&n["rotation"]).unwrap_or([0., 0., 0., 1.])),
                floats(&n["translation"]).unwrap_or([0.; 3]).into(),
            )
        };
        let at = parent * own;
        if let Some(mesh) = n["mesh"].as_u64() {
            for p in self.json["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
                self.primitive(p, at, raw)?;
            }
        }
        for c in n["children"].as_array().into_iter().flatten() {
            self.node(c.as_u64().unwrap_or(u64::MAX) as usize, at, depth + 1, raw)?;
        }
        Ok(())
    }
    fn primitive(&self, p: &Value, at: Mat4, raw: &mut Raw) -> Result<()> {
        // Points and lines have no surface.
        if p["mode"].as_u64().unwrap_or(4) < 4 {
            return Ok(());
        }
        ensure!(p["mode"].as_u64().unwrap_or(4) == 4, "GLB dùng dải tam giác, chưa đọc được.");
        let a = &p["attributes"];
        let v: Vec<[f64; 3]> = self.read(&a["POSITION"])?;
        let v: Vec<Vec3> = v.iter().map(|p| at.transform_point3(Vec3::from(p.map(|x| x as f32)))).collect();
        let material = p["material"].as_u64().map_or(0, |k| k as u32 + 1);
        let map = &self.json["materials"][material.wrapping_sub(1) as usize]["pbrMetallicRoughness"]["baseColorTexture"];
        let set = map["texCoord"].as_u64().unwrap_or(0);
        let uv: Vec<[f64; 2]> = match &a[format!("TEXCOORD_{set}")] { Value::Null => vec![[0.; 2]; v.len()], t => self.read(t)? };
        let shade: Option<Vec<[f64; 3]>> = match &a["COLOR_0"] { Value::Null => None, c => Some(self.read(c)?) };
        ensure!(uv.len() == v.len() && shade.as_ref().is_none_or(|s| s.len() == v.len()), "GLB có dữ liệu lệch nhau.");
        let i: Vec<u32> = match &p["indices"] {
            Value::Null => (0..v.len() as u32).collect(),
            i => self.read::<1>(i)?.iter().map(|k| k[0] as u32).collect(),
        };
        ensure!(i.iter().all(|&k| (k as usize) < v.len()), "GLB có mặt trỏ tới đỉnh không có.");
        let turn = &map["extensions"]["KHR_texture_transform"];
        let [ox, oy] = floats(&turn["offset"]).unwrap_or([0.; 2]);
        let [sx, sy] = floats(&turn["scale"]).unwrap_or([1.; 2]);
        let (sin, cos) = (turn["rotation"].as_f64().unwrap_or(0.) as f32).sin_cos();
        if shade.is_some() || !raw.shade.is_empty() {
            raw.shade.resize(raw.faces.len(), [1.; 3]);
        }
        let flip = at.determinant() < 0.;
        for t in i.chunks_exact(3) {
            let t = if flip { [t[0], t[2], t[1]] } else { [t[0], t[1], t[2]] }.map(|k| k as usize);
            raw.faces.push(t.map(|k| {
                let (p, [u, w]) = (v[k], uv[k].map(|x| x as f32));
                let (u, w) = (u * sx, w * sy);
                [p.x, p.y, p.z, u * cos + w * sin + ox, w * cos - u * sin + oy]
            }));
            raw.material.push(material);
            if let Some(s) = &shade {
                raw.shade.push([0, 1, 2].map(|c| (t.iter().map(|&k| s[k][c]).sum::<f64>() / 3.) as f32));
            }
        }
        if !raw.shade.is_empty() {
            raw.shade.resize(raw.faces.len(), [1.; 3]);
        }
        Ok(())
    }
}
fn floats<const N: usize>(v: &Value) -> Option<[f32; N]> {
    let v = v.as_array()?;
    (v.len() >= N && v.iter().all(Value::is_number)).then(|| std::array::from_fn(|k| v[k].as_f64().unwrap() as f32))
}
fn glb(data: &[u8]) -> Result<Raw> {
    let word = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    ensure!(data.starts_with(b"glTF") && word(4) == Some(2), "Tệp không phải GLB phiên bản 2.");
    let mut parts = [None, None];
    let mut at = 12;
    while let (Some(len), Some(kind)) = (word(at), word(at + 4)) {
        let body = data.get(at + 8..at + 8 + len).context("GLB bị cắt cụt. Hãy tải lại tệp.")?;
        match kind {
            0x4e4f534a => parts[0] = parts[0].or(Some(body)),
            0x004e4942 => parts[1] = parts[1].or(Some(body)),
            _ => {}
        }
        at += 8 + len;
    }
    let g = Glb { json: serde_json::from_slice(parts[0].context("GLB thiếu phần mô tả")?)?, bin: parts[1].unwrap_or(&[]) };
    let mut raw = Raw { materials: vec![Material::default()], ..Default::default() };
    let mut images = HashMap::new();
    for m in g.json["materials"].as_array().into_iter().flatten() {
        raw.materials.push(g.material(m, &mut images)?);
    }
    let scene = &g.json["scenes"][g.json["scene"].as_u64().unwrap_or(0) as usize]["nodes"];
    for n in scene.as_array().context("GLB không có cảnh")? {
        g.node(n.as_u64().unwrap_or(u64::MAX) as usize, Mat4::IDENTITY, 0, &mut raw)?;
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("vig-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn picture(w: u32, h: u32, at: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgb);
        let px: Vec<u8> = (0..w * h).flat_map(|k| at(k % w, k / w)).collect();
        e.write_header().unwrap().write_image_data(&px).unwrap();
        out
    }
    /// A 10 mm cube with four corners per side, Y up. Each side shows the whole picture.
    const CUBE: [[f32; 3]; 8] = [[0., 0., 0.], [10., 0., 0.], [10., 10., 0.], [0., 10., 0.], [0., 0., 10.], [10., 0., 10.], [10., 10., 10.], [0., 10., 10.]];
    const SIDES: [[usize; 4]; 6] = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [2, 3, 7, 6], [1, 2, 6, 5], [0, 4, 7, 3]];
    /// Faces per slot around a height, after loading.
    fn near(m: &Mesh, z: f32) -> Vec<u8> {
        let mid = |t: &[u32]| t.iter().map(|&k| m.v[k as usize][2]).sum::<f32>() / 3.;
        let mut s: Vec<u8> = m.i.chunks_exact(3).zip(&m.paint).filter(|(t, _)| (mid(t) - z).abs() < 0.3).map(|x| *x.1).collect();
        s.sort();
        s.dedup();
        s
    }
    #[test]
    fn obj_takes_materials_pictures_and_vertex_colours() {
        let dir = folder("obj");
        let cube = |extra: fn([f32; 3]) -> String| CUBE.iter().map(|p| format!("v {} {} {}{}\n", p[0], p[1], p[2], extra(*p))).collect::<String>();
        let side = |s: &[usize; 4]| format!("f {}\n", s.iter().enumerate().map(|(k, v)| format!("{}/{}", v + 1, k + 1)).collect::<Vec<_>>().join(" "));
        let uv = "vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n";
        // Two plain materials, one of them on a single side.
        std::fs::write(dir.join("two.mtl"), "newmtl red one\nKd 1 0 0\nnewmtl b\nKd 0 0 1\n").unwrap();
        let faces: String = SIDES.iter().enumerate().map(|(k, s)| format!("usemtl {}\n{}", if k == 3 { "red one" } else { "b" }, side(s))).collect();
        std::fs::write(dir.join("two.obj"), format!("mtllib two.mtl\n{}{uv}{faces}", cube(|_| String::new()))).unwrap();
        let (m, _) = load(&dir.join("two.obj")).unwrap();
        assert_eq!((m.i.len(), m.v.len()), (36, 8));
        assert_eq!(m.palette.unwrap()[..2], [[0, 0, 255], [255, 0, 0]]);
        // Side 3 faces along Y in the file, which is up on the plate.
        assert_eq!((near(&m, 10.), near(&m, 0.)), (vec![1], vec![0]));
        assert!(m.mend().1.inverted == 0 && m.mend().1.open == 0);
        // A picture split into a green and a white half, on a cube of twelve faces.
        std::fs::write(dir.join("half pic.png"), picture(64, 64, |_, y| if y < 32 { [0, 160, 60] } else { [250, 250, 250] })).unwrap();
        std::fs::write(dir.join("pic.mtl"), "newmtl a\nKd 0.8 0.8 0.8\nmap_Kd half pic.png\n").unwrap();
        let faces: String = SIDES.iter().map(side).collect();
        std::fs::write(dir.join("pic.obj"), format!("mtllib pic.mtl\nusemtl a\n{}{uv}{faces}", cube(|_| String::new()))).unwrap();
        let (m, _) = load(&dir.join("pic.obj")).unwrap();
        assert!(m.paint.len() > 10_000 && m.mend().1.open == 0);
        // Side 1 stands upright: the top of the picture is the top of the cube.
        let front: Vec<_> = m.i.chunks_exact(3).zip(&m.paint).filter(|(t, _)| t.iter().all(|&k| m.v[k as usize][1] < 123.01)).collect();
        let green = m.palette.unwrap().iter().position(|c| c[0] < 60).unwrap() as u8;
        let right = front.iter().filter(|(t, c)| (t.iter().map(|&k| m.v[k as usize][2]).sum::<f32>() / 3. > 5.) == (**c == green)).count();
        assert!(front.len() > 1000 && right as f64 > front.len() as f64 * 0.98, "{right}/{}", front.len());
        // Vertex colours, no materials at all.
        std::fs::write(dir.join("v.obj"), format!("{}{uv}{faces}", cube(|p| if p[1] > 5. { " 1 1 0".into() } else { " 0 0 0".into() }))).unwrap();
        assert!(load(&dir.join("v.obj")).unwrap().0.palette.is_some());
        // No colour, and a download that stopped before the faces.
        std::fs::write(dir.join("n.obj"), format!("{}{uv}{faces}", cube(|_| String::new()))).unwrap();
        let (m, _) = load(&dir.join("n.obj")).unwrap();
        assert!(m.palette.is_none() && m.paint == vec![0; 12]);
        std::fs::write(dir.join("cut.obj"), cube(|_| String::new())).unwrap();
        assert!(load(&dir.join("cut.obj")).err().unwrap().to_string().contains("tải lại"));
        std::fs::write(dir.join("bad.obj"), "v 0 0 0\nf 1 2 3\n").unwrap();
        assert!(load(&dir.join("bad.obj")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn glb_takes_nodes_pictures_and_factors() {
        let pic = picture(8, 8, |x, _| if x < 4 { [200, 30, 30] } else { [240, 240, 240] });
        let mut bin: Vec<u8> = vec![];
        for s in &SIDES {
            s.iter().for_each(|&k| CUBE[k].iter().for_each(|x| bin.extend(x.to_le_bytes())));
        }
        for _ in &SIDES {
            [0f32, 0., 1., 0., 1., 1., 0., 1.].iter().for_each(|x| bin.extend(x.to_le_bytes()));
        }
        (0..6u16).for_each(|s| [0, 1, 2, 0, 2, 3].iter().for_each(|k| bin.extend((s * 4 + k).to_le_bytes())));
        bin.extend(&pic);
        bin.resize(bin.len().next_multiple_of(4), 0);
        // The second copy is mirrored, moved aside and plain blue.
        let json = serde_json::json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
            "nodes":[{"children":[1,2]},{"mesh":0},{"mesh":1,"scale":[-1,1,1],"translation":[30,0,0]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"indices":2,"material":0}]},{"primitives":[{"attributes":{"POSITION":0},"indices":2,"material":1}]}],
            "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}},{"pbrMetallicRoughness":{"baseColorFactor":[0,0,1,1]}}],
            "textures":[{"source":0}],"images":[{"bufferView":3,"mimeType":"image/png"}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":24,"type":"VEC3"},{"bufferView":1,"componentType":5126,"count":24,"type":"VEC2"},{"bufferView":2,"componentType":5123,"count":36,"type":"SCALAR"}],
            "bufferViews":[{"buffer":0,"byteLength":288},{"buffer":0,"byteOffset":288,"byteLength":192},{"buffer":0,"byteOffset":480,"byteLength":72},{"buffer":0,"byteOffset":552,"byteLength":pic.len()}],
            "buffers":[{"byteLength":bin.len()}]});
        let mut text = serde_json::to_vec(&json).unwrap();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut file = b"glTF\x02\0\0\0".to_vec();
        file.extend((28 + text.len() as u32 + bin.len() as u32).to_le_bytes());
        for (kind, part) in [(0x4e4f534au32, &text), (0x004e4942, &bin)] {
            file.extend((part.len() as u32).to_le_bytes());
            file.extend(kind.to_le_bytes());
            file.extend(part);
        }
        let dir = folder("glb");
        let path = dir.join("a.GLB");
        std::fs::write(&path, &file).unwrap();
        let (m, _) = load(&path).unwrap();
        let (lo, hi) = m.bounds();
        assert!((hi - lo - Vec3::new(30., 10., 10.)).length() < 1e-3);
        let r = m.mend().1;
        assert_eq!((r.open, r.inverted, r.shells), (0, 0, 2));
        let p = m.palette.unwrap();
        let has = |want: [i32; 3]| p.iter().any(|c| (0..3).all(|k| (c[k] as i32 - want[k]).abs() < 12));
        assert!(has([200, 30, 30]) && has([240, 240, 240]) && has([0, 0, 255]), "{p:?}");
        // Every way of cutting the file short gives an error, never a crash.
        for n in (0..file.len()).step_by(37) {
            assert!(glb(&file[..n]).is_err());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn added_colours_go_to_the_closest_filament() {
        let own = [[219, 194, 182], [58, 35, 29], [137, 163, 175], [217, 126, 127]];
        assert_eq!(closest(&own, &[[255, 255, 255], [25, 25, 28], [225, 35, 55], [70, 190, 240]]), [0, 1, 3, 2]);
    }
    /// How far a fill spreads from random places on a figurine, by fold angle.
    #[test]
    #[ignore]
    fn fill_spread() {
        let dir = std::env::var("VIG_CHIBI").unwrap();
        let (m, _) = load(Path::new(&format!("{dir}/Hyper3D-LOD0.glb"))).unwrap();
        let n = m.paint.len();
        for fold in [20., 35., 50., 65., 80., 100.] {
            let t = std::time::Instant::now();
            let mut share: Vec<(f64, u8)> = (0..15).map(|k| {
                let f = (k * 7919 * 97 + 1234) % n;
                let slot = m.paint[f];
                let (_, faces) = crate::workspace::fill(&m, None, f, (slot + 1) % 4, Some(fold)).unwrap();
                let own = m.paint.iter().filter(|c| **c == slot).count();
                ((1000. * faces.len() as f64 / own as f64).round() / 10., slot)
            }).collect();
            share.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("SPREAD {fold} {:?} each {share:?}", t.elapsed() / 15);
        }
    }
    #[test]
    #[ignore]
    fn colours_match_hand_sorted() {
        let dir = std::env::var("VIG_CHIBI").unwrap();
        let t = std::time::Instant::now();
        let (a, _) = load(Path::new(&format!("{dir}/Hyper3D-LOD0.glb"))).unwrap();
        println!("AUTO {:?} {} faces {:?} palette {:?}", t.elapsed(), a.paint.len(), a.bounds(), a.palette);
        let (b, _) = load(Path::new(&format!("{dir}/Hyper3D-Nhim-4-mau.glb"))).unwrap();
        println!("HAND {} faces {:?} palette {:?}", b.paint.len(), b.bounds(), b.palette);
        let cell = |m: &Mesh, (lo, hi): (Vec3, Vec3), t: &[u32]| {
            let s = 250. / (hi - lo).z;
            let p: Vec3 = t.iter().map(|&k| Vec3::from(m.v[k as usize])).sum::<Vec3>() / 3.;
            ((p - lo) * s).round().to_array().map(|x| x as i32)
        };
        let (wide, tall) = (b.bounds(), a.bounds());
        let mut known: HashMap<_, [u32; 4]> = HashMap::new();
        for (t, c) in b.i.chunks_exact(3).zip(&b.paint) {
            known.entry(cell(&b, wide, t)).or_default()[*c as usize] += 1;
        }
        // Only places that are one colour in the reference.
        known.retain(|_, n| n.iter().filter(|x| **x > 0).count() == 1);
        let known: HashMap<_, _> = known.into_iter().map(|(k, n)| (k, n.iter().position(|x| *x > 0).unwrap())).collect();
        let mut table = [[0; 4]; 4];
        let mut missed = 0;
        for (t, c) in a.i.chunks_exact(3).zip(&a.paint) {
            match known.get(&cell(&a, tall, t)) {
                Some(k) => table[*k][*c as usize] += 1,
                None => missed += 1,
            }
        }
        println!("TABLE hand rows, auto columns {table:?} missed {missed}");
        if let Ok(out) = std::env::var("VIG_OUT") {
            for (n, m) in [("auto", &a), ("hand", &b)] {
                let mut m = m.clone();
                m.v.iter_mut().for_each(|p| *p = [(p[0] - 128.) * 50. + 128., (p[1] - 128.) * 50. + 128., p[2] * 50.]);
                model::save_mesh(Path::new(&format!("{out}/{n}.3mf")), &m, &serde_json::from_str(include_str!("../../a1.json")).unwrap()).unwrap();
            }
        }
    }
}
