//! Known-answer tests for `comparison_items` (API contract: "Cycle 4: MaskComparison" [暫定]).

use visualizer_core::scene::{comparison_items, LogItem, Primitive, Rgba};
use visualizer_core::{CentroidDelta, MaskComparison, Point2};

const ROOT: &str = "camera/image";

/// a = (10, 20), b = (13, 16): dx = 3, dy = -4, distance = 5 (sign = B − A, y down).
fn centroid_3_4_5() -> CentroidDelta {
    CentroidDelta {
        a: Point2 { x: 10.0, y: 20.0 },
        b: Point2 { x: 13.0, y: 16.0 },
        dx: 3.0,
        dy: -4.0,
        distance: 5.0,
    }
}

fn comparison(
    a_id: u32,
    b_id: u32,
    centroid: Option<CentroidDelta>,
    boundary_distance: Option<f64>,
    non_overlap_pixels: Option<u64>,
) -> MaskComparison {
    MaskComparison {
        request_id: "req-1".to_string(),
        a_id,
        b_id,
        centroid,
        boundary_distance,
        non_overlap_pixels,
    }
}

fn full(a_id: u32, b_id: u32) -> MaskComparison {
    comparison(a_id, b_id, Some(centroid_3_4_5()), Some(2.5), Some(42))
}

fn paths(items: &[LogItem]) -> Vec<&str> {
    items.iter().map(|i| i.path.as_str()).collect()
}

fn item<'a>(items: &'a [LogItem], path: &str) -> &'a LogItem {
    items
        .iter()
        .find(|i| i.path == path)
        .unwrap_or_else(|| panic!("no item {path}: {:?}", paths(items)))
}

/// (positions, labels, colors) of a Points2D item.
fn points(item: &LogItem) -> (&[[f32; 2]], &[String], &[Rgba]) {
    match &item.primitive {
        Primitive::Points2D {
            positions,
            labels,
            colors,
        } => (positions.as_slice(), labels.as_slice(), colors.as_slice()),
        other => panic!("expected Points2D at {}, got {other:?}", item.path),
    }
}

/// (strips, labels) of a LineStrips2D item.
fn strips(item: &LogItem) -> (&[Vec<[f32; 2]>], &[String]) {
    match &item.primitive {
        Primitive::LineStrips2D { strips, labels, .. } => (strips.as_slice(), labels.as_slice()),
        other => panic!("expected LineStrips2D at {}, got {other:?}", item.path),
    }
}

fn text(item: &LogItem) -> &str {
    match &item.primitive {
        Primitive::TextDocument { text } => text.as_str(),
        other => panic!("expected TextDocument at {}, got {other:?}", item.path),
    }
}

#[test]
fn comparison_with_centroid_yields_centroids_link_summary_in_order() {
    let items = comparison_items(ROOT, &[full(1, 2)]);
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/comparisons/1-2/centroids",
            "camera/image/comparisons/1-2/link",
            "camera/image/comparisons/1-2/summary",
        ]
    );
}

#[test]
fn centroids_are_two_exact_points_labelled_a_and_b() {
    let items = comparison_items(ROOT, &[full(1, 2)]);
    let (positions, labels, colors) =
        points(item(&items, "camera/image/comparisons/1-2/centroids"));
    assert_eq!(positions, &[[10.0, 20.0], [13.0, 16.0]]);
    assert_eq!(labels, &["A #1".to_string(), "B #2".to_string()]);
    assert_eq!(colors.len(), 2);
    assert_ne!(colors[0], colors[1], "A and B have distinct colours");
}

#[test]
fn centroid_colours_are_fixed_across_comparisons() {
    let items = comparison_items(ROOT, &[full(1, 2), full(7, 9)]);
    let (_, _, c1) = points(item(&items, "camera/image/comparisons/1-2/centroids"));
    let (_, _, c2) = points(item(&items, "camera/image/comparisons/7-9/centroids"));
    assert_eq!(c1, c2);
}

#[test]
fn link_is_one_strip_from_a_to_b_labelled_with_distance() {
    let items = comparison_items(ROOT, &[full(1, 2)]);
    let (s, labels) = strips(item(&items, "camera/image/comparisons/1-2/link"));
    assert_eq!(s, &[vec![[10.0, 20.0], [13.0, 16.0]]]);
    assert_eq!(labels, &["5.0 px".to_string()]);
}

#[test]
fn summary_lists_all_metrics_in_order() {
    let items = comparison_items(ROOT, &[full(1, 2)]);
    assert_eq!(
        text(item(&items, "camera/image/comparisons/1-2/summary")),
        "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px\nboundary_distance: 2.5 px\nnon_overlap_pixels: 42"
    );
}

#[test]
fn summary_omits_metrics_that_are_none() {
    let items = comparison_items(
        ROOT,
        &[comparison(1, 2, Some(centroid_3_4_5()), None, Some(42))],
    );
    assert_eq!(
        text(item(&items, "camera/image/comparisons/1-2/summary")),
        "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px\nnon_overlap_pixels: 42"
    );
}

