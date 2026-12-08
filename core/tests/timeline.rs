//! Known-answer tests for `RequestTimeline` (API contract: "Cycle 9: request_id -> one time point" [暫定]).

use visualizer_core::timeline::{RequestTimeline, TimelineError};

fn timeline(capacity: usize) -> RequestTimeline {
    RequestTimeline::new(capacity).expect("capacity > 0 is valid")
}

#[test]
fn capacity_zero_is_an_error() {
    let Err(err) = RequestTimeline::new(0) else {
        panic!("capacity 0 must be rejected");
    };
    assert!(!err.to_string().is_empty());
}

#[test]
fn timeline_error_is_a_displayable_std_error() {
    fn assert_error<E: std::error::Error + std::fmt::Display>() {}
    assert_error::<TimelineError>();
}

#[test]
fn new_ids_get_consecutive_indices_from_zero() {
    let mut t = timeline(8);
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("c"), Some(2));
}

#[test]
fn repeated_id_returns_the_same_index() {
    let mut t = timeline(8);
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("c"), Some(2));
}

#[test]
fn empty_id_is_none_and_consumes_no_index() {
    let mut t = timeline(8);
    assert_eq!(t.index(""), None);
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index(""), None);
    assert_eq!(t.index("b"), Some(1));
}

#[test]
fn oldest_id_is_forgotten_and_gets_a_new_index_when_seen_again() {
    let mut t = timeline(2);
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("c"), Some(2)); // a forgotten
    assert_eq!(t.index("b"), Some(1)); // still known
    assert_eq!(t.index("a"), Some(3)); // new index, 0 never reused; b forgotten
    assert_eq!(t.index("c"), Some(2));
    assert_eq!(t.index("b"), Some(4));
}

#[test]
fn eviction_is_first_in_first_out_not_least_recently_used() {
    let mut t = timeline(2);
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("a"), Some(0)); // a repeat does not refresh a's position
    assert_eq!(t.index("c"), Some(2)); // evicts a (first in), not b
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("a"), Some(3));
}

#[test]
fn capacity_one_keeps_only_the_latest_id() {
    let mut t = timeline(1);
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("a"), Some(0));
    assert_eq!(t.index("b"), Some(1));
    assert_eq!(t.index("a"), Some(2));
    assert_eq!(t.index("b"), Some(3));
}
