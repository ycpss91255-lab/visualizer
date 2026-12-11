use super::{paths, LogItem, Primitive};
use crate::style::{comparison_point_labels, px_text, COMPARISON_A_COLOR, COMPARISON_B_COLOR};
use crate::{MaskComparison, Point2};

pub fn comparison_items(root: &str, comparisons: &[MaskComparison]) -> Vec<LogItem> {
    comparisons
        .iter()
        .flat_map(|cmp| single_comparison_items(root, cmp))
        .collect()
}

fn single_comparison_items(root: &str, cmp: &MaskComparison) -> Vec<LogItem> {
    let base = paths::comparison(root, cmp.a_id, cmp.b_id);
    let mut items = Vec::with_capacity(3);
    if let Some((c, a, b)) = cmp
        .centroid
        .as_ref()
        .and_then(|c| Some((c, point(&c.a)?, point(&c.b)?)))
    {
        items.push(LogItem::new(
            paths::child(&base, paths::CENTROIDS),
            Primitive::Points2D {
                positions: vec![a, b],
                labels: comparison_point_labels(cmp.a_id, cmp.b_id).to_vec(),
                colors: vec![COMPARISON_A_COLOR, COMPARISON_B_COLOR],
            },
        ));
        items.push(LogItem::new(
            paths::child(&base, paths::LINK),
            Primitive::LineStrips2D {
                strips: vec![vec![a, b]],
                labels: vec![px_text(c.distance)],
                colors: vec![],
            },
        ));
    }
    let summary = summary_text(cmp);
    if !summary.is_empty() {
        items.push(LogItem::new(
            paths::child(&base, paths::SUMMARY),
            Primitive::TextDocument { text: summary },
        ));
    }
    items
}

fn point(p: &Point2) -> Option<[f32; 2]> {
    let v = [p.x as f32, p.y as f32];
    v.iter().all(|c| c.is_finite()).then_some(v)
}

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
