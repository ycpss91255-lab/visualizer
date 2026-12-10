//! `.rrd` recording (API contract: "Cycle 11: .rrd recording" [暫定]).
//!
//! Files live under cargo's per-target scratch dir (`CARGO_TARGET_TMPDIR`, i.e. inside `target/`),
//! one sub-directory per test, removed afterwards.
//! Decoding uses rerun 0.45's own decoder: `re_log_encoding::DecoderApp::decode_eager` (its `decoder`
//! feature is already enabled through rerun's `re_entity_db` dependency) and `re_log_encoding::RRD_FOURCC`.

use std::collections::BTreeSet;
use std::io::BufReader;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rerun::external::re_log_encoding::{DecoderApp, RRD_FOURCC};
use rerun::log::{Chunk, LogMsg};
use rerun::EntityPath;
use visualizer_core::rerun_log::log_items;
use visualizer_core::scene::{frame_items, segmentation_items, LogItem};
use visualizer_core::serve::{start_with_recording, RecordConfig, ServeConfig, ServeError};
use visualizer_core::{BBox, ColorImage, Frame, Instance, Mask, PixelFormat, Segmentation};

const APP_ID: &str = "visualizer_core_record_test";
const WAIT: Duration = Duration::from_secs(10);

/// A fresh scratch directory under the target dir, deleted on drop (also when the test panics).
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("record-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn serve_config() -> ServeConfig {
    let a = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    let b = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    ServeConfig {
        bind_ip: "127.0.0.1".to_string(),
        public_host: "127.0.0.1".to_string(),
        web_port: a.local_addr().unwrap().port(),
        grpc_port: b.local_addr().unwrap().port(),
        memory_limit: "25%".to_string(),
    }
}

