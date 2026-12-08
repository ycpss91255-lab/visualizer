//! Known-answer tests for `segmentation_items` (API contract: "Primitives", "Entity paths and content").

use visualizer_core::scene::{segmentation_items, LogItem, Primitive, Rgba};
use visualizer_core::{BBox, Instance, Mask, Segmentation};

const ROOT: &str = "camera/image";

fn instance(id: u32, label: &str, confidence: f32, bbox: BBox, mask: Option<Mask>) -> Instance {
    Instance {
        id,
        label: label.to_string(),
        confidence,
        bbox,
        mask,
    }
}

fn bbox(x: u32, y: u32, w: u32, h: u32) -> BBox {
    BBox { x, y, w, h }
}

fn small_mask() -> Mask {
    // 3x2, mixed zero / nonzero values (nonzero of any value is foreground).
    Mask::from_mono8(3, 2, vec![0, 1, 255, 0, 0, 7]).expect("valid mask")
}

fn seg(instances: Vec<Instance>) -> Segmentation {
    Segmentation {
        request_id: "req-1".to_string(),
        instances,
    }
}

fn paths(items: &[LogItem]) -> Vec<&str> {
    items.iter().map(|i| i.path.as_str()).collect()
}

/// Borrowed (mins, sizes, labels, colors) of a Boxes2D item.
type BoxesView<'a> = (&'a [[f32; 2]], &'a [[f32; 2]], &'a [String], &'a [Rgba]);

/// Returns (mins, sizes, labels, colors) of a Boxes2D item.
fn boxes(item: &LogItem) -> BoxesView<'_> {
    match &item.primitive {
        Primitive::Boxes2D {
            mins,
            sizes,
            labels,
            colors,
        } => (
            mins.as_slice(),
            sizes.as_slice(),
            labels.as_slice(),
            colors.as_slice(),
        ),
        other => panic!("expected Boxes2D at {}, got {other:?}", item.path),
    }
}

/// Returns (class_id, label, color) of an AnnotationContext item.
fn annotation(item: &LogItem) -> (u16, &str, Rgba) {
    match &item.primitive {
        Primitive::AnnotationContext {
            class_id,
            label,
            color,
        } => (*class_id, label.as_str(), *color),
        other => panic!("expected AnnotationContext at {}, got {other:?}", item.path),
    }
}

/// Colour of the single box of the bbox item for instance `id`.
fn bbox_color(items: &[LogItem], id: u32) -> Rgba {
    let path = format!("{ROOT}/instances/{id}/bbox");
    let item = items
        .iter()
        .find(|i| i.path == path)
        .unwrap_or_else(|| panic!("no item {path}"));
    let (_, _, _, colors) = boxes(item);
    assert_eq!(colors.len(), 1);
    colors[0]
}

#[test]
fn instance_with_mask_yields_annotation_mask_and_bbox_in_order() {
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(10, 20, 30, 40),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/instances/3",
            "camera/image/instances/3/mask",
            "camera/image/instances/3/bbox",
        ]
    );
    assert!(matches!(
        items[0].primitive,
        Primitive::AnnotationContext { .. }
    ));
    assert!(matches!(
        items[1].primitive,
        Primitive::SegmentationImage { .. }
    ));
    assert!(matches!(items[2].primitive, Primitive::Boxes2D { .. }));
}

#[test]
fn segmentation_image_maps_nonzero_to_one_and_zero_to_zero() {
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(0, 0, 3, 2),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    match &items[1].primitive {
        Primitive::SegmentationImage {
            width,
            height,
            class_ids,
        } => {
            assert_eq!((*width, *height), (3, 2));
            assert_eq!(class_ids, &vec![0, 1, 1, 0, 0, 1]);
        }
        other => panic!("expected SegmentationImage, got {other:?}"),
    }
}

#[test]
fn annotation_context_uses_class_one_label_text_and_instance_colour() {
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(0, 0, 3, 2),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    let (class_id, label, color) = annotation(&items[0]);
    assert_eq!(class_id, 1);
    assert_eq!(label, "cup 0.87");
    assert_eq!(
        color,
        bbox_color(&items, 3),
        "mask and bbox share the instance colour"
    );
    assert_eq!(color[3], 255, "alpha is opaque");
}

