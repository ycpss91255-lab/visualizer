//! Known-answer tests for `comparison_items` (API contract: "Cycles 14–17", Cycle 15:
//! MaskComparison aligned to vision_interfaces v0.1.0; not computed = f64 NaN / negative i64).

use std::collections::BTreeSet;

use visualizer_core::scene::{comparison_items, LogItem, Primitive, Rgba};
use visualizer_core::style::object_color;
use visualizer_core::MaskComparison;

const ROOT: &str = "camera/image";
const BASE: &str = "camera/image/comparisons/prompt-cup/1/prompt-bowl/2";

/// A = "cup" #1 at (10, 20), B = "bowl" #2 at (13, 16): dx = 3, dy = −4, distance = 5 (B − A, y down).
/// Areas consistent with the message: non_overlap = a + b − 2 × overlap = 30 + 26 − 14 = 42.
fn full() -> MaskComparison {
    MaskComparison {
        request_id: "req-1".to_string(),
        prompt_name_a: "cup".to_string(),
        instance_id_a: 1,
        prompt_name_b: "bowl".to_string(),
        instance_id_b: 2,
        centroid_a: [10.0, 20.0],
        centroid_b: [13.0, 16.0],
        centroid_dx: 3.0,
        centroid_dy: -4.0,
        centroid_distance: 5.0,
        boundary_hausdorff: 2.5,
        boundary_gap: 1.0,
        non_overlap_pixels: 42,
        overlap_pixels: 7,
        a_pixels: 30,
        b_pixels: 26,
    }
}

/// Centroid measurement switched off (vision_interfaces: x, y NaN; dx, dy, distance NaN).
fn without_centroid(c: MaskComparison) -> MaskComparison {
    MaskComparison {
        centroid_a: [f64::NAN, f64::NAN],
        centroid_b: [f64::NAN, f64::NAN],
        centroid_dx: f64::NAN,
        centroid_dy: f64::NAN,
        centroid_distance: f64::NAN,
        ..c
    }
}

/// Boundary measurement switched off.
fn without_boundary(c: MaskComparison) -> MaskComparison {
    MaskComparison {
        boundary_hausdorff: f64::NAN,
        boundary_gap: f64::NAN,
        ..c
    }
}

/// Overlap measurement switched off (or A, B of different size).
fn without_overlap(c: MaskComparison) -> MaskComparison {
    MaskComparison {
        non_overlap_pixels: -1,
        overlap_pixels: -1,
        ..c
    }
}

fn nothing_computed() -> MaskComparison {
    MaskComparison {
        a_pixels: -1,
        b_pixels: -1,
        ..without_overlap(without_boundary(without_centroid(full())))
    }
}

fn pair(pa: &str, a: u32, pb: &str, b: u32) -> MaskComparison {
    MaskComparison {
        prompt_name_a: pa.to_string(),
        instance_id_a: a,
        prompt_name_b: pb.to_string(),
        instance_id_b: b,
        ..full()
    }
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

/// Summary text of the only comparison in `c`.
fn summary_of(c: MaskComparison) -> String {
    let items = comparison_items(ROOT, &[c]);
    text(item(&items, &format!("{BASE}/summary"))).to_string()
}

const FULL_SUMMARY: &str =
    "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px\nhausdorff: 2.5 px\ngap: 1.0 px\n\
non_overlap: 42\noverlap: 7\na_pixels: 30\nb_pixels: 26";

// ---------- paths ----------

fn rerun_parts(path: &str) -> Vec<String> {
    rerun::EntityPath::from(path)
        .iter()
        .map(|part| part.unescaped_str().to_string())
        .collect()
}

fn summary_path(pa: &str, a: u32, pb: &str, b: u32) -> String {
    comparison_items(ROOT, &[pair(pa, a, pb, b)])
        .last()
        .unwrap()
        .path
        .clone()
}

#[test]
fn full_comparison_yields_centroids_link_summary_under_both_prompts() {
    let items = comparison_items(ROOT, &[full()]);
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/comparisons/prompt-cup/1/prompt-bowl/2/centroids",
            "camera/image/comparisons/prompt-cup/1/prompt-bowl/2/link",
            "camera/image/comparisons/prompt-cup/1/prompt-bowl/2/summary",
        ]
    );
}