#[test]
fn summary_rounds_to_one_decimal() {
    let c = CentroidDelta {
        dx: 1.26,
        dy: -0.06,
        distance: 1.2606,
        ..centroid_3_4_5()
    };
    let items = comparison_items(ROOT, &[comparison(1, 2, Some(c), Some(0.26), None)]);
    assert_eq!(
        text(item(&items, "camera/image/comparisons/1-2/summary")),
        "dx: 1.3 px\ndy: -0.1 px\ndistance: 1.3 px\nboundary_distance: 0.3 px"
    );
}

#[test]
fn centroid_none_yields_only_summary() {
    let items = comparison_items(ROOT, &[comparison(3, 4, None, Some(2.5), Some(0))]);
    assert_eq!(paths(&items), vec!["camera/image/comparisons/3-4/summary"]);
    assert_eq!(
        text(&items[0]),
        "boundary_distance: 2.5 px\nnon_overlap_pixels: 0"
    );
}

#[test]
fn no_metrics_yields_no_items() {
    // Cycle 8 rule 4: all three metrics None -> no summary item (no empty TextDocument).
    assert!(comparison_items(ROOT, &[comparison(3, 4, None, None, None)]).is_empty());
}

#[test]
fn non_finite_metrics_are_shown_as_question_mark() {
    let c = CentroidDelta {
        dx: f64::NAN,
        dy: f64::NEG_INFINITY,
        distance: f64::INFINITY,
        ..centroid_3_4_5()
    };
    let items = comparison_items(ROOT, &[comparison(1, 2, Some(c), Some(f64::NAN), None)]);
    assert_eq!(
        text(item(&items, "camera/image/comparisons/1-2/summary")),
        "dx: ? px\ndy: ? px\ndistance: ? px\nboundary_distance: ? px"
    );
    let (_, labels) = strips(item(&items, "camera/image/comparisons/1-2/link"));
    assert_eq!(labels, &["? px".to_string()]);
}

#[test]
fn multiple_comparisons_follow_input_order() {
    let items = comparison_items(
        ROOT,
        &[
            full(5, 6),
            comparison(1, 2, None, None, Some(3)),
            full(3, 4),
        ],
    );
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/comparisons/5-6/centroids",
            "camera/image/comparisons/5-6/link",
            "camera/image/comparisons/5-6/summary",
            "camera/image/comparisons/1-2/summary",
            "camera/image/comparisons/3-4/centroids",
            "camera/image/comparisons/3-4/link",
            "camera/image/comparisons/3-4/summary",
        ]
    );
}

#[test]
fn root_is_chosen_by_caller() {
    let items = comparison_items("cmp", &[comparison(1, 2, None, None, Some(1))]);
    assert_eq!(paths(&items), vec!["cmp/comparisons/1-2/summary"]);
}

#[test]
fn empty_slice_yields_empty_vec() {
    assert!(comparison_items(ROOT, &[]).is_empty());
}

// --- Cycle 8 robustness rules [暫定] ---

#[test]
fn all_none_comparison_is_skipped_between_others() {
    let items = comparison_items(
        ROOT,
        &[
            comparison(1, 2, None, None, Some(1)),
            comparison(3, 4, None, None, None),
            comparison(5, 6, None, Some(1.0), None),
        ],
    );
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/comparisons/1-2/summary",
            "camera/image/comparisons/5-6/summary"
        ]
    );
}

#[test]
fn non_finite_centroid_point_omits_centroids_and_link_but_keeps_summary() {
    let cases = [
        CentroidDelta {
            a: Point2 {
                x: f64::NAN,
                y: 20.0,
            },
            ..centroid_3_4_5()
        },
        CentroidDelta {
            b: Point2 {
                x: 13.0,
                y: f64::INFINITY,
            },
            ..centroid_3_4_5()
        },
        // f64 -> f32 overflow counts as non-finite.
        CentroidDelta {
            b: Point2 { x: 1e300, y: 16.0 },
            ..centroid_3_4_5()
        },
    ];
    for c in cases {
        let items = comparison_items(ROOT, &[comparison(1, 2, Some(c.clone()), None, None)]);
        assert_eq!(
            paths(&items),
            vec!["camera/image/comparisons/1-2/summary"],
            "centroid {c:?}"
        );
        assert_eq!(text(&items[0]), "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px");
    }
}

#[test]
fn values_rounding_to_zero_print_without_minus_sign() {
    let c = CentroidDelta {
        dx: -0.00001,
        dy: -0.04,
        distance: 0.0,
        ..centroid_3_4_5()
    };
    let items = comparison_items(ROOT, &[comparison(1, 2, Some(c), Some(-0.00001), None)]);
    assert_eq!(
        text(item(&items, "camera/image/comparisons/1-2/summary")),
        "dx: 0.0 px\ndy: 0.0 px\ndistance: 0.0 px\nboundary_distance: 0.0 px"
    );
    let c = CentroidDelta {
        distance: -0.00001,
        ..centroid_3_4_5()
    };
    let items = comparison_items(ROOT, &[comparison(1, 2, Some(c), None, None)]);
    let (_, labels) = strips(item(&items, "camera/image/comparisons/1-2/link"));
    assert_eq!(labels, &["0.0 px".to_string()]);
}
