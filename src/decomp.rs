//! Port of `decomp.hpp` and the basic typedefs used all over the code base.
//!
//! Rust already has `i8`, `u8`, `i16`, `u16`, `i32`, `u32`, `i64`, `u64`, `f32`, `f64`
//! as primitive types, so only the remaining C++ aliases live here.

/// C++ `BOOL` (32-bit Win32 boolean).
pub type BOOL = i32;
pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

/// C++ `HRESULT`. The web host uses the classic convention: `0` = success, `< 0` = failure.
pub type HRESULT = i32;
pub const D3D_OK: HRESULT = 0;
pub const D3DERR: HRESULT = -1;
pub const S_OK: HRESULT = 0;

#[inline]
pub fn SUCCEEDED(hr: HRESULT) -> bool {
    hr >= 0
}

#[inline]
pub fn FAILED(hr: HRESULT) -> bool {
    hr < 0
}

#[inline]
pub fn BOOL_TO_U8(value: bool) -> u8 {
    if value {
        1
    } else {
        0
    }
}
