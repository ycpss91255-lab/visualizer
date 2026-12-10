//! Known-answer tests for `geometry_items` / `pose_items` (API contract: "Cycle 5" [暫定]).
//! Camera optical frame, metres. Floats compared with tolerance 1e-5.

use std::collections::BTreeSet;

use visualizer_core::scene::{geometry_items, pose_items, LogItem, Primitive, Rgba};
use visualizer_core::style::{object_color, Style3D};
use visualizer_core::{ObjectGeometry, ObjectPose};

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

type StripsView<'a> = (&'a [Vec<[f32; 3]>], &'a [String], &'a [Rgba]);

fn strips3d(item: &LogItem) -> StripsView<'_> {
    match &item.primitive {
        Primitive::LineStrips3D {
            strips,
            labels,
            colors,
        } => (strips.as_slice(), labels.as_slice(), colors.as_slice()),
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

const NO_PLANE: [f64; 4] = [f64::NAN; 4];
const CENTER: [f64; 3] = [0.1, 0.2, 1.05];
const BASE: &str = "scene/prompts/cup/objects/4";

fn object(
    prompt_name: &str,
    instance_id: u32,
    points: Vec<[f32; 3]>,
    centroid: [f64; 3],
    plane: [f64; 4],
) -> ObjectGeometry {
    ObjectGeometry {
        request_id: "req-1".to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id,
        centroid,
        points,
        plane,
        plane_inlier_ratio: 0.85,
        plane_rmse: 0.004,
    }
}

fn cup(points: Vec<[f32; 3]>, centroid: [f64; 3], plane: [f64; 4]) -> ObjectGeometry {
    object("cup", 4, points, centroid, plane)
}

fn geometry(objects: &[ObjectGeometry]) -> Vec<LogItem> {
    geometry_items(ROOT, objects, &STYLE)
}

fn outline_of(items: &[LogItem]) -> Vec<[f32; 3]> {
    let (strips, _, _) = strips3d(item(items, &format!("{BASE}/plane/outline")));
    assert_eq!(strips.len(), 1);
    strips[0].clone()
}

fn outline_label(o: ObjectGeometry) -> String {
    let items = geometry(&[o]);
    let (_, labels, _) = strips3d(item(&items, &format!("{BASE}/plane/outline")));
    assert_eq!(labels.len(), 1);
    labels[0].clone()
}

fn normal_of(items: &[LogItem]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let (origins, vectors, _, _) = arrows3d(item(items, &format!("{BASE}/plane/normal")));
    (origins.to_vec(), vectors.to_vec())
}

fn rerun_parts(path: &str) -> Vec<String> {
    rerun::EntityPath::from(path)
        .iter()
        .map(|part| part.unescaped_str().to_string())
        .collect()
}

#[test]
fn geometry_with_plane_yields_points_center_outline_normal_under_its_prompt() {
    let items = geometry(&[cup(vec![[0.0, 0.0, 1.0]], CENTER, [0.0, 0.0, -1.0, 1.0])]);
    assert_eq!(
        paths(&items),
        vec![
            "scene/prompts/cup/objects/4/points",
            "scene/prompts/cup/objects/4/center",
            "scene/prompts/cup/objects/4/plane/outline",
            "scene/prompts/cup/objects/4/plane/normal"
        ]
    );
}

#[test]
fn empty_prompt_name_goes_under_unnamed_prompt() {
    let items = geometry(&[object(
        "",
        4,
        vec![[0.0, 0.0, 1.0]],
        CENTER,
        [0.0, 0.0, -1.0, 1.0],
    )]);
    assert_eq!(
        paths(&items),
        vec![
            "scene/unnamed_prompt/objects/4/points",
            "scene/unnamed_prompt/objects/4/center",
            "scene/unnamed_prompt/objects/4/plane/outline",
            "scene/unnamed_prompt/objects/4/plane/normal"
        ]
    );
}

#[test]
fn prompt_name_uses_rerun_single_part_escaping() {
    let cases = [
        ("red_cup", "red_cup"),
        ("杯子", "杯子"),
        ("_", "_"),
        ("a/b", r"a\/b"),
        ("red cup", r"red\ cup"),
    ];
    for (prompt, escaped) in cases {
        let items = geometry(&[object(prompt, 4, vec![], CENTER, NO_PLANE)]);
        assert_eq!(
            paths(&items),
            vec![format!("scene/prompts/{escaped}/objects/4/center")],
            "prompt {prompt:?}"
        );
        assert_eq!(
            rerun_parts(&items[0].path),
            ["scene", "prompts", prompt, "objects", "4", "center"]
        );
    }
}

#[test]
fn same_id_under_different_prompts_never_shares_a_path() {
    let prompts = ["cup", "bowl", "", "_", "unnamed_prompt", "a/b", r"a\/b"];
    let objects: Vec<ObjectGeometry> = prompts
        .iter()
        .map(|p| object(p, 4, vec![[0.0, 0.0, 1.0]], CENTER, [0.0, 0.0, -1.0, 1.0]))
        .collect();
    let items = geometry(&objects);
    assert_eq!(items.len(), 4 * prompts.len());
    let unique: BTreeSet<rerun::EntityPath> = items
        .iter()
        .map(|i| rerun::EntityPath::from(i.path.as_str()))
        .collect();
    assert_eq!(unique.len(), items.len());
}

#[test]
fn multiple_objects_follow_input_order() {
    let objs = [
        object("cup", 9, vec![[0.0, 0.0, 1.0]], CENTER, NO_PLANE),
        object("bowl", 2, vec![], CENTER, [0.0, 0.0, 1.0, -1.0]),
    ];
    assert_eq!(
        paths(&geometry(&objs)),
        vec![
            "scene/prompts/cup/objects/9/points",
            "scene/prompts/cup/objects/9/center",
            "scene/prompts/bowl/objects/2/center",
            "scene/prompts/bowl/objects/2/plane/outline",
            "scene/prompts/bowl/objects/2/plane/normal",
        ]
    );
}

#[test]
fn geometry_root_is_chosen_by_caller_and_empty_slice_is_empty() {
    assert_eq!(
        paths(&geometry_items(
            "x/y",
            &[cup(vec![], CENTER, NO_PLANE)],
            &STYLE
        )),
        vec!["x/y/prompts/cup/objects/4/center"]
    );
    assert!(geometry(&[]).is_empty());
}

#[test]
fn points_item_has_all_points_no_labels_and_object_colour() {
    let pts = vec![[0.1, 0.2, 0.9], [-0.3, 0.0, 1.2], [0.0, 0.5, 2.0]];
    let items = geometry(&[cup(pts.clone(), CENTER, NO_PLANE)]);
    let (positions, labels, colors) = points3d(item(&items, &format!("{BASE}/points")));
    assert_eq!(positions, &pts[..]);
    assert!(labels.is_empty());
    assert_eq!(colors, &[object_color("cup", 4)]);
}

#[test]
fn center_item_is_the_centroid_labelled_with_prompt_and_id() {
    let items = geometry(&[cup(vec![], CENTER, NO_PLANE)]);
    let (positions, labels, colors) = points3d(item(&items, &format!("{BASE}/center")));
    assert_vec3_eq(positions, &[[0.1, 0.2, 1.05]]);
    assert_eq!(labels, &["cup #4".to_string()]);
    assert_eq!(colors, &[object_color("cup", 4)]);
}

#[test]
fn empty_prompt_center_label_has_no_leading_space() {
    let items = geometry(&[object("", 4, vec![], CENTER, NO_PLANE)]);
    let (_, labels, _) = points3d(&items[0]);
    assert_eq!(labels, &["#4".to_string()]);
}

#[test]
fn empty_points_omit_points_item() {
    let items = geometry(&[cup(vec![], CENTER, NO_PLANE)]);
    assert_eq!(paths(&items), vec![format!("{BASE}/center")]);
}

#[test]
fn non_finite_points_are_dropped() {
    let pts = vec![
        [0.0, 0.0, 1.0],
        [f32::NAN, 0.0, 1.0],
        [0.0, f32::INFINITY, 1.0],
        [0.0, 0.0, f32::NEG_INFINITY],
        [1.0, 1.0, 1.0],
    ];
    let items = geometry(&[cup(pts, CENTER, NO_PLANE)]);
    let (positions, _, _) = points3d(item(&items, &format!("{BASE}/points")));
    assert_eq!(positions, &[[0.0, 0.0, 1.0], [1.0, 1.0, 1.0]]);
}

#[test]
fn all_points_non_finite_omits_points_item() {
    let items = geometry(&[cup(
        vec![[f32::NAN; 3], [f32::INFINITY, 0.0, 0.0]],
        CENTER,
        NO_PLANE,
    )]);
    assert_eq!(paths(&items), vec![format!("{BASE}/center")]);
}

#[test]
fn non_finite_centroid_omits_center_and_plane_items() {
    for centroid in [
        [f64::NAN, 0.2, 1.0],
        [0.1, f64::INFINITY, 1.0],
        [0.1, 0.2, 1e300],
    ] {
        let items = geometry(&[cup(vec![[0.0, 0.0, 1.0]], centroid, [0.0, 0.0, -1.0, 1.0])]);
        assert_eq!(
            paths(&items),
            vec![format!("{BASE}/points")],
            "centroid {centroid:?}"
        );
    }
}

// ---------- geometry: plane ----------

#[test]
fn plane_not_computed_yields_no_plane_items() {
    let items = geometry(&[ObjectGeometry {
        plane_inlier_ratio: f64::NAN,
        plane_rmse: f64::NAN,
        ..cup(vec![[0.0, 0.0, 1.0]], CENTER, NO_PLANE)
    }]);
    assert_eq!(
        paths(&items),
        vec![format!("{BASE}/points"), format!("{BASE}/center")]
    );
}

#[test]
fn any_non_finite_coefficient_or_zero_normal_yields_no_plane_items() {
    for plane in [
        [f64::NAN, 0.0, -1.0, 1.0],
        [0.0, f64::INFINITY, -1.0, 1.0],
        [0.0, 0.0, f64::NEG_INFINITY, 1.0],
        [0.0, 0.0, -1.0, f64::NAN],
        [0.0, 0.0, -1.0, f64::INFINITY],
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, 0.0],
    ] {
        let items = geometry(&[cup(vec![], CENTER, plane)]);
        assert_eq!(
            paths(&items),
            vec![format!("{BASE}/center")],
            "plane {plane:?}"
        );
    }
}

