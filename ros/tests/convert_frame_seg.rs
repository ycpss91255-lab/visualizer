use node_ros::convert::{frame, segmentation, ConvertError};
use ros_env::builtin_interfaces::msg::Time;
use ros_env::sensor_msgs::msg::{CameraInfo, Image, RegionOfInterest};
use ros_env::vision_interfaces::msg::{
    Frame as FrameMsg, Instance as InstanceMsg, RequestHeader, SegmentationResult,
};
use visualizer_core::{
    BBox, ColorImage, Frame, InputError, Instance, Mask, PixelFormat, Segmentation,
};

fn header(request_id: &str, sec: i32, nanosec: u32) -> RequestHeader {
    RequestHeader {
        request_id: request_id.into(),
        stamp: Time { sec, nanosec },
        frame_id: "cam_optical".into(),
    }
}

fn image(width: u32, height: u32, encoding: &str, step: u32, data: Vec<u8>) -> Image {
    Image {
        width,
        height,
        encoding: encoding.into(),
        step,
        data,
        ..Default::default()
    }
}

fn depth(width: u32, height: u32) -> Image {
    image(
        width,
        height,
        "16UC1",
        width * 2,
        vec![0; (width * height * 2) as usize],
    )
}

fn frame_msg(color: Image) -> FrameMsg {
    let (w, h) = (color.width, color.height);
    FrameMsg {
        header: header("req-7", 12, 500_000_000),
        color,
        depth: depth(w, h),
        camera_info: CameraInfo {
            width: w,
            height: h,
            ..Default::default()
        },
    }
}

fn roi(x: u32, y: u32, w: u32, h: u32) -> RegionOfInterest {
    RegionOfInterest {
        x_offset: x,
        y_offset: y,
        width: w,
        height: h,
        do_rectify: false,
    }
}

fn instance_msg(
    instance_id: u32,
    mask: Image,
    bbox: RegionOfInterest,
    confidence: f32,
) -> InstanceMsg {
    InstanceMsg {
        instance_id,
        mask,
        rle: String::new(),
        bbox,
        confidence,
    }
}

fn seg_msg(instances: Vec<InstanceMsg>) -> SegmentationResult {
    SegmentationResult {
        header: header("req-9", 3, 0),
        prompt_name: "bolt".into(),
        instances,
    }
}

fn mono_mask(width: u32, height: u32, data: Vec<u8>) -> Image {
    image(width, height, "mono8", width, data)
}

#[test]
fn frame_rgb8_maps_every_field() {
    let data: Vec<u8> = (0..2 * 3 * 3).map(|v| v as u8).collect();
    let msg = frame_msg(image(2, 3, "rgb8", 6, data.clone()));
    let got = frame(&msg).expect("valid rgb8 frame");
    let want = Frame {
        request_id: "req-7".into(),
        stamp_ns: 12_500_000_000,
        frame_id: "cam_optical".into(),
        color: ColorImage::new(2, 3, PixelFormat::Rgb8, data).unwrap(),
    };
    assert_eq!(got, want);
}

#[test]
fn frame_bgr8_keeps_bgr_format() {
    let data: Vec<u8> = (10..10 + 4 * 2 * 3).map(|v| v as u8).collect();
    let msg = frame_msg(image(4, 2, "bgr8", 12, data.clone()));
    let got = frame(&msg).expect("valid bgr8 frame");
    assert_eq!(
        got.color,
        ColorImage::new(4, 2, PixelFormat::Bgr8, data).unwrap()
    );
}

#[test]
fn frame_mono8_maps_to_mono8() {
    let data = vec![0, 64, 128, 255];
    let msg = frame_msg(image(2, 2, "mono8", 2, data.clone()));
    let got = frame(&msg).expect("valid mono8 frame");
    assert_eq!(
        got.color,
        ColorImage::new(2, 2, PixelFormat::Mono8, data).unwrap()
    );
}

#[test]
fn frame_negative_stamp_sec_combines_with_nanosec() {
    let mut msg = frame_msg(image(1, 1, "mono8", 1, vec![7]));
    msg.header.stamp = Time {
        sec: -1,
        nanosec: 250_000_000,
    };
    let got = frame(&msg).expect("valid frame");
    assert_eq!(got.stamp_ns, -750_000_000);
}

#[test]
fn frame_short_color_data_is_error() {
    let msg = frame_msg(image(2, 2, "rgb8", 6, vec![0; 11]));
    assert_eq!(
        frame(&msg),
        Err(ConvertError::Image {
            field: "color".into(),
            source: InputError::DataLength {
                expected: 12,
                actual: 11,
            },
        })
    );
}

#[test]
fn frame_long_color_data_is_error() {
    let msg = frame_msg(image(2, 2, "mono8", 2, vec![0; 5]));
    assert_eq!(
        frame(&msg),
        Err(ConvertError::Image {
            field: "color".into(),
            source: InputError::DataLength {
                expected: 4,
                actual: 5,
            },
        })
    );
}

#[test]
fn frame_huge_color_size_is_error() {
    let mut msg = frame_msg(image(1, 1, "rgb8", 3, vec![0; 3]));
    msg.color.width = u32::MAX / 3;
    msg.color.height = u32::MAX;
    msg.color.step = u32::MAX;
    assert_eq!(
        frame(&msg),
        Err(ConvertError::Image {
            field: "color".into(),
            source: InputError::DataLength {
                expected: u32::MAX as usize * u32::MAX as usize,
                actual: 3,
            },
        })
    );
}

