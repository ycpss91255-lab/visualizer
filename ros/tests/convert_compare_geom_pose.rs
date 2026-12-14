use node_ros::convert::{
    mask_comparisons, object_geometries, object_poses, pose_comparisons, ConvertError,
};
use ros_env::builtin_interfaces::msg::Time;
use ros_env::geometry_msgs::msg::{Point, Pose, Quaternion, Vector3};
use ros_env::sensor_msgs::msg::{PointCloud2, PointField};
use ros_env::shape_msgs::msg::Plane;
use ros_env::vision_interfaces::msg::{
    MaskComparison as MaskComparisonMsg, MaskComparisonArray, ObjectGeometry as ObjectGeometryMsg,
    ObjectGeometryArray, ObjectPose as ObjectPoseMsg, ObjectPoseArray,
    PoseComparison as PoseComparisonMsg, PoseComparisonArray, RequestHeader,
};
use visualizer_core::{MaskComparison, ObjectGeometry, ObjectPose, PoseComparison};

const FLOAT32: u8 = 7;
const FLOAT64: u8 = 8;

fn header(request_id: &str) -> RequestHeader {
    RequestHeader {
        request_id: request_id.into(),
        stamp: Time { sec: 5, nanosec: 0 },
        frame_id: "cam_optical".into(),
    }
}

fn point(x: f64, y: f64, z: f64) -> Point {
    Point { x, y, z }
}

fn mask_cmp_msg(prompt_a: &str, id_a: u32, prompt_b: &str, id_b: u32) -> MaskComparisonMsg {
    MaskComparisonMsg {
        prompt_name_a: prompt_a.into(),
        instance_id_a: id_a,
        prompt_name_b: prompt_b.into(),
        instance_id_b: id_b,
        centroid_a: point(10.5, 20.25, 0.0),
        centroid_b: point(13.5, 16.25, 0.0),
        centroid_dx: 3.0,
        centroid_dy: -4.0,
        centroid_distance: 5.0,
        boundary_hausdorff: 7.5,
        boundary_gap: 1.25,
        non_overlap_pixels: 120,
        overlap_pixels: 380,
        a_pixels: 450,
        b_pixels: 430,
    }
}

fn float_field(name: &str, offset: u32) -> PointField {
    PointField {
        name: name.into(),
        offset,
        datatype: FLOAT32,
        count: 1,
    }
}

fn xyz_fields() -> Vec<PointField> {
    vec![
        float_field("x", 0),
        float_field("y", 4),
        float_field("z", 8),
    ]
}

fn cloud(
    width: u32,
    height: u32,
    fields: Vec<PointField>,
    point_step: u32,
    data: Vec<u8>,
) -> PointCloud2 {
    PointCloud2 {
        height,
        width,
        fields,
        is_bigendian: false,
        point_step,
        row_step: width * point_step,
        data,
        is_dense: false,
        ..Default::default()
    }
}

fn packed(points: &[[f32; 3]]) -> Vec<u8> {
    points
        .iter()
        .flat_map(|p| p.iter().flat_map(|c| c.to_le_bytes()))
        .collect()
}

fn xyz_cloud(points: &[[f32; 3]]) -> PointCloud2 {
    cloud(points.len() as u32, 1, xyz_fields(), 12, packed(points))
}

fn geometry_msg(prompt_name: &str, instance_id: u32, points: PointCloud2) -> ObjectGeometryMsg {
    ObjectGeometryMsg {
        prompt_name: prompt_name.into(),
        instance_id,
        centroid: point(0.125, -0.25, 0.75),
        points,
        plane: Plane {
            coef: [0.0, 0.0, 1.0, -0.75],
        },
        plane_inlier_ratio: 0.875,
        plane_rmse: 0.002,
    }
}

fn geometry_array(geometries: Vec<ObjectGeometryMsg>) -> ObjectGeometryArray {
    ObjectGeometryArray {
        header: header("req-geo"),
        geometries,
    }
}

fn pose_msg(prompt_name: &str, instance_id: u32) -> ObjectPoseMsg {
    ObjectPoseMsg {
        prompt_name: prompt_name.into(),
        instance_id,
        pose: Pose {
            position: point(0.5, -0.125, 1.25),
            orientation: Quaternion {
                x: 0.0,
                y: 0.0,
                z: 0.6,
                w: 0.8,
            },
        },
        normal: Vector3 {
            x: 0.0,
            y: -1.0,
            z: 0.0,
        },
    }
}

