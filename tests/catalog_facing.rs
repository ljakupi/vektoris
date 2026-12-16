//! Facing of the bundled suburban houses, road signs, traffic lights and highway gantries
//! (issue #131): they are turned to +Z by a per-file `forward` in their pack manifests,
//! and the documentation no longer lists them as exceptions.
//!
//! AC6 (nothing else changes) is covered by the existing `catalog*.rs` tests.

use std::collections::BTreeSet;

use vektoris_assets::catalog::{Catalog, CatalogEntry};
use vektoris_assets::normalize::Axis;
use vektoris_testkit::paths::workspace_root;

const SUBURBAN_FOLDER: &str = "kenney_city_kit_suburban";
const ROADS_FOLDER: &str = "kenney_city_kit_roads";

/// The signs, lights and gantries named in the issue's scope, plus the loose parts
/// (`street/road_sign_object_*`, `street/traffic_light_object_*`) in the roads manifest.
const FACING_NEG_X: [&str; 14] = [
    "street/road_sign_object_stop",
    "street/road_sign_object_street",
    "street/road_sign_object_warning",
    "street/road_sign_stop",
    "street/road_sign_street",
    "street/road_sign_warning",
    "street/sign_highway",
    "street/sign_highway_detailed",
    "street/sign_highway_wide",
    "street/traffic_light",
    "street/traffic_light_hanging",
    "street/traffic_light_object_hanging",
    "street/traffic_light_object_horizontal",
    "street/traffic_light_object_vertical",
];

/// The blank sign whose facing the implementer decides from renders.
const UNDECIDED: &str = "street/road_sign_empty_hanging";

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("Catalog::bundled() failed: {e}"),
    }
}

/// Entries whose `file` lies in the given folder under `core/kenney/`; fails unless there
/// are exactly `count`, so that no check passes on an empty pack.
fn pack_entries<'a>(catalog: &'a Catalog, folder: &str, count: usize) -> Vec<&'a CatalogEntry> {
    let prefix = format!("core/kenney/{folder}/");
    let entries: Vec<_> = catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(&prefix))
        .collect();
    assert_eq!(entries.len(), count, "entries under {prefix}");
    entries
}

/// Lists the entries whose `normalize.forward` is not `expected(id)`.
fn wrong_forward(entries: &[&CatalogEntry], expected: impl Fn(&str) -> Axis) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.normalize.forward != expected(&e.id))
        .map(|e| {
            format!(
                "{}: forward {:?}, expected {:?}",
                e.id,
                e.normalize.forward,
                expected(&e.id)
            )
        })
        .collect()
}