#[test]
fn prompt_segments_use_prefix_and_rerun_single_part_escaping() {
    let cases = [
        (
            ("red_cup", 0, "x-1", 9),
            "camera/image/comparisons/prompt-red_cup/0/prompt-x-1/9/summary",
        ),
        (
            ("a/b", 1, "red cup", 2),
            r"camera/image/comparisons/prompt-a\/b/1/prompt-red\ cup/2/summary",
        ),
        (
            ("instances", 3, "50%", 4),
            r"camera/image/comparisons/prompt-instances/3/prompt-50\%/4/summary",
        ),
        (
            ("杯子", 5, "_", 6),
            "camera/image/comparisons/prompt-杯子/5/prompt-_/6/summary",
        ),
    ];
    for ((pa, a, pb, b), expected) in cases {
        assert_eq!(
            summary_path(pa, a, pb, b),
            expected,
            "pair {pa:?} {a} {pb:?} {b}"
        );
    }
}

#[test]
fn empty_prompt_names_become_unnamed_prompt_segments() {
    assert_eq!(
        summary_path("", 1, "bowl", 2),
        "camera/image/comparisons/unnamed_prompt/1/prompt-bowl/2/summary"
    );
    assert_eq!(
        summary_path("cup", 1, "", 2),
        "camera/image/comparisons/prompt-cup/1/unnamed_prompt/2/summary"
    );
    assert_eq!(
        summary_path("", 3, "", 4),
        "camera/image/comparisons/unnamed_prompt/3/unnamed_prompt/4/summary"
    );
}

#[test]
fn prompt_named_unnamed_prompt_does_not_collide_with_empty_name() {
    assert_eq!(
        summary_path("unnamed_prompt", 1, "", 2),
        "camera/image/comparisons/prompt-unnamed_prompt/1/unnamed_prompt/2/summary"
    );
    assert_ne!(
        rerun::EntityPath::from(summary_path("unnamed_prompt", 1, "x", 2).as_str()),
        rerun::EntityPath::from(summary_path("", 1, "x", 2).as_str())
    );
}

#[test]
fn rerun_reads_each_prompt_back_as_exactly_one_part() {
    let names = [
        "cup",
        "a/b",
        "x/comparisons/1/2",
        "red cup",
        "50%",
        "a\\",
        "\\",
        "杯子",
        "_",
    ];
    for pa in names {
        for pb in ["bowl", "", "a/b"] {
            let parts = rerun_parts(&summary_path(pa, 1, pb, 2));
            let sb = if pb.is_empty() {
                "unnamed_prompt".to_string()
            } else {
                format!("prompt-{pb}")
            };
            assert_eq!(
                parts,
                [
                    "camera".to_string(),
                    "image".to_string(),
                    "comparisons".to_string(),
                    format!("prompt-{pa}"),
                    "1".to_string(),
                    sb,
                    "2".to_string(),
                    "summary".to_string()
                ],
                "pair {pa:?} {pb:?}"
            );
        }
    }
}

#[test]
fn different_pairs_never_share_a_rerun_entity_path() {
    let pairs = [
        ("cup", 1, "bowl", 2),
        ("bowl", 2, "cup", 1),
        ("cup", 1, "cup", 2),
        ("bowl", 1, "bowl", 2),
        ("cup", 12, "bowl", 2),
        ("cup", 1, "2-bowl", 2),
        ("cup", 1, "bowl", 22),
        ("", 1, "", 2),
        ("_", 1, "_", 2),
        ("unnamed_prompt", 1, "unnamed_prompt", 2),
        ("", 1, "unnamed_prompt", 2),
        ("unnamed_prompt", 1, "", 2),
        ("prompt-", 1, "", 2),
        ("a/1-b", 2, "c", 3),
        ("a", 1, "b/2", 3),
        ("a/1/prompt-b", 2, "c", 3),
    ];
    let mut seen = BTreeSet::new();
    for (pa, a, pb, b) in pairs {
        for item in comparison_items(ROOT, &[pair(pa, a, pb, b)]) {
            assert!(
                seen.insert(rerun::EntityPath::from(item.path.as_str())),
                "entity path collision on {} ({pa:?} {a} {pb:?} {b})",
                item.path
            );
        }
    }
}

