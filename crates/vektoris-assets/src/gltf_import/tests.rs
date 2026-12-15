//! Unit tests for issue #78: `validate_uri`.
//!
//! Expected results come from the issue's acceptance criteria and RFC 3986 percent
//! encoding: `%` must be followed by two hex digits, and the decoded bytes must be UTF-8.

use super::{ImportError, validate_uri};

fn assert_ok(uri: &str) {
    if let Err(e) = validate_uri(uri) {
        panic!("validate_uri({uri:?}) should be Ok, got Err({e:?})");
    }
}

fn assert_invalid(uri: &str) {
    match validate_uri(uri) {
        Err(ImportError::InvalidUri { uri: got }) => {
            assert_eq!(got, uri, "InvalidUri must carry the raw URI");
        }
        other => panic!("validate_uri({uri:?}) should be Err(InvalidUri), got {other:?}"),
    }
}

// AC6: a `data:` URI is skipped (the gltf crate base64-decodes it, no percent-decoding).
#[test]
fn data_uri_is_ok() {
    assert_ok("data:application/octet-stream;base64,AAAA");
}

// AC6: a plain relative file name is Ok.
#[test]
fn plain_name_is_ok() {
    assert_ok("a.bin");
}

// AC6: `%2F` decodes to `/`, valid UTF-8.
#[test]
fn escaped_slash_is_ok() {
    assert_ok("a%2Fb.bin");
}

// AC4 (unit level): `%20` and the two-byte UTF-8 sequence `%C3%A8` (U+00E8) are valid;
// lower-case hex digits are valid hex too.
#[test]
fn valid_escapes_are_ok() {
    assert_ok("my%20model.bin");
    assert_ok("mod%C3%A8le.bin");
    assert_ok("mod%c3%a8le.bin");
}

// AC6: a lone `%` has no hex digits.
#[test]
fn lone_percent_is_invalid() {
    assert_invalid("%");
}

// AC6: `%zz` is not hex.
#[test]
fn non_hex_escape_is_invalid() {
    assert_invalid("%zz");
}

// AC6: `%80` is a lone UTF-8 continuation byte.
#[test]
fn lone_continuation_byte_is_invalid() {
    assert_invalid("%80");
}

// AC2 (unit level): malformed escapes, including a truncated trailing one and a `+`
// that `u8::from_str_radix` would accept as a sign.
#[test]
fn malformed_escapes_are_invalid() {
    assert_invalid("bad%G1.bin");
    assert_invalid("bad%2");
    assert_invalid("%+1.bin");
}

// AC1/AC3 (unit level): percent-decoded bytes that are not UTF-8.
#[test]
fn non_utf8_decoded_bytes_are_invalid() {
    assert_invalid("%FF%FE.bin");
    assert_invalid("%C3%28.png");
}

// Non-ASCII characters after `%` must be rejected without panicking on a char boundary.
#[test]
fn non_ascii_after_percent_is_invalid() {
    assert_invalid("a%é.bin");
    assert_invalid("a%1é.bin");
}
