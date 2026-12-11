use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb8,
    Bgr8,
    Mono8,
}

impl PixelFormat {
    fn channels(self) -> usize {
        match self {
            PixelFormat::Rgb8 | PixelFormat::Bgr8 => 3,
            PixelFormat::Mono8 => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    DataLength { expected: usize, actual: usize },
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

#[derive(Debug, Clone, PartialEq)]
pub struct ColorImage {
    width: u32,
    height: u32,
    format: PixelFormat,
    data: Vec<u8>,
}

impl ColorImage {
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

#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Mask {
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

#[derive(Debug, Clone, PartialEq)]
pub struct BBox {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub instance_id: u32,
    pub mask: Mask,
    pub bbox: BBox,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub request_id: String,
    pub stamp_ns: i64,
    pub frame_id: String,
    pub color: ColorImage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Segmentation {
    pub request_id: String,
    pub prompt_name: String,
    pub instances: Vec<Instance>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaskComparison {
    pub request_id: String,
    pub prompt_name_a: String,
    pub instance_id_a: u32,
    pub prompt_name_b: String,
    pub instance_id_b: u32,
    pub centroid_a: [f64; 2],
    pub centroid_b: [f64; 2],
    pub centroid_dx: f64,
    pub centroid_dy: f64,
    pub centroid_distance: f64,
    pub boundary_hausdorff: f64,
    pub boundary_gap: f64,
    pub non_overlap_pixels: i64,
    pub overlap_pixels: i64,
    pub a_pixels: i64,
    pub b_pixels: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectGeometry {
    pub request_id: String,
    pub prompt_name: String,
    pub instance_id: u32,
    pub centroid: [f64; 3],
    pub points: Vec<[f32; 3]>,
    pub plane: [f64; 4],
    pub plane_inlier_ratio: f64,
    pub plane_rmse: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPose {
    pub request_id: String,
    pub prompt_name: String,
    pub instance_id: u32,
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub normal: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoseComparison {
    pub request_id: String,
    pub id: u32,
    pub target: ObjectPose,
    pub actual: ObjectPose,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub distance: f64,
}
