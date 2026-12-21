//! Port of `ZunMath.hpp`.

use crate::dx::D3DXVECTOR3;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Float2 {
    pub x: f32,
    pub y: f32,
}

impl Float2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Float3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Float3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct FloatRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl FloatRect {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// `ZUN_SQUARE(x)` — `((x) * (x))`.
#[inline]
pub fn ZUN_SQUARE(x: f32) -> f32 {
    x * x
}

/// `ZUN_MIN(x, y)` — `((x) > (y) ? (y) : (x))`.
#[inline]
pub fn ZUN_MIN(x: f32, y: f32) -> f32 {
    if x > y {
        y
    } else {
        x
    }
}

pub const ZUN_PI: f32 = 3.14159265358979323846_f32;
pub const ZUN_2PI: f32 = ZUN_PI * 2.0;
pub const ZUN_HALF_PI: f32 = ZUN_PI / 2.0;

/// `RADIANS(degrees)`.
#[inline]
pub fn RADIANS(degrees: f32) -> f32 {
    degrees * ZUN_PI / 180.0
}

/// `ZUN_LERP(start, end, time)` — `((end - start) * time + start)`.
#[inline]
pub fn ZUN_LERP(start: f32, end: f32, time: f32) -> f32 {
    (end - start) * time + start
}

/// `RAMP_UP(val, time, duration)`.
#[inline]
pub fn RAMP_UP(val: f32, time: f32, duration: f32) -> f32 {
    (time * val) / duration
}

/// `RAMP_DOWN(val, time, duration)`.
#[inline]
pub fn RAMP_DOWN(val: f32, time: f32, duration: f32) -> f32 {
    val - RAMP_UP(val, time, duration)
}

/// `RAMP_UP_RANGE(low, high, time, duration)`.
#[inline]
pub fn RAMP_UP_RANGE(low: f32, high: f32, time: f32, duration: f32) -> f32 {
    low + RAMP_UP(high, time, duration)
}

/// `RAMP_DOWN_RANGE(high, low, time, duration)`.
#[inline]
pub fn RAMP_DOWN_RANGE(high: f32, low: f32, time: f32, duration: f32) -> f32 {
    high - RAMP_UP(low, time, duration)
}

/// `SetVecCorners` from `ZunMath.hpp`.
pub fn SetVecCorners(
    top_left_corner: &mut D3DXVECTOR3,
    bottom_right_corner: &mut D3DXVECTOR3,
    center_position: &D3DXVECTOR3,
    size: &D3DXVECTOR3,
) {
    top_left_corner.x = center_position.x - size.x / 2.0;
    top_left_corner.y = center_position.y - size.y / 2.0;
    bottom_right_corner.x = size.x / 2.0 + center_position.x;
    bottom_right_corner.y = size.y / 2.0 + center_position.y;
}

/// Replacement for the x87 `sincos` macro / `fsincos_wrapper`:
/// returns `(sine, cosine)` of `angle` (radians).
#[inline]
pub fn sincos(angle: f32) -> (f32, f32) {
    (angle.sin(), angle.cos())
}

/// Replacement for the x87 `sincosmul` helper.
/// Writes `(cos(input) * multiplier, sin(input) * multiplier, unchanged z)` into `out_vel`.
#[inline]
pub fn sincosmul(out_vel: &mut D3DXVECTOR3, input: f32, multiplier: f32) {
    let (sine, cosine) = sincos(input);
    out_vel.x = cosine * multiplier;
    out_vel.y = sine * multiplier;
}

/// Replacement for the x87 `rintf` helper (round to nearest, ties to even — the x87 default).
#[inline]
pub fn rintf(value: f32) -> f32 {
    value.round_ties_even()
}
