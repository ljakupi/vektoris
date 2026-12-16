//! Contact-sheet labels of turned objects (issue #142, AC2): labels sit at the bounds of the
//! transformed vertices, not at the transformed corners of the mesh's box. Needs a GPU.
//!
//! The plan label is centred on the centre of the object's bounds, the elevation label 4 px
//! above their top centre (issue #100). The label's place is read from the pixels that
//! differ between a sheet with and one without labels.

use std::collections::BTreeMap;
use std::f32::consts::SQRT_2;

use vektoris_camera::{Camera, Lens, OrthoCamera};
use vektoris_core::color::LinearRgb;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;
use vektoris_core::rotation;
use vektoris_core::transform::Transform;
use vektoris_render::{
    ContactSheet, ContactSheetOptions, GpuContext, Renderer, Shading, SheetFrame,
    render_contact_sheet,
};
use vektoris_scene::{NodeId, Scene};

const CELL_W: u32 = 320;
const CELL_H: u32 = 180;
const ASPECT: f32 = 16.0 / 9.0;
/// Allowed distance of the label's centre from its anchor, pixels: rounding plus glyphs that
/// do not fill their box. With the corner bounds the label is about 20 px or more away.
const LABEL_TOL_PX: f32 = 4.0;

/// Centre of the pixels that differ between the two images, as the centre of their box.
fn changed_centre(a: &image::RgbaImage, b: &image::RgbaImage, what: &str) -> (f32, f32) {
    let changed: Vec<(u32, u32)> = a
        .enumerate_pixels()
        .filter(|(x, y, p)| b.get_pixel(*x, *y) != *p)
        .map(|(x, y, _)| (x, y))
        .collect();
    let (x0, x1) = min_max(changed.iter().map(|p| p.0), what);
    let (y0, y1) = min_max(changed.iter().map(|p| p.1), what);
    ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0)
}

fn min_max(values: impl Iterator<Item = u32> + Clone, what: &str) -> (u32, u32) {
    let min = values.clone().min();
    let max = values.max();
    min.zip(max)
        .unwrap_or_else(|| panic!("{what}: no label drawn"))
}

// AC2: a wedge over the triangle (0, 0), (2, 0), (0, 2) in x/z, 1 m high, turned by −45°
// about Y: its floor points go to (0, 0), (√2, √2) and (−√2, √2), so its bounds are
// x −√2..√2, y 0..1, z 0..√2. The corners of its box would reach z = 2√2 and move both
// labels by √2/2 = 0.71 m along z.
#[test]
fn labels_of_a_turned_object_use_its_vertex_bounds() {
    let grey = LinearRgb {
        r: 0.5,
        g: 0.5,
        b: 0.5,
    };
    let floor = [Vec3::ZERO, Vec3::X * 2.0, Vec3::Z * 2.0];
    let positions = floor.iter().copied().chain(floor.map(|p| p + Vec3::Y));
    let wedge = Mesh::new(
        positions.collect(),
        vec![
            3, 5, 4, 0, 1, 2, 0, 3, 4, 0, 4, 1, 1, 4, 5, 1, 5, 2, 2, 5, 3, 2, 3, 0,
        ],
        grey,
    )
    .expect("valid wedge");
    let position = Vec3::new(0.5, 1.5, 5.0);
    let camera = Camera::look_at(position, Vec3::ZERO, Lens::default()).expect("valid camera");
    let mut scene = Scene::new(camera);
    let mesh = scene.add_mesh(wedge);
    let turned = Transform::new(Vec3::ZERO, rotation::yaw_deg(-45.0), Vec3::ONE);
    let group = scene
        .add_node("oho", None, turned, None)
        .expect("group node");
    scene
        .add_node("oho/mesh", Some(group), Transform::IDENTITY, Some(mesh))
        .expect("mesh node");
    let objects: BTreeMap<String, NodeId> = BTreeMap::from([("oho".to_owned(), group)]);

    let ctx = GpuContext::new().expect("headless GPU context on the development machine");
    let mut renderer = Renderer::new(&ctx).expect("renderer pipelines");
    let mut sheet = |labels: bool| -> ContactSheet {
        let frames = [SheetFrame {
            time_s: 0.0,
            scene: &scene,
        }];
        let options = ContactSheetOptions {
            cell_width_px: CELL_W,
            shading: Shading::Flat,
            labels,
        };
        render_contact_sheet(&mut renderer, &ctx, &frames, &objects, ASPECT, &options)
            .expect("contact sheet")
    };
    let (on, off) = (sheet(true), sheet(false));

    // Framing (issue #100): scene bounds united with the camera position, margin 1.1.
    let bounds = Aabb {
        min: Vec3::new(-SQRT_2, 0.0, 0.0),
        max: Vec3::new(SQRT_2, 1.0, SQRT_2),
    };
    let camera_point = Aabb {
        min: position,
        max: position,
    };
    let frame = bounds.union(&camera_point);
    let cell_aspect = CELL_W as f32 / CELL_H as f32;
    let plan = OrthoCamera::plan(&frame, cell_aspect, 1.1).expect("plan framing");
    let elevation = OrthoCamera::elevation(&frame, cell_aspect, 1.1).expect("elevation framing");
    let anchors = [
        ("plan", 1, plan, Vec3::new(0.0, 0.5, SQRT_2 / 2.0), 0.0),
        (
            "elevation",
            2,
            elevation,
            Vec3::new(0.0, 1.0, SQRT_2 / 2.0),
            -4.0,
        ),
    ];
    for (what, panel, ortho, anchor, dy) in anchors {
        let expected = ortho
            .project(anchor, CELL_W, CELL_H)
            .expect("anchor in front of the camera")
            .pixel;
        let (x, y) = changed_centre(&on.panels[panel].image, &off.panels[panel].image, what);
        assert!(
            (x - expected.x).abs() <= LABEL_TOL_PX && (y - (expected.y + dy)).abs() <= LABEL_TOL_PX,
            "{what}: label centred at ({x}, {y}), expected ({}, {}) ± {LABEL_TOL_PX} px",
            expected.x,
            expected.y + dy
        );
    }
}
