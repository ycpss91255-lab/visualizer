use std::error::Error;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use node_ros::convert::ConvertError;
use node_ros::qos::PortQos;
use node_ros::rclrs::*;
use node_ros::topics::Topic;
use node_ros::visualizer_core::rerun_log;
use node_ros::visualizer_core::scene::LogItem;
use node_ros::visualizer_core::serve::{self, Server};
use node_ros::visualizer_core::timeline::RequestTimeline;
use node_ros::wiring::Wiring;
use ros_env::vision_interfaces::msg::{
    Frame, MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray, PoseComparisonArray,
    SegmentationResult,
};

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

    let inputs = INPUT_PORTS
        .iter()
        .map(|port| -> Result<_, Box<dyn Error>> {
            Ok((
                node_ros::topics::input(&node, port)?,
                node_ros::qos::input(&node, port)?,
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (_declared, params) = node_ros::params::declare(&node)?;
    let settings = node_ros::params::settings(&params, std::time::SystemTime::now())?;

    let server = serve::start_with_recording(NODE_NAME, &settings.serve, &settings.record)?;
    let pipeline = Arc::new(Mutex::new(Pipeline {
        server,
        wiring: Wiring::new(settings.show, settings.style, settings.timeline.capacity),
        timeline: RequestTimeline::new(settings.timeline.capacity)?,
        timeline_name: settings.timeline.name,
    }));
    let [frame, segmentation, mask_comparisons, object_geometries, object_poses, pose_comparisons] =
        inputs.as_slice()
    else {
        unreachable!()
    };
    let _subscriptions = (
        subscribe::<Frame>(
            &node,
            frame,
            &pipeline,
            |m| &m.header.request_id,
            |w, m| w.frame(m),
        )?,
        subscribe::<SegmentationResult>(
            &node,
            segmentation,
            &pipeline,
            |m| &m.header.request_id,
            |w, m| w.segmentation(m),
        )?,
        subscribe::<MaskComparisonArray>(
            &node,
            mask_comparisons,
            &pipeline,
            |m| &m.header.request_id,
            |w, m| w.mask_comparisons(m),
        )?,
        subscribe::<ObjectGeometryArray>(
            &node,
            object_geometries,
            &pipeline,
            |m| &m.header.request_id,
            |w, m| w.object_geometries(m),
        )?,
        subscribe::<ObjectPoseArray>(
            &node,
            object_poses,
            &pipeline,
            |m| &m.header.request_id,
            |w, m| w.object_poses(m),
        )?,
        subscribe::<PoseComparisonArray>(
            &node,
            pose_comparisons,
            &pipeline,
            |m| &m.header.request_id,
            |w, m| w.pose_comparisons(m),
        )?,
    );

    node_ros::shutdown::halt_on_signals(executor.commands().clone())?;
    readiness.ready()?;

    let spun = executor.spin(SpinOptions::default()).first_error();
    let flushed = lock(&pipeline).server.flush();
    spun?;
    flushed?;
    readiness.finish()?;
    Ok(())
}

struct Pipeline {
    server: Server,
    wiring: Wiring,
    timeline: RequestTimeline,
    timeline_name: String,
}

impl Pipeline {
    fn handle<M>(
        &mut self,
        port: &str,
        msg: &M,
        request_id: fn(&M) -> &str,
        items: fn(&mut Wiring, &M) -> Result<Vec<LogItem>, ConvertError>,
    ) {
        let items = match items(&mut self.wiring, msg) {
            Ok(items) => items,
            Err(e) => {
                log::warn!("{port}: skipped message: {e}");
                return;
            }
        };
        let index = self.timeline.index(request_id(msg));
        if let Err(e) =
            rerun_log::log_items_at(self.server.recording(), &self.timeline_name, index, &items)
        {
            log::warn!("{port}: {e}");
        }
    }
}

fn lock(pipeline: &Mutex<Pipeline>) -> std::sync::MutexGuard<'_, Pipeline> {
    pipeline
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn subscribe<M: MessageIDL>(
    node: &Node,
    (topic, qos): &(Topic, PortQos),
    pipeline: &Arc<Mutex<Pipeline>>,
    request_id: fn(&M) -> &str,
    items: fn(&mut Wiring, &M) -> Result<Vec<LogItem>, ConvertError>,
) -> Result<Subscription<M>, RclrsError> {
    let pipeline = Arc::clone(pipeline);
    let port = topic.to_string();
    node.create_subscription::<M, _>(topic.as_str().qos(qos.profile()), move |msg: M| {
        lock(&pipeline).handle(&port, &msg, request_id, items)
    })
}
