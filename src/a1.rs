// A1 / 0.4 / PLA only. Never execute templates or postprocessors from an opened file.
use crate::engine::{Kind, Plan, num};
use anyhow::{Context, Result, bail, ensure};
use glam::Vec2;
use serde_json::Value;
use std::io::Write;

pub const KEYS: &str = "filament_density filament_cost printer_model printer_settings_id nozzle_diameter curr_bed_type filament_type filament_colour filament_diameter nozzle_temperature nozzle_temperature_initial_layer nozzle_temperature_range_low nozzle_temperature_range_high textured_plate_temp textured_plate_temp_initial_layer flush_volumes_matrix flush_multiplier filament_flush_temp filament_flush_volumetric_speed retract_length_toolchange initial_layer_acceleration default_acceleration travel_acceleration outer_wall_acceleration inner_wall_acceleration sparse_infill_acceleration top_surface_acceleration machine_max_acceleration_travel machine_max_acceleration_extruding machine_max_speed_x machine_max_speed_y machine_max_speed_z machine_max_speed_e fan_max_speed fan_min_speed close_fan_the_first_x_layers slow_down_layer_time slow_down_min_speed slow_down_for_layer_cooling initial_layer_flow_ratio print_flow_ratio initial_layer_infill_speed top_surface_speed top_solid_infill_flow_ratio z_hop deretraction_speed filament_retraction_length filament_retraction_speed filament_deretraction_speed filament_z_hop filament_retraction_minimum_travel bed_exclude_area spiral_mode print_sequence use_relative_e_distances";
fn field<'a>(c: &'a Value, k: &str, i: usize) -> Option<&'a str> {
    let v = &c[k];
    v.as_str()
        .or_else(|| v[i].as_str())
        .or_else(|| v[0].as_str())
}
fn f(c: &Value, k: &str, i: usize, d: f32) -> f32 {
    field(c, k, i)
        .and_then(|s| s.trim_end_matches('%').parse::<f32>().ok())
        .filter(|x| x.is_finite())
        .unwrap_or(d)
}
fn checked(c: &Value, k: &str, i: usize, a: f32, b: f32) -> Result<f32> {
    let n = f(c, k, i, f32::NAN);
    ensure!(
        (a..=b).contains(&n),
        "Giá trị không hợp lệ cho {k}, khe {}",
        i + 1
    );
    Ok(n)
}
pub fn validate(p: &Plan) -> Result<()> {
    let c = &p.cfg;
    ensure!(
        c["printer_model"] == "Bambu Lab A1"
            && c["printer_settings_id"] == "Bambu Lab A1 0.4 nozzle"
            && num(c, "nozzle_diameter", 0.) == 0.4,
        "Chỉ xuất cho A1 đầu 0,4 mm"
    );
    ensure!(
        c["curr_bed_type"] == "Textured PEI Plate",
        "Cần bàn PEI nhám"
    );
    ensure!(
        num(c, "spiral_mode", 0.) == 0.
            && c["print_sequence"] != "by object"
            && num(c, "use_relative_e_distances", 1.) == 1.,
        "Cần in theo lớp, E tương đối, không xoắn ốc"
    );
    ensure!(
        !c["bed_exclude_area"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "Chưa hỗ trợ bàn có vùng cấm riêng"
    );
    ensure!(
        (0.32..=0.6).contains(&p.width),
        "Độ rộng đường cần trong khoảng 0,32–0,60 mm"
    );
    checked(c, "textured_plate_temp", 0, 30., 75.)?;
    checked(c, "textured_plate_temp_initial_layer", 0, 30., 75.)?;
    for k in [
        "initial_layer_line_width",
        "initial_layer_infill_line_width",
        "outer_wall_line_width",
        "inner_wall_line_width",
        "top_surface_line_width",
        "internal_solid_infill_line_width",
        "support_line_width",
        "sparse_infill_line_width",
    ] {
        let w = num(c, k, p.width);
        ensure!(
            w == 0. || (0.3..=0.65).contains(&w),
            "Độ rộng {k} không phù hợp đầu 0,4 mm"
        );
    }
    let mut slots = [false; 4];
    for (i, l) in p.layers.iter().enumerate() {
        ensure!(
            l.open == 0 && !l.lines.is_empty(),
            "Lớp {} hở hoặc trống, hãy sửa mẫu trước khi xuất",
            i + 1
        );
        ensure!(
            l.z > 0. && l.z <= 252. && (0.039..=0.3001).contains(&l.h),
            "Chiều cao không hợp lệ tại lớp {}",
            i + 1
        );
        crate::blood::inside(&l.lines, &mut slots).map_err(|edge| {
            if edge {
                anyhow::anyhow!("Đường in sát hoặc vượt mép bàn tại lớp {}", i + 1)
            } else {
                anyhow::anyhow!("Khe AMS không hợp lệ")
            }
        })?;
    }
    for (i, used) in slots.into_iter().enumerate() {
        if used {
            ensure!(
                field(c, "filament_type", i) == Some("PLA")
                    && f(c, "filament_diameter", i, 0.) == 1.75,
                "Khe {} cần PLA 1,75 mm",
                i + 1
            );
            let low = f(c, "nozzle_temperature_range_low", i, 190.).max(190.);
            let high = f(c, "nozzle_temperature_range_high", i, 240.).min(240.);
            for k in ["nozzle_temperature", "nozzle_temperature_initial_layer"] {
                checked(c, k, i, low, high)?;
            }
            checked(c, "filament_flow_ratio", i, 0.75, 1.2)?;
            checked(c, "filament_max_volumetric_speed", i, 1., 32.)?;
        }
    }
    Ok(())
}
fn purge(c: &Value, old: usize, new: usize) -> f32 {
    let size = c["filament_type"].as_array().map_or(1, Vec::len);
    let vol = if old < size && new < size {
        c["flush_volumes_matrix"][old * size + new]
            .as_str()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(450.)
    } else {
        450.
    };
    crate::blood::purge(vol, num(c, "flush_multiplier", 1.))
}
pub fn estimate(p: &Plan) -> (f32, f32, f32) {
    let c = &p.cfg;
    let density = |i| f(c, "filament_density", i, 1.24).clamp(0.1, 5.) / 1000.;
    let slots = [0, 1, 2, 3].map(|i| {
        [
            density(i),
            f(c, "filament_flow_ratio", i, 1.),
            f(c, "filament_cost", i, 0.),
        ]
    });
    let flush = [0, 1, 2, 3]
        .map(|old| [0, 1, 2, 3].map(|new| (purge(c, old, new) + 6.) * 2.4053 * density(new)));
    let mut sum = [0.; 4];
    for (i, l) in p.layers.iter().enumerate() {
        let last = i + 1 == p.layers.len();
        let width = KINDS.map(|k| crate::engine::width(c, k, i == 0, last, p.width));
        crate::blood::weigh(&l.lines, l.h, &width, &slots, &flush, &mut sum);
    }
    (sum[0], sum[1], sum[2])
}
/// Extrusion seconds and millimetres of 1.75 mm filament per AMS slot. Travel,
/// heating, colour changes and purging add to both.
#[allow(dead_code)]
pub fn usage(p: &Plan) -> (f32, [f32; 4]) {
    let mut sum = [0.; 5];
    for (i, l) in p.layers.iter().enumerate() {
        let (first, last) = (i == 0, i + 1 == p.layers.len());
        let v = KINDS.map(|k| speed(&p.cfg, k, first, last));
        let w = KINDS.map(|k| crate::engine::width(&p.cfg, k, first, last, p.width));
        crate::blood::usage(&l.lines, l.h, &v, &w, &mut sum);
    }
    let [seconds, slots @ ..] = sum;
    (seconds, slots)
}
// Line kinds in the order the Blood kernels index them.
const KINDS: [Kind; 6] = [
    Kind::Outer,
    Kind::Inner,
    Kind::Fill,
    Kind::Skin,
    Kind::Support,
    Kind::Contact,
];
struct Vars<'a> {
    c: &'a Value,
    old: usize,
    new: usize,
    z: f32,
    first: bool,
    lo: Vec2,
    hi: Vec2,
}
impl Vars<'_> {
    fn render(&self, src: &str) -> Result<String> {
        let Self {
            c,
            old,
            new,
            z,
            first,
            lo,
            hi,
        } = *self;
        let n = |k, d| num(c, k, d);
        let temp = |i| {
            f(
                c,
                if first {
                    "nozzle_temperature_initial_layer"
                } else {
                    "nozzle_temperature"
                },
                i,
                220.,
            )
        };
        let flush = |i| {
            let v = f(c, "filament_flush_temp", i, 0.);
            if v > 0. {
                v.clamp(200., 240.)
            } else {
                temp(i).max(220.)
            }
        };
        let rate = |i| {
            let max = f(c, "filament_max_volumetric_speed", i, 12.).clamp(1., 21.);
            let v = f(c, "filament_flush_volumetric_speed", i, 0.);
            if v > 0. { v.min(max) } else { max }
        };
        let flow = ((n("line_width", 0.42) - 0.2146 * n("layer_height", 0.2))
            * n("layer_height", 0.2)
            * n("outer_wall_speed", 50.))
        .clamp(1., 10.)
        .min(rate(new));
        let length = purge(c, old, new);
        ensure!(length.is_finite(), "Ma trận xả không hợp lệ");
        let stages = (length / 80.).ceil() as usize;
        let part = length / stages as f32;
        let mut active = vec![true];
        let mut result = String::new();
        for raw in src.lines() {
            let mut line = raw.split(';').next().unwrap().trim().to_string();
            if line.is_empty() || line.starts_with("M1006") {
                continue;
            }
            if let Some(test) = line.strip_prefix("{if ") {
                let yes = if test.starts_with("flush_length_") {
                    let i = test[13..14].parse::<usize>()?;
                    if test.contains("&&") {
                        i < stages && part > 45.
                    } else {
                        i <= stages && part > if test.contains("23.7") { 23.7 } else { 1. }
                    }
                } else if test.starts_with("long_retractions") {
                    false
                } else if test.starts_with("(max_layer_z") {
                    z + 100. < 256.
                } else if test.starts_with("layer_z") {
                    first
                } else if [
                    "(filament_type",
                    "curr_bed_type",
                    "old_filament_temp",
                    "next_extruder",
                    "!spiral_mode",
                ]
                .iter()
                .any(|s| test.starts_with(s))
                {
                    true
                } else {
                    bail!("Điều kiện mẫu A1 chưa hỗ trợ: {test}")
                };
                active.push(yes);
                continue;
            }
            if line == "{else}" {
                let v = active.last_mut().unwrap();
                *v = !*v;
                continue;
            }
            if line == "{endif}" {
                active.pop();
                continue;
            }
            if active.contains(&false) {
                continue;
            }
            line = line.replace(
                "[flush_temperatures[next_extruder]]",
                &flush(new).to_string(),
            );
            while let Some(i) = line.find(['{', '[']) {
                let close = if line.as_bytes()[i] == b'{' { '}' } else { ']' };
                let end = i + line[i..]
                    .find(close)
                    .context("Thiếu dấu đóng trong mẫu A1")?;
                let key = line[i + 1..end].replace(' ', "");
                if key.starts_with("filament_type[") {
                    line.replace_range(i..=end, "PLA");
                    continue;
                }
                let v = match key.as_str() {
                    "initial_no_support_extruder" | "next_extruder" => new as f32,
                    "previous_extruder" => old as f32,
                    "nozzle_diameter" => 0.4,
                    "-0.02" => -0.02,
                    "bed_temperature_initial_layer_single" => {
                        n("textured_plate_temp_initial_layer", 60.)
                    }
                    "nozzle_temperature_initial_layer"
                    | "nozzle_temperature_initial_layer[initial_extruder]"
                    | "nozzle_temperature_initial_layer[initial_no_support_extruder]"
                    | "new_filament_temp" => temp(new),
                    "old_filament_temp" => temp(old),
                    "nozzle_temperature_initial_layer[initial_extruder]-50" => temp(new) - 50.,
                    "nozzle_temperature[initial_extruder]" => f(c, "nozzle_temperature", new, 220.),
                    "first_layer_print_min[0]" => lo.x,
                    "first_layer_print_min[1]" => lo.y,
                    "first_layer_print_size[0]" => hi.x - lo.x,
                    "first_layer_print_size[1]" => hi.y - lo.y,
                    "first_layer_center_no_wipe_tower[1]" => (lo.y + hi.y) * 0.5,
                    "max_layer_z+0.4" => z + 0.4,
                    "max_layer_z+3.0" => z + 3.,
                    "max_layer_z+100.0" => z + 100.,
                    "max_layer_z+98.0" => z + 98.,
                    "outer_wall_volumetric_speed/2.4" => flow / 2.4,
                    "outer_wall_volumetric_speed/2.4*60" => flow * 25.,
                    "outer_wall_volumetric_speed/(24/20)*60" => flow * 50.,
                    "outer_wall_volumetric_speed/(0.3*0.5)*60" => flow * 400.,
                    "outer_wall_volumetric_speed/(0.3*0.5)/4*60" => flow * 100.,
                    "initial_layer_acceleration" => {
                        n("initial_layer_acceleration", 500.).clamp(100., 5000.)
                    }
                    "default_acceleration" => n("default_acceleration", 4000.).clamp(100., 10000.),
                    "old_retract_length_toolchange" | "new_retract_length_toolchange" => {
                        n("retract_length_toolchange", 2.).clamp(0., 4.)
                    }
                    "flush_length" => length,
                    k if k.starts_with("flush_temperatures[") => {
                        flush(if k.contains("previous") { old } else { new })
                    }
                    k if k.starts_with("flush_volumetric_speeds[") => {
                        rate(if k.contains("previous") { old } else { new }) * 60. / 2.4053
                    }
                    k if k.contains("flush_length_") => {
                        let base = if k.contains("-23.7") {
                            part - 23.7
                        } else {
                            part
                        };
                        base * k
                            .split_once('*')
                            .map(|(_, v)| v.parse::<f32>())
                            .transpose()?
                            .unwrap_or(1.)
                    }
                    _ => bail!("Biến chưa giải quyết: {key}"),
                };
                ensure!(v.is_finite(), "Giá trị không hữu hạn");
                line.replace_range(
                    i..=end,
                    format!("{v:.5}")
                        .trim_end_matches('0')
                        .trim_end_matches('.'),
                );
            }
            result.push_str(&line);
            result.push('\n');
        }
        ensure!(active.len() == 1, "Mẫu máy không cân bằng");
        Ok(result)
    }
}
fn keys(kind: Kind, last: bool) -> (&'static str, &'static str) {
    match kind {
        Kind::Outer => ("outer_wall_speed", "outer_wall_acceleration"),
        Kind::Inner => ("inner_wall_speed", "inner_wall_acceleration"),
        Kind::Fill => ("sparse_infill_speed", "sparse_infill_acceleration"),
        Kind::Skin if last => ("top_surface_speed", "top_surface_acceleration"),
        Kind::Skin => ("internal_solid_infill_speed", "default_acceleration"),
        Kind::Support => ("support_speed", "default_acceleration"),
        Kind::Contact => ("support_interface_speed", "default_acceleration"),
    }
}
fn acceleration(c: &Value, kind: Kind, first: bool, last: bool) -> f32 {
    let key = keys(kind, last).1;
    let mut a = num(
        c,
        if first {
            "initial_layer_acceleration"
        } else {
            key
        },
        0.,
    );
    if !first && field(c, key, 0).is_some_and(|s| s.ends_with('%')) {
        a *= num(c, "default_acceleration", 4000.) / 100.;
    }
    if a <= 0. {
        a = num(c, "default_acceleration", 4000.);
    }
    a.min(num(c, "machine_max_acceleration_extruding", 10000.))
        .clamp(100., 10000.)
        .trunc()
}
fn speed(c: &Value, kind: Kind, first: bool, last: bool) -> f32 {
    let key = if !first {
        keys(kind, last).0
    } else if matches!(kind, Kind::Skin | Kind::Fill) {
        "initial_layer_infill_speed"
    } else {
        "initial_layer_speed"
    };
    num(c, key, 40.).clamp(1., 300.)
}
pub fn write(plan: &Plan, mut out: impl Write) -> Result<()> {
    validate(plan)?;
    let trusted: Value = serde_json::from_str(include_str!("../a1.json"))?;
    let c = &plan.cfg;
    let n = |k, d| num(c, k, d);
    let first = &plan.layers[0];
    let mut tool = first.lines[0].slot as usize;
    let [x0, y0, x1, y1] = crate::blood::extent(&first.lines, [256., 256., 0., 0.]);
    let mut vars = Vars {
        c,
        old: tool,
        new: tool,
        z: first.z,
        first: true,
        lo: Vec2::new(x0, y0) - Vec2::splat(0.5),
        hi: Vec2::new(x1, y1) + Vec2::splat(0.5),
    };
    writeln!(
        out,
        "; HEADER_BLOCK_START\n; VigStudio Lab 3D Printer A1 PLA 0.4\n; total layer number: {}\n; max_z_height: {:.4}\n; HEADER_BLOCK_END\n; EXECUTABLE_BLOCK_START\nM73 P0\nM106 S0",
        plan.layers.len(),
        plan.layers.last().unwrap().z
    )?;
    write!(
        out,
        "{}",
        vars.render(trusted["machine_start_gcode"].as_str().unwrap())?
    )?;
    writeln!(
        out,
        "G90\nG21\nM83\nM109 S{}",
        f(c, "nozzle_temperature_initial_layer", tool, 220.)
    )?;
    let travel = n("travel_speed", 150.)
        .min(n("machine_max_speed_x", 500.))
        .min(n("machine_max_speed_y", 500.))
        .clamp(5., 500.)
        * 60.;
    let zspeed = n("travel_speed_z", 12.)
        .min(n("machine_max_speed_z", 20.))
        .clamp(1., 20.)
        * 60.;
    let espeed = n("machine_max_speed_e", 30.).clamp(1., 40.);
    // Last position, whether it is known, and the acceleration in effect.
    let mut state = [0f32; 4];
    let mut text = Vec::new();
    for (i, l) in plan.layers.iter().enumerate() {
        vars.z = l.z;
        vars.first = i == 0;
        writeln!(
            out,
            "; CHANGE_LAYER\n; Z_HEIGHT: {:.4}\n; LAYER_HEIGHT: {:.4}\nM73 L{}\nM73 P{}\nM991 S0 P{}",
            l.z,
            l.h,
            i + 1,
            i * 100 / plan.layers.len(),
            i
        )?;
        if i == 1 {
            writeln!(
                out,
                "M140 S{}\nM104 S{}",
                n("textured_plate_temp", 60.),
                f(c, "nozzle_temperature", tool, 220.)
            )?;
        }
        let len = crate::blood::length(&l.lines);
        let last = i + 1 == plan.layers.len();
        for (j, run) in l.lines.chunk_by(|a, b| a.slot == b.slot).enumerate() {
            let change = tool != run[0].slot as usize;
            if change {
                vars.old = tool;
                tool = run[0].slot as usize;
                vars.new = tool;
                writeln!(
                    out,
                    "M400\n; AMS {} -> {}\n{}G90\nM83",
                    vars.old + 1,
                    tool + 1,
                    vars.render(trusted["change_filament_gcode"].as_str().unwrap())?
                )?;
                state[2] = 0.;
            }
            let val = |k, d| f(c, k, tool, d);
            let fan = if i < val("close_fan_the_first_x_layers", 1.) as usize {
                0.
            } else if len < val("slow_down_layer_time", 6.) * 40. {
                val("fan_max_speed", 80.)
            } else {
                val("fan_min_speed", 60.)
            };
            writeln!(out, "M106 P1 S{:.0}", fan.clamp(0., 100.) * 2.55)?;
            let mut p = [0f32; 39];
            p[..14].copy_from_slice(&[
                l.z,
                l.h,
                travel,
                zspeed,
                n("travel_acceleration", 6000.)
                    .min(n("machine_max_acceleration_travel", 9000.))
                    .clamp(100., 10000.),
                val(
                    "filament_retraction_minimum_travel",
                    n("retraction_minimum_travel", 2.),
                ),
                val("filament_retraction_length", n("retraction_length", 0.8)).clamp(0., 3.),
                val("filament_retraction_speed", n("retraction_speed", 30.)).clamp(1., espeed)
                    * 60.,
                val("filament_deretraction_speed", n("deretraction_speed", 30.)).clamp(1., espeed)
                    * 60.,
                val("filament_z_hop", n("z_hop", 0.4)).clamp(0., 2.),
                if val("slow_down_for_layer_cooling", 1.) > 0. {
                    (len / val("slow_down_layer_time", 6.).max(1.))
                        .max(val("slow_down_min_speed", 12.))
                } else {
                    f32::MAX
                },
                val("filament_max_volumetric_speed", 12.).min(21.),
                (j == 0) as u8 as f32,
                change as u8 as f32,
            ]);
            p[38] = n("retract_length_toolchange", 2.).clamp(0., 4.);
            for (k, kind) in KINDS.into_iter().enumerate() {
                p[14 + k] = acceleration(c, kind, i == 0, last);
                p[20 + k] = speed(c, kind, i == 0, last);
                p[26 + k] = val("filament_flow_ratio", 1.)
                    * n("print_flow_ratio", 1.).clamp(0.8, 1.2)
                    * if i == 0 {
                        n("initial_layer_flow_ratio", 1.).clamp(0.8, 1.2)
                    } else if kind == Kind::Skin && last {
                        n("top_solid_infill_flow_ratio", 1.).clamp(0.8, 1.2)
                    } else {
                        1.
                    };
                p[32 + k] = crate::engine::width(c, kind, i == 0, last, plan.width);
            }
            text.clear();
            crate::blood::moves(run, &p, &mut state, &mut text);
            out.write_all(&text)?;
        }
    }
    write!(
        out,
        "M400\n{}M73 P100\n; EXECUTABLE_BLOCK_END\n",
        vars.render(trusted["machine_end_gcode"].as_str().unwrap())?
    )?;
    out.flush()?;
    Ok(())
}
#[test]
fn toolchange() {
    use crate::engine::{Layer, Line};
    let c: Value = serde_json::from_str(include_str!("../a1.json")).unwrap();
    let plan = Plan {
        floating: vec![],
        layers: vec![Layer {
            z: 0.2,
            h: 0.2,
            open: 0,
            lines: (0..4)
                .map(|i| Line {
                    a: Vec2::splat(115. + i as f32),
                    b: Vec2::splat(116. + i as f32),
                    kind: Kind::Outer,
                    slot: i,
                })
                .collect(),
        }],
        cfg: c,
        total: 1.,
        support_mm: 0.,
        width: 0.42,
    };
    let mut out = vec![];
    write(&plan, &mut out).unwrap();
    let s = String::from_utf8(out).unwrap();
    assert!(!s.contains(['{', '[']));
    for i in 0..4 {
        assert!(s.contains(&format!("M620 S{i}A")));
        assert!(s.contains(&format!("M621 S{i}A")));
        assert!(s.contains(&format!("\nT{i}\n")));
    }
    assert!(s.contains("M104 S0") && s.contains("M140 S0") && s.contains("G28"));
}

