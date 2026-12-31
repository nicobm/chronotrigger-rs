//! Small Python-semantics helpers (floor division, modulo, round-half-even).

#[must_use]
pub fn pymod(a: i32, b: i32) -> i32 {
    if b == 0 {
        return 0;
    }
    a.rem_euclid(b)
}

#[must_use]
pub fn pydiv(a: i32, b: i32) -> i32 {
    if b == 0 {
        return 0;
    }
    a.div_euclid(b)
}

#[must_use]
pub fn pyround(x: f64) -> i64 {
    x.round_ties_even() as i64
}

#[must_use]
pub fn pyround_i32(x: f64) -> i32 {
    x.round_ties_even() as i32
}

#[must_use]
pub fn clamp(value: i32, low: i32, high: i32) -> i32 {
    value.max(low).min(high)
}