fn pose_cmp_msg(prompt_name: &str, instance_id: u32) -> PoseComparisonMsg {
    PoseComparisonMsg {
        prompt_name: prompt_name.into(),
        instance_id,
        dx: 0.003,
        dy: -0.004,
        dz: 0.012,
        distance: 0.013,
    }
}

#[test]
fn mask_comparisons_map_every_field() {
    let msg = MaskComparisonArray {
        header: header("req-mc"),
        comparisons: vec![
            mask_cmp_msg("bolt", 2, "nut", 5),
            mask_cmp_msg("hole", 0, "pin", 7),
        ],
    };
    let got = mask_comparisons(&msg).expect("valid mask comparisons");
    let want = |prompt_a: &str, id_a: u32, prompt_b: &str, id_b: u32| MaskComparison {
        request_id: "req-mc".into(),
        prompt_name_a: prompt_a.into(),
        instance_id_a: id_a,
        prompt_name_b: prompt_b.into(),
        instance_id_b: id_b,
        centroid_a: [10.5, 20.25],
        centroid_b: [13.5, 16.25],
        centroid_dx: 3.0,
        centroid_dy: -4.0,
        centroid_distance: 5.0,
        boundary_hausdorff: 7.5,
        boundary_gap: 1.25,
        non_overlap_pixels: 120,
        overlap_pixels: 380,
        a_pixels: 450,
        b_pixels: 430,
    };
    assert_eq!(
        got,
        vec![want("bolt", 2, "nut", 5), want("hole", 0, "pin", 7)]
    );
}

#[test]
fn mask_comparisons_keep_not_computed_values() {
    let mut cmp = mask_cmp_msg("bolt", 1, "nut", 2);
    cmp.centroid_a = point(f64::NAN, f64::NAN, 0.0);
    cmp.centroid_b = point(f64::NAN, 3.0, 0.0);
    cmp.centroid_dx = f64::NAN;
    cmp.centroid_dy = f64::NAN;
    cmp.centroid_distance = f64::NAN;
    cmp.boundary_hausdorff = f64::NAN;
    cmp.boundary_gap = f64::NAN;
    cmp.non_overlap_pixels = -1;
    cmp.overlap_pixels = -1;
    cmp.a_pixels = -1;
    cmp.b_pixels = -1;
    let msg = MaskComparisonArray {
        header: header("req-mc"),
        comparisons: vec![cmp],
    };
    let got = mask_comparisons(&msg).expect("not computed values are valid");
    assert_eq!(got.len(), 1);
    let c = &got[0];
    assert_eq!(c.request_id, "req-mc");
    assert_eq!((c.prompt_name_a.as_str(), c.instance_id_a), ("bolt", 1));
    assert_eq!((c.prompt_name_b.as_str(), c.instance_id_b), ("nut", 2));
    assert!(c.centroid_a.iter().all(|v| v.is_nan()));
    assert!(c.centroid_b[0].is_nan());
    assert_eq!(c.centroid_b[1], 3.0);
    assert!(c.centroid_dx.is_nan());
    assert!(c.centroid_dy.is_nan());
    assert!(c.centroid_distance.is_nan());
    assert!(c.boundary_hausdorff.is_nan());
    assert!(c.boundary_gap.is_nan());
    assert_eq!(
        [
            c.non_overlap_pixels,
            c.overlap_pixels,
            c.a_pixels,
            c.b_pixels
        ],
        [-1, -1, -1, -1]
    );
}

#[test]
fn mask_comparisons_empty_array_is_empty() {
    let msg = MaskComparisonArray {
        header: header("req-mc"),
        comparisons: Vec::new(),
    };
    assert_eq!(mask_comparisons(&msg), Ok(Vec::new()));
}

#[test]
fn object_geometries_map_every_field() {
    let pts = [[0.5, -0.25, 1.0], [0.125, 0.0, 0.75], [-1.5, 2.25, 3.0]];
    let msg = geometry_array(vec![
        geometry_msg("bolt", 3, xyz_cloud(&pts)),
        geometry_msg("nut", 8, xyz_cloud(&pts[..1])),
    ]);
    let got = object_geometries(&msg).expect("valid geometries");
    let want = |prompt_name: &str, instance_id: u32, points: &[[f32; 3]]| ObjectGeometry {
        request_id: "req-geo".into(),
        prompt_name: prompt_name.into(),
        instance_id,
        centroid: [0.125, -0.25, 0.75],
        points: points.to_vec(),
        plane: [0.0, 0.0, 1.0, -0.75],
        plane_inlier_ratio: 0.875,
        plane_rmse: 0.002,
    };
    assert_eq!(got, vec![want("bolt", 3, &pts), want("nut", 8, &pts[..1])]);
}

