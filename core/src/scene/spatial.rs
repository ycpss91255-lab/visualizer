use super::{paths, LogItem, Primitive, Rgba};
use crate::style::{
    id_text, instance_color, metres_text, Style3D, AXIS_COLORS, AXIS_LABELS, POSE_OFFSET_COLOR,
    TARGET_AXIS_COLORS,
};
use crate::vec3::{self, Vec3};
use crate::{ObjectGeometry, ObjectPose, Plane, PoseComparison};

pub fn geometry_items(root: &str, objects: &[ObjectGeometry], style: &Style3D) -> Vec<LogItem> {
    objects
        .iter()
        .flat_map(|obj| object_geometry_items(root, obj, style))
        .collect()
}

fn object_geometry_items(root: &str, obj: &ObjectGeometry, style: &Style3D) -> Vec<LogItem> {
    let base = paths::object(root, obj.id);
    let color = instance_color(obj.id);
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
    let Some(center) = vec3::to_finite_f32(obj.center) else {
        return items;
    };
    items.push(LogItem::new(
        paths::child(&base, paths::CENTER),
        Primitive::Points3D {
            positions: vec![center],
            labels: vec![id_text(obj.id)],
            colors: vec![color],
        },
    ));
    if let Some(plane) = &obj.plane {
        items.extend(plane_items(&base, plane, obj.center, color, style));
    }
    items
}

fn plane_items(
    base: &str,
    plane: &Plane,
    center: Vec3,
    color: Rgba,
    style: &Style3D,
) -> Vec<LogItem> {
    let Some((n, len)) = vec3::normalize_with_norm(plane.normal) else {
        return vec![];
    };
    if !plane.d.is_finite() {
        return vec![];
    }
    let d = plane.d / len;
    let c = vec3::sub(center, vec3::scale(n, vec3::dot(n, center) + d));
    let (u, v) = plane_basis(n);
    let h = f64::from(style.plane_half_size);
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
                labels: vec![],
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

fn plane_basis(n: Vec3) -> (Vec3, Vec3) {
    const X_HAT: Vec3 = [1.0, 0.0, 0.0];
    const Y_HAT: Vec3 = [0.0, 1.0, 0.0];
    let helper = if vec3::dot(n, X_HAT).abs() > 0.9 {
        Y_HAT
    } else {
        X_HAT
    };
    let u =
        vec3::normalize(vec3::cross(n, helper)).expect("n × helper is nonzero for a unit normal");
    (u, vec3::cross(n, u))
}

pub fn pose_items(root: &str, poses: &[ObjectPose], style: &Style3D) -> Vec<LogItem> {
    poses
        .iter()
        .filter_map(|pose| {
            let primitive = pose_axes(pose, style, AXIS_COLORS)?;
            Some(LogItem::new(
                paths::child(&paths::object(root, pose.id), paths::POSE),
                primitive,
            ))
        })
        .collect()
}

fn pose_axes(pose: &ObjectPose, style: &Style3D, colors: [Rgba; 3]) -> Option<Primitive> {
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
        colors: colors.to_vec(),
    })
}

pub fn pose_comparison_items(
    root: &str,
    comparisons: &[PoseComparison],
    style: &Style3D,
) -> Vec<LogItem> {
    comparisons
        .iter()
        .flat_map(|cmp| single_pose_comparison_items(root, cmp, style))
        .collect()
}

fn single_pose_comparison_items(root: &str, cmp: &PoseComparison, style: &Style3D) -> Vec<LogItem> {
    let base = paths::pose_comparison(root, cmp.id);
    let mut items = Vec::with_capacity(4);
    if let Some(primitive) = pose_axes(&cmp.target, style, TARGET_AXIS_COLORS) {
        items.push(LogItem::new(paths::child(&base, paths::TARGET), primitive));
    }
    if let Some(primitive) = pose_axes(&cmp.actual, style, AXIS_COLORS) {
        items.push(LogItem::new(paths::child(&base, paths::ACTUAL), primitive));
    }
    if let (Some(target), Some(actual)) = (
        vec3::to_finite_f32(cmp.target.position),
        vec3::to_finite_f32(cmp.actual.position),
    ) {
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
