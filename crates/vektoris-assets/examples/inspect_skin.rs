//! Throwaway inspection tool for the Quaternius skeleton spike (#24); not library API.
//!
//! Usage: `cargo run -p vektoris-assets --example inspect_skin -- [--joints] [--clips] FILE...`
//!
//! Reads each glTF/GLB file (never decodes images) and prints, per file, the skins
//! (joint count, hierarchy, rest pose, inverse bind matrices), the node-hierarchy scale
//! above the skeleton, mesh bounds and the animation clips (duration, channel targets,
//! root displacement, first-to-last pose gap as a loop-suitability measure). The first
//! file with a skin is the reference: every other file is compared with it (joint names,
//! parents, rest positions in metres, inverse bind matrices, clip targets).
//!
//! `--joints` adds a per-joint table for every skin, `--clips` a per-clip table.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "command-line example: reports to the terminal"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use gltf::animation::util::ReadOutputs;
use gltf::animation::{Interpolation, Property};
use vektoris_core::glam::{Mat4, Quat, Vec3};

/// One joint of a skin, in skin order.
struct Joint {
    name: String,
    /// Name of the parent node when it is also a joint of the same skin.
    parent: Option<String>,
    depth: usize,
    local_translation_m: Vec3,
    local_rotation: Quat,
    local_scale: Vec3,
    /// Rest position in the file's world space (all ancestor nodes applied), metres.
    rest_world_m: Vec3,
    /// Rest orientation in the file's world space.
    rest_world_rotation: Quat,
    inverse_bind: Mat4,
}

/// One skin of a file.
struct Rig {
    label: String,
    joints: Vec<Joint>,
    /// Product of the scales of all non-joint ancestors of the skeleton root.
    armature_scale: Vec3,
    /// Names of non-joint ancestors of the skeleton root, outermost first.
    armature_chain: Vec<String>,
}

/// One animation clip.
struct Clip {
    name: String,
    duration_s: f32,
    channels: usize,
    targets: BTreeSet<String>,
    /// Joints with a translation channel.
    translation_targets: BTreeSet<String>,
    /// Joints with a scale channel.
    scale_targets: BTreeSet<String>,
    /// Per joint: largest distance (m) of any translation key from the node's rest translation.
    translation_dev_m: BTreeMap<String, f32>,
    /// Per joint: largest |scale - 1| of any scale key.
    scale_dev: BTreeMap<String, f32>,
    /// Most keyframes on any channel.
    max_keys: usize,
    /// Interpolation modes used by the clip's samplers.
    interpolation: BTreeSet<String>,
    /// Translation of shallow joints (depth <= 1): name, first-to-last delta in metres.
    root_deltas_m: Vec<(String, Vec3)>,
    /// Largest rotation difference in degrees between first and last key over all channels.
    loop_gap_deg: f32,
    /// Largest translation difference in metres between first and last key.
    loop_gap_m: f32,
}

/// Everything read from one file.
struct Inspected {
    path: String,
    node_count: usize,
    mesh_vertices: usize,
    /// Min/max of all POSITION accessors (mesh space, ignoring node transforms).
    mesh_min_max: Option<(Vec3, Vec3)>,
    rigs: Vec<Rig>,
    clips: Vec<Clip>,
}

