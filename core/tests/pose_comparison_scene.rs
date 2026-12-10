//! Known-answer tests for `pose_comparison_items` (API contract: "Cycle 6: PoseComparison" [暫定]).
//! Sign d = actual − target, metres. Floats compared with tolerance 1e-5.

use std::collections::BTreeSet;

use visualizer_core::scene::{pose_comparison_items, LogItem, Primitive, Rgba};
use visualizer_core::style::{object_color, Style3D};
use visualizer_core::{ObjectPose, PoseComparison};

const ROOT: &str = "scene";
const TOL: f32 = 1e-5;
const STYLE: Style3D = Style3D {
    plane_half_size: 0.5,
    axis_length: 0.2,
};
const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
const BASE: &str = "scene/prompts/cup/pose_comparisons/7";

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

fn points3d(item: &LogItem) -> (&[[f32; 3]], &[Rgba]) {
    match &item.primitive {
        Primitive::Points3D {
            positions, colors, ..
        } => (positions.as_slice(), colors.as_slice()),
        other => panic!("expected Points3D at {}, got {other:?}", item.path),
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

fn pose_of(
    request_id: &str,
    prompt_name: &str,
    instance_id: u32,
    position: [f64; 3],
) -> ObjectPose {
    ObjectPose {
        request_id: request_id.to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id,
        position,
        orientation: IDENTITY,
        normal: [0.0, 0.0, -1.0],
    }
}

fn measured() -> ObjectPose {
    pose_of("req-1", "cup", 7, [0.03, -0.04, 1.0])
}

fn comparison_of(prompt_name: &str, instance_id: u32) -> PoseComparison {
    PoseComparison {
        request_id: "req-1".to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id,
        dx: 0.03,
        dy: -0.04,
        dz: 0.0,
        distance: 0.05,
    }
}

fn known() -> PoseComparison {
    comparison_of("cup", 7)
}

fn items_for(comparisons: &[PoseComparison], poses: &[ObjectPose]) -> Vec<LogItem> {
    pose_comparison_items(ROOT, comparisons, poses, &STYLE)
}

fn summary_of(items: &[LogItem]) -> &str {
    text(item(items, &format!("{BASE}/summary")))
}

const KNOWN_SUMMARY: &str = "dx: 0.030 m\ndy: -0.040 m\ndz: 0.000 m\ndistance: 0.050 m";

fn rerun_parts(path: &str) -> Vec<String> {
    rerun::EntityPath::from(path)
        .iter()
        .map(|part| part.unescaped_str().to_string())
        .collect()
}

#[test]
fn matching_pose_yields_target_actual_offset_summary_in_order() {
    let items = items_for(&[known()], &[measured()]);
    assert_eq!(
        paths(&items),
        vec![
            "scene/prompts/cup/pose_comparisons/7/target",
            "scene/prompts/cup/pose_comparisons/7/actual",
            "scene/prompts/cup/pose_comparisons/7/offset",
            "scene/prompts/cup/pose_comparisons/7/summary",
        ]
    );
}

#[test]
fn actual_is_the_measured_position() {
    let items = items_for(&[known()], &[measured()]);
    let (positions, _) = points3d(item(&items, &format!("{BASE}/actual")));
    assert_vec3_eq(positions, &[[0.03, -0.04, 1.0]]);
}

#[test]
fn target_is_measured_minus_delta() {
    let items = items_for(&[known()], &[measured()]);
    let (positions, _) = points3d(item(&items, &format!("{BASE}/target")));
    assert_vec3_eq(positions, &[[0.0, 0.0, 1.0]]);
}

#[test]
fn target_uses_every_delta_component() {
    let c = PoseComparison {
        dx: 0.1,
        dy: -0.2,
        dz: 0.3,
        distance: 0.374,
        ..known()
    };
    let items = items_for(&[c], &[pose_of("req-1", "cup", 7, [1.0, 2.0, 3.0])]);
    let (positions, _) = points3d(item(&items, &format!("{BASE}/target")));
    assert_vec3_eq(positions, &[[0.9, 2.2, 2.7]]);
}

#[test]
fn actual_has_the_object_colour_and_target_the_same_colour_half_transparent() {
    let items = items_for(&[known()], &[measured()]);
    let [r, g, b, _] = object_color("cup", 7);
    let (_, actual) = points3d(item(&items, &format!("{BASE}/actual")));
    assert_eq!(actual, &[[r, g, b, 255]]);
    let (_, target) = points3d(item(&items, &format!("{BASE}/target")));
    assert_eq!(target, &[[r, g, b, 128]]);
}

#[test]
fn offset_is_one_yellow_strip_from_target_to_actual_labelled_with_distance() {
    let items = items_for(&[known()], &[measured()]);
    let (strips, labels, colors) = strips3d(item(&items, &format!("{BASE}/offset")));
    assert_eq!(strips.len(), 1);
    assert_vec3_eq(&strips[0], &[[0.0, 0.0, 1.0], [0.03, -0.04, 1.0]]);
    assert_eq!(labels, &["0.050 m".to_string()]);
    assert_eq!(colors, &[[255, 255, 0, 255]]);
}

#[test]
fn summary_lists_dx_dy_dz_distance_with_three_decimals() {
    let items = items_for(&[known()], &[measured()]);
    assert_eq!(summary_of(&items), KNOWN_SUMMARY);
}

#[test]
fn no_pose_at_all_yields_only_summary() {
    let items = items_for(&[known()], &[]);
    assert_eq!(paths(&items), vec![format!("{BASE}/summary")]);
    assert_eq!(text(&items[0]), KNOWN_SUMMARY);
}

#[test]
fn pose_must_match_request_prompt_and_instance() {
    let others = [
        pose_of("req-2", "cup", 7, [0.03, -0.04, 1.0]),
        pose_of("req-1", "bowl", 7, [0.03, -0.04, 1.0]),
        pose_of("req-1", "cup", 8, [0.03, -0.04, 1.0]),
        pose_of("req-1", "", 7, [0.03, -0.04, 1.0]),
        pose_of("req-1", "Cup", 7, [0.03, -0.04, 1.0]),
    ];
    for other in others {
        let items = items_for(&[known()], std::slice::from_ref(&other));
        assert_eq!(
            paths(&items),
            vec![format!("{BASE}/summary")],
            "pose {} {:?} {}",
            other.request_id,
            other.prompt_name,
            other.instance_id
        );
    }
}

#[test]
fn matching_pose_is_found_among_others() {
    let poses = [
        pose_of("req-1", "bowl", 7, [9.0, 9.0, 9.0]),
        pose_of("req-2", "cup", 7, [8.0, 8.0, 8.0]),
        measured(),
        pose_of("req-1", "cup", 3, [7.0, 7.0, 7.0]),
    ];
    let items = items_for(&[known()], &poses);
    let (positions, _) = points3d(item(&items, &format!("{BASE}/actual")));
    assert_vec3_eq(positions, &[[0.03, -0.04, 1.0]]);
}

#[test]
fn first_matching_pose_wins() {
    let poses = [measured(), pose_of("req-1", "cup", 7, [5.0, 5.0, 5.0])];
    let items = items_for(&[known()], &poses);
    let (positions, _) = points3d(item(&items, &format!("{BASE}/actual")));
    assert_vec3_eq(positions, &[[0.03, -0.04, 1.0]]);
}

#[test]
fn non_finite_delta_yields_only_summary_with_question_marks() {
    let cases = [
        (
            PoseComparison {
                dx: f64::NAN,
                ..known()
            },
            "dx: ? m\ndy: -0.040 m\ndz: 0.000 m\ndistance: 0.050 m",
        ),
        (
            PoseComparison {
                dy: f64::INFINITY,
                ..known()
            },
            "dx: 0.030 m\ndy: ? m\ndz: 0.000 m\ndistance: 0.050 m",
        ),
        (
            PoseComparison {
                dz: f64::NEG_INFINITY,
                ..known()
            },
            "dx: 0.030 m\ndy: -0.040 m\ndz: ? m\ndistance: 0.050 m",
        ),
    ];
    for (c, expected) in cases {
        let items = items_for(&[c], &[measured()]);
        assert_eq!(paths(&items), vec![format!("{BASE}/summary")]);
        assert_eq!(text(&items[0]), expected);
    }
}

#[test]
fn non_finite_distance_still_draws_with_question_mark_label() {
    let c = PoseComparison {
        distance: f64::NAN,
        ..known()
    };
    let items = items_for(&[c], &[measured()]);
    assert_eq!(items.len(), 4);
    let (_, labels, _) = strips3d(item(&items, &format!("{BASE}/offset")));
    assert_eq!(labels, &["? m".to_string()]);
    assert_eq!(
        summary_of(&items),
        "dx: 0.030 m\ndy: -0.040 m\ndz: 0.000 m\ndistance: ? m"
    );
}

#[test]
fn non_finite_pose_position_yields_only_summary() {
    for position in [
        [f64::NAN, 0.0, 1.0],
        [0.0, f64::INFINITY, 1.0],
        [0.0, 0.0, 1e300],
    ] {
        let items = items_for(&[known()], &[pose_of("req-1", "cup", 7, position)]);
        assert_eq!(
            paths(&items),
            vec![format!("{BASE}/summary")],
            "position {position:?}"
        );
    }
}

#[test]
fn target_overflowing_f32_yields_only_summary() {
    let c = PoseComparison {
        dx: 1e300,
        ..known()
    };
    let items = items_for(&[c], &[measured()]);
    assert_eq!(paths(&items), vec![format!("{BASE}/summary")]);
}

#[test]
fn pose_orientation_does_not_matter() {
    let pose = ObjectPose {
        orientation: [0.0; 4],
        ..measured()
    };
    let items = items_for(&[known()], &[pose]);
    assert_eq!(items.len(), 4);
}

#[test]
fn values_rounding_to_zero_print_without_minus_sign() {
    let c = PoseComparison {
        dx: -0.00001,
        dy: -0.0004,
        dz: -0.00001,
        distance: -0.00001,
        ..known()
    };
    let items = items_for(&[c], &[measured()]);
    assert_eq!(
        summary_of(&items),
        "dx: 0.000 m\ndy: 0.000 m\ndz: 0.000 m\ndistance: 0.000 m"
    );
    let (_, labels, _) = strips3d(item(&items, &format!("{BASE}/offset")));
    assert_eq!(labels, &["0.000 m".to_string()]);
}

#[test]
fn empty_prompt_name_goes_under_unnamed_prompt() {
    let items = items_for(
        &[comparison_of("", 7)],
        &[pose_of("req-1", "", 7, [0.03, -0.04, 1.0])],
    );
    assert_eq!(
        paths(&items),
        vec![
            "scene/unnamed_prompt/pose_comparisons/7/target",
            "scene/unnamed_prompt/pose_comparisons/7/actual",
            "scene/unnamed_prompt/pose_comparisons/7/offset",
            "scene/unnamed_prompt/pose_comparisons/7/summary",
        ]
    );
}

#[test]
fn prompt_name_uses_rerun_single_part_escaping() {
    let cases = [
        ("red_cup", "red_cup"),
        ("杯子", "杯子"),
        ("_", "_"),
        ("unnamed_prompt", "unnamed_prompt"),
        ("a/b", r"a\/b"),
        ("red cup", r"red\ cup"),
    ];
    for (prompt, escaped) in cases {
        let items = items_for(&[comparison_of(prompt, 7)], &[]);
        assert_eq!(
            paths(&items),
            vec![format!(
                "scene/prompts/{escaped}/pose_comparisons/7/summary"
            )],
            "prompt {prompt:?}"
        );
        assert_eq!(
            rerun_parts(&items[0].path),
            [
                "scene",
                "prompts",
                prompt,
                "pose_comparisons",
                "7",
                "summary"
            ]
        );
    }
}

#[test]
fn same_id_under_different_prompts_never_shares_a_path() {
    let prompts = ["cup", "bowl", "", "_", "unnamed_prompt", "a/b", r"a\/b"];
    let comparisons: Vec<PoseComparison> = prompts.iter().map(|p| comparison_of(p, 7)).collect();
    let poses: Vec<ObjectPose> = prompts
        .iter()
        .map(|p| pose_of("req-1", p, 7, [0.03, -0.04, 1.0]))
        .collect();
    let items = items_for(&comparisons, &poses);
    assert_eq!(items.len(), 4 * prompts.len());
    let unique: BTreeSet<rerun::EntityPath> = items
        .iter()
        .map(|i| rerun::EntityPath::from(i.path.as_str()))
        .collect();
    assert_eq!(unique.len(), items.len());
}

#[test]
fn multiple_comparisons_follow_input_order() {
    let items = items_for(
        &[comparison_of("cup", 9), comparison_of("bowl", 2)],
        &[pose_of("req-1", "cup", 9, [0.0, 0.0, 1.0])],
    );
    assert_eq!(
        paths(&items),
        vec![
            "scene/prompts/cup/pose_comparisons/9/target",
            "scene/prompts/cup/pose_comparisons/9/actual",
            "scene/prompts/cup/pose_comparisons/9/offset",
            "scene/prompts/cup/pose_comparisons/9/summary",
            "scene/prompts/bowl/pose_comparisons/2/summary",
        ]
    );
}

#[test]
fn root_is_chosen_by_caller() {
    let items = pose_comparison_items("x", &[known()], &[measured()], &STYLE);
    assert_eq!(items[0].path, "x/prompts/cup/pose_comparisons/7/target");
}

#[test]
fn empty_slice_yields_empty_vec() {
    assert!(items_for(&[], &[measured()]).is_empty());
}
