//! Port of `BuildVersion.hpp`.
//!
//! The web port targets exactly one build: 1.02h. All `BUILT_SINCE` / `BUILT_BEFORE`
//! conditionals from the C++ sources are resolved for 1.02h when porting code.

pub const BUILD_VERSION_008P: u32 = 0x00081;
pub const BUILD_VERSION_013: u32 = 0x00130;
pub const BUILD_VERSION_013A: u32 = 0x00131;
pub const BUILD_VERSION_100: u32 = 0x01000;
pub const BUILD_VERSION_101: u32 = 0x01010;
pub const BUILD_VERSION_102: u32 = 0x01020;
pub const BUILD_VERSION_102B: u32 = 0x01022;
pub const BUILD_VERSION_102C: u32 = 0x01023;
pub const BUILD_VERSION_102D: u32 = 0x01024;
pub const BUILD_VERSION_102F: u32 = 0x01026;
pub const BUILD_VERSION_102G: u32 = 0x01027;
pub const BUILD_VERSION_102H: u32 = 0x01028;

/// The only build version implemented by this port.
pub const BUILD_VERSION: u32 = BUILD_VERSION_102H;

/// Config / replay format version (1.02).
pub const GAME_VERSION: u32 = 0x0102;

pub const BUILD_ORDER_008P: u32 = 0;
pub const BUILD_ORDER_100: u32 = 1;
pub const BUILD_ORDER_101: u32 = 2;
pub const BUILD_ORDER_102: u32 = 3;
pub const BUILD_ORDER_102B: u32 = 4;
pub const BUILD_ORDER_102C: u32 = 5;
pub const BUILD_ORDER_013: u32 = 6;
pub const BUILD_ORDER_102D: u32 = 7;
pub const BUILD_ORDER_102F: u32 = 8;
pub const BUILD_ORDER_013A: u32 = 9;
pub const BUILD_ORDER_102G: u32 = 10;
pub const BUILD_ORDER_102H: u32 = 11;

pub const BUILD_ORDER: u32 = BUILD_ORDER_102H;
