use std::collections::BTreeMap;
use std::fmt;
use std::time::SystemTime;

use visualizer_core::serve::{RecordConfig, ServeConfig};
use visualizer_core::show::ShowConfig;
use visualizer_core::style::Style3D;

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Bool(bool),
    Integer(i64),
    Double(f64),
    String(String),
}

pub type ParamMap = BTreeMap<String, ParamValue>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineConfig {
    pub name: String,
    pub capacity: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub serve: ServeConfig,
    pub record: RecordConfig,
    pub timeline: TimelineConfig,
    pub show: ShowConfig,
    pub style: Style3D,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamError {
    message: String,
}

impl fmt::Display for ParamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParamError {}

pub fn settings(_params: &ParamMap, _started_at: SystemTime) -> Result<Settings, ParamError> {
    Err(ParamError {
        message: "not implemented".to_owned(),
    })
}

const VALUE_FLAGS: &[&str] = &[
    "-r",
    "--remap",
    "--params-file",
    "-e",
    "--enclave",
    "--log-level",
    "--log-config-file",
];

pub fn cli_param_rules<I, S>(args: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut rules = Vec::new();
    let mut in_ros_args = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let arg = arg.as_ref();
        if !in_ros_args {
            in_ros_args = arg == "--ros-args";
            continue;
        }
        match arg {
            "--" => in_ros_args = false,
            "-p" | "--param" => match args.next() {
                Some(rule) => rules.push(rule.as_ref().to_owned()),
                None => break,
            },
            flag if VALUE_FLAGS.contains(&flag) => {
                let Some(_) = args.next() else {
                    break;
                };
            }
            _ => {}
        }
    }
    rules
}

