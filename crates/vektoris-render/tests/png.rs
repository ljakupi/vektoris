//! PNG output (issue #5, AC5). No GPU needed.

use image::{Rgba, RgbaImage};
use vektoris_render::{RenderError, save_png};

/// A small image with distinct values in every channel, including partial alpha.
fn sample_image() -> RgbaImage {
    RgbaImage::from_fn(7, 5, |x, y| {
        // Each channel is a different function of (x, y) so that transposition, channel
        // swaps or alpha loss change the bytes.
        let x8 = u8::try_from(x).expect("small");
        let y8 = u8::try_from(y).expect("small");
        Rgba([x8 * 36, y8 * 60, x8 * 10 + y8 * 25 + 3, 255 - x8 * 20 - y8])
    })
}

// AC5: save_png writes a file that image::open reads back byte-identically.
#[test]
fn ac5_save_png_round_trips_byte_identically() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("out.png");
    let image = sample_image();
    save_png(&image, &path).expect("save_png into an existing directory");

    let bytes = std::fs::read(&path).expect("file written");
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "file should start with the PNG signature"
    );
    let reread = image::open(&path).expect("image::open reads the file");
    let reread = reread
        .as_rgba8()
        .expect("PNG should be stored as 8-bit RGBA");
    assert_eq!(reread.dimensions(), (7, 5));
    assert_eq!(reread.as_raw(), image.as_raw(), "pixel bytes differ");
}

// AC5: writing into a non-existent directory returns Io.
#[test]
fn ac5_save_png_into_missing_directory_is_io_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("does-not-exist").join("out.png");
    match save_png(&sample_image(), &path) {
        Err(RenderError::Io(message)) => {
            assert!(!message.is_empty(), "Io error should carry a message");
        }
        other => panic!("expected RenderError::Io, got {other:?}"),
    }
    assert!(!path.exists(), "no file should have been created");
}
