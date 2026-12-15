//! Facade-only use of `render_gltf_still` (issue #23, AC6–AC8).
//!
//! The `use` lines name only the `vektoris` crate. Test infrastructure (`tempfile`,
//! `vektoris_testkit::paths::fixture`) is called by full path. `glam::Vec3` values are
//! built from `[f32; 3]` with `.into()`, so no other Vektoris crate is named.
//! Render tests need a GPU (development machine, Metal), like `render_gltf.rs`.

use std::path::PathBuf;

use vektoris::{
    Camera, CameraError, Error, ImportError, Lens, RenderError, RgbaImage, Shading, StillOptions,
    render_gltf_still,
};

/// The default background of a scene built by `render_gltf_still` (`#9aa4ad`).
const DEFAULT_BG: [u8; 3] = [0x9a, 0xa4, 0xad];

fn box_path() -> PathBuf {
    vektoris_testkit::paths::fixture("conformance/Box/Box.glb")
}

fn options(width_px: u32, height_px: u32, camera: Option<Camera>) -> StillOptions {
    StillOptions {
        width_px,
        height_px,
        shading: Shading::Flat,
        camera,
    }
}

fn front_camera() -> Result<Camera, Error> {
    Ok(Camera::look_at(
        [1.5, 1.0, 3.5].into(),
        [0.0, 0.0, 0.0].into(),
        Lens::default(),
    )?)
}

fn non_background(image: &RgbaImage) -> u64 {
    image.pixels().filter(|p| p.0[..3] != DEFAULT_BG).count() as u64
}

/// A glTF with one empty node and no meshes, written into a temp dir.
fn mesh_less_gltf() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("empty.gltf");
    std::fs::write(
        &path,
        r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":"empty"}]}"#,
    )
    .expect("write empty glTF");
    (dir, path)
}

// AC6: a facade-only user renders Box.glb with an explicit `vektoris::Camera` built with
// `vektoris::Lens`, and the image shows the box (2 %–90 % non-background).
#[test]
fn facade_only_explicit_camera_renders_box() -> Result<(), Error> {
    let image = render_gltf_still(&box_path(), &options(320, 240, Some(front_camera()?)))?;
    assert_eq!(image.dimensions(), (320, 240));
    let share = non_background(&image) as f64 / f64::from(320 * 240);
    assert!(
        share > 0.02 && share < 0.90,
        "non-background share {share:.4} not in (0.02, 0.90)"
    );
    Ok(())
}

// AC6: a missing file matches as `vektoris::Error::Import(vektoris::ImportError::Io { .. })`.
#[test]
fn facade_only_missing_file_matches_import_io() {
    let path = vektoris_testkit::paths::fixture("conformance/DoesNotExist/missing.glb");
    assert!(!path.exists(), "fixture path must not exist");
    let result = render_gltf_still(&path, &options(160, 120, None));
    assert!(
        matches!(result, Err(Error::Import(ImportError::Io { .. }))),
        "expected Err(Error::Import(ImportError::Io {{ .. }})), got {result:?}"
    );
}

// AC7: `0×120` and `160×0` give `Error::Render(RenderError::InvalidSize { .. })` with the
// requested sides and a positive device limit, with the automatic and with an explicit
// camera. The size is checked before automatic framing, so a mesh-less model at size 0
// also gives `InvalidSize` (not `DegenerateLookAt`).
#[test]
fn zero_size_is_invalid_size_with_and_without_camera() -> Result<(), Error> {
    let (_dir, empty) = mesh_less_gltf();
    let camera = front_camera()?;
    let mut failures = Vec::new();
    for (w, h) in [(0, 120), (160, 0)] {
        for (label, path, cam) in [
            ("Box, auto camera", box_path(), None),
            ("Box, explicit camera", box_path(), Some(camera)),
            ("mesh-less, auto camera", empty.clone(), None),
        ] {
            match render_gltf_still(&path, &options(w, h, cam)) {
                Err(Error::Render(RenderError::InvalidSize {
                    width_px,
                    height_px,
                    max_px,
                })) if width_px == w && height_px == h && max_px > 0 => {}
                other => failures.push(format!(
                    "{w}x{h} {label}: expected InvalidSize {{ {w}, {h}, max > 0 }}, got {other:?}"
                )),
            }
        }
    }
    assert!(failures.is_empty(), "\n  {}", failures.join("\n  "));
    Ok(())
}

// AC8: a glTF without meshes and `camera: None` keeps returning
// `Error::Camera(CameraError::DegenerateLookAt)`; with an explicit camera it renders
// (all background).
#[test]
fn mesh_less_model_needs_an_explicit_camera() -> Result<(), Error> {
    let (_dir, empty) = mesh_less_gltf();
    let result = render_gltf_still(&empty, &options(160, 120, None));
    assert!(
        matches!(result, Err(Error::Camera(CameraError::DegenerateLookAt))),
        "expected Err(Error::Camera(DegenerateLookAt)), got {result:?}"
    );
    let image = render_gltf_still(&empty, &options(160, 120, Some(front_camera()?)))?;
    assert_eq!(image.dimensions(), (160, 120));
    assert_eq!(non_background(&image), 0, "nothing to draw");
    Ok(())
}
