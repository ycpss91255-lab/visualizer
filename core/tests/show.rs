//! Tests for `show::kind_of` / `show::filter_items` (API contract: "Cycle 10: what to show" [暫定]).
//! Fixtures are the items the real `*_items` functions produce, so every emitted path is covered.

use visualizer_core::scene::{
    comparison_items, frame_items, geometry_items, pose_comparison_items, pose_items,
    segmentation_items, LogItem, Primitive,
};
use visualizer_core::show::{filter_items, kind_of, ItemKind, ShowConfig};
use visualizer_core::style::Style3D;
use visualizer_core::{
    BBox, ColorImage, Frame, Instance, Mask, MaskComparison, ObjectGeometry, ObjectPose,
    PixelFormat, PoseComparison, Segmentation,
};

const STYLE: Style3D = Style3D {
    plane_half_size: 0.5,
    axis_length: 0.2,
};
const ALL_KINDS: [ItemKind; 9] = [
    ItemKind::Image,
    ItemKind::Mask,
    ItemKind::Box,
    ItemKind::MaskComparison,
    ItemKind::PointCloud,
    ItemKind::Center,
    ItemKind::Plane,
    ItemKind::Pose,
    ItemKind::PoseComparison,
];

fn req() -> String {
    "req-1".to_string()
}

fn pose(id: u32, position: [f64; 3]) -> ObjectPose {
    ObjectPose {
        request_id: req(),
        prompt_name: "cup".into(),
        instance_id: id,
        position,
        orientation: [0.0, 0.0, 0.0, 1.0],
        normal: [0.0, 0.0, -1.0],
    }
}

fn geometry(prompt_name: &str, instance_id: u32) -> ObjectGeometry {
    ObjectGeometry {
        request_id: req(),
        prompt_name: prompt_name.into(),
        instance_id,
        centroid: [0.0, 0.0, 1.0],
        points: vec![[0.0, 0.0, 1.0]],
        plane: [0.0, 0.0, -1.0, 1.0],
        plane_inlier_ratio: 0.9,
        plane_rmse: 0.001,
    }
}

fn pose_comparison(prompt_name: &str, instance_id: u32) -> PoseComparison {
    PoseComparison {
        request_id: req(),
        prompt_name: prompt_name.into(),
        instance_id,
        dx: 0.03,
        dy: -0.04,
        dz: 0.0,
        distance: 0.05,
    }
}

fn comparison(pa: &str, a: u32, pb: &str, b: u32) -> MaskComparison {
    MaskComparison {
        request_id: req(),
        prompt_name_a: pa.into(),
        instance_id_a: a,
        prompt_name_b: pb.into(),
        instance_id_b: b,
        centroid_a: [10.0, 20.0],
        centroid_b: [13.0, 16.0],
        centroid_dx: 3.0,
        centroid_dy: -4.0,
        centroid_distance: 5.0,
        boundary_hausdorff: 1.0,
        boundary_gap: 1.0,
        non_overlap_pixels: 2,
        overlap_pixels: 1,
        a_pixels: 2,
        b_pixels: 3,
    }
}

