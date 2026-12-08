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
            InputError::DataLength { expected, actual } => {
                write!(f, "image data length mismatch: expected {expected} bytes, got {actual}")
            }
            InputError::Overflow => write!(f, "image dimensions overflow usize"),
        }
    }
}

impl std::error::Error for InputError {}

/// Checks `data_len == width * height * channels` with checked arithmetic.
fn check_len(width: u32, height: u32, channels: usize, actual: usize) -> Result<(), InputError> {
    let expected = usize::try_from(width)
        .ok()
        .zip(usize::try_from(height).ok())
        .and_then(|(w, h)| w.checked_mul(h))
        .and_then(|px| px.checked_mul(channels))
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
    pub fn new(width: u32, height: u32, format: PixelFormat, data: Vec<u8>) -> Result<Self, InputError> {
        check_len(width, height, format.channels(), data.len())?;
        Ok(Self { width, height, format, data })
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

/// mono8 mask: 0 = background, nonzero = foreground.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Mask {
    pub fn from_mono8(width: u32, height: u32, data: Vec<u8>) -> Result<Self, InputError> {
        check_len(width, height, 1, data.len())?;
        Ok(Self { width, height, data })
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

/// Pixels, origin top-left, x = column, y = row.
#[derive(Debug, Clone, PartialEq)]
pub struct BBox {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub id: u32,
    pub label: String,
    pub confidence: f32,
    pub bbox: BBox,
    pub mask: Option<Mask>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub request_id: String,
    pub stamp_ns: i64,
    pub frame_id: String,
    pub image: ColorImage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Segmentation {
    pub request_id: String,
    pub instances: Vec<Instance>,
}
