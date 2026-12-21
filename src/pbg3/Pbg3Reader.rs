//! Port of `pbg3/Pbg3Reader.hpp` + `.cpp`.
//!
//! File-backed bit reader (`class Pbg3Reader : public IPbg3Reader, public
//! FileAbstraction`). Rust has no multiple inheritance, so the two bases are
//! embedded as `base` and `file`; `IPbg3ReaderVtbl` is implemented for
//! virtual dispatch through `Pbg3Archive`.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables, unused_assignments)]

use crate::decomp::{BOOL, FALSE, TRUE};
use crate::pbg3::FileAbstraction::{FileAbstraction, FILE_BEGIN, INVALID_HANDLE_VALUE};
use crate::pbg3::IPbg3Reader::{IPbg3Reader, IPbg3ReaderVtbl, PBG_EOF};
use crate::pbg3::Pbg3Entry::FILETIME;

pub struct Pbg3Reader {
    pub base: IPbg3Reader,
    pub file: FileAbstraction,
}

impl Pbg3Reader {
    pub fn new() -> Pbg3Reader {
        let mut base = IPbg3Reader::new();
        base.Reset();
        Pbg3Reader { base, file: FileAbstraction::new() }
    }

    pub fn OpenArchive(&mut self, path: &str) -> BOOL {
        self.Close();
        self.base.Reset();
        if FALSE == self.file.Open(path, "r") {
            return FALSE;
        }
        self.base.fileSize = self.file.GetSize();
        TRUE
    }

    pub fn Close(&mut self) {
        self.file.Close();
        self.base.Reset();
    }
}

impl Default for Pbg3Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Pbg3Reader {
    fn drop(&mut self) {
        self.Close();
    }
}

impl IPbg3ReaderVtbl for Pbg3Reader {
    fn base(&self) -> &IPbg3Reader {
        &self.base
    }

    fn base_mut(&mut self) -> &mut IPbg3Reader {
        &mut self.base
    }

    fn ReadBit(&mut self) -> BOOL {
        if self.file.handle == 0 {
            return FALSE;
        }

        if self.base.bitMask == 0x80 {
            let b = self.file.ReadByte();
            if b == PBG_EOF {
                return FALSE;
            }
            self.base.curByte = b as u32;
            self.base.offset = self.base.offset.wrapping_add(1);
            self.base.checksum = self.base.checksum.wrapping_add(self.base.curByte);
        }

        let res = self.base.curByte & self.base.bitMask as u32;
        self.base.bitMask >>= 1;
        if self.base.bitMask == 0 {
            self.base.bitMask = 0x80;
        }
        (res != 0) as BOOL
    }

    fn ReadBits(&mut self, numBits: u32) -> u32 {
        let mut remainingBits: u32 = 1u32 << (numBits - 1);
        let mut result: u32 = 0;

        if self.file.handle == 0 {
            return 0;
        }

        while remainingBits != 0 {
            if self.base.bitMask == 0x80 {
                let b = self.file.ReadByte();
                if b == PBG_EOF {
                    return 0;
                }
                self.base.curByte = b as u32;
                self.base.offset = self.base.offset.wrapping_add(1);
                self.base.checksum = self.base.checksum.wrapping_add(self.base.curByte);
            }
            let bitIdx: u32 = self.base.bitMask as u32;
            if (bitIdx & self.base.curByte) != 0 {
                result |= remainingBits;
            }
            remainingBits >>= 1;
            self.base.bitMask >>= 1;
            if self.base.bitMask == 0 {
                self.base.bitMask = 0x80;
            }
        }

        result
    }

    fn ReadByte(&mut self) -> i32 {
        if self.base.offset < self.base.fileSize {
            self.base.offset = self.base.offset.wrapping_add(1);
        }

        self.file.ReadByte()
    }

    fn SeekToOffset(&mut self, fileOffset: u32) -> BOOL {
        if fileOffset >= self.base.fileSize {
            return FALSE;
        }

        if FALSE == self.SeekToNextByte() {
            return FALSE;
        }

        if FALSE == self.file.Seek(fileOffset, FILE_BEGIN) {
            return FALSE;
        }

        self.base.offset = fileOffset;
        self.base.checksum = 0;
        TRUE
    }

    fn SeekToNextByte(&mut self) -> BOOL {
        if self.file.handle == 0 {
            return FALSE;
        }

        while self.base.bitMask != 0x80 {
            self.ReadBit();
        }
        TRUE
    }

    unsafe fn Read(&mut self, data: *mut u8, bytesToRead: u32) -> BOOL {
        let mut numBytesRead: u32 = 0;

        self.SeekToNextByte();
        self.file.Read(data, bytesToRead, &mut numBytesRead)
    }

    unsafe fn GetLastWriteTime(&mut self, lastWriteTime: *mut FILETIME) -> BOOL {
        if self.file.handle == INVALID_HANDLE_VALUE {
            return FALSE;
        }

        // TODO: GetFileTime(handle) has no equivalent in the host fs API.
        let _ = lastWriteTime;
        FALSE
    }
}