#[test]
fn object_geometries_read_fields_by_offset_with_padding() {
    let fields = vec![
        float_field("z", 0),
        PointField {
            name: "rgb".into(),
            offset: 4,
            datatype: FLOAT32,
            count: 1,
        },
        float_field("x", 8),
        float_field("y", 12),
    ];
    let raw: [[f32; 4]; 2] = [[3.0, 99.0, 1.0, 2.0], [-6.0, 99.0, -4.0, -5.0]];
    let mut data = Vec::new();
    for p in raw {
        for c in p {
            data.extend_from_slice(&c.to_le_bytes());
        }
        data.extend_from_slice(&[0xAB; 4]);
    }
    let msg = geometry_array(vec![geometry_msg("bolt", 1, cloud(2, 1, fields, 20, data))]);
    let got = object_geometries(&msg).expect("padded cloud is valid");
    assert_eq!(got[0].points, vec![[1.0, 2.0, 3.0], [-4.0, -5.0, -6.0]]);
}

#[test]
fn object_geometries_read_organized_cloud_row_major() {
    let pts = [
        [1.0, 1.5, 2.0],
        [2.0, 2.5, 3.0],
        [3.0, 3.5, 4.0],
        [4.0, 4.5, 5.0],
        [5.0, 5.5, 6.0],
        [6.0, 6.5, 7.0],
    ];
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(3, 2, xyz_fields(), 12, packed(&pts)),
    )]);
    let got = object_geometries(&msg).expect("organized cloud is valid");
    assert_eq!(got[0].points, pts.to_vec());
}

#[test]
fn object_geometries_keep_nan_points_and_not_computed_plane() {
    let mut geo = geometry_msg(
        "bolt",
        4,
        xyz_cloud(&[[f32::NAN, f32::NAN, f32::NAN], [0.5, 0.25, 1.0]]),
    );
    geo.plane = Plane {
        coef: [f64::NAN; 4],
    };
    geo.plane_inlier_ratio = f64::NAN;
    geo.plane_rmse = f64::NAN;
    let got = object_geometries(&geometry_array(vec![geo])).expect("NaN values are valid");
    assert_eq!(got.len(), 1);
    let g = &got[0];
    assert_eq!(g.request_id, "req-geo");
    assert_eq!((g.prompt_name.as_str(), g.instance_id), ("bolt", 4));
    assert_eq!(g.centroid, [0.125, -0.25, 0.75]);
    assert_eq!(g.points.len(), 2);
    assert!(g.points[0].iter().all(|v| v.is_nan()));
    assert_eq!(g.points[1], [0.5, 0.25, 1.0]);
    assert!(g.plane.iter().all(|v| v.is_nan()));
    assert!(g.plane_inlier_ratio.is_nan());
    assert!(g.plane_rmse.is_nan());
}

#[test]
fn object_geometries_empty_cloud_has_no_points() {
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(0, 0, xyz_fields(), 12, Vec::new()),
    )]);
    let got = object_geometries(&msg).expect("empty cloud is valid");
    assert_eq!(got[0].points, Vec::<[f32; 3]>::new());
}

#[test]
fn object_geometries_zero_point_cloud_without_fields_has_no_points() {
    for (width, height) in [(0, 0), (0, 3), (4, 0)] {
        let msg = geometry_array(vec![geometry_msg(
            "bolt",
            1,
            cloud(width, height, Vec::new(), 0, Vec::new()),
        )]);
        let got = object_geometries(&msg).expect("zero-point cloud is valid");
        assert_eq!(got[0].points, Vec::<[f32; 3]>::new(), "{width}x{height}");
    }
}

#[test]
fn object_geometries_zero_point_cloud_with_partial_fields_has_no_points() {
    let fields = vec![float_field("x", 0)];
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(0, 2, fields, 4, Vec::new()),
    )]);
    let got = object_geometries(&msg).expect("zero-point cloud is valid");
    assert_eq!(got[0].points, Vec::<[f32; 3]>::new());
}

#[test]
fn object_geometries_empty_array_is_empty() {
    assert_eq!(
        object_geometries(&geometry_array(Vec::new())),
        Ok(Vec::new())
    );
}

