//! Port of `DebugPrint.hpp`.
//!
//! The original is a no-op in release builds and `printf`s in debug builds.
//! On the web host we forward to the JS console (debug channel).

#[inline]
pub fn DebugPrint(msg: &str) {
    crate::host::log_debug(msg);
}

/// Convenience macro: `dprint!("add calc chain (pri = {})", pri)`.
#[macro_export]
macro_rules! dprint {
    ($($arg:tt)*) => {
        $crate::DebugPrint::DebugPrint(&format!($($arg)*))
    };
}
