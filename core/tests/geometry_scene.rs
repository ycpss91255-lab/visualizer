//! Known-answer tests for `geometry_items` / `pose_items` (API contract: "Cycle 5" [暫定]).
//! Camera optical frame, metres. Floats compared with tolerance 1e-5.

use visualizer_core::scene::{geometry_items, pose_items, LogItem, Primitive, Rgba};
use visualizer_core::style::{instance_color, Style3D};
use visualizer_core::{ObjectGeometry, ObjectPose, Plane};

const ROOT: &str = "scene";
const TOL: f32 = 1e-5;
const STYLE: Style3D = Style3D {
    plane_half_size: 0.5,
    axis_length: 0.2,
};

// ---------- helpers ----------

fn paths(items: &[LogItem]) -> Vec<&str> {
    items.iter().map(|i| i.path.as_str()).collect()
}

fn item<'a>(items: &'a [LogItem], path: &str) -> &'a LogItem {
    items
        .iter()
        .find(|i| i.path == path)
        .unwrap_or_else(|| panic!("no item {path}: {:?}", paths(items)))
}

fn assert_vec3_eq(actual: &[[f32; 3]], expected: &[[f32; 3]]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "length: {actual:?} vs {expected:?}"
    );
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        for k in 0..3 {
            assert!(
                (a[k] - e[k]).abs() <= TOL,
                "element {i} component {k}: {actual:?} vs {expected:?}"
            );
        }
    }
}

/// (positions, labels, colors) of a Points3D item.
fn points3d(item: &LogItem) -> (&[[f32; 3]], &[String], &[Rgba]) {
    match &item.primitive {
        Primitive::Points3D {
            positions,
            labels,
            colors,
        } => (positions.as_slice(), labels.as_slice(), colors.as_slice()),
        other => panic!("expected Points3D at {}, got {other:?}", item.path),
    }
}

/// (strips, colors) of a LineStrips3D item.
fn strips3d(item: &LogItem) -> (&[Vec<[f32; 3]>], &[Rgba]) {
    match &item.primitive {
        Primitive::LineStrips3D { strips, colors, .. } => (strips.as_slice(), colors.as_slice()),
        other => panic!("expected LineStrips3D at {}, got {other:?}", item.path),
    }
}

/// Borrowed (origins, vectors, labels, colors) of an Arrows3D item.
type ArrowsView<'a> = (&'a [[f32; 3]], &'a [[f32; 3]], &'a [String], &'a [Rgba]);

/// (origins, vectors, labels, colors) of an Arrows3D item.
fn arrows3d(item: &LogItem) -> ArrowsView<'_> {
    match &item.primitive {
        Primitive::Arrows3D {
            origins,
            vectors,
            labels,
            colors,
        } => (
            origins.as_slice(),
            vectors.as_slice(),
            labels.as_slice(),
            colors.as_slice(),
        ),
        other => panic!("expected Arrows3D at {}, got {other:?}", item.path),
    }
}

fn object(
    id: u32,
    points: Vec<[f32; 3]>,
    center: [f64; 3],
    plane: Option<Plane>,
) -> ObjectGeometry {
    ObjectGeometry {
        request_id: "req-1".to_string(),
        id,
        points,
        center,
        plane,
    }
}

fn plane(normal: [f64; 3], d: f64) -> Option<Plane> {
    Some(Plane { normal, d })
}

const CENTER: [f64; 3] = [0.1, 0.2, 1.05];

fn outline_of(items: &[LogItem], id: u32) -> Vec<[f32; 3]> {
    let (strips, _) = strips3d(item(items, &format!("{ROOT}/objects/{id}/plane/outline")));
    assert_eq!(strips.len(), 1, "exactly one strip");
    strips[0].clone()
}

fn normal_of(items: &[LogItem], id: u32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let (origins, vectors, _, _) =
        arrows3d(item(items, &format!("{ROOT}/objects/{id}/plane/normal")));
    (origins.to_vec(), vectors.to_vec())
}

// ---------- geometry: paths, points, center ----------

#[test]
fn geometry_with_plane_yields_points_center_outline_normal_in_order() {
    let items = geometry_items(
        ROOT,
        &[object(
            4,
            vec![[0.0, 0.0, 1.0]],
            CENTER,
            plane([0.0, 0.0, -1.0], 1.0),
        )],
        &STYLE,
    );
    assert_eq!(
        paths(&items),
        vec![
            "scene/objects/4/points",
            "scene/objects/4/center",
            "scene/objects/4/plane/outline",
            "scene/objects/4/plane/normal"
        ]
    );
}

