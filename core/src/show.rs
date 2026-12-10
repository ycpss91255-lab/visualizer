use crate::scene::paths::kind_of_path;
use crate::scene::{LogItem, Primitive};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Image,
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

pub fn kind_of(item: &LogItem) -> Option<ItemKind> {
    match item.primitive {
        Primitive::Image { .. } => Some(ItemKind::Image),
        _ => kind_of_path(&item.path),
    }
}

pub fn filter_items(items: Vec<LogItem>, show: &ShowConfig) -> Vec<LogItem> {
    items
        .into_iter()
        .filter(|item| kind_of(item).is_none_or(|kind| show.shows(kind)))
        .collect()
}
