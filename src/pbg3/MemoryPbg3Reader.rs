//! Port of `pbg3/MemoryPbg3Reader.hpp` + `.cpp`.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables, unused_assignments)]

use crate::decomp::{BOOL, FALSE, TRUE};
use crate::pbg3::IPbg3Reader::{IPbg3Reader, IPbg3ReaderVtbl, PBG_EOF};
use crate::pbg3::Pbg3Entry::FILETIME;

pub struct MemoryPbg3Reader {
    pub base: IPbg3Reader,
    pub lastWriteTime: FILETIME,
    pub data: *mut u8,
}

impl MemoryPbg3Reader {
    pub fn new() -> MemoryPbg3Reader {
        let mut base = IPbg3Reader::new();
        base.Reset();
        MemoryPbg3Reader {
            base,
            lastWriteTime: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
            data: core::ptr::null_mut(),
        }
    }

    pub unsafe fn Attach(&mut self, buffer: *mut u8, length: u32, time: *const FILETIME) -> BOOL {
        self.Detach();
        if buffer.is_null() {
            return FALSE;
        }
        if length == 0 {
            return FALSE;
        }
        self.base.fileSize = length;
        self.data = buffer;
        if !time.is_null() {
            self.lastWriteTime = *time;
        } else {
            // TODO: GetSystemTime/SystemTimeToFileTime are unavailable on the
            // web host; approximate with host milliseconds in the low DWORD.
            let now = crate::host::time_ms();
            self.lastWriteTime = FILETIME { dwLowDateTime: now, dwHighDateTime: 0 };
        }
        TRUE
    }

    pub fn Detach(&mut self) {
        self.SeekToNextByte();
        self.data = core::ptr::null_mut();
        self.base.fileSize = 0;
        self.base.Reset();
    }
}

impl Default for MemoryPbg3Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MemoryPbg3Reader {
    fn drop(&mut self) {
        self.Detach();
    }
}

impl IPbg3ReaderVtbl for MemoryPbg3Reader {
    fn base(&self) -> &IPbg3Reader {
        &self.base
    }

    fn base_mut(&mut self) -> &mut IPbg3Reader {
        &mut self.base
    }

    fn ReadBit(&mut self) -> BOOL {
        if self.data.is_null() {
            return FALSE;
        }
        if self.base.bitMask == 0x80 {
            let b = self.ReadByte();
            if b == PBG_EOF {
                return FALSE;
            }
            self.base.curByte = b as u32;
            self.base.checksum = self.base.checksum.wrapping_add(self.base.curByte);
        }
        let result = self.base.curByte & self.base.bitMask as u32;
        self.base.bitMask >>= 1;
        if self.base.bitMask == 0 {
            self.base.bitMask = 0x80;
        }
        (result != 0) as BOOL
    }

    fn ReadBits(&mut self, numBits: u32) -> u32 {
        let mut mask: u32 = 1u32 << (numBits - 1);
        let mut result: u32 = 0;
        if self.data.is_null() {
            return 0;
        }
        while mask != 0 {
            if self.base.bitMask == 0x80 {
                let b = self.ReadByte();
                if b == PBG_EOF {
                    return 0;
                }
                self.base.curByte = b as u32;
                self.base.checksum = self.base.checksum.wrapping_add(self.base.curByte);
            }
            if (self.base.curByte & self.base.bitMask as u32) != 0 {
                result |= mask;
            }
            mask >>= 1;
            self.base.bitMask >>= 1;
            if self.base.bitMask == 0 {
                self.base.bitMask = 0x80;
            }
        }
        result
    }

    fn ReadByte(&mut self) -> i32 {
        if self.data.is_null() {
            return PBG_EOF;
        }
        if self.base.offset >= self.base.fileSize {
            return PBG_EOF;
        }
        let b = unsafe { *self.data.add(self.base.offset as usize) };
        self.base.offset = self.base.offset.wrapping_add(1);
        b as i32
    }

    fn SeekToOffset(&mut self, fileOffset: u32) -> BOOL {
        if fileOffset >= self.base.fileSize {
            return FALSE;
        }
        if FALSE == self.SeekToNextByte() {
            return FALSE;
        }
        self.base.offset = fileOffset;
        self.base.ResetChecksum();
        TRUE
    }

    fn SeekToNextByte(&mut self) -> BOOL {
        if self.data.is_null() {
            return FALSE;
        }
        while self.base.bitMask != 0x80 {
            self.ReadBit();
        }
        TRUE
    }

    unsafe fn Read(&mut self, out: *mut u8, length: u32) -> BOOL {
        if FALSE == self.SeekToNextByte() {
            return FALSE;
        }
        if self.data.is_null() {
            return FALSE;
        }
        if self.base.offset >= self.base.fileSize {
            return FALSE;
        }
        let mut copied = self.base.fileSize - self.base.offset;
        if copied >= length {
            copied = length;
        }
        core::ptr::copy_nonoverlapping(self.data.add(self.base.offset as usize), out, copied as usize);
        self.base.offset = self.base.offset.wrapping_add(copied);
        (length == copied) as BOOL
    }

    unsafe fn GetLastWriteTime(&mut self, time: *mut FILETIME) -> BOOL {
        if time.is_null() {
            return FALSE;
        }
        *time = self.lastWriteTime;
        TRUE
    }
}
