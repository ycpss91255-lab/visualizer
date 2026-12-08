//! `Style3D::validate` (API contract: "Cycle 8" rule 6 [暫定]): both fields finite and > 0,
//! else a `StyleError` naming the field.

use visualizer_core::style::{Style3D, StyleError};

fn style(plane_half_size: f32, axis_length: f32) -> Style3D {
    Style3D {
        plane_half_size,
        axis_length,
    }
}

#[test]
fn positive_finite_style_is_valid() {
    assert!(style(0.5, 0.2).validate().is_ok());
    assert!(style(f32::MIN_POSITIVE, 1e6).validate().is_ok());
}

#[test]
fn bad_plane_half_size_is_rejected_naming_the_field() {
    for bad in [0.0, -0.0, -0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let err = style(bad, 0.2)
            .validate()
            .expect_err(&format!("plane_half_size {bad} must be rejected"));
        let text = err.to_string();
        assert!(
            text.contains("plane_half_size"),
            "message must name the field: {text}"
        );
        assert!(
            !text.contains("axis_length"),
            "only the bad field is named: {text}"
        );
    }
}

#[test]
fn bad_axis_length_is_rejected_naming_the_field() {
    for bad in [0.0, -0.0, -0.2, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let err = style(0.5, bad)
            .validate()
            .expect_err(&format!("axis_length {bad} must be rejected"));
        let text = err.to_string();
        assert!(
            text.contains("axis_length"),
            "message must name the field: {text}"
        );
        assert!(
            !text.contains("plane_half_size"),
            "only the bad field is named: {text}"
        );
    }
}

#[test]
fn style_error_is_a_displayable_std_error() {
    fn assert_error<E: std::error::Error + std::fmt::Display>() {}
    assert_error::<StyleError>();
}
