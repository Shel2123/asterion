/// Reduces an angle to 0..360 degrees.
pub fn norm360(x: f64) -> f64 {
    let r = x.rem_euclid(360.0);
    // rem_euclid may round a tiny negative number up to exactly 360.
    if r >= 360.0 { 0.0 } else { r }
}

/// The shorter arc between two longitudes, 0..=180 degrees.
pub fn separation(a: f64, b: f64) -> f64 {
    let d = (norm360(a) - norm360(b)).abs();
    if d > 180.0 { 360.0 - d } else { d }
}

/// How far the first longitude is ahead of the second by the shorter way, -180..180 degrees.
pub(crate) fn difference(a: f64, b: f64) -> f64 {
    norm360(a - b + 180.0) - 180.0
}