/// Every item kind, produced by the real item functions, paired with the kind it must map to.
fn fixture() -> Vec<(LogItem, ItemKind)> {
    use ItemKind as K;
    let mut out = Vec::new();
    let mut push = |items: Vec<LogItem>, kinds: &[ItemKind]| {
        assert_eq!(
            items.len(),
            kinds.len(),
            "fixture drift: {:?}",
            items.iter().map(|i| &i.path).collect::<Vec<_>>()
        );
        out.extend(items.into_iter().zip(kinds.iter().copied()));
    };

    let frame = Frame {
        request_id: req(),
        stamp_ns: 1,
        frame_id: "camera_color_optical_frame".into(),
        color: ColorImage::new(2, 1, PixelFormat::Rgb8, vec![1, 2, 3, 4, 5, 6]).unwrap(),
    };
    push(frame_items("camera/image", &frame), &[K::Image]);

    let seg = Segmentation {
        request_id: req(),
        prompt_name: "cup".into(),
        instances: vec![
            Instance {
                instance_id: 3,
                confidence: 0.9,
                bbox: BBox {
                    x: 0,
                    y: 0,
                    w: 2,
                    h: 1,
                },
                mask: Mask::from_mono8(2, 1, vec![0, 1]).unwrap(),
            },
            Instance {
                instance_id: 4,
                confidence: 0.5,
                bbox: BBox {
                    x: 0,
                    y: 0,
                    w: 1,
                    h: 1,
                },
                mask: Mask::from_mono8(1, 1, vec![255]).unwrap(),
            },
        ],
    };
    // prompts/cup/instances/3 (AnnotationContext), .../3/mask, .../3/bbox, then the same for 4
    push(
        segmentation_items("camera/image", &seg),
        &[K::Mask, K::Mask, K::Box, K::Mask, K::Mask, K::Box],
    );

    let cmp = comparison("cup", 3, "bowl", 4);
    // centroids, link, summary
    push(
        comparison_items("camera/image", &[cmp]),
        &[K::MaskComparison, K::MaskComparison, K::MaskComparison],
    );

    let geo = geometry("cup", 3);
    // points, center, plane/outline, plane/normal
    push(
        geometry_items("scene", &[geo], &STYLE),
        &[K::PointCloud, K::Center, K::Plane, K::Plane],
    );

    push(
        pose_items("scene", &[pose(3, [0.0, 0.0, 1.0])], &STYLE),
        &[K::Pose, K::Pose],
    );

    let pc = pose_comparison("cup", 3);
    // target, actual, offset, summary
    push(
        pose_comparison_items("scene", &[pc], &[pose(3, [0.03, -0.04, 1.0])], &STYLE),
        &[
            K::PoseComparison,
            K::PoseComparison,
            K::PoseComparison,
            K::PoseComparison,
        ],
    );
    out
}

fn items() -> Vec<LogItem> {
    fixture().into_iter().map(|(item, _)| item).collect()
}

fn all_on() -> ShowConfig {
    ShowConfig {
        image: true,
        masks: true,
        boxes: true,
        mask_comparisons: true,
        point_clouds: true,
        centers: true,
        planes: true,
        poses: true,
        pose_comparisons: true,
    }
}

fn without(kind: ItemKind) -> ShowConfig {
    let mut show = all_on();
    match kind {
        ItemKind::Image => show.image = false,
        ItemKind::Mask => show.masks = false,
        ItemKind::Box => show.boxes = false,
        ItemKind::MaskComparison => show.mask_comparisons = false,
        ItemKind::PointCloud => show.point_clouds = false,
        ItemKind::Center => show.centers = false,
        ItemKind::Plane => show.planes = false,
        ItemKind::Pose => show.poses = false,
        ItemKind::PoseComparison => show.pose_comparisons = false,
    }
    show
}

fn all_off() -> ShowConfig {
    ALL_KINDS.iter().fold(all_on(), |mut show, kind| {
        let off = without(*kind);
        show.image &= off.image;
        show.masks &= off.masks;
        show.boxes &= off.boxes;
        show.mask_comparisons &= off.mask_comparisons;
        show.point_clouds &= off.point_clouds;
        show.centers &= off.centers;
        show.planes &= off.planes;
        show.poses &= off.poses;
        show.pose_comparisons &= off.pose_comparisons;
        show
    })
}

fn unknown_item() -> LogItem {
    LogItem {
        path: "camera/image/notes".to_string(),
        primitive: Primitive::TextDocument { text: "hi".into() },
    }
}

fn paths(items: &[LogItem]) -> Vec<String> {
    items.iter().map(|i| i.path.clone()).collect()
}

// ---------- kind_of ----------

#[test]
fn kind_of_maps_every_emitted_item() {
    for (item, expected) in fixture() {
        assert_eq!(kind_of(&item), Some(expected), "path {}", item.path);
    }
}