// AC4: exactly the 21 houses of the suburban kit have forward -z, the other 19 entries +z.
#[test]
fn only_the_suburban_houses_are_turned_from_minus_z() {
    let catalog = bundled();
    let entries = pack_entries(&catalog, SUBURBAN_FOLDER, 40);
    let houses: BTreeSet<String> = ('a'..='u').map(|c| format!("building/house_{c}")).collect();
    let found = entries.iter().filter(|e| houses.contains(&e.id)).count();
    assert_eq!(found, 21, "houses in the suburban kit");
    let wrong = wrong_forward(&entries, |id| {
        if houses.contains(id) {
            Axis::NegZ
        } else {
            Axis::PosZ
        }
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// AC5: the signs, lights, gantries and their loose parts have forward -x; every other
// entry of the roads kit (all road tiles included) keeps +z.
#[test]
fn only_road_signs_and_lights_are_turned_from_minus_x() {
    let catalog = bundled();
    let mut entries = pack_entries(&catalog, ROADS_FOLDER, 95);
    let found = entries
        .iter()
        .filter(|e| FACING_NEG_X.contains(&e.id.as_str()))
        .count();
    assert_eq!(found, FACING_NEG_X.len(), "signs and lights in the kit");
    let tiles = entries.iter().filter(|e| e.id.starts_with("road/")).count();
    assert!(tiles > 0, "no road/* entries in the kit");
    entries.retain(|e| e.id != UNDECIDED);
    let wrong = wrong_forward(&entries, |id| {
        if FACING_NEG_X.contains(&id) {
            Axis::NegX
        } else {
            Axis::PosZ
        }
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Mean world-space z of the loaded model's vertices in the top and the bottom 20 % of
/// its height.
fn top_and_bottom_mean_z(catalog: &Catalog, id: &str) -> (f32, f32) {
    let model = match catalog.load_model(id) {
        Ok(m) => m,
        Err(e) => panic!("load {id}: {e}"),
    };
    let mut points = Vec::new();
    let mut stack: Vec<_> = model
        .roots
        .iter()
        .map(|&r| (r, model.nodes[r].local.to_mat4()))
        .collect();
    while let Some((index, world)) = stack.pop() {
        let node = &model.nodes[index];
        for &mesh in &node.meshes {
            for &p in model.meshes[mesh].positions() {
                points.push(world.transform_point3(p));
            }
        }
        for &child in &node.children {
            stack.push((child, world * model.nodes[child].local.to_mat4()));
        }
    }
    let min_y = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_y = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let band = 0.2 * (max_y - min_y);
    let mean_z = |inside: &dyn Fn(f32) -> bool| {
        let z: Vec<f32> = points.iter().filter(|p| inside(p.y)).map(|p| p.z).collect();
        assert!(!z.is_empty(), "{id}: no vertices in a height band");
        z.iter().sum::<f32>() / z.len() as f32
    };
    (
        mean_z(&|y| y >= max_y - band),
        mean_z(&|y| y <= min_y + band),
    )
}

// AC5: the plate or the lamp head sits on the +Z side of its post. The criterion asks for a
// greater mean z; a bare `>` would also accept the models facing sideways, because import
// duplicates vertices per triangle, which skews the means by up to 0.021 m. From the
// vertices of the source files the heads are 0.06 m (stop), 0.08 m (warning) and 0.18 m
// (traffic light) off the post towards -X at the pack's scale, hence the 0.05 m margin.
#[test]
fn sign_plates_and_lamp_heads_are_in_front_of_the_post() {
    const MIN_LEAD_M: f32 = 0.05;
    let catalog = bundled();
    let mut problems = Vec::new();
    for id in [
        "street/road_sign_stop",
        "street/road_sign_warning",
        "street/traffic_light",
    ] {
        let (top, bottom) = top_and_bottom_mean_z(&catalog, id);
        if top - bottom <= MIN_LEAD_M {
            problems.push(format!(
                "{id}: mean z {top} m at the top, {bottom} m at the bottom, \
                 expected the top at least {MIN_LEAD_M} m further to +Z"
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The text of `file` from the line `start` up to the next occurrence of `end`.
fn section(file: &str, start: &str, end: &str) -> String {
    let path = workspace_root().join(file);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => panic!("read {}: {e}", path.display()),
    };
    let Some((_, rest)) = text.split_once(&format!("\n{start}")) else {
        panic!("{file} has no line starting with {start:?}");
    };
    let Some((body, _)) = rest.split_once(&format!("\n{end}")) else {
        panic!("{file}: no line starting with {end:?} after {start:?}");
    };
    body.to_owned()
}

/// `text` in lowercase with every run of whitespace replaced by one space.
fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

// AC7: the "Facing and directions" list of guide §6 says that houses, road signs, traffic
// lights and gantries face +Z, and no item about them mentions a turn or another facing.
#[test]
fn guide_no_longer_tells_users_to_turn_houses_and_signs() {
    // Each model group with the spellings the guide may use for it.
    const GROUPS: [(&str, [&str; 2]); 4] = [
        ("suburban houses", ["house", "building/house_"]),
        ("road signs", ["road sign", "road_sign"]),
        ("traffic lights", ["traffic light", "traffic_light"]),
        ("highway gantries", ["gantr", "sign_highway"]),
    ];
    let list = section(
        "docs/agent-guide.md",
        "Facing and directions",
        "**Survival Kit**",
    );
    let items: Vec<String> = list.split("\n- ").skip(1).map(flat).collect();
    assert!(items.len() >= 2, "the facing list has items: {list}");
    let mut problems = Vec::new();
    for (group, names) in GROUPS {
        let about: Vec<&String> = items
            .iter()
            .filter(|item| names.iter().any(|n| item.contains(n)))
            .collect();
        if !about.iter().any(|item| item.contains("+z")) {
            problems.push(format!("{group}: no item says that they face +Z"));
        }
        for item in about {
            for turn in ["yaw_deg", "-z", "-x"] {
                if item.contains(turn) {
                    problems.push(format!("{group}: `{turn}` in the item \"{item}\""));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC7: the pack README documents `files[].forward` in "Format", and its "Forward axis"
// section no longer calls the houses and signs unsolved.
#[test]
fn pack_readme_documents_the_per_file_forward() {
    let format = section("catalog/packs/README.md", "## Format", "## ");
    assert!(
        format.contains("`files[].forward`"),
        "\"Format\" does not document `files[].forward`"
    );
    let axis = flat(&section(
        "catalog/packs/README.md",
        "#### Forward axis",
        "#### ",
    ));
    for stale in ["a later issue changes that", "cannot fix that"] {
        assert!(
            !axis.contains(stale),
            "\"Forward axis\" still says {stale:?}"
        );
    }
}
