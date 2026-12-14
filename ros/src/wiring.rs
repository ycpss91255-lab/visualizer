use ros_env::vision_interfaces::msg::{
    Frame as FrameMsg, MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray,
    PoseComparisonArray, SegmentationResult,
};
use visualizer_core::scene::LogItem;
use visualizer_core::show::ShowConfig;
use visualizer_core::style::Style3D;
use visualizer_core::ObjectPose;

use crate::convert::ConvertError;

pub const IMAGE_ROOT: &str = "camera/image";
pub const SCENE_ROOT: &str = "scene";

#[derive(Debug, Clone)]
pub struct PoseCache;

impl PoseCache {
    pub fn new(_capacity: usize) -> Self {
        PoseCache
    }

    pub fn insert(&mut self, _poses: Vec<ObjectPose>) {}

    pub fn get(&self, _request_id: &str) -> &[ObjectPose] {
        &[]
    }

    pub fn request_ids(&self) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Debug, Clone)]
pub struct Wiring;

fn not_implemented() -> ConvertError {
    ConvertError::BigEndian {
        field: String::new(),
    }
}

impl Wiring {
    pub fn new(_show: ShowConfig, _style: Style3D, _capacity: usize) -> Self {
        Wiring
    }

    pub fn frame(&self, _msg: &FrameMsg) -> Result<Vec<LogItem>, ConvertError> {
        Err(not_implemented())
    }

    pub fn segmentation(&self, _msg: &SegmentationResult) -> Result<Vec<LogItem>, ConvertError> {
        Err(not_implemented())
    }

    pub fn mask_comparisons(
        &self,
        _msg: &MaskComparisonArray,
    ) -> Result<Vec<LogItem>, ConvertError> {
        Err(not_implemented())
    }

    pub fn object_geometries(
        &self,
        _msg: &ObjectGeometryArray,
    ) -> Result<Vec<LogItem>, ConvertError> {
        Err(not_implemented())
    }

    pub fn object_poses(&mut self, _msg: &ObjectPoseArray) -> Result<Vec<LogItem>, ConvertError> {
        Err(not_implemented())
    }

    pub fn pose_comparisons(
        &self,
        _msg: &PoseComparisonArray,
    ) -> Result<Vec<LogItem>, ConvertError> {
        Err(not_implemented())
    }

    pub fn pose_cache(&self) -> &PoseCache {
        &PoseCache
    }
}
