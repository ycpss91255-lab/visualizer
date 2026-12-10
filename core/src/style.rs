//! Display style [暫定]: colours, label and number formatting, 3D sizes.
//! Kept in one place so it is easy to change.

use crate::scene::Rgba;

// ---- Colours ----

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

/// Deterministic colour for an instance / object id: same id, same colour across frames and inputs.
pub fn instance_color(id: u32) -> Rgba {
    // Reduce in u32 first so the index never depends on usize width.
    PALETTE[(id % PALETTE.len() as u32) as usize]
}

pub fn object_color(prompt_name: &str, id: u32) -> Rgba {
    let offset = prompt_name.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    let len = PALETTE.len() as u32;
    PALETTE[((offset % len + id % len) % len) as usize]
}

/// Colour of mask A's centroid in a comparison.
pub const COMPARISON_A_COLOR: Rgba = [255, 64, 64, 255];
/// Colour of mask B's centroid in a comparison.
pub const COMPARISON_B_COLOR: Rgba = [64, 160, 255, 255];

/// Pose axis colours x, y, z.
pub const AXIS_COLORS: [Rgba; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
/// Target pose axis colours x, y, z (half transparent).
pub const TARGET_AXIS_COLORS: [Rgba; 3] = [[255, 0, 0, 128], [0, 255, 0, 128], [0, 0, 255, 128]];
/// Colour of the target → actual offset line.
pub const POSE_OFFSET_COLOR: Rgba = [255, 255, 0, 255];

// ---- Text ----

/// Pose axis labels, in the order of `AXIS_COLORS`.
pub const AXIS_LABELS: [&str; 3] = ["x", "y", "z"];

/// `"#{id}"`: name shown for an object / unlabeled instance.
pub fn id_text(id: u32) -> String {
    format!("#{id}")
}

pub fn label_text(prompt_name: &str, id: u32, confidence: f32) -> String {
    let name = if prompt_name.is_empty() {
        id_text(id)
    } else {
        format!("{prompt_name} {}", id_text(id))
    };
    format!("{name} {}", fixed_text(f64::from(confidence), 2))
}

/// Centroid labels of a mask comparison: `["A #{a_id}", "B #{b_id}"]`.
pub fn comparison_point_labels(a_id: u32, b_id: u32) -> [String; 2] {
    [
        format!("A {}", id_text(a_id)),
        format!("B {}", id_text(b_id)),
    ]
}

/// Pixel distance: `"{value:.1} px"`, `"? px"` when non-finite.
pub fn px_text(value: f64) -> String {
    format!("{} px", fixed_text(value, 1))
}

/// Metric distance: `"{value:.3} m"`, `"? m"` when non-finite.
pub fn metres_text(value: f64) -> String {
    format!("{} m", fixed_text(value, 3))
}

/// `value` with `decimals` decimals, or `?` when non-finite. Values that round to zero print without
/// a minus sign (`-0.00001` → `0.0`).
pub fn fixed_text(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return "?".to_string();
    }
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(magnitude) if magnitude.chars().all(|c| c == '0' || c == '.') => magnitude.to_string(),
        _ => text,
    }
}

// ---- 3D sizes ----

/// 3D display sizes (metres). No `Default`: values come from parameters (README documents defaults).
#[derive(Debug, Clone, PartialEq)]
pub struct Style3D {
    /// Half the side length of the drawn plane patch.
    pub plane_half_size: f32,
    /// Length of pose axes and of the plane normal arrow.
    pub axis_length: f32,
}

impl Style3D {
    /// Both fields must be finite and > 0; otherwise the error names the first bad field.
    pub fn validate(&self) -> Result<(), StyleError> {
        for (field, value) in [
            ("plane_half_size", self.plane_half_size),
            ("axis_length", self.axis_length),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(StyleError { field, value });
            }
        }
        Ok(())
    }
}

/// A `Style3D` field is not a finite positive number.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleError {
    field: &'static str,
    value: f32,
}

impl std::fmt::Display for StyleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "style {} must be finite and > 0, got {}",
            self.field, self.value
        )
    }
}

impl std::error::Error for StyleError {}