#[test]
fn plane_z1_with_negative_normal_projects_center_and_builds_outline() {
    let items = geometry(&[cup(vec![], CENTER, [0.0, 0.0, -1.0, 1.0])]);
    assert_vec3_eq(
        &outline_of(&items),
        &[
            [-0.4, -0.3, 1.0],
            [-0.4, 0.7, 1.0],
            [0.6, 0.7, 1.0],
            [0.6, -0.3, 1.0],
            [-0.4, -0.3, 1.0],
        ],
    );
    let (origins, vectors) = normal_of(&items);
    assert_vec3_eq(&origins, &[[0.1, 0.2, 1.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, -0.2]]);
}

#[test]
fn plane_z1_with_positive_normal_projects_center_and_builds_outline() {
    let items = geometry(&[cup(vec![], CENTER, [0.0, 0.0, 1.0, -1.0])]);
    assert_vec3_eq(
        &outline_of(&items),
        &[
            [-0.4, 0.7, 1.0],
            [-0.4, -0.3, 1.0],
            [0.6, -0.3, 1.0],
            [0.6, 0.7, 1.0],
            [-0.4, 0.7, 1.0],
        ],
    );
    let (origins, vectors) = normal_of(&items);
    assert_vec3_eq(&origins, &[[0.1, 0.2, 1.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, 0.2]]);
}