#[test]
fn frame_padded_color_step_is_error() {
    let msg = frame_msg(image(2, 2, "rgb8", 8, vec![0; 16]));
    assert_eq!(
        frame(&msg),
        Err(ConvertError::Step {
            field: "color".into(),
            expected: 6,
            actual: 8,
        })
    );
}

#[test]
fn frame_short_color_step_is_error() {
    let msg = frame_msg(image(2, 2, "rgb8", 4, vec![0; 8]));
    assert_eq!(
        frame(&msg),
        Err(ConvertError::Step {
            field: "color".into(),
            expected: 6,
            actual: 4,
        })
    );
}

#[test]
fn frame_row_wider_than_u32_is_step_error() {
    let msg = frame_msg(image(u32::MAX, 1, "rgb8", u32::MAX, vec![0; 3]));
    assert_eq!(
        frame(&msg),
        Err(ConvertError::Step {
            field: "color".into(),
            expected: u32::MAX as u64 * 3,
            actual: u32::MAX,
        })
    );
}

#[test]
fn frame_unsupported_color_encoding_is_error() {
    for encoding in ["yuv422", "16UC1", "rgba8", ""] {
        let msg = frame_msg(image(2, 2, encoding, 4, vec![0; 8]));
        assert_eq!(
            frame(&msg),
            Err(ConvertError::UnsupportedEncoding {
                field: "color".into(),
                encoding: encoding.into(),
            }),
            "encoding {encoding:?}"
        );
    }
}

#[test]
fn segmentation_maps_every_field() {
    let mask_a = vec![0, 255, 255, 0, 0, 0];
    let mask_b = vec![255, 0, 0, 0, 255, 255];
    let msg = seg_msg(vec![
        instance_msg(4, mono_mask(3, 2, mask_a.clone()), roi(1, 0, 2, 1), 0.875),
        instance_msg(9, mono_mask(3, 2, mask_b.clone()), roi(0, 0, 3, 2), 0.5),
    ]);
    let got = segmentation(&msg).expect("valid segmentation");
    let want = Segmentation {
        request_id: "req-9".into(),
        prompt_name: "bolt".into(),
        instances: vec![
            Instance {
                instance_id: 4,
                mask: Mask::from_mono8(3, 2, mask_a).unwrap(),
                bbox: BBox {
                    x: 1,
                    y: 0,
                    w: 2,
                    h: 1,
                },
                confidence: 0.875,
            },
            Instance {
                instance_id: 9,
                mask: Mask::from_mono8(3, 2, mask_b).unwrap(),
                bbox: BBox {
                    x: 0,
                    y: 0,
                    w: 3,
                    h: 2,
                },
                confidence: 0.5,
            },
        ],
    };
    assert_eq!(got, want);
}

#[test]
fn segmentation_without_instances_is_empty() {
    let got = segmentation(&seg_msg(Vec::new())).expect("empty result is valid");
    assert_eq!(
        got,
        Segmentation {
            request_id: "req-9".into(),
            prompt_name: "bolt".into(),
            instances: Vec::new(),
        }
    );
}

#[test]
fn segmentation_mask_size_mismatch_is_error() {
    let msg = seg_msg(vec![instance_msg(
        1,
        mono_mask(3, 2, vec![0; 5]),
        roi(0, 0, 1, 1),
        0.9,
    )]);
    assert_eq!(
        segmentation(&msg),
        Err(ConvertError::Image {
            field: "instances[0].mask".into(),
            source: InputError::DataLength {
                expected: 6,
                actual: 5,
            },
        })
    );
}

#[test]
fn segmentation_reports_index_of_bad_mask() {
    let msg = seg_msg(vec![
        instance_msg(1, mono_mask(2, 2, vec![0; 4]), roi(0, 0, 1, 1), 0.9),
        instance_msg(2, mono_mask(2, 2, vec![0; 7]), roi(0, 0, 1, 1), 0.8),
    ]);
    assert_eq!(
        segmentation(&msg),
        Err(ConvertError::Image {
            field: "instances[1].mask".into(),
            source: InputError::DataLength {
                expected: 4,
                actual: 7,
            },
        })
    );
}

#[test]
fn segmentation_padded_mask_step_is_error() {
    let msg = seg_msg(vec![instance_msg(
        1,
        image(3, 2, "mono8", 4, vec![0; 8]),
        roi(0, 0, 1, 1),
        0.9,
    )]);
    assert_eq!(
        segmentation(&msg),
        Err(ConvertError::Step {
            field: "instances[0].mask".into(),
            expected: 3,
            actual: 4,
        })
    );
}

#[test]
fn segmentation_non_mono8_mask_is_error() {
    let msg = seg_msg(vec![instance_msg(
        1,
        image(2, 2, "rgb8", 6, vec![0; 12]),
        roi(0, 0, 1, 1),
        0.9,
    )]);
    assert_eq!(
        segmentation(&msg),
        Err(ConvertError::UnsupportedEncoding {
            field: "instances[0].mask".into(),
            encoding: "rgb8".into(),
        })
    );
}

#[test]
fn segmentation_overflowing_mask_size_is_error() {
    let mut mask = mono_mask(1, 1, vec![0]);
    mask.width = u32::MAX;
    mask.height = u32::MAX;
    let msg = seg_msg(vec![instance_msg(1, mask, roi(0, 0, 1, 1), 0.9)]);
    let got = segmentation(&msg);
    assert!(
        matches!(
            got,
            Err(ConvertError::Image { ref field, .. }) if field == "instances[0].mask"
        ),
        "got {got:?}"
    );
}
