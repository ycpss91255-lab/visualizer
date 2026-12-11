//! 3D inputs (camera optical frame, metres): `ObjectGeometry`, `ObjectPose`, `PoseComparison`.

use super::{paths, LogItem, Primitive, Rgba};
use crate::style::{
    fixed_text, metres_text, object_color, object_text, target_color, Style3D, AXIS_COLORS,
    AXIS_LABELS, POSE_ACTUAL_LABEL, POSE_OFFSET_COLOR, POSE_TARGET_LABEL,
};
use crate::vec3::{self, Vec3};
use crate::{ObjectGeometry, ObjectPose, PoseComparison};

/// Per object, in input order: points (if any), center, plane outline + normal (if the plane is valid).
pub fn geometry_items(root: &str, objects: &[ObjectGeometry], style: &Style3D) -> Vec<LogItem> {
    objects
        .iter()
        .flat_map(|obj| object_geometry_items(root, obj, style))
        .collect()
}

fn object_geometry_items(root: &str, obj: &ObjectGeometry, style: &Style3D) -> Vec<LogItem> {
    let base = paths::object(root, &obj.prompt_name, obj.instance_id);
    let color = object_color(&obj.prompt_name, obj.instance_id);
    let mut items = Vec::with_capacity(4);
    let points: Vec<[f32; 3]> = obj
        .points
        .iter()
        .copied()
        .filter(|p| p.iter().all(|c| c.is_finite()))
        .collect();
    if !points.is_empty() {
        items.push(LogItem::new(
            paths::child(&base, paths::POINTS),
            Primitive::Points3D {
                positions: points,
                labels: vec![],
                colors: vec![color],
            },
        ));
    }
    // Non-finite center → no center item and no plane items (the plane patch is placed around it).
    let Some(center) = vec3::to_finite_f32(obj.centroid) else {
        return items;
    };
    items.push(LogItem::new(
        paths::child(&base, paths::CENTER),
        Primitive::Points3D {
            positions: vec![center],
            labels: vec![object_text(&obj.prompt_name, obj.instance_id)],
            colors: vec![color],
        },
    ));
    items.extend(plane_items(&base, obj, color, style));
    items
}

/// Square patch outline centred on `center` projected onto the plane, plus the normal arrow.
/// Degenerate plane (zero / non-finite normal, non-finite d) → no items.
fn plane_items(base: &str, obj: &ObjectGeometry, color: Rgba, style: &Style3D) -> Vec<LogItem> {
    let [a, b, c, d] = obj.plane;
    let Some((n, len)) = vec3::normalize_with_norm([a, b, c]) else {
        return vec![];
    };
    if !d.is_finite() {
        return vec![];
    }
    let center = obj.centroid;
    let d = d / len;
    let c = vec3::sub(center, vec3::scale(n, vec3::dot(n, center) + d));
    let (u, v) = plane_basis(n);
    let h = f64::from(style.plane_half_size);
    // c + h·(su·u + sv·v)
    let corner = |su: f64, sv: f64| {
        vec3::to_f32(vec3::add(
            c,
            vec3::scale(vec3::add(vec3::scale(u, su), vec3::scale(v, sv)), h),
        ))
    };
    let outline = vec![
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
    ];
    vec![
        LogItem::new(
            paths::child(base, paths::PLANE_OUTLINE),
            Primitive::LineStrips3D {
                strips: vec![outline],
                labels: vec![format!(
                    "inliers {} rmse {}",
                    fixed_text(obj.plane_inlier_ratio, 2),
                    metres_text(obj.plane_rmse)
                )],
                colors: vec![color],
            },
        ),
        LogItem::new(
            paths::child(base, paths::PLANE_NORMAL),
            Primitive::Arrows3D {
                origins: vec![vec3::to_f32(c)],
                vectors: vec![vec3::to_f32(vec3::scale(n, f64::from(style.axis_length)))],
                labels: vec![],
                colors: vec![color],
            },
        ),
    ]
}

/// Orthonormal in-plane basis `(u, v)` for unit normal `n`: u = normalize(n × X̂),
/// or n × Ŷ when n is within ~25° of X̂ (|n·X̂| > 0.9), so the cross product never degenerates.
fn plane_basis(n: Vec3) -> (Vec3, Vec3) {
    const X_HAT: Vec3 = [1.0, 0.0, 0.0];
    const Y_HAT: Vec3 = [0.0, 1.0, 0.0];
    let helper = if vec3::dot(n, X_HAT).abs() > 0.9 {
        Y_HAT
    } else {
        X_HAT
    };
    // |n × helper| ≥ sqrt(1 − 0.9²) > 0 for unit n, so normalisation cannot fail.
    let u =
        vec3::normalize(vec3::cross(n, helper)).expect("n × helper is nonzero for a unit normal");
    (u, vec3::cross(n, u))
}