pub fn cli_param_args<I, S>(args: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let rules = cli_param_rules(args);
    if rules.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(1 + 2 * rules.len());
    out.push("--ros-args".to_owned());
    for rule in rules {
        out.push("-p".to_owned());
        out.push(rule);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    fn rules(args: &[&str]) -> Vec<String> {
        cli_param_rules(args.iter().copied())
    }

    #[test]
    fn no_ros_args_no_rules() {
        assert!(rules(&["node"]).is_empty());
        assert!(cli_param_args(["node"]).is_empty());
    }

    #[test]
    fn p_and_param_inside_ros_args() {
        assert_eq!(
            rules(&["node", "--ros-args", "-p", "a:=1", "--param", "b.c:=x"]),
            ["a:=1", "b.c:=x"]
        );
    }

    #[test]
    fn p_outside_ros_args_is_ignored() {
        assert_eq!(
            rules(&["node", "-p", "a:=1", "--ros-args", "-p", "b:=2"]),
            ["b:=2"]
        );
    }

    #[test]
    fn double_dash_ends_the_section() {
        assert_eq!(
            rules(&["node", "--ros-args", "-p", "a:=1", "--", "-p", "b:=2"]),
            ["a:=1"]
        );
    }

    #[test]
    fn several_ros_args_sections() {
        assert_eq!(
            rules(&[
                "node",
                "--ros-args",
                "-p",
                "a:=1",
                "--",
                "app",
                "-p",
                "x:=0",
                "--ros-args",
                "--param",
                "b:=2",
            ]),
            ["a:=1", "b:=2"]
        );
    }

    #[test]
    fn node_name_prefix_is_passed_on_unchanged() {
        assert_eq!(
            rules(&["node", "--ros-args", "-p", "ros_node:processing.prefix:=X"]),
            ["ros_node:processing.prefix:=X"]
        );
    }

    #[test]
    fn values_of_other_flags_are_not_flags() {
        assert_eq!(
            rules(&[
                "node",
                "--ros-args",
                "-r",
                "__ns:=/t",
                "--params-file",
                "-p",
                "-p",
                "a:=1",
            ]),
            ["a:=1"]
        );
    }

    #[test]
    fn params_file_is_not_a_rule() {
        assert!(rules(&["node", "--ros-args", "--params-file", "f.yaml"]).is_empty());
    }

    #[test]
    fn trailing_p_without_value_is_dropped() {
        assert_eq!(rules(&["node", "--ros-args", "-p", "a:=1", "-p"]), ["a:=1"]);
    }

    #[test]
    fn value_is_passed_unparsed() {
        assert_eq!(
            rules(&["node", "--ros-args", "-p", "s:=a b:=c", "-p", "l:=[1, 2]"]),
            ["s:=a b:=c", "l:=[1, 2]"]
        );
    }

    #[test]
    fn args_for_the_node() {
        assert_eq!(
            cli_param_args(["node", "--ros-args", "-p", "a:=1", "--param", "b:=2"]),
            ["--ros-args", "-p", "a:=1", "-p", "b:=2"]
        );
    }

    const STARTED_AT_SECS: u64 = 1_797_217_445;

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn example() -> ParamMap {
        let s = |v: &str| ParamValue::String(v.to_owned());
        let mut m = ParamMap::new();
        m.insert("serve.bind_ip".into(), s("0.0.0.0"));
        m.insert("serve.public_host".into(), s("localhost"));
        m.insert("serve.web_port".into(), ParamValue::Integer(9090));
        m.insert("serve.grpc_port".into(), ParamValue::Integer(9876));
        m.insert("serve.memory_limit".into(), s("25%"));
        m.insert("record.enabled".into(), ParamValue::Bool(false));
        m.insert("record.dir".into(), s("/tmp/visualizer"));
        m.insert("timeline.name".into(), s("request"));
        m.insert("timeline.capacity".into(), ParamValue::Integer(64));
        for k in [
            "image",
            "masks",
            "boxes",
            "mask_comparisons",
            "point_clouds",
            "centers",
            "planes",
            "poses",
            "pose_comparisons",
        ] {
            m.insert(format!("show.{k}"), ParamValue::Bool(true));
        }
        m.insert("style.plane_half_size".into(), ParamValue::Double(0.15));
        m.insert("style.axis_length".into(), ParamValue::Double(0.1));
        m
    }

    fn with(key: &str, value: ParamValue) -> ParamMap {
        let mut m = example();
        assert!(m.insert(key.to_owned(), value).is_some(), "no key {key}");
        m
    }

    fn err_of(params: &ParamMap) -> String {
        match settings(params, at(STARTED_AT_SECS)) {
            Ok(s) => panic!("expected an error, got {s:?}"),
            Err(e) => e.to_string(),
        }
    }

    fn assert_names(params: &ParamMap, names: &[&str]) {
        let msg = err_of(params);
        for name in names {
            assert!(msg.contains(name), "error {msg:?} does not name {name}");
        }
    }

    fn ok(params: &ParamMap) -> Settings {
        settings(params, at(STARTED_AT_SECS)).expect("example parameters are valid")
    }

    #[test]
    fn serve_config_from_example() {
        assert_eq!(
            ok(&example()).serve,
            ServeConfig {
                bind_ip: "0.0.0.0".to_owned(),
                public_host: "localhost".to_owned(),
                web_port: 9090,
                grpc_port: 9876,
                memory_limit: "25%".to_owned(),
            }
        );
    }

    #[test]
    fn record_config_from_example() {
        assert_eq!(
            ok(&example()).record,
            RecordConfig {
                enabled: false,
                path: PathBuf::from("/tmp/visualizer/visualizer-20261214T030405Z.rrd"),
            }
        );
    }

    #[test]
    fn record_enabled_is_read() {
        let s = ok(&with("record.enabled", ParamValue::Bool(true)));
        assert!(s.record.enabled);
    }

    #[test]
    fn timeline_config_from_example() {
        assert_eq!(
            ok(&example()).timeline,
            TimelineConfig {
                name: "request".to_owned(),
                capacity: 64,
            }
        );
    }

    #[test]
    fn show_config_from_example() {
        assert_eq!(
            ok(&example()).show,
            ShowConfig {
                image: true,
                masks: true,
                boxes: true,
                mask_comparisons: true,
                point_clouds: true,
                centers: true,
                planes: true,
                poses: true,
                pose_comparisons: true,
            }
        );
    }

    #[test]
    fn each_show_flag_maps_to_its_own_field() {
        let s = ok(&with("show.planes", ParamValue::Bool(false)));
        assert_eq!(
            s.show,
            ShowConfig {
                image: true,
                masks: true,
                boxes: true,
                mask_comparisons: true,
                point_clouds: true,
                centers: true,
                planes: false,
                poses: true,
                pose_comparisons: true,
            }
        );
    }

    #[test]
    fn style_from_example() {
        assert_eq!(
            ok(&example()).style,
            Style3D {
                plane_half_size: 0.15,
                axis_length: 0.1,
            }
        );
    }

    #[test]
    fn whole_settings_from_example() {
        assert_eq!(
            ok(&example()),
            Settings {
                serve: ServeConfig {
                    bind_ip: "0.0.0.0".to_owned(),
                    public_host: "localhost".to_owned(),
                    web_port: 9090,
                    grpc_port: 9876,
                    memory_limit: "25%".to_owned(),
                },
                record: RecordConfig {
                    enabled: false,
                    path: PathBuf::from("/tmp/visualizer/visualizer-20261214T030405Z.rrd"),
                },
                timeline: TimelineConfig {
                    name: "request".to_owned(),
                    capacity: 64,
                },
                show: ShowConfig {
                    image: true,
                    masks: true,
                    boxes: true,
                    mask_comparisons: true,
                    point_clouds: true,
                    centers: true,
                    planes: true,
                    poses: true,
                    pose_comparisons: true,
                },
                style: Style3D {
                    plane_half_size: 0.15,
                    axis_length: 0.1,
                },
            }
        );
    }

    #[test]
    fn record_file_name_uses_the_given_utc_time() {
        for (secs, name) in [
            (1_798_859_045, "visualizer-20270102T030405Z.rrd"),
            (1_835_481_599, "visualizer-20280229T235959Z.rrd"),
            (0, "visualizer-19700101T000000Z.rrd"),
        ] {
            let s = settings(&example(), at(secs)).expect("example parameters are valid");
            assert_eq!(
                s.record.path,
                PathBuf::from("/tmp/visualizer").join(name),
                "secs {secs}"
            );
        }
    }

    #[test]
    fn record_file_is_inside_record_dir() {
        let s = ok(&with(
            "record.dir",
            ParamValue::String("/data/rec".to_owned()),
        ));
        assert_eq!(
            s.record.path,
            PathBuf::from("/data/rec/visualizer-20261214T030405Z.rrd")
        );
    }

    #[test]
    fn relative_record_dir_is_rejected() {
        assert_names(
            &with("record.dir", ParamValue::String("rec".to_owned())),
            &["record.dir"],
        );
    }

    #[test]
    fn same_web_and_grpc_port_is_rejected() {
        assert_names(
            &with("serve.grpc_port", ParamValue::Integer(9090)),
            &["serve.web_port", "serve.grpc_port"],
        );
    }

    #[test]
    fn every_missing_parameter_is_named() {
        for key in example().keys() {
            let mut m = example();
            m.remove(key);
            assert_names(&m, &[key]);
        }
    }

    #[test]
    fn every_wrong_type_is_named() {
        for (key, value) in example() {
            let wrong = match value {
                ParamValue::String(_) => ParamValue::Bool(true),
                ParamValue::Bool(_) | ParamValue::Integer(_) | ParamValue::Double(_) => {
                    ParamValue::String("x".to_owned())
                }
            };
            assert_names(&with(&key, wrong), &[&key]);
        }
    }

    #[test]
    fn port_out_of_range_is_named() {
        for key in ["serve.web_port", "serve.grpc_port"] {
            for bad in [-1, 65_536] {
                assert_names(&with(key, ParamValue::Integer(bad)), &[key]);
            }
        }
    }

    #[test]
    fn negative_timeline_capacity_is_named() {
        assert_names(
            &with("timeline.capacity", ParamValue::Integer(-1)),
            &["timeline.capacity"],
        );
    }
}
