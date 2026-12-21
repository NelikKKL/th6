//! Port of `pbg3/IPbg3Writer.hpp` + `.cpp`.
//!
//! Counterpart of `IPbg3Reader` for archive writing (reconstructed from Kioh
//! Gyoku; TH06 never writes archives). As with the reader, the virtual methods
//! live in the `IPbg3WriterVtbl` trait, shared fields in `IPbg3Writer`.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables)]

use crate::decomp::{BOOL, FALSE, TRUE};

/// Shared state of the C++ base class `IPbg3Writer` (0x18 bytes).
pub struct IPbg3Writer {
    pub offset: u32,
    pub fileSize: u32,
    pub curByte: u32,
    pub bitMask: u8,
    pub checksum: u32,
}

impl IPbg3Writer {
    pub const fn new() -> IPbg3Writer {
        IPbg3Writer {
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

    pub fn GetPosition(&self) -> u32 {
        self.offset
    }

    pub fn GetSize(&self) -> u32 {
        self.fileSize
    }

    pub fn GetChecksum(&self) -> u32 {
        self.checksum
    }

    pub fn ResetChecksum(&mut self) {
        self.checksum = 0;
    }
}

impl Default for IPbg3Writer {
    fn default() -> Self {
        Self::new()
    }
}

pub trait IPbg3WriterVtbl {
    fn base(&self) -> &IPbg3Writer;
    fn base_mut(&mut self) -> &mut IPbg3Writer;

    // --- non-virtual methods from IPbg3Writer.cpp ---------------------------

    fn Reset(&mut self) {
        self.base_mut().Reset();
    }

    fn GetPosition(&self) -> u32 {
        self.base().offset
    }

    fn GetSize(&self) -> u32 {
        self.base().fileSize
    }

    fn GetChecksum(&self) -> u32 {
        self.base().checksum
    }

    fn ResetChecksum(&mut self) {
        self.base_mut().checksum = 0;
    }

    fn WriteVarInt(&mut self, value: u32) -> BOOL {
        let mask: u32;
        if value < 0x100 {
            self.WriteBits(0, 2);
            mask = 0x80;
        } else if value < 0x10000 {
            self.WriteBits(1, 2);
            mask = 0x8000;
        } else if value < 0x1000000 {
            self.WriteBits(2, 2);
            mask = 0x800000;
        } else {
            self.WriteBits(3, 2);
            mask = 0x80000000;
        }
        let mut mask = mask;
        loop {
            self.WriteBit((value & mask) as BOOL);
            mask >>= 1;
            if mask == 0 {
                break;
            }
        }
        TRUE
    }

    unsafe fn WriteString(&mut self, value: *const u8) -> BOOL {
        if value.is_null() {
            return FALSE;
        }
        let mut p = value;
        while *p != 0 {
            self.WriteChar(*p);
            p = p.add(1);
        }
        self.WriteChar(0);
        TRUE
    }

    fn WriteChar(&mut self, value: u8) -> BOOL {
        self.WriteBits(value as u32, 8)
    }

    fn WriteInt(&mut self, value: u32) -> BOOL {
        // MAKE_INV_DWORD(bytes[0], bytes[1], bytes[2], bytes[3]) on a
        // little-endian machine is `value.swap_bytes()`.
        self.WriteBits(value.swap_bytes(), 32)
    }

    // --- virtual methods ----------------------------------------------------

    fn WriteBit(&mut self, bit: BOOL) -> BOOL;
    fn WriteBits(&mut self, value: u32, numBits: u32) -> BOOL;
    fn WriteByte(&mut self, value: i32) -> i32;
    fn SeekToOffset(&mut self, fileOffset: u32) -> BOOL;
    fn SeekToNextByte(&mut self) -> BOOL;
    unsafe fn Write(&mut self, data: *const u8, length: u32) -> BOOL;
}