/// Per pose, in input order: x/y/z axes as one `Arrows3D`; zero / non-finite quaternion → skipped.
pub fn pose_items(root: &str, poses: &[ObjectPose], style: &Style3D) -> Vec<LogItem> {
    poses
        .iter()
        .flat_map(|pose| single_pose_items(root, pose, style))
        .collect()
}

fn single_pose_items(root: &str, pose: &ObjectPose, style: &Style3D) -> Vec<LogItem> {
    let base = paths::object(root, &pose.prompt_name, pose.instance_id);
    let mut items = Vec::with_capacity(2);
    if let Some(primitive) = pose_axes(pose, style) {
        items.push(LogItem::new(paths::child(&base, paths::POSE), primitive));
    }
    if let (Some(origin), Some(n)) = (
        vec3::to_finite_f32(pose.position),
        vec3::normalize(pose.normal),
    ) {
        items.push(LogItem::new(
            paths::child(&base, paths::POSE_NORMAL),
            Primitive::Arrows3D {
                origins: vec![origin],
                vectors: vec![vec3::to_f32(vec3::scale(n, f64::from(style.axis_length)))],
                labels: vec![],
                colors: vec![object_color(&pose.prompt_name, pose.instance_id)],
            },
        ));
    }
    items
}

/// x/y/z axes of `pose` as one `Arrows3D` (length `style.axis_length`); `None` for a zero / non-finite
/// quaternion or a non-finite position.
fn pose_axes(pose: &ObjectPose, style: &Style3D) -> Option<Primitive> {
    let origin = vec3::to_finite_f32(pose.position)?;
    let axes = vec3::quat_axes(pose.orientation)?;
    let length = f64::from(style.axis_length);
    Some(Primitive::Arrows3D {
        origins: vec![origin; 3],
        vectors: axes
            .iter()
            .map(|&a| vec3::to_f32(vec3::scale(a, length)))
            .collect(),
        labels: AXIS_LABELS.map(String::from).to_vec(),
        colors: AXIS_COLORS.to_vec(),
    })
}

pub fn pose_comparison_items(
    root: &str,
    comparisons: &[PoseComparison],
    poses: &[ObjectPose],
    _style: &Style3D,
) -> Vec<LogItem> {
    comparisons
        .iter()
        .flat_map(|cmp| single_pose_comparison_items(root, cmp, poses))
        .collect()
}

fn single_pose_comparison_items(
    root: &str,
    cmp: &PoseComparison,
    poses: &[ObjectPose],
) -> Vec<LogItem> {
    let base = paths::pose_comparison(root, &cmp.prompt_name, cmp.instance_id);
    let mut items = Vec::with_capacity(4);
    if let Some((target, actual)) = measured_pose(cmp, poses).and_then(|pose| {
        let measured = pose.position;
        let target = vec3::sub(measured, [cmp.dx, cmp.dy, cmp.dz]);
        Some((vec3::to_finite_f32(target)?, vec3::to_finite_f32(measured)?))
    }) {
        let color = object_color(&cmp.prompt_name, cmp.instance_id);
        items.push(LogItem::new(
            paths::child(&base, paths::TARGET),
            Primitive::Points3D {
                positions: vec![target],
                labels: vec![POSE_TARGET_LABEL.to_string()],
                colors: vec![target_color(color)],
            },
        ));
        items.push(LogItem::new(
            paths::child(&base, paths::ACTUAL),
            Primitive::Points3D {
                positions: vec![actual],
                labels: vec![POSE_ACTUAL_LABEL.to_string()],
                colors: vec![color],
            },
        ));
        items.push(LogItem::new(
            paths::child(&base, paths::OFFSET),
            Primitive::LineStrips3D {
                strips: vec![vec![target, actual]],
                labels: vec![metres_text(cmp.distance)],
                colors: vec![POSE_OFFSET_COLOR],
            },
        ));
    }
    let summary = format!(
        "dx: {}\ndy: {}\ndz: {}\ndistance: {}",
        metres_text(cmp.dx),
        metres_text(cmp.dy),
        metres_text(cmp.dz),
        metres_text(cmp.distance)
    );
    items.push(LogItem::new(
        paths::child(&base, paths::SUMMARY),
        Primitive::TextDocument { text: summary },
    ));
    items
}

fn measured_pose<'a>(cmp: &PoseComparison, poses: &'a [ObjectPose]) -> Option<&'a ObjectPose> {
    poses.iter().find(|pose| {
        pose.request_id == cmp.request_id
            && pose.prompt_name == cmp.prompt_name
            && pose.instance_id == cmp.instance_id
    })
}
