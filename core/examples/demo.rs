//! Demo: serve the Rerun web viewer and log synthetic vision outputs once per second (not unit-tested).
//!
//! Configuration comes only from the environment (no defaults in code; `just serve` sets them):
//! `VIZ_BIND_IP`, `VIZ_PUBLIC_HOST`, `VIZ_WEB_PORT`, `VIZ_GRPC_PORT`, `VIZ_MEMORY_LIMIT`,
//! `VIZ_TIMELINE` (sequence timeline on which each request's outputs share one time point),
//! `VIZ_SHOW_<KIND>` = `0` | `1` for every `ShowConfig` field (`VIZ_SHOW_IMAGE`, `VIZ_SHOW_MASKS`,
//! `VIZ_SHOW_BOXES`, `VIZ_SHOW_MASK_COMPARISONS`, `VIZ_SHOW_POINT_CLOUDS`, `VIZ_SHOW_CENTERS`,
//! `VIZ_SHOW_PLANES`, `VIZ_SHOW_POSES`, `VIZ_SHOW_POSE_COMPARISONS`).
//! Optional: `VIZ_RECORD_PATH` — when set and non-empty, everything is also recorded to this `.rrd`
//! file (its directory must exist). Stop with Ctrl+C.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use visualizer_core::rerun_log::log_items_at;
use visualizer_core::scene::{
    comparison_items, frame_items, geometry_items, pose_comparison_items, pose_items,
    segmentation_items, LogItem,
};
use visualizer_core::serve::{start_with_recording, viewer_url, RecordConfig, ServeConfig};
use visualizer_core::show::{filter_items, ShowConfig};
use visualizer_core::style::Style3D;
use visualizer_core::timeline::RequestTimeline;
use visualizer_core::{
    BBox, ColorImage, Frame, Instance, Mask, MaskComparison, ObjectGeometry, ObjectPose,
    PixelFormat, PoseComparison, Segmentation,
};

const IMAGE_ROOT: &str = "camera/image";
const SCENE_ROOT: &str = "scene";
const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
// Demo-only display sizes (metres).
const STYLE: Style3D = Style3D {
    plane_half_size: 0.15,
    axis_length: 0.1,
};
// Demo-only: how many request ids the timeline remembers.
const TIMELINE_CAPACITY: usize = 64;

fn env_var(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("environment variable {name} is not set"))
}

fn env_port(name: &str) -> Result<u16, String> {
    let value = env_var(name)?;
    value
        .parse()
        .map_err(|_| format!("{name}={value:?} is not a valid port"))
}

/// `0` → false, `1` → true; anything else (or unset) is an error.
fn env_flag(name: &str) -> Result<bool, String> {
    match env_var(name)?.as_str() {
        "0" => Ok(false),
        "1" => Ok(true),
        other => Err(format!("{name}={other:?} must be 0 or 1")),
    }
}

fn show_from_env() -> Result<ShowConfig, String> {
    Ok(ShowConfig {
        image: env_flag("VIZ_SHOW_IMAGE")?,
        masks: env_flag("VIZ_SHOW_MASKS")?,
        boxes: env_flag("VIZ_SHOW_BOXES")?,
        mask_comparisons: env_flag("VIZ_SHOW_MASK_COMPARISONS")?,
        point_clouds: env_flag("VIZ_SHOW_POINT_CLOUDS")?,
        centers: env_flag("VIZ_SHOW_CENTERS")?,
        planes: env_flag("VIZ_SHOW_PLANES")?,
        poses: env_flag("VIZ_SHOW_POSES")?,
        pose_comparisons: env_flag("VIZ_SHOW_POSE_COMPARISONS")?,
    })
}

fn config_from_env() -> Result<ServeConfig, String> {
    Ok(ServeConfig {
        bind_ip: env_var("VIZ_BIND_IP")?,
        public_host: env_var("VIZ_PUBLIC_HOST")?,
        web_port: env_port("VIZ_WEB_PORT")?,
        grpc_port: env_port("VIZ_GRPC_PORT")?,
        memory_limit: env_var("VIZ_MEMORY_LIMIT")?,
    })
}

