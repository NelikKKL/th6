//! Port of `pbg3/IPbg3Reader.hpp` + `.cpp`.
//!
//! C++ uses an abstract base class with virtual methods. In Rust the shared
//! state lives in the `IPbg3Reader` struct and the virtual interface is the
//! `IPbg3ReaderVtbl` trait (implemented by `Pbg3Reader` and
//! `MemoryPbg3Reader`). Non-virtual methods are default trait methods so they
//! dispatch through the virtual `ReadBit`/`ReadBits` overrides exactly like the
//! original.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables)]

use crate::decomp::{BOOL, FALSE, TRUE};
use crate::pbg3::Pbg3Entry::FILETIME;

pub const PBG_EOF: i32 = -1;

/// Shared state of the C++ base class `IPbg3Reader` (0x18 bytes).
pub struct IPbg3Reader {
    pub offset: u32,
    pub fileSize: u32,
    pub curByte: u32,
    pub bitMask: u8,
    pub checksum: u32,
}

impl IPbg3Reader {
    pub const fn new() -> IPbg3Reader {
        IPbg3Reader {
            offset: 0,
            fileSize: 0,
            curByte: 0,
            bitMask: 0x80,
            checksum: 0,
        }
    }

    pub fn Reset(&mut self) {
        self.bitMask = 0x80;
        self.offset = 0;
        self.fileSize = 0;
        self.curByte = 0;
        self.checksum = 0;
    }

    pub fn GetSize(&self) -> u32 {
        self.fileSize
    }

    pub fn ResetChecksum(&mut self) {
        self.checksum = 0;
    }
}

impl Default for IPbg3Reader {
    fn default() -> Self {
        Self::new()
    }
}

pub trait IPbg3ReaderVtbl {
    fn base(&self) -> &IPbg3Reader;
    fn base_mut(&mut self) -> &mut IPbg3Reader;

    // --- non-virtual methods from IPbg3Reader.cpp ---------------------------

    fn GetSize(&self) -> u32 {
        self.base().fileSize
    }

    fn ResetChecksum(&mut self) {
        self.base_mut().checksum = 0;
    }

    fn ReadVarInt(&mut self) -> u32 {
        let mut res: u32 = 0;
        let mut varintHdr: i32 = 0;

        if self.ReadBit() != FALSE {
            varintHdr = 2;
        }
        if self.ReadBit() != FALSE {
            varintHdr |= 1;
        }

        let mut intLen: u32 = match varintHdr {
            0 => 0x80,
            1 => 0x8000,
            2 => 0x800000,
            _ => 0x80000000,
        };

        while intLen != 0 {
            if self.ReadBit() != FALSE {
                res |= intLen;
            }
            intLen >>= 1;
        }

        res
    }

    unsafe fn ReadString(&mut self, out: *mut u8, maxSize: u32) -> BOOL {
        if out.is_null() {
            return FALSE;
        }

        for idx in 0..maxSize {
            let c = self.ReadChar();
            *out.add(idx as usize) = c;
            if c == 0 {
                return TRUE;
            }
        }

        FALSE
    }

    fn ReadChar(&mut self) -> u8 {
        self.ReadBits(8) as u8
    }

    fn ReadInt(&mut self) -> u32 {
        let b0 = self.ReadBits(8);
        let b1 = b0.wrapping_add(self.ReadBits(8) << 8);
        let b2 = b1.wrapping_add(self.ReadBits(8) << 16);
        let b3 = b2.wrapping_add(self.ReadBits(8) << 24);

        b3
    }

    // --- virtual methods ----------------------------------------------------

    fn ReadBit(&mut self) -> BOOL;
    fn ReadBits(&mut self, numBits: u32) -> u32;
    fn ReadByte(&mut self) -> i32;
    fn SeekToOffset(&mut self, fileOffset: u32) -> BOOL;
    fn SeekToNextByte(&mut self) -> BOOL;
    unsafe fn Read(&mut self, data: *mut u8, bytesToRead: u32) -> BOOL;
    unsafe fn GetLastWriteTime(&mut self, lastWriteTime: *mut FILETIME) -> BOOL;
}