fn main() -> ExitCode {
    let mut joints_table = false;
    let mut clips_table = false;
    let mut files = Vec::new();
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--joints" => joints_table = true,
            "--clips" => clips_table = true,
            _ => files.push(arg),
        }
    }
    if files.is_empty() {
        eprintln!("usage: inspect_skin [--joints] [--clips] FILE...");
        return ExitCode::from(2);
    }
    let mut inspected = Vec::new();
    for file in &files {
        match inspect(Path::new(file)) {
            Ok(i) => inspected.push(i),
            Err(e) => {
                eprintln!("{file}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    for i in &inspected {
        report(i, joints_table, clips_table);
    }
    compare(&inspected);
    ExitCode::SUCCESS
}

fn inspect(path: &Path) -> Result<Inspected, Box<dyn Error>> {
    let gltf = gltf::Gltf::open(path)?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let buffers = gltf::import_buffers(&gltf.document, Some(base), gltf.blob.clone())?;
    let doc = &gltf.document;

    // Parent map and world matrices of every node.
    let mut parent_of: BTreeMap<usize, usize> = BTreeMap::new();
    for node in doc.nodes() {
        for child in node.children() {
            parent_of.insert(child.index(), node.index());
        }
    }
    let nodes: Vec<gltf::Node> = doc.nodes().collect();
    let world = |index: usize| -> Mat4 {
        let mut chain = vec![index];
        let mut cur = index;
        while let Some(&p) = parent_of.get(&cur) {
            chain.push(p);
            cur = p;
        }
        chain
            .iter()
            .rev()
            .filter_map(|&n| nodes.get(n))
            .fold(Mat4::IDENTITY, |acc, n| {
                acc * Mat4::from_cols_array_2d(&n.transform().matrix())
            })
    };
    let node_name = |n: &gltf::Node| -> String {
        n.name()
            .map_or_else(|| format!("#{}", n.index()), str::to_owned)
    };

    let mut rigs = Vec::new();
    for skin in doc.skins() {
        let joint_nodes: Vec<gltf::Node> = skin.joints().collect();
        let joint_indices: BTreeSet<usize> = joint_nodes.iter().map(gltf::Node::index).collect();
        let reader = skin.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
        let ibms: Vec<Mat4> = reader
            .read_inverse_bind_matrices()
            .map(|it| it.map(|m| Mat4::from_cols_array_2d(&m)).collect())
            .unwrap_or_default();
        let mut joints = Vec::new();
        for (k, node) in joint_nodes.iter().enumerate() {
            let parent = parent_of
                .get(&node.index())
                .filter(|p| joint_indices.contains(p))
                .and_then(|p| nodes.get(*p))
                .map(&node_name);
            let mut depth = 0;
            let mut cur = node.index();
            while let Some(&p) = parent_of.get(&cur) {
                if !joint_indices.contains(&p) {
                    break;
                }
                depth += 1;
                cur = p;
            }
            let (t, r, s) = node.transform().decomposed();
            joints.push(Joint {
                name: node_name(node),
                parent,
                depth,
                local_translation_m: Vec3::from(t),
                local_rotation: Quat::from_array(r),
                local_scale: Vec3::from(s),
                rest_world_m: world(node.index()).w_axis.truncate(),
                rest_world_rotation: Quat::from_mat4(&world(node.index())),
                inverse_bind: ibms.get(k).copied().unwrap_or(Mat4::IDENTITY),
            });
        }
        // Non-joint ancestors of the skeleton root.
        let mut armature_scale = Vec3::ONE;
        let mut armature_chain = Vec::new();
        if let Some(root) = joint_nodes.iter().find(|n| {
            parent_of
                .get(&n.index())
                .is_none_or(|p| !joint_indices.contains(p))
        }) {
            let mut cur = root.index();
            let mut chain = Vec::new();
            while let Some(&p) = parent_of.get(&cur) {
                chain.push(p);
                cur = p;
            }
            for &n in chain.iter().rev() {
                if let Some(node) = nodes.get(n) {
                    armature_scale *= Vec3::from(node.transform().decomposed().2);
                    armature_chain.push(node_name(node));
                }
            }
        }
        rigs.push(Rig {
            label: format!("skin {} ({})", skin.index(), skin.name().unwrap_or("-")),
            joints,
            armature_scale,
            armature_chain,
        });
    }

    let mut mesh_vertices = 0;
    let mut mesh_min_max: Option<(Vec3, Vec3)> = None;
    for mesh in doc.meshes() {
        for prim in mesh.primitives() {
            if let Some(acc) = prim.get(&gltf::Semantic::Positions) {
                mesh_vertices += acc.count();
                let lo = json_vec3(acc.min());
                let hi = json_vec3(acc.max());
                if let (Some(lo), Some(hi)) = (lo, hi) {
                    mesh_min_max = Some(match mesh_min_max {
                        Some((a, b)) => (a.min(lo), b.max(hi)),
                        None => (lo, hi),
                    });
                }
            }
        }
    }

    // Joint depth by node index, for root-motion selection.
    let mut depth_by_node: BTreeMap<usize, usize> = BTreeMap::new();
    for skin in doc.skins() {
        let set: BTreeSet<usize> = skin.joints().map(|n| n.index()).collect();
        for node in skin.joints() {
            let mut depth = 0;
            let mut cur = node.index();
            while let Some(&p) = parent_of.get(&cur) {
                if !set.contains(&p) {
                    break;
                }
                depth += 1;
                cur = p;
            }
            depth_by_node.entry(node.index()).or_insert(depth);
        }
    }

    let mut clips = Vec::new();
    for anim in doc.animations() {
        let mut targets = BTreeSet::new();
        let mut translation_targets = BTreeSet::new();
        let mut scale_targets = BTreeSet::new();
        let mut translation_dev_m: BTreeMap<String, f32> = BTreeMap::new();
        let mut scale_dev: BTreeMap<String, f32> = BTreeMap::new();
        let mut max_keys = 0_usize;
        let mut interpolation: BTreeSet<String> = BTreeSet::new();
        let mut channels = 0;
        let mut duration_s = 0.0_f32;
        let mut root_deltas_m = Vec::new();
        let mut loop_gap_deg = 0.0_f32;
        let mut loop_gap_m = 0.0_f32;
        for ch in anim.channels() {
            channels += 1;
            let target = ch.target();
            let node = target.node();
            targets.insert(node_name(&node));
            match target.property() {
                Property::Translation => {
                    translation_targets.insert(node_name(&node));
                }
                Property::Scale => {
                    scale_targets.insert(node_name(&node));
                }
                _ => {}
            }
            let reader = ch.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
            if let Some(inputs) = reader.read_inputs() {
                let times: Vec<f32> = inputs.collect();
                duration_s = duration_s.max(times.last().copied().unwrap_or(0.0));
                max_keys = max_keys.max(times.len());
            }
            interpolation.insert(format!("{:?}", ch.sampler().interpolation()));
            let cubic = ch.sampler().interpolation() == Interpolation::CubicSpline;
            let Some(outputs) = reader.read_outputs() else {
                continue;
            };
            // For cubic splines the values sit at 3k+1.
            let pick = |len: usize| -> Option<(usize, usize)> {
                if cubic {
                    (len >= 6).then(|| (1, len - 2))
                } else {
                    (len >= 1).then(|| (0, len - 1))
                }
            };
            match (target.property(), outputs) {
                (Property::Translation, ReadOutputs::Translations(it)) => {
                    let v: Vec<Vec3> = it.map(Vec3::from).collect();
                    let rest = Vec3::from(node.transform().decomposed().0);
                    let dev = key_values(&v, cubic)
                        .map(|t| (*t - rest).length())
                        .fold(0.0_f32, f32::max);
                    let entry = translation_dev_m.entry(node_name(&node)).or_insert(0.0);
                    *entry = entry.max(dev);
                    if let Some((a, b)) =
                        pick(v.len()).and_then(|(a, b)| Some((v.get(a)?, v.get(b)?)))
                    {
                        loop_gap_m = loop_gap_m.max((*b - *a).length());
                        if depth_by_node.get(&node.index()).is_some_and(|d| *d <= 1) {
                            root_deltas_m.push((node_name(&node), *b - *a));
                        }
                    }
                }
                (Property::Rotation, ReadOutputs::Rotations(it)) => {
                    let v: Vec<Quat> = it.into_f32().map(Quat::from_array).collect();
                    if let Some((a, b)) =
                        pick(v.len()).and_then(|(a, b)| Some((v.get(a)?, v.get(b)?)))
                    {
                        let dot = a.dot(*b).abs().min(1.0);
                        loop_gap_deg = loop_gap_deg.max(2.0 * dot.acos().to_degrees());
                    }
                }
                (Property::Scale, ReadOutputs::Scales(it)) => {
                    let v: Vec<Vec3> = it.map(Vec3::from).collect();
                    let dev = key_values(&v, cubic)
                        .map(|s| (*s - Vec3::ONE).abs().max_element())
                        .fold(0.0_f32, f32::max);
                    let entry = scale_dev.entry(node_name(&node)).or_insert(0.0);
                    *entry = entry.max(dev);
                }
                _ => {}
            }
        }
        clips.push(Clip {
            name: anim.name().unwrap_or("-").to_owned(),
            duration_s,
            channels,
            targets,
            translation_targets,
            scale_targets,
            translation_dev_m,
            scale_dev,
            max_keys,
            interpolation,
            root_deltas_m,
            loop_gap_deg,
            loop_gap_m,
        });
    }

    Ok(Inspected {
        path: path.display().to_string(),
        node_count: nodes.len(),
        mesh_vertices,
        mesh_min_max,
        rigs,
        clips,
    })
}

/// The keyframe values of a channel; cubic splines store (in-tangent, value, out-tangent).
fn key_values(v: &[Vec3], cubic: bool) -> impl Iterator<Item = &Vec3> {
    let (skip, step) = if cubic { (1, 3) } else { (0, 1) };
    v.iter().skip(skip).step_by(step)
}

fn json_vec3(v: Option<gltf::json::Value>) -> Option<Vec3> {
    let arr = v?;
    let a = arr.as_array()?;
    #[expect(clippy::cast_possible_truncation, reason = "inspection output only")]
    let f = |i: usize| {
        a.get(i)
            .and_then(gltf::json::Value::as_f64)
            .map(|x| x as f32)
    };
    Some(Vec3::new(f(0)?, f(1)?, f(2)?))
}

fn report(i: &Inspected, joints_table: bool, clips_table: bool) {
    println!("== {}", i.path);
    println!(
        "nodes {}, mesh vertices {}, skins {}, clips {}",
        i.node_count,
        i.mesh_vertices,
        i.rigs.len(),
        i.clips.len()
    );
    if let Some((lo, hi)) = i.mesh_min_max {
        println!(
            "mesh POSITION min {lo:.4?} max {hi:.4?} (extent {:.4?})",
            hi - lo
        );
    }
    for rig in &i.rigs {
        println!(
            "{}: {} joints, ancestors {:?}, ancestor scale {:.4?}",
            rig.label,
            rig.joints.len(),
            rig.armature_chain,
            rig.armature_scale
        );
        if let Some(top) = rig
            .joints
            .iter()
            .map(|j| j.rest_world_m.y)
            .max_by(f32::total_cmp)
        {
            println!("  highest joint rest y = {top:.4} m");
        }
        if joints_table {
            println!(
                "  idx name | parent | local t (m) | local r (xyzw) | local s | rest world (m) | ibm translation"
            );
            for (k, j) in rig.joints.iter().enumerate() {
                let ibm_pos = j.inverse_bind.inverse().w_axis.truncate();
                println!(
                    "  {k:3} {}{} | {} | {:.4?} | {:.4?} | {:.3?} | {:.4?} | {:.4?}",
                    "  ".repeat(j.depth),
                    j.name,
                    j.parent.as_deref().unwrap_or("-"),
                    j.local_translation_m,
                    j.local_rotation,
                    j.local_scale,
                    j.rest_world_m,
                    ibm_pos
                );
            }
        }
    }
    if clips_table {
        println!("  clip | dur s | channels | root deltas (m) | loop gap deg / m");
        for c in &i.clips {
            let deltas: Vec<String> = c
                .root_deltas_m
                .iter()
                .map(|(n, d)| format!("{n}:{:.2?}", d))
                .collect();
            println!(
                "  {} | {:.3} | {} | {} | {:.1} / {:.3}",
                c.name,
                c.duration_s,
                c.channels,
                deltas.join(" "),
                c.loop_gap_deg,
                c.loop_gap_m
            );
        }
    } else if !i.clips.is_empty() {
        let total: f32 = i.clips.iter().map(|c| c.duration_s).sum();
        let modes: BTreeSet<&str> = i
            .clips
            .iter()
            .flat_map(|c| c.interpolation.iter().map(String::as_str))
            .collect();
        let keys = i.clips.iter().map(|c| c.max_keys).max().unwrap_or(0);
        let channels: BTreeSet<usize> = i.clips.iter().map(|c| c.channels).collect();
        println!(
            "  total clip time {total:.1} s; channel counts per clip {channels:?}; interpolation {modes:?}; most keys on one channel {keys} (use --clips for the table)"
        );
    }
}

fn compare(all: &[Inspected]) {
    let Some(reference) = all.iter().find(|i| !i.rigs.is_empty()) else {
        println!("no skins found");
        return;
    };
    let Some(ref_rig) = reference.rigs.first() else {
        return;
    };
    let ref_names: BTreeSet<&str> = ref_rig.joints.iter().map(|j| j.name.as_str()).collect();
    println!(
        "\n== comparison against {} / {}",
        reference.path, ref_rig.label
    );
    for i in all {
        println!("-- {}", i.path);
        for rig in &i.rigs {
            let same_order = rig.joints.len() == ref_rig.joints.len()
                && rig
                    .joints
                    .iter()
                    .zip(&ref_rig.joints)
                    .all(|(a, b)| a.name == b.name);
            let names: BTreeSet<&str> = rig.joints.iter().map(|j| j.name.as_str()).collect();
            let only_here: Vec<&&str> = names.difference(&ref_names).collect();
            let only_ref: Vec<&&str> = ref_names.difference(&names).collect();
            let ref_by_name: BTreeMap<&str, &Joint> = ref_rig
                .joints
                .iter()
                .map(|j| (j.name.as_str(), j))
                .collect();
            let mut parent_diffs = Vec::new();
            let mut rot_over_1deg: Vec<String> = Vec::new();
            let mut world_rot_over_1deg: Vec<String> = Vec::new();
            let mut max_world_rot_deg = (0.0_f32, String::new());
            let mut max_pos = (0.0_f32, String::new());
            let mut max_ibm = (0.0_f32, String::new());
            let mut max_local_rot_deg = (0.0_f32, String::new());
            let mut max_local_t = (0.0_f32, String::new());
            for j in &rig.joints {
                let Some(r) = ref_by_name.get(j.name.as_str()) else {
                    continue;
                };
                if j.parent != r.parent {
                    parent_diffs.push(j.name.clone());
                }
                let wrot = 2.0
                    * j.rest_world_rotation
                        .dot(r.rest_world_rotation)
                        .abs()
                        .min(1.0)
                        .acos()
                        .to_degrees();
                if wrot > 1.0 {
                    world_rot_over_1deg.push(format!("{}:{wrot:.1}", j.name));
                }
                if wrot > max_world_rot_deg.0 {
                    max_world_rot_deg = (wrot, j.name.clone());
                }
                let pos = (j.rest_world_m - r.rest_world_m).length();
                if pos > max_pos.0 {
                    max_pos = (pos, j.name.clone());
                }
                let ibm = (j.inverse_bind.to_cols_array())
                    .iter()
                    .zip(r.inverse_bind.to_cols_array())
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0_f32, f32::max);
                if ibm > max_ibm.0 {
                    max_ibm = (ibm, j.name.clone());
                }
                let rot = 2.0
                    * j.local_rotation
                        .dot(r.local_rotation)
                        .abs()
                        .min(1.0)
                        .acos()
                        .to_degrees();
                if rot > 1.0 {
                    rot_over_1deg.push(format!("{}:{rot:.1}", j.name));
                }
                if rot > max_local_rot_deg.0 {
                    max_local_rot_deg = (rot, j.name.clone());
                }
                let lt = (j.local_translation_m - r.local_translation_m).length();
                if lt > max_local_t.0 {
                    max_local_t = (lt, j.name.clone());
                }
            }
            println!(
                "  {}: {} joints (ref {}), same names+order: {same_order}",
                rig.label,
                rig.joints.len(),
                ref_rig.joints.len()
            );
            println!("    names only here: {only_here:?}; only in reference: {only_ref:?}");
            println!("    parent differences: {parent_diffs:?}");
            println!(
                "    max rest world position diff {:.5} m ({}); max local translation diff {:.5} m ({}); max local rotation diff {:.3} deg ({})",
                max_pos.0,
                max_pos.1,
                max_local_t.0,
                max_local_t.1,
                max_local_rot_deg.0,
                max_local_rot_deg.1
            );
            println!(
                "    max inverse bind matrix element diff {:.6} ({})",
                max_ibm.0, max_ibm.1
            );
            println!(
                "    max rest WORLD rotation diff {:.1} deg ({}); joints over 1 deg ({}): {}",
                max_world_rot_deg.0,
                max_world_rot_deg.1,
                world_rot_over_1deg.len(),
                world_rot_over_1deg.join(" ")
            );
            println!(
                "    joints whose local rest rotation differs > 1 deg ({}): {}",
                rot_over_1deg.len(),
                rot_over_1deg.join(" ")
            );
        }
        if !i.clips.is_empty() {
            let own: BTreeSet<&str> = i
                .rigs
                .iter()
                .flat_map(|r| r.joints.iter().map(|j| j.name.as_str()))
                .collect();
            let mut missing_ref: BTreeMap<&str, usize> = BTreeMap::new();
            let mut missing_own: BTreeMap<&str, usize> = BTreeMap::new();
            let mut covered: BTreeSet<&str> = BTreeSet::new();
            for c in &i.clips {
                for t in &c.targets {
                    covered.insert(t.as_str());
                    if !ref_names.contains(t.as_str()) {
                        *missing_ref.entry(t.as_str()).or_default() += 1;
                    }
                    if !own.contains(t.as_str()) {
                        *missing_own.entry(t.as_str()).or_default() += 1;
                    }
                }
            }
            let unanimated: Vec<&&str> = ref_names.difference(&covered).collect();
            println!(
                "  clips: {}; target names absent from reference skin: {missing_ref:?}; absent from the file's own skin: {missing_own:?}",
                i.clips.len()
            );
            println!("    reference joints never animated by any clip here: {unanimated:?}");
            let translated: BTreeSet<&str> = i
                .clips
                .iter()
                .flat_map(|c| c.translation_targets.iter().map(String::as_str))
                .collect();
            let scaled: BTreeSet<&str> = i
                .clips
                .iter()
                .flat_map(|c| c.scale_targets.iter().map(String::as_str))
                .collect();
            println!(
                "    joints with translation channels in any clip: {}; with scale channels: {}",
                translated.len(),
                scaled.len()
            );
            // Largest deviation over all clips, per joint.
            let mut t_dev: BTreeMap<&str, f32> = BTreeMap::new();
            let mut s_dev: BTreeMap<&str, f32> = BTreeMap::new();
            for c in &i.clips {
                for (n, d) in &c.translation_dev_m {
                    let e = t_dev.entry(n.as_str()).or_insert(0.0);
                    *e = e.max(*d);
                }
                for (n, d) in &c.scale_dev {
                    let e = s_dev.entry(n.as_str()).or_insert(0.0);
                    *e = e.max(*d);
                }
            }
            let t_over: Vec<String> = t_dev
                .iter()
                .filter(|(_, d)| **d > 1e-3)
                .map(|(n, d)| format!("{n}:{d:.4}"))
                .collect();
            let s_over: Vec<String> = s_dev
                .iter()
                .filter(|(_, d)| **d > 1e-3)
                .map(|(n, d)| format!("{n}:{d:.4}"))
                .collect();
            println!(
                "    translation keys deviating > 1 mm from the node's rest translation ({}): {}",
                t_over.len(),
                t_over.join(" ")
            );
            println!(
                "    scale keys deviating > 0.001 from 1 ({}): {}",
                s_over.len(),
                s_over.join(" ")
            );
        }
    }
}
