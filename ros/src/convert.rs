use ros_env::builtin_interfaces::msg::Time;
use ros_env::sensor_msgs::msg::Image;
use ros_env::vision_interfaces::msg::{
    Frame as FrameMsg, Instance as InstanceMsg, MaskComparisonArray, ObjectGeometryArray,
    ObjectPoseArray, PoseComparisonArray, SegmentationResult,
};
use visualizer_core::{
    BBox, ColorImage, Frame, InputError, Instance, Mask, MaskComparison, ObjectGeometry,
    ObjectPose, PixelFormat, PoseComparison, Segmentation,
};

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
    BigEndian {
        field: String,
    },
    MissingPointField {
        field: String,
        name: String,
    },
    PointFieldType {
        field: String,
        name: String,
        datatype: u8,
        count: u32,
    },
    PointFieldOffset {
        field: String,
        name: String,
        offset: u32,
        point_step: u32,
    },
    DataLength {
        field: String,
        expected: u64,
        actual: usize,
    },
}

fn pixel_format(encoding: &str) -> Option<PixelFormat> {
    match encoding {
        "rgb8" => Some(PixelFormat::Rgb8),
        "bgr8" => Some(PixelFormat::Bgr8),
        "mono8" => Some(PixelFormat::Mono8),
        _ => None,
    }
}

fn channels(format: PixelFormat) -> u64 {
    match format {
        PixelFormat::Rgb8 | PixelFormat::Bgr8 => 3,
        PixelFormat::Mono8 => 1,
    }
}

fn check_step(field: &str, img: &Image, format: PixelFormat) -> Result<(), ConvertError> {
    let expected = u64::from(img.width) * channels(format);
    if expected == u64::from(img.step) {
        Ok(())
    } else {
        Err(ConvertError::Step {
            field: field.into(),
            expected,
            actual: img.step,
        })
    }
}

fn unsupported(field: &str, img: &Image) -> ConvertError {
    ConvertError::UnsupportedEncoding {
        field: field.into(),
        encoding: img.encoding.clone(),
    }
}

fn image_error(field: &str) -> impl FnOnce(InputError) -> ConvertError + '_ {
    move |source| ConvertError::Image {
        field: field.into(),
        source,
    }
}

fn color_image(field: &str, img: &Image) -> Result<ColorImage, ConvertError> {
    let format = pixel_format(&img.encoding).ok_or_else(|| unsupported(field, img))?;
    check_step(field, img, format)?;
    ColorImage::new(img.width, img.height, format, img.data.clone()).map_err(image_error(field))
}

fn mask(field: &str, img: &Image) -> Result<Mask, ConvertError> {
    if pixel_format(&img.encoding) != Some(PixelFormat::Mono8) {
        return Err(unsupported(field, img));
    }
    check_step(field, img, PixelFormat::Mono8)?;
    Mask::from_mono8(img.width, img.height, img.data.clone()).map_err(image_error(field))
}

fn stamp_ns(stamp: &Time) -> i64 {
    i64::from(stamp.sec) * 1_000_000_000 + i64::from(stamp.nanosec)
}

fn instance(index: usize, msg: &InstanceMsg) -> Result<Instance, ConvertError> {
    Ok(Instance {
        instance_id: msg.instance_id,
        mask: mask(&format!("instances[{index}].mask"), &msg.mask)?,
        bbox: BBox {
            x: msg.bbox.x_offset,
            y: msg.bbox.y_offset,
            w: msg.bbox.width,
            h: msg.bbox.height,
        },
        confidence: msg.confidence,
    })
}

pub fn frame(msg: &FrameMsg) -> Result<Frame, ConvertError> {
    Ok(Frame {
        request_id: msg.header.request_id.clone(),
        stamp_ns: stamp_ns(&msg.header.stamp),
        frame_id: msg.header.frame_id.clone(),
        color: color_image("color", &msg.color)?,
    })
}

pub fn segmentation(msg: &SegmentationResult) -> Result<Segmentation, ConvertError> {
    let instances = msg
        .instances
        .iter()
        .enumerate()
        .map(|(index, inst)| instance(index, inst))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Segmentation {
        request_id: msg.header.request_id.clone(),
        prompt_name: msg.prompt_name.clone(),
        instances,
    })
}

pub fn mask_comparisons(_msg: &MaskComparisonArray) -> Result<Vec<MaskComparison>, ConvertError> {
    Err(ConvertError::BigEndian {
        field: String::new(),
    })
}

pub fn object_geometries(_msg: &ObjectGeometryArray) -> Result<Vec<ObjectGeometry>, ConvertError> {
    Err(ConvertError::BigEndian {
        field: String::new(),
    })
}

pub fn object_poses(_msg: &ObjectPoseArray) -> Result<Vec<ObjectPose>, ConvertError> {
    Err(ConvertError::BigEndian {
        field: String::new(),
    })
}

pub fn pose_comparisons(_msg: &PoseComparisonArray) -> Result<Vec<PoseComparison>, ConvertError> {
    Err(ConvertError::BigEndian {
        field: String::new(),
    })
}
