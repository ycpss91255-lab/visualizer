use ros_env::builtin_interfaces::msg::Time;
use ros_env::geometry_msgs::msg::Point;
use ros_env::sensor_msgs::msg::{Image, PointCloud2};
use ros_env::vision_interfaces::msg::{
    Frame as FrameMsg, Instance as InstanceMsg, MaskComparison as MaskComparisonMsg,
    MaskComparisonArray, ObjectGeometry as ObjectGeometryMsg, ObjectGeometryArray,
    ObjectPose as ObjectPoseMsg, ObjectPoseArray, PoseComparison as PoseComparisonMsg,
    PoseComparisonArray, SegmentationResult,
};
use visualizer_core::{
    BBox, ColorImage, Frame, InputError, Instance, Mask, MaskComparison, ObjectGeometry,
    ObjectPose, PixelFormat, PoseComparison, Segmentation,
};

const FLOAT32: u8 = 7;
const FLOAT32_SIZE: u64 = 4;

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

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConvertError::UnsupportedEncoding { field, encoding } => write!(
                f,
                "{field}: unsupported encoding {encoding:?} (expected rgb8, bgr8 or mono8)"
            ),
            ConvertError::Step {
                field,
                expected,
                actual,
            } => write!(f, "{field}: step must be {expected} bytes, got {actual}"),
            ConvertError::Image { field, source } => write!(f, "{field}: {source}"),
            ConvertError::BigEndian { field } => {
                write!(f, "{field}: big-endian point data is not supported")
            }
            ConvertError::MissingPointField { field, name } => {
                write!(f, "{field}: missing point field {name:?}")
            }
            ConvertError::PointFieldType {
                field,
                name,
                datatype,
                count,
            } => write!(
                f,
                "{field}: point field {name:?} must be one FLOAT32, got datatype {datatype} with count {count}"
            ),
            ConvertError::PointFieldOffset {
                field,
                name,
                offset,
                point_step,
            } => write!(
                f,
                "{field}: point field {name:?} at offset {offset} does not fit in point_step {point_step}"
            ),
            ConvertError::DataLength {
                field,
                expected,
                actual,
            } => write!(f, "{field}: data must be {expected} bytes, got {actual}"),
        }
    }
}

impl std::error::Error for ConvertError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConvertError::Image { source, .. } => Some(source),
            _ => None,
        }
    }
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

fn xy(p: &Point) -> [f64; 2] {
    [p.x, p.y]
}

fn xyz(p: &Point) -> [f64; 3] {
    [p.x, p.y, p.z]
}

fn mask_comparison(request_id: &str, msg: &MaskComparisonMsg) -> MaskComparison {
    MaskComparison {
        request_id: request_id.into(),
        prompt_name_a: msg.prompt_name_a.clone(),
        instance_id_a: msg.instance_id_a,
        prompt_name_b: msg.prompt_name_b.clone(),
        instance_id_b: msg.instance_id_b,
        centroid_a: xy(&msg.centroid_a),
        centroid_b: xy(&msg.centroid_b),
        centroid_dx: msg.centroid_dx,
        centroid_dy: msg.centroid_dy,
        centroid_distance: msg.centroid_distance,
        boundary_hausdorff: msg.boundary_hausdorff,
        boundary_gap: msg.boundary_gap,
        non_overlap_pixels: msg.non_overlap_pixels,
        overlap_pixels: msg.overlap_pixels,
        a_pixels: msg.a_pixels,
        b_pixels: msg.b_pixels,
    }
}

pub fn mask_comparisons(msg: &MaskComparisonArray) -> Result<Vec<MaskComparison>, ConvertError> {
    Ok(msg
        .comparisons
        .iter()
        .map(|c| mask_comparison(&msg.header.request_id, c))
        .collect())
}

