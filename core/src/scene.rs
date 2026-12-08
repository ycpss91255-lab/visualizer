//! Scene layer: pure functions turning inputs into `LogItem`s (entity path + primitive).
//! Each `Primitive` variant maps 1:1 onto the Rerun archetype of the same name.

use crate::style::{instance_color, label_text};
use crate::{Frame, PixelFormat, Segmentation};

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

#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// Image bytes passed through unchanged.
    Image { width: u32, height: u32, color_model: ColorModel, data: Vec<u8> },
    /// 0 = background, 1 = this instance.
    SegmentationImage { width: u32, height: u32, class_ids: Vec<u8> },
    /// Colours/labels the `SegmentationImage` below it.
    AnnotationContext { class_id: u16, label: String, color: Rgba },
    Boxes2D { mins: Vec<[f32; 2]>, sizes: Vec<[f32; 2]>, labels: Vec<String>, colors: Vec<Rgba> },
}

/// One `Image` item at `root`.
pub fn frame_items(root: &str, frame: &Frame) -> Vec<LogItem> {
    let image = &frame.image;
    let color_model = match image.format() {
        PixelFormat::Rgb8 => ColorModel::Rgb,
        PixelFormat::Bgr8 => ColorModel::Bgr,
        PixelFormat::Mono8 => ColorModel::L,
    };
    vec![LogItem {
        path: root.to_string(),
        primitive: Primitive::Image {
            width: image.width(),
            height: image.height(),
            color_model,
            data: image.data().to_vec(),
        },
    }]
}

/// Per instance, in input order: annotation context + mask (if mask present), then bbox.
pub fn segmentation_items(root: &str, seg: &Segmentation) -> Vec<LogItem> {
    let mut items = Vec::new();
    for inst in &seg.instances {
        let base = format!("{root}/instances/{}", inst.id);
        let label = label_text(inst.id, &inst.label, inst.confidence);
        let color = instance_color(inst.id);
        if let Some(mask) = &inst.mask {
            items.push(LogItem {
                path: base.clone(),
                primitive: Primitive::AnnotationContext { class_id: 1, label: label.clone(), color },
            });
            items.push(LogItem {
                path: format!("{base}/mask"),
                primitive: Primitive::SegmentationImage {
                    width: mask.width(),
                    height: mask.height(),
                    class_ids: mask.data().iter().map(|&v| u8::from(v != 0)).collect(),
                },
            });
        }
        let b = &inst.bbox;
        items.push(LogItem {
            path: format!("{base}/bbox"),
            primitive: Primitive::Boxes2D {
                mins: vec![[b.x as f32, b.y as f32]],
                sizes: vec![[b.w as f32, b.h as f32]],
                labels: vec![label],
                colors: vec![color],
            },
        });
    }
    items
}
