use std::collections::BTreeSet;

use node_ros::convert::ConvertError;
use node_ros::wiring::{PoseCache, Wiring};
use ros_env::builtin_interfaces::msg::Time;
use ros_env::geometry_msgs::msg::{Point, Pose, Quaternion, Vector3};
use ros_env::sensor_msgs::msg::{CameraInfo, Image, PointCloud2, PointField, RegionOfInterest};
use ros_env::shape_msgs::msg::Plane;
use ros_env::vision_interfaces::msg::{
    Frame as FrameMsg, Instance as InstanceMsg, MaskComparison as MaskComparisonMsg,
    MaskComparisonArray, ObjectGeometry as ObjectGeometryMsg, ObjectGeometryArray,
    ObjectPose as ObjectPoseMsg, ObjectPoseArray, PoseComparison as PoseComparisonMsg,
    PoseComparisonArray, RequestHeader, SegmentationResult,
};
use visualizer_core::scene::LogItem;
use visualizer_core::show::ShowConfig;
use visualizer_core::style::Style3D;
use visualizer_core::ObjectPose;

const FLOAT32: u8 = 7;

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

fn style() -> Style3D {
    Style3D {
        plane_half_size: 0.15,
        axis_length: 0.1,
    }
}

fn wiring(capacity: usize) -> Wiring {
    Wiring::new(all_on(), style(), capacity)
}

fn header(request_id: &str) -> RequestHeader {
    RequestHeader {
        request_id: request_id.into(),
        stamp: Time { sec: 5, nanosec: 0 },
        frame_id: "cam_optical".into(),
    }
}

fn image(width: u32, height: u32, encoding: &str, step: u32, data: Vec<u8>) -> Image {
    Image {
        width,
        height,
        encoding: encoding.into(),
        step,
        data,
        ..Default::default()
    }
}

fn frame_msg(color: Image) -> FrameMsg {
    FrameMsg {
        header: header("r1"),
        color,
        depth: image(1, 1, "16UC1", 2, vec![0; 2]),
        camera_info: CameraInfo::default(),
    }
}

fn seg_msg(mask: Image) -> SegmentationResult {
    SegmentationResult {
        header: header("r1"),
        prompt_name: "cup".into(),
        instances: vec![InstanceMsg {
            instance_id: 1,
            mask,
            rle: String::new(),
            bbox: RegionOfInterest {
                x_offset: 0,
                y_offset: 0,
                width: 2,
                height: 2,
                do_rectify: false,
            },
            confidence: 0.87,
        }],
    }
}

fn mono_mask() -> Image {
    image(2, 2, "mono8", 2, vec![255, 0, 0, 255])
}

fn point(x: f64, y: f64, z: f64) -> Point {
    Point { x, y, z }
}

fn mask_cmp_msg() -> MaskComparisonArray {
    MaskComparisonArray {
        header: header("r1"),
        comparisons: vec![MaskComparisonMsg {
            prompt_name_a: "cup".into(),
            instance_id_a: 1,
            prompt_name_b: "bowl".into(),
            instance_id_b: 2,
            centroid_a: point(10.5, 20.25, 0.0),
            centroid_b: point(13.5, 16.25, 0.0),
            centroid_dx: 3.0,
            centroid_dy: -4.0,
            centroid_distance: 5.0,
            boundary_hausdorff: 7.5,
            boundary_gap: 1.25,
            non_overlap_pixels: 120,
            overlap_pixels: 380,
            a_pixels: 450,
            b_pixels: 430,
        }],
    }
}

fn xyz_cloud(points: &[[f32; 3]], is_bigendian: bool) -> PointCloud2 {
    let fields = ["x", "y", "z"]
        .iter()
        .enumerate()
        .map(|(i, name)| PointField {
            name: (*name).into(),
            offset: 4 * i as u32,
            datatype: FLOAT32,
            count: 1,
        })
        .collect();
    PointCloud2 {
        height: 1,
        width: points.len() as u32,
        fields,
        is_bigendian,
        point_step: 12,
        row_step: 12 * points.len() as u32,
        data: points
            .iter()
            .flat_map(|p| p.iter().flat_map(|c| c.to_le_bytes()))
            .collect(),
        is_dense: false,
        ..Default::default()
    }
}

