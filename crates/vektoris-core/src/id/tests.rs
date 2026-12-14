//! Tests for `snake_case` object IDs (issue #2, criterion 6).
//!
//! Rule (from the issue and `docs/conventions.md`): `^[a-z][a-z0-9_]*$`, at most 64
//! characters, no `"__"`, no trailing `"_"`.

use super::{IdError, ObjectId};

// AC6: valid IDs are accepted and kept verbatim.
#[test]
fn accepts_snake_case_ids() {
    for s in ["hero", "chair_1", "table_dining_01", "a", "x9", "a_b_c"] {
        let id = ObjectId::new(s).unwrap_or_else(|e| panic!("{s:?} must be valid: {e}"));
        assert_eq!(id.as_str(), s);
        assert_eq!(id.to_string(), s);
    }
    // `new` takes `impl Into<String>`.
    let owned = ObjectId::new(String::from("hero")).expect("valid");
    assert_eq!(owned, ObjectId::new("hero").expect("valid"));
}

// AC6: exactly 64 characters is the maximum length.
#[test]
fn accepts_64_characters() {
    let s = format!("a{}", "b".repeat(63));
    assert_eq!(s.len(), 64);
    let id = ObjectId::new(s.clone()).expect("64 characters must be valid");
    assert_eq!(id.as_str(), s);
}

fn assert_rejected(input: &str) {
    match ObjectId::new(input) {
        Err(IdError::Invalid { input: got, reason }) => {
            assert_eq!(got, input, "error must carry the input");
            assert!(!reason.is_empty(), "{input:?}: reason must be non-empty");
        }
        Ok(id) => panic!("{input:?} must be rejected, got {id:?}"),
    }
}

// AC6: invalid IDs are rejected with a reason.
#[test]
fn rejects_invalid_ids() {
    for s in [
        "",         // empty
        "Hero",     // uppercase
        "heRo",     // uppercase inside
        "1chair",   // leading digit
        "_chair",   // leading underscore
        "chair-1",  // hyphen
        "chair 1",  // space
        "chair__1", // double underscore
        "chair_",   // trailing underscore
        "café",     // non-ASCII
    ] {
        assert_rejected(s);
    }
}

// AC6: a 65-character ID is rejected.
#[test]
fn rejects_65_characters() {
    let s = format!("a{}", "b".repeat(64));
    assert_eq!(s.len(), 65);
    assert_rejected(&s);
}
