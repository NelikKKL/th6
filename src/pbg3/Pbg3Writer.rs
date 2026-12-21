//! Port of `pbg3/Pbg3Writer.hpp` + `.cpp`.
//!
//! File-backed bit writer, counterpart of `Pbg3Reader` (decomped from Kioh
//! Gyoku; TH06 never writes archives). Mirrors the C++ multiple inheritance
//! with embedded `base` / `file` fields and implements `IPbg3WriterVtbl`.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables, unused_assignments)]

use crate::decomp::{BOOL, FALSE, TRUE};
use crate::pbg3::FileAbstraction::{FileAbstraction, FILE_BEGIN, INVALID_HANDLE_VALUE};
use crate::pbg3::IPbg3Reader::PBG_EOF;
use crate::pbg3::IPbg3Writer::{IPbg3Writer, IPbg3WriterVtbl};

pub struct Pbg3Writer {
    pub base: IPbg3Writer,
    pub file: FileAbstraction,
}

impl Pbg3Writer {
    pub fn new() -> Pbg3Writer {
        let mut base = IPbg3Writer::new();
        base.Reset();
        Pbg3Writer { base, file: FileAbstraction::new() }
    }

    pub fn OpenArchive(&mut self, path: &str) -> BOOL {
        self.Close();
        self.base.Reset();
        (FALSE != self.file.Open(path, "w")) as BOOL
    }

    pub fn Close(&mut self) {
        if self.file.handle != 0 {
            self.SeekToNextByte();
            self.file.Close();
        }
        self.base.Reset();
    }
}

impl Default for Pbg3Writer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Pbg3Writer {
    fn drop(&mut self) {
        self.Close();
    }
}

impl IPbg3WriterVtbl for Pbg3Writer {
    fn base(&self) -> &IPbg3Writer {
        &self.base
    }

    fn base_mut(&mut self) -> &mut IPbg3Writer {
        &mut self.base
    }

    fn WriteBit(&mut self, bit: BOOL) -> BOOL {
        if self.file.handle == 0 {
            return FALSE;
        }
        if bit != FALSE {
            self.base.curByte |= self.base.bitMask as u32;
        }
        self.base.bitMask >>= 1;
        if self.base.bitMask == 0 {
            if self.file.WriteByte(self.base.curByte as i32) != self.base.curByte as i32 {
                return FALSE;
            }
            self.base.offset = self.base.offset.wrapping_add(1);
            let pos = self.GetPosition();
            self.base.fileSize = core::cmp::max(self.base.fileSize, pos);
            self.base.checksum = self.base.checksum.wrapping_add(self.base.curByte);
            self.base.curByte = 0;
            self.base.bitMask = 0x80;
        }
        TRUE
    }

    fn WriteBits(&mut self, value: u32, numBits: u32) -> BOOL {
        let mut mask: u32 = 1u32 << (numBits - 1);
        if self.file.handle == 0 {
            return FALSE;
        }
        while mask != 0 {
            if (value & mask) != 0 {
                self.base.curByte |= self.base.bitMask as u32;
            }
            self.base.bitMask >>= 1;
            if self.base.bitMask == 0 {
                if self.file.WriteByte(self.base.curByte as i32) != self.base.curByte as i32 {
                    return FALSE;
                }
                self.base.offset = self.base.offset.wrapping_add(1);
                let pos = self.GetPosition();
                self.base.fileSize = core::cmp::max(self.base.fileSize, pos);
                self.base.checksum = self.base.checksum.wrapping_add(self.base.curByte);
                self.base.curByte = 0;
                self.base.bitMask = 0x80;
            }
            mask >>= 1;
        }
        TRUE
    }

    fn WriteByte(&mut self, value: i32) -> i32 {
        if PBG_EOF == self.file.WriteByte(value) {
            return PBG_EOF;
        }
        self.base.offset = self.base.offset.wrapping_add(1);
        let pos = self.GetPosition();
        self.base.fileSize = core::cmp::max(self.base.fileSize, pos);
        value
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
        self.base.checksum = 0;
        self.base.offset = fileOffset;
        let pos = self.GetPosition();
        self.base.fileSize = core::cmp::max(self.base.fileSize, pos);
        TRUE
    }

    fn SeekToNextByte(&mut self) -> BOOL {
        if self.file.handle == 0 {
            return FALSE;
        }
        while self.base.bitMask != 0x80 {
            self.WriteBit(0);
        }
        TRUE
    }

    unsafe fn Write(&mut self, data: *const u8, length: u32) -> BOOL {
        let mut written: u32 = 0;
        if FALSE == self.SeekToNextByte() {
            return FALSE;
        }
        self.file.Write(data, length, &mut written)
    }
}
