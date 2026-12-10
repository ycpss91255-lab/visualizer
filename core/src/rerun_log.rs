use std::fmt;

use rerun::archetypes::{
    AnnotationContext, Arrows3D, Boxes2D, Image, LineStrips2D, LineStrips3D, Points2D, Points3D,
    SegmentationImage, TextDocument,
};
use rerun::components::ImageFormat;
use rerun::encodings::{ChannelDatatype, ClassDescription, ColorModel as RerunColorModel};
use rerun::{RecordingStream, RecordingStreamError, TimelineName};

use crate::scene::{ColorModel, LogItem, Primitive};

#[derive(Debug)]
pub enum LogError {
    Item {
        path: String,
        source: RecordingStreamError,
    },
    Timeline {
        name: String,
        reason: String,
    },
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

pub fn log_items(rec: &RecordingStream, items: &[LogItem]) -> Result<(), LogError> {
    for item in items {
        log_item(rec, item).map_err(|source| LogError::Item {
            path: item.path.clone(),
            source,
        })?;
    }
    Ok(())
}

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
        Some(i) => rec.set_time_sequence(name, i64::try_from(i).unwrap_or(i64::MAX)),
        None => rec.disable_timeline(name),
    }
    log_items(rec, items)
}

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
