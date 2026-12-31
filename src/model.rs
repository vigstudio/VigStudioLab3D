use anyhow::{Context, Result, bail, ensure};
use glam::{Mat4, Vec3};
use quick_xml::{Reader, events::Event};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
pub const CONFIG: &str = "Metadata/project_settings.config";
const ROOT: &str = "3D/3dmodel.model";
#[derive(Default, Clone)]
pub struct Mesh {
    pub transform: Option<Mat4>,
    pub paint: Vec<u8>,
    pub palette: Option<[[u8; 3]; 4]>,
    pub custom: bool,
    pub v: Vec<[f32; 3]>,
    pub i: Vec<u32>,
}
impl Mesh {
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let [a, b] = crate::blood::bounds(&self.v);
        (a.into(), b.into())
    }
    /// Centre on the plate, resting on it.
    pub fn seat(&mut self) {
        let (a, b) = self.bounds();
        let by = [128. - (a.x + b.x) * 0.5, 128. - (a.y + b.y) * 0.5, -a.z];
        crate::blood::shift(&mut self.v, by);
    }
    /// Close cracks and holes, drop useless faces and turn the rest outwards. Sound
    /// faces keep their place and colour. The report also serves as a check-up.
    pub fn mend(&self) -> (Self, crate::blood::Mended) {
        let (ids, keep) = crate::blood::weld(&self.v, &self.i);
        let v: Vec<_> = keep.iter().map(|&k| self.v[k as usize]).collect();
        let (lo, hi) = self.bounds();
        let eps = ((hi - lo).length() as f64 * 1e-4).min(0.01);
        let (i, source, report) = crate::blood::mend(&v, &ids, eps);
        let paint = source.iter().map(|&f| self.paint[f as usize]).collect();
        (Self { v, i, paint, transform: None, ..self.clone() }, report)
    }
    fn check(&self) -> Result<()> {
        ensure!(
            !self.i.is_empty()
                && self.i.len() % 3 == 0
                && crate::blood::sound(&self.v, &self.i),
            "Lưới tam giác không hợp lệ"
        );
        Ok(())
    }
}
fn stl(path: &Path) -> Result<Mesh> {
    let mut f = BufReader::new(File::open(path)?);
    let mut h = [0; 84];
    let size = f.get_ref().metadata()?.len();
    ensure!(size < 900_000_000, "STL quá lớn");
    let mut m = Mesh::default();
    if f.read_exact(&mut h).is_ok()
        && 84 + 50 * u32::from_le_bytes(h[80..].try_into()?) as u64 == size
    {
        let mut chunk = vec![0u8; 50 * 8192];
        let mut left = (size as usize - 84) / 50;
        m.v.reserve(left * 3);
        while left > 0 {
            let n = left.min(8192);
            f.read_exact(&mut chunk[..50 * n])?;
            let offset = m.v.len();
            m.v.resize(offset + n * 3, [0.; 3]);
            ensure!(
                crate::blood::decode(&chunk[..50 * n], &mut m.v[offset..]) == n * 3,
                "Sai kích thước STL"
            );
            left -= n;
        }
    } else {
        for l in BufReader::new(File::open(path)?).lines() {
            let l = l?;
            let mut w = l.split_whitespace();
            if w.next() == Some("vertex") {
                let mut p = [0.; 3];
                for x in &mut p {
                    *x = w.next().context("Thiếu tọa độ")?.parse()?;
                }
                m.v.push(p);
            }
        }
    }
    m.i = (0..m.v.len() as u32).collect();
    m.paint.resize(m.i.len() / 3, 0);
    m.check()?;
    m.seat();
    Ok(m)
}
type Link = (String, Mat4);
#[derive(Default)]
struct Object {
    mesh: Mesh,
    parts: Vec<Link>,
}
fn parse(
    input: impl BufRead,
    path: &str,
    objects: &mut HashMap<String, Object>,
    build: &mut Vec<Link>,
) -> Result<()> {
    let mut r = Reader::from_reader(input);
    let mut buf = Vec::new();
    let mut obj = Object::default();
    let mut id = String::new();
    loop {
        match r.read_event_into(&mut buf)? {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.local_name();
                match name.as_ref() {
                    b"vertex" | b"triangle" => {
                        let vert = name.as_ref() == b"vertex";
                        let mut p = [0.; 3];
                        let mut t = [0; 3];
                        let mut mask = 0;
                        let mut slot = 0;
                        for a in e.attributes().with_checks(false) {
                            let a = a?;
                            let k = match a.key.as_ref() {
                                b"paint_color" => {
                                    slot = match a.value.as_ref() {
                                        b"8" => 1,
                                        b"0C" => 2,
                                        b"1C" => 3,
                                        _ => 0,
                                    };
                                    continue;
                                }
                                b"x" | b"v1" => 0,
                                b"y" | b"v2" => 1,
                                b"z" | b"v3" => 2,
                                _ => continue,
                            };
                            mask |= 1 << k;
                            let s = std::str::from_utf8(&a.value)?;
                            if vert {
                                p[k] = s.parse()?
                            } else {
                                t[k] = s.parse()?
                            }
                        }
                        ensure!(mask == 7, "Thiếu dữ liệu tam giác");
                        if vert {
                            obj.mesh.v.push(p)
                        } else {
                            obj.mesh.paint.push(slot);
                            obj.mesh.i.extend(t)
                        }
                    }
                    b"model" | b"object" | b"component" | b"item" => {
                        let mut file = path.to_owned();
                        let mut target = String::new();
                        let mut mat = Mat4::IDENTITY;
                        for a in e.attributes() {
                            let a = a?;
                            let s = std::str::from_utf8(&a.value)?;
                            match a.key.local_name().as_ref() {
                                b"unit" => ensure!(s == "millimeter", "Chỉ hỗ trợ đơn vị mm"),
                                b"id" => id = format!("{path}#{s}"),
                                b"objectid" => target = s.into(),
                                b"path" => file = s.trim_start_matches('/').into(),
                                b"transform" => {
                                    let mut m = Mat4::IDENTITY.to_cols_array();
                                    let nums = s
                                        .split_whitespace()
                                        .map(str::parse::<f32>)
                                        .collect::<Result<Vec<_>, _>>()?;
                                    ensure!(nums.len() == 12, "Sai ma trận");
                                    for (j, x) in nums.into_iter().enumerate() {
                                        m[j + j / 3] = x;
                                    }
                                    mat = Mat4::from_cols_array(&m);
                                }
                                _ => (),
                            }
                        }
                        let link = (format!("{file}#{target}"), mat);
                        if name.as_ref() == b"component" {
                            obj.parts.push(link)
                        } else if name.as_ref() == b"item" && path == ROOT {
                            build.push(link)
                        }
                    }
                    _ => (),
                }
            }
            Event::End(e) if e.local_name().as_ref() == b"object" => {
                objects.insert(std::mem::take(&mut id), std::mem::take(&mut obj));
            }
            Event::Eof => break,
            _ => (),
        }
        buf.clear();
    }
    Ok(())
}
fn append(
    out: &mut Mesh,
    map: &HashMap<String, Object>,
    (id, m): &Link,
    parent: Mat4,
    depth: u8,
) -> Result<()> {
    ensure!(depth < 32, "Cấu trúc 3MF quá sâu");
    let o = map.get(id).context("Thiếu thành phần 3MF")?;
    let mat = parent * *m;
    if !o.mesh.i.is_empty() {
        o.mesh.check()?;
        let base = out.v.len() as u32;
        ensure!(out.v.len() + o.mesh.v.len() < 50_000_000, "Quá nhiều đỉnh");
        let m = mat.to_cols_array();
        let m = std::array::from_fn(|i| m[i + i / 3]);
        crate::blood::place(&o.mesh.v, m, &mut out.v);
        out.paint.extend_from_slice(&o.mesh.paint);
        crate::blood::rebase(&o.mesh.i, base, &mut out.i);
    }
    for l in &o.parts {
        append(out, map, l, mat, depth + 1)?
    }
    Ok(())
}
pub fn load(path: &Path) -> Result<(Mesh, Value)> {
    let mut cfg = serde_json::from_str(include_str!("../a1.json"))?;
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("stl"))
    {
        return Ok((stl(path)?, cfg));
    }
    let mut z = ZipArchive::new(File::open(path)?)?;
    let mut objects = HashMap::new();
    let mut build = Vec::new();
    let mut bytes = 0;
    let mut custom = Vec::new();
    for n in 0..z.len() {
        let f = z.by_index(n)?;
        let path = f.name().to_owned();
        if path == "Metadata/lop-in.ams" {
            f.take(50000013).read_to_end(&mut custom)?;
        } else if path == CONFIG {
            cfg = serde_json::from_reader(f.take(16 << 20))?;
            ensure!(cfg.is_object(), "Cấu hình không hợp lệ")
        } else if path.ends_with(".model") {
            bytes += f.size();
            ensure!(bytes < 1500000000, "3MF quá lớn");
            parse(
                BufReader::with_capacity(131072, f),
                &path,
                &mut objects,
                &mut build,
            )?
        }
    }
    let mut out = Mesh::default();
    for l in &build {
        append(&mut out, &objects, l, Mat4::IDENTITY, 0)?
    }
    out.check()?;
    if !custom.is_empty() {
        ensure!(
            custom.len() == 12 + out.paint.len() && custom[12..].iter().all(|&v| v < 4),
            "Dữ liệu tô AMS không khớp"
        );
        out.palette = Some(std::array::from_fn(|i| {
            [custom[3 * i], custom[3 * i + 1], custom[3 * i + 2]]
        }));
        out.paint.copy_from_slice(&custom[12..]);
        out.custom = true;
    }
    Ok((out, cfg))
}
#[allow(dead_code)]
pub fn save(src: &Path, dst: &Path, mesh: &Mesh, cfg: &Value) -> Result<()> {
    let from_stl = src
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("stl"));
    write_project(if from_stl { None } else { Some(src) }, dst, mesh, cfg)
}

