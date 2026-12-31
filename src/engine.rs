// Geometry is quantised to micrometres for reliable contour stitching.
use crate::model::Mesh;
#[path = "tree.rs"]
mod tree;
use anyhow::{Context, Result, ensure};
use clipper2_rust::*;
use glam::Vec2;
use rayon::prelude::*;
use serde_json::Value;
use std::io::Write;
pub const USED: &str = "support_style support_interface_loop_pattern support_bottom_z_distance support_interface_bottom_layers support_bottom_interface_spacing support_object_first_layer_gap support_remove_small_overhang bridge_no_support max_bridge_length support_critical_regions_only tree_support_wall_count support_base_pattern support_interface_pattern support_angle enforce_support_layers top_shell_thickness bottom_shell_thickness only_one_wall_first_layer alternate_extra_wall wall_sequence is_infill_first wall_filament sparse_infill_filament solid_infill_filament support_filament support_interface_filament initial_layer_line_width outer_wall_line_width inner_wall_line_width infill_wall_overlap support_expansion xy_contour_compensation elefant_foot_compensation top_surface_density bottom_surface_density sparse_infill_pattern infill_direction infill_rotate_step sparse_infill_line_width initial_layer_infill_line_width internal_solid_infill_line_width top_surface_line_width support_line_width support_type tree_support_branch_angle tree_support_branch_distance tree_support_branch_diameter tree_support_tip_diameter tree_support_branch_diameter_angle travel_speed_z retraction_length retraction_speed retraction_minimum_travel layer_height initial_layer_print_height line_width wall_loops sparse_infill_density top_shell_layers bottom_shell_layers enable_support support_threshold_angle support_base_pattern_spacing support_interface_spacing support_interface_top_layers support_object_xy_distance support_top_z_distance support_on_build_plate_only support_speed support_interface_speed initial_layer_speed inner_wall_speed outer_wall_speed sparse_infill_speed internal_solid_infill_speed travel_speed filament_diameter filament_flow_ratio filament_max_volumetric_speed filament_colour printable_height printable_area";
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Kind {
    Outer,
    Inner,
    Fill,
    Skin,
    Support,
    Contact,
}
/// Blood reads and writes these directly. src/blood.rs checks the layout.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Line {
    pub a: Vec2,
    pub b: Vec2,
    pub kind: Kind,
    pub slot: u8,
}
pub struct Layer {
    pub z: f32,
    pub h: f32,
    pub lines: Vec<Line>,
    pub open: usize,
}
pub struct Plan {
    pub floating: Vec<usize>,
    pub layers: Vec<Layer>,
    pub width: f32,
    pub cfg: Value,
    pub support_mm: f32,
    pub total: f32,
}
pub fn num(c: &Value, k: &str, d: f32) -> f32 {
    let v = &c[k];
    let v = if v.is_array() { &v[0] } else { v };
    v.as_str()
        .and_then(|s| s.trim_end_matches('%').parse::<f32>().ok())
        .filter(|x| x.is_finite())
        .unwrap_or(d)
}
#[allow(dead_code)]
pub fn overhang(m: &Mesh, angle: f32) -> f32 {
    let limit = angle.to_radians().cos();
    m.i.chunks_exact(3)
        .map(|t| crate::blood::overhang([0, 1, 2].map(|i| m.v[t[i] as usize]), limit))
        .sum()
}
fn xy(p: Point64) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32) * 0.001
}
fn contours(edges: &[[i64; 4]]) -> (Paths64, usize) {
    let (loops, open) = crate::blood::stitch(edges.iter().copied());
    let loops: Vec<Vec<Point64>> = loops
        .iter()
        .map(|p| p.iter().map(|q| Point64::new(q[0], q[1])).collect())
        .collect();
    (
        simplify_paths(&union_subjects_64(&loops, FillRule::EvenOdd), 12., true),
        open,
    )
}
fn inset(p: &Paths64, w: f32) -> Paths64 {
    inflate_paths_64(
        p,
        -1000. * w as f64,
        JoinType::Miter,
        EndType::Polygon,
        2.,
        10.,
    )
}
fn raster(paths: &Paths64, g: &Grid, mask: &mut [u8], bit: u8) {
    let pts: Vec<[f32; 2]> = paths.iter().flatten().map(|&p| xy(p).into()).collect();
    let lens: Vec<_> = paths.iter().map(|p| p.len()).collect();
    crate::blood::raster(&g.frame(), &pts, &lens, mask, bit)
}
struct Grid {
    nx: usize,
    ny: usize,
    w: f32,
    origin: Vec2,
}
impl Grid {
    fn frame(&self) -> crate::blood::Frame {
        crate::blood::Frame {
            nx: self.nx,
            ny: self.ny,
            origin: self.origin.into(),
            w: self.w,
        }
    }
}
fn build_shell(
    (edges, slots): (Vec<[i64; 4]>, Vec<u8>),
    g: &Grid,
    walls: usize,
    z: f32,
    h: f32,
    c: &Value,
    first: bool,
) -> (Layer, Vec<u8>) {
    let (mut p, open) = contours(&edges);
    let offset = num(c, "xy_contour_compensation", 0.).clamp(-1., 1.)
        - if first {
            num(c, "elefant_foot_compensation", 0.).clamp(0., 1.)
        } else {
            0.
        };
    if offset.abs() > 0.0001 {
        p = inset(&p, -offset);
    }
    let outer = width(c, Kind::Outer, first, false, g.w);
    let inner = width(c, Kind::Inner, first, false, g.w);
    let overlap = num(c, "infill_wall_overlap", 0.).clamp(0., 50.) * g.w / 100.;
    let thick = outer + (walls - 1) as f32 * inner;
    let mut mask = vec![0; g.nx * g.ny];
    raster(&p, g, &mut mask, 1);
    let outside_first = c["wall_sequence"]
        .as_str()
        .unwrap_or("")
        .starts_with("outer");
    let mut rings = crate::blood::Rings::default();
    for order in 0..walls {
        let k = if outside_first {
            order
        } else {
            walls - 1 - order
        };
        let depth = if k == 0 {
            outer * 0.5
        } else {
            outer + (k as f32 - 0.5) * inner
        };
        let kind = if k == 0 { Kind::Outer } else { Kind::Inner };
        for path in inset(&p, depth) {
            rings.push(path.iter().map(|q| [q.x, q.y]), kind);
        }
    }
    // Painted models: each wall step takes the colour of the nearest surface.
    let n = if slots.iter().any(|&s| s != 0) { edges.len() } else { 0 };
    let lines = rings.lines(&edges[..n], &slots[..n], g.w, thick.max(1.));
    raster(&inset(&p, thick - overlap), g, &mut mask, 2);
    (Layer { z, h, lines, open }, mask)
}
pub fn width(c: &Value, k: Kind, first: bool, last: bool, base: f32) -> f32 {
    let key = if first {
        if matches!(k, Kind::Fill | Kind::Skin) {
            "initial_layer_infill_line_width"
        } else {
            "initial_layer_line_width"
        }
    } else {
        match k {
            Kind::Outer => "outer_wall_line_width",
            Kind::Inner => "inner_wall_line_width",
            Kind::Skin if last => "top_surface_line_width",
            Kind::Skin => "internal_solid_infill_line_width",
            Kind::Fill => "sparse_infill_line_width",
            _ => "support_line_width",
        }
    };
    let w = num(c, key, base);
    if w > 0. { w.clamp(0.2, 1.) } else { base }
}
pub fn run(m: &Mesh, c: &Value) -> Result<Plan> {
    let (lo, hi) = m.bounds();
    let n = |k, d| num(c, k, d);
    let h = n("layer_height", 0.2);
    let first = n("initial_layer_print_height", h);
    let w = n("line_width", 0.42);
    ensure!(
        (0.04..=1.).contains(&h) && (0.04..=1.).contains(&first) && (0.15..=2.).contains(&w),
        "Chiều cao lớp hoặc độ rộng đường ngoài phạm vi"
    );
    let bed = c["printable_area"][2]
        .as_str()
        .unwrap_or("256x256")
        .split_once('x')
        .unwrap_or(("256", "256"));
    ensure!(
        lo.min_element() >= -0.01
            && hi.x <= bed.0.parse::<f32>()? + 0.01
            && hi.y <= bed.1.parse::<f32>()? + 0.01
            && hi.z <= n("printable_height", 256.) + 0.01
            && hi.max_element() < 1500.,
        "Chỉ cắt một bàn. Mẫu vượt vùng in hoặc nằm dưới bàn."
    );
    let count = crate::blood::count(hi.z, first, h);
    ensure!((1..=40000).contains(&count), "Số lớp nằm ngoài phạm vi.");
    let g = Grid {
        nx: ((hi.x - lo.x) / w).ceil() as usize + 2,
        ny: ((hi.y - lo.y) / w).ceil() as usize + 2,
        origin: lo.truncate() + Vec2::splat(w * 0.5),
        w,
    };
    let f = g.frame();
    let area = f.area();
    ensure!(
        count * area <= 280_000_000,
        "Lưới quá lớn. Tăng chiều cao lớp hoặc độ rộng đường."
    );
    let walls = n("wall_loops", 2.).clamp(1., 12.) as usize;
    let planes = crate::blood::planes(hi.z, first, h, count);
    let count = planes.len();
    let paint = if m.paint.len() == m.i.len() / 3 { &m.paint[..] } else { &[] };
    let faces = crate::blood::Faces::new(&m.v, &m.i, paint);
    let (ids, ends) = faces
        .levels(&planes, 40_000_000)
        .context("Quá nhiều giao tuyến")?;
    let (mut layers, mut masks): (Vec<_>, Vec<_>) = (0..count)
        .into_par_iter()
        .map(|i| {
            let [mid, z, dh] = planes[i];
            let from = if i == 0 { 0 } else { ends[i - 1] };
            let edges = faces.slice(&ids[from..ends[i]], mid);
            let loops = if i == 0 && n("only_one_wall_first_layer", 0.) > 0. {
                1
            } else {
                walls + usize::from(i % 2 == 1 && n("alternate_extra_wall", 0.) > 0.)
            };
            build_shell(edges, &g, loops, z, dh, c, i == 0)
        })
        .unzip();
    // Project painted triangles onto the nearest occupied layer of each
    // affected XY cell. Horizontal surfaces do not intersect the slice plane.
    if paint.iter().any(|&s| s != 0) {
        faces.colour(&f, &mut masks, &planes);
    }
    let top = n("top_shell_layers", 4.)
        .max((n("top_shell_thickness", 0.) / h).ceil())
        .clamp(0., 50.) as usize;
    let bot = n("bottom_shell_layers", 3.)
        .max((n("bottom_shell_thickness", 0.) / h).ceil())
        .clamp(0., 50.) as usize;
    let dense = n("sparse_infill_density", 12.).clamp(0., 100.);
    let support = n("enable_support", 0.) > 0.;
    let plate = n("support_on_build_plate_only", 0.) > 0.;
    let angle = n("support_threshold_angle", 45.);
    let angle = if angle <= 0. {
        45.
    } else {
        angle.clamp(5., 89.)
    };
    let reach = (h / angle.to_radians().tan() / w).round().clamp(0., 8.) as usize;
    let xy_gap = (n("support_object_xy_distance", 0.35) / w)
        .ceil()
        .clamp(0., 10.) as usize;
    let gap = (n("support_top_z_distance", h) / h).round().clamp(0., 50.) as usize;
    let roof = n("support_interface_top_layers", 2.).clamp(0., 20.) as usize;
    let spacing = |k, d| 1 + (n(k, d) / w).round().clamp(0., 100.) as usize;
    let (base, contact) = (
        spacing("support_base_pattern_spacing", 2.5),
        spacing("support_interface_spacing", 0.4),
    );
    // Bits: 1 solid footprint, 2 interior, 4 skin, 8 support, 16 interface.
    crate::blood::bottom_skin(&f, &mut masks, bot);
    // A body can be connected in 3D while a new island starts in mid-air.
    // Find those starts in print order, independently of the overhang angle.
    let starts = crate::blood::islands(&f, &masks);
    // Mark new islands before the small-overhang filter. Bit 7 is free
    // on model cells (the AMS slot uses only bits 5 and 6).
    starts.mark(&mut masks, true);
    let critical = n("support_critical_regions_only", 0.) > 0.;
    let remove_small = n("support_remove_small_overhang", 0.) > 0.;
    let enforce = n("enforce_support_layers", 0.).clamp(0., 1000.) as usize;
    let below = (n("support_bottom_z_distance", h) / h)
        .round()
        .clamp(0., 50.) as usize;
    let bottom_roof = n("support_interface_bottom_layers", 2.).clamp(0., 20.) as usize;
    let bottom_spacing = spacing("support_bottom_interface_spacing", 0.5);
    let first_gap = (n("support_object_first_layer_gap", 0.2) / w)
        .ceil()
        .clamp(0., 8.) as usize;
    let bridge = support && n("bridge_no_support", 0.) > 0.;
    if bridge {
        // Zero in the A1 profile means unlimited. Stay with a length PLA spans well.
        let most = n("max_bridge_length", 0.);
        let most = if most > 0. { most.min(20.) } else { 10. };
        crate::blood::bridges(&f, &mut masks, ((most + 0.5) / w).round() as usize);
    }
    crate::blood::project(
        &f,
        &mut masks,
        &crate::blood::Projection {
            top,
            support,
            gap,
            enforce,
            critical,
            reach,
            clear: xy_gap,
            roof,
            skip_small: remove_small,
        },
    );
    if bridge {
        crate::blood::bridges(&f, &mut masks, 0);
    }
    starts.mark(&mut masks, false);
    let tree = support
        && c["support_type"]
            .as_str()
            .is_some_and(|s| s.starts_with("tree"));
    if tree {
        // Reserve vertical load paths for new islands that a thinning or
        // merging branch might miss. The same gap filters run on both.
        let posts = starts.posts(&mut masks, gap, plate);
        tree::grow(&g, &mut masks, c, h, xy_gap, roof, plate);
        starts.raise(&mut masks, &posts, roof);
    }
    // Give narrow unsupported tips a continuous post instead of isolated
    // extrusion dots. Grow in XY only through free cells, respecting the gap
    // beneath the model. Keep the same grid origin on every layer.
    if support && !tree {
        let margin = match c["support_style"].as_str() {
            Some("snug") => 0.,
            Some("grid") => 1.65,
            _ => 1.25,
        };
        let radius = ((margin + n("support_expansion", 0.)) / w)
            .ceil()
            .clamp(0., 7.) as usize;
        crate::blood::widen(&f, &mut masks, radius, gap, xy_gap);
    }
    if plate && support && !tree {
        crate::blood::from_plate(&f, &mut masks);
    }
    if support {
        crate::blood::landing(&f, &mut masks, plate, below, bottom_roof, first_gap);
    }

    // Island tips get a short contact roof on a bed-anchored column, only when the
    // complete column clears the model.
    if support {
        starts.anchor(&mut masks, gap, roof, xy_gap, first_gap);
    }
    let tree_walls = if tree {
        n("tree_support_wall_count", -1.).clamp(1., 4.) as usize
    } else {
        1
    };
    layers
        .par_iter_mut()
        .zip(masks.into_par_iter())
        .enumerate()
        .for_each(|(i, (layer, mask))| {
            let mut mask = mask;
            if support && i > 0 {
                // Keep interface edges on the interface tool, including thin tips.
                for region in 0..3 {
                    let contact_edge = region != 0;
                    let concentric = c["support_interface_pattern"] == "concentric";
                    if region == 2 && !concentric {
                        continue;
                    }
                    if contact_edge && !concentric && n("support_interface_loop_pattern", 0.) == 0.
                    {
                        continue;
                    }
                    let bit = if contact_edge { 16 } else { 8 };
                    let side = if concentric { region } else { 0 };
                    // Trace the perimeter instead of emitting disconnected single-cell moves.
                    let (edges, border) = crate::blood::border(&f, &mask, bit, side);
                    if !edges.is_empty() {
                        let (rings, _) = contours(&edges);
                        let mut offset = inset(&rings, 0.46 * w);
                        if contact_edge && concentric {
                            let mut depth = 0.46 * w;
                            for _ in 0..g.nx.min(g.ny) / 2 {
                                depth +=
                                    (if region == 2 { bottom_spacing } else { contact }) as f32 * w;
                                let inner = inset(&rings, depth);
                                if inner.is_empty() {
                                    break;
                                }
                                offset.extend(inner);
                            }
                        }
                        for shell in 1..if contact_edge { 1 } else { tree_walls } {
                            offset.extend(inset(&rings, (shell as f32 + 0.46) * w));
                        }
                        if !offset.is_empty() {
                            if contact_edge && concentric {
                                crate::blood::unmark(&mut mask, None, 16, side);
                            }
                            crate::blood::unmark(&mut mask, Some(&border), bit, 0);
                            let kind = if contact_edge { Kind::Contact } else { Kind::Support };
                            let mut rings = crate::blood::Rings::default();
                            for path in simplify_paths(&offset, 280. * w as f64, true) {
                                rings.push(path.iter().map(|q| [q.x, q.y]), kind);
                            }
                            layer.lines.extend(rings.lines(&[], &[], w, 1.));
                        }
                    }
                }
            }
            if support {
                // Generate base and interface hatching independently of the model infill.
                for interface in [false, true] {
                    let pattern = if interface {
                        &c["support_interface_pattern"]
                    } else {
                        &c["support_base_pattern"]
                    };
                    let cross = pattern == "grid"
                        || pattern == "rectilinear grid"
                        || pattern == "rectilinear-grid"
                        || (!interface && c["support_style"] == "grid");
                    let angle = n("support_angle", 0.).to_radians();
                    let vert =
                        (angle.sin().abs() > 0.707) ^ (i % 2 == 1 && pattern != "rectilinear");
                    for pass in 0..=usize::from(cross && i > 0) {
                        let vertical = vert ^ (pass == 1);
                        let (pitch, lower) = if interface {
                            (contact, bottom_spacing)
                        } else {
                            (base, 1)
                        };
                        layer.lines.extend(
                            crate::blood::hatch(
                                &f,
                                &mask,
                                vertical,
                                interface,
                                i == 0,
                                pitch,
                                lower,
                            ),
                        );
                    }
                }
            }
            let vert = i % 2 == 1;
            let surface = if i < bot {
                n("bottom_surface_density", 100.)
            } else {
                n("top_surface_density", 100.)
            }
            .clamp(0., 100.);
            let gyroid = c["sparse_infill_pattern"] == "gyroid" && dense > 0. && dense < 80.;
            if gyroid {
                gyroid_fill(
                    &mask,
                    &g,
                    layer,
                    dense,
                    (n("infill_direction", 0.) + i as f32 * n("infill_rotate_step", 0.))
                        .to_radians(),
                );
            }
            layer.lines.extend(
                crate::blood::infill(&f, &mask, vert, gyroid, dense, surface),
            );
        });
    // Per-object AMS choice includes inner walls and infill. Slot + 4 only colours
    // what is not painted. Keep supports on their configured slots. Recover bounding boxes from the saved face spans.
    let mut boxes = vec![];
    let mut last = 0usize;
    if let Some(rows) = c["vig_object_slots"].as_array() {
        for row in rows.iter().take(48) {
            let Ok((start, count, slot)) =
                serde_json::from_value::<(usize, usize, u8)>(row.clone())
            else {
                continue;
            };
            let end = start.saturating_add(count);
            if slot >= 8 || count == 0 || start < last || end > paint.len()
            {
                continue;
            }
            last = end;
            if let Some([x0, y0, x1, y1]) = faces.footprint(start..end, slot) {
                boxes.push([x0 - w, y0 - w, x1 + w, y1 + w, slot as f32]);
            }
        }
    }
    let slots = [
        "wall_filament",
        "wall_filament",
        "sparse_infill_filament",
        "solid_infill_filament",
        "support_filament",
        "support_interface_filament",
    ]
    .map(|k| n(k, 0.) as u8);
    let [total, support_mm] =
        crate::blood::finish(&mut layers, slots, &boxes, n("is_infill_first", 0.) > 0.);
    // A rounded top can end in a slice thinner than one line. Nothing is printed
    // there, so the print simply ends one layer earlier.
    while layers.last().is_some_and(|l| l.lines.is_empty() && l.open == 0) {
        layers.pop();
    }
    ensure!(total > 0., "Không tìm được đường in kín");
    Ok(Plan {
        floating: starts.floating(&mut layers, gap),
        layers,
        width: w,
        cfg: c.clone(),
        support_mm,
        total,
    })
}
// March the implicit gyroid at the current Z, trace connected chains and
// simplify them before travel planning. Clip at interior cells only.
fn gyroid_fill(mask: &[u8], g: &Grid, l: &mut Layer, density: f32, angle: f32) {
    let freq = std::f32::consts::TAU * density / (235. * g.w);
    let (sn, cs) = angle.sin_cos();
    let (sz, cz) = (l.z * freq).sin_cos();
    let seg = crate::blood::gyroid(&g.frame(), mask, [sn, cs, sz, cz, freq]);
    for chain in crate::blood::chain(seg.iter().map(|e| e.map(|v| v as i64 * 10))).iter() {
        let chain: Vec<_> = chain.iter().map(|q| Point64::new(q[0], q[1])).collect();
        let path = simplify_path(&chain, 35., false);
        for pair in path.windows(2) {
            l.lines.push(Line {
                a: xy(pair[0]),
                b: xy(pair[1]),
                kind: Kind::Fill,
                slot: 0,
            });
        }
    }
}
impl Plan {
    pub fn write(&self, mut out: impl Write) -> Result<()> {
        let c = &self.cfg;
        let n = |k, d| num(c, k, d);
        writeln!(
            out,
            "; VigStudio Lab 3D Printer - SIMULATION ONLY - no machine startup, heating, AMS purge or shutdown\nG21\nG90\nM83"
        )?;
        let param = |tool: usize, key: &str, d: f32| {
            c[key][tool]
                .as_str()
                .and_then(|s| s.parse::<f32>().ok())
                .filter(|x| x.is_finite())
                .unwrap_or(num(c, key, d))
        };
        let mut p = [0f32; 23];
        p[1] = n("retraction_length", 0.8).clamp(0., 10.);
        p[2] = 60. * n("retraction_speed", 30.).clamp(1., 100.);
        p[3] = n("travel_speed", 150.).clamp(1., 500.) * 60.;
        p[4] = n("retraction_minimum_travel", 2.).max(0.);
        for i in 0..4 {
            p[11 + i] = param(i, "filament_flow_ratio", 1.).clamp(0.1, 2.);
            p[15 + i] = param(i, "filament_max_volumetric_speed", 12.).clamp(1., 100.);
            p[19 + i] = param(i, "filament_diameter", 1.75).clamp(1., 4.);
        }
        let speeds = [
            "outer_wall_speed",
            "inner_wall_speed",
            "sparse_infill_speed",
            "internal_solid_infill_speed",
            "support_speed",
            "support_interface_speed",
        ];
        let mut state = [0.; 4];
        let mut text = Vec::new();
        for (i, l) in self.layers.iter().enumerate() {
            writeln!(out, ";LAYER:{i}\nG0 Z{:.4} F600", l.z)?;
            p[0] = self.width * l.h;
            for (v, k) in p[5..11].iter_mut().zip(speeds) {
                *v = n(if i == 0 { "initial_layer_speed" } else { k }, 40.).clamp(1., 500.);
            }
            text.clear();
            crate::blood::simulate(&l.lines, &p, &mut state, &mut text);
            out.write_all(&text)?;
        }
        out.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;
    fn cuboid(m: &mut Mesh, lo: [f32; 3], hi: [f32; 3], slot: u8) {
        let base = m.v.len() as u32;
        for i in 0..8 {
            m.v.push(std::array::from_fn(|axis| {
                if i & (1 << axis) == 0 {
                    lo[axis]
                } else {
                    hi[axis]
                }
            }))
        }
        for [a, b, c, d] in [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ] {
            m.i.extend([a, b, c, a, c, d].map(|v| v + base));
            m.paint.extend([slot, slot]);
        }
    }
    #[test]
    fn sliver_above_the_top_does_not_break_the_check() {
        // An island too thin to print is alone in the last layer, which is dropped.
        let mut m = Mesh::default();
        cuboid(&mut m, [10., 10., 0.], [20., 20., 1.8], 0);
        cuboid(&mut m, [30., 10., 1.8], [30.38, 20., 2.], 0);
        let p = run(&m, &json!({"layer_height":0.2,"line_width":"0.42"})).unwrap();
        assert_eq!(p.layers.len(), 9);
        assert!(p.floating.is_empty());
    }
    #[test]
    fn thin_last_layer_preserves_height() {
        for (height, h) in [(2.01, 0.2), (1.01, 0.04)] {
            let mut m = Mesh::default();
            cuboid(&mut m, [10., 10., 0.], [20., 20., height], 0);
            let p = run(&m, &json!({"layer_height":h})).unwrap();
            assert!(p.layers.iter().all(|l| l.h >= 0.039));
            assert!((p.layers.last().unwrap().z - height).abs() < 0.0001);
        }
    }
    #[test]
    fn wall_offset_top_and_ams() {
        let mut m = Mesh::default();
        cuboid(&mut m, [10., 10., 0.], [20., 20., 2.], 3);
        let c = json!({"layer_height":"0.2","line_width":"0.4","wall_loops":"2","sparse_infill_density":"0%","top_shell_layers":"1","bottom_shell_layers":"1","enable_support":"1","support_on_build_plate_only":"1"});
        let p = run(&m, &c).unwrap();
        assert_eq!(p.layers.len(), 10);
        assert_eq!(p.support_mm, 0.);
        assert!(
            p.layers
                .iter()
                .all(|l| l.open == 0 && l.lines.iter().all(|v| v.a.is_finite() && v.b.is_finite()))
        );
        assert!(
            p.layers[9]
                .lines
                .iter()
                .any(|v| v.kind == Kind::Skin && v.slot == 3)
        );
        assert!(
            p.layers[4]
                .lines
                .iter()
                .all(|v| v.slot == 3 && matches!(v.kind, Kind::Outer | Kind::Inner))
        );
        let outer: f32 = p.layers[4]
            .lines
            .iter()
            .filter(|l| l.kind == Kind::Outer)
            .map(|l| l.a.distance(l.b))
            .sum();
        assert!((outer - 38.4).abs() < 0.01);
        let mut buf = Vec::new();
        p.write(&mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        assert!(text.contains("T3\n"));
        assert_eq!(text.matches(";LAYER:").count(), 10);
    }
    #[test]
    fn supports_follow_the_model_filament() {
        let slots = |m: &Mesh, c: &Value| {
            let p = run(m, c).unwrap();
            assert_eq!(p.support_mm > 0., c["enable_support"] == "1");
            let all: Vec<_> = p.layers.iter().flat_map(|l| &l.lines).map(|l| l.slot).collect();
            all.windows(2).filter(|w| w[0] != w[1]).count()
        };
        let table = |post: u8, top: u8| {
            let mut m = Mesh::default();
            cuboid(&mut m, [10., 10., 0.], [14., 20., 4.], post);
            cuboid(&mut m, [10., 10., 4.], [30., 20., 5.], top);
            m
        };
        let mut c = json!({"layer_height":"0.2","enable_support":"1"});
        // Slot 2 + 4: the object is painted, its unpainted inside prints in slot 2.
        c["vig_object_slots"] = json!([[0, 24, 6]]);
        assert_eq!(slots(&table(2, 2), &c), 0);
        // With several colours, supports add no change to those of the model.
        c["vig_object_slots"] = json!([[0, 24, 5]]);
        let with = slots(&table(1, 3), &c);
        c["enable_support"] = json!("0");
        assert_eq!(slots(&table(1, 3), &c), with);
        c["enable_support"] = json!("1");
        c["vig_object_slots"] = json!([[0, 24, 6]]);
        c["support_filament"] = json!("1");
        assert!(slots(&table(2, 2), &c) > 5);
    }
    #[test]
    fn isolated_start_requires_contact() {
        let mut m = Mesh::default();
        cuboid(&mut m, [12., 10., 0.], [18., 20., 1.], 0);
        cuboid(&mut m, [24., 10., 1.], [32., 20., 2.], 0);
        let mut c = json!({"layer_height":"0.2","enable_support":"0"});
        assert_eq!(run(&m, &c).unwrap().floating, vec![6]);
        c["enable_support"] = json!("1");
        assert!(run(&m, &c).unwrap().floating.is_empty());
    }
    #[test]
    fn suspended_roof_and_gap() {
        let mut m = Mesh::default();
        cuboid(&mut m, [10., 10., 0.], [14., 20., 2.], 0);
        cuboid(&mut m, [10., 10., 2.], [30., 20., 3.], 1);
        assert!((overhang(&m, 45.) - 200.).abs() < 0.1);
        let mut c = json!({"layer_height":"0.2","enable_support":"1","support_top_z_distance":"0.2","support_interface_top_layers":"2","support_threshold_angle":"45","support_on_build_plate_only":"1"});
        let p = run(&m, &c).unwrap();
        assert!(p.support_mm > 0.);
        assert!(p.layers[0].lines.iter().any(|l| l.kind == Kind::Support));
        assert!(p.layers[8].lines.iter().any(|l| l.kind == Kind::Contact));
        assert!(
            p.layers[9]
                .lines
                .iter()
                .all(|l| !matches!(l.kind, Kind::Support | Kind::Contact))
        );
        c["support_style"] = json!("snug");
        let snug = run(&m, &c).unwrap();
        assert!(snug.support_mm < p.support_mm);
        c["support_interface_pattern"] = json!("concentric");
        c["support_interface_filament"] = json!("3");
        let rings = run(&m, &c).unwrap();
        let top = &rings.layers[8].lines;
        assert!(top.iter().any(|l| l.kind == Kind::Contact && l.slot == 2));
        assert!(!top.iter().any(|l| l.kind == Kind::Support));
        c["support_type"] = json!("tree(auto)");
        let mut lengths = vec![];
        for style in ["tree_slim", "tree_strong", "tree_organic", "tree_hybrid"] {
            c["support_style"] = json!(style);
            let plan = run(&m, &c).unwrap();
            assert!(plan.support_mm > 0.);
            lengths.push(plan.support_mm.round() as usize);
        }
        lengths.sort();
        lengths.dedup();
        assert_eq!(lengths.len(), 4);
        c["enable_support"] = json!("0");
        assert_eq!(run(&m, &c).unwrap().support_mm, 0.);
        c["layer_height"] = json!("0");
        assert!(run(&m, &c).is_err());
    }
    #[test]
    fn rounded_top_ends_with_a_printed_layer() {
        // A needle tip: the last slices are thinner than one line.
        let m = Mesh {
            v: vec![[0., 0., 0.], [20., 0., 0.], [0., 20., 0.], [7., 7., 10.]],
            i: vec![0, 2, 1, 0, 1, 3, 1, 2, 3, 2, 0, 3],
            paint: vec![0; 4],
            ..Default::default()
        };
        for h in ["0.12", "0.16", "0.2"] {
            let p = run(&m, &json!({"layer_height":h})).unwrap();
            assert!(p.layers.len() > 40);
            assert!(p.layers.iter().all(|l| !l.lines.is_empty() && l.open == 0));
        }
    }
    #[test]
    fn hole_is_empty() {
        let mut m = Mesh::default();
        cuboid(&mut m, [0., 0., 0.], [30., 30., 3.], 0);
        cuboid(&mut m, [10., 10., 0.], [20., 20., 3.], 0);
        let p = run(&m, &json!({"sparse_infill_density":"100%"})).unwrap();
        for l in &p.layers {
            assert!(l.lines.iter().all(|line| {
                let d = line.b - line.a;
                let origin = Vec2::splat(15.) - line.a;
                (origin - d * (origin.dot(d) / d.length_squared()).clamp(0., 1.)).length() > 4.5
            }));
        }
    }
    #[test]
    #[ignore]
    fn dragon_slice() {
        let (m, c) = crate::model::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .find(|p| {
                    p.join("Crystal-Dragon-A1/V4/Crystal-Dragon-A1-V4.3mf")
                        .exists()
                })
                .unwrap()
                .join("Crystal-Dragon-A1/V4/Crystal-Dragon-A1-V4.3mf"),
        )
        .unwrap();
        let t = std::time::Instant::now();
        let p = run(&m, &c).unwrap();
        println!(
            "Dragon {:?} {} layers; empty {:?}",
            t.elapsed(),
            p.layers.len(),
            p.layers
                .iter()
                .filter(|l| l.lines.is_empty())
                .map(|l| l.z)
                .collect::<Vec<_>>()
        );
        assert!(p.layers.iter().all(|l| l.open == 0));
        assert!(p.layers.iter().any(|l| l.lines.iter().any(|v| v.slot == 1)));
    }
    fn fingerprint(p: &Plan) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        let mut add = |v: u32| {
            for b in v.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
        };
        p.floating.iter().for_each(|&v| add(v as u32));
        for l in &p.layers {
            [
                l.z.to_bits(),
                l.h.to_bits(),
                l.open as u32,
                l.lines.len() as u32,
            ]
            .into_iter()
            .for_each(&mut add);
            for v in &l.lines {
                [v.a.x, v.a.y, v.b.x, v.b.y]
                    .into_iter()
                    .for_each(|f| add(f.to_bits()));
                add(v.kind as u32 * 8 + v.slot as u32);
            }
        }
        h
    }
    // Every support path in the mask code, plus infill and shell variants.
    fn variants() -> Vec<(&'static str, Value)> {
        vec![
            ("none", json!({"enable_support":"0"})),
            ("normal", json!({"support_type":"normal(auto)"})),
            (
                "normal-plate",
                json!({"support_type":"normal(auto)","support_on_build_plate_only":"1","support_remove_small_overhang":"1"}),
            ),
            (
                "grid",
                json!({"support_type":"normal(auto)","support_style":"grid","support_interface_pattern":"grid","support_expansion":"0.6"}),
            ),
            (
                "snug-concentric",
                json!({"support_type":"normal(auto)","support_style":"snug","support_interface_pattern":"concentric","support_critical_regions_only":"1"}),
            ),
            (
                "slim",
                json!({"support_type":"tree(auto)","support_style":"tree_slim"}),
            ),
            (
                "strong",
                json!({"support_type":"tree(auto)","support_style":"tree_strong","support_on_build_plate_only":"1","tree_support_wall_count":"2"}),
            ),
            (
                "organic",
                json!({"support_type":"tree(auto)","support_style":"tree_organic","support_interface_loop_pattern":"1"}),
            ),
            (
                "hybrid",
                json!({"support_type":"tree(auto)","support_style":"tree_hybrid","enforce_support_layers":"20"}),
            ),
            (
                "line-infill",
                json!({"support_type":"normal(auto)","sparse_infill_pattern":"rectilinear","sparse_infill_density":"35%","top_surface_density":"70","support_angle":"90"}),
            ),
        ]
    }
    fn merged(base: &Value, extra: &Value) -> Value {
        let mut c = base.clone();
        {
            c["enable_support"] = json!("1");
        }
        for (k, v) in extra.as_object().unwrap() {
            c[k] = v.clone();
        }
        c
    }
    // VIG_MODELS is a colon-separated list. Compare output between two builds.
    #[test]
    #[ignore]
    fn digest_models() {
        for path in std::env::var("VIG_MODELS")
            .unwrap_or_default()
            .split(':')
            .filter(|s| !s.is_empty())
        {
            let (m, base) = crate::model::load(path.as_ref()).unwrap();
            for (name, extra) in variants() {
                let t = std::time::Instant::now();
                let r = run(&m, &merged(&base, &extra));
                let ms = t.elapsed().as_millis();
                let file = path.rsplit('/').next().unwrap();
                match r {
                    Ok(p) => {
                        // The last value ignores slots and print order.
                        let paths = p.layers.iter().enumerate().fold(0u64, |h, (i, l)| {
                            l.lines.iter().fold(h, |h, v| {
                                let bits = [v.a.x, v.a.y, v.b.x, v.b.y].map(f32::to_bits);
                                let line = bits.into_iter().chain([v.kind as u32, i as u32]);
                                h.wrapping_add(line.fold(0xcbf29ce484222325, |h: u64, b| {
                                    (h ^ b as u64).wrapping_mul(0x100000001b3).rotate_left(23)
                                }))
                            })
                        });
                        let swaps = p.layers.iter().flat_map(|l| &l.lines).fold((9, 0), |(old, n), l| {
                            (l.slot, n + usize::from(old != 9 && old != l.slot))
                        });
                        println!("DIGEST {file} {name} {:016x} {ms} {paths:016x} {}", fingerprint(&p), swaps.1)
                    },
                    Err(e) => println!(
                        "DIGEST {file} {name} ERR:{} {ms}",
                        e.to_string().replace(' ', "_")
                    ),
                }
            }
        }
    }
    #[test]
    fn short_ceilings_are_bridged() {
        // A block over a pit that opens on the plate, and the same with a slot
        // through one side, which leaves an edge hanging.
        let pit = |wide: f32, open: bool| {
            let mut m = Mesh::default();
            let (lo, hi) = (20., 20. + wide);
            cuboid(&mut m, [10., 10., 0.], [lo, hi + 10., 3.], 0);
            cuboid(&mut m, [lo, 10., 0.], [hi, 20., 3.], 0);
            cuboid(&mut m, [lo, hi, 0.], [hi, hi + 10., 3.], 0);
            if !open {
                cuboid(&mut m, [hi, 10., 0.], [hi + 10., hi + 10., 3.], 0);
            }
            cuboid(&mut m, [10., 10., 3.], [hi + 10., hi + 10., 8.], 0);
            m
        };
        let used = |m: &Mesh, on: bool, style: &str| {
            let c = serde_json::json!({"enable_support":"1","layer_height":"0.2","support_type":style,"bridge_no_support":if on {"1"} else {"0"}});
            run(m, &c).unwrap().support_mm
        };
        for style in ["normal(auto)", "tree(auto)"] {
            assert!(used(&pit(7., false), false, style) > 0.);
            assert_eq!(used(&pit(7., false), true, style), 0.);
            for m in [pit(14., false), pit(7., true)] {
                assert_eq!(used(&m, true, style), used(&m, false, style));
                assert!(used(&m, true, style) > 0.);
            }
        }
    }
    fn synthetic() -> Mesh {
        let mut m = Mesh::default();
        cuboid(&mut m, [10., 10., 0.], [16., 26., 9.], 0);
        cuboid(&mut m, [10., 10., 9.], [36., 26., 11.], 1);
        cuboid(&mut m, [30., 12., 4.], [34., 16., 6.], 2);
        cuboid(&mut m, [40., 10., 0.], [58., 28., 1.6], 0);
        cuboid(&mut m, [44., 14., 5.], [54., 24., 7.03], 3);
        m
    }
    // Fingerprints of the last all-Rust engine (snapshot 2026-12-30). The Blood
    // kernels must reproduce every extrusion bit for bit.
    #[test]
    fn matches_rust_reference() {
        let expected: HashMap<&str, u64> = HashMap::from([
            ("grid", 0xcddfcc88233ae4eb),
            ("hybrid", 0xa8ce297c45cbd091),
            ("line-infill", 0x9d0da2eaab538027),
            ("none", 0x9348884e1bdc7023),
            ("normal", 0x59dbc22eec3357c8),
            ("normal-plate", 0x6778dcd4cf4f8b5e),
            ("organic", 0x14421f706cc1ee03),
            ("slim", 0x9bee90018bfadbf3),
            ("snug-concentric", 0x8bd8f1407d6360c1),
            ("strong", 0x5743a616bcbac952),
        ]);
        for (name, extra) in variants() {
            // That engine always printed supports from slot 1.
            let base = json!({"layer_height":"0.2","line_width":"0.42","support_filament":"1","support_interface_filament":"1"});
            let p = run(&synthetic(), &merged(&base, &extra)).unwrap();
            assert_eq!(fingerprint(&p), expected[name], "{name}");
        }
    }
}
