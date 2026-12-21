//! Port of `pbg3/Pbg3Entry.hpp`.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

/// Win32 `FILETIME`.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}

/// On-disk archive entry (`Pbg3Entry`, 0x114 bytes in the original).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Pbg3Entry {
    pub lastWriteTime: FILETIME,
    pub uncompressedSize: u32,
    pub dataOffset: u32,
    pub checksum: u32,
    pub filename: [u8; 256],
}

impl Pbg3Entry {
    pub const fn zeroed() -> Pbg3Entry {
        Pbg3Entry {
            lastWriteTime: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
            uncompressedSize: 0,
            dataOffset: 0,
            checksum: 0,
            filename: [0u8; 256],
        }
    }
}

impl Default for Pbg3Entry {
    fn default() -> Self {
        Pbg3Entry::zeroed()
    }
}
