use std::error::Error;
use std::process::ExitCode;

use node_ros::rclrs::*;

const NODE_NAME: &str = "visualizer";
const INPUT_PORTS: [&str; 6] = [
    "frame",
    "segmentation",
    "mask_comparisons",
    "object_geometries",
    "object_poses",
    "pose_comparisons",
];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{NODE_NAME}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let context = Context::default_from_env()?;
    let mut executor = context.create_basic_executor();
    let node = executor
        .create_node(NODE_NAME.arguments(node_ros::params::cli_param_args(std::env::args())))?;
    node_ros::logging::install(&node)?;
    let mut readiness = node_ros::ready::Readiness::begin(&node)?;

    let _inputs = INPUT_PORTS
        .iter()
        .map(|port| -> Result<_, Box<dyn Error>> {
            Ok((
                node_ros::topics::input(&node, port)?,
                node_ros::qos::input(&node, port)?,
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (_declared, params) = node_ros::params::declare(&node)?;
    let _settings = node_ros::params::settings(&params, std::time::SystemTime::now())?;

    node_ros::shutdown::halt_on_signals(executor.commands().clone())?;
    readiness.ready()?;

    executor.spin(SpinOptions::default()).first_error()?;
    readiness.finish()?;
    Ok(())
}
