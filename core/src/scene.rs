//! Scene layer: pure functions turning inputs into `LogItem`s (entity path + primitive).
//! Each `Primitive` variant maps 1:1 onto the Rerun archetype of the same name.

use crate::style::{instance_color, label_text};
use crate::{BBox, Frame, Instance, Mask, PixelFormat, Segmentation};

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
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// Image bytes passed through unchanged.
    Image { width: u32, height: u32, color_model: ColorModel, data: Vec<u8> },
    /// 0 = background, 1 = this instance.
    SegmentationImage { width: u32, height: u32, class_ids: Vec<u8> },
    /// Colours/labels the `SegmentationImage` below it.
    AnnotationContext { class_id: u16, label: String, color: Rgba },
    /// Parallel vectors, one entry per box; pixel coordinates, origin top-left.
    Boxes2D { mins: Vec<[f32; 2]>, sizes: Vec<[f32; 2]>, labels: Vec<String>, colors: Vec<Rgba> },
}

/// Class id of the instance's pixels in its own `SegmentationImage` (0 = background).
const INSTANCE_CLASS_ID: u8 = 1;

// Entity paths [暫定]: all path layout lives in these helpers.
fn instance_path(root: &str, id: u32) -> String {
    format!("{root}/instances/{id}")
}

fn mask_path(instance_path: &str) -> String {
    format!("{instance_path}/mask")
}

fn bbox_path(instance_path: &str) -> String {
    format!("{instance_path}/bbox")
}

/// One `Image` item at `root`.
pub fn frame_items(root: &str, frame: &Frame) -> Vec<LogItem> {
    let image = &frame.image;
    vec![LogItem {
        path: root.to_string(),
        primitive: Primitive::Image {
            width: image.width(),
            height: image.height(),
            color_model: image.format().into(),
            data: image.data().to_vec(),
        },
    }]
}

/// Per instance, in input order: annotation context + mask (only if a mask is present), then bbox (only if its area is nonzero).
pub fn segmentation_items(root: &str, seg: &Segmentation) -> Vec<LogItem> {
    seg.instances.iter().flat_map(|inst| instance_items(root, inst)).collect()
}

fn instance_items(root: &str, inst: &Instance) -> Vec<LogItem> {
    let base = instance_path(root, inst.id);
    let label = label_text(inst.id, &inst.label, inst.confidence);
    let color = instance_color(inst.id);
    let mut items = Vec::with_capacity(3);
    if let Some(mask) = &inst.mask {
        items.push(LogItem {
            path: base.clone(),
            primitive: Primitive::AnnotationContext {
                class_id: INSTANCE_CLASS_ID.into(),
                label: label.clone(),
                color,
            },
        });
        items.push(LogItem { path: mask_path(&base), primitive: segmentation_image(mask) });
    }
    // Zero-area bbox (an empty mask has an all-zero bbox): nothing to draw.
    if inst.bbox.w != 0 && inst.bbox.h != 0 {
        items.push(LogItem { path: bbox_path(&base), primitive: boxes_2d(&inst.bbox, label, color) });
    }
    items
}

fn segmentation_image(mask: &Mask) -> Primitive {
    Primitive::SegmentationImage {
        width: mask.width(),
        height: mask.height(),
        class_ids: mask.data().iter().map(|&v| if v != 0 { INSTANCE_CLASS_ID } else { 0 }).collect(),
    }
}

/// One box. Note: `u32 as f32` is exact only up to 2^24.
fn boxes_2d(b: &BBox, label: String, color: Rgba) -> Primitive {
    Primitive::Boxes2D {
        mins: vec![[b.x as f32, b.y as f32]],
        sizes: vec![[b.w as f32, b.h as f32]],
        labels: vec![label],
        colors: vec![color],
    }
}
