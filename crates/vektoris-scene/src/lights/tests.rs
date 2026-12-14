//! Tests for `Lights` (issue #6, criterion 5).

use super::Lights;

// AC5: the default rig is ambient (0.25, 0.25, 0.25) plus one white key light with
// intensity 0.8 travelling along normalize(-0.4, -1.0, -0.3).
//
// Hand computation: |(-0.4, -1.0, -0.3)| = sqrt(0.16 + 1.0 + 0.09) = sqrt(1.25)
// = 1.118_034, so the direction is (-0.357_771, -0.894_427, -0.268_328).
#[test]
fn default_rig_matches_documented_values() {
    let lights = Lights::default();

    assert_eq!(lights.ambient.r, 0.25);
    assert_eq!(lights.ambient.g, 0.25);
    assert_eq!(lights.ambient.b, 0.25);

    assert_eq!(lights.directional.len(), 1, "exactly one key light");
    let key = lights.directional[0];
    assert_eq!(key.color.r, 1.0);
    assert_eq!(key.color.g, 1.0);
    assert_eq!(key.color.b, 1.0);
    assert!(
        (key.intensity - 0.8).abs() < 1e-6,
        "intensity {}",
        key.intensity
    );

    let expected = [-0.357_771_f32, -0.894_427, -0.268_328];
    let got = key.direction.to_array();
    for (axis, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert!(
            (g - e).abs() < 1e-5,
            "direction axis {axis}: got {g}, expected {e}"
        );
    }
}

// AC5: the key light direction is normalised.
#[test]
fn default_key_light_direction_is_unit_length() {
    let lights = Lights::default();
    for light in &lights.directional {
        let len = light.direction.length();
        assert!((len - 1.0).abs() < 1e-6, "direction length {len}");
    }
    assert!(!lights.directional.is_empty());
}
