//! Known-answer tests for `pose_comparison_items` (API contract: "Cycle 6: PoseComparison" [暫定]).
//! Sign d = actual − target, metres. Floats compared with tolerance 1e-5.

use visualizer_core::scene::{pose_comparison_items, LogItem, Primitive, Rgba};
use visualizer_core::style::Style3D;
use visualizer_core::{ObjectPose, PoseComparison};

const ROOT: &str = "scene";
const TOL: f32 = 1e-5;
const STYLE: Style3D = Style3D {
    plane_half_size: 0.5,
    axis_length: 0.2,
};
const L: f32 = 0.2;
const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
const H: f64 = std::f64::consts::FRAC_1_SQRT_2;
const ROT_Z_90: [f64; 4] = [0.0, 0.0, H, H];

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

/// Borrowed (strips, labels, colors) of a LineStrips3D item.
type StripsView<'a> = (&'a [Vec<[f32; 3]>], &'a [String], &'a [Rgba]);

/// (strips, labels, colors) of a LineStrips3D item.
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

fn text(item: &LogItem) -> &str {
    match &item.primitive {
        Primitive::TextDocument { text } => text.as_str(),
        other => panic!("expected TextDocument at {}, got {other:?}", item.path),
    }
}

fn pose(id: u32, position: [f64; 3], orientation: [f64; 4]) -> ObjectPose {
    ObjectPose {
        request_id: "req-1".to_string(),
        prompt_name: "cup".to_string(),
        instance_id: id,
        position,
        orientation,
        normal: [0.0, 0.0, -1.0],
    }
}

/// target (0,0,1) identity; actual (0.03,-0.04,1) rotated 90° about z; dx .03, dy -.04, dz 0, distance .05.
fn known(id: u32) -> PoseComparison {
    PoseComparison {
        request_id: "req-1".to_string(),
        id,
        target: pose(id, [0.0, 0.0, 1.0], IDENTITY),
        actual: pose(id, [0.03, -0.04, 1.0], ROT_Z_90),
        dx: 0.03,
        dy: -0.04,
        dz: 0.0,
        distance: 0.05,
    }
}

// ---------- tests ----------

#[test]
fn comparison_yields_target_actual_offset_summary_in_order() {
    let items = pose_comparison_items(ROOT, &[known(7)], &STYLE);
    assert_eq!(
        paths(&items),
        vec![
            "scene/pose_comparisons/7/target",
            "scene/pose_comparisons/7/actual",
            "scene/pose_comparisons/7/offset",
            "scene/pose_comparisons/7/summary",
        ]
    );
}

#[test]
fn target_axes_are_at_target_with_half_transparent_colours() {
    let items = pose_comparison_items(ROOT, &[known(7)], &STYLE);
    let (origins, vectors, labels, colors) =
        arrows3d(item(&items, "scene/pose_comparisons/7/target"));
    assert_vec3_eq(origins, &[[0.0, 0.0, 1.0]; 3]);
    assert_vec3_eq(vectors, &[[L, 0.0, 0.0], [0.0, L, 0.0], [0.0, 0.0, L]]);
    assert_eq!(labels, &["x".to_string(), "y".to_string(), "z".to_string()]);
    assert_eq!(
        colors,
        &[[255, 0, 0, 128], [0, 255, 0, 128], [0, 0, 255, 128]]
    );
}

