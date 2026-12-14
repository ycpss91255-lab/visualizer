use std::collections::VecDeque;

use ros_env::vision_interfaces::msg::{
    Frame as FrameMsg, MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray,
    PoseComparisonArray, SegmentationResult,
};
use visualizer_core::scene::{self, LogItem};
use visualizer_core::show::{self, ShowConfig};
use visualizer_core::style::Style3D;
use visualizer_core::ObjectPose;

use crate::convert::{self, ConvertError};

pub const IMAGE_ROOT: &str = "camera/image";
pub const SCENE_ROOT: &str = "scene";

#[derive(Debug, Clone)]
pub struct PoseCache {
    capacity: usize,
    groups: VecDeque<(String, Vec<ObjectPose>)>,
}

impl PoseCache {
    pub fn new(capacity: usize) -> Self {
        PoseCache {
            capacity,
            groups: VecDeque::new(),
        }
    }

    pub fn insert(&mut self, poses: Vec<ObjectPose>) {
        for pose in poses {
            match self
                .groups
                .iter_mut()
                .find(|(id, _)| *id == pose.request_id)
            {
                Some((_, group)) => group.push(pose),
                None => {
                    self.groups.push_back((pose.request_id.clone(), vec![pose]));
                    while self.groups.len() > self.capacity {
                        self.groups.pop_front();
                    }
                }
            }
        }
    }

    pub fn get(&self, request_id: &str) -> &[ObjectPose] {
        self.groups
            .iter()
            .find(|(id, _)| id == request_id)
            .map_or(&[], |(_, group)| group.as_slice())
    }

    pub fn request_ids(&self) -> Vec<String> {
        self.groups.iter().map(|(id, _)| id.clone()).collect()
    }
}

#[derive(Debug, Clone)]
pub struct Wiring {
    show: ShowConfig,
    style: Style3D,
    poses: PoseCache,
}

impl Wiring {
    pub fn new(show: ShowConfig, style: Style3D, capacity: usize) -> Self {
        Wiring {
            show,
            style,
            poses: PoseCache::new(capacity),
        }
    }

    fn filtered(&self, items: Vec<LogItem>) -> Vec<LogItem> {
        show::filter_items(items, &self.show)
    }

    pub fn frame(&self, msg: &FrameMsg) -> Result<Vec<LogItem>, ConvertError> {
        let frame = convert::frame(msg)?;
        Ok(self.filtered(scene::frame_items(IMAGE_ROOT, &frame)))
    }

    pub fn segmentation(&self, msg: &SegmentationResult) -> Result<Vec<LogItem>, ConvertError> {
        let seg = convert::segmentation(msg)?;
        Ok(self.filtered(scene::segmentation_items(IMAGE_ROOT, &seg)))
    }

    pub fn mask_comparisons(
        &self,
        msg: &MaskComparisonArray,
    ) -> Result<Vec<LogItem>, ConvertError> {
        let comparisons = convert::mask_comparisons(msg)?;
        Ok(self.filtered(scene::comparison_items(IMAGE_ROOT, &comparisons)))
    }

    pub fn object_geometries(
        &self,
        msg: &ObjectGeometryArray,
    ) -> Result<Vec<LogItem>, ConvertError> {
        let objects = convert::object_geometries(msg)?;
        Ok(self.filtered(scene::geometry_items(SCENE_ROOT, &objects, &self.style)))
    }

    pub fn object_poses(&mut self, msg: &ObjectPoseArray) -> Result<Vec<LogItem>, ConvertError> {
        let poses = convert::object_poses(msg)?;
        let items = self.filtered(scene::pose_items(SCENE_ROOT, &poses, &self.style));
        self.poses.insert(poses);
        Ok(items)
    }

    pub fn pose_comparisons(
        &self,
        msg: &PoseComparisonArray,
    ) -> Result<Vec<LogItem>, ConvertError> {
        let comparisons = convert::pose_comparisons(msg)?;
        let poses = self.poses.get(&msg.header.request_id);
        Ok(self.filtered(scene::pose_comparison_items(
            SCENE_ROOT,
            &comparisons,
            poses,
        )))
    }

    pub fn pose_cache(&self) -> &PoseCache {
        &self.poses
    }
}
