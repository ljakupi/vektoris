//! AC1 (issue #1): `vektoris_core::glam` is the glam 0.33 crate, resolved once.
//!
//! That no other crate depends on glam directly is enforced by `tests/boundaries.rs`.

use vektoris_core::glam::{Mat4, Quat, Vec3};

// AC1: the re-export is usable as the glam crate and the core API speaks its types.
#[test]
fn glam_is_reexported_and_used_by_core() {
    let t = vektoris_core::Transform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
    let m: Mat4 = t.to_mat4();
    assert_eq!(m.w_axis.x, 1.0);
}

// AC1: the lockfile resolves exactly one glam, and it is 0.33.x.
#[test]
fn lockfile_has_single_glam_0_33() {
    let lock_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock");
    let lock = std::fs::read_to_string(lock_path).expect("read workspace Cargo.lock");
    let mut versions = Vec::new();
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "name = \"glam\"" {
            let v = lines.next().expect("version line after name");
            versions.push(v.trim().to_owned());
        }
    }
    assert_eq!(
        versions.len(),
        1,
        "expected exactly one glam in Cargo.lock: {versions:?}"
    );
    assert!(
        versions[0].starts_with("version = \"0.33."),
        "glam must be 0.33.x, got {}",
        versions[0]
    );
}
