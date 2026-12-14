use node_ros::convert::ConvertError;
use visualizer_core::InputError;

fn assert_names(err: ConvertError, parts: &[&str]) {
    let msg = err.to_string();
    for part in parts {
        assert!(
            msg.contains(part),
            "{err:?} displays {msg:?}, which lacks {part:?}"
        );
    }
}

#[test]
fn unsupported_encoding_names_field_and_encoding() {
    assert_names(
        ConvertError::UnsupportedEncoding {
            field: "color".into(),
            encoding: "16UC1".into(),
        },
        &["color", "16UC1"],
    );
}

#[test]
fn step_names_field_expected_and_actual() {
    assert_names(
        ConvertError::Step {
            field: "color".into(),
            expected: 4097,
            actual: 4099,
        },
        &["color", "4097", "4099"],
    );
}

#[test]
fn image_names_field_and_source() {
    let source = InputError::DataLength {
        expected: 4097,
        actual: 4099,
    };
    let reason = source.to_string();
    assert_names(
        ConvertError::Image {
            field: "instances[3].mask".into(),
            source,
        },
        &["instances[3].mask", &reason],
    );
}

#[test]
fn big_endian_names_field_and_reason() {
    let err = ConvertError::BigEndian {
        field: "objects[2].points".into(),
    };
    let msg = err.to_string();
    assert!(msg.contains("objects[2].points"), "{msg:?}");
    assert!(msg.to_lowercase().contains("endian"), "{msg:?}");
}

#[test]
fn missing_point_field_names_field_and_name() {
    assert_names(
        ConvertError::MissingPointField {
            field: "objects[2].points".into(),
            name: "zz9".into(),
        },
        &["objects[2].points", "zz9"],
    );
}

#[test]
fn point_field_type_names_field_name_datatype_and_count() {
    assert_names(
        ConvertError::PointFieldType {
            field: "objects[2].points".into(),
            name: "zz9".into(),
            datatype: 211,
            count: 4093,
        },
        &["objects[2].points", "zz9", "211", "4093"],
    );
}

#[test]
fn point_field_offset_names_field_name_offset_and_point_step() {
    assert_names(
        ConvertError::PointFieldOffset {
            field: "objects[2].points".into(),
            name: "zz9".into(),
            offset: 4091,
            point_step: 4093,
        },
        &["objects[2].points", "zz9", "4091", "4093"],
    );
}

#[test]
fn data_length_names_field_expected_and_actual() {
    assert_names(
        ConvertError::DataLength {
            field: "objects[2].points".into(),
            expected: 4097,
            actual: 4099,
        },
        &["objects[2].points", "4097", "4099"],
    );
}
