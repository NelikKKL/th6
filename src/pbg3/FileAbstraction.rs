//! Port of `pbg3/FileAbstraction.hpp` + `.cpp`.
//!
//! Win32 file access is routed through `crate::host` (`fs_open`/`fs_len`/
//! `fs_read`/`fs_close`/`fs_write`). The host API is a sequential, whole-file
//! stream with no seek, so `FileAbstraction` buffers the file contents in
//! memory and writes them back on `Close` (mirrors the original semantics for
//! all uses in pbg3: the writer patching its header at offset 4 etc.).

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::Global::{ZUN_ALLOC, ZUN_FREE};
use crate::decomp::{BOOL, FALSE, TRUE};
use crate::host;
use crate::pbg3::IPbg3Reader::PBG_EOF;

pub type HANDLE = u32;

pub const INVALID_HANDLE_VALUE: HANDLE = 0xFFFF_FFFF;

pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;

pub const FILE_BEGIN: u32 = 0;
pub const FILE_CURRENT: u32 = 1;
pub const FILE_END: u32 = 2;

/// `mmioFOURCC('P', 'B', 'G', '3')`.
pub const PBG3_MAGIC: u32 = 0x33474250;

pub struct FileAbstraction {
    pub handle: HANDLE,
    pub access: u32,

    // Rust-side host emulation state (no Win32 HANDLE / SetFilePointer in host).
    pub path: String,
    pub buffer: Vec<u8>,
    pub pos: u32,
}

impl FileAbstraction {
    pub fn new() -> FileAbstraction {
        FileAbstraction {
            handle: INVALID_HANDLE_VALUE,
            access: 0,
            path: String::new(),
            buffer: Vec::new(),
            pos: 0,
        }
    }

    pub fn Open(&mut self, filename: &str, mode: &str) -> BOOL {
        let mut isAppendMode = FALSE;
        let mut modeKind: u8 = 0; // b'r', b'w', b'a'

        self.Close();

        for &curMode in mode.as_bytes() {
            if curMode == b'r' {
                self.access = GENERIC_READ;
                modeKind = b'r';
                break;
            }
            if curMode == b'w' {
                // DeleteFile(filename) in the original. We don't have a
                // delete/truncate call: fs_write an empty file now.
                if host::fs_write(filename, &[]) < 0 {
                    // TODO: host has no way to distinguish all CreateFile
                    // failures; report a failed truncate as open failure.
                    self.access = 0;
                    return FALSE;
                }
                self.access = GENERIC_WRITE;
                modeKind = b'w';
                break;
            }
            if curMode == b'a' {
                isAppendMode = TRUE;
                self.access = GENERIC_WRITE;
                modeKind = b'a';
                break;
            }
        }

        if modeKind == 0 {
            self.access = 0;
            return FALSE;
        }

        self.path = String::from(filename);

        if modeKind == b'r' {
            let hostHandle = host::fs_open(filename);
            if hostHandle == 0 {
                self.path.clear();
                self.access = 0;
                return FALSE;
            }
            let size = host::fs_len(hostHandle);
            let mut buf: Vec<u8> = vec![0u8; size as usize];
            if size > 0 {
                unsafe {
                    host::fs_read(hostHandle, buf.as_mut_ptr(), size);
                }
            }
            host::fs_close(hostHandle);
            self.buffer = buf;
            self.pos = 0;
        } else {
            if isAppendMode != FALSE {
                let hostHandle = host::fs_open(filename);
                if hostHandle != 0 {
                    let size = host::fs_len(hostHandle);
                    let mut buf: Vec<u8> = vec![0u8; size as usize];
                    if size > 0 {
                        unsafe {
                            host::fs_read(hostHandle, buf.as_mut_ptr(), size);
                        }
                    }
                    host::fs_close(hostHandle);
                    self.buffer = buf;
                } else {
                    self.buffer.clear();
                }
                self.pos = self.buffer.len() as u32;
            } else {
                self.buffer.clear();
                self.pos = 0;
            }
        }

        // Valid pseudo-handle: the real host handle was closed after buffering.
        self.handle = 1;
        TRUE
    }

    pub fn Close(&mut self) {
        if self.handle != INVALID_HANDLE_VALUE {
            if self.access == GENERIC_WRITE && !self.path.is_empty() {
                let _ = host::fs_write(&self.path, &self.buffer);
            }
            self.handle = INVALID_HANDLE_VALUE;
            self.access = 0;
            self.path.clear();
            self.buffer.clear();
            self.pos = 0;
        }
    }