#[allow(dead_code)]
pub struct JobInfo {
    pub seconds: f32,
    pub grams: f32,
    /// Millimetres of filament per slot.
    pub metres: [f32; 4],
    pub support: bool,
}
/// Wrap plate G-code the way Bambu printers expect it (.gcode.3mf).
#[allow(dead_code)]
pub fn gcode_package(
    gcode: &[u8],
    md5: &str,
    image: &[u8],
    cfg: &Value,
    job: &JobInfo,
) -> Result<Vec<u8>> {
    let mut z = ZipWriter::new(std::io::Cursor::new(vec![]));
    let opt = SimpleFileOptions::default().compression_level(Some(4));
    let total: f32 = job.metres.iter().sum::<f32>().max(0.001);
    let text = |k: &str, i: usize, d: &str| {
        let v = cfg[k][i].as_str().or(cfg[k][0].as_str()).unwrap_or(d);
        quick_xml::escape::escape(v.to_string()).into_owned()
    };
    let filaments: String = (0..4)
        .filter(|&i| job.metres[i] > 0.)
        .map(|i| {
            format!(
                r#"<filament id="{}" tray_info_idx="GFL99" type="{}" color="{}" used_m="{:.2}" used_g="{:.2}"/>"#,
                i + 1,
                text("filament_type", i, "PLA"),
                text("filament_colour", i, "#FFFFFF"),
                job.metres[i] / 1000.,
                job.grams * job.metres[i] / total
            )
        })
        .collect();
    let slice = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><config><header><header_item key="X-BBL-Client-Type" value="slicer"/><header_item key="X-BBL-Client-Version" value=""/></header><plate><metadata key="index" value="1"/><metadata key="printer_model_id" value="N2S"/><metadata key="nozzle_diameters" value="0.4"/><metadata key="timelapse_type" value="0"/><metadata key="prediction" value="{:.0}"/><metadata key="weight" value="{:.2}"/><metadata key="outside" value="false"/><metadata key="support_used" value="{}"/><metadata key="label_object_enabled" value="false"/>{filaments}</plate></config>"#,
        job.seconds, job.grams, job.support
    );
    let settings = cfg.to_string();
    let parts: [(&str, &[u8]); 10] = [
        ("[Content_Types].xml", br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="gcode" ContentType="text/x.gcode"/></Types>"#),
        ("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/><Relationship Target="/Metadata/plate_1.png" Id="rel-2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail"/></Relationships>"#),
        ("3D/3dmodel.model", br#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021"><metadata name="Application">VigStudio Lab</metadata><metadata name="BambuStudio:3mfVersion">1</metadata><resources/><build/></model>"#),
        ("Metadata/plate_1.gcode", gcode),
        ("Metadata/plate_1.gcode.md5", md5.as_bytes()),
        ("Metadata/plate_1.png", image),
        ("Metadata/model_settings.config", br#"<?xml version="1.0" encoding="UTF-8"?><config><plate><metadata key="plater_id" value="1"/><metadata key="plater_name" value=""/><metadata key="locked" value="false"/><metadata key="gcode_file" value="Metadata/plate_1.gcode"/><metadata key="thumbnail_file" value="Metadata/plate_1.png"/></plate></config>"#),
        ("Metadata/_rels/model_settings.config.rels", br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/Metadata/plate_1.gcode" Id="rel-1" Type="http://schemas.bambulab.com/package/2021/gcode"/></Relationships>"#),
        ("Metadata/slice_info.config", slice.as_bytes()),
        ("Metadata/project_settings.config", settings.as_bytes()),
    ];
    for (name, data) in parts {
        if data.is_empty() {
            continue;
        }
        z.start_file(name, opt)?;
        z.write_all(data)?;
    }
    Ok(z.finish()?.into_inner())
}
pub fn save_mesh(dst: &Path, mesh: &Mesh, cfg: &Value) -> Result<()> {
    write_project(None, dst, mesh, cfg)
}

fn write_project(src: Option<&Path>, dst: &Path, mesh: &Mesh, cfg: &Value) -> Result<()> {
    let f = File::create_new(dst).context("Chọn tên tệp mới để tránh ghi đè")?;
    let result = (|| -> Result<()> {
        let mut z = ZipWriter::new(std::io::BufWriter::new(f));
        let opt = SimpleFileOptions::default().compression_level(Some(1));
        if src.is_none() {
            z.start_file("[Content_Types].xml", opt)?;
            z.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#)?;
            z.start_file("_rels/.rels", opt)?;
            z.write_all(br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#)?;
            {
                z.start_file(ROOT, opt)?;
                z.write_all(br#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021"><metadata name="Application">VigStudio Lab 3D Printer</metadata><resources><object id="1" type="model"><mesh><vertices>"#)?;
                let mut z = std::io::BufWriter::new(&mut z);
                // STL stores independent triangles. Share coincident vertices in the 3MF mesh.
                let (indices, keep) = crate::blood::weld(&mesh.v, &mesh.i);
                for i in keep {
                    let [x, y, h] = mesh.v[i as usize];
                    writeln!(z, r#"<vertex x="{x}" y="{y}" z="{h}"/>"#)?
                }
                z.write_all(b"</vertices><triangles>")?;
                for t in indices.chunks_exact(3) {
                    writeln!(
                        z,
                        r#"<triangle v1="{}" v2="{}" v3="{}"/>"#,
                        t[0], t[1], t[2]
                    )?
                }
                z.write_all(br#"</triangles></mesh></object></resources><build><item objectid="1"/></build></model>"#)?;
                z.flush()?;
            }
        } else {
            let mut input = ZipArchive::new(File::open(src.unwrap())?)?;
            for n in 0..input.len() {
                let part = input.by_index(n)?;
                if part.name().ends_with(".gcode") {
                    bail!("Hãy dùng dự án chưa cắt lớp")
                }
                if part.name() == ROOT
                    && let Some(t) = mesh.transform
                {
                    z.start_file(ROOT, opt)?;
                    transform_build(BufReader::new(part), std::io::BufWriter::new(&mut z), t)?;
                } else if part.name() != CONFIG && part.name() != "Metadata/lop-in.ams" {
                    z.raw_copy_file(part)?
                }
            }
        }
        if mesh.custom {
            z.start_file("Metadata/lop-in.ams", opt)?;
            z.write_all(bytemuck::cast_slice(&mesh.palette.unwrap()))?;
            z.write_all(&mesh.paint)?;
        }
        z.start_file(CONFIG, opt)?;
        serde_json::to_writer_pretty(&mut z, cfg)?;
        z.finish()?.flush()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dst);
    }
    result
}

// Apply a world-space transform to every build instance, preserving components.
fn transform_build(input: impl BufRead, output: impl Write, transform: Mat4) -> Result<()> {
    let mut reader = Reader::from_reader(input);
    let mut writer = quick_xml::Writer::new(output);
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf)?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == b"item" => {
                let mut item = e.to_owned();
                item.clear_attributes();
                let mut matrix = Mat4::IDENTITY.to_cols_array();
                for attr in e.attributes() {
                    let a = attr?;
                    if a.key.as_ref() == b"transform" {
                        let v = std::str::from_utf8(&a.value)?
                            .split_whitespace()
                            .map(str::parse::<f32>)
                            .collect::<Result<Vec<_>, _>>()?;
                        ensure!(v.len() == 12, "Ma trận không hợp lệ");
                        for (i, x) in v.into_iter().enumerate() {
                            matrix[i + i / 3] = x;
                        }
                    } else {
                        item.push_attribute(a)
                    }
                }
                let world = (transform * Mat4::from_cols_array(&matrix)).to_cols_array();
                let s = (0..12)
                    .map(|i| world[i + i / 3].to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                item.push_attribute(("transform", s.as_str()));
                writer.write_event(if empty {
                    Event::Empty(item)
                } else {
                    Event::Start(item)
                })?;
            }
            e => writer.write_event(e)?,
        }
        buf.clear();
    }
    writer.into_inner().flush()?;
    Ok(())
}
impl Mesh {
    pub fn orient(&mut self, base: &[[f32; 3]], angle: [f32; 3]) {
        use glam::{EulerRot, Quat};
        let [x, y, z] = angle.map(f32::to_radians);
        let rot = Mat4::from_quat(Quat::from_euler(EulerRot::ZYX, z, y, x));
        let shift = Vec3::from(crate::blood::pose(
            base,
            &mut self.v,
            glam::Mat3::from_mat4(rot).to_cols_array(),
        ));
        self.transform = Some(Mat4::from_translation(shift) * rot);
    }
}
#[test]
fn rotation_preserves_order_and_build() {
    let mut m = Mesh {
        v: vec![[1., 2., 3.], [5., 9., 14.]],
        ..Default::default()
    };
    let base = m.v.clone();
    for (angles, expected) in [
        ([90., 0., 0.], [4., 11., 7.]),
        ([0., 90., 0.], [11., 7., 4.]),
        ([0., 0., 90.], [7., 4., 11.]),
    ] {
        m.orient(&base, angles);
        let (a, b) = m.bounds();
        assert!((b - a).distance(expected.into()) < 0.001);
        assert_eq!(a.z, 0.);
        let mut out = Vec::new();
        transform_build(&b"<model><build><item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 1 2 3\"/></build></model>"[..],&mut out,m.transform.unwrap()).unwrap();
        let mut build = vec![];
        parse(out.as_slice(), ROOT, &mut HashMap::new(), &mut build).unwrap();
        assert!(
            build[0]
                .1
                .transform_point3(Vec3::ZERO)
                .distance(m.v[0].into())
                < 0.001
        );
    }
}