fn connect_with_retry(port: u16) -> TcpStream {
    let deadline = Instant::now() + WAIT;
    loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => return stream,
            Err(err) if Instant::now() >= deadline => {
                panic!("port {port} never accepted a connection: {err}")
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn items() -> Vec<LogItem> {
    let frame = Frame {
        request_id: "req-1".into(),
        stamp_ns: 1,
        frame_id: "camera_color_optical_frame".into(),
        color: ColorImage::new(2, 1, PixelFormat::Rgb8, vec![1, 2, 3, 4, 5, 6]).unwrap(),
    };
    let seg = Segmentation {
        request_id: "req-1".into(),
        prompt_name: "cup".into(),
        instances: vec![Instance {
            instance_id: 1,
            confidence: 0.9,
            bbox: BBox {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            },
            mask: Mask::from_mono8(1, 1, vec![255]).unwrap(),
        }],
    };
    let mut items = frame_items("camera/image", &frame);
    items.extend(segmentation_items("camera/image", &seg));
    items
}

/// Non-reserved entity paths found in an `.rrd` file.
fn decoded_entity_paths(path: &Path) -> BTreeSet<EntityPath> {
    let file = std::fs::File::open(path).expect("open rrd");
    let decoder = DecoderApp::decode_eager(BufReader::new(file)).expect("valid rrd stream");
    decoder
        .map(|msg| msg.expect("decodable message"))
        .filter_map(|msg| match msg {
            LogMsg::ArrowMsg(_, arrow_msg) => {
                Some(Chunk::from_arrow_msg(&arrow_msg).expect("decodable chunk"))
            }
            _ => None,
        })
        .map(|chunk| chunk.entity_path().clone())
        .filter(|path| !path.is_reserved())
        .collect()
}

#[test]
fn enabled_recording_writes_a_decodable_rrd_with_the_logged_entities() {
    let dir = ScratchDir::new("enabled");
    let rrd = dir.path().join("session.rrd");
    let cfg = serve_config();
    let items = items();

    let server = start_with_recording(
        APP_ID,
        &cfg,
        &RecordConfig {
            enabled: true,
            path: rrd.clone(),
        },
    )
    .expect("start with recording");
    let _grpc = connect_with_retry(cfg.grpc_port); // still serving while recording
    log_items(server.recording(), &items).expect("log items");
    drop(server); // flushes and closes the file

    let bytes =
        std::fs::read(&rrd).unwrap_or_else(|err| panic!("{} not written: {err}", rrd.display()));
    assert!(!bytes.is_empty(), "rrd file is empty");
    assert!(
        bytes.starts_with(&RRD_FOURCC),
        "rrd magic missing: {:?}",
        &bytes[..bytes.len().min(4)]
    );

    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    assert_eq!(decoded_entity_paths(&rrd), expected);
}

#[test]
fn disabled_recording_creates_no_file() {
    let dir = ScratchDir::new("disabled");
    let rrd = dir.path().join("session.rrd");
    let cfg = serve_config();

    let server = start_with_recording(
        APP_ID,
        &cfg,
        &RecordConfig {
            enabled: false,
            path: rrd.clone(),
        },
    )
    .expect("start without recording");
    let _grpc = connect_with_retry(cfg.grpc_port);
    log_items(server.recording(), &items()).expect("log items");
    drop(server);

    assert!(
        !rrd.exists(),
        "{} must not be created when recording is disabled",
        rrd.display()
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        0,
        "nothing written to the scratch dir"
    );
}

#[test]
fn missing_parent_directory_is_an_error_not_a_panic() {
    let dir = ScratchDir::new("missing-parent");
    let missing = dir.path().join("does-not-exist");
    let rrd = missing.join("session.rrd");

    let result: Result<_, ServeError> = start_with_recording(
        APP_ID,
        &serve_config(),
        &RecordConfig {
            enabled: true,
            path: rrd,
        },
    );
    let Err(err) = result else {
        panic!("missing parent dir must be an Err");
    };
    assert!(!err.to_string().is_empty());
    assert!(!missing.exists(), "the parent dir must not be created");
}

// --- Cycle 13: recording hardening [暫定] ---

#[test]
fn existing_file_is_an_error_and_left_untouched() {
    let dir = ScratchDir::new("existing");
    let rrd = dir.path().join("session.rrd");
    std::fs::write(&rrd, b"keep me").unwrap();

    let result: Result<_, ServeError> = start_with_recording(
        APP_ID,
        &serve_config(),
        &RecordConfig {
            enabled: true,
            path: rrd.clone(),
        },
    );
    let Err(err) = result else {
        panic!("an existing file must not be overwritten");
    };
    assert!(!err.to_string().is_empty());
    assert_eq!(
        std::fs::read(&rrd).unwrap(),
        b"keep me",
        "file content changed"
    );
}

/// Starting fails because `port` (web or gRPC) is taken: Err, and no .rrd file left behind.
fn assert_start_failure_leaves_no_file(name: &str, take_web_port: bool) {
    let dir = ScratchDir::new(name);
    let rrd = dir.path().join("session.rrd");
    let taken = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    let mut cfg = serve_config();
    if take_web_port {
        cfg.web_port = taken.local_addr().unwrap().port();
    } else {
        cfg.grpc_port = taken.local_addr().unwrap().port();
    }

    let result: Result<_, ServeError> = start_with_recording(
        APP_ID,
        &cfg,
        &RecordConfig {
            enabled: true,
            path: rrd.clone(),
        },
    );
    assert!(result.is_err(), "taken port must be an Err");
    drop(result);
    assert!(
        !rrd.exists(),
        "{} left behind after a failed start",
        rrd.display()
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        0,
        "nothing written"
    );
    drop(taken);
}

#[test]
fn web_port_in_use_is_an_error_and_leaves_no_file() {
    assert_start_failure_leaves_no_file("web-taken", true);
}

#[test]
fn grpc_port_in_use_is_an_error_and_leaves_no_file() {
    assert_start_failure_leaves_no_file("grpc-taken", false);
}

#[test]
fn flush_makes_every_logged_item_readable_without_dropping_the_server() {
    let dir = ScratchDir::new("flush");
    let rrd = dir.path().join("session.rrd");
    let items = items();

    let server = start_with_recording(
        APP_ID,
        &serve_config(),
        &RecordConfig {
            enabled: true,
            path: rrd.clone(),
        },
    )
    .expect("start with recording");
    log_items(server.recording(), &items).expect("log items");
    server.flush().expect("flush");

    // Server still alive: the file is read while it is open for writing.
    let bytes = std::fs::read(&rrd).expect("rrd exists after flush");
    assert!(bytes.starts_with(&RRD_FOURCC), "rrd magic missing");
    let expected: BTreeSet<EntityPath> = items
        .iter()
        .map(|i| EntityPath::from(i.path.as_str()))
        .collect();
    assert_eq!(decoded_entity_paths(&rrd), expected);
    drop(server);
}