fn xyz_offset(field: &str, cloud: &PointCloud2, name: &str) -> Result<usize, ConvertError> {
    let f = cloud
        .fields
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| ConvertError::MissingPointField {
            field: field.into(),
            name: name.into(),
        })?;
    if f.datatype != FLOAT32 || f.count != 1 {
        return Err(ConvertError::PointFieldType {
            field: field.into(),
            name: name.into(),
            datatype: f.datatype,
            count: f.count,
        });
    }
    if u64::from(f.offset) + FLOAT32_SIZE > u64::from(cloud.point_step) {
        return Err(ConvertError::PointFieldOffset {
            field: field.into(),
            name: name.into(),
            offset: f.offset,
            point_step: cloud.point_step,
        });
    }
    Ok(f.offset as usize)
}

fn read_f32(data: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

fn points(field: &str, cloud: &PointCloud2) -> Result<Vec<[f32; 3]>, ConvertError> {
    if cloud.width == 0 || cloud.height == 0 {
        return Ok(Vec::new());
    }
    if cloud.is_bigendian {
        return Err(ConvertError::BigEndian {
            field: field.into(),
        });
    }
    let offsets = [
        xyz_offset(field, cloud, "x")?,
        xyz_offset(field, cloud, "y")?,
        xyz_offset(field, cloud, "z")?,
    ];
    let row = u64::from(cloud.width) * u64::from(cloud.point_step);
    if row != u64::from(cloud.row_step) {
        return Err(ConvertError::Step {
            field: field.into(),
            expected: row,
            actual: cloud.row_step,
        });
    }
    let expected = row * u64::from(cloud.height);
    let actual = cloud.data.len();
    if expected != actual as u64 {
        return Err(ConvertError::DataLength {
            field: field.into(),
            expected,
            actual,
        });
    }
    Ok(cloud
        .data
        .chunks_exact(cloud.point_step as usize)
        .map(|p| offsets.map(|o| read_f32(p, o)))
        .collect())
}

fn object_geometry(
    request_id: &str,
    index: usize,
    msg: &ObjectGeometryMsg,
) -> Result<ObjectGeometry, ConvertError> {
    Ok(ObjectGeometry {
        request_id: request_id.into(),
        prompt_name: msg.prompt_name.clone(),
        instance_id: msg.instance_id,
        centroid: xyz(&msg.centroid),
        points: points(&format!("geometries[{index}].points"), &msg.points)?,
        plane: msg.plane.coef,
        plane_inlier_ratio: msg.plane_inlier_ratio,
        plane_rmse: msg.plane_rmse,
    })
}

pub fn object_geometries(msg: &ObjectGeometryArray) -> Result<Vec<ObjectGeometry>, ConvertError> {
    msg.geometries
        .iter()
        .enumerate()
        .map(|(index, g)| object_geometry(&msg.header.request_id, index, g))
        .collect()
}

fn object_pose(request_id: &str, msg: &ObjectPoseMsg) -> ObjectPose {
    let q = &msg.pose.orientation;
    ObjectPose {
        request_id: request_id.into(),
        prompt_name: msg.prompt_name.clone(),
        instance_id: msg.instance_id,
        position: xyz(&msg.pose.position),
        orientation: [q.x, q.y, q.z, q.w],
        normal: [msg.normal.x, msg.normal.y, msg.normal.z],
    }
}

pub fn object_poses(msg: &ObjectPoseArray) -> Result<Vec<ObjectPose>, ConvertError> {
    Ok(msg
        .poses
        .iter()
        .map(|p| object_pose(&msg.header.request_id, p))
        .collect())
}

fn pose_comparison(request_id: &str, msg: &PoseComparisonMsg) -> PoseComparison {
    PoseComparison {
        request_id: request_id.into(),
        prompt_name: msg.prompt_name.clone(),
        instance_id: msg.instance_id,
        dx: msg.dx,
        dy: msg.dy,
        dz: msg.dz,
        distance: msg.distance,
    }
}

pub fn pose_comparisons(msg: &PoseComparisonArray) -> Result<Vec<PoseComparison>, ConvertError> {
    Ok(msg
        .comparisons
        .iter()
        .map(|c| pose_comparison(&msg.header.request_id, c))
        .collect())
}
