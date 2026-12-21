//! Port of `pbg3/Pbg3Archive.hpp` + `.cpp`.
//!
//! Struct is reached as `crate::pbg3::Pbg3Archive::Pbg3Archive`.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables, unused_assignments, unused_mut, unused_unsafe)]

use core::ffi::c_void;
use crate::Global::{ZUN_ALLOC, ZUN_FREE};
use crate::decomp::{BOOL, FALSE, TRUE};
use crate::pbg3::FileAbstraction::PBG3_MAGIC;
use crate::pbg3::IPbg3Reader::IPbg3ReaderVtbl;
use crate::pbg3::Pbg3Entry::Pbg3Entry;
use crate::pbg3::Pbg3Reader::Pbg3Reader;

const LZSS_DICTSIZE: usize = 0x2000;
const LZSS_DICTSIZE_MASK: u32 = 0x1fff;
const LZSS_MIN_MATCH: i32 = 3;

pub struct Pbg3Archive {
    /// C++ `IPbg3Reader *reader`. `Option` represents the NULL fat pointer.
    pub reader: Option<*mut (dyn IPbg3ReaderVtbl + 'static)>,
    pub resData: *mut u8,
    pub numOfEntries: u32,
    pub fileTableOffset: u32,
    pub entries: *mut Pbg3Entry,
}

impl Pbg3Archive {
    pub const fn new() -> Pbg3Archive {
        Pbg3Archive {
            reader: None,
            resData: core::ptr::null_mut(),
            numOfEntries: 0,
            fileTableOffset: 0,
            entries: core::ptr::null_mut(),
        }
    }

    unsafe fn deleteReader(&mut self) {
        if let Some(reader) = self.reader.take() {
            drop(Box::from_raw(reader));
        }
    }

