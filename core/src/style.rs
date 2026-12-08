//! Display style [暫定]: instance colours and label text. Kept in one place so it is easy to change.

use crate::scene::Rgba;

/// Fixed palette (opaque); instance colour = `PALETTE[id % len]`.
pub const PALETTE: [Rgba; 10] = [
    [230, 25, 75, 255],
    [60, 180, 75, 255],
    [0, 130, 200, 255],
    [245, 130, 48, 255],
    [145, 30, 180, 255],
    [70, 240, 240, 255],
    [240, 50, 230, 255],
    [210, 245, 60, 255],
    [255, 225, 25, 255],
    [0, 128, 128, 255],
];

/// Deterministic colour for an instance id: same id, same colour across frames.
pub fn instance_color(id: u32) -> Rgba {
    // Reduce in u32 first so the index never depends on usize width.
    PALETTE[(id % PALETTE.len() as u32) as usize]
}

/// `"{label} {confidence:.2}"`; empty label → `"#{id}"`; non-finite confidence (NaN, ±inf) → `"?"`; finite values unclamped.
pub fn label_text(id: u32, label: &str, confidence: f32) -> String {
    let name = if label.is_empty() { format!("#{id}") } else { label.to_string() };
    if confidence.is_finite() {
        format!("{name} {confidence:.2}")
    } else {
        format!("{name} ?")
    }
}

/// Colour of mask A's centroid in a comparison.
pub const COMPARISON_A_COLOR: Rgba = [255, 64, 64, 255];
/// Colour of mask B's centroid in a comparison.
pub const COMPARISON_B_COLOR: Rgba = [64, 160, 255, 255];

/// `{value:.1}`, or `?` when non-finite.
pub fn metric_text(value: f64) -> String {
    fixed_text(value, 1)
}

/// `value` with `decimals` decimals, or `?` when non-finite.
pub fn fixed_text(value: f64, decimals: usize) -> String {
    if value.is_finite() {
        format!("{value:.decimals$}")
    } else {
        "?".to_string()
    }
}

/// 3D display sizes (metres). No `Default`: values come from parameters (README documents defaults).
#[derive(Debug, Clone, PartialEq)]
pub struct Style3D {
    /// Half the side length of the drawn plane patch.
    pub plane_half_size: f32,
    /// Length of pose axes and of the plane normal arrow.
    pub axis_length: f32,
}

/// Pose axis colours x, y, z.
pub const AXIS_COLORS: [Rgba; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];

/// Target pose axis colours x, y, z (half transparent).
pub const TARGET_AXIS_COLORS: [Rgba; 3] = [[255, 0, 0, 128], [0, 255, 0, 128], [0, 0, 255, 128]];
/// Colour of the target → actual offset line.
pub const POSE_OFFSET_COLOR: Rgba = [255, 255, 0, 255];
