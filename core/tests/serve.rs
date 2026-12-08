//! Tests for the Rerun web server (API contract: "Cycle 7: Rerun web server in Docker" [暫定]).
//!
//! rerun 0.45.0 facts these tests rely on (read from the crate sources):
//! - `WebViewerServer` binds its port synchronously and returns `CreateServerFailed` when the port is taken;
//! - `GrpcServerSink::new` binds in a background thread and only *logs* a bind failure, so a taken gRPC port
//!   must be detected by `start` itself;
//! - both shut down on drop.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use visualizer_core::rerun_log::log_items;
use visualizer_core::scene::{frame_items, segmentation_items};
use visualizer_core::serve::{grpc_url, start, viewer_url, ServeConfig, ServeError};
use visualizer_core::{BBox, ColorImage, Frame, Instance, Mask, PixelFormat, Segmentation};

const WAIT: Duration = Duration::from_secs(10);

fn config(public_host: &str, web_port: u16, grpc_port: u16) -> ServeConfig {
    ServeConfig {
        bind_ip: "127.0.0.1".to_string(),
        public_host: public_host.to_string(),
        web_port,
        grpc_port,
        memory_limit: "25%".to_string(),
    }
}

/// A port that was free a moment ago (bind to 0, read it, drop the listener).
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("bind 0")
        .local_addr()
        .expect("addr")
        .port()
}

/// Two distinct free ports.
fn two_free_ports() -> (u16, u16) {
    let a = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    let b = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    )
}

/// Connect, retrying until `WAIT` (servers may bind in a background thread).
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

fn http_get_root(port: u16) -> String {
    let mut stream = connect_with_retry(port);
    stream.set_read_timeout(Some(WAIT)).unwrap();
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .expect("read HTTP response");
    String::from_utf8_lossy(&response).into_owned()
}

fn items() -> Vec<visualizer_core::scene::LogItem> {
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

// ---------- URL known answers ----------

#[test]
fn grpc_url_uses_public_host_and_grpc_port() {
    assert_eq!(
        grpc_url(&config("192.168.1.20", 9090, 9876)),
        "rerun+http://192.168.1.20:9876/proxy"
    );
}

#[test]
fn grpc_url_with_host_name() {
    assert_eq!(
        grpc_url(&config("robot-pc.local", 9090, 9876)),
        "rerun+http://robot-pc.local:9876/proxy"
    );
}

#[test]
fn viewer_url_points_at_web_port_with_percent_encoded_grpc_url() {
    assert_eq!(
        viewer_url(&config("192.168.1.20", 9090, 9876)),
        "http://192.168.1.20:9090/?url=rerun%2Bhttp%3A%2F%2F192.168.1.20%3A9876%2Fproxy"
    );
}

#[test]
fn viewer_url_with_host_name() {
    let url = viewer_url(&config("robot-pc.local", 8080, 9877));
    assert!(url.starts_with("http://robot-pc.local:8080/?url="), "{url}");
    let query = &url["http://robot-pc.local:8080/?url=".len()..];
    assert!(
        !query.contains(':') && !query.contains('/') && !query.contains('+'),
        "query not encoded: {query}"
    );
    assert!(query.starts_with("rerun%2Bhttp%3A%2F%2F"), "{query}");
    assert!(query.ends_with("%3A9877%2Fproxy"), "{query}");
}

#[test]
fn bind_ip_does_not_leak_into_urls() {
    let mut cfg = config("10.0.0.5", 9090, 9876);
    cfg.bind_ip = "0.0.0.0".to_string();
    assert!(!grpc_url(&cfg).contains("0.0.0.0"));
    assert!(!viewer_url(&cfg).contains("0.0.0.0"));
}

// ---------- integration (127.0.0.1, free ports) ----------

#[test]
fn server_serves_viewer_html_accepts_grpc_and_logs_items() {
    let (web_port, grpc_port) = two_free_ports();
    let server = start(
        "visualizer_core_serve_test",
        &config("127.0.0.1", web_port, grpc_port),
    )
    .expect("start server");

    let response = http_get_root(web_port);
    assert!(
        response.starts_with("HTTP/1.1 200") || response.starts_with("HTTP/1.0 200"),
        "status line: {:.80}",
        response
    );
    assert!(
        response.to_ascii_lowercase().contains("<html"),
        "body is not HTML: {:.300}",
        response
    );

    let _grpc = connect_with_retry(grpc_port);

    assert!(log_items(server.recording(), &items()).is_ok());
}

#[test]
fn web_port_in_use_is_an_error_not_a_panic() {
    let taken = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    let web_port = taken.local_addr().unwrap().port();
    let result: Result<_, ServeError> = start(
        "visualizer_core_serve_test",
        &config("127.0.0.1", web_port, free_port()),
    );
    let Err(err) = result else {
        panic!("taken web port must be an Err");
    };
    assert!(!err.to_string().is_empty());
    drop(taken);
}

#[test]
fn grpc_port_in_use_is_an_error_not_a_panic() {
    let taken = TcpListener::bind("127.0.0.1:0").expect("bind 0");
    let grpc_port = taken.local_addr().unwrap().port();
    let result: Result<_, ServeError> = start(
        "visualizer_core_serve_test",
        &config("127.0.0.1", free_port(), grpc_port),
    );
    let Err(err) = result else {
        panic!("taken gRPC port must be an Err");
    };
    assert!(!err.to_string().is_empty());
    drop(taken);
}

#[test]
fn dropping_server_stops_serving_web_port() {
    let (web_port, grpc_port) = two_free_ports();
    let server = start(
        "visualizer_core_serve_test",
        &config("127.0.0.1", web_port, grpc_port),
    )
    .expect("start server");
    drop(server);
    let deadline = Instant::now() + WAIT;
    while TcpListener::bind(("127.0.0.1", web_port)).is_err() {
        assert!(
            Instant::now() < deadline,
            "web port {web_port} still bound after drop"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn serve_error_is_a_displayable_std_error() {
    fn assert_error<E: std::error::Error + std::fmt::Display>() {}
    assert_error::<ServeError>();
}