    /// `BOOL Pbg3Archive::Load(const char *path)`. Returns 0 on success.
    pub unsafe fn Load(&mut self, path: &str) -> BOOL {
        // C++: if (this->Release() == FALSE) return FALSE; Release always
        // returns TRUE in the original.
        self.Release();

        let fileReader = Box::into_raw(Box::new(Pbg3Reader::new()));
        self.reader = Some(fileReader as *mut (dyn IPbg3ReaderVtbl + 'static));
        if self.reader.is_none() {
            return FALSE;
        }

        if FALSE == (*fileReader).OpenArchive(path) {
            // SAFE_DELETE(this->reader);
            drop(Box::from_raw(fileReader));
            self.reader = None;
            return FALSE;
        }

        self.ParseHeader()
    }

    /// Dead KOG code: opens an archive stored as an RCDATA resource.
    pub unsafe fn LoadR(&mut self, _module: *mut c_void, _name: &str) -> BOOL {
        // TODO: Win32 FindResource/LoadResource/LockResource/SizeofResource
        // (RT_RCDATA) do not exist on the web host. Dead KOG code path
        // (CGrpLoader::LoadPR -> LzDecode::OpenR); stubbed out.
        FALSE
    }

    /// `BOOL Pbg3Archive::ParseHeader()`.
    pub unsafe fn ParseHeader(&mut self) -> BOOL {
        let reader = match self.reader {
            Some(r) => r,
            None => return FALSE,
        };
        if (*reader).ReadInt() != PBG3_MAGIC {
            self.deleteReader();
            return FALSE;
        }

        self.numOfEntries = (*reader).ReadVarInt();
        self.fileTableOffset = (*reader).ReadVarInt();
        if FALSE == (*reader).SeekToOffset(self.fileTableOffset) {
            self.deleteReader();
            return FALSE;
        }

        let bytes = (self.numOfEntries as usize) * core::mem::size_of::<Pbg3Entry>();
        let rawEntries = ZUN_ALLOC(bytes);
        if rawEntries.is_null() {
            self.deleteReader();
            return FALSE;
        }
        self.entries = rawEntries as *mut Pbg3Entry;
        core::ptr::write_bytes(self.entries, 0, self.numOfEntries as usize);

        for idx in 0..self.numOfEntries {
            let entry = self.entries.add(idx as usize);
            (*entry).lastWriteTime.dwHighDateTime = (*reader).ReadVarInt();
            (*entry).lastWriteTime.dwLowDateTime = (*reader).ReadVarInt();
            (*entry).checksum = (*reader).ReadVarInt();
            (*entry).dataOffset = (*reader).ReadVarInt();
            (*entry).uncompressedSize = (*reader).ReadVarInt();
            if FALSE == (*reader).ReadString((*entry).filename.as_mut_ptr(), 256) {
                self.deleteReader();
                ZUN_FREE(self.entries as *mut u8);
                self.entries = core::ptr::null_mut();
                return FALSE;
            }
        }

        TRUE
    }

    /// `BOOL Pbg3Archive::Release()` (always returns TRUE in the original).
    pub unsafe fn Release(&mut self) {
        self.fileTableOffset = 0;
        self.numOfEntries = 0;
        self.deleteReader();
        if !self.entries.is_null() {
            ZUN_FREE(self.entries as *mut u8);
            self.entries = core::ptr::null_mut();
        }
        if !self.resData.is_null() {
            ZUN_FREE(self.resData);
            self.resData = core::ptr::null_mut();
        }
    }

    /// `i32 Pbg3Archive::FindEntry(const char *path)`; returns -1 if absent.
    pub unsafe fn FindEntry(&mut self, path: &str) -> i32 {
        for entryIdx in 0..self.numOfEntries {
            let entry = &*self.entries.add(entryIdx as usize);
            if cstr_eq(path, &entry.filename) {
                return entryIdx as i32;
            }
        }
        -1
    }

    /// `u32 Pbg3Archive::GetEntrySize(u32 entryIdx)` (contract uses `i32`).
    pub unsafe fn GetEntrySize(&mut self, entryIdx: i32) -> i32 {
        if entryIdx < 0 || (entryIdx as u32) >= self.numOfEntries {
            return 0;
        }

        let entry = &*self.entries.add(entryIdx as usize);
        entry.uncompressedSize as i32
    }

    /// Overload `u32 Pbg3Archive::GetEntrySize(const char *path)`.
    pub unsafe fn GetEntrySizeByPath(&mut self, path: &str) -> i32 {
        let idx = self.FindEntry(path);
        self.GetEntrySize(idx)
    }

    /// `u32 Pbg3Archive::GetNumFiles() const`.
    pub fn GetNumFiles(&self) -> u32 {
        self.numOfEntries
    }

    /// `const char *Pbg3Archive::GetFileID(u32 entryIdx) const`.
    pub unsafe fn GetFileID(&self, entryIdx: u32) -> *const u8 {
        if entryIdx >= self.numOfEntries {
            return core::ptr::null();
        }
        (*self.entries.add(entryIdx as usize)).filename.as_ptr()
    }

    /// `u8 *Pbg3Archive::ReadEntryRaw(u32 *outSize, u32 *outChecksum, i32 entryIdx)`.
    pub unsafe fn ReadEntryRaw(
        &mut self,
        outSize: *mut u32,
        outChecksum: *mut u32,
        entryIdx: i32,
    ) -> *mut u8 {
        let reader = match self.reader {
            Some(r) => r,
            None => return core::ptr::null_mut(),
        };
        if entryIdx < 0 || (entryIdx as u32) >= self.numOfEntries {
            return core::ptr::null_mut();
        }
        if outSize.is_null() {
            return core::ptr::null_mut();
        }
        if outChecksum.is_null() {
            return core::ptr::null_mut();
        }

        let idx = entryIdx as usize;
        if FALSE == (*reader).SeekToOffset((*self.entries.add(idx)).dataOffset) {
            return core::ptr::null_mut();
        }

        let size: u32;
        if (entryIdx as u32) == self.numOfEntries - 1 {
            size = self
                .fileTableOffset
                .wrapping_sub((*self.entries.add(idx)).dataOffset);
        } else {
            size = (*self.entries.add(idx + 1))
                .dataOffset
                .wrapping_sub((*self.entries.add(idx)).dataOffset);
        }

        let data = ZUN_ALLOC(size as usize);
        if data.is_null() {
            return core::ptr::null_mut();
        }

        if FALSE == (*reader).Read(data, size) {
            ZUN_FREE(data);
            return core::ptr::null_mut();
        }

        *outChecksum = (*self.entries.add(idx)).checksum;
        *outSize = size;
        data
    }

    /// `u8 *Pbg3Archive::ReadDecompressEntry(u32 entryIdx, const char *filename)`.
    /// Returns a `ZUN_ALLOC`-ed buffer (caller frees it with `ZUN_FREE`).
    pub unsafe fn ReadDecompressEntry(&mut self, entryIdx: i32, filename: &str) -> *mut u8 {
        let _ = filename;
        if entryIdx < 0 || (entryIdx as u32) >= self.numOfEntries {
            return core::ptr::null_mut();
        }
        if self.reader.is_none() {
            return core::ptr::null_mut();
        }

        let out_size = self.GetEntrySize(entryIdx) as u32;
        let out = ZUN_ALLOC(out_size as usize);
        if out.is_null() {
            return core::ptr::null_mut();
        }
        let mut outPos: usize = 0;

        let mut size: u32 = out_size;
        let mut expectedCsum: u32 = 0;
        let rawData = self.ReadEntryRaw(&mut size, &mut expectedCsum, entryIdx);
        if rawData.is_null() {
            ZUN_FREE(out);
            return core::ptr::null_mut();
        }

        let mut inCursor = rawData;
        let mut inPos: i32 = 0;
        let mut inBitMask: u8 = 0x80;
        let mut checksum: u32 = 0;
        let inSize: i32 = size as i32;
        let mut dictHead: u32 = 1;
        let mut dict: [u8; LZSS_DICTSIZE] = [0u8; LZSS_DICTSIZE];

        let mut currByte: u32 = 0;
        let mut inBits: u32 = 0;
        let mut outBitMask: u32 = 0;
        let mut matchOffset: u32 = 0;
        let mut matchLength: i32 = 0;
        let mut opcode: u32 = 0;

        macro_rules! dec_next_bit {
            () => {{
                inBitMask >>= 1;
                if inBitMask == 0 {
                    inBitMask = 0x80;
                }
            }};
        }

        macro_rules! dec_handle_fetch_new_byte {
            () => {{
                if inBitMask == 0x80 {
                    if inPos >= inSize {
                        currByte = 0;
                    } else {
                        currByte = *inCursor as u32;
                        inCursor = inCursor.add(1);
                        inPos += 1;
                    }
                    checksum = checksum.wrapping_add(currByte);
                }
            }};
        }

        macro_rules! dec_read_flag_bit {
            () => {{
                dec_handle_fetch_new_byte!();
                opcode = currByte & (inBitMask as u32);
                dec_next_bit!();
            }};
        }

        macro_rules! dec_read_bits {
            ($bitsCount:expr) => {{
                outBitMask = 0x01u32 << (($bitsCount) - 1);
                inBits = 0;
                while outBitMask != 0 {
                    dec_handle_fetch_new_byte!();
                    if (currByte & (inBitMask as u32)) != 0 {
                        inBits |= outBitMask;
                    }
                    outBitMask >>= 1;
                    dec_next_bit!();
                }
            }};
        }

        macro_rules! dec_write_byte {
            ($data:expr) => {{
                let data_byte: u8 = $data;
                if outPos < out_size as usize {
                    *out.add(outPos) = data_byte;
                }
                outPos += 1;
                dict[dictHead as usize] = data_byte;
                dictHead = (dictHead + 1) & LZSS_DICTSIZE_MASK;
            }};
        }

        loop {
            dec_read_flag_bit!();

            // Read literal byte from next 8 bits
            if opcode != 0 {
                dec_read_bits!(8);
                dec_write_byte!(inBits as u8);
            }
            // Copy from dictionary, 13 bit offset, then 4 bit length
            else {
                dec_read_bits!(13);

                matchOffset = inBits;
                if matchOffset == 0 {
                    break;
                }

                dec_read_bits!(4);

                matchLength = inBits as i32 + 2;
                for i in 0..=matchLength {
                    let c = dict[((matchOffset.wrapping_add(i as u32)) & LZSS_DICTSIZE_MASK) as usize];
                    dec_write_byte!(c);
                }
            }
        }

        // Skip past any remaining bits in the data
        while inBitMask != 0x80 {
            dec_read_flag_bit!();
        }

        ZUN_FREE(rawData);

        if (*self.entries.add(entryIdx as usize)).checksum != checksum {
            ZUN_FREE(out);
            return core::ptr::null_mut();
        }

        let _ = expectedCsum;
        out
    }
}

fn cstr_eq(s: &str, cstr: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i: usize = 0;
    loop {
        let a = if i < bytes.len() { bytes[i] } else { 0 };
        let b = if i < cstr.len() { cstr[i] } else { 0 };
        if a != b {
            return false;
        }
        if a == 0 {
            return true;
        }
        i += 1;
    }
}

impl Default for Pbg3Archive {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Pbg3Archive {
    fn drop(&mut self) {
        unsafe {
            self.Release();
        }
    }
}
