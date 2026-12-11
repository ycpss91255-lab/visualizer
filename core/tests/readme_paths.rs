use std::collections::BTreeSet;

use visualizer_core::scene::{
    comparison_items, geometry_items, pose_comparison_items, pose_items, segmentation_items,
    LogItem, Primitive,
};
use visualizer_core::style::Style3D;
use visualizer_core::{
    BBox, Instance, Mask, MaskComparison, ObjectGeometry, ObjectPose, PoseComparison, Segmentation,
};

const README: &str = include_str!("../../README.md");
const PATH_FENCE: &str = "entity-path-examples";
const LABEL_FENCE: &str = "label-examples";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    PromptInstance,
    UnnamedInstance,
    Object,
    PoseComparison,
    PromptComparison,
    UnnamedComparison,
}

fn fenced_lines(fence: &str) -> Vec<String> {
    let open = format!("```{fence}");
    let mut lines = Vec::new();
    let mut inside = false;
    for line in README.lines() {
        let trimmed = line.trim();
        if inside {
            if trimmed.starts_with("```") {
                inside = false;
            } else if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
            }
        } else if trimmed == open {
            inside = true;
        }
    }
    assert!(!inside, "unterminated ```{fence} block in README");
    lines
}

fn style() -> Style3D {
    Style3D {
        plane_half_size: 0.15,
        axis_length: 0.1,
    }
}

fn paths_of(items: &[LogItem]) -> BTreeSet<String> {
    items.iter().map(|i| i.path.clone()).collect()
}

fn instance(id: u32, confidence: f32) -> Instance {
    Instance {
        instance_id: id,
        mask: Mask::from_mono8(2, 2, vec![255, 0, 0, 255]).unwrap(),
        bbox: BBox {
            x: 0,
            y: 0,
            w: 2,
            h: 2,
        },
        confidence,
    }
}

fn segmentation(prompt_name: &str, id: u32, confidence: f32) -> Segmentation {
    Segmentation {
        request_id: "r".to_string(),
        prompt_name: prompt_name.to_string(),
        instances: vec![instance(id, confidence)],
    }
}