#[test]
fn non_unit_normal_is_normalised_with_d_scaled() {
    let items = geometry(&[cup(vec![], CENTER, [0.0, 0.0, 2.0, -2.0])]);
    assert_vec3_eq(
        &outline_of(&items),
        &[
            [-0.4, 0.7, 1.0],
            [-0.4, -0.3, 1.0],
            [0.6, -0.3, 1.0],
            [0.6, 0.7, 1.0],
            [-0.4, 0.7, 1.0],
        ],
    );
    let (origins, vectors) = normal_of(&items);
    assert_vec3_eq(&origins, &[[0.1, 0.2, 1.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, 0.2]]);
}

#[test]
fn normal_near_x_axis_uses_y_for_basis() {
    let items = geometry(&[cup(vec![], [2.5, 0.1, 0.3], [1.0, 0.0, 0.0, -2.0])]);
    assert_vec3_eq(
        &outline_of(&items),
        &[
            [2.0, -0.4, 0.8],
            [2.0, -0.4, -0.2],
            [2.0, 0.6, -0.2],
            [2.0, 0.6, 0.8],
            [2.0, -0.4, 0.8],
        ],
    );
    let (origins, vectors) = normal_of(&items);
    assert_vec3_eq(&origins, &[[2.0, 0.1, 0.3]]);
    assert_vec3_eq(&vectors, &[[0.2, 0.0, 0.0]]);
}