#[test]
fn points_item_has_all_points_no_labels_and_instance_colour() {
    let pts = vec![[0.1, 0.2, 0.9], [-0.3, 0.0, 1.2], [0.0, 0.5, 2.0]];
    let items = geometry_items(ROOT, &[object(4, pts.clone(), CENTER, None)], &STYLE);
    let (positions, labels, colors) = points3d(item(&items, "scene/objects/4/points"));
    assert_eq!(positions, &pts[..], "points passed through exactly");
    assert!(labels.is_empty());
    assert_eq!(colors, &[instance_color(4)]);
}

#[test]
fn center_item_is_one_point_labelled_with_id() {
    let items = geometry_items(
        ROOT,
        &[object(4, vec![[0.0, 0.0, 1.0]], CENTER, None)],
        &STYLE,
    );
    let (positions, labels, colors) = points3d(item(&items, "scene/objects/4/center"));
    assert_vec3_eq(positions, &[[0.1, 0.2, 1.05]]);
    assert_eq!(labels, &["#4".to_string()]);
    assert_eq!(colors, &[instance_color(4)]);
}

#[test]
fn empty_points_omit_points_item() {
    let items = geometry_items(ROOT, &[object(4, vec![], CENTER, None)], &STYLE);
    assert_eq!(paths(&items), vec!["scene/objects/4/center"]);
}

#[test]
fn plane_none_yields_no_plane_items() {
    let items = geometry_items(
        ROOT,
        &[object(4, vec![[0.0, 0.0, 1.0]], CENTER, None)],
        &STYLE,
    );
    assert_eq!(
        paths(&items),
        vec!["scene/objects/4/points", "scene/objects/4/center"]
    );
}

// ---------- geometry: plane ----------

#[test]
fn plane_z1_with_negative_normal_projects_center_and_builds_outline() {
    // n = (0,0,-1), d = 1 -> plane z = 1. c' = (0.1, 0.2, 1.0).
    // u = normalize(n × X) = (0,-1,0); v = n × u = (-1,0,0); h = 0.5.
    let items = geometry_items(
        ROOT,
        &[object(4, vec![], CENTER, plane([0.0, 0.0, -1.0], 1.0))],
        &STYLE,
    );
    assert_vec3_eq(
        &outline_of(&items, 4),
        &[
            [-0.4, -0.3, 1.0],
            [-0.4, 0.7, 1.0],
            [0.6, 0.7, 1.0],
            [0.6, -0.3, 1.0],
            [-0.4, -0.3, 1.0],
        ],
    );
    let (origins, vectors) = normal_of(&items, 4);
    assert_vec3_eq(&origins, &[[0.1, 0.2, 1.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, -0.2]]);
}

#[test]
fn plane_z1_with_positive_normal_projects_center_and_builds_outline() {
    // n = (0,0,1), d = -1 -> plane z = 1. u = (0,1,0); v = (-1,0,0).
    let items = geometry_items(
        ROOT,
        &[object(4, vec![], CENTER, plane([0.0, 0.0, 1.0], -1.0))],
        &STYLE,
    );
    let expected_outline = [
        [-0.4, 0.7, 1.0],
        [-0.4, -0.3, 1.0],
        [0.6, -0.3, 1.0],
        [0.6, 0.7, 1.0],
        [-0.4, 0.7, 1.0],
    ];
    assert_vec3_eq(&outline_of(&items, 4), &expected_outline);
    let (origins, vectors) = normal_of(&items, 4);
    assert_vec3_eq(&origins, &[[0.1, 0.2, 1.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, 0.2]]);
}

#[test]
fn non_unit_normal_is_normalised_with_d_scaled() {
    // n = (0,0,2), d = -2 is the same plane as (0,0,1), d = -1.
    let items = geometry_items(
        ROOT,
        &[object(4, vec![], CENTER, plane([0.0, 0.0, 2.0], -2.0))],
        &STYLE,
    );
    assert_vec3_eq(
        &outline_of(&items, 4),
        &[
            [-0.4, 0.7, 1.0],
            [-0.4, -0.3, 1.0],
            [0.6, -0.3, 1.0],
            [0.6, 0.7, 1.0],
            [-0.4, 0.7, 1.0],
        ],
    );
    let (origins, vectors) = normal_of(&items, 4);
    assert_vec3_eq(&origins, &[[0.1, 0.2, 1.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, 0.2]]);
}

