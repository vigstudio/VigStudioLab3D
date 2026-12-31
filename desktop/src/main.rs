#[path = "../../src/a1.rs"]
mod a1;
#[path = "../../src/blood.rs"]
mod blood;
mod bend;
mod editor;
mod geometry;
#[path = "../../src/engine.rs"]
mod engine;
mod import;
mod library;
mod mend;
#[path = "../../src/model.rs"]
mod model;
mod parts;
mod printer;
mod workspace;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{fs::File, io::BufWriter, path::PathBuf, process::Command, sync::Mutex, time::Instant};
use tauri::ipc::Response;
type Reply<T> = Result<T, String>;
#[derive(serde::Deserialize)]
struct Edit {
    cfg: Value,
    palette: [[u8; 3]; 4],
}
struct Job {
    workspace: workspace::Models,
    path: PathBuf,
    mesh: model::Mesh,
    plan: Option<engine::Plan>,
    parts: Option<(parts::Assembly, Vec<parts::Check>)>,
    pose: Option<bend::Pose>,
}
static JOB: Mutex<Option<Job>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut Job) -> Result<T>) -> Reply<T> {
    let mut state = JOB.lock().unwrap_or_else(|p| p.into_inner());
    f(state.as_mut().ok_or("Mở tệp trước")?).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn startup() -> Value {
    let labels: Value = serde_json::from_str(include_str!("../../vi.json")).unwrap();
    let default: Value = serde_json::from_str(include_str!("../../a1.json")).unwrap();
    let keys = format!("{} {}", engine::USED, a1::KEYS);
    json!({"labels":labels,"default":default,"used":keys,"path":std::env::args().nth(1),"mode":std::env::args().nth(2)})
}
#[tauri::command]
async fn load(path: Option<String>) -> Reply<Value> {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => {
            let result = Command::new("zenity")
                .args([
                    "--file-selection",
                    "--title=Mở mô hình",
                    "--file-filter=Mô hình | *.3mf *.stl *.obj *.glb *.3MF *.STL *.OBJ *.GLB",
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if !result.status.success() {
                return Ok(Value::Null);
            }
            PathBuf::from(String::from_utf8_lossy(&result.stdout).trim_end())
        }
    };
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let now = Instant::now();
    let (mesh, cfg) = import::load(&path).map_err(|e| format!("{e:#}"))?;
    let info = json!({"name":path.file_name().unwrap().to_string_lossy(),"cfg":cfg,"ms":now.elapsed().as_millis(),"palette":mesh.palette});
    *JOB.lock().unwrap_or_else(|p| p.into_inner()) = Some(Job {
        workspace: Default::default(),
        path,
        mesh,
        plan: None,
        pose: None,
        parts: None,
    });
    Ok(info)
}
#[tauri::command]
async fn prepare_workspace() -> Reply<Value> {
    with(|j| {
        j.workspace = Default::default();
        j.workspace.push(j.mesh.clone().into());
        Ok(json!([j.path.file_name().unwrap_or_default().to_string_lossy()]))
    })
}
/// Add the split pieces, each in its chosen printing pose.
#[tauri::command]
async fn place_parts() -> Reply<Value> {
    with(|j| {
        let (a, checks) = j.parts.take().context("Chưa tách mẫu")?;
        let mut names = vec![];
        for (i, c) in checks.into_iter().enumerate() {
            names.push(
                a.report["names"][i]
                    .as_str()
                    .map_or_else(|| format!("Mảnh {}", i + 1), String::from),
            );
            j.workspace.push(c.pose.into());
        }
        Ok(json!(names))
    })
}
/// A plate with five pockets for finding the right magnet clearance.
#[tauri::command]
async fn magnet_trial(magnet: [f64; 2]) -> Reply<()> {
    with(|j| {
        let plate = parts::magnet::trial(magnet)?;
        j.workspace.push(plate.into());
        Ok(())
    })
}
#[tauri::command]
async fn duplicate_object(index: usize) -> Reply<()> {
    with(|j| {
        let copy = j.workspace.get(index)?.clone();
        j.workspace.push(copy);
        Ok(())
    })
}
/// Make one object the subject of the split tools.
#[tauri::command]
async fn focus_object(index: usize, rotation: [f32; 3]) -> Reply<Response> {
    with(|j| {
        let src = j.workspace.get(index)?;
        let mut m = model::Mesh::clone(src);
        m.orient(&src.v, rotation);
        j.parts = None;
        j.mesh = m;
        Ok(Response::new(workspace::buffer(&j.mesh)))
    })
}
#[tauri::command]
async fn append_models(paths: Option<Vec<PathBuf>>, palette: [[u8; 3]; 4]) -> Reply<Value> {
    let paths = if let Some(p) = paths {
        p
    } else {
        let result = Command::new("zenity")
            .args([
                "--file-selection",
                "--multiple",
                "--separator=\n",
                "--title=Thêm vật thể lên tấm đang chọn",
                "--file-filter=Mô hình | *.3mf *.stl *.obj *.glb *.3MF *.STL *.OBJ *.GLB",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !result.status.success() {
            return Ok(json!([]));
        }
        String::from_utf8_lossy(&result.stdout)
            .lines()
            .map(PathBuf::from)
            .collect()
    };
    with(|j| workspace::append(&mut j.workspace, paths, palette))
}
#[tauri::command]
async fn edit_object(op: editor::EditShape) -> Reply<Response> {
    with(|j| {
        let next = editor::modify(j.workspace.get(op.index)?, &op)?;
        Ok(Response::new(workspace::buffer(
            j.workspace.update(op.index, next)?,
        )))
    })
}
/// What is wrong with the mesh of an object, if anything.
#[tauri::command]
async fn check_object(index: usize) -> Reply<Value> {
    with(|j| Ok(mend::check(j.workspace.get(index)?)))
}
/// Close the mesh of an object, or rebuild it as one solid.
#[tauri::command]
async fn mend_object(index: usize, rebuild: bool) -> Reply<Response> {
    with(|j| {
        let src = j.workspace.get(index)?;
        let next = if rebuild { mend::rebuild(src)? } else { mend::close(src)? };
        Ok(Response::new(workspace::buffer(j.workspace.update(index, next)?)))
    })
}
#[tauri::command]
async fn paint_object(index: usize, base: Option<u8>, faces: Vec<(usize, u8)>) -> Reply<()> {
    with(|j| {
        let next = workspace::paint(j.workspace.get(index)?, base, &faces)?;
        j.workspace.update(index, next)?;
        Ok(())
    })
}
/// Start bending an object. Replies with its distinct vertices and faces.
#[tauri::command]
async fn pose_begin(index: usize, rotation: [f32; 3]) -> Reply<Response> {
    with(|j| {
        j.pose = None;
        let [x, y, z] = rotation.map(|a| (a as f64).to_radians());
        let up = glam::DQuat::from_euler(glam::EulerRot::ZYX, z, y, x).inverse() * glam::DVec3::Z;
        let pose = bend::Pose::new(index, j.workspace.get(index)?.clone(), up.to_array())?;
        let data = pose.outline();
        j.pose = Some(pose);
        Ok(Response::new(data))
    })
}
/// Bend a little further. Replies with 1 if at rest, the turn of each pin and all vertices.
#[tauri::command]
async fn pose_move(pins: Vec<bend::Pin>, rules: bend::Rules) -> Reply<Response> {
    with(|j| {
        let pose = j.pose.as_mut().context("Chưa chọn mẫu để chỉnh dáng")?;
        let rest = pose.solve(&pins, rules, std::time::Duration::from_millis(60))?;
        Ok(Response::new(pose.reply(rest)))
    })
}
#[tauri::command]
async fn pose_apply(index: usize) -> Reply<Response> {
    with(|j| {
        let pose = j.pose.as_ref().filter(|p| p.index == index).context("Chưa chọn mẫu để chỉnh dáng")?;
        let next = pose.mesh();
        let data = workspace::buffer(j.workspace.update(index, next)?);
        j.pose = None;
        Ok(Response::new(data))
    })
}
#[tauri::command]
async fn pose_end() -> Reply<()> {
    with(|j| {
        j.pose = None;
        Ok(())
    })
}
/// Colour the region around a face. Replies with the faces that changed.
#[tauri::command]
async fn fill_region(index: usize, base: Option<u8>, face: usize, slot: u8, fold: Option<f64>) -> Reply<Response> {
    with(|j| {
        let (next, faces) = workspace::fill(j.workspace.get(index)?, base, face, slot, fold)?;
        if !faces.is_empty() {
            j.workspace.update(index, next)?;
        }
        Ok(Response::new(bytemuck::cast_slice::<u32, u8>(&faces).to_vec()))
    })
}
#[tauri::command]
async fn use_version(index: usize, version: usize) -> Reply<Response> {
    with(|j| {
        j.workspace.get(index)?;
        Ok(Response::new(workspace::buffer(
            j.workspace.restore(index, version)?,
        )))
    })
}
#[tauri::command]
async fn object_geometry(index: usize) -> Reply<Response> {
    with(|j| {
        Ok(Response::new(workspace::buffer(
            j.workspace.get(index)?,
        )))
    })
}
#[tauri::command]
async fn save_layout(
    edit: Edit,
    objects: Vec<workspace::Object>,
    number: usize,
) -> Reply<Option<String>> {
    with(|j| {
        let (m, cfg) = workspace::compose(&j.workspace.now, &objects, edit.cfg, edit.palette)?;
        let Some(path) = destination(j, &format!("PEI-{number:02}.3mf"))? else {
            return Ok(None);
        };
        model::save_mesh(&path, &m, &cfg)?;
        Ok(Some(path.display().to_string()))
    })
}
#[tauri::command]
async fn slice(edit: Edit, objects: Vec<workspace::Object>) -> Reply<Value> {
    with(|j| {
        let start = Instant::now();
        j.plan = None;
        let (m, cfg) = workspace::compose(&j.workspace.now, &objects, edit.cfg, edit.palette)?;
        let p = engine::run(&m, &cfg)?;
        let warning = if let Some(n) = p.floating.first() {
            Some(format!(
                "Phát hiện vùng in chưa có điểm đỡ tại lớp {n}. Kiểm tra giá đỡ trước khi xuất A1."
            ))
        } else {
            a1::validate(&p).err().map(|e| e.to_string())
        };
        let (changes, slots) = geometry::changes(&p.layers);
        let mut offsets = vec![0usize];
        for l in &p.layers {
            offsets.push(offsets.last().unwrap() + l.lines.len());
        }
        let report = json!({"offsets":offsets,"estimate":a1::estimate(&p),"count":p.layers.len(),"z":p.layers.iter().map(|l|l.z).collect::<Vec<_>>(),"issues":p.floating.iter().copied().chain(p.layers.iter().enumerate().filter(|(_,l)|l.open!=0||l.lines.is_empty()).map(|(i,_)|i+1)).collect::<Vec<_>>(),"total":p.total,"support":p.support_mm,"ms":start.elapsed().as_millis(),"warning":warning,"changes":changes,"slots":slots});
        j.plan = Some(p);
        Ok(report)
    })
}
#[tauri::command]
async fn layer(index: usize) -> Reply<Response> {
    with(|j| {
        let l = j
            .plan
            .as_ref()
            .context("Cắt lại")?
            .layers
            .get(index)
            .context("Sai lớp")?;
        let data = geometry::records(&l.lines);
        Ok(Response::new(bytemuck::cast_slice(&data).to_vec()))
    })
}
#[tauri::command]
async fn paths() -> Reply<Response> {
    with(|j| {
        let plan = j.plan.as_ref().context("Cắt lớp trước")?;
        let count = plan.layers.iter().map(|l| l.lines.len()).sum::<usize>();
        ensure!(
            count <= 16_000_000,
            "Mẫu quá lớn cho mô phỏng 3D. Vẫn có thể xem từng lớp."
        );
        let mut data = Vec::with_capacity(count * 16);
        for (i, l) in plan.layers.iter().enumerate() {
            let widths = [
                engine::Kind::Outer,
                engine::Kind::Inner,
                engine::Kind::Fill,
                engine::Kind::Skin,
                engine::Kind::Support,
                engine::Kind::Contact,
            ]
            .map(|kind| {
                engine::width(
                    &plan.cfg,
                    kind,
                    i == 0,
                    i + 1 == plan.layers.len(),
                    plan.width,
                )
            });
            geometry::replay(l, &widths, &mut data);
        }
        Ok(Response::new(data))
    })
}
fn destination(j: &Job, suffix: &str) -> Result<Option<PathBuf>> {
    let name = j.path.with_file_name(format!(
        "{}-{suffix}",
        j.path.file_stem().unwrap().to_string_lossy()
    ));
    let result = Command::new("zenity")
        .args(["--file-selection", "--save", "--title=Lưu tệp mới"])
        .arg(format!("--filename={}", name.display()))
        .output()?;
    if !result.status.success() {
        return Ok(None);
    }
    let mut path = PathBuf::from(String::from_utf8(result.stdout)?.trim_end());
    path.set_extension(if suffix.ends_with("3mf") {
        "3mf"
    } else {
        "gcode"
    });
    ensure!(!path.exists(), "Tên tệp đã tồn tại, hãy chọn tên mới.");
    Ok(Some(path))
}
#[tauri::command]
async fn export(machine: bool, number: Option<usize>) -> Reply<Option<String>> {
    with(|j| {
        let p = j.plan.as_ref().context("Cắt lớp trước")?;
        if machine {
            ensure!(
                p.floating.is_empty(),
                "Có vùng bắt đầu in thiếu điểm đỡ. Hãy kiểm tra lại."
            );
            a1::validate(p)?;
        }
        let target = if machine {
            "VigStudio-A1.gcode"
        } else {
            "preview.gcode"
        };
        let suffix = number.map_or_else(|| target.to_string(), |n| format!("PEI-{n:02}-{target}"));
        let Some(path) = destination(j, &suffix)? else {
            return Ok(None);
        };
        let file = BufWriter::new(File::create_new(&path)?);
        let r = if machine {
            a1::write(p, file)
        } else {
            p.write(file)
        };
        if let Err(e) = r {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(Some(path.display().to_string()))
    })
}
#[tauri::command]
async fn divide(
    mut edit: Edit,
    options: parts::Options,
    strategy: String,
    auto: bool,
    optimize: bool,
    light: bool,
) -> Reply<Value> {
    with(|j| {
        j.parts = None;
        let mut m = j.mesh.clone();
        m.palette = Some(edit.palette);
        if options.has_magnets() {
            // Supports inside a pocket are hard to remove and spoil the fit.
            edit.cfg["bridge_no_support"] = json!("1");
        }
        let result = parts::adaptive(m, &options, &edit.cfg, &strategy)?;
        let mut report = result.report.clone();
        report["buffers"] = json!(
            result
                .pieces
                .iter()
                .map(|p| [p.v.len(), p.i.len()])
                .collect::<Vec<_>>()
        );
        let mut checks = vec![];
        let axis = report["axis"].as_u64().unwrap() as usize;
        for (i, p) in result.pieces.iter().enumerate() {
            let axis = report["axes"][i].as_u64().map_or(axis, |v| v as usize);
            let check = parts::check(p, axis, &edit.cfg, auto, optimize, light)
                .map_err(|e| anyhow::anyhow!("Mảnh {} · {}", i + 1, e))?;
            checks.push(check);
        }
        report["checks"] = json!(checks.iter().map(|v| &v.result).collect::<Vec<_>>());
        j.parts = Some((result, checks));
        Ok(report)
    })
}
#[tauri::command]
async fn piece(index: usize) -> Reply<Response> {
    with(|j| {
        let p = j
            .parts
            .as_ref()
            .and_then(|(a, _)| a.pieces.get(index))
            .context("Chưa có bản tách")?;
        let mut data = Vec::with_capacity(12 * p.v.len() + 4 * p.i.len());
        data.extend_from_slice(bytemuck::cast_slice(&p.v));
        data.extend_from_slice(bytemuck::cast_slice(&p.i));
        data.extend_from_slice(bytemuck::cast_slice(
            &j.parts.as_ref().unwrap().1[index].support,
        ));
        Ok(Response::new(data))
    })
}
#[tauri::command]
fn discard_parts() -> Reply<()> {
    with(|j| {
        j.parts = None;
        Ok(())
    })
}
#[tauri::command]
async fn save_parts() -> Reply<Option<Vec<String>>> {
    with(|j| {
        let (a, checks) = j.parts.as_ref().context("Tách lại trước khi lưu")?;
        let dialog = Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                "--title=Chọn nơi tạo thư mục các mảnh",
            ])
            .output()?;
        if !dialog.status.success() {
            return Ok(None);
        }
        let parent = PathBuf::from(String::from_utf8(dialog.stdout)?.trim_end());
        let name = j.path.file_stem().unwrap().to_string_lossy();
        let mut dir = parent.join(format!("{name}-VigStudio"));
        for id in 2..1000 {
            if !dir.exists() {
                break;
            }
            dir = parent.join(format!("{name}-VigStudio-{id}"));
        }
        std::fs::create_dir(&dir)?;
        let mut made = Vec::new();
        for i in 0..a.pieces.len() {
            let label = a.report["names"][i].as_str().unwrap_or("Mảnh");
            let path = dir.join(format!("{:02}-{label}.3mf", i + 1));
            let centered = &checks[i].pose;
            if let Err(err) = model::save_mesh(&path, centered, &checks[i].cfg) {
                for prev in made {
                    let _ = std::fs::remove_file(prev);
                }
                let _ = std::fs::remove_dir(dir);
                return Err(err);
            }
            made.push(path.display().to_string());
        }
        Ok(Some(made))
    })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            startup,
            library::downloaded,
            library::library_file,
            edit_object,
            paint_object,
            fill_region,
            pose_begin,
            pose_move,
            pose_apply,
            pose_end,
            check_object,
            mend_object,
            use_version,
            magnet_trial,
            duplicate_object,
            focus_object,
            place_parts,
            prepare_workspace,
            append_models,
            object_geometry,
            save_layout,
            load,
            divide,
            piece,
            discard_parts,
            save_parts,
            printer::printer_saved,
            printer::printer_connect,
            printer::printer_disconnect,
            printer::printer_state,
            printer::printer_command,
            printer::printer_scan,
            printer::printer_frame,
            printer::printer_send,
            printer::open_studio,
            slice,
            layer,
            paths,
            export
        ])
        .run(tauri::generate_context!())
        .expect("Không mở được giao diện");
}