fn object_pose(prompt_name: &str, id: u32) -> ObjectPose {
    ObjectPose {
        request_id: "r".to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id: id,
        position: [0.1, 0.2, 1.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
        normal: [0.0, 0.0, -1.0],
    }
}

fn instance_paths(root: &str, prompt_name: &str, id: u32) -> BTreeSet<String> {
    paths_of(&segmentation_items(
        root,
        &segmentation(prompt_name, id, 0.87),
    ))
}

fn object_paths(root: &str, prompt_name: &str, id: u32) -> BTreeSet<String> {
    let geometry = ObjectGeometry {
        request_id: "r".to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id: id,
        centroid: [0.1, 0.2, 1.0],
        points: vec![[0.1, 0.2, 1.0], [0.2, 0.2, 1.0]],
        plane: [0.0, 0.0, 1.0, -1.0],
        plane_inlier_ratio: 0.9,
        plane_rmse: 0.01,
    };
    let mut paths = paths_of(&geometry_items(root, &[geometry], &style()));
    paths.extend(paths_of(&pose_items(
        root,
        &[object_pose(prompt_name, id)],
        &style(),
    )));
    paths
}

fn pose_comparison_paths(root: &str, prompt_name: &str, id: u32) -> BTreeSet<String> {
    let cmp = PoseComparison {
        request_id: "r".to_string(),
        prompt_name: prompt_name.to_string(),
        instance_id: id,
        dx: 0.01,
        dy: 0.02,
        dz: 0.03,
        distance: 0.037,
    };
    paths_of(&pose_comparison_items(
        root,
        &[cmp],
        &[object_pose(prompt_name, id)],
    ))
}

fn comparison_paths(
    root: &str,
    prompt_a: &str,
    a_id: u32,
    prompt_b: &str,
    b_id: u32,
) -> BTreeSet<String> {
    let cmp = MaskComparison {
        request_id: "r".to_string(),
        prompt_name_a: prompt_a.to_string(),
        instance_id_a: a_id,
        prompt_name_b: prompt_b.to_string(),
        instance_id_b: b_id,
        centroid_a: [10.0, 20.0],
        centroid_b: [13.0, 24.0],
        centroid_dx: 3.0,
        centroid_dy: 4.0,
        centroid_distance: 5.0,
        boundary_hausdorff: 2.0,
        boundary_gap: 1.0,
        non_overlap_pixels: 12,
        overlap_pixels: 30,
        a_pixels: 40,
        b_pixels: 32,
    };
    paths_of(&comparison_items(root, &[cmp]))
}

fn parse_id(s: &str, example: &str) -> u32 {
    s.parse()
        .unwrap_or_else(|_| panic!("id {s:?} is not a u32 in README example {example}"))
}

fn comparison_prompt(part: &str, example: &str) -> String {
    if part == "unnamed_prompt" {
        String::new()
    } else {
        part.strip_prefix("prompt-")
            .unwrap_or_else(|| {
                panic!("comparison prompt {part:?} is neither unnamed_prompt nor prompt-… in {example}")
            })
            .to_string()
    }
}

fn group_paths(root: &str, prompt_name: &str, group: &str, id: u32) -> Option<BTreeSet<String>> {
    match group {
        "instances" => Some(instance_paths(root, prompt_name, id)),
        "objects" => Some(object_paths(root, prompt_name, id)),
        "pose_comparisons" => Some(pose_comparison_paths(root, prompt_name, id)),
        _ => None,
    }
}

fn group_kind(group: &str, unnamed: bool) -> Kind {
    match (group, unnamed) {
        ("instances", false) => Kind::PromptInstance,
        ("instances", true) => Kind::UnnamedInstance,
        ("objects", _) => Kind::Object,
        _ => Kind::PoseComparison,
    }
}

fn generated_for(example: &str) -> (Kind, BTreeSet<String>) {
    let entity_path = rerun::EntityPath::from(example);
    let parts: Vec<_> = entity_path.iter().collect();
    let raw: Vec<&str> = parts.iter().map(|p| p.unescaped_str()).collect();
    let root_of = |end: usize| {
        parts[..end]
            .iter()
            .map(|p| p.escaped_string())
            .collect::<Vec<_>>()
            .join("/")
    };
    for i in 1..raw.len() {
        match raw[i] {
            "comparisons" if raw.len() == i + 6 => {
                let prompt_a = comparison_prompt(raw[i + 1], example);
                let prompt_b = comparison_prompt(raw[i + 3], example);
                let kind = if prompt_a.is_empty() || prompt_b.is_empty() {
                    Kind::UnnamedComparison
                } else {
                    Kind::PromptComparison
                };
                let paths = comparison_paths(
                    &root_of(i),
                    &prompt_a,
                    parse_id(raw[i + 2], example),
                    &prompt_b,
                    parse_id(raw[i + 4], example),
                );
                return (kind, paths);
            }
            "prompts" if raw.len() > i + 3 => {
                if let Some(paths) = group_paths(
                    &root_of(i),
                    raw[i + 1],
                    raw[i + 2],
                    parse_id(raw[i + 3], example),
                ) {
                    return (group_kind(raw[i + 2], false), paths);
                }
            }
            "unnamed_prompt" if raw.len() > i + 2 => {
                if let Some(paths) =
                    group_paths(&root_of(i), "", raw[i + 1], parse_id(raw[i + 2], example))
                {
                    return (group_kind(raw[i + 1], true), paths);
                }
            }
            _ => {}
        }
    }
    panic!("README entity path example {example} matches no scene layout");
}

#[test]
fn readme_lists_entity_path_examples() {
    assert!(
        !fenced_lines(PATH_FENCE).is_empty(),
        "README has no ```{PATH_FENCE} block"
    );
}

#[test]
fn every_readme_entity_path_example_is_generated_by_its_scene_function() {
    for example in fenced_lines(PATH_FENCE) {
        let (_, generated) = generated_for(&example);
        assert!(
            generated.contains(&example),
            "README example {example} not produced; scene function gives {generated:?}"
        );
    }
}

#[test]
fn readme_entity_path_examples_cover_every_layout() {
    let covered: BTreeSet<Kind> = fenced_lines(PATH_FENCE)
        .iter()
        .map(|e| generated_for(e).0)
        .collect();
    for kind in [
        Kind::PromptInstance,
        Kind::UnnamedInstance,
        Kind::Object,
        Kind::PoseComparison,
        Kind::PromptComparison,
        Kind::UnnamedComparison,
    ] {
        assert!(
            covered.contains(&kind),
            "README has no entity path example for {kind:?}"
        );
    }
}

fn parse_label(example: &str) -> (String, u32, f32) {
    let (head, confidence) = example
        .rsplit_once(' ')
        .unwrap_or_else(|| panic!("label example {example:?} has no confidence"));
    let confidence: f32 = confidence
        .parse()
        .unwrap_or_else(|_| panic!("confidence in label example {example:?} is not a number"));
    let (prompt_name, id) = match head.rsplit_once(' ') {
        Some((name, id)) => (name.to_string(), id),
        None => (String::new(), head),
    };
    let id = id
        .strip_prefix('#')
        .unwrap_or_else(|| panic!("label example {example:?} has no #id"));
    (prompt_name, parse_id(id, example), confidence)
}

fn box_label(items: &[LogItem]) -> String {
    items
        .iter()
        .find_map(|i| match &i.primitive {
            Primitive::Boxes2D { labels, .. } => labels.first().cloned(),
            _ => None,
        })
        .expect("segmentation_items gives a Boxes2D label")
}

#[test]
fn every_readme_label_example_is_generated_by_segmentation_items() {
    let examples = fenced_lines(LABEL_FENCE);
    assert!(!examples.is_empty(), "README has no ```{LABEL_FENCE} block");
    for example in &examples {
        let (prompt_name, id, confidence) = parse_label(example);
        let items = segmentation_items("scene", &segmentation(&prompt_name, id, confidence));
        assert_eq!(&box_label(&items), example);
    }
}

#[test]
fn readme_label_examples_cover_named_and_unnamed_prompts() {
    let examples = fenced_lines(LABEL_FENCE);
    assert!(
        examples.iter().any(|e| !e.starts_with('#')),
        "README has no label example with a prompt_name"
    );
    assert!(
        examples.iter().any(|e| e.starts_with('#')),
        "README has no label example for an empty prompt_name"
    );
}