    pub unsafe fn Read(&mut self, data: *mut u8, dataLen: u32, numBytesRead: *mut u32) -> BOOL {
        if self.access != GENERIC_READ {
            return FALSE;
        }

        let available = self.buffer.len().saturating_sub(self.pos as usize);
        let n = (dataLen as usize).min(available);
        if n > 0 && !data.is_null() {
            core::ptr::copy_nonoverlapping(self.buffer.as_ptr().add(self.pos as usize), data, n);
        }
        self.pos = self.pos.wrapping_add(n as u32);
        if !numBytesRead.is_null() {
            *numBytesRead = n as u32;
        }
        TRUE
    }

    pub unsafe fn Write(&mut self, data: *const u8, dataLen: u32, outWritten: *mut u32) -> BOOL {
        if self.access != GENERIC_WRITE {
            return FALSE;
        }

        let n = dataLen as usize;
        let start = self.pos as usize;
        if start + n > self.buffer.len() {
            self.buffer.resize(start + n, 0);
        }
        if n > 0 && !data.is_null() {
            core::ptr::copy_nonoverlapping(data, self.buffer.as_mut_ptr().add(start), n);
        }
        self.pos = (start + n) as u32;
        if !outWritten.is_null() {
            *outWritten = dataLen;
        }
        TRUE
    }

    pub fn ReadByte(&mut self) -> i32 {
        let mut data: u8 = 0;
        let mut outBytesRead: u32 = 0;

        if FALSE == unsafe { self.Read(&mut data as *mut u8, 1, &mut outBytesRead) } {
            return PBG_EOF;
        }
        if outBytesRead == 0 {
            PBG_EOF
        } else {
            data as i32
        }
    }

    pub fn WriteByte(&mut self, b: i32) -> i32 {
        let outByte: u8 = b as u8;
        let mut outBytesWritten: u32 = 0;

        if FALSE == unsafe { self.Write(&outByte as *const u8, 1, &mut outBytesWritten) } {
            return PBG_EOF;
        }
        if outBytesWritten == 0 {
            PBG_EOF
        } else {
            b
        }
    }

    pub fn Seek(&mut self, amount: u32, seekFrom: u32) -> BOOL {
        if INVALID_HANDLE_VALUE == self.handle {
            return FALSE;
        }

        let newPos: i64 = match seekFrom {
            FILE_BEGIN => amount as i64,
            FILE_CURRENT => self.pos as i64 + amount as i64,
            FILE_END => self.buffer.len() as i64 + amount as i64,
            _ => return FALSE,
        };
        if newPos < 0 {
            return FALSE;
        }
        self.pos = newPos as u32;
        TRUE
    }

    pub fn Tell(&mut self) -> u32 {
        if INVALID_HANDLE_VALUE == self.handle {
            return 0;
        }
        self.pos
    }

    pub fn GetSize(&mut self) -> u32 {
        if INVALID_HANDLE_VALUE == self.handle {
            return 0;
        }
        self.buffer.len() as u32
    }

    pub unsafe fn WriteString(&mut self, buffer: *const u8) -> BOOL {
        if GENERIC_WRITE != self.access {
            return FALSE;
        }
        if buffer.is_null() {
            return FALSE;
        }

        let mut Length: u32 = 0;
        while *buffer.add(Length as usize) != 0 {
            Length += 1;
        }
        let mut temp: u32 = 0;
        self.Write(buffer, Length, &mut temp)
    }

    pub unsafe fn ReadWholeFile(&mut self, maxSize: u32) -> *mut c_void {
        if GENERIC_READ != self.access {
            return core::ptr::null_mut();
        }

        let dataLen = self.GetSize();
        if dataLen > maxSize {
            return core::ptr::null_mut();
        }

        let data = ZUN_ALLOC(dataLen as usize);
        if data.is_null() {
            return core::ptr::null_mut();
        }

        let oldLocation = self.Tell();

        // Preserved bug from the original: seeks to `oldLocation` instead of
        // 0, and leaks `data` on failure.
        if FALSE == self.Seek(oldLocation, FILE_BEGIN) {
            return core::ptr::null_mut();
        }

        let mut outDataLen: u32 = 0;
        if FALSE == self.Read(data, dataLen, &mut outDataLen) {
            ZUN_FREE(data);
            return core::ptr::null_mut();
        }

        self.Seek(oldLocation, FILE_BEGIN);

        data as *mut c_void
    }
}

impl Default for FileAbstraction {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for FileAbstraction {
    fn drop(&mut self) {
        self.Close();
    }
}