#[test]
fn actual_axes_are_at_actual_rotated_with_opaque_colours() {
    let items = pose_comparison_items(ROOT, &[known(7)], &STYLE);
    let (origins, vectors, labels, colors) =
        arrows3d(item(&items, "scene/pose_comparisons/7/actual"));
    assert_vec3_eq(origins, &[[0.03, -0.04, 1.0]; 3]);
    assert_vec3_eq(vectors, &[[0.0, L, 0.0], [-L, 0.0, 0.0], [0.0, 0.0, L]]);
    assert_eq!(labels, &["x".to_string(), "y".to_string(), "z".to_string()]);
    assert_eq!(
        colors,
        &[[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]
    );
}

#[test]
fn offset_is_one_yellow_strip_from_target_to_actual_labelled_with_distance() {
    let items = pose_comparison_items(ROOT, &[known(7)], &STYLE);
    let (strips, labels, colors) = strips3d(item(&items, "scene/pose_comparisons/7/offset"));
    assert_eq!(strips.len(), 1);
    assert_vec3_eq(&strips[0], &[[0.0, 0.0, 1.0], [0.03, -0.04, 1.0]]);
    assert_eq!(labels, &["0.050 m".to_string()]);
    assert_eq!(colors, &[[255, 255, 0, 255]]);
}

#[test]
fn summary_lists_dx_dy_dz_distance_with_three_decimals() {
    let items = pose_comparison_items(ROOT, &[known(7)], &STYLE);
    assert_eq!(
        text(item(&items, "scene/pose_comparisons/7/summary")),
        "dx: 0.030 m\ndy: -0.040 m\ndz: 0.000 m\ndistance: 0.050 m"
    );
}

#[test]
fn non_finite_distance_is_shown_as_question_mark() {
    let c = PoseComparison {
        distance: f64::NAN,
        ..known(7)
    };
    let items = pose_comparison_items(ROOT, &[c], &STYLE);
    let (_, labels, _) = strips3d(item(&items, "scene/pose_comparisons/7/offset"));
    assert_eq!(labels, &["? m".to_string()]);
    assert_eq!(
        text(item(&items, "scene/pose_comparisons/7/summary")),
        "dx: 0.030 m\ndy: -0.040 m\ndz: 0.000 m\ndistance: ? m"
    );
}

#[test]
fn non_finite_deltas_are_shown_as_question_mark() {
    let c = PoseComparison {
        dx: f64::INFINITY,
        dy: f64::NEG_INFINITY,
        dz: f64::NAN,
        ..known(7)
    };
    let items = pose_comparison_items(ROOT, &[c], &STYLE);
    assert_eq!(
        text(item(&items, "scene/pose_comparisons/7/summary")),
        "dx: ? m\ndy: ? m\ndz: ? m\ndistance: 0.050 m"
    );
}

#[test]
fn invalid_target_quaternion_omits_only_target_axes() {
    for q in [[0.0; 4], [f64::NAN, 0.0, 0.0, 1.0]] {
        let mut c = known(7);
        c.target.orientation = q;
        let items = pose_comparison_items(ROOT, &[c], &STYLE);
        assert_eq!(
            paths(&items),
            vec![
                "scene/pose_comparisons/7/actual",
                "scene/pose_comparisons/7/offset",
                "scene/pose_comparisons/7/summary"
            ],
            "target quaternion {q:?}"
        );
    }
}

#[test]
fn invalid_actual_quaternion_omits_only_actual_axes() {
    for q in [[0.0; 4], [0.0, f64::INFINITY, 0.0, 1.0]] {
        let mut c = known(7);
        c.actual.orientation = q;
        let items = pose_comparison_items(ROOT, &[c], &STYLE);
        assert_eq!(
            paths(&items),
            vec![
                "scene/pose_comparisons/7/target",
                "scene/pose_comparisons/7/offset",
                "scene/pose_comparisons/7/summary"
            ],
            "actual quaternion {q:?}"
        );
    }
}

#[test]
fn multiple_comparisons_follow_input_order() {
    let mut second = known(2);
    second.actual.orientation = [0.0; 4];
    let items = pose_comparison_items(ROOT, &[known(9), second], &STYLE);
    assert_eq!(
        paths(&items),
        vec![
            "scene/pose_comparisons/9/target",
            "scene/pose_comparisons/9/actual",
            "scene/pose_comparisons/9/offset",
            "scene/pose_comparisons/9/summary",
            "scene/pose_comparisons/2/target",
            "scene/pose_comparisons/2/offset",
            "scene/pose_comparisons/2/summary",
        ]
    );
}

#[test]
fn root_is_chosen_by_caller() {
    let items = pose_comparison_items("x", &[known(1)], &STYLE);
    assert_eq!(items[0].path, "x/pose_comparisons/1/target");
}

#[test]
fn empty_slice_yields_empty_vec() {
    assert!(pose_comparison_items(ROOT, &[], &STYLE).is_empty());
}

// --- Cycle 8 robustness rules [暫定] ---

#[test]
fn non_finite_target_position_omits_target_axes_and_offset() {
    for position in [[f64::NAN, 0.0, 1.0], [0.0, 0.0, 1e300]] {
        let mut c = known(7);
        c.target.position = position;
        let items = pose_comparison_items(ROOT, &[c], &STYLE);
        assert_eq!(
            paths(&items),
            vec![
                "scene/pose_comparisons/7/actual",
                "scene/pose_comparisons/7/summary"
            ],
            "target position {position:?}"
        );
    }
}

#[test]
fn non_finite_actual_position_omits_actual_axes_and_offset() {
    let mut c = known(7);
    c.actual.position = [0.03, f64::INFINITY, 1.0];
    c.dy = f64::INFINITY;
    c.distance = f64::INFINITY;
    let items = pose_comparison_items(ROOT, &[c], &STYLE);
    assert_eq!(
        paths(&items),
        vec![
            "scene/pose_comparisons/7/target",
            "scene/pose_comparisons/7/summary"
        ]
    );
    assert_eq!(
        text(item(&items, "scene/pose_comparisons/7/summary")),
        "dx: 0.030 m\ndy: ? m\ndz: 0.000 m\ndistance: ? m"
    );
}

#[test]
fn values_rounding_to_zero_print_without_minus_sign() {
    let c = PoseComparison {
        dx: -0.00001,
        dy: -0.0004,
        dz: -0.00001,
        distance: -0.00001,
        ..known(7)
    };
    let items = pose_comparison_items(ROOT, &[c], &STYLE);
    assert_eq!(
        text(item(&items, "scene/pose_comparisons/7/summary")),
        "dx: 0.000 m\ndy: 0.000 m\ndz: 0.000 m\ndistance: 0.000 m"
    );
    let (_, labels, _) = strips3d(item(&items, "scene/pose_comparisons/7/offset"));
    assert_eq!(labels, &["0.000 m".to_string()]);
}

#[test]
fn huge_quaternion_components_do_not_overflow() {
    let mut c = known(7);
    c.actual.orientation = [0.0, 0.0, 1e200, 1e200];
    let items = pose_comparison_items(ROOT, &[c], &STYLE);
    let (_, vectors, _, _) = arrows3d(item(&items, "scene/pose_comparisons/7/actual"));
    assert_vec3_eq(vectors, &[[0.0, L, 0.0], [-L, 0.0, 0.0], [0.0, 0.0, L]]);
}