#[test]
fn outline_is_closed_and_plane_items_use_object_colour() {
    let items = geometry(&[cup(vec![], CENTER, [0.0, 0.0, -1.0, 1.0])]);
    let outline = outline_of(&items);
    assert_eq!(outline.len(), 5);
    assert_eq!(outline[0], outline[4]);
    let (_, _, colors) = strips3d(item(&items, &format!("{BASE}/plane/outline")));
    assert_eq!(colors, &[object_color("cup", 4)]);
    let (_, _, _, colors) = arrows3d(item(&items, &format!("{BASE}/plane/normal")));
    assert_eq!(colors, &[object_color("cup", 4)]);
}

#[test]
fn outline_label_shows_inlier_ratio_and_rmse() {
    assert_eq!(
        outline_label(cup(vec![], CENTER, [0.0, 0.0, -1.0, 1.0])),
        "inliers 0.85 rmse 0.004 m"
    );
}

#[test]
fn outline_label_rounds_without_minus_zero() {
    let o = ObjectGeometry {
        plane_inlier_ratio: 0.996,
        plane_rmse: -0.0001,
        ..cup(vec![], CENTER, [0.0, 0.0, -1.0, 1.0])
    };
    assert_eq!(outline_label(o), "inliers 1.00 rmse 0.000 m");
}

#[test]
fn outline_label_shows_question_mark_for_non_finite_values() {
    let cases = [
        (f64::NAN, 0.004, "inliers ? rmse 0.004 m"),
        (0.85, f64::INFINITY, "inliers 0.85 rmse ? m"),
        (f64::NEG_INFINITY, f64::NAN, "inliers ? rmse ? m"),
    ];
    for (ratio, rmse, expected) in cases {
        let o = ObjectGeometry {
            plane_inlier_ratio: ratio,
            plane_rmse: rmse,
            ..cup(vec![], CENTER, [0.0, 0.0, -1.0, 1.0])
        };
        assert_eq!(outline_label(o), expected, "ratio {ratio} rmse {rmse}");
    }
}

// ---------- pose ----------

