//! Known-answer tests for the input types (API contract: "Input types").

use visualizer_core::{ColorImage, InputError, Mask, PixelFormat};

#[test]
fn color_image_rgb8_accepts_exact_length() {
    let data: Vec<u8> = (0..2 * 3 * 3).map(|v| v as u8).collect();
    let img = ColorImage::new(2, 3, PixelFormat::Rgb8, data.clone()).expect("valid rgb8");
    assert_eq!(img.width(), 2);
    assert_eq!(img.height(), 3);
    assert_eq!(img.format(), PixelFormat::Rgb8);
    assert_eq!(img.data(), &data[..]);
}

#[test]
fn color_image_bgr8_needs_three_bytes_per_pixel() {
    assert!(ColorImage::new(4, 2, PixelFormat::Bgr8, vec![0; 24]).is_ok());
}

#[test]
fn color_image_mono8_needs_one_byte_per_pixel() {
    assert!(ColorImage::new(4, 2, PixelFormat::Mono8, vec![0; 8]).is_ok());
}

#[test]
fn color_image_too_short_reports_expected_and_actual() {
    let err = ColorImage::new(2, 2, PixelFormat::Rgb8, vec![0; 11]).unwrap_err();
    assert_eq!(
        err,
        InputError::DataLength {
            expected: 12,
            actual: 11
        }
    );
}

#[test]
fn color_image_too_long_reports_expected_and_actual() {
    let err = ColorImage::new(2, 2, PixelFormat::Mono8, vec![0; 5]).unwrap_err();
    assert_eq!(
        err,
        InputError::DataLength {
            expected: 4,
            actual: 5
        }
    );
}

#[test]
fn color_image_mono8_given_rgb_sized_buffer_is_rejected() {
    let err = ColorImage::new(2, 2, PixelFormat::Mono8, vec![0; 12]).unwrap_err();
    assert_eq!(
        err,
        InputError::DataLength {
            expected: 4,
            actual: 12
        }
    );
}

#[test]
fn color_image_zero_by_zero_is_valid() {
    let img = ColorImage::new(0, 0, PixelFormat::Rgb8, vec![]).expect("0x0 is legal");
    assert_eq!(img.width(), 0);
    assert_eq!(img.height(), 0);
    assert!(img.data().is_empty());
}

#[test]
fn color_image_huge_dimensions_overflow_instead_of_panicking() {
    // u32::MAX * u32::MAX * 3 does not fit in a 64-bit usize: checked arithmetic -> Overflow.
    let err = ColorImage::new(u32::MAX, u32::MAX, PixelFormat::Rgb8, vec![]).unwrap_err();
    assert_eq!(err, InputError::Overflow);
}

#[test]
fn mask_from_mono8_accepts_exact_length() {
    let data = vec![0, 1, 255, 0, 0, 7];
    let mask = Mask::from_mono8(3, 2, data.clone()).expect("valid mask");
    assert_eq!(mask.width(), 3);
    assert_eq!(mask.height(), 2);
    assert_eq!(mask.data(), &data[..]);
}

#[test]
fn mask_from_mono8_keeps_0_and_255_unchanged() {
    // vision_interfaces Instance.mask is mono8 with 0 / 255 values.
    let data = vec![0, 255, 255, 0];
    let mask = Mask::from_mono8(2, 2, data.clone()).expect("valid mask");
    assert_eq!(mask.data(), &data[..]);
}

#[test]
fn mask_wrong_length_reports_expected_and_actual() {
    let err = Mask::from_mono8(3, 2, vec![0; 5]).unwrap_err();
    assert_eq!(
        err,
        InputError::DataLength {
            expected: 6,
            actual: 5
        }
    );
    let err = Mask::from_mono8(3, 2, vec![0; 7]).unwrap_err();
    assert_eq!(
        err,
        InputError::DataLength {
            expected: 6,
            actual: 7
        }
    );
}

#[test]
fn mask_zero_by_zero_is_valid() {
    let mask = Mask::from_mono8(0, 0, vec![]).expect("0x0 is legal");
    assert!(mask.data().is_empty());
}

#[test]
fn input_error_is_a_displayable_std_error() {
    let err = InputError::DataLength {
        expected: 12,
        actual: 11,
    };
    let as_std: &dyn std::error::Error = &err;
    let text = as_std.to_string();
    assert!(
        text.contains("12") && text.contains("11"),
        "message should mention both lengths: {text}"
    );
    assert!(!InputError::Overflow.to_string().is_empty());
}