#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    #[ignore]
    fn four_colour_export() {
        let (m, c) = crate::model::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .find(|p| p.join("Nhim-A1/Nhim-A1-4-mau.3mf").exists())
                .unwrap()
                .join("Nhim-A1/Nhim-A1-4-mau.3mf"),
        )
        .unwrap();
        let mut plan = crate::engine::run(&m, &c).unwrap();
        let mut out = Vec::new();
        write(&plan, &mut out).unwrap();
        let g = std::str::from_utf8(&out).unwrap();
        let switches = g.matches("; AMS ").count();
        println!(
            "A1: {} layers, {} bytes, {} changes, {:?} g/g/cost",
            plan.layers.len(),
            g.len(),
            switches,
            estimate(&plan)
        );
        assert!(switches > 0);
        assert_eq!(g.matches("M620 S").count(), g.matches("M621 S").count());
        assert_eq!(g.matches("; CHANGE_LAYER").count(), plan.layers.len());
        assert!(!g.contains(['{', '[']) && !g.contains("NaN") && !g.contains(" inf"));
        for i in 0..4 {
            assert!(g.contains(&format!("\nT{i}\n")));
        }
        assert_eq!(g.matches("; AMS ").count(), g.matches("M620.10 A1").count());
        plan.cfg["nozzle_temperature"][0] = serde_json::json!("800");
        assert!(validate(&plan).is_err());
    }
}

