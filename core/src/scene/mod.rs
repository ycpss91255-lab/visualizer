//! Scene layer: pure functions turning inputs into `LogItem`s (entity path + primitive).
//! Each `Primitive` variant maps 1:1 onto the Rerun archetype of the same name; `rerun_log` does the mapping.
//!
//! Submodules by input: `image` (Frame, SegmentationResult), `comparison` (MaskComparison),
//! `spatial` (ObjectGeometry, ObjectPose, PoseComparison). Entity path layout [暫定] lives in `paths`.

mod comparison;
mod image;
pub(crate) mod paths;
mod spatial;

pub use comparison::comparison_items;
pub use image::{frame_items, segmentation_items};
pub use spatial::{geometry_items, pose_comparison_items, pose_items};

use crate::PixelFormat;

/// Colour as `[r, g, b, a]`.
pub type Rgba = [u8; 4];

/// What to log (`primitive`) and where (`path`, a Rerun entity path).
#[derive(Debug, Clone, PartialEq)]
pub struct LogItem {
    pub path: String,
    pub primitive: Primitive,
}

/// Channel layout of an `Image` primitive (Rerun `ColorModel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorModel {
    Rgb,
    Bgr,
    /// Luminance (single channel).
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

/// Display objects; each variant mirrors the Rerun archetype of the same name.
///
/// `labels` / `colors`: one entry per element, or a single entry applied to all elements,
/// or empty for the Rerun default.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// Image bytes passed through unchanged.
    Image {
        width: u32,
        height: u32,
        color_model: ColorModel,
        data: Vec<u8>,
    },
    /// 0 = background, 1 = this instance.
    SegmentationImage {
        width: u32,
        height: u32,
        class_ids: Vec<u8>,
    },
    /// Colours/labels the `SegmentationImage` below it.
    AnnotationContext {
        class_id: u16,
        label: String,
        color: Rgba,
    },
    /// One entry per box; pixel coordinates, origin top-left.
    Boxes2D {
        mins: Vec<[f32; 2]>,
        sizes: Vec<[f32; 2]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    /// One entry per point; pixel coordinates.
    Points2D {
        positions: Vec<[f32; 2]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    /// One entry per strip; pixel coordinates.
    LineStrips2D {
        strips: Vec<Vec<[f32; 2]>>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    /// Plain text.
    TextDocument { text: String },
    /// One entry per point; metres, camera optical frame.
    Points3D {
        positions: Vec<[f32; 3]>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    /// One entry per strip; metres.
    LineStrips3D {
        strips: Vec<Vec<[f32; 3]>>,
        labels: Vec<String>,
        colors: Vec<Rgba>,
    },
    /// One entry per arrow (`origins[i]` + `vectors[i]`); metres.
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
