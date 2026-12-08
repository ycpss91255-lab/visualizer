//! visualizer core: converts vision outputs (own types, no ROS — D9) into Rerun display objects.

mod input;
pub mod rerun_log;
pub mod scene;
pub mod style;

pub use input::{BBox, ColorImage, Frame, InputError, Instance, Mask, PixelFormat, Segmentation};
