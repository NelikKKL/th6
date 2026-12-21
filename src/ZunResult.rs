//! Port of `ZunResult.hpp`.

/// Return type of most engine routines (`enum ZunResult` in C++).
pub type ZunResult = i32;

pub const ZUN_SUCCESS: ZunResult = 0;
pub const ZUN_ERROR: ZunResult = -1;
