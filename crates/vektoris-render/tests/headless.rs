//! Headless GPU context, clear render and readback (issue #5, AC1–AC4, AC6).
//!
//! These tests need a GPU; they run on the development machine (Apple Silicon, Metal).

use vektoris_core::color::Srgb8;
use vektoris_render::{GpuContext, RenderError, render_clear};

fn context() -> GpuContext {
    GpuContext::new().expect("headless GPU context on the development machine")
}

fn srgb(hex: &str) -> Srgb8 {
    hex.parse().expect("valid hex colour literal")
}

/// Asserts that `image` is `width × height` and every pixel equals `expected` (alpha 255)
/// within ±1 per channel.
fn assert_uniform(image: &image::RgbaImage, width: u32, height: u32, expected: [u8; 3]) {
    assert_eq!(
        image.dimensions(),
        (width, height),
        "image dimensions (width, height)"
    );
    let want = [expected[0], expected[1], expected[2], 255];
    for (x, y, pixel) in image.enumerate_pixels() {
        for (channel, (&got, &exp)) in pixel.0.iter().zip(want.iter()).enumerate() {
            assert!(
                got.abs_diff(exp) <= 1,
                "{width}x{height}: pixel ({x}, {y}) channel {channel} is {got}, expected {exp} ±1 \
                 (whole pixel {:?}, expected {want:?})",
                pixel.0
            );
        }
    }
}

// AC1: GpuContext::new() succeeds and the backend is Metal (case-insensitive).
#[test]
fn ac1_context_uses_metal_backend() {
    let ctx = context();
    let summary = ctx.adapter_summary();
    assert!(
        summary.backend.eq_ignore_ascii_case("metal"),
        "expected Metal backend, got {summary:?}"
    );
    assert!(
        !summary.name.trim().is_empty(),
        "adapter name should not be empty: {summary:?}"
    );
}

// AC2: 64×32 cleared to #336699 reads back as (0x33, 0x66, 0x99, 255) ±1 everywhere.
#[test]
fn ac2_clear_64x32_reads_back_clear_colour() {
    let ctx = context();
    let image = render_clear(&ctx, 64, 32, srgb("#336699")).expect("render_clear 64x32");
    assert_uniform(&image, 64, 32, [0x33, 0x66, 0x99]);
}

// AC3: widths whose row size (4 bytes per pixel) is not a multiple of 256 bytes read back
// with correct dimensions and every pixel equal to the clear colour (row padding stripped).
#[test]
fn ac3_unaligned_widths_read_back_correctly() {
    let ctx = context();
    // Distinct, asymmetric channels so a channel swap (BGRA) or alpha loss is visible.
    let colour = [0xc8, 0x1e, 0x5a];
    for width in [1_u32, 63, 333, 1000] {
        assert_ne!(
            (width * 4) % 256,
            0,
            "test precondition: width {width} unaligned"
        );
        // Several rows, so a wrong row stride shifts later rows.
        let height = 5;
        let image = render_clear(&ctx, width, height, srgb("#c81e5a"))
            .unwrap_or_else(|e| panic!("render_clear {width}x{height}: {e}"));
        assert_uniform(&image, width, height, colour);
    }
}

// AC3 (height side): a tall, narrow target also strips padding on every row.
#[test]
fn ac3_unaligned_width_many_rows() {
    let ctx = context();
    let image = render_clear(&ctx, 63, 97, srgb("#0a80f0")).expect("render_clear 63x97");
    assert_uniform(&image, 63, 97, [0x0a, 0x80, 0xf0]);
}

fn assert_invalid_size(
    result: Result<image::RgbaImage, RenderError>,
    width_px: u32,
    height_px: u32,
    max: u32,
) {
    match result {
        Err(RenderError::InvalidSize {
            width_px: w,
            height_px: h,
            max_px,
        }) => {
            assert_eq!(
                (w, h, max_px),
                (width_px, height_px, max),
                "InvalidSize should report the requested size and the device limit"
            );
        }
        Err(other) => panic!("{width_px}x{height_px}: expected InvalidSize, got error {other:?}"),
        Ok(image) => panic!(
            "{width_px}x{height_px}: expected InvalidSize, got an image of {:?}",
            image.dimensions()
        ),
    }
}

// AC4: a zero dimension returns InvalidSize without panicking.
#[test]
fn ac4_zero_size_is_invalid() {
    let ctx = context();
    let max = ctx.device().limits().max_texture_dimension_2d;
    let colour = srgb("#336699");
    for (w, h) in [(0, 16), (16, 0), (0, 0)] {
        assert_invalid_size(render_clear(&ctx, w, h, colour), w, h, max);
    }
}

// AC4: a dimension above the device's max_texture_dimension_2d returns InvalidSize.
#[test]
fn ac4_size_above_device_limit_is_invalid() {
    let ctx = context();
    let max = ctx.device().limits().max_texture_dimension_2d;
    assert!(max > 0, "device limit must be positive");
    let colour = srgb("#336699");
    for (w, h) in [(max + 1, 1), (1, max + 1), (u32::MAX, u32::MAX)] {
        assert_invalid_size(render_clear(&ctx, w, h, colour), w, h, max);
    }
}

// AC4 (boundary): exactly max_texture_dimension_2d is not "above" the limit and renders.
#[test]
fn ac4_size_at_device_limit_is_valid() {
    let ctx = context();
    let max = ctx.device().limits().max_texture_dimension_2d;
    let image = render_clear(&ctx, max, 1, srgb("#336699")).expect("render_clear at the limit");
    assert_uniform(&image, max, 1, [0x33, 0x66, 0x99]);
}

// AC6: two consecutive renders with different colours on one context are both correct
// (no stale mapping or reused buffer contents), and so is a third going back.
#[test]
fn ac6_consecutive_renders_use_their_own_colour() {
    let ctx = context();
    let first = render_clear(&ctx, 64, 32, srgb("#336699")).expect("first render");
    let second = render_clear(&ctx, 64, 32, srgb("#ff8000")).expect("second render");
    assert_uniform(&first, 64, 32, [0x33, 0x66, 0x99]);
    assert_uniform(&second, 64, 32, [0xff, 0x80, 0x00]);
    let third = render_clear(&ctx, 63, 7, srgb("#336699")).expect("third render");
    assert_uniform(&third, 63, 7, [0x33, 0x66, 0x99]);
}
