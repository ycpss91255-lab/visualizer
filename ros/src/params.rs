use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rclrs::{Node, ParameterVariant};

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

impl ParamError {
    fn new(message: String) -> Self {
        Self { message }
    }

    fn at(name: &str, reason: impl fmt::Display) -> Self {
        Self::new(format!("parameter '{name}': {reason}"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Bool,
    Integer,
    Double,
    String,
}

pub const PARAMS: &[(&str, ParamKind)] = &[
    ("serve.bind_ip", ParamKind::String),
    ("serve.public_host", ParamKind::String),
    ("serve.web_port", ParamKind::Integer),
    ("serve.grpc_port", ParamKind::Integer),
    ("serve.memory_limit", ParamKind::String),
    ("record.enabled", ParamKind::Bool),
    ("record.dir", ParamKind::String),
    ("timeline.name", ParamKind::String),
    ("timeline.capacity", ParamKind::Integer),
    ("show.image", ParamKind::Bool),
    ("show.masks", ParamKind::Bool),
    ("show.boxes", ParamKind::Bool),
    ("show.mask_comparisons", ParamKind::Bool),
    ("show.point_clouds", ParamKind::Bool),
    ("show.centers", ParamKind::Bool),
    ("show.planes", ParamKind::Bool),
    ("show.poses", ParamKind::Bool),
    ("show.pose_comparisons", ParamKind::Bool),
    ("style.plane_half_size", ParamKind::Double),
    ("style.axis_length", ParamKind::Double),
];

pub struct DeclaredParams {
    _handles: Vec<Box<dyn Any>>,
}

impl fmt::Debug for DeclaredParams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeclaredParams").finish_non_exhaustive()
    }
}

pub fn declare(node: &Node) -> Result<(DeclaredParams, ParamMap), ParamError> {
    let mut handles: Vec<Box<dyn Any>> = Vec::with_capacity(PARAMS.len());
    let mut map = ParamMap::new();
    for &(name, kind) in PARAMS {
        let value = match kind {
            ParamKind::Bool => ParamValue::Bool(mandatory::<bool>(node, name, &mut handles)?),
            ParamKind::Integer => ParamValue::Integer(mandatory::<i64>(node, name, &mut handles)?),
            ParamKind::Double => ParamValue::Double(mandatory::<f64>(node, name, &mut handles)?),
            ParamKind::String => {
                ParamValue::String(mandatory::<Arc<str>>(node, name, &mut handles)?.to_string())
            }
        };
        map.insert(name.to_owned(), value);
    }
    Ok((DeclaredParams { _handles: handles }, map))
}

fn mandatory<T: ParameterVariant + 'static>(
    node: &Node,
    name: &str,
    handles: &mut Vec<Box<dyn Any>>,
) -> Result<T, ParamError> {
    let param = node
        .declare_parameter::<T>(name)
        .mandatory()
        .map_err(|e| ParamError::at(name, e))?;
    let value = param.get();
    handles.push(Box::new(param));
    Ok(value)
}

pub fn settings(params: &ParamMap, started_at: SystemTime) -> Result<Settings, ParamError> {
    let web_port = port(params, "serve.web_port")?;
    let grpc_port = port(params, "serve.grpc_port")?;
    if web_port == grpc_port {
        return Err(ParamError::new(format!(
            "parameters 'serve.web_port' and 'serve.grpc_port' must differ, both are {web_port}"
        )));
    }
    let serve = ServeConfig {
        bind_ip: string(params, "serve.bind_ip")?,
        public_host: string(params, "serve.public_host")?,
        web_port,
        grpc_port,
        memory_limit: string(params, "serve.memory_limit")?,
    };

    let dir = PathBuf::from(string(params, "record.dir")?);
    if !dir.is_absolute() {
        return Err(ParamError::at(
            "record.dir",
            format!(
                "must be an absolute path, got {:?}",
                dir.display().to_string()
            ),
        ));
    }
    let record = RecordConfig {
        enabled: boolean(params, "record.enabled")?,
        path: dir.join(record_file_name(started_at)),
    };

    let capacity_value = integer(params, "timeline.capacity")?;
    let capacity = usize::try_from(capacity_value)
        .ok()
        .filter(|c| *c >= 1)
        .ok_or_else(|| {
            ParamError::at(
                "timeline.capacity",
                format!("must be >= 1, got {capacity_value}"),
            )
        })?;
    let name = string(params, "timeline.name")?;
    if name.is_empty() {
        return Err(ParamError::at("timeline.name", "must not be empty"));
    }
    let timeline = TimelineConfig { name, capacity };

    let show = ShowConfig {
        image: boolean(params, "show.image")?,
        masks: boolean(params, "show.masks")?,
        boxes: boolean(params, "show.boxes")?,
        mask_comparisons: boolean(params, "show.mask_comparisons")?,
        point_clouds: boolean(params, "show.point_clouds")?,
        centers: boolean(params, "show.centers")?,
        planes: boolean(params, "show.planes")?,
        poses: boolean(params, "show.poses")?,
        pose_comparisons: boolean(params, "show.pose_comparisons")?,
    };

    let style = Style3D {
        plane_half_size: length(params, "style.plane_half_size")?,
        axis_length: length(params, "style.axis_length")?,
    };

    Ok(Settings {
        serve,
        record,
        timeline,
        show,
        style,
    })
}

