use std::collections::BTreeSet;

use rerun::archetypes::{Arrows3D, Boxes2D, LineStrips2D, LineStrips3D, Points2D, Points3D};
use rerun::components::{Color, HalfSize2D, Position2D, Text};
use rerun::log::{Chunk, LogMsg};
use rerun::{EntityPath, RecordingStream, RecordingStreamBuilder};
use visualizer_core::rerun_log::{log_items, log_items_at, LogError};
use visualizer_core::scene::{
    comparison_items, frame_items, geometry_items, pose_comparison_items, pose_items,
    segmentation_items, LogItem, Primitive,
};
use visualizer_core::style::Style3D;
use visualizer_core::{
    BBox, ColorImage, Frame, Instance, Mask, MaskComparison, ObjectGeometry, ObjectPose,
    PixelFormat, PoseComparison, Segmentation,
};

const ROOT: &str = "camera/image";

fn memory_recording() -> (RecordingStream, rerun::sink::MemorySinkStorage) {
    RecordingStreamBuilder::new("visualizer_core_test")
        .send_properties(false)
        .memory()
        .expect("memory recording")
}

fn data_chunks(storage: &rerun::sink::MemorySinkStorage) -> Vec<Chunk> {
    storage
        .take()
        .iter()
        .filter_map(|msg| match msg {
            LogMsg::ArrowMsg(_, arrow_msg) => {
                Some(Chunk::from_arrow_msg(arrow_msg).expect("decodable chunk"))
            }
            _ => None,
        })
        .filter(|chunk| !chunk.entity_path().is_reserved())
        .collect()
}

fn frame() -> Frame {
    Frame {
        request_id: "req-1".to_string(),
        stamp_ns: 1,
        frame_id: "camera_color_optical_frame".to_string(),
        color: ColorImage::new(3, 2, PixelFormat::Rgb8, (0..18).collect()).expect("valid image"),
    }
}

fn segmentation() -> Segmentation {
    let mask = Mask::from_mono8(3, 2, vec![0, 1, 255, 0, 0, 7]).expect("valid mask");
    Segmentation {
        request_id: "req-1".to_string(),
        prompt_name: "cup".into(),
        instances: vec![
            Instance {
                instance_id: 3,
                confidence: 0.87,
                bbox: BBox {
                    x: 10,
                    y: 20,
                    w: 30,
                    h: 40,
                },
                mask,
            },
            Instance {
                instance_id: 4,
                confidence: 0.5,
                bbox: BBox {
                    x: 1,
                    y: 2,
                    w: 3,
                    h: 5,
                },
                mask: Mask::from_mono8(1, 1, vec![255]).unwrap(),
            },
        ],
    }
}

fn all_items() -> Vec<LogItem> {
    let mut items = frame_items(ROOT, &frame());
    items.extend(segmentation_items(ROOT, &segmentation()));
    items
}

#[test]
fn log_error_is_a_displayable_std_error() {
    fn assert_error<E: std::error::Error + std::fmt::Display>() {}
    assert_error::<LogError>();
}

#[test]
fn logging_items_succeeds() {
    let (rec, _storage) = memory_recording();
    assert!(log_items(&rec, &all_items()).is_ok());
}

#[test]
fn logging_no_items_logs_no_data() {
    let (rec, storage) = memory_recording();
    log_items(&rec, &[]).expect("log empty");
    assert!(data_chunks(&storage).is_empty());
}

#[test]
fn logged_entity_paths_equal_item_paths() {
    let items = all_items();
    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log");

    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    let logged: BTreeSet<EntityPath> = data_chunks(&storage)
        .iter()
        .map(|c| c.entity_path().clone())
        .collect();
    assert_eq!(logged, expected);
    assert_eq!(expected.len(), 7);
}

#[test]
fn one_logged_row_per_item() {
    let items = all_items();
    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log");

    let rows: usize = data_chunks(&storage).iter().map(Chunk::num_rows).sum();
    assert_eq!(rows, items.len());
}

