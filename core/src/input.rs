//! Input types mirroring vision_interfaces#1 (the ROS outer layer converts into these).

use std::fmt;

/// `sensor_msgs/Image` encodings accepted for colour frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb8,
    Bgr8,
    Mono8,
}

impl PixelFormat {
    /// Bytes per pixel.
    fn channels(self) -> usize {
        match self {
            PixelFormat::Rgb8 | PixelFormat::Bgr8 => 3,
            PixelFormat::Mono8 => 1,
        }
    }
}

/// Why an input buffer was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    /// `data.len()` differs from `width * height * channels`.
    DataLength { expected: usize, actual: usize },
    /// `width * height * channels` does not fit in `usize`.
    Overflow,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::DataLength { expected, actual } => write!(
                f,
                "pixel data length mismatch: width * height * channels = {expected} bytes, got {actual}"
            ),
            InputError::Overflow => write!(f, "pixel buffer size width * height * channels overflows usize"),
        }
    }
}

impl std::error::Error for InputError {}

/// Checks `actual == width * height * channels`, using checked arithmetic.
fn check_data_len(
    width: u32,
    height: u32,
    channels: usize,
    actual: usize,
) -> Result<(), InputError> {
    let expected = usize::try_from(width)
        .ok()
        .zip(usize::try_from(height).ok())
        .and_then(|(w, h)| w.checked_mul(h))
        .and_then(|pixels| pixels.checked_mul(channels))
        .ok_or(InputError::Overflow)?;
    if expected == actual {
        Ok(())
    } else {
        Err(InputError::DataLength { expected, actual })
    }
}

/// Validated, tightly packed (no row padding) colour or mono frame.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorImage {
    width: u32,
    height: u32,
    format: PixelFormat,
    data: Vec<u8>,
}

impl ColorImage {
    /// Fails unless `data.len() == width * height * channels(format)`.
    pub fn new(
        width: u32,
        height: u32,
        format: PixelFormat,
        data: Vec<u8>,
    ) -> Result<Self, InputError> {
        check_data_len(width, height, format.channels(), data.len())?;
        Ok(Self {
            width,
            height,
            format,
            data,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn format(&self) -> PixelFormat {
        self.format
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Validated mono8 mask: 0 = background, nonzero = foreground.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Mask {
    /// Fails unless `data.len() == width * height`.
    pub fn from_mono8(width: u32, height: u32, data: Vec<u8>) -> Result<Self, InputError> {
        check_data_len(width, height, 1, data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Axis-aligned box in pixels, origin top-left, x = column, y = row.
#[derive(Debug, Clone, PartialEq)]
pub struct BBox {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One detected object of a `Segmentation`.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    /// Identifies the instance; also selects its entity path and colour.
    pub id: u32,
    /// Class name; may be empty.
    pub label: String,
    pub confidence: f32,
    pub bbox: BBox,
    /// `None` when the producer sent no mono8 mask (e.g. RLE only).
    pub mask: Option<Mask>,
}

/// A camera frame (mirrors vision_interfaces `Frame`).
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub request_id: String,
    pub stamp_ns: i64,
    pub frame_id: String,
    pub image: ColorImage,
}

/// Segmentation output for one request (mirrors vision_interfaces `SegmentationResult`).
#[derive(Debug, Clone, PartialEq)]
pub struct Segmentation {
    pub request_id: String,
    pub instances: Vec<Instance>,
}

/// Pixel coordinates (image coords, y down).
#[derive(Debug, Clone, PartialEq)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

/// Centroids of masks A and B and their offset; sign = B − A.
#[derive(Debug, Clone, PartialEq)]
pub struct CentroidDelta {
    pub a: Point2,
    pub b: Point2,
    pub dx: f64,
    pub dy: f64,
    pub distance: f64,
}

/// Comparison of two instances' masks (mirrors `mask_compare_core::Comparison`).
/// `None` = metric not selected / not provided.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskComparison {
    /// Request this output belongs to (same id across one request's outputs).
    pub request_id: String,
    pub a_id: u32,
    pub b_id: u32,
    pub centroid: Option<CentroidDelta>,
    pub boundary_distance: Option<f64>,
    pub non_overlap_pixels: Option<u64>,
}

/// Plane `normal · p + d = 0` (camera optical frame, metres).
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    pub normal: [f64; 3],
    pub d: f64,
}

/// Object point cloud, centre and optional fitted plane (camera optical frame, metres).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectGeometry {
    /// Request this output belongs to (same id across one request's outputs).
    pub request_id: String,
    pub id: u32,
    pub points: Vec<[f32; 3]>,
    pub center: [f64; 3],
    pub plane: Option<Plane>,
}

/// Object pose: position (metres) and orientation quaternion `[x, y, z, w]`.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPose {
    /// Request this output belongs to (same id across one request's outputs).
    pub request_id: String,
    pub id: u32,
    pub position: [f64; 3],
    pub orientation: [f64; 4],
}

/// Target vs actual pose of one object; deltas are `actual − target` (metres, xyz only).
#[derive(Debug, Clone, PartialEq)]
pub struct PoseComparison {
    /// Request this output belongs to (same id across one request's outputs).
    pub request_id: String,
    pub id: u32,
    pub target: ObjectPose,
    pub actual: ObjectPose,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub distance: f64,
}
