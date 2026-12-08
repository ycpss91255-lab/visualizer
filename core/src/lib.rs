//! visualizer core: converts vision outputs (own types, no ROS — D9) into Rerun display objects.

mod input;
pub mod rerun_log;
pub mod scene;
pub mod serve;
pub mod show;
pub mod style;
pub mod timeline;
mod vec3;

pub use input::{
    BBox, CentroidDelta, ColorImage, Frame, InputError, Instance, Mask, MaskComparison,
    ObjectGeometry, ObjectPose, PixelFormat, Plane, Point2, PoseComparison, Segmentation,
};
