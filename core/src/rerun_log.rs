//! Rerun mapping layer: logs scene `LogItem`s to a `RecordingStream`.
//! The only part of the core that depends on the `rerun` crate.

use std::fmt;

use rerun::archetypes::{
    AnnotationContext, Arrows3D, Boxes2D, Image, LineStrips2D, LineStrips3D, Points2D, Points3D,
    SegmentationImage, TextDocument,
};
use rerun::components::ImageFormat;
use rerun::encodings::{ChannelDatatype, ClassDescription, ColorModel as RerunColorModel};
use rerun::{RecordingStream, RecordingStreamError, TimelineName};

use crate::scene::{ColorModel, LogItem, Primitive};

/// Logging to Rerun failed.
#[derive(Debug)]
pub enum LogError {
    /// Logging the item at `path` failed.
    Item {
        path: String,
        source: RecordingStreamError,
    },
    /// The timeline name is not valid (e.g. empty).
    Timeline { name: String, reason: String },
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogError::Item { path, source } => write!(f, "failed to log entity {path}: {source}"),
            LogError::Timeline { name, reason } => {
                write!(f, "invalid timeline name {name:?}: {reason}")
            }
        }
    }
}

impl std::error::Error for LogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LogError::Item { source, .. } => Some(source),
            LogError::Timeline { .. } => None,
        }
    }
}

/// Logs each item as one row at its entity path, in order; stops at the first failure.
pub fn log_items(rec: &RecordingStream, items: &[LogItem]) -> Result<(), LogError> {
    for item in items {
        log_item(rec, item).map_err(|source| LogError::Item {
            path: item.path.clone(),
            source,
        })?;
    }
    Ok(())
}

/// Like `log_items`, all at one point of the sequence `timeline`: `Some(i)` → value `i`;
/// `None` → the timeline is disabled for these items (logged with log time only).
pub fn log_items_at(
    rec: &RecordingStream,
    timeline: &str,
    index: Option<u64>,
    items: &[LogItem],
) -> Result<(), LogError> {
    let name = TimelineName::try_new(timeline).map_err(|e| LogError::Timeline {
        name: timeline.to_string(),
        reason: e.to_string(),
    })?;
    match index {
        // Rerun sequence values are i64; indices beyond i64::MAX cannot occur in practice, saturate.
        Some(i) => rec.set_time_sequence(name, i64::try_from(i).unwrap_or(i64::MAX)),
        None => rec.disable_timeline(name),
    }
    log_items(rec, items)
}

/// Appends the shared `labels` / `colors` fields to an archetype builder, identically for every variant
/// that has them. An empty vector sends no component at all (Rerun then uses its defaults).
macro_rules! with_labels_and_colors {
    ($archetype:expr, $labels:expr, $colors:expr) => {{
        let mut archetype = $archetype;
        if !$labels.is_empty() {
            archetype = archetype.with_labels($labels.iter().map(String::as_str));
        }
        if !$colors.is_empty() {
            archetype = archetype.with_colors($colors.iter().copied());
        }
        archetype
    }};
}

/// One `rec.log` call per item; every non-empty field of the `Primitive` is sent.
fn log_item(rec: &RecordingStream, item: &LogItem) -> Result<(), RecordingStreamError> {
    let path = item.path.as_str();
    match &item.primitive {
        Primitive::Image {
            width,
            height,
            color_model,
            data,
        } => rec.log(
            path,
            &Image::from_color_model_and_bytes(
                data.clone(),
                [*width, *height],
                rerun_color_model(*color_model),
                ChannelDatatype::U8,
            ),
        ),
        Primitive::SegmentationImage {
            width,
            height,
            class_ids,
        } => rec.log(
            path,
            &SegmentationImage::new(
                class_ids.clone(),
                ImageFormat::segmentation([*width, *height], ChannelDatatype::U8),
            ),
        ),
        Primitive::AnnotationContext {
            class_id,
            label,
            color,
        } => rec.log(
            path,
            &AnnotationContext::new([ClassDescription::from((
                *class_id,
                label.as_str(),
                (*color).into(),
            ))]),
        ),
        Primitive::TextDocument { text } => rec.log(path, &TextDocument::new(text.as_str())),
        Primitive::Boxes2D {
            mins,
            sizes,
            labels,
            colors,
        } => rec.log(
            path,
            &with_labels_and_colors!(
                Boxes2D::from_mins_and_sizes(mins.iter().copied(), sizes.iter().copied()),
                labels,
                colors
            ),
        ),
        Primitive::Points2D {
            positions,
            labels,
            colors,
        } => rec.log(
            path,
            &with_labels_and_colors!(Points2D::new(positions.iter().copied()), labels, colors),
        ),
        Primitive::LineStrips2D {
            strips,
            labels,
            colors,
        } => rec.log(
            path,
            &with_labels_and_colors!(LineStrips2D::new(strips.iter().cloned()), labels, colors),
        ),
        Primitive::Points3D {
            positions,
            labels,
            colors,
        } => rec.log(
            path,
            &with_labels_and_colors!(Points3D::new(positions.iter().copied()), labels, colors),
        ),
        Primitive::LineStrips3D {
            strips,
            labels,
            colors,
        } => rec.log(
            path,
            &with_labels_and_colors!(LineStrips3D::new(strips.iter().cloned()), labels, colors),
        ),
        Primitive::Arrows3D {
            origins,
            vectors,
            labels,
            colors,
        } => rec.log(
            path,
            &with_labels_and_colors!(
                Arrows3D::from_vectors(vectors.iter().copied())
                    .with_origins(origins.iter().copied()),
                labels,
                colors
            ),
        ),
    }
}

fn rerun_color_model(model: ColorModel) -> RerunColorModel {
    match model {
        ColorModel::Rgb => RerunColorModel::RGB,
        ColorModel::Bgr => RerunColorModel::BGR,
        ColorModel::L => RerunColorModel::L,
    }
}