#[test]
fn bbox_has_exactly_one_box_with_exact_mins_sizes_label() {
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(10, 20, 30, 40),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    let (mins, sizes, labels, colors) = boxes(&items[2]);
    assert_eq!(mins, &[[10.0, 20.0]]);
    assert_eq!(sizes, &[[30.0, 40.0]]);
    assert_eq!(labels, &["cup 0.87".to_string()]);
    assert_eq!(colors.len(), 1);
    assert_eq!(colors[0][3], 255);
}

#[test]
fn empty_label_falls_back_to_hash_id() {
    let s = seg(vec![instance(
        7,
        "",
        0.87,
        bbox(1, 2, 3, 4),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(annotation(&items[0]).1, "#7 0.87");
    assert_eq!(boxes(&items[2]).2, &["#7 0.87".to_string()]);
}

#[test]
fn nan_confidence_is_shown_as_question_mark() {
    let s = seg(vec![instance(
        1,
        "cup",
        f32::NAN,
        bbox(1, 2, 3, 4),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(annotation(&items[0]).1, "cup ?");
    assert_eq!(boxes(&items[2]).2, &["cup ?".to_string()]);
}

#[test]
fn confidence_is_rounded_to_two_decimals() {
    let s = seg(vec![
        instance(1, "cup", 1.0, bbox(0, 0, 1, 1), None),
        instance(2, "box", 0.5, bbox(0, 0, 1, 1), None),
    ]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(boxes(&items[0]).2, &["cup 1.00".to_string()]);
    assert_eq!(boxes(&items[1]).2, &["box 0.50".to_string()]);
}

#[test]
fn mask_none_yields_only_bbox_item() {
    let s = seg(vec![instance(4, "bowl", 0.5, bbox(5, 6, 7, 8), None)]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(paths(&items), vec!["camera/image/instances/4/bbox"]);
    let (mins, sizes, labels, _) = boxes(&items[0]);
    assert_eq!(mins, &[[5.0, 6.0]]);
    assert_eq!(sizes, &[[7.0, 8.0]]);
    assert_eq!(labels, &["bowl 0.50".to_string()]);
}

#[test]
fn empty_instances_yield_empty_vec() {
    assert!(segmentation_items(ROOT, &seg(vec![])).is_empty());
}

#[test]
fn multiple_instances_follow_input_order() {
    let s = seg(vec![
        instance(9, "cup", 0.9, bbox(0, 0, 1, 1), Some(small_mask())),
        instance(2, "box", 0.8, bbox(0, 0, 1, 1), None),
        instance(5, "can", 0.7, bbox(0, 0, 1, 1), Some(small_mask())),
    ]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/instances/9",
            "camera/image/instances/9/mask",
            "camera/image/instances/9/bbox",
            "camera/image/instances/2/bbox",
            "camera/image/instances/5",
            "camera/image/instances/5/mask",
            "camera/image/instances/5/bbox",
        ]
    );
}

#[test]
fn root_is_chosen_by_caller() {
    let s = seg(vec![instance(1, "cup", 0.5, bbox(0, 0, 1, 1), None)]);
    assert_eq!(
        paths(&segmentation_items("seg", &s)),
        vec!["seg/instances/1/bbox"]
    );
}

#[test]
fn same_id_gets_same_colour_across_calls() {
    let a = seg(vec![instance(3, "cup", 0.9, bbox(0, 0, 1, 1), None)]);
    let b = seg(vec![instance(
        3,
        "other",
        0.1,
        bbox(5, 5, 2, 2),
        Some(small_mask()),
    )]);
    let ia = segmentation_items(ROOT, &a);
    let ib = segmentation_items(ROOT, &b);
    assert_eq!(bbox_color(&ia, 3), bbox_color(&ib, 3));
    assert_eq!(annotation(&ib[0]).2, bbox_color(&ia, 3));
}

#[test]
fn consecutive_ids_get_distinct_colours() {
    // Within the palette, adjacent ids must differ (palette[id % len], len >= 2).
    let s = seg(vec![
        instance(0, "a", 0.5, bbox(0, 0, 1, 1), None),
        instance(1, "b", 0.5, bbox(0, 0, 1, 1), None),
    ]);
    let items = segmentation_items(ROOT, &s);
    assert_ne!(bbox_color(&items, 0), bbox_color(&items, 1));
}

// --- Round 2 edge cases (lead decision, [暫定]) ---

/// Label text of the single bbox item produced for one mask-less instance.
fn bbox_label_for(confidence: f32) -> String {
    let s = seg(vec![instance(1, "cup", confidence, bbox(0, 0, 1, 1), None)]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(items.len(), 1, "expected only the bbox item: {items:?}");
    let (_, _, labels, _) = boxes(&items[0]);
    assert_eq!(labels.len(), 1);
    labels[0].clone()
}

#[test]
fn positive_infinite_confidence_is_shown_as_question_mark() {
    assert_eq!(bbox_label_for(f32::INFINITY), "cup ?");
}

#[test]
fn negative_infinite_confidence_is_shown_as_question_mark() {
    assert_eq!(bbox_label_for(f32::NEG_INFINITY), "cup ?");
}

#[test]
fn infinite_confidence_annotation_label_is_question_mark_too() {
    let s = seg(vec![instance(
        2,
        "cup",
        f32::INFINITY,
        bbox(0, 0, 3, 2),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(annotation(&items[0]).1, "cup ?");
}

#[test]
fn out_of_range_finite_confidence_is_shown_unclamped() {
    // No clamping: upstream errors must stay visible.
    assert_eq!(bbox_label_for(-0.5), "cup -0.50");
    assert_eq!(bbox_label_for(1.7), "cup 1.70");
}

#[test]
fn zero_width_bbox_with_mask_yields_mask_items_but_no_bbox() {
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(10, 20, 0, 40),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(
        paths(&items),
        vec!["camera/image/instances/3", "camera/image/instances/3/mask"]
    );
    assert!(matches!(
        items[0].primitive,
        Primitive::AnnotationContext { .. }
    ));
    assert!(matches!(
        items[1].primitive,
        Primitive::SegmentationImage { .. }
    ));
}

#[test]
fn zero_height_bbox_with_mask_yields_mask_items_but_no_bbox() {
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(10, 20, 30, 0),
        Some(small_mask()),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(
        paths(&items),
        vec!["camera/image/instances/3", "camera/image/instances/3/mask"]
    );
}

#[test]
fn all_zero_bbox_with_mask_yields_mask_items_but_no_bbox() {
    // vision_interfaces: an empty mask comes with bbox (0, 0, 0, 0).
    let empty_mask = Mask::from_mono8(3, 2, vec![0; 6]).expect("valid mask");
    let s = seg(vec![instance(
        3,
        "cup",
        0.87,
        bbox(0, 0, 0, 0),
        Some(empty_mask),
    )]);
    let items = segmentation_items(ROOT, &s);
    assert_eq!(
        paths(&items),
        vec!["camera/image/instances/3", "camera/image/instances/3/mask"]
    );
}

#[test]
fn zero_area_bbox_without_mask_yields_no_items() {
    let s = seg(vec![
        instance(3, "cup", 0.87, bbox(0, 0, 0, 0), None),
        instance(4, "box", 0.5, bbox(5, 5, 0, 7), None),
    ]);
    assert!(segmentation_items(ROOT, &s).is_empty());
}

#[test]
fn zero_area_instance_does_not_disturb_neighbours_order() {
    let s = seg(vec![
        instance(1, "a", 0.5, bbox(0, 0, 1, 1), None),
        instance(2, "b", 0.5, bbox(0, 0, 0, 0), None),
        instance(3, "c", 0.5, bbox(0, 0, 1, 1), None),
    ]);
    assert_eq!(
        paths(&segmentation_items(ROOT, &s)),
        vec![
            "camera/image/instances/1/bbox",
            "camera/image/instances/3/bbox"
        ]
    );
}

// --- Cycle 8 rule 5 [暫定] ---

#[test]
fn confidence_rounding_to_zero_prints_without_minus_sign() {
    assert_eq!(bbox_label_for(-0.00001), "cup 0.00");
    assert_eq!(bbox_label_for(-0.004), "cup 0.00");
}
