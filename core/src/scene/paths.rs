//! Entity path layout [暫定]: every path the scene layer emits is built here, so it changes in one place.
//! `root` is always chosen by the caller.

pub fn instance(root: &str, id: u32) -> String {
    format!("{root}/instances/{id}")
}

pub fn comparison(root: &str, a_id: u32, b_id: u32) -> String {
    format!("{root}/comparisons/{a_id}-{b_id}")
}

pub fn object(root: &str, id: u32) -> String {
    format!("{root}/objects/{id}")
}

pub fn pose_comparison(root: &str, id: u32) -> String {
    format!("{root}/pose_comparisons/{id}")
}

/// `{base}/{leaf}`, e.g. `child(base, "mask")`, `child(base, "plane/outline")`.
pub fn child(base: &str, leaf: &str) -> String {
    format!("{base}/{leaf}")
}
