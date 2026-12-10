//! Known-answer tests for `frame_items` (API contract: "Primitives", "Entity paths and content").

use visualizer_core::scene::{frame_items, ColorModel, LogItem, Primitive};
use visualizer_core::{ColorImage, Frame, PixelFormat};

fn frame(format: PixelFormat, width: u32, height: u32, data: Vec<u8>) -> Frame {
    Frame {
        request_id: "req-1".to_string(),
        stamp_ns: 1_700_000_000_000_000_000,
        frame_id: "camera_color_optical_frame".to_string(),
        color: ColorImage::new(width, height, format, data).expect("valid test image"),
    }
}

fn single_image(items: &[LogItem]) -> (&str, u32, u32, &ColorModel, &[u8]) {
    assert_eq!(
        items.len(),
        1,
        "frame_items must yield exactly one item: {items:?}"
    );
    match &items[0].primitive {
        Primitive::Image {
            width,
            height,
            color_model,
            data,
        } => (
            items[0].path.as_str(),
            *width,
            *height,
            color_model,
            data.as_slice(),
        ),
        other => panic!("expected Primitive::Image, got {other:?}"),
    }
}

#[test]
fn rgb8_frame_becomes_one_rgb_image_at_root_with_identical_bytes() {
    let data: Vec<u8> = (0..2 * 2 * 3).map(|v| v as u8 * 10).collect();
    let items = frame_items(
        "camera/image",
        &frame(PixelFormat::Rgb8, 2, 2, data.clone()),
    );
    let (path, w, h, model, bytes) = single_image(&items);
    assert_eq!(path, "camera/image");
    assert_eq!((w, h), (2, 2));
    assert_eq!(*model, ColorModel::Rgb);
    assert_eq!(bytes, &data[..]);
}

#[test]
fn bgr8_frame_becomes_bgr_image_without_channel_swap() {
    let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9]; // 3x1 BGR
    let items = frame_items("cam", &frame(PixelFormat::Bgr8, 3, 1, data.clone()));
    let (path, w, h, model, bytes) = single_image(&items);
    assert_eq!(path, "cam");
    assert_eq!((w, h), (3, 1));
    assert_eq!(*model, ColorModel::Bgr);
    assert_eq!(bytes, &data[..], "bytes are passed through unchanged");
}

#[test]
fn mono8_frame_becomes_luminance_image() {
    let data = vec![0, 64, 128, 255, 10, 20];
    let items = frame_items("a/b/c", &frame(PixelFormat::Mono8, 2, 3, data.clone()));
    let (path, w, h, model, bytes) = single_image(&items);
    assert_eq!(path, "a/b/c");
    assert_eq!((w, h), (2, 3));
    assert_eq!(*model, ColorModel::L);
    assert_eq!(bytes, &data[..]);
}

#[test]
fn root_is_chosen_by_caller() {
    let f = frame(PixelFormat::Rgb8, 1, 1, vec![9, 9, 9]);
    assert_eq!(frame_items("x", &f)[0].path, "x");
    assert_eq!(frame_items("other/root", &f)[0].path, "other/root");
}

#[test]
fn zero_sized_frame_still_yields_one_image_item() {
    let items = frame_items("cam", &frame(PixelFormat::Rgb8, 0, 0, vec![]));
    let (_, w, h, _, bytes) = single_image(&items);
    assert_eq!((w, h), (0, 0));
    assert!(bytes.is_empty());
}
