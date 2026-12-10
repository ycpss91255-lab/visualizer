//! Known-answer tests for `segmentation_items` (API contract: "Entity paths and content",
//! "Cycles 14–17": SegmentationResult / Instance aligned to vision_interfaces v0.1.0).

use std::collections::BTreeSet;

use visualizer_core::scene::{segmentation_items, LogItem, Primitive, Rgba};
use visualizer_core::{BBox, Instance, Mask, Segmentation};

const ROOT: &str = "camera/image";

fn bbox(x: u32, y: u32, w: u32, h: u32) -> BBox {
    BBox { x, y, w, h }
}

fn small_mask() -> Mask {
    // 3x2, mixed zero / nonzero values (nonzero of any value is foreground).
    Mask::from_mono8(3, 2, vec![0, 1, 255, 0, 0, 7]).expect("valid mask")
}

fn instance(instance_id: u32, confidence: f32, bbox: BBox) -> Instance {
    Instance {
        instance_id,
        mask: small_mask(),
        bbox,
        confidence,
    }
}

fn seg(prompt_name: &str, instances: Vec<Instance>) -> Segmentation {
    Segmentation {
        request_id: "req-1".to_string(),
        prompt_name: prompt_name.to_string(),
        instances,
    }
}

fn paths(items: &[LogItem]) -> Vec<&str> {
    items.iter().map(|i| i.path.as_str()).collect()
}

/// Borrowed (mins, sizes, labels, colors) of a Boxes2D item.
type BoxesView<'a> = (&'a [[f32; 2]], &'a [[f32; 2]], &'a [String], &'a [Rgba]);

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

/// (class_id, label, color) of an AnnotationContext item.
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

/// Label of the single box of the only instance of a one-instance result.
fn bbox_label_for(confidence: f32) -> String {
    let items = segmentation_items(
        ROOT,
        &seg("cup", vec![instance(1, confidence, bbox(0, 0, 1, 1))]),
    );
    assert_eq!(items.len(), 3, "annotation, mask, bbox: {items:?}");
    let (_, _, labels, _) = boxes(&items[2]);
    assert_eq!(labels.len(), 1);
    labels[0].clone()
}

/// Colour of the bbox of the only instance of a one-instance result.
fn colour_of(prompt: &str, id: u32) -> Rgba {
    let items = segmentation_items(
        ROOT,
        &seg(prompt, vec![instance(id, 0.5, bbox(0, 0, 1, 1))]),
    );
    boxes(&items[2]).3[0]
}

// ---------- paths ----------

#[test]
fn instance_yields_annotation_mask_and_bbox_under_its_prompt() {
    let items = segmentation_items(
        ROOT,
        &seg("cup", vec![instance(3, 0.87, bbox(10, 20, 30, 40))]),
    );
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/prompts/cup/instances/3",
            "camera/image/prompts/cup/instances/3/mask",
            "camera/image/prompts/cup/instances/3/bbox",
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

/// Path of the annotation item (= instance base path) for `prompt`, instance 3.
fn base_path(prompt: &str) -> String {
    let items = segmentation_items(ROOT, &seg(prompt, vec![instance(3, 0.5, bbox(0, 0, 1, 1))]));
    items[0].path.clone()
}

fn rerun_parts(path: &str) -> Vec<String> {
    rerun::EntityPath::from(path)
        .iter()
        .map(|part| part.unescaped_str().to_string())
        .collect()
}

#[test]
fn plain_and_non_ascii_prompt_names_appear_unchanged_in_the_path() {
    for prompt in [
        "cup",
        "red_cup",
        "Cup-2.v1",
        "杯子",
        "café",
        "instances",
        "7",
    ] {
        assert_eq!(
            base_path(prompt),
            format!("{ROOT}/prompts/{prompt}/instances/3"),
            "prompt {prompt:?}"
        );
    }
}

#[test]
fn special_characters_use_rerun_single_part_escaping() {
    let cases = [
        ("a/b", r"a\/b"),
        ("red cup", r"red\ cup"),
        ("50%", r"50\%"),
        ("a\\b", r"a\\b"),
        ("x/instances/7/mask", r"x\/instances\/7\/mask"),
    ];
    for (prompt, escaped) in cases {
        assert_eq!(
            base_path(prompt),
            format!("{ROOT}/prompts/{escaped}/instances/3"),
            "prompt {prompt:?}"
        );
    }
}

#[test]
fn empty_prompt_name_goes_under_unnamed_prompt() {
    let items = segmentation_items(ROOT, &seg("", vec![instance(3, 0.5, bbox(0, 0, 1, 1))]));
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/unnamed_prompt/instances/3",
            "camera/image/unnamed_prompt/instances/3/mask",
            "camera/image/unnamed_prompt/instances/3/bbox",
        ]
    );
}

#[test]
fn underscore_and_unnamed_prompt_names_stay_under_prompts() {
    assert_eq!(base_path("_"), format!("{ROOT}/prompts/_/instances/3"));
    assert_eq!(
        base_path("unnamed_prompt"),
        format!("{ROOT}/prompts/unnamed_prompt/instances/3")
    );
    assert_ne!(
        rerun::EntityPath::from(base_path("_").as_str()),
        rerun::EntityPath::from(base_path("").as_str())
    );
}