fn main() -> ExitCode {
    let cfg = match config_from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("demo: {err}");
            return ExitCode::FAILURE;
        }
    };
    let timeline_name = match env_var("VIZ_TIMELINE") {
        Ok(name) => name,
        Err(err) => {
            eprintln!("demo: {err}");
            return ExitCode::FAILURE;
        }
    };
    let show = match show_from_env() {
        Ok(show) => show,
        Err(err) => {
            eprintln!("demo: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut timeline = RequestTimeline::new(TIMELINE_CAPACITY).expect("demo capacity is > 0");
    // Optional by design: unset or empty means "do not record".
    let record_path = std::env::var("VIZ_RECORD_PATH").unwrap_or_default();
    let record = RecordConfig {
        enabled: !record_path.is_empty(),
        path: PathBuf::from(&record_path),
    };
    let server = match start_with_recording("visualizer_demo", &cfg, &record) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("demo: {err}");
            return ExitCode::FAILURE;
        }
    };
    println!("viewer_url: {}", viewer_url(&cfg));
    if record.enabled {
        println!("recording to {}", record.path.display());
    }
    println!("logging synthetic data every second; Ctrl+C to stop");

    for tick in 0i64.. {
        let request_id = format!("demo-{tick}");
        let index = timeline.index(&request_id);
        let items = filter_items(synthetic_items(tick, &request_id), &show);
        if let Err(err) = log_items_at(server.recording(), &timeline_name, index, &items) {
            eprintln!("demo: {err}");
            return ExitCode::FAILURE;
        }
        // Ctrl+C ends the process without running destructors, so flush every tick to keep the
        // recording complete up to the last request.
        if let Err(err) = server.flush() {
            eprintln!("demo: {err}");
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    ExitCode::SUCCESS
}

/// One request's worth of synthetic outputs; things move a little with `tick`.
fn synthetic_items(tick: i64, request_id: &str) -> Vec<LogItem> {
    let shift = (tick % 40) as u32; // 0..39 px
    let phase = tick as f64 * 0.2;
    let request_id = request_id.to_string();

    let frame = Frame {
        request_id: request_id.clone(),
        stamp_ns: tick * 1_000_000_000,
        frame_id: "camera_color_optical_frame".into(),
        color: gradient_image(shift),
    };

    let a = BBox {
        x: 40 + shift,
        y: 60,
        w: 80,
        h: 70,
    };
    let b = BBox {
        x: 180,
        y: 90 + shift / 2,
        w: 90,
        h: 60,
    };
    let segmentation = Segmentation {
        request_id: request_id.clone(),
        prompt_name: "object".into(),
        instances: vec![
            Instance {
                instance_id: 1,
                confidence: 0.92,
                bbox: a.clone(),
                mask: rect_mask(&a),
            },
            Instance {
                instance_id: 2,
                confidence: 0.71,
                bbox: b.clone(),
                mask: rect_mask(&b),
            },
        ],
    };

    let (ca, cb) = (centre(&a), centre(&b));
    let (dx, dy) = (cb[0] - ca[0], cb[1] - ca[1]);
    let (a_pixels, b_pixels) = (i64::from(a.w * a.h), i64::from(b.w * b.h));
    let comparison = MaskComparison {
        request_id: request_id.clone(),
        prompt_name_a: "object".into(),
        instance_id_a: 1,
        prompt_name_b: "object".into(),
        instance_id_b: 2,
        centroid_a: ca,
        centroid_b: cb,
        centroid_dx: dx,
        centroid_dy: dy,
        centroid_distance: dx.hypot(dy),
        boundary_hausdorff: dx.abs(),
        boundary_gap: dx.abs() - 85.0,
        non_overlap_pixels: a_pixels + b_pixels,
        overlap_pixels: 0,
        a_pixels,
        b_pixels,
    };

    // One object ~1 m in front of the camera, resting on a plane tilted about x.
    let center = [0.05 * phase.sin(), 0.0, 1.0];
    let tilt: f64 = 0.3;
    let normal = [0.0, -tilt.cos(), -tilt.sin()];
    let d = -(normal[0] * center[0] + normal[1] * center[1] + normal[2] * center[2]);
    let geometry = ObjectGeometry {
        request_id: request_id.clone(),
        prompt_name: "object".into(),
        instance_id: 1,
        centroid: center,
        points: plane_points(center, tilt),
        plane: [normal[0], normal[1], normal[2], d],
        plane_inlier_ratio: 0.9,
        plane_rmse: 0.002,
    };

    let yaw = 0.5 * phase.sin();
    let actual = ObjectPose {
        request_id: request_id.clone(),
        prompt_name: "object".into(),
        instance_id: 1,
        position: center,
        orientation: [0.0, 0.0, (yaw / 2.0).sin(), (yaw / 2.0).cos()],
        normal,
    };
    let target = ObjectPose {
        request_id: request_id.clone(),
        prompt_name: "object".into(),
        instance_id: 1,
        position: [0.0, 0.02, 1.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
        normal: [0.0, 0.0, -1.0],
    };
    let d = [
        actual.position[0] - target.position[0],
        actual.position[1] - target.position[1],
        actual.position[2] - target.position[2],
    ];
    let pose_comparison = PoseComparison {
        request_id: request_id.clone(),
        id: 1,
        target,
        actual: actual.clone(),
        dx: d[0],
        dy: d[1],
        dz: d[2],
        distance: (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
    };

    let mut items = frame_items(IMAGE_ROOT, &frame);
    items.extend(segmentation_items(IMAGE_ROOT, &segmentation));
    items.extend(comparison_items(IMAGE_ROOT, &[comparison]));
    items.extend(geometry_items(SCENE_ROOT, &[geometry], &STYLE));
    items.extend(pose_items(SCENE_ROOT, &[actual], &STYLE));
    items.extend(pose_comparison_items(
        SCENE_ROOT,
        &[pose_comparison],
        &STYLE,
    ));
    items
}

/// RGB gradient: red along x, green along y, blue shifting with `shift`.
fn gradient_image(shift: u32) -> ColorImage {
    let mut data = Vec::with_capacity((WIDTH * HEIGHT * 3) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            data.push((x * 255 / WIDTH) as u8);
            data.push((y * 255 / HEIGHT) as u8);
            data.push(((x + y + shift * 4) % 256) as u8);
        }
    }
    ColorImage::new(WIDTH, HEIGHT, PixelFormat::Rgb8, data).expect("demo image size is consistent")
}

/// Full-image mono8 mask with the bbox rectangle set to 255.
fn rect_mask(b: &BBox) -> Mask {
    let mut data = vec![0u8; (WIDTH * HEIGHT) as usize];
    for y in b.y..(b.y + b.h).min(HEIGHT) {
        for x in b.x..(b.x + b.w).min(WIDTH) {
            data[(y * WIDTH + x) as usize] = 255;
        }
    }
    Mask::from_mono8(WIDTH, HEIGHT, data).expect("demo mask size is consistent")
}

fn centre(b: &BBox) -> [f64; 2] {
    [
        f64::from(b.x) + f64::from(b.w) / 2.0,
        f64::from(b.y) + f64::from(b.h) / 2.0,
    ]
}

/// 11x11 grid of points on the tilted plane around `center` (tilt about the x axis).
fn plane_points(center: [f64; 3], tilt: f64) -> Vec<[f32; 3]> {
    let mut points = Vec::with_capacity(121);
    for i in -5..=5 {
        for j in -5..=5 {
            let (u, v) = (f64::from(i) * 0.01, f64::from(j) * 0.01);
            points.push([
                (center[0] + u) as f32,
                (center[1] + v * tilt.sin()) as f32,
                (center[2] - v * tilt.cos()) as f32,
            ]);
        }
    }
    points
}
