//! Scene layer: pure functions turning inputs into `LogItem`s (entity path + primitive).
//! Each `Primitive` variant maps 1:1 onto the Rerun archetype of the same name.

use crate::style::{
    fixed_text, instance_color, label_text, metric_text, Style3D, AXIS_COLORS, COMPARISON_A_COLOR, COMPARISON_B_COLOR,
    POSE_OFFSET_COLOR, TARGET_AXIS_COLORS,
};
use crate::vec3::{self, Vec3};
use crate::{
    BBox, Frame, Instance, Mask, MaskComparison, ObjectGeometry, ObjectPose, PixelFormat, Plane, Point2, PoseComparison,
    Segmentation,
};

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
    /// Parallel vectors, one entry per point; metres, camera optical frame.
    Points3D { positions: Vec<[f32; 3]>, labels: Vec<String>, colors: Vec<Rgba> },
    /// One entry per strip in `labels` / `colors` (empty = Rerun default); metres.
    LineStrips3D { strips: Vec<Vec<[f32; 3]>>, labels: Vec<String>, colors: Vec<Rgba> },
    /// Parallel vectors, one entry per arrow; metres.
    Arrows3D { origins: Vec<[f32; 3]>, vectors: Vec<[f32; 3]>, labels: Vec<String>, colors: Vec<Rgba> },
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

fn object_path(root: &str, id: u32) -> String {
    format!("{root}/objects/{id}")
}

/// Per object, in input order: points (if any), center, plane outline + normal (if the plane is valid).
pub fn geometry_items(root: &str, objects: &[ObjectGeometry], style: &Style3D) -> Vec<LogItem> {
    objects.iter().flat_map(|obj| object_geometry_items(root, obj, style)).collect()
}

fn object_geometry_items(root: &str, obj: &ObjectGeometry, style: &Style3D) -> Vec<LogItem> {
    let base = object_path(root, obj.id);
    let color = instance_color(obj.id);
    let mut items = Vec::with_capacity(4);
    if !obj.points.is_empty() {
        items.push(LogItem {
            path: format!("{base}/points"),
            primitive: Primitive::Points3D { positions: obj.points.clone(), labels: vec![], colors: vec![color] },
        });
    }
    items.push(LogItem {
        path: format!("{base}/center"),
        primitive: Primitive::Points3D {
            positions: vec![vec3::to_f32(obj.center)],
            labels: vec![format!("#{}", obj.id)],
            colors: vec![color],
        },
    });
    if let Some(plane) = &obj.plane {
        items.extend(plane_items(&base, plane, obj.center, color, style));
    }
    items
}

/// Square patch outline centred on `center` projected onto the plane, plus the normal arrow.
/// Degenerate plane (zero / non-finite normal) → no items.
fn plane_items(base: &str, plane: &Plane, center: Vec3, color: Rgba, style: &Style3D) -> Vec<LogItem> {
    let len = vec3::norm(plane.normal);
    let Some(n) = vec3::normalize(plane.normal) else {
        return vec![];
    };
    let d = plane.d / len;
    let c = vec3::sub(center, vec3::scale(n, vec3::dot(n, center) + d));
    let (x_hat, y_hat) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let helper = if vec3::dot(n, x_hat).abs() > 0.9 { y_hat } else { x_hat };
    let Some(u) = vec3::normalize(vec3::cross(n, helper)) else {
        return vec![];
    };
    let v = vec3::cross(n, u);
    let h = f64::from(style.plane_half_size);
    let corner = |su: f64, sv: f64| vec3::to_f32(vec3::add(c, vec3::scale(vec3::add(vec3::scale(u, su), vec3::scale(v, sv)), h)));
    let outline = vec![corner(1.0, 1.0), corner(-1.0, 1.0), corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0)];
    vec![
        LogItem {
            path: format!("{base}/plane/outline"),
            primitive: Primitive::LineStrips3D { strips: vec![outline], labels: vec![], colors: vec![color] },
        },
        LogItem {
            path: format!("{base}/plane/normal"),
            primitive: Primitive::Arrows3D {
                origins: vec![vec3::to_f32(c)],
                vectors: vec![vec3::to_f32(vec3::scale(n, f64::from(style.axis_length)))],
                labels: vec![],
                colors: vec![color],
            },
        },
    ]
}

/// Per pose, in input order: x/y/z axes as one `Arrows3D`; zero / non-finite quaternion → skipped.
pub fn pose_items(root: &str, poses: &[ObjectPose], style: &Style3D) -> Vec<LogItem> {
    poses
        .iter()
        .filter_map(|pose| {
            let primitive = pose_axes(pose, style, AXIS_COLORS)?;
            Some(LogItem { path: format!("{}/pose", object_path(root, pose.id)), primitive })
        })
        .collect()
}

/// x/y/z axes of `pose` as one `Arrows3D` (length `style.axis_length`); `None` for a zero / non-finite quaternion.
fn pose_axes(pose: &ObjectPose, style: &Style3D, colors: [Rgba; 3]) -> Option<Primitive> {
    let axes = vec3::quat_axes(pose.orientation)?;
    let length = f64::from(style.axis_length);
    Some(Primitive::Arrows3D {
        origins: vec![vec3::to_f32(pose.position); 3],
        vectors: axes.iter().map(|&a| vec3::to_f32(vec3::scale(a, length))).collect(),
        labels: ["x", "y", "z"].map(String::from).to_vec(),
        colors: colors.to_vec(),
    })
}

/// Per comparison, in input order: target axes, actual axes (each omitted if its quaternion is invalid),
/// offset line, summary.
pub fn pose_comparison_items(root: &str, comparisons: &[PoseComparison], style: &Style3D) -> Vec<LogItem> {
    comparisons.iter().flat_map(|cmp| single_pose_comparison_items(root, cmp, style)).collect()
}

fn single_pose_comparison_items(root: &str, cmp: &PoseComparison, style: &Style3D) -> Vec<LogItem> {
    let base = format!("{root}/pose_comparisons/{}", cmp.id);
    let metres = |v: f64| format!("{} m", fixed_text(v, 3));
    let mut items = Vec::with_capacity(4);
    if let Some(primitive) = pose_axes(&cmp.target, style, TARGET_AXIS_COLORS) {
        items.push(LogItem { path: format!("{base}/target"), primitive });
    }
    if let Some(primitive) = pose_axes(&cmp.actual, style, AXIS_COLORS) {
        items.push(LogItem { path: format!("{base}/actual"), primitive });
    }
    items.push(LogItem {
        path: format!("{base}/offset"),
        primitive: Primitive::LineStrips3D {
            strips: vec![vec![vec3::to_f32(cmp.target.position), vec3::to_f32(cmp.actual.position)]],
            labels: vec![metres(cmp.distance)],
            colors: vec![POSE_OFFSET_COLOR],
        },
    });
    items.push(LogItem {
        path: format!("{base}/summary"),
        primitive: Primitive::TextDocument {
            text: format!(
                "dx: {}\ndy: {}\ndz: {}\ndistance: {}",
                metres(cmp.dx),
                metres(cmp.dy),
                metres(cmp.dz),
                metres(cmp.distance)
            ),
        },
    });
    items
}