const RED: Rgba = [255, 0, 0, 255];
const GREEN: Rgba = [0, 255, 0, 255];
const BLUE: Rgba = [0, 0, 255, 255];
const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
const TOWARD_CAMERA: [f64; 3] = [0.0, 0.0, -1.0];
const POSE_BASE: &str = "scene/prompts/cup/objects/5";

fn pose_of(prompt_name: &str, orientation: [f64; 4], normal: [f64; 3]) -> ObjectPose {
    ObjectPose {
        request_id: "req-1".to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id: 5,
        position: [1.0, 2.0, 3.0],
        orientation,
        normal,
    }
}

fn pose(orientation: [f64; 4]) -> ObjectPose {
    pose_of("cup", orientation, TOWARD_CAMERA)
}

fn poses(poses: &[ObjectPose]) -> Vec<LogItem> {
    pose_items(ROOT, poses, &STYLE)
}

fn axis_vectors(items: &[LogItem]) -> Vec<[f32; 3]> {
    let (origins, vectors, _, _) = arrows3d(item(items, &format!("{POSE_BASE}/pose")));
    assert_vec3_eq(origins, &[[1.0, 2.0, 3.0]; 3]);
    vectors.to_vec()
}

fn normal_arrow(items: &[LogItem]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let (origins, vectors, _, _) = arrows3d(item(items, &format!("{POSE_BASE}/pose/normal")));
    (origins.to_vec(), vectors.to_vec())
}

#[test]
fn pose_yields_axes_then_normal_under_its_prompt() {
    let items = poses(&[pose(IDENTITY)]);
    assert_eq!(
        paths(&items),
        vec![
            "scene/prompts/cup/objects/5/pose",
            "scene/prompts/cup/objects/5/pose/normal"
        ]
    );
}

#[test]
fn empty_prompt_pose_goes_under_unnamed_prompt() {
    let items = poses(&[pose_of("", IDENTITY, TOWARD_CAMERA)]);
    assert_eq!(
        paths(&items),
        vec![
            "scene/unnamed_prompt/objects/5/pose",
            "scene/unnamed_prompt/objects/5/pose/normal"
        ]
    );
}

#[test]
fn pose_prompt_name_uses_rerun_single_part_escaping() {
    let items = poses(&[pose_of("a/b", IDENTITY, TOWARD_CAMERA)]);
    assert_eq!(items[0].path, r"scene/prompts/a\/b/objects/5/pose");
    assert_eq!(
        rerun_parts(&items[1].path),
        ["scene", "prompts", "a/b", "objects", "5", "pose", "normal"]
    );
}

