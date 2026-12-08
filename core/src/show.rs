//! What to show (D38) [暫定]: per-kind switches applied to scene items before logging.

use crate::scene::paths::kind_of_path;
use crate::scene::{LogItem, Primitive};

/// One switch per item kind. No `Default`: values come from parameters (README: default all on).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowConfig {
    pub image: bool,
    pub masks: bool,
    pub boxes: bool,
    pub mask_comparisons: bool,
    pub point_clouds: bool,
    pub centers: bool,
    pub planes: bool,
    pub poses: bool,
    pub pose_comparisons: bool,
}

/// Kind of a scene item, one per `ShowConfig` switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Image,
    /// The mask image and the annotation context that colours it.
    Mask,
    Box,
    MaskComparison,
    PointCloud,
    Center,
    Plane,
    Pose,
    PoseComparison,
}

impl ShowConfig {
    /// Whether items of `kind` are shown.
    pub fn shows(&self, kind: ItemKind) -> bool {
        match kind {
            ItemKind::Image => self.image,
            ItemKind::Mask => self.masks,
            ItemKind::Box => self.boxes,
            ItemKind::MaskComparison => self.mask_comparisons,
            ItemKind::PointCloud => self.point_clouds,
            ItemKind::Center => self.centers,
            ItemKind::Plane => self.planes,
            ItemKind::Pose => self.poses,
            ItemKind::PoseComparison => self.pose_comparisons,
        }
    }
}

/// Kind of `item`: the frame image by its primitive (it sits at the caller's root), everything else
/// by the entity path layout in `scene::paths`. Unknown → `None`.
pub fn kind_of(item: &LogItem) -> Option<ItemKind> {
    match item.primitive {
        Primitive::Image { .. } => Some(ItemKind::Image),
        _ => kind_of_path(&item.path),
    }
}

/// Keeps the items whose kind is switched on, in order; items of unknown kind are always kept.
pub fn filter_items(items: Vec<LogItem>, show: &ShowConfig) -> Vec<LogItem> {
    items
        .into_iter()
        .filter(|item| kind_of(item).is_none_or(|kind| show.shows(kind)))
        .collect()
}