#[test]
fn normal_near_x_axis_uses_y_for_basis() {
    // n = (1,0,0), d = -2 -> plane x = 2; |n·X| = 1 > 0.9 -> u = normalize(n × Y) = (0,0,1); v = n × u = (0,-1,0).
    // c = (2.5, 0.1, 0.3) -> c' = (2.0, 0.1, 0.3).
    let items = geometry_items(
        ROOT,
        &[object(
            4,
            vec![],
            [2.5, 0.1, 0.3],
            plane([1.0, 0.0, 0.0], -2.0),
        )],
        &STYLE,
    );
    assert_vec3_eq(
        &outline_of(&items, 4),
        &[
            [2.0, -0.4, 0.8],
            [2.0, -0.4, -0.2],
            [2.0, 0.6, -0.2],
            [2.0, 0.6, 0.8],
            [2.0, -0.4, 0.8],
        ],
    );
    let (origins, vectors) = normal_of(&items, 4);
    assert_vec3_eq(&origins, &[[2.0, 0.1, 0.3]]);
    assert_vec3_eq(&vectors, &[[0.2, 0.0, 0.0]]);
}

#[test]
fn outline_is_closed_and_plane_items_use_instance_colour() {
    let items = geometry_items(
        ROOT,
        &[object(6, vec![], CENTER, plane([0.0, 0.0, -1.0], 1.0))],
        &STYLE,
    );
    let outline = outline_of(&items, 6);
    assert_eq!(outline.len(), 5);
    assert_eq!(outline[0], outline[4], "strip is closed");
    let (_, colors) = strips3d(item(&items, "scene/objects/6/plane/outline"));
    assert_eq!(colors, &[instance_color(6)]);
    let (_, _, _, colors) = arrows3d(item(&items, "scene/objects/6/plane/normal"));
    assert_eq!(colors, &[instance_color(6)]);
}

#[test]
fn degenerate_planes_yield_no_plane_items() {
    for normal in [
        [0.0, 0.0, 0.0],
        [f64::NAN, 0.0, 1.0],
        [0.0, f64::INFINITY, 0.0],
    ] {
        let items = geometry_items(
            ROOT,
            &[object(4, vec![], CENTER, plane(normal, 1.0))],
            &STYLE,
        );
        assert_eq!(
            paths(&items),
            vec!["scene/objects/4/center"],
            "normal {normal:?}"
        );
    }
}

#[test]
fn multiple_objects_follow_input_order() {
    let objs = [
        object(9, vec![[0.0, 0.0, 1.0]], CENTER, None),
        object(2, vec![], CENTER, plane([0.0, 0.0, 1.0], -1.0)),
    ];
    assert_eq!(
        paths(&geometry_items(ROOT, &objs, &STYLE)),
        vec![
            "scene/objects/9/points",
            "scene/objects/9/center",
            "scene/objects/2/center",
            "scene/objects/2/plane/outline",
            "scene/objects/2/plane/normal",
        ]
    );
}

#[test]
fn geometry_root_is_chosen_by_caller_and_empty_slice_is_empty() {
    assert_eq!(
        paths(&geometry_items(
            "x/y",
            &[object(1, vec![], CENTER, None)],
            &STYLE
        )),
        vec!["x/y/objects/1/center"]
    );
    assert!(geometry_items(ROOT, &[], &STYLE).is_empty());
}

// ---------- pose ----------

const RED: Rgba = [255, 0, 0, 255];
const GREEN: Rgba = [0, 255, 0, 255];
const BLUE: Rgba = [0, 0, 255, 255];

fn pose(id: u32, orientation: [f64; 4]) -> ObjectPose {
    ObjectPose {
        request_id: "req-1".to_string(),
        id,
        position: [1.0, 2.0, 3.0],
        orientation,
    }
}

fn pose_vectors(items: &[LogItem], id: u32) -> Vec<[f32; 3]> {
    let (origins, vectors, _, _) = arrows3d(item(items, &format!("{ROOT}/objects/{id}/pose")));
    assert_vec3_eq(origins, &[[1.0, 2.0, 3.0]; 3]);
    vectors.to_vec()
}