#[test]
fn identity_pose_yields_axes_along_unit_vectors() {
    let items = poses(&[pose(IDENTITY)]);
    assert_vec3_eq(
        &axis_vectors(&items),
        &[[0.2, 0.0, 0.0], [0.0, 0.2, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn pose_axes_have_xyz_labels_and_rgb_colours() {
    let items = poses(&[pose(IDENTITY)]);
    let (_, _, labels, colors) = arrows3d(item(&items, &format!("{POSE_BASE}/pose")));
    assert_eq!(labels, &["x".to_string(), "y".to_string(), "z".to_string()]);
    assert_eq!(colors, &[RED, GREEN, BLUE]);
}

#[test]
fn rotation_90_about_z_maps_x_to_y_and_y_to_minus_x() {
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let items = poses(&[pose([0.0, 0.0, h, h])]);
    assert_vec3_eq(
        &axis_vectors(&items),
        &[[0.0, 0.2, 0.0], [-0.2, 0.0, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn non_unit_quaternion_is_normalised() {
    let items = poses(&[pose([0.0, 0.0, 2.0, 2.0])]);
    assert_vec3_eq(
        &axis_vectors(&items),
        &[[0.0, 0.2, 0.0], [-0.2, 0.0, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn huge_quaternion_components_do_not_overflow() {
    let items = poses(&[pose([0.0, 0.0, 1e200, 1e200])]);
    assert_vec3_eq(
        &axis_vectors(&items),
        &[[0.0, 0.2, 0.0], [-0.2, 0.0, 0.0], [0.0, 0.0, 0.2]],
    );
}

#[test]
fn normal_arrow_starts_at_position_with_axis_length() {
    let items = poses(&[pose(IDENTITY)]);
    let (origins, vectors) = normal_arrow(&items);
    assert_vec3_eq(&origins, &[[1.0, 2.0, 3.0]]);
    assert_vec3_eq(&vectors, &[[0.0, 0.0, -0.2]]);
}

#[test]
fn non_unit_normal_is_normalised() {
    let cases = [
        ([0.0, 0.0, -2.0], [0.0, 0.0, -0.2]),
        ([3.0, 4.0, 0.0], [0.12, 0.16, 0.0]),
        ([0.0, 1e200, 0.0], [0.0, 0.2, 0.0]),
    ];
    for (normal, expected) in cases {
        let items = poses(&[pose_of("cup", IDENTITY, normal)]);
        let (_, vectors) = normal_arrow(&items);
        assert_vec3_eq(&vectors, &[expected]);
    }
}

#[test]
fn zero_or_non_finite_normal_keeps_only_the_axes() {
    for normal in [
        [0.0, 0.0, 0.0],
        [f64::NAN, 0.0, -1.0],
        [0.0, f64::INFINITY, 0.0],
        [0.0, 0.0, f64::NEG_INFINITY],
    ] {
        let items = poses(&[pose_of("cup", IDENTITY, normal)]);
        assert_eq!(
            paths(&items),
            vec![format!("{POSE_BASE}/pose")],
            "normal {normal:?}"
        );
    }
}

#[test]
fn zero_or_non_finite_quaternion_keeps_only_the_normal() {
    for q in [
        [0.0, 0.0, 0.0, 0.0],
        [f64::NAN, 0.0, 0.0, 1.0],
        [0.0, 0.0, f64::INFINITY, 1.0],
    ] {
        let items = poses(&[pose(q)]);
        assert_eq!(
            paths(&items),
            vec![format!("{POSE_BASE}/pose/normal")],
            "quaternion {q:?}"
        );
    }
}

#[test]
fn invalid_quaternion_and_normal_yield_no_items() {
    assert!(poses(&[pose_of("cup", [0.0; 4], [0.0; 3])]).is_empty());
}

#[test]
fn non_finite_pose_position_yields_no_items() {
    for position in [
        [f64::NAN, 0.0, 1.0],
        [0.0, f64::NEG_INFINITY, 1.0],
        [1e300, 0.0, 1.0],
    ] {
        let p = ObjectPose {
            position,
            ..pose(IDENTITY)
        };
        assert!(poses(&[p]).is_empty(), "position {position:?}");
    }
}

#[test]
fn multiple_poses_follow_input_order() {
    let list = [
        ObjectPose {
            instance_id: 3,
            ..pose(IDENTITY)
        },
        ObjectPose {
            instance_id: 8,
            ..pose_of("cup", [0.0; 4], [0.0; 3])
        },
        ObjectPose {
            instance_id: 1,
            ..pose_of("bowl", IDENTITY, [0.0; 3])
        },
    ];
    assert_eq!(
        paths(&poses(&list)),
        vec![
            "scene/prompts/cup/objects/3/pose",
            "scene/prompts/cup/objects/3/pose/normal",
            "scene/prompts/bowl/objects/1/pose",
        ]
    );
}

#[test]
fn pose_root_is_chosen_by_caller_and_empty_slice_is_empty() {
    assert_eq!(
        paths(&pose_items("a", &[pose(IDENTITY)], &STYLE)),
        vec![
            "a/prompts/cup/objects/5/pose",
            "a/prompts/cup/objects/5/pose/normal"
        ]
    );
    assert!(poses(&[]).is_empty());
}
