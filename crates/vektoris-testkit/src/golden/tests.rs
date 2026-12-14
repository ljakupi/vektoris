use image::{Rgba, RgbaImage};

use super::*;

fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(rgba))
}

fn store() -> (tempfile::TempDir, GoldenStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = GoldenStore::new(dir.path().join("golden"), dir.path().join("candidates"));
    (dir, store)
}

#[test]
fn identical_images_pass_exact() {
    let a = solid(4, 4, [10, 20, 30, 255]);
    let c = compare(&a, &a, Tolerance::EXACT).unwrap();
    assert_eq!(c.differing_pixels, 0);
    assert_eq!(c.max_channel_delta, 0);
    assert!(c.passes(Tolerance::EXACT));
}

#[test]
fn small_channel_noise_is_within_render_tolerance() {
    let a = solid(4, 4, [100, 100, 100, 255]);
    let b = solid(4, 4, [102, 99, 100, 255]);
    let c = compare(&a, &b, Tolerance::RENDER).unwrap();
    assert_eq!(c.differing_pixels, 0);
    assert_eq!(c.max_channel_delta, 2);
    assert!(c.passes(Tolerance::RENDER));
    assert!(
        !compare(&a, &b, Tolerance::EXACT)
            .unwrap()
            .passes(Tolerance::EXACT)
    );
}

#[test]
fn differing_fraction_is_counted_against_the_limit() {
    let a = solid(10, 10, [0, 0, 0, 255]);
    let mut b = a.clone();
    b.put_pixel(3, 3, Rgba([255, 255, 255, 255]));
    let tolerance = Tolerance {
        channel_delta: 0,
        max_differing_fraction: 0.01,
    };
    let c = compare(&a, &b, tolerance).unwrap();
    assert_eq!(c.differing_pixels, 1);
    assert!((c.differing_fraction() - 0.01).abs() < 1e-12);
    assert!(c.passes(tolerance));
    b.put_pixel(4, 4, Rgba([255, 255, 255, 255]));
    assert!(!compare(&a, &b, tolerance).unwrap().passes(tolerance));
}

#[test]
fn diff_image_marks_differing_pixels_red() {
    let a = solid(2, 1, [0, 0, 0, 255]);
    let mut b = a.clone();
    b.put_pixel(1, 0, Rgba([0, 200, 0, 255]));
    let c = compare(&a, &b, Tolerance::EXACT).unwrap();
    assert_eq!(c.diff_image.get_pixel(1, 0), &Rgba([255, 0, 0, 255]));
    assert_ne!(c.diff_image.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
}

#[test]
fn size_difference_is_not_comparable() {
    assert!(
        compare(
            &solid(2, 2, [0; 4]),
            &solid(3, 2, [0; 4]),
            Tolerance::RENDER
        )
        .is_none()
    );
}

#[test]
fn missing_reference_writes_candidate_and_never_the_reference() {
    let (_dir, store) = store();
    let img = solid(3, 3, [1, 2, 3, 255]);
    let err = store
        .check("phase1/new_case", &img, Tolerance::RENDER)
        .unwrap_err();
    assert!(matches!(err, GoldenFailure::Missing { .. }), "{err}");
    assert!(store.candidate_path("phase1/new_case").exists());
    assert!(!store.reference_path("phase1/new_case").exists());
    assert!(err.to_string().contains("approve-golden.sh"));
}

#[test]
fn matching_reference_passes_and_clears_stale_candidate() {
    let (_dir, store) = store();
    let img = solid(3, 3, [1, 2, 3, 255]);
    save(&img, &store.reference_path("case")).unwrap();
    save(&img, &store.candidate_path("case")).unwrap();
    store.check("case", &img, Tolerance::EXACT).unwrap();
    assert!(!store.candidate_path("case").exists());
}

#[test]
fn mismatch_writes_candidate_and_diff() {
    let (_dir, store) = store();
    save(&solid(3, 3, [0, 0, 0, 255]), &store.reference_path("case")).unwrap();
    let err = store
        .check("case", &solid(3, 3, [50, 0, 0, 255]), Tolerance::RENDER)
        .unwrap_err();
    assert!(matches!(err, GoldenFailure::Mismatch { .. }), "{err}");
    assert!(store.candidate_path("case").exists());
    assert!(store.diff_path("case").exists());
}

#[test]
fn size_mismatch_is_reported() {
    let (_dir, store) = store();
    save(&solid(3, 3, [0, 0, 0, 255]), &store.reference_path("case")).unwrap();
    let err = store
        .check("case", &solid(4, 3, [0, 0, 0, 255]), Tolerance::RENDER)
        .unwrap_err();
    assert!(
        matches!(
            err,
            GoldenFailure::SizeMismatch {
                expected: (3, 3),
                actual: (4, 3),
                ..
            }
        ),
        "{err}"
    );
}

#[test]
fn invalid_names_are_rejected() {
    let (_dir, store) = store();
    let img = solid(1, 1, [0; 4]);
    for name in ["", "Upper", "a//b", "../escape", "space name", "a/"] {
        let err = store.check(name, &img, Tolerance::RENDER).unwrap_err();
        assert!(
            matches!(err, GoldenFailure::InvalidName(_)),
            "{name}: {err}"
        );
    }
}

#[test]
fn record_pending_mode_tolerates_only_reviewable_failures() {
    let (_dir, store) = store();
    let img = solid(2, 2, [9, 9, 9, 255]);
    let missing = store.check("pending_case", &img, Tolerance::RENDER);
    assert!(golden_verdict(missing, true).is_ok());
    let missing_again = store.check("pending_case", &img, Tolerance::RENDER);
    assert!(golden_verdict(missing_again, false).is_err());
    let invalid = store.check("Bad Name", &img, Tolerance::RENDER);
    assert!(golden_verdict(invalid, true).is_err());
    assert!(golden_verdict(Ok(()), false).is_ok());
}
