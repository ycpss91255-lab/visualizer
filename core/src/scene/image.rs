//! 2D image inputs: `Frame` → `Image`; `Segmentation` → per-instance mask + bbox.

use super::{paths, LogItem, Primitive, Rgba};
use crate::style::{instance_color, label_text};
use crate::{BBox, Frame, Instance, Mask, Segmentation};

/// Class id of the instance's pixels in its own `SegmentationImage` (0 = background).
const INSTANCE_CLASS_ID: u8 = 1;

/// One `Image` item at `root`.
pub fn frame_items(root: &str, frame: &Frame) -> Vec<LogItem> {
    let image = &frame.image;
    vec![LogItem::new(
        root.to_string(),
        Primitive::Image {
            width: image.width(),
            height: image.height(),
            color_model: image.format().into(),
            data: image.data().to_vec(),
        },
    )]
}

/// Per instance, in input order: annotation context + mask (only if a mask is present),
/// then bbox (only if its area is nonzero).
pub fn segmentation_items(root: &str, seg: &Segmentation) -> Vec<LogItem> {
    seg.instances
        .iter()
        .flat_map(|inst| instance_items(root, inst))
        .collect()
}

fn instance_items(root: &str, inst: &Instance) -> Vec<LogItem> {
    let base = paths::instance(root, inst.id);
    let label = label_text(inst.id, &inst.label, inst.confidence);
    let color = instance_color(inst.id);
    let mut items = Vec::with_capacity(3);
    if let Some(mask) = &inst.mask {
        items.push(LogItem::new(
            base.clone(),
            Primitive::AnnotationContext {
                class_id: INSTANCE_CLASS_ID.into(),
                label: label.clone(),
                color,
            },
        ));
        items.push(LogItem::new(
            paths::child(&base, paths::MASK),
            segmentation_image(mask),
        ));
    }
    // Zero-area bbox (an empty mask has an all-zero bbox): nothing to draw.
    if inst.bbox.w != 0 && inst.bbox.h != 0 {
        items.push(LogItem::new(
            paths::child(&base, paths::BBOX),
            boxes_2d(&inst.bbox, label, color),
        ));
    }
    items
}

fn segmentation_image(mask: &Mask) -> Primitive {
    Primitive::SegmentationImage {
        width: mask.width(),
        height: mask.height(),
        class_ids: mask
            .data()
            .iter()
            .map(|&v| if v != 0 { INSTANCE_CLASS_ID } else { 0 })
            .collect(),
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