fn geometry_msg(points: PointCloud2) -> ObjectGeometryArray {
    ObjectGeometryArray {
        header: header("r1"),
        geometries: vec![ObjectGeometryMsg {
            prompt_name: "cup".into(),
            instance_id: 1,
            centroid: point(0.1, 0.2, 1.0),
            points,
            plane: Plane {
                coef: [0.0, 0.0, 1.0, -1.0],
            },
            plane_inlier_ratio: 0.9,
            plane_rmse: 0.01,
        }],
    }
}

fn pose_msg(request_id: &str) -> ObjectPoseArray {
    ObjectPoseArray {
        header: header(request_id),
        poses: vec![ObjectPoseMsg {
            prompt_name: "cup".into(),
            instance_id: 1,
            pose: Pose {
                position: point(0.1, 0.2, 1.0),
                orientation: Quaternion {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    w: 1.0,
                },
            },
            normal: Vector3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
        }],
    }
}

fn pose_cmp_msg(request_id: &str) -> PoseComparisonArray {
    PoseComparisonArray {
        header: header(request_id),
        comparisons: vec![PoseComparisonMsg {
            prompt_name: "cup".into(),
            instance_id: 1,
            dx: 0.003,
            dy: -0.004,
            dz: 0.012,
            distance: 0.013,
        }],
    }
}