#[test]
fn rerun_reads_the_prompt_back_as_exactly_one_part() {
    let prompts = [
        "cup",
        "red_cup",
        "杯子",
        "a/b",
        "x/instances/7/mask",
        "red cup",
        "50%",
        "a\\b",
        "\\",
        "tab\there",
        "😀",
    ];
    for prompt in prompts {
        let items =
            segmentation_items(ROOT, &seg(prompt, vec![instance(3, 0.5, bbox(0, 0, 1, 1))]));
        for item in &items {
            let parts = rerun_parts(&item.path);
            assert_eq!(&parts[..3], ["camera", "image", "prompts"], "{}", item.path);
            assert_eq!(parts[3], prompt, "{}", item.path);
            assert_eq!(&parts[4..6], ["instances", "3"], "{}", item.path);
        }
        assert_eq!(rerun_parts(&items[0].path).len(), 6);
        assert_eq!(rerun_parts(&items[1].path).len(), 7);
        assert_eq!(rerun_parts(&items[2].path).len(), 7);
    }
}

#[test]
fn rerun_reads_the_empty_prompt_back_as_unnamed_prompt() {
    assert_eq!(
        rerun_parts(&base_path("")),
        ["camera", "image", "unnamed_prompt", "instances", "3"]
    );
}

#[test]
fn prompt_names_that_differ_never_share_a_rerun_entity_path() {
    let prompts = [
        "",
        "_",
        "__",
        "\\_",
        "%5F",
        "%",
        "a/b",
        "a\\/b",
        "a%2Fb",
        "a b",
        "a_b",
        "a",
        "a/instances/3",
        "\\",
        "杯子",
        "unnamed_prompt",
        "prompts",
    ];
    let mut seen = BTreeSet::new();
    for p in prompts {
        let items = segmentation_items(ROOT, &seg(p, vec![instance(3, 0.5, bbox(0, 0, 1, 1))]));
        for item in &items {
            assert!(
                seen.insert(rerun::EntityPath::from(item.path.as_str())),
                "entity path collision on {} (prompt {p:?})",
                item.path
            );
        }
    }
}

#[test]
fn several_prompts_in_one_request_never_collide() {
    // Same instance ids under two prompts of the same request.
    let cup = segmentation_items(
        ROOT,
        &seg(
            "cup",
            vec![
                instance(0, 0.9, bbox(0, 0, 1, 1)),
                instance(1, 0.8, bbox(0, 0, 1, 1)),
            ],
        ),
    );
    let bowl = segmentation_items(
        ROOT,
        &seg(
            "bowl",
            vec![
                instance(0, 0.7, bbox(0, 0, 1, 1)),
                instance(1, 0.6, bbox(0, 0, 1, 1)),
            ],
        ),
    );
    let all: BTreeSet<&str> = paths(&cup).into_iter().chain(paths(&bowl)).collect();
    assert_eq!(all.len(), cup.len() + bowl.len());
    assert_eq!(cup.len(), 6);
}

#[test]
fn root_is_chosen_by_caller() {
    let items = segmentation_items("seg", &seg("cup", vec![instance(1, 0.5, bbox(0, 0, 1, 1))]));
    assert_eq!(
        paths(&items),
        vec![
            "seg/prompts/cup/instances/1",
            "seg/prompts/cup/instances/1/mask",
            "seg/prompts/cup/instances/1/bbox"
        ]
    );
}

#[test]
fn multiple_instances_follow_input_order() {
    let s = seg(
        "cup",
        vec![
            instance(9, 0.9, bbox(0, 0, 1, 1)),
            instance(2, 0.8, bbox(0, 0, 0, 0)),
            instance(5, 0.7, bbox(0, 0, 1, 1)),
        ],
    );
    assert_eq!(
        paths(&segmentation_items(ROOT, &s)),
        vec![
            "camera/image/prompts/cup/instances/9",
            "camera/image/prompts/cup/instances/9/mask",
            "camera/image/prompts/cup/instances/9/bbox",
            "camera/image/prompts/cup/instances/2",
            "camera/image/prompts/cup/instances/2/mask",
            "camera/image/prompts/cup/instances/5",
            "camera/image/prompts/cup/instances/5/mask",
            "camera/image/prompts/cup/instances/5/bbox",
        ]
    );
}

#[test]
fn empty_instances_yield_empty_vec() {
    assert!(segmentation_items(ROOT, &seg("cup", vec![])).is_empty());
}

// ---------- mask ----------