#[test]
fn multiple_comparisons_follow_input_order() {
    let items = comparison_items(
        ROOT,
        &[
            pair("a", 5, "b", 6),
            without_centroid(pair("a", 1, "b", 2)),
            pair("c", 3, "d", 4),
        ],
    );
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/comparisons/prompt-a/5/prompt-b/6/centroids",
            "camera/image/comparisons/prompt-a/5/prompt-b/6/link",
            "camera/image/comparisons/prompt-a/5/prompt-b/6/summary",
            "camera/image/comparisons/prompt-a/1/prompt-b/2/summary",
            "camera/image/comparisons/prompt-c/3/prompt-d/4/centroids",
            "camera/image/comparisons/prompt-c/3/prompt-d/4/link",
            "camera/image/comparisons/prompt-c/3/prompt-d/4/summary",
        ]
    );
}

#[test]
fn root_is_chosen_by_caller() {
    let items = comparison_items("cmp", &[without_centroid(full())]);
    assert_eq!(
        paths(&items),
        vec!["cmp/comparisons/prompt-cup/1/prompt-bowl/2/summary"]
    );
}

#[test]
fn empty_slice_yields_empty_vec() {
    assert!(comparison_items(ROOT, &[]).is_empty());
}

// ---------- centroids and link ----------

#[test]
fn centroids_are_two_exact_points_labelled_with_prompt_and_id() {
    let items = comparison_items(ROOT, &[full()]);
    let (positions, labels, _) = points(item(&items, &format!("{BASE}/centroids")));
    assert_eq!(positions, &[[10.0, 20.0], [13.0, 16.0]]);
    assert_eq!(labels, &["cup #1".to_string(), "bowl #2".to_string()]);
}

#[test]
fn centroid_colours_are_the_object_colours() {
    let items = comparison_items(ROOT, &[full()]);
    let (_, _, colors) = points(item(&items, &format!("{BASE}/centroids")));
    assert_eq!(colors, &[object_color("cup", 1), object_color("bowl", 2)]);
}

#[test]
fn an_object_keeps_its_colour_whether_it_is_a_or_b() {
    let items = comparison_items(
        ROOT,
        &[pair("cup", 1, "bowl", 2), pair("bowl", 2, "cup", 1)],
    );
    let (_, _, first) = points(item(&items, &format!("{BASE}/centroids")));
    let (_, _, second) = points(item(
        &items,
        "camera/image/comparisons/prompt-bowl/2/prompt-cup/1/centroids",
    ));
    assert_eq!(first[0], second[1]);
    assert_eq!(first[1], second[0]);
}

#[test]
fn empty_prompt_centroid_label_has_no_leading_space() {
    let items = comparison_items(ROOT, &[pair("", 3, "bowl", 2)]);
    let (_, labels, colors) = points(item(
        &items,
        "camera/image/comparisons/unnamed_prompt/3/prompt-bowl/2/centroids",
    ));
    assert_eq!(labels, &["#3".to_string(), "bowl #2".to_string()]);
    assert_eq!(colors, &[object_color("", 3), object_color("bowl", 2)]);
}

#[test]
fn finite_centroids_with_non_finite_distance_keep_the_link_labelled_question_mark() {
    for distance in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let c = MaskComparison {
            centroid_distance: distance,
            ..full()
        };
        let items = comparison_items(ROOT, &[c]);
        let (s, labels) = strips(item(&items, &format!("{BASE}/link")));
        assert_eq!(
            s,
            &[vec![[10.0, 20.0], [13.0, 16.0]]],
            "distance {distance}"
        );
        assert_eq!(labels, &["? px".to_string()], "distance {distance}");
    }
}

#[test]
fn link_is_one_strip_from_a_to_b_labelled_with_distance() {
    let items = comparison_items(ROOT, &[full()]);
    let (s, labels) = strips(item(&items, &format!("{BASE}/link")));
    assert_eq!(s, &[vec![[10.0, 20.0], [13.0, 16.0]]]);
    assert_eq!(labels, &["5.0 px".to_string()]);
}

#[test]
fn any_non_finite_centroid_coordinate_omits_centroids_and_link() {
    let cases = [
        ([f64::NAN, 20.0], [13.0, 16.0]),
        ([10.0, f64::NAN], [13.0, 16.0]),
        ([10.0, 20.0], [f64::INFINITY, 16.0]),
        ([10.0, 20.0], [13.0, f64::NEG_INFINITY]),
        // f64 -> f32 overflow counts as non-finite.
        ([10.0, 20.0], [13.0, 1e300]),
    ];
    for (a, b) in cases {
        let c = MaskComparison {
            centroid_a: a,
            centroid_b: b,
            ..full()
        };
        let items = comparison_items(ROOT, &[c]);
        assert_eq!(
            paths(&items),
            vec![format!("{BASE}/summary")],
            "a {a:?} b {b:?}"
        );
        assert_eq!(text(&items[0]), FULL_SUMMARY, "metrics are still listed");
    }
}

