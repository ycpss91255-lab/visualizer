use std::sync::Mutex;
use std::time::{Duration, Instant};

use log::{LevelFilter, Log, Metadata, Record};
use node_ros::logging::{skipped, Throttle};

struct Capture {
    throttle: Mutex<Throttle>,
    now: Instant,
    lines: Mutex<Vec<String>>,
}

impl Log for Capture {
    fn enabled(&self, _: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        if self.throttle.lock().unwrap().allow_record(record, self.now) {
            self.lines.lock().unwrap().push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

#[test]
fn skipped_warnings_are_throttled_per_port() {
    let capture: &'static Capture = Box::leak(Box::new(Capture {
        throttle: Mutex::new(Throttle::new(Duration::from_secs(1))),
        now: Instant::now(),
        lines: Mutex::new(Vec::new()),
    }));
    log::set_logger(capture).unwrap();
    log::set_max_level(LevelFilter::Trace);

    skipped("/frame", &"bad encoding");
    skipped("/frame", &"bad encoding");
    skipped("/segmentation", &"bad step");

    let lines = capture.lines.lock().unwrap().clone();
    assert_eq!(
        lines,
        [
            "/frame: skipped message: bad encoding",
            "/segmentation: skipped message: bad step",
        ],
        "one warning per port within the same second"
    );
}