#[test]
fn fixture_covers_every_kind() {
    let kinds: Vec<ItemKind> = fixture().into_iter().map(|(_, k)| k).collect();
    for kind in ALL_KINDS {
        assert!(kinds.contains(&kind), "fixture lacks {kind:?}");
    }
}

#[test]
fn kind_of_unknown_path_is_none() {
    assert_eq!(kind_of(&unknown_item()), None);
    let other = LogItem {
        path: "scene/objects/3/something_else".to_string(),
        primitive: Primitive::Points3D {
            positions: vec![[0.0; 3]],
            labels: vec![],
            colors: vec![],
        },
    };
    assert_eq!(kind_of(&other), None);
}

/// Cycle 14: prompt names that look like path segments must not confuse `kind_of`.
#[test]
fn kind_of_classifies_instance_items_for_any_prompt_name() {
    let tricky = [
        "cup",
        "",
        "_",
        "a/b",
        "instances",
        "instances/3",
        "x/instances/7/mask",
        "mask",
        "bbox",
        "7",
        "3-4",
        "objects",
        "comparisons",
        "50%",
        "red cup",
        "杯",
        "red_cup",
        "杯子",
        "\\",
        "\\_",
        "a\\/b",
        "%5F",
        "x\\/instances\\/7",
        "3\\/bbox",
        "unnamed_prompt",
        "prompts",
    ];
    for prompt in tricky {
        let seg = Segmentation {
            request_id: req(),
            prompt_name: prompt.to_string(),
            instances: vec![Instance {
                instance_id: 3,
                confidence: 0.9,
                bbox: BBox {
                    x: 0,
                    y: 0,
                    w: 1,
                    h: 1,
                },
                mask: Mask::from_mono8(1, 1, vec![255]).unwrap(),
            }],
        };
        let items = segmentation_items("camera/image", &seg);
        let kinds: Vec<Option<ItemKind>> = items.iter().map(kind_of).collect();
        assert_eq!(
            kinds,
            vec![
                Some(ItemKind::Mask),
                Some(ItemKind::Mask),
                Some(ItemKind::Box)
            ],
            "prompt {prompt:?}: paths {:?}",
            paths(&items)
        );
    }
}

/// Cycle 15: comparison paths stay classifiable whatever the two prompt names look like.
#[test]
fn kind_of_classifies_comparison_items_for_any_prompt_names() {
    let tricky = [
        ("cup", "bowl"),
        ("", ""),
        ("a/b", "c"),
        ("comparisons", "instances"),
        ("x/comparisons/1-2", "summary"),
        ("1-2", "3"),
        ("centroids", "link"),
        ("objects", "pose_comparisons"),
        ("unnamed_prompt", ""),
        ("", "unnamed_prompt"),
        ("prompt-cup", "prompt-"),
        ("1", "2"),
        ("a\\", "\\"),
        ("x/comparisons/prompt-a/1/prompt-b/2", "centroids"),
        ("x-1", "y-2"),
        ("50%", "杯"),
    ];
    for (pa, pb) in tricky {
        let items = comparison_items("camera/image", &[comparison(pa, 3, pb, 4)]);
        let kinds: Vec<Option<ItemKind>> = items.iter().map(kind_of).collect();
        assert_eq!(
            kinds,
            vec![Some(ItemKind::MaskComparison); 3],
            "prompts {pa:?} {pb:?}: paths {:?}",
            paths(&items)
        );
    }
}