// ---------- summary ----------

#[test]
fn summary_lists_all_computed_metrics_in_fixed_order() {
    assert_eq!(summary_of(full()), FULL_SUMMARY);
}

#[test]
fn centroid_off_drops_dx_dy_distance_and_the_drawing() {
    let items = comparison_items(ROOT, &[without_centroid(full())]);
    assert_eq!(paths(&items), vec![format!("{BASE}/summary")]);
    assert_eq!(
        text(&items[0]),
        "hausdorff: 2.5 px\ngap: 1.0 px\nnon_overlap: 42\noverlap: 7\na_pixels: 30\nb_pixels: 26"
    );
}

#[test]
fn boundary_off_drops_hausdorff_and_gap() {
    assert_eq!(
        summary_of(without_boundary(full())),
        "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px\nnon_overlap: 42\noverlap: 7\na_pixels: 30\nb_pixels: 26"
    );
}

#[test]
fn overlap_minus_one_drops_non_overlap_and_overlap() {
    assert_eq!(
        summary_of(without_overlap(full())),
        "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px\nhausdorff: 2.5 px\ngap: 1.0 px\na_pixels: 30\nb_pixels: 26"
    );
}

#[test]
fn any_negative_count_means_not_computed() {
    let c = MaskComparison {
        non_overlap_pixels: -5,
        overlap_pixels: i64::MIN,
        a_pixels: -2,
        b_pixels: 26,
        ..without_boundary(without_centroid(full()))
    };
    assert_eq!(summary_of(c), "b_pixels: 26");
}

#[test]
fn zero_counts_are_computed_and_listed() {
    let c = MaskComparison {
        non_overlap_pixels: 0,
        overlap_pixels: 0,
        ..without_boundary(without_centroid(full()))
    };
    assert_eq!(
        summary_of(c),
        "non_overlap: 0\noverlap: 0\na_pixels: 30\nb_pixels: 26"
    );
}

#[test]
fn single_nan_metric_drops_only_its_line() {
    let c = MaskComparison {
        boundary_gap: f64::NAN,
        ..full()
    };
    assert_eq!(
        summary_of(c),
        "dx: 3.0 px\ndy: -4.0 px\ndistance: 5.0 px\nhausdorff: 2.5 px\n\
non_overlap: 42\noverlap: 7\na_pixels: 30\nb_pixels: 26"
    );
}

#[test]
fn nothing_computed_yields_summary_saying_no_metrics() {
    let items = comparison_items(ROOT, &[nothing_computed()]);
    assert_eq!(paths(&items), vec![format!("{BASE}/summary")]);
    assert_eq!(text(&items[0]), "(no metrics)");
}

#[test]
fn infinite_metrics_are_computed_but_shown_as_question_mark() {
    // ±inf is not the "not computed" marker (NaN), so the line stays, with "?".
    let c = MaskComparison {
        centroid_dx: f64::INFINITY,
        centroid_dy: f64::NEG_INFINITY,
        centroid_distance: f64::INFINITY,
        boundary_hausdorff: f64::INFINITY,
        ..without_overlap(full())
    };
    let items = comparison_items(ROOT, &[c]);
    assert_eq!(
        text(item(&items, &format!("{BASE}/summary"))),
        "dx: ? px\ndy: ? px\ndistance: ? px\nhausdorff: ? px\ngap: 1.0 px\na_pixels: 30\nb_pixels: 26"
    );
    let (_, labels) = strips(item(&items, &format!("{BASE}/link")));
    assert_eq!(labels, &["? px".to_string()]);
}

#[test]
fn summary_rounds_to_one_decimal_without_minus_zero() {
    let c = MaskComparison {
        centroid_dx: 1.26,
        centroid_dy: -0.04,
        centroid_distance: 1.2606,
        boundary_hausdorff: -0.00001,
        boundary_gap: 0.26,
        ..without_overlap(full())
    };
    assert_eq!(
        summary_of(c),
        "dx: 1.3 px\ndy: 0.0 px\ndistance: 1.3 px\nhausdorff: 0.0 px\ngap: 0.3 px\na_pixels: 30\nb_pixels: 26"
    );
}