fn paths(items: &[LogItem]) -> BTreeSet<String> {
    items.iter().map(|i| i.path.clone()).collect()
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

fn cached(request_id: &str, instance_id: u32) -> ObjectPose {
    ObjectPose {
        request_id: request_id.into(),
        prompt_name: "cup".into(),
        instance_id,
        position: [0.1, 0.2, 1.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
        normal: [0.0, 0.0, -1.0],
    }
}

#[test]
fn frame_logs_image_at_image_root() {
    let msg = frame_msg(image(2, 1, "rgb8", 6, vec![0; 6]));
    let items = wiring(4).frame(&msg).expect("valid frame");
    assert_eq!(paths(&items), set(&["camera/image"]));
}

#[test]
fn segmentation_paths_match_readme() {
    let items = wiring(4)
        .segmentation(&seg_msg(mono_mask()))
        .expect("valid segmentation");
    assert_eq!(
        paths(&items),
        set(&[
            "camera/image/prompts/cup/instances/1",
            "camera/image/prompts/cup/instances/1/mask",
            "camera/image/prompts/cup/instances/1/bbox",
        ])
    );
}

#[test]
fn mask_comparison_paths_match_readme() {
    let items = wiring(4)
        .mask_comparisons(&mask_cmp_msg())
        .expect("valid mask comparisons");
    assert_eq!(
        paths(&items),
        set(&[
            "camera/image/comparisons/prompt-cup/1/prompt-bowl/2/centroids",
            "camera/image/comparisons/prompt-cup/1/prompt-bowl/2/link",
            "camera/image/comparisons/prompt-cup/1/prompt-bowl/2/summary",
        ])
    );
}

#[test]
fn geometry_paths_match_readme() {
    let msg = geometry_msg(xyz_cloud(&[[0.1, 0.2, 1.0], [0.2, 0.2, 1.0]], false));
    let items = wiring(4).object_geometries(&msg).expect("valid geometries");
    assert_eq!(
        paths(&items),
        set(&[
            "scene/prompts/cup/objects/1/points",
            "scene/prompts/cup/objects/1/center",
            "scene/prompts/cup/objects/1/plane/outline",
            "scene/prompts/cup/objects/1/plane/normal",
        ])
    );
}

#[test]
fn pose_paths_match_readme() {
    let items = wiring(4)
        .object_poses(&pose_msg("r1"))
        .expect("valid poses");
    assert_eq!(
        paths(&items),
        set(&[
            "scene/prompts/cup/objects/1/pose",
            "scene/prompts/cup/objects/1/pose/normal",
        ])
    );
}

#[test]
fn pose_comparison_uses_cached_pose_of_same_request() {
    let mut w = wiring(4);
    w.object_poses(&pose_msg("r1")).expect("valid poses");
    let items = w
        .pose_comparisons(&pose_cmp_msg("r1"))
        .expect("valid pose comparisons");
    assert_eq!(
        paths(&items),
        set(&[
            "scene/prompts/cup/pose_comparisons/1/target",
            "scene/prompts/cup/pose_comparisons/1/actual",
            "scene/prompts/cup/pose_comparisons/1/offset",
            "scene/prompts/cup/pose_comparisons/1/summary",
        ])
    );
}

#[test]
fn pose_comparison_without_cached_pose_sends_summary_only() {
    let mut w = wiring(4);
    w.object_poses(&pose_msg("r2")).expect("valid poses");
    let items = w
        .pose_comparisons(&pose_cmp_msg("r1"))
        .expect("valid pose comparisons");
    assert_eq!(
        paths(&items),
        set(&["scene/prompts/cup/pose_comparisons/1/summary"])
    );
}

#[test]
fn pose_comparison_after_eviction_sends_summary_only() {
    let mut w = wiring(1);
    w.object_poses(&pose_msg("r1")).expect("valid poses");
    w.object_poses(&pose_msg("r2")).expect("valid poses");
    let items = w
        .pose_comparisons(&pose_cmp_msg("r1"))
        .expect("valid pose comparisons");
    assert_eq!(
        paths(&items),
        set(&["scene/prompts/cup/pose_comparisons/1/summary"])
    );
}

#[test]
fn object_poses_fill_the_cache() {
    let mut w = wiring(4);
    w.object_poses(&pose_msg("r1")).expect("valid poses");
    assert_eq!(w.pose_cache().get("r1"), &[cached("r1", 1)]);
}

#[test]
fn show_filter_drops_hidden_kinds() {
    let show = ShowConfig {
        masks: false,
        ..all_on()
    };
    let items = Wiring::new(show, style(), 4)
        .segmentation(&seg_msg(mono_mask()))
        .expect("valid segmentation");
    assert_eq!(
        paths(&items),
        set(&["camera/image/prompts/cup/instances/1/bbox"])
    );
}

#[test]
fn hidden_image_yields_no_items() {
    let show = ShowConfig {
        image: false,
        ..all_on()
    };
    let msg = frame_msg(image(2, 1, "rgb8", 6, vec![0; 6]));
    let items = Wiring::new(show, style(), 4)
        .frame(&msg)
        .expect("valid frame");
    assert!(items.is_empty());
}

#[test]
fn bad_frame_encoding_is_an_error() {
    let msg = frame_msg(image(1, 1, "16UC1", 2, vec![0; 2]));
    assert_eq!(
        wiring(4).frame(&msg),
        Err(ConvertError::UnsupportedEncoding {
            field: "color".into(),
            encoding: "16UC1".into(),
        })
    );
}

#[test]
fn non_mono8_mask_is_an_error() {
    let msg = seg_msg(image(2, 2, "rgb8", 6, vec![0; 12]));
    assert_eq!(
        wiring(4).segmentation(&msg),
        Err(ConvertError::UnsupportedEncoding {
            field: "instances[0].mask".into(),
            encoding: "rgb8".into(),
        })
    );
}

#[test]
fn big_endian_cloud_is_an_error() {
    let msg = geometry_msg(xyz_cloud(&[[0.1, 0.2, 1.0]], true));
    assert_eq!(
        wiring(4).object_geometries(&msg),
        Err(ConvertError::BigEndian {
            field: "geometries[0].points".into(),
        })
    );
}

#[test]
fn cache_groups_poses_by_request() {
    let mut cache = PoseCache::new(4);
    cache.insert(vec![cached("r1", 1), cached("r2", 1), cached("r1", 2)]);
    assert_eq!(
        (cache.get("r1"), cache.get("r2")),
        (
            &[cached("r1", 1), cached("r1", 2)][..],
            &[cached("r2", 1)][..]
        )
    );
}

#[test]
fn cache_keeps_capacity_requests_oldest_first() {
    let mut cache = PoseCache::new(2);
    cache.insert(vec![cached("r1", 1)]);
    cache.insert(vec![cached("r2", 1)]);
    cache.insert(vec![cached("r3", 1)]);
    assert_eq!(cache.request_ids(), vec!["r2", "r3"]);
    assert!(cache.get("r1").is_empty());
}

#[test]
fn cache_evicts_in_arrival_order() {
    let mut cache = PoseCache::new(2);
    cache.insert(vec![cached("r1", 1)]);
    cache.insert(vec![cached("r2", 1)]);
    cache.insert(vec![cached("r1", 2)]);
    cache.insert(vec![cached("r3", 1)]);
    assert_eq!(cache.request_ids(), vec!["r2", "r3"]);
}

#[test]
fn cache_with_capacity_one_holds_latest_request() {
    let mut cache = PoseCache::new(1);
    cache.insert(vec![cached("r1", 1)]);
    cache.insert(vec![cached("r2", 1)]);
    assert_eq!(cache.request_ids(), vec!["r2"]);
}

#[test]
fn hidden_poses_are_still_cached_for_pose_comparison() {
    let show = ShowConfig {
        poses: false,
        ..all_on()
    };
    let mut w = Wiring::new(show, style(), 4);
    let pose_items = w.object_poses(&pose_msg("r1")).expect("valid poses");
    let items = w
        .pose_comparisons(&pose_cmp_msg("r1"))
        .expect("valid pose comparisons");
    assert_eq!(
        (paths(&pose_items), paths(&items)),
        (
            set(&[]),
            set(&[
                "scene/prompts/cup/pose_comparisons/1/target",
                "scene/prompts/cup/pose_comparisons/1/actual",
                "scene/prompts/cup/pose_comparisons/1/offset",
                "scene/prompts/cup/pose_comparisons/1/summary",
            ])
        )
    );
}

#[test]
fn cache_appends_poses_of_same_request_across_inserts() {
    let mut cache = PoseCache::new(2);
    cache.insert(vec![cached("r1", 1)]);
    cache.insert(vec![cached("r2", 1)]);
    cache.insert(vec![cached("r1", 2)]);
    assert_eq!(
        (cache.request_ids(), cache.get("r1")),
        (
            vec!["r1".to_string(), "r2".to_string()],
            &[cached("r1", 1), cached("r1", 2)][..]
        )
    );
}

fn assert_request_rows(requests: &[(&str, Option<i64>, bool)]) {
    use rerun::components::ClearIsRecursive;
    use rerun::log::{Chunk, LogMsg};
    use rerun::{Clear, EntityPath, RecordingStreamBuilder, TimelineName};
    use visualizer_core::timeline::RequestTimeline;

    let (rec, storage) = RecordingStreamBuilder::new("wiring_test")
        .send_properties(false)
        .memory()
        .unwrap();
    let wiring = wiring(4);
    let mut timeline = RequestTimeline::new(4).unwrap();
    let name = TimelineName::try_new("request").unwrap();
    for &(id, index, new) in requests {
        let mut msg = seg_msg(mono_mask());
        msg.header = header(id);
        let items = wiring.segmentation(&msg).unwrap();
        node_ros::wiring::log_request(
            &rec,
            "request",
            &mut timeline,
            &msg.header.request_id,
            &items,
        )
        .unwrap();

        let mut rows = Vec::new();
        for message in storage.take() {
            let LogMsg::ArrowMsg(_, arrow) = message else {
                continue;
            };
            let chunk = Chunk::from_arrow_msg(&arrow).unwrap();
            if chunk.entity_path().is_reserved() {
                continue;
            }
            let component = Clear::descriptor_is_recursive().component;
            assert_eq!(chunk.num_rows(), 1);
            let time = chunk.timelines().get(&name).map(|col| col.times_raw()[0]);
            assert_eq!(time, index, "request {id:?}");
            let clear = chunk
                .iter_component::<ClearIsRecursive>(component)
                .next()
                .is_some_and(|batch| {
                    assert_eq!(batch.len(), 1);
                    batch[0] == ClearIsRecursive::from(true)
                });
            rows.push((chunk.row_ids_slice()[0], chunk.entity_path().clone(), clear));
        }
        rows.sort_by_key(|row| row.0);
        let (clears, logged) = rows.split_at(if new { 2 } else { 0 });
        if new {
            assert_eq!(
                clears
                    .iter()
                    .map(|row| (row.1.clone(), row.2))
                    .collect::<BTreeSet<_>>(),
                BTreeSet::from([
                    (EntityPath::from("camera/image"), true),
                    (EntityPath::from("scene"), true)
                ])
            );
        }
        assert_eq!(
            logged
                .iter()
                .map(|row| (row.1.clone(), row.2))
                .collect::<Vec<_>>(),
            items
                .iter()
                .map(|item| (EntityPath::from(item.path.as_str()), false))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn new_request_clears_both_roots_recursively_before_items() {
    assert_request_rows(&[("r1", Some(0), true), ("r2", Some(1), true)]);
}

#[test]
fn repeated_and_late_messages_do_not_clear_again() {
    assert_request_rows(&[
        ("r1", Some(0), true),
        ("r1", Some(0), false),
        ("r2", Some(1), true),
        ("r1", Some(0), false),
    ]);
}

#[test]
fn empty_request_id_logs_items_without_clear_or_sequence() {
    assert_request_rows(&[("r1", Some(0), true), ("", None, false)]);
}