#[test]
fn boxes2d_is_logged_at_exact_position_with_label_and_colour() {
    let items = segmentation_items(ROOT, &segmentation());
    let bbox_item = items
        .iter()
        .find(|i| i.path == "camera/image/prompts/cup/instances/3/bbox")
        .expect("bbox item");
    let colour = match &bbox_item.primitive {
        visualizer_core::scene::Primitive::Boxes2D { colors, .. } => colors[0],
        other => panic!("expected Boxes2D, got {other:?}"),
    };

    let (rec, storage) = memory_recording();
    log_items(&rec, std::slice::from_ref(bbox_item)).expect("log");
    let chunks = data_chunks(&storage);
    assert_eq!(chunks.len(), 1);
    let chunk = &chunks[0];
    assert_eq!(
        chunk.entity_path(),
        &EntityPath::from("camera/image/prompts/cup/instances/3/bbox")
    );

    let centers: Vec<[f32; 2]> = chunk
        .iter_component::<Position2D>(Boxes2D::descriptor_centers().component)
        .flat_map(|row| row.iter().map(|p| [p.0.x(), p.0.y()]).collect::<Vec<_>>())
        .collect();
    let half_sizes: Vec<[f32; 2]> = chunk
        .iter_component::<HalfSize2D>(Boxes2D::descriptor_half_sizes().component)
        .flat_map(|row| row.iter().map(|h| [h.0.x(), h.0.y()]).collect::<Vec<_>>())
        .collect();
    let labels: Vec<String> = chunk
        .iter_component::<Text>(Boxes2D::descriptor_labels().component)
        .flat_map(|row| {
            row.iter()
                .map(|t| t.as_str().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    let colours: Vec<[u8; 4]> = chunk
        .iter_component::<Color>(Boxes2D::descriptor_colors().component)
        .flat_map(|row| row.iter().map(|c| c.0.to_array()).collect::<Vec<_>>())
        .collect();

    assert_eq!(centers, vec![[25.0, 40.0]]);
    assert_eq!(half_sizes, vec![[15.0, 20.0]]);
    assert_eq!(labels, vec!["cup #3 0.87".to_string()]);
    assert_eq!(colours, vec![colour]);
}

fn full_comparison() -> MaskComparison {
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

fn comparisons() -> Vec<MaskComparison> {
    let counts_only = MaskComparison {
        instance_id_a: 3,
        instance_id_b: 4,
        centroid_a: [f64::NAN, f64::NAN],
        centroid_b: [f64::NAN, f64::NAN],
        centroid_dx: f64::NAN,
        centroid_dy: f64::NAN,
        centroid_distance: f64::NAN,
        boundary_hausdorff: f64::NAN,
        boundary_gap: f64::NAN,
        ..full_comparison()
    };
    vec![full_comparison(), counts_only]
}

#[test]
fn comparison_items_are_logged_at_their_paths_with_exact_centroids() {
    let items = comparison_items(ROOT, &comparisons());
    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log comparisons");
    let chunks = data_chunks(&storage);

    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    let logged: BTreeSet<EntityPath> = chunks.iter().map(|c| c.entity_path().clone()).collect();
    assert_eq!(logged, expected);
    assert_eq!(expected.len(), 4);
    assert_eq!(
        chunks.iter().map(Chunk::num_rows).sum::<usize>(),
        items.len()
    );

    let centroids_path =
        EntityPath::from("camera/image/comparisons/prompt-cup/1/prompt-bowl/2/centroids");
    let chunk = chunks
        .iter()
        .find(|c| c.entity_path() == &centroids_path)
        .expect("centroids chunk");
    let positions: Vec<[f32; 2]> = chunk
        .iter_component::<Position2D>(Points2D::descriptor_positions().component)
        .flat_map(|row| row.iter().map(|p| [p.0.x(), p.0.y()]).collect::<Vec<_>>())
        .collect();
    assert_eq!(positions, vec![[10.0, 20.0], [13.0, 16.0]]);
}

#[test]
fn geometry_and_pose_items_are_logged_at_their_paths() {
    let style = Style3D {
        plane_half_size: 0.5,
        axis_length: 0.2,
    };
    let objects = [ObjectGeometry {
        request_id: "req-1".to_string(),
        prompt_name: "cup".to_string(),
        instance_id: 4,
        centroid: [0.1, 0.2, 1.05],
        points: vec![[0.0, 0.0, 1.0], [0.1, 0.1, 1.1]],
        plane: [0.0, 0.0, -1.0, 1.0],
        plane_inlier_ratio: 0.85,
        plane_rmse: 0.004,
    }];
    let poses = [ObjectPose {
        request_id: "req-1".to_string(),
        prompt_name: "cup".to_string(),
        instance_id: 4,
        position: [0.1, 0.2, 1.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
        normal: [0.0, 0.0, -1.0],
    }];
    let mut items = geometry_items(ROOT, &objects, &style);
    items.extend(pose_items(ROOT, &poses, &style));

    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log 3D items");
    let chunks = data_chunks(&storage);

    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    let logged: BTreeSet<EntityPath> = chunks.iter().map(|c| c.entity_path().clone()).collect();
    assert_eq!(logged, expected);
    assert_eq!(expected.len(), 6);
    assert_eq!(
        chunks.iter().map(Chunk::num_rows).sum::<usize>(),
        items.len()
    );
}

#[test]
fn pose_comparison_items_are_logged_at_their_paths() {
    let comparisons = [PoseComparison {
        request_id: "req-1".to_string(),
        prompt_name: "cup".to_string(),
        instance_id: 7,
        dx: 0.03,
        dy: -0.04,
        dz: 0.0,
        distance: 0.05,
    }];
    let poses = [ObjectPose {
        request_id: "req-1".to_string(),
        prompt_name: "cup".to_string(),
        instance_id: 7,
        position: [0.03, -0.04, 1.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
        normal: [0.0, 0.0, -1.0],
    }];
    let items = pose_comparison_items(ROOT, &comparisons, &poses);

    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log pose comparisons");
    let chunks = data_chunks(&storage);

    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    let logged: BTreeSet<EntityPath> = chunks.iter().map(|c| c.entity_path().clone()).collect();
    assert_eq!(logged, expected);
    assert_eq!(expected.len(), 4);
    assert_eq!(
        chunks.iter().map(Chunk::num_rows).sum::<usize>(),
        items.len()
    );
}

#[test]
fn empty_labels_and_colors_send_no_text_or_color_component() {
    let item = |path: &str, primitive: Primitive| LogItem {
        path: path.to_string(),
        primitive,
    };
    let items = vec![
        item(
            "t/points2d",
            Primitive::Points2D {
                positions: vec![[1.0, 2.0]],
                labels: vec![],
                colors: vec![],
            },
        ),
        item(
            "t/strips2d",
            Primitive::LineStrips2D {
                strips: vec![vec![[0.0, 0.0], [1.0, 1.0]]],
                labels: vec![],
                colors: vec![],
            },
        ),
        item(
            "t/boxes2d",
            Primitive::Boxes2D {
                mins: vec![[0.0, 0.0]],
                sizes: vec![[1.0, 1.0]],
                labels: vec![],
                colors: vec![],
            },
        ),
        item(
            "t/points3d",
            Primitive::Points3D {
                positions: vec![[1.0, 2.0, 3.0]],
                labels: vec![],
                colors: vec![],
            },
        ),
        item(
            "t/strips3d",
            Primitive::LineStrips3D {
                strips: vec![vec![[0.0; 3], [1.0; 3]]],
                labels: vec![],
                colors: vec![],
            },
        ),
        item(
            "t/arrows3d",
            Primitive::Arrows3D {
                origins: vec![[0.0; 3]],
                vectors: vec![[1.0, 0.0, 0.0]],
                labels: vec![],
                colors: vec![],
            },
        ),
    ];
    let forbidden = [
        Points2D::descriptor_labels(),
        Points2D::descriptor_colors(),
        LineStrips2D::descriptor_labels(),
        LineStrips2D::descriptor_colors(),
        Boxes2D::descriptor_labels(),
        Boxes2D::descriptor_colors(),
        Points3D::descriptor_labels(),
        Points3D::descriptor_colors(),
        LineStrips3D::descriptor_labels(),
        LineStrips3D::descriptor_colors(),
        Arrows3D::descriptor_labels(),
        Arrows3D::descriptor_colors(),
    ];

    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log");
    let chunks = data_chunks(&storage);
    assert_eq!(chunks.len(), items.len(), "one chunk per entity");
    for chunk in &chunks {
        for descriptor in chunk.component_descriptors() {
            assert!(
                !forbidden.contains(descriptor),
                "{} sent {:?} although labels/colors were empty",
                chunk.entity_path(),
                descriptor.component
            );
        }
    }
}

#[test]
fn geometry_points_item_without_labels_sends_colors_but_no_labels() {
    let style = Style3D {
        plane_half_size: 0.5,
        axis_length: 0.2,
    };
    let objects = [ObjectGeometry {
        request_id: "req-1".to_string(),
        prompt_name: "cup".to_string(),
        instance_id: 4,
        centroid: [0.0, 0.0, 1.0],
        points: vec![[0.0, 0.0, 1.0]],
        plane: [f64::NAN; 4],
        plane_inlier_ratio: f64::NAN,
        plane_rmse: f64::NAN,
    }];
    let items = geometry_items(ROOT, &objects, &style);
    let points_item = items
        .iter()
        .find(|i| i.path.ends_with("/points"))
        .expect("points item");

    let (rec, storage) = memory_recording();
    log_items(&rec, std::slice::from_ref(points_item)).expect("log");
    let chunks = data_chunks(&storage);
    assert_eq!(chunks.len(), 1);
    let descriptors: Vec<_> = chunks[0].component_descriptors().cloned().collect();
    assert!(
        !descriptors.contains(&Points3D::descriptor_labels()),
        "labels sent: {descriptors:?}"
    );
    assert!(
        descriptors.contains(&Points3D::descriptor_colors()),
        "colors missing: {descriptors:?}"
    );
}

fn timeline_values(chunk: &Chunk, timeline: &str) -> Option<Vec<i64>> {
    let name = rerun::TimelineName::try_new(timeline).expect("non-empty timeline name");
    chunk
        .timelines()
        .get(&name)
        .map(|column| column.times_raw().to_vec())
}

#[test]
fn log_items_at_some_index_puts_every_chunk_on_that_sequence_value() {
    let items = all_items();
    let (rec, storage) = memory_recording();
    log_items_at(&rec, "request", Some(7), &items).expect("log at 7");
    let chunks = data_chunks(&storage);
    assert_eq!(chunks.len(), 7, "fixture logs 7 entities");
    for chunk in &chunks {
        let values = timeline_values(chunk, "request")
            .unwrap_or_else(|| panic!("{} has no 'request' timeline", chunk.entity_path()));
        assert_eq!(values, vec![7; chunk.num_rows()], "{}", chunk.entity_path());
    }
}

#[test]
fn log_items_at_uses_the_given_timeline_name() {
    let items = frame_items(ROOT, &frame());
    let (rec, storage) = memory_recording();
    log_items_at(&rec, "req_seq", Some(3), &items).expect("log at 3");
    let chunks = data_chunks(&storage);
    assert_eq!(chunks.len(), 1);
    assert_eq!(timeline_values(&chunks[0], "req_seq"), Some(vec![3]));
    assert_eq!(timeline_values(&chunks[0], "request"), None);
}

#[test]
fn log_items_at_none_logs_without_the_timeline_even_after_some() {
    let (rec, storage) = memory_recording();
    log_items_at(&rec, "request", Some(7), &frame_items("first", &frame())).expect("log at 7");
    log_items_at(&rec, "request", None, &frame_items("second", &frame()))
        .expect("log without index");
    let chunks = data_chunks(&storage);

    let first = chunks
        .iter()
        .find(|c| c.entity_path() == &EntityPath::from("first"))
        .expect("first chunk");
    let second = chunks
        .iter()
        .find(|c| c.entity_path() == &EntityPath::from("second"))
        .expect("second chunk");
    assert_eq!(timeline_values(first, "request"), Some(vec![7]));
    assert_eq!(timeline_values(second, "request"), None);
}

#[test]
fn log_items_at_logs_at_the_item_paths() {
    let items = all_items();
    let (rec, storage) = memory_recording();
    log_items_at(&rec, "request", Some(0), &items).expect("log at 0");
    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    let logged: BTreeSet<EntityPath> = data_chunks(&storage)
        .iter()
        .map(|c| c.entity_path().clone())
        .collect();
    assert_eq!(logged, expected);
}

#[test]
fn prompt_names_are_read_back_from_rerun_as_one_part() {
    let prompts = [
        "red_cup",
        "杯子",
        "a/b",
        "x/instances/7/mask",
        "red cup",
        "50%",
        "",
    ];
    let mut items = Vec::new();
    for prompt in prompts {
        items.extend(segmentation_items(
            ROOT,
            &Segmentation {
                request_id: "req-1".to_string(),
                prompt_name: prompt.to_string(),
                instances: vec![Instance {
                    instance_id: 3,
                    mask: Mask::from_mono8(1, 1, vec![255]).unwrap(),
                    bbox: BBox {
                        x: 0,
                        y: 0,
                        w: 1,
                        h: 1,
                    },
                    confidence: 0.5,
                }],
            },
        ));
    }
    let (rec, storage) = memory_recording();
    log_items(&rec, &items).expect("log");
    let logged: BTreeSet<Vec<String>> = data_chunks(&storage)
        .iter()
        .map(|chunk| {
            chunk
                .entity_path()
                .iter()
                .map(|part| part.unescaped_str().to_string())
                .collect()
        })
        .collect();
    let expected: BTreeSet<Vec<String>> = prompts
        .iter()
        .flat_map(|prompt| {
            let group: &[&str] = if prompt.is_empty() {
                &["unnamed_prompt"]
            } else {
                &["prompts", prompt]
            };
            let base: Vec<String> = ["camera", "image"]
                .iter()
                .chain(group)
                .chain(&["instances", "3"])
                .map(|s| s.to_string())
                .collect();
            let leaf = |name: &str| {
                let mut path = base.clone();
                path.push(name.to_string());
                path
            };
            [base.clone(), leaf("mask"), leaf("bbox")]
        })
        .collect();
    assert_eq!(logged, expected);
}

fn request_items(id: &str, count: usize) -> Vec<LogItem> {
    let mut frame = frame();
    frame.request_id = id.into();
    let mut seg = segmentation();
    seg.request_id = id.into();
    seg.instances.truncate(count);
    let mut items = frame_items(ROOT, &frame);
    items.extend(segmentation_items(ROOT, &seg));
    let style = Style3D {
        plane_half_size: 0.5,
        axis_length: 0.2,
    };
    for instance in seg.instances {
        let geometry = ObjectGeometry {
            request_id: id.into(),
            prompt_name: seg.prompt_name.clone(),
            instance_id: instance.instance_id,
            centroid: [0.0, 0.0, 1.0],
            points: vec![[0.0, 0.0, 1.0]],
            plane: [0.0, 0.0, -1.0, 1.0],
            plane_inlier_ratio: 1.0,
            plane_rmse: 0.0,
        };
        let pose = ObjectPose {
            request_id: id.into(),
            prompt_name: seg.prompt_name.clone(),
            instance_id: instance.instance_id,
            position: geometry.centroid,
            orientation: [0.0, 0.0, 0.0, 1.0],
            normal: [0.0, 0.0, -1.0],
        };
        items.extend(geometry_items("scene", &[geometry], &style));
        items.extend(pose_items("scene", &[pose], &style));
    }
    items
}

fn assert_latest_request(count: usize) {
    use rerun::external::{re_chunk_store::LatestAtQuery, re_entity_db::EntityDb};
    use visualizer_core::timeline::RequestTimeline;

    let (rec, storage) = memory_recording();
    let mut timeline = RequestTimeline::new(4).unwrap();
    let first = request_items("r1", 2);
    let second = request_items("r2", count);
    for (id, items) in [("r1", &first), ("r2", &second)] {
        let (index, is_new) = timeline.index_with_status(id).unwrap();
        assert!(is_new);
        visualizer_core::rerun_log::clear_recursive_at(&rec, "request", index, &[ROOT, "scene"])
            .unwrap();
        log_items_at(&rec, "request", Some(index), items).unwrap();
    }

    let messages = storage.take();
    let store_id = messages
        .iter()
        .find_map(|msg| match msg {
            LogMsg::ArrowMsg(id, _) => Some(id.clone()),
            _ => None,
        })
        .unwrap();
    let mut db = EntityDb::new(store_id);
    let mut components = std::collections::BTreeMap::new();
    for msg in &messages {
        db.add_log_msg(msg).unwrap();
        if let LogMsg::ArrowMsg(_, arrow) = msg {
            let chunk = Chunk::from_arrow_msg(arrow).unwrap();
            for descriptor in chunk.component_descriptors() {
                if descriptor.component != rerun::Clear::descriptor_is_recursive().component {
                    components
                        .entry(chunk.entity_path().clone())
                        .or_insert_with(BTreeSet::new)
                        .insert(descriptor.component);
                }
            }
        }
    }

    let name = rerun::TimelineName::try_new("request").unwrap();
    for (index, items) in [(0, &first), (1, &second)] {
        let query = LatestAtQuery::new(name, index);
        for item in &first {
            let path = EntityPath::from(item.path.as_str());
            let expected = items.iter().any(|i| i.path == item.path);
            for &component in &components[&path] {
                let result = db.latest_at(&query, &path, [component]);
                let time = (!result.is_empty()).then(|| result.max_index().0.as_i64());
                assert_eq!(
                    time,
                    expected.then_some(index),
                    "{path} {component} at {index}"
                );
            }
        }
    }
}

#[test]
fn latest_at_one_instance_hides_the_removed_instance() {
    assert_latest_request(1);
}

#[test]
fn latest_at_zero_instances_keeps_only_the_new_frame() {
    assert_latest_request(0);
}
