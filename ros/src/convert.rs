use ros_env::vision_interfaces::msg::{Frame as FrameMsg, SegmentationResult};
use visualizer_core::{Frame, InputError, Segmentation};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertError {
    UnsupportedEncoding {
        field: String,
        encoding: String,
    },
    Step {
        field: String,
        expected: u64,
        actual: u32,
    },
    Image {
        field: String,
        source: InputError,
    },
}

pub fn frame(_msg: &FrameMsg) -> Result<Frame, ConvertError> {
    Err(ConvertError::UnsupportedEncoding {
        field: String::new(),
        encoding: String::new(),
    })
}

pub fn segmentation(_msg: &SegmentationResult) -> Result<Segmentation, ConvertError> {
    Err(ConvertError::UnsupportedEncoding {
        field: String::new(),
        encoding: String::new(),
    })
}
