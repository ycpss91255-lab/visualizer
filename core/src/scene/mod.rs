mod comparison;
mod image;
pub(crate) mod paths;
mod spatial;

pub use comparison::comparison_items;
pub use image::{frame_items, segmentation_items};
pub use spatial::{geometry_items, pose_comparison_items, pose_items};

use crate::PixelFormat;

pub type Rgba = [u8; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct LogItem {
    pub path: String,
    pub primitive: Primitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorModel {
    Rgb,
    Bgr,
    L,
}

impl From<PixelFormat> for ColorModel {
    fn from(format: PixelFormat) -> Self {
        match format {
            PixelFormat::Rgb8 => ColorModel::Rgb,
            PixelFormat::Bgr8 => ColorModel::Bgr,
            PixelFormat::Mono8 => ColorModel::L,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    Image {
        width: u32,
        height: u32,
        color_model: ColorModel,
        data: Vec<u8>,
    },
    SegmentationImage {
        width: u32,
        height: u32,
        class_ids: Vec<u8>,
    },
    AnnotationContext {
        class_id: u16,
        label: String,
        color: Rgba,
    },
    Boxes2D {
        mins: Vec<[f32; 2]>,
        sizes: Vec<[f32; 2]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    Points2D {
        positions: Vec<[f32; 2]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    LineStrips2D {
        strips: Vec<Vec<[f32; 2]>>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    TextDocument {
        text: String,
    },
    Points3D {
        positions: Vec<[f32; 3]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    LineStrips3D {
        strips: Vec<Vec<[f32; 3]>>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    Arrows3D {
        origins: Vec<[f32; 3]>,
        vectors: Vec<[f32; 3]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
}

impl LogItem {
    fn new(path: String, primitive: Primitive) -> Self {
        Self { path, primitive }
    }
}
