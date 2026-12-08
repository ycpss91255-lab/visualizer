//! request_id → sequence index, so all outputs of one request share one time point (D14) [暫定].

use std::collections::{HashMap, VecDeque};
use std::fmt;

/// Assigns each request id an index on a sequence timeline: first seen → next index (0, 1, 2, …),
/// seen again → same index. Remembers at most `capacity` ids; the oldest (first in) is forgotten first,
/// and a forgotten id that shows up again gets a new index (indices are never reused).
#[derive(Debug, Clone)]
pub struct RequestTimeline {
    capacity: usize,
    indices: HashMap<String, u64>,
    order: VecDeque<String>,
    next: u64,
}

impl RequestTimeline {
    /// `capacity` = how many request ids are remembered; must be > 0.
    pub fn new(capacity: usize) -> Result<Self, TimelineError> {
        if capacity == 0 {
            return Err(TimelineError::ZeroCapacity);
        }
        Ok(Self {
            capacity,
            indices: HashMap::new(),
            order: VecDeque::new(),
            next: 0,
        })
    }

    /// Index for `request_id`; `None` for an empty id (no index consumed).
    pub fn index(&mut self, request_id: &str) -> Option<u64> {
        if request_id.is_empty() {
            return None;
        }
        if let Some(&index) = self.indices.get(request_id) {
            return Some(index);
        }
        if self.order.len() == self.capacity {
            self.forget_oldest();
        }
        let index = self.next;
        self.next += 1;
        let id = request_id.to_string();
        self.indices.insert(id.clone(), index);
        self.order.push_back(id);
        Some(index)
    }

    /// Drops the first-seen id still remembered (FIFO eviction).
    fn forget_oldest(&mut self) {
        if let Some(oldest) = self.order.pop_front() {
            self.indices.remove(&oldest);
        }
    }
}

/// Invalid `RequestTimeline` configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineError {
    /// Capacity must be at least 1.
    ZeroCapacity,
}

impl fmt::Display for TimelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimelineError::ZeroCapacity => write!(f, "request timeline capacity must be > 0"),
        }
    }
}

impl std::error::Error for TimelineError {}
