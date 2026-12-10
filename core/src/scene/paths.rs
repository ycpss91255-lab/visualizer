//! Entity path layout [暫定]: every path the scene layer emits is built here, and `kind_of_path`
//! parses them back here, so the layout changes in one place. `root` is always chosen by the caller.

use crate::show::ItemKind;

// Group segments (after `root`).
const PROMPTS: &str = "prompts";
const UNNAMED_PROMPT: &str = "unnamed_prompt";
const INSTANCES: &str = "instances";
const COMPARISONS: &str = "comparisons";
const OBJECTS: &str = "objects";
const POSE_COMPARISONS: &str = "pose_comparisons";

// Leaves (after a group's `{id}` segment).
pub const MASK: &str = "mask";
pub const BBOX: &str = "bbox";
pub const CENTROIDS: &str = "centroids";
pub const LINK: &str = "link";
pub const SUMMARY: &str = "summary";
pub const POINTS: &str = "points";
pub const CENTER: &str = "center";
pub const PLANE_OUTLINE: &str = "plane/outline";
pub const PLANE_NORMAL: &str = "plane/normal";
pub const POSE: &str = "pose";
pub const TARGET: &str = "target";
pub const ACTUAL: &str = "actual";
pub const OFFSET: &str = "offset";

pub fn instance(root: &str, prompt_name: &str, id: u32) -> String {
    format!("{root}/{}/{INSTANCES}/{id}", prompt_group(prompt_name))
}

fn prompt_group(prompt_name: &str) -> String {
    if prompt_name.is_empty() {
        UNNAMED_PROMPT.to_string()
    } else {
        format!("{PROMPTS}/{}", escape_part(prompt_name))
    }
}

fn escape_part(part: &str) -> String {
    match part.strip_suffix('\\') {
        Some(head) => format!(
            "{}\\u{{005C}}",
            rerun::EntityPathPart::new(head).escaped_string()
        ),
        None => rerun::EntityPathPart::new(part).escaped_string(),
    }
}

pub fn comparison(root: &str, prompt_a: &str, a_id: u32, prompt_b: &str, b_id: u32) -> String {
    format!(
        "{root}/{COMPARISONS}/{}/{a_id}-{}/{b_id}",
        escape_prompt(prompt_a),
        escape_prompt(prompt_b)
    )
}

fn escape_prompt(prompt_name: &str) -> String {
    if prompt_name.is_empty() {
        return "_".to_string();
    }
    let mut out = String::with_capacity(prompt_name.len());
    for b in prompt_name.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn object(root: &str, id: u32) -> String {
    format!("{root}/{OBJECTS}/{id}")
}

pub fn pose_comparison(root: &str, id: u32) -> String {
    format!("{root}/{POSE_COMPARISONS}/{id}")
}

/// `{base}/{leaf}`, e.g. `child(base, MASK)`, `child(base, PLANE_OUTLINE)`.
pub fn child(base: &str, leaf: &str) -> String {
    format!("{base}/{leaf}")
}

/// Kind of an item from its path, by the layout above (read from the end, so any `root` works).
/// Paths this module does not build → `None`. The image item sits at `root` itself and has no
/// recognisable path; the caller classifies it by its primitive.
pub(crate) fn kind_of_path(path: &str) -> Option<ItemKind> {
    let segments: Vec<&str> = path.split('/').collect();
    if is_comparison(&segments) {
        return Some(ItemKind::MaskComparison);
    }
    // Try leaves of one and of two segments (`plane/outline`).
    for leaf_len in [0, 1, 2] {
        let Some(split) = segments.len().checked_sub(leaf_len + 2) else {
            continue;
        };
        let (group, id) = (segments[split], segments[split + 1]);
        let leaf = segments[split + 2..].join("/");
        let kind = match (group, leaf.as_str()) {
            (INSTANCES, "") if is_id(id) => ItemKind::Mask, // annotation context of the mask
            (INSTANCES, MASK) if is_id(id) => ItemKind::Mask,
            (INSTANCES, BBOX) if is_id(id) => ItemKind::Box,
            (OBJECTS, POINTS) if is_id(id) => ItemKind::PointCloud,
            (OBJECTS, CENTER) if is_id(id) => ItemKind::Center,
            (OBJECTS, PLANE_OUTLINE | PLANE_NORMAL) if is_id(id) => ItemKind::Plane,
            (OBJECTS, POSE) if is_id(id) => ItemKind::Pose,
            (POSE_COMPARISONS, TARGET | ACTUAL | OFFSET | SUMMARY) if is_id(id) => {
                ItemKind::PoseComparison
            }
            _ => continue,
        };
        return Some(kind);
    }
    None
}

fn is_comparison(segments: &[&str]) -> bool {
    let [.., group, prompt_a, a_and_prompt_b, b, leaf] = segments else {
        return false;
    };
    *group == COMPARISONS
        && is_escaped_prompt(prompt_a)
        && a_and_prompt_b
            .split_once('-')
            .is_some_and(|(a, prompt_b)| is_id(a) && is_escaped_prompt(prompt_b))
        && is_id(b)
        && matches!(*leaf, CENTROIDS | LINK | SUMMARY)
}

fn is_escaped_prompt(s: &str) -> bool {
    s == "_"
        || (!s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'%'))
}

fn is_id(s: &str) -> bool {
    s.parse::<u32>().is_ok()
}
