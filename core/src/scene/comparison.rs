//! `MaskComparison` → centroids, connecting line and a metrics summary (pixels, image coords).

use super::{paths, LogItem, Primitive};
use crate::style::{object_color, object_text, px_text};
use crate::MaskComparison;

pub fn comparison_items(root: &str, comparisons: &[MaskComparison]) -> Vec<LogItem> {
    comparisons
        .iter()
        .flat_map(|cmp| single_comparison_items(root, cmp))
        .collect()
}

fn single_comparison_items(root: &str, cmp: &MaskComparison) -> Vec<LogItem> {
    let base = paths::comparison(
        root,
        &cmp.prompt_name_a,
        cmp.instance_id_a,
        &cmp.prompt_name_b,
        cmp.instance_id_b,
    );
    let mut items = Vec::with_capacity(3);
    if let (Some(a), Some(b)) = (point(cmp.centroid_a), point(cmp.centroid_b)) {
        items.push(LogItem::new(
            paths::child(&base, paths::CENTROIDS),
            Primitive::Points2D {
                positions: vec![a, b],
                labels: vec![
                    object_text(&cmp.prompt_name_a, cmp.instance_id_a),
                    object_text(&cmp.prompt_name_b, cmp.instance_id_b),
                ],
                colors: vec![
                    object_color(&cmp.prompt_name_a, cmp.instance_id_a),
                    object_color(&cmp.prompt_name_b, cmp.instance_id_b),
                ],
            },
        ));
        items.push(LogItem::new(
            paths::child(&base, paths::LINK),
            Primitive::LineStrips2D {
                strips: vec![vec![a, b]],
                labels: vec![px_text(cmp.centroid_distance)],
                colors: vec![],
            },
        ));
    }
    items.push(LogItem::new(
        paths::child(&base, paths::SUMMARY),
        Primitive::TextDocument {
            text: summary_text(cmp),
        },
    ));
    items
}

fn point(p: [f64; 2]) -> Option<[f32; 2]> {
    let v = [p[0] as f32, p[1] as f32];
    v.iter().all(|c| c.is_finite()).then_some(v)
}

fn summary_text(cmp: &MaskComparison) -> String {
    let lengths = [
        ("dx", cmp.centroid_dx),
        ("dy", cmp.centroid_dy),
        ("distance", cmp.centroid_distance),
        ("hausdorff", cmp.boundary_hausdorff),
        ("gap", cmp.boundary_gap),
    ];
    let counts = [
        ("non_overlap", cmp.non_overlap_pixels),
        ("overlap", cmp.overlap_pixels),
        ("a_pixels", cmp.a_pixels),
        ("b_pixels", cmp.b_pixels),
    ];
    let lines: Vec<String> = lengths
        .iter()
        .filter(|(_, v)| !v.is_nan())
        .map(|(name, v)| format!("{name}: {}", px_text(*v)))
        .chain(
            counts
                .iter()
                .filter(|(_, n)| *n >= 0)
                .map(|(name, n)| format!("{name}: {n}")),
        )
        .collect();
    if lines.is_empty() {
        "(no metrics)".to_string()
    } else {
        lines.join("\n")
    }
}