#[cfg(test)]
mod digest {
    use super::*;
    fn hash(b: &[u8]) -> u64 {
        b.iter().fold(0xcbf29ce484222325, |h, &v| {
            (h ^ v as u64).wrapping_mul(0x100000001b3)
        })
    }
    // G-code and cost estimate for the files in VIG_GCODE. Compare two builds.
    #[test]
    #[ignore]
    fn digest_gcode() {
        let list = std::env::var("VIG_GCODE").unwrap_or_default();
        for path in list.split(':').filter(|s| !s.is_empty()) {
            let (m, c) = crate::model::load(path.as_ref()).unwrap();
            let plan = crate::engine::run(&m, &c).unwrap();
            let name = path.rsplit('/').next().unwrap();
            let mut out = vec![];
            match write(&plan, &mut out) {
                Ok(()) => println!("DIGEST {name} a1 {:016x} {}", hash(&out), out.len()),
                Err(e) => println!("DIGEST {name} a1 {e}"),
            }
            out.clear();
            plan.write(&mut out).unwrap();
            let e = estimate(&plan);
            println!(
                "DIGEST {name} sim {:016x} {:08x} {:08x} {:08x}",
                hash(&out),
                e.0.to_bits(),
                e.1.to_bits(),
                e.2.to_bits()
            );
        }
    }
}
