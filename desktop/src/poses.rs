use super::*;
use crate::engine::{self, Plan};
use glam::{Quat, Vec3};

fn rotated(p: &Mesh, q: Quat) -> Mesh {
    let mut out = p.clone();
    geometry::spin(&mut out.v, q.to_array());
    out.seat();
    out
}

// The largest supporting facets of the convex hull include natural tilted
// resting poses. Principal axes alone miss these on asymmetric pieces.
fn candidates(p: &Mesh) -> Result<Vec<Vec3>> {
    let axes = [Vec3::Z, -Vec3::Z, Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y];
    let mut dirs = axes.map(|v| v.to_array()).to_vec();
    let (verts, _, idx) = solid(p)?.hull().to_mesh_f32();
    geometry::facets(&verts, &idx, &mut dirs, 38);
    Ok(dirs.into_iter().map(Vec3::from).collect())
}
fn defects(p: &Plan) -> usize {
    p.floating.len()
        + p.layers
            .iter()
            .filter(|l| l.open > 0 || l.lines.is_empty() || l.h < 0.039)
            .count()
}
fn better(a: &Plan, b: &Plan) -> bool {
    defects(a) < defects(b) || (defects(a) == defects(b) && a.support_mm + 0.1 < b.support_mm)
}
pub(super) fn choose(
    p: &Mesh,
    axis: usize,
    c: &Value,
    auto: bool,
    optimize: bool,
    light: bool,
) -> Result<Check> {
    let base = print_pose(p, axis);
    let mut best = None;
    let mut dirs = vec![Vec3::Z];
    let mut sampled = 1;
    if optimize {
        let all = candidates(&base)?;
        sampled = all.len();
        let mut scored: Vec<_> = all
            .into_iter()
            .skip(1)
            .filter_map(|d| geometry::rank(&base.v, &base.i, d.into()).map(|r| (r, d)))
            .collect();
        scored.sort_by(|a, b| a.0.total_cmp(&b.0));
        dirs.extend(scored.into_iter().map(|(_, d)| d).take(10));
    }
    let mut reference = None;
    let mut tried = 0;
    let mut initial = 0;
    let mut original_pose = None;
    let mut failure = None;
    // A rough underside only shows its full foot a little higher up. A part with no
    // steady foot at all, like a loose strand of hair, still prints on supports.
    let passes = [Some(0.02), Some(0.2), auto.then_some(0.2)];
    let turns = (0..3).flat_map(|pass| dirs.iter().map(move |&d| (pass, d)));
    let mut unsteady = false;
    for (pass, d) in turns {
        if tried >= 4 || (pass > 0 && d == dirs[0] && tried > 0) {
            break;
        }
        let Some(foot) = passes[pass] else { break };
        let q = Quat::from_rotation_arc(d, Vec3::Z);
        let m = if d == Vec3::Z {
            base.clone()
        } else {
            rotated(&base, q)
        };
        let balance = match stability(&m, foot) {
            Ok(b) => b,
            Err(_) if pass == 2 => Value::Null,
            Err(_) => continue,
        };
        if pass < 2
            && d != Vec3::Z
            && (balance["base"].as_f64().unwrap() < 8. || balance["margin"].as_f64().unwrap() < 1.)
        {
            continue;
        }
        let mut trial = match engine::run(&m, c) {
            Ok(p) => p,
            Err(e) => {
                failure = Some(e);
                continue;
            }
        };
        tried += 1;
        unsteady = pass == 2;
        if d == Vec3::Z {
            reference = Some(trial.support_mm);
            initial = trial.floating.len()
        }
        let before = trial.support_mm;
        let mut style = "original";
        if light && (trial.support_mm > 0. || auto && !trial.floating.is_empty()) {
            let mut lean = c.clone();
            lean["enable_support"] = json!("1");
            lean["support_type"] = json!("tree(auto)");
            lean["support_style"] = json!("tree_slim");
            lean["tree_support_branch_distance"] = json!("5.5");
            if let Ok(other) = engine::run(&m, &lean)
                && better(&other, &trial)
            {
                trial = other;
                style = "slim";
            }
        }
        if auto && !trial.floating.is_empty() {
            let mut snug = c.clone();
            for (k, v) in [
                ("enable_support", "1"),
                ("support_type", "normal(auto)"),
                ("support_style", "snug"),
                ("support_threshold_angle", "50"),
                ("support_critical_regions_only", "0"),
                ("support_expansion", "0"),
            ] {
                snug[k] = json!(v)
            }
            if engine::num(c, "support_interface_top_layers", 0.) < 1. {
                snug["support_interface_top_layers"] = json!("2")
            }
            if let Ok(other) = engine::run(&m, &snug)
                && better(&other, &trial)
            {
                trial = other;
                style = "snug";
            }
        }
        if d == Vec3::Z {
            original_pose = Some(trial.support_mm)
        }
        if best
            .as_ref()
            .is_none_or(|(plan, _, _, _, _, _)| better(&trial, plan))
        {
            best = Some((trial, m, q, balance, style, before))
        }
    }
    let Some((plan, pose, rotation, balance, style, before)) = best else {
        return Err(failure.unwrap_or_else(|| {
            anyhow::anyhow!("Không tìm thấy hướng đặt vững trên bàn. Thử đổi trục hoặc mặt cắt.")
        }));
    };
    let mut support = vec![];
    for layer in &plan.layers {
        geometry::props(layer, &mut support);
    }
    let errors: Vec<_> = plan
        .layers
        .iter()
        .enumerate()
        .filter_map(|(i, l)| (l.open > 0 || l.lines.is_empty() || l.h < 0.039).then_some(i + 1))
        .collect();
    let angle = rotation.angle_between(Quat::IDENTITY).to_degrees();
    let result = json!({"layers":plan.layers.len(),"floating":plan.floating,"errors":errors,
        "support":plan.support_mm,"rotation":rotation.to_array(),"angle":angle,"balance":balance,
        "style":style,"before":before,"originalPose":original_pose,"reference":reference,
        "tried":tried,"sampled":sampled,"initial":initial,"switched":style=="snug","unsteady":unsteady});
    Ok(Check {
        cfg: plan.cfg,
        pose,
        result,
        support,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turns_over_a_top_heavy_part() {
        let body = Manifold::cube(8., 8., 16., true)
            .union(&Manifold::cube(32., 26., 3., true).translate(0., 0., 9.));
        let m = output(&body, &Mesh::default(), 2).unwrap();
        let cfg = json!({"layer_height":"0.2","enable_support":"1","support_style":"snug","support_threshold_angle":"45"});
        let check = choose(&m, 2, &cfg, false, true, false).unwrap();
        println!("T {:?}", check.result);
        assert!(check.result["angle"].as_f64().unwrap() > 1.);
        assert!(check.result["reference"].as_f64().unwrap() > 0.);
        assert_eq!(check.result["support"], json!(0.0));
        assert!(check.result["floating"].as_array().unwrap().is_empty());
        assert_eq!(check.pose.bounds().0.z, 0.);
    }
}