#[test]
fn kind_of_classifies_object_items_for_any_prompt_name() {
    let tricky = [
        "cup",
        "",
        "_",
        "a/b",
        "objects",
        "objects/3",
        "x/objects/7/pose",
        "pose",
        "normal",
        "plane",
        "center",
        "points",
        "unnamed_prompt",
        "prompts",
        "杯子",
        "\\",
    ];
    for prompt in tricky {
        let mut items = geometry_items("scene", &[geometry(prompt, 3)], &STYLE);
        items.extend(pose_items(
            "scene",
            &[ObjectPose {
                prompt_name: prompt.into(),
                ..pose(3, [0.0, 0.0, 1.0])
            }],
            &STYLE,
        ));
        let kinds: Vec<Option<ItemKind>> = items.iter().map(kind_of).collect();
        assert_eq!(
            kinds,
            vec![
                Some(ItemKind::PointCloud),
                Some(ItemKind::Center),
                Some(ItemKind::Plane),
                Some(ItemKind::Plane),
                Some(ItemKind::Pose),
                Some(ItemKind::Pose)
            ],
            "prompt {prompt:?}: paths {:?}",
            paths(&items)
        );
    }
}

#[test]
fn kind_of_classifies_pose_comparison_items_for_any_prompt_name() {
    let tricky = [
        "cup",
        "",
        "_",
        "a/b",
        "pose_comparisons",
        "pose_comparisons/3",
        "x/pose_comparisons/7/summary",
        "target",
        "actual",
        "offset",
        "summary",
        "objects",
        "unnamed_prompt",
        "prompts",
        "杯子",
        "a\\",
    ];
    for prompt in tricky {
        let items = pose_comparison_items(
            "scene",
            &[pose_comparison(prompt, 3)],
            &[ObjectPose {
                prompt_name: prompt.into(),
                ..pose(3, [0.03, -0.04, 1.0])
            }],
            &STYLE,
        );
        let kinds: Vec<Option<ItemKind>> = items.iter().map(kind_of).collect();
        assert_eq!(
            kinds,
            vec![Some(ItemKind::PoseComparison); 4],
            "prompt {prompt:?}: paths {:?}",
            paths(&items)
        );
    }
}

// ---------- filter_items ----------

#[test]
fn all_on_is_identity() {
    let items = items();
    assert_eq!(filter_items(items.clone(), &all_on()), items);
}

#[test]
fn each_flag_off_removes_exactly_its_kind_and_keeps_order() {
    let fixture = fixture();
    let items = items();
    for kind in ALL_KINDS {
        let expected: Vec<String> = fixture
            .iter()
            .filter(|(_, k)| *k != kind)
            .map(|(item, _)| item.path.clone())
            .collect();
        let kept = filter_items(items.clone(), &without(kind));
        assert_eq!(paths(&kept), expected, "flag for {kind:?} off");
        assert!(kept.len() < items.len(), "{kind:?} removed something");
    }
}

#[test]
fn filtered_items_are_unchanged() {
    let fixture = fixture();
    let kept = filter_items(items(), &without(ItemKind::Mask));
    let expected: Vec<LogItem> = fixture
        .into_iter()
        .filter(|(_, k)| *k != ItemKind::Mask)
        .map(|(item, _)| item)
        .collect();
    assert_eq!(kept, expected);
}

#[test]
fn unknown_kind_is_kept_even_with_everything_off() {
    let mut items = items();
    items.insert(3, unknown_item());
    assert_eq!(filter_items(items.clone(), &all_on()), items);
    assert_eq!(filter_items(items, &all_off()), vec![unknown_item()]);
}

#[test]
fn empty_input_yields_empty_output() {
    assert!(filter_items(vec![], &all_on()).is_empty());
}

#[test]
fn kind_of_classifies_unnamed_prompt_paths() {
    let cases = [
        ("camera/image/unnamed_prompt/instances/3", ItemKind::Mask),
        (
            "camera/image/unnamed_prompt/instances/3/mask",
            ItemKind::Mask,
        ),
        (
            "camera/image/unnamed_prompt/instances/3/bbox",
            ItemKind::Box,
        ),
    ];
    for (path, kind) in cases {
        let item = LogItem {
            path: path.to_string(),
            primitive: Primitive::TextDocument {
                text: String::new(),
            },
        };
        assert_eq!(kind_of(&item), Some(kind), "{path}");
    }
}
