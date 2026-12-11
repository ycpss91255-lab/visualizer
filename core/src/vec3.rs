//! Minimal f64 3-vector / quaternion helpers for the scene layer (no external dependency).

pub type Vec3 = [f64; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// Unit vector, or `None` when `a` is zero or non-finite.
pub fn normalize(a: Vec3) -> Option<Vec3> {
    normalize_with_norm(a).map(|(unit, _)| unit)
}

/// `(unit vector, |a|)`, or `None` when `a` is zero or non-finite.
pub fn normalize_with_norm(a: Vec3) -> Option<(Vec3, f64)> {
    let m = a.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if !is_usable_norm(m) || a.iter().any(|c| !c.is_finite()) {
        return None;
    }
    let scaled = scale(a, 1.0 / m);
    let n = norm(scaled);
    Some((scale(scaled, 1.0 / n), m * n))
}

/// A norm we can divide by: finite and nonzero.
fn is_usable_norm(n: f64) -> bool {
    n.is_finite() && n > 0.0
}

/// Narrowing cast; values beyond f32 range become ±inf.
pub fn to_f32(a: Vec3) -> [f32; 3] {
    [a[0] as f32, a[1] as f32, a[2] as f32]
}

/// `to_f32`, or `None` when any component is non-finite after narrowing (NaN, ±inf, or beyond f32 range).
pub fn to_finite_f32(a: Vec3) -> Option<[f32; 3]> {
    let v = to_f32(a);
    v.iter().all(|c| c.is_finite()).then_some(v)
}

/// Rotation matrix columns (images of x̂, ŷ, ẑ) of quaternion `[x, y, z, w]`, normalised first;
/// `None` when the quaternion is zero or non-finite.
pub fn quat_axes(q: [f64; 4]) -> Option<[Vec3; 3]> {
    // Scale by the largest |component| first so squaring cannot overflow (e.g. components of 1e200).
    let largest = q.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if !is_usable_norm(largest) || q.iter().any(|c| !c.is_finite()) {
        return None;
    }
    let q = q.map(|c| c / largest);
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let [x, y, z, w] = q.map(|c| c / n);
    Some([
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
        ],
        [
            2.0 * (x * y - w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + w * x),
        ],
        [
            2.0 * (x * z + w * y),
            2.0 * (y * z - w * x),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ])
}