fn lookup<'a>(params: &'a ParamMap, name: &str) -> Result<&'a ParamValue, ParamError> {
    params
        .get(name)
        .ok_or_else(|| ParamError::at(name, "missing"))
}

fn wrong_type(name: &str, expected: &str, got: &ParamValue) -> ParamError {
    ParamError::at(name, format!("expected {expected}, got {got:?}"))
}

fn string(params: &ParamMap, name: &str) -> Result<String, ParamError> {
    match lookup(params, name)? {
        ParamValue::String(v) => Ok(v.clone()),
        other => Err(wrong_type(name, "a string", other)),
    }
}

fn boolean(params: &ParamMap, name: &str) -> Result<bool, ParamError> {
    match lookup(params, name)? {
        ParamValue::Bool(v) => Ok(*v),
        other => Err(wrong_type(name, "a bool", other)),
    }
}

fn integer(params: &ParamMap, name: &str) -> Result<i64, ParamError> {
    match lookup(params, name)? {
        ParamValue::Integer(v) => Ok(*v),
        other => Err(wrong_type(name, "an integer", other)),
    }
}

fn double(params: &ParamMap, name: &str) -> Result<f64, ParamError> {
    match lookup(params, name)? {
        ParamValue::Double(v) => Ok(*v),
        other => Err(wrong_type(name, "a double", other)),
    }
}

fn length(params: &ParamMap, name: &str) -> Result<f32, ParamError> {
    let value = double(params, name)? as f32;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(ParamError::at(
            name,
            format!("must be finite and > 0, got {value}"),
        ))
    }
}

fn port(params: &ParamMap, name: &str) -> Result<u16, ParamError> {
    let value = integer(params, name)?;
    u16::try_from(value)
        .ok()
        .filter(|p| *p >= 1)
        .ok_or_else(|| ParamError::at(name, format!("must be in 1..=65535, got {value}")))
}

fn record_file_name(started_at: SystemTime) -> String {
    let secs = started_at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(i64::MAX);
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "visualizer-{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z.rrd",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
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
    fn declared_params_are_exactly_what_settings_reads() {
        let declared: ParamMap = PARAMS
            .iter()
            .map(|&(name, kind)| {
                let value = match kind {
                    ParamKind::Bool => ParamValue::Bool(true),
                    ParamKind::Integer => ParamValue::Integer(0),
                    ParamKind::Double => ParamValue::Double(0.0),
                    ParamKind::String => ParamValue::String(String::new()),
                };
                (name.to_owned(), value)
            })
            .collect();
        let kinds = |m: &ParamMap| -> Vec<(String, std::mem::Discriminant<ParamValue>)> {
            m.iter()
                .map(|(k, v)| (k.clone(), std::mem::discriminant(v)))
                .collect()
        };
        assert_eq!(PARAMS.len(), declared.len(), "duplicate name in PARAMS");
        assert_eq!(kinds(&declared), kinds(&example()));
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

    #[test]
    fn empty_timeline_name_is_named() {
        assert_names(
            &with("timeline.name", ParamValue::String(String::new())),
            &["timeline.name"],
        );
    }

    #[test]
    fn valid_timeline_names_are_accepted() {
        for name in ["req_seq", "frame nr", "時間軸"] {
            let s = ok(&with("timeline.name", ParamValue::String(name.to_owned())));
            assert_eq!(s.timeline.name, name);
        }
    }

    #[test]
    fn zero_port_is_named() {
        for key in ["serve.web_port", "serve.grpc_port"] {
            assert_names(&with(key, ParamValue::Integer(0)), &[key]);
        }
    }

    #[test]
    fn zero_timeline_capacity_is_named() {
        assert_names(
            &with("timeline.capacity", ParamValue::Integer(0)),
            &["timeline.capacity"],
        );
    }

    #[test]
    fn range_bounds_are_accepted() {
        let mut m = example();
        m.insert("serve.web_port".into(), ParamValue::Integer(1));
        m.insert("serve.grpc_port".into(), ParamValue::Integer(65_535));
        m.insert("timeline.capacity".into(), ParamValue::Integer(1));
        let s = ok(&m);
        assert_eq!(
            (s.serve.web_port, s.serve.grpc_port, s.timeline.capacity),
            (1, 65_535, 1)
        );
    }

    #[test]
    fn non_positive_style_is_named() {
        for key in ["style.plane_half_size", "style.axis_length"] {
            for bad in [0.0, -0.1] {
                assert_names(&with(key, ParamValue::Double(bad)), &[key]);
            }
        }
    }
}