#[test]
fn object_geometries_missing_xyz_field_is_error() {
    for missing in ["x", "y", "z"] {
        let fields: Vec<PointField> = xyz_fields()
            .into_iter()
            .filter(|f| f.name != missing)
            .collect();
        let msg = geometry_array(vec![geometry_msg(
            "bolt",
            1,
            cloud(1, 1, fields, 12, vec![0; 12]),
        )]);
        assert_eq!(
            object_geometries(&msg),
            Err(ConvertError::MissingPointField {
                field: "geometries[0].points".into(),
                name: missing.into(),
            }),
            "missing {missing:?}"
        );
    }
}

#[test]
fn object_geometries_non_float32_field_is_error() {
    let mut fields = xyz_fields();
    fields[1] = PointField {
        name: "y".into(),
        offset: 4,
        datatype: FLOAT64,
        count: 1,
    };
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(1, 1, fields, 12, vec![0; 12]),
    )]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::PointFieldType {
            field: "geometries[0].points".into(),
            name: "y".into(),
            datatype: FLOAT64,
            count: 1,
        })
    );
}

#[test]
fn object_geometries_multi_count_field_is_error() {
    let mut fields = xyz_fields();
    fields[2].count = 2;
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(1, 1, fields, 16, vec![0; 16]),
    )]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::PointFieldType {
            field: "geometries[0].points".into(),
            name: "z".into(),
            datatype: FLOAT32,
            count: 2,
        })
    );
}

#[test]
fn object_geometries_field_past_point_step_is_error() {
    let mut fields = xyz_fields();
    fields[2].offset = 10;
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(1, 1, fields, 12, vec![0; 12]),
    )]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::PointFieldOffset {
            field: "geometries[0].points".into(),
            name: "z".into(),
            offset: 10,
            point_step: 12,
        })
    );
}

#[test]
fn object_geometries_huge_field_offset_is_error() {
    let mut fields = xyz_fields();
    fields[0].offset = u32::MAX;
    let msg = geometry_array(vec![geometry_msg(
        "bolt",
        1,
        cloud(1, 1, fields, 12, vec![0; 12]),
    )]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::PointFieldOffset {
            field: "geometries[0].points".into(),
            name: "x".into(),
            offset: u32::MAX,
            point_step: 12,
        })
    );
}

#[test]
fn object_geometries_big_endian_cloud_is_error() {
    let mut pc = xyz_cloud(&[[1.0, 2.0, 3.0]]);
    pc.is_bigendian = true;
    let msg = geometry_array(vec![geometry_msg("bolt", 1, pc)]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::BigEndian {
            field: "geometries[0].points".into(),
        })
    );
}

#[test]
fn object_geometries_row_step_mismatch_is_error() {
    let mut pc = xyz_cloud(&[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
    pc.row_step = 28;
    pc.data.extend_from_slice(&[0; 4]);
    let msg = geometry_array(vec![geometry_msg("bolt", 1, pc)]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::Step {
            field: "geometries[0].points".into(),
            expected: 24,
            actual: 28,
        })
    );
}

#[test]
fn object_geometries_short_data_is_error() {
    let mut pc = xyz_cloud(&[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
    pc.data.truncate(23);
    let msg = geometry_array(vec![geometry_msg("bolt", 1, pc)]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::DataLength {
            field: "geometries[0].points".into(),
            expected: 24,
            actual: 23,
        })
    );
}

#[test]
fn object_geometries_long_data_is_error() {
    let mut pc = xyz_cloud(&[[1.0, 2.0, 3.0]]);
    pc.data.push(0);
    let msg = geometry_array(vec![geometry_msg("bolt", 1, pc)]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::DataLength {
            field: "geometries[0].points".into(),
            expected: 12,
            actual: 13,
        })
    );
}

#[test]
fn object_geometries_huge_cloud_size_is_error() {
    let mut pc = xyz_cloud(&[[1.0, 2.0, 3.0]]);
    pc.width = u32::MAX / 12;
    pc.height = u32::MAX;
    pc.row_step = (u32::MAX / 12) * 12;
    let msg = geometry_array(vec![geometry_msg("bolt", 1, pc)]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::DataLength {
            field: "geometries[0].points".into(),
            expected: u64::from((u32::MAX / 12) * 12) * u64::from(u32::MAX),
            actual: 12,
        })
    );
}

#[test]
fn object_geometries_row_wider_than_u32_is_step_error() {
    let mut pc = xyz_cloud(&[[1.0, 2.0, 3.0]]);
    pc.width = u32::MAX;
    pc.row_step = u32::MAX;
    let msg = geometry_array(vec![geometry_msg("bolt", 1, pc)]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::Step {
            field: "geometries[0].points".into(),
            expected: u64::from(u32::MAX) * 12,
            actual: u32::MAX,
        })
    );
}

