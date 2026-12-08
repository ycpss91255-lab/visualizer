//! `MaskComparison` → centroids, connecting line and a metrics summary (pixels, image coords).

use super::{paths, LogItem, Primitive};
use crate::style::{comparison_point_labels, px_text, COMPARISON_A_COLOR, COMPARISON_B_COLOR};
use crate::{MaskComparison, Point2};

/// Per comparison, in input order: centroids + link (only if `centroid` is Some), then summary.
pub fn comparison_items(root: &str, comparisons: &[MaskComparison]) -> Vec<LogItem> {
    comparisons.iter().flat_map(|cmp| single_comparison_items(root, cmp)).collect()
}

fn single_comparison_items(root: &str, cmp: &MaskComparison) -> Vec<LogItem> {
    let base = paths::comparison(root, cmp.a_id, cmp.b_id);
    let mut items = Vec::with_capacity(3);
    if let Some(c) = &cmp.centroid {
        let (a, b) = (point(&c.a), point(&c.b));
        items.push(LogItem::new(
            paths::child(&base, "centroids"),
            Primitive::Points2D {
                positions: vec![a, b],
                labels: comparison_point_labels(cmp.a_id, cmp.b_id).to_vec(),
                colors: vec![COMPARISON_A_COLOR, COMPARISON_B_COLOR],
            },
        ));
        items.push(LogItem::new(
            paths::child(&base, "link"),
            Primitive::LineStrips2D { strips: vec![vec![a, b]], labels: vec![px_text(c.distance)], colors: vec![] },
        ));
    }
    items.push(LogItem::new(paths::child(&base, "summary"), Primitive::TextDocument { text: summary_text(cmp) }));
    items
}

fn point(p: &Point2) -> [f32; 2] {
    [p.x as f32, p.y as f32]
}

/// One line per provided metric, fixed order; `None` metrics omitted.
fn summary_text(cmp: &MaskComparison) -> String {
    let mut lines = Vec::new();
    if let Some(c) = &cmp.centroid {
        lines.push(format!("dx: {}", px_text(c.dx)));
        lines.push(format!("dy: {}", px_text(c.dy)));
        lines.push(format!("distance: {}", px_text(c.distance)));
    }
    if let Some(d) = cmp.boundary_distance {
        lines.push(format!("boundary_distance: {}", px_text(d)));
    }
    if let Some(n) = cmp.non_overlap_pixels {
        lines.push(format!("non_overlap_pixels: {n}"));
    }
    lines.join("\n")
}