#[test]
fn segmentation_image_maps_nonzero_to_one_and_zero_to_zero() {
    let items = segmentation_items(ROOT, &seg("cup", vec![instance(3, 0.87, bbox(0, 0, 3, 2))]));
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
fn mono8_0_255_mask_maps_255_to_one() {
    let mut inst = instance(3, 0.87, bbox(0, 0, 2, 2));
    inst.mask = Mask::from_mono8(2, 2, vec![255, 0, 0, 255]).expect("valid mask");
    let items = segmentation_items(ROOT, &seg("cup", vec![inst]));
    match &items[1].primitive {
        Primitive::SegmentationImage { class_ids, .. } => assert_eq!(class_ids, &vec![1, 0, 0, 1]),
        other => panic!("expected SegmentationImage, got {other:?}"),
    }
}

#[test]
fn all_zero_mask_with_all_zero_bbox_still_logs_the_mask_but_no_bbox() {
    // vision_interfaces: an empty mask comes with bbox (0, 0, 0, 0).
    let mut inst = instance(3, 0.87, bbox(0, 0, 0, 0));
    inst.mask = Mask::from_mono8(3, 2, vec![0; 6]).expect("valid mask");
    let items = segmentation_items(ROOT, &seg("cup", vec![inst]));
    assert_eq!(
        paths(&items),
        vec![
            "camera/image/prompts/cup/instances/3",
            "camera/image/prompts/cup/instances/3/mask"
        ]
    );
    match &items[1].primitive {
        Primitive::SegmentationImage { class_ids, .. } => assert_eq!(class_ids, &vec![0; 6]),
        other => panic!("expected SegmentationImage, got {other:?}"),
    }
}

#[test]
fn zero_width_or_height_bbox_yields_no_bbox_item() {
    for (w, h) in [(0, 40), (30, 0)] {
        let items = segmentation_items(
            ROOT,
            &seg("cup", vec![instance(3, 0.87, bbox(10, 20, w, h))]),
        );
        assert_eq!(
            paths(&items),
            vec![
                "camera/image/prompts/cup/instances/3",
                "camera/image/prompts/cup/instances/3/mask"
            ],
            "bbox w {w} h {h}"
        );
    }
}

// ---------- labels and colours ----------

#[test]
fn label_is_prompt_hash_id_and_confidence() {
    let items = segmentation_items(
        ROOT,
        &seg("cup", vec![instance(3, 0.87, bbox(10, 20, 30, 40))]),
    );
    let (class_id, label, color) = annotation(&items[0]);
    assert_eq!(class_id, 1);
    assert_eq!(label, "cup #3 0.87");
    let (mins, sizes, labels, colors) = boxes(&items[2]);
    assert_eq!(mins, &[[10.0, 20.0]]);
    assert_eq!(sizes, &[[30.0, 40.0]]);
    assert_eq!(labels, &["cup #3 0.87".to_string()]);
    assert_eq!(colors, &[color], "mask and bbox share the instance colour");
    assert_eq!(color[3], 255, "alpha is opaque");
}

#[test]
fn label_keeps_the_raw_prompt_name_not_the_escaped_one() {
    let items = segmentation_items(
        ROOT,
        &seg("red_cup/a", vec![instance(2, 0.5, bbox(0, 0, 1, 1))]),
    );
    assert_eq!(annotation(&items[0]).1, "red_cup/a #2 0.50");
}

#[test]
fn confidence_formatting_rules_are_kept() {
    assert_eq!(bbox_label_for(1.0), "cup #1 1.00");
    assert_eq!(bbox_label_for(0.5), "cup #1 0.50");
    assert_eq!(bbox_label_for(f32::NAN), "cup #1 ?");
    assert_eq!(bbox_label_for(f32::INFINITY), "cup #1 ?");
    assert_eq!(bbox_label_for(f32::NEG_INFINITY), "cup #1 ?");
    assert_eq!(bbox_label_for(-0.5), "cup #1 -0.50");
    assert_eq!(bbox_label_for(1.7), "cup #1 1.70");
    assert_eq!(bbox_label_for(-0.004), "cup #1 0.00");
}

#[test]
fn same_prompt_and_id_get_same_colour_across_calls() {
    assert_eq!(colour_of("cup", 3), colour_of("cup", 3));
    let other_call = segmentation_items(
        ROOT,
        &seg(
            "cup",
            vec![
                instance(9, 0.1, bbox(0, 0, 1, 1)),
                instance(3, 0.2, bbox(5, 5, 2, 2)),
            ],
        ),
    );
    assert_eq!(annotation(&other_call[3]).2, colour_of("cup", 3));
}

#[test]
fn empty_prompt_name_label_has_no_leading_space() {
    let items = segmentation_items(ROOT, &seg("", vec![instance(3, 0.5, bbox(0, 0, 1, 1))]));
    assert_eq!(annotation(&items[0]).1, "#3 0.50");
    assert_eq!(boxes(&items[2]).2, &["#3 0.50".to_string()]);
}

#[test]
fn non_finite_confidence_annotation_label_is_question_mark() {
    for confidence in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let items = segmentation_items(
            ROOT,
            &seg("cup", vec![instance(1, confidence, bbox(0, 0, 1, 1))]),
        );
        assert_eq!(
            annotation(&items[0]).1,
            "cup #1 ?",
            "confidence {confidence}"
        );
    }
}

#[test]
fn consecutive_ids_of_one_prompt_get_distinct_colours() {
    assert_ne!(colour_of("cup", 0), colour_of("cup", 1));
}