#[test]
fn identity_pose_yields_axes_along_unit_vectors() {
    let items = pose_items(ROOT, &[pose(5, [0.0, 0.0, 0.0, 1.0])], &STYLE);
    assert_eq!(paths(&items), vec!["scene/objects/5/pose"]);
    assert_vec3_eq(
        &pose_vectors(&items, 5),
        &[[0.2, 0.0, 0.0], [0.0, 0.2, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn pose_axes_have_xyz_labels_and_rgb_colours() {
    let items = pose_items(ROOT, &[pose(5, [0.0, 0.0, 0.0, 1.0])], &STYLE);
    let (_, _, labels, colors) = arrows3d(&items[0]);
    assert_eq!(labels, &["x".to_string(), "y".to_string(), "z".to_string()]);
    assert_eq!(colors, &[RED, GREEN, BLUE]);
}

#[test]
fn rotation_90_about_z_maps_x_to_y_and_y_to_minus_x() {
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let items = pose_items(ROOT, &[pose(5, [0.0, 0.0, h, h])], &STYLE);
    assert_vec3_eq(
        &pose_vectors(&items, 5),
        &[[0.0, 0.2, 0.0], [-0.2, 0.0, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn non_unit_quaternion_is_normalised() {
    let items = pose_items(ROOT, &[pose(5, [0.0, 0.0, 2.0, 2.0])], &STYLE);
    assert_vec3_eq(
        &pose_vectors(&items, 5),
        &[[0.0, 0.2, 0.0], [-0.2, 0.0, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn zero_or_non_finite_quaternion_yields_no_item() {
    for q in [
        [0.0, 0.0, 0.0, 0.0],
        [f64::NAN, 0.0, 0.0, 1.0],
        [0.0, 0.0, f64::INFINITY, 1.0],
    ] {
        assert!(
            pose_items(ROOT, &[pose(5, q)], &STYLE).is_empty(),
            "quaternion {q:?}"
        );
    }
}

#[test]
fn multiple_poses_follow_input_order_and_skip_invalid() {
    let poses = [
        pose(3, [0.0, 0.0, 0.0, 1.0]),
        pose(8, [0.0; 4]),
        pose(1, [0.0, 0.0, 0.0, 1.0]),
    ];
    assert_eq!(
        paths(&pose_items(ROOT, &poses, &STYLE)),
        vec!["scene/objects/3/pose", "scene/objects/1/pose"]
    );
}

#[test]
fn pose_root_is_chosen_by_caller_and_empty_slice_is_empty() {
    assert_eq!(
        paths(&pose_items("a", &[pose(2, [0.0, 0.0, 0.0, 1.0])], &STYLE)),
        vec!["a/objects/2/pose"]
    );
    assert!(pose_items(ROOT, &[], &STYLE).is_empty());
}

// --- Cycle 8 robustness rules [暫定] ---

#[test]
fn non_finite_points_are_dropped() {
    let pts = vec![
        [0.0, 0.0, 1.0],
        [f32::NAN, 0.0, 1.0],
        [0.0, f32::INFINITY, 1.0],
        [0.0, 0.0, f32::NEG_INFINITY],
        [1.0, 1.0, 1.0],
    ];
    let items = geometry_items(ROOT, &[object(4, pts, CENTER, None)], &STYLE);
    let (positions, _, _) = points3d(item(&items, "scene/objects/4/points"));
    assert_eq!(positions, &[[0.0, 0.0, 1.0], [1.0, 1.0, 1.0]]);
}

#[test]
fn all_points_non_finite_omits_points_item() {
    let items = geometry_items(
        ROOT,
        &[object(
            4,
            vec![[f32::NAN; 3], [f32::INFINITY, 0.0, 0.0]],
            CENTER,
            None,
        )],
        &STYLE,
    );
    assert_eq!(paths(&items), vec!["scene/objects/4/center"]);
}

#[test]
fn non_finite_center_omits_center_and_plane_items() {
    for center in [
        [f64::NAN, 0.2, 1.0],
        [0.1, f64::INFINITY, 1.0],
        [0.1, 0.2, 1e300],
    ] {
        let items = geometry_items(
            ROOT,
            &[object(
                4,
                vec![[0.0, 0.0, 1.0]],
                center,
                plane([0.0, 0.0, -1.0], 1.0),
            )],
            &STYLE,
        );
        assert_eq!(
            paths(&items),
            vec!["scene/objects/4/points"],
            "center {center:?}"
        );
    }
}

#[test]
fn non_finite_plane_d_yields_no_plane_items() {
    for d in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let items = geometry_items(
            ROOT,
            &[object(4, vec![], CENTER, plane([0.0, 0.0, -1.0], d))],
            &STYLE,
        );
        assert_eq!(paths(&items), vec!["scene/objects/4/center"], "d {d}");
    }
}

#[test]
fn non_finite_pose_position_yields_no_item() {
    for position in [
        [f64::NAN, 0.0, 1.0],
        [0.0, f64::NEG_INFINITY, 1.0],
        [1e300, 0.0, 1.0],
    ] {
        let p = ObjectPose {
            request_id: "req-1".to_string(),
            id: 5,
            position,
            orientation: [0.0, 0.0, 0.0, 1.0],
        };
        assert!(
            pose_items(ROOT, &[p], &STYLE).is_empty(),
            "position {position:?}"
        );
    }
}

#[test]
fn huge_quaternion_components_do_not_overflow() {
    // (0,0,1e200,1e200) is a valid 90° rotation about z: squaring naively overflows to inf.
    let items = pose_items(ROOT, &[pose(5, [0.0, 0.0, 1e200, 1e200])], &STYLE);
    assert_vec3_eq(
        &pose_vectors(&items, 5),
        &[[0.0, 0.2, 0.0], [-0.2, 0.0, 0.0], [0.0, 0.0, 0.2]],
    );
}
