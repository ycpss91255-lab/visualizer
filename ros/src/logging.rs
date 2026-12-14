use std::collections::HashMap;
use std::fmt::Display;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use log::{Level, LevelFilter, Log, Metadata, Record, SetLoggerError};
use rclrs::{LogSeverity, Logger, Node, ToLogParams};

pub fn severity(level: Level) -> LogSeverity {
    match level {
        Level::Trace | Level::Debug => LogSeverity::Debug,
        Level::Info => LogSeverity::Info,
        Level::Warn => LogSeverity::Warn,
        Level::Error => LogSeverity::Error,
    }
}

pub const THROTTLE_PERIOD: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub struct Throttle {
    period: Duration,
    last: HashMap<(String, u32, String), Instant>,
}

impl Throttle {
    pub fn new(period: Duration) -> Self {
        Self {
            period,
            last: HashMap::new(),
        }
    }

    pub fn allow(&mut self, file: &str, line: u32, now: Instant) -> bool {
        self.allow_key((file.to_owned(), line, String::new()), now)
    }

    pub fn allow_record(&mut self, record: &Record, now: Instant) -> bool {
        let file = record.file().unwrap_or(record.target());
        let line = record.line().unwrap_or(0);
        self.allow_key((file.to_owned(), line, record.target().to_owned()), now)
    }

    fn allow_key(&mut self, key: (String, u32, String), now: Instant) -> bool {
        if let Some(last) = self.last.get_mut(&key) {
            if now.saturating_duration_since(*last) < self.period {
                return false;
            }
            *last = now;
            return true;
        }
        self.last.insert(key, now);
        true
    }
}

pub fn skipped(port: &str, error: &dyn Display) {
    log::warn!(target: port, "{port}: skipped message: {error}");
}

pub fn install(node: &Node) -> Result<(), SetLoggerError> {
    log::set_boxed_logger(Box::new(RosLog {
        logger: node.logger().clone(),
        throttle: Mutex::new(Throttle::new(THROTTLE_PERIOD)),
    }))?;
    log::set_max_level(LevelFilter::Trace);
    Ok(())
}

struct RosLog {
    logger: Logger,
    throttle: Mutex<Throttle>,
}

impl Log for RosLog {
    fn enabled(&self, _: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        let allowed = self
            .throttle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .allow_record(record, Instant::now());
        if !allowed {
            return;
        }
        rclrs::log!(
            self.logger.severity(severity(record.level())),
            "{}",
            record.args()
        );
    }

    fn flush(&self) {}
}