#[test]
fn object_geometries_report_index_of_bad_cloud() {
    let mut bad = xyz_cloud(&[[1.0, 2.0, 3.0]]);
    bad.data.truncate(11);
    let msg = geometry_array(vec![
        geometry_msg("bolt", 1, xyz_cloud(&[[1.0, 2.0, 3.0]])),
        geometry_msg("nut", 2, bad),
    ]);
    assert_eq!(
        object_geometries(&msg),
        Err(ConvertError::DataLength {
            field: "geometries[1].points".into(),
            expected: 12,
            actual: 11,
        })
    );
}

#[test]
fn object_poses_map_every_field() {
    let msg = ObjectPoseArray {
        header: header("req-pose"),
        poses: vec![pose_msg("bolt", 3), pose_msg("nut", 6)],
    };
    let got = object_poses(&msg).expect("valid poses");
    let want = |prompt_name: &str, instance_id: u32| ObjectPose {
        request_id: "req-pose".into(),
        prompt_name: prompt_name.into(),
        instance_id,
        position: [0.5, -0.125, 1.25],
        orientation: [0.0, 0.0, 0.6, 0.8],
        normal: [0.0, -1.0, 0.0],
    };
    assert_eq!(got, vec![want("bolt", 3), want("nut", 6)]);
}

#[test]
fn object_poses_keep_quaternion_xyzw_order() {
    let mut pose = pose_msg("bolt", 1);
    pose.pose.orientation = Quaternion {
        x: 0.1,
        y: 0.2,
        z: 0.3,
        w: 0.9,
    };
    let msg = ObjectPoseArray {
        header: header("req-pose"),
        poses: vec![pose],
    };
    let got = object_poses(&msg).expect("valid pose");
    assert_eq!(got[0].orientation, [0.1, 0.2, 0.3, 0.9]);
}

#[test]
fn object_poses_keep_nan_values() {
    let mut pose = pose_msg("bolt", 1);
    pose.pose.position = point(f64::NAN, 0.5, f64::NAN);
    pose.normal = Vector3 {
        x: f64::NAN,
        y: f64::NAN,
        z: f64::NAN,
    };
    let msg = ObjectPoseArray {
        header: header("req-pose"),
        poses: vec![pose],
    };
    let got = object_poses(&msg).expect("NaN values are valid");
    let p = &got[0];
    assert!(p.position[0].is_nan());
    assert_eq!(p.position[1], 0.5);
    assert!(p.position[2].is_nan());
    assert!(p.normal.iter().all(|v| v.is_nan()));
    assert_eq!(p.orientation, [0.0, 0.0, 0.6, 0.8]);
}

#[test]
fn object_poses_empty_array_is_empty() {
    let msg = ObjectPoseArray {
        header: header("req-pose"),
        poses: Vec::new(),
    };
    assert_eq!(object_poses(&msg), Ok(Vec::new()));
}

#[test]
fn pose_comparisons_map_every_field() {
    let msg = PoseComparisonArray {
        header: header("req-pc"),
        comparisons: vec![pose_cmp_msg("bolt", 2), pose_cmp_msg("nut", 9)],
    };
    let got = pose_comparisons(&msg).expect("valid pose comparisons");
    let want = |prompt_name: &str, instance_id: u32| PoseComparison {
        request_id: "req-pc".into(),
        prompt_name: prompt_name.into(),
        instance_id,
        dx: 0.003,
        dy: -0.004,
        dz: 0.012,
        distance: 0.013,
    };
    assert_eq!(got, vec![want("bolt", 2), want("nut", 9)]);
}

#[test]
fn pose_comparisons_keep_nan_values() {
    let mut cmp = pose_cmp_msg("bolt", 2);
    cmp.dx = f64::NAN;
    cmp.dy = f64::NAN;
    cmp.dz = f64::NAN;
    cmp.distance = f64::NAN;
    let msg = PoseComparisonArray {
        header: header("req-pc"),
        comparisons: vec![cmp],
    };
    let got = pose_comparisons(&msg).expect("NaN values are valid");
    let c = &got[0];
    assert_eq!(c.request_id, "req-pc");
    assert_eq!((c.prompt_name.as_str(), c.instance_id), ("bolt", 2));
    assert!([c.dx, c.dy, c.dz, c.distance].iter().all(|v| v.is_nan()));
}

#[test]
fn pose_comparisons_empty_array_is_empty() {
    let msg = PoseComparisonArray {
        header: header("req-pc"),
        comparisons: Vec::new(),
    };
    assert_eq!(pose_comparisons(&msg), Ok(Vec::new()));
}
