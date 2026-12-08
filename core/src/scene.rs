//! Scene layer: pure functions turning inputs into `LogItem`s (entity path + primitive).
//! Each `Primitive` variant maps 1:1 onto the Rerun archetype of the same name.

use crate::style::{instance_color, label_text, metric_text, COMPARISON_A_COLOR, COMPARISON_B_COLOR};
use crate::{BBox, Frame, Instance, Mask, MaskComparison, PixelFormat, Point2, Segmentation};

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
    /// Parallel vectors, one entry per point; pixel coordinates.
    Points2D { positions: Vec<[f32; 2]>, labels: Vec<String>, colors: Vec<Rgba> },
    /// One entry per strip in `labels` / `colors` (empty = Rerun default); pixel coordinates.
    LineStrips2D { strips: Vec<Vec<[f32; 2]>>, labels: Vec<String>, colors: Vec<Rgba> },
    /// Plain text.
    TextDocument { text: String },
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

/// Per comparison, in input order: centroids + link (only if `centroid` is Some), then summary.
pub fn comparison_items(root: &str, comparisons: &[MaskComparison]) -> Vec<LogItem> {
    comparisons.iter().flat_map(|cmp| single_comparison_items(root, cmp)).collect()
}

fn comparison_path(root: &str, cmp: &MaskComparison) -> String {
    format!("{root}/comparisons/{}-{}", cmp.a_id, cmp.b_id)
}

fn single_comparison_items(root: &str, cmp: &MaskComparison) -> Vec<LogItem> {
    let base = comparison_path(root, cmp);
    let mut items = Vec::with_capacity(3);
    if let Some(c) = &cmp.centroid {
        let (a, b) = (point(&c.a), point(&c.b));
        items.push(LogItem {
            path: format!("{base}/centroids"),
            primitive: Primitive::Points2D {
                positions: vec![a, b],
                labels: vec![format!("A #{}", cmp.a_id), format!("B #{}", cmp.b_id)],
                colors: vec![COMPARISON_A_COLOR, COMPARISON_B_COLOR],
            },
        });
        items.push(LogItem {
            path: format!("{base}/link"),
            primitive: Primitive::LineStrips2D {
                strips: vec![vec![a, b]],
                labels: vec![format!("{} px", metric_text(c.distance))],
                colors: vec![],
            },
        });
    }
    items.push(LogItem { path: format!("{base}/summary"), primitive: Primitive::TextDocument { text: summary_text(cmp) } });
    items
}

fn point(p: &Point2) -> [f32; 2] {
    [p.x as f32, p.y as f32]
}

/// One line per provided metric, fixed order; `None` metrics omitted.
fn summary_text(cmp: &MaskComparison) -> String {
    let mut lines = Vec::new();
    if let Some(c) = &cmp.centroid {
        lines.push(format!("dx: {} px", metric_text(c.dx)));
        lines.push(format!("dy: {} px", metric_text(c.dy)));
        lines.push(format!("distance: {} px", metric_text(c.distance)));
    }
    if let Some(d) = cmp.boundary_distance {
        lines.push(format!("boundary_distance: {} px", metric_text(d)));
    }
    if let Some(n) = cmp.non_overlap_pixels {
        lines.push(format!("non_overlap_pixels: {n}"));
    }
    lines.join("\n")
}
