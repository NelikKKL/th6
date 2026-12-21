//! Port of `pbg3/LzEncode.hpp` + `.cpp` and the LZSS tree from
//! `pbg3/LzssTree.hpp` (whose method bodies live at the bottom of
//! `LzEncode.cpp`).

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_variables, unused_assignments, unused_unsafe)]

use crate::decomp::{BOOL, FALSE, TRUE};
use crate::pbg3::FileAbstraction::PBG3_MAGIC;
use crate::pbg3::IPbg3Reader::{IPbg3ReaderVtbl, PBG_EOF};
use crate::pbg3::IPbg3Writer::IPbg3WriterVtbl;
use crate::pbg3::Pbg3Entry::Pbg3Entry;
use crate::pbg3::Pbg3Writer::Pbg3Writer;

// ---------------------------------------------------------------------------
// LzssTree.hpp
// ---------------------------------------------------------------------------

pub const LZSS_OFFSET_BITS: u32 = 13;
pub const LZSS_LENGTH_BITS: u32 = 4;
pub const LZSS_DICTSIZE: usize = 1 << LZSS_OFFSET_BITS;
pub const LZSS_BREAKEVEN: i32 = 3;
pub const LZSS_LOOKAHEAD_MAX: i32 = (1i32 << LZSS_LENGTH_BITS) + LZSS_BREAKEVEN - 1;
pub const LZSS_DICTSIZE_MASK: i32 = (LZSS_DICTSIZE as i32) - 1;

#[inline]
pub fn LZSS_DICTPOS_MOD(pos: i32, amount: i32) -> i32 {
    (pos + amount) & LZSS_DICTSIZE_MASK
}

#[derive(Copy, Clone, Default)]
pub struct LzssTreeNode {
    pub parent: i32,
    pub left: i32,
    pub right: i32,
}

const ZERO_LZSS_NODE: LzssTreeNode = LzssTreeNode { parent: 0, left: 0, right: 0 };

pub struct LzssTree {
    pub window: [u8; LZSS_DICTSIZE],
    pub nodes: [LzssTreeNode; LZSS_DICTSIZE + 1],
}

impl LzssTree {
    pub fn new() -> LzssTree {
        let mut tree = LzssTree {
            window: [0u8; LZSS_DICTSIZE],
            nodes: [ZERO_LZSS_NODE; LZSS_DICTSIZE + 1],
        };
        tree.Reset();
        tree
    }

    pub fn SetRoot(&mut self, position: i32) {
        self.nodes[LZSS_DICTSIZE].right = position;
        self.nodes[position as usize].parent = LZSS_DICTSIZE as i32;
        self.nodes[position as usize].right = 0;
        self.nodes[position as usize].left = 0;
    }

    pub fn Reset(&mut self) {
        for i in 0..LZSS_DICTSIZE {
            self.window[i] = 0;
        }
        for i in 0..=LZSS_DICTSIZE {
            self.nodes[i].parent = 0;
            self.nodes[i].left = 0;
            self.nodes[i].right = 0;
        }
    }

    pub fn Insert(&mut self, position: i32, matchPosition: *mut i32) -> i32 {
        if position == 0 {
            return 0;
        }
        let mut candidate: i32 = self.nodes[LZSS_DICTSIZE].right;
        let mut best: i32 = 0;
        loop {
            let mut length: i32 = 0;
            let mut difference: i32 = 0;
            while length < LZSS_LOOKAHEAD_MAX {
                difference = self.window[LZSS_DICTPOS_MOD(position, length) as usize] as i32
                    - self.window[LZSS_DICTPOS_MOD(candidate, length) as usize] as i32;
                if difference != 0 {
                    break;
                }
                length += 1;
            }
            if length >= best {
                best = length;
                unsafe {
                    *matchPosition = candidate;
                }
                if best >= LZSS_LOOKAHEAD_MAX {
                    self.Replace(candidate, position);
                    return best;
                }
            }
            let next_is_left = difference < 0;
            let next: i32 = if next_is_left {
                self.nodes[candidate as usize].left
            } else {
                self.nodes[candidate as usize].right
            };
            if next == 0 {
                if next_is_left {
                    self.nodes[candidate as usize].left = position;
                } else {
                    self.nodes[candidate as usize].right = position;
                }
                self.nodes[position as usize].parent = candidate;
                self.nodes[position as usize].right = 0;
                self.nodes[position as usize].left = 0;
                return best;
            }
            candidate = next;
        }
    }

    pub fn Delete(&mut self, position: i32) {
        if self.nodes[position as usize].parent == 0 {
            return;
        }
        if self.nodes[position as usize].right == 0 {
            let left = self.nodes[position as usize].left;
            self.Contract(position, left);
        } else if self.nodes[position as usize].left == 0 {
            let right = self.nodes[position as usize].right;
            self.Contract(position, right);
        } else {
            let replacement = self.FindPredecessor(position);
            self.Delete(replacement);
            self.Replace(position, replacement);
        }
    }

    fn Contract(&mut self, oldPosition: i32, newPosition: i32) {
        self.nodes[newPosition as usize].parent = self.nodes[oldPosition as usize].parent;
        let parent = self.nodes[oldPosition as usize].parent as usize;
        if self.nodes[parent].right == oldPosition {
            self.nodes[parent].right = newPosition;
        } else {
            self.nodes[parent].left = newPosition;
        }
        self.nodes[oldPosition as usize].parent = 0;
    }

    fn Replace(&mut self, oldPosition: i32, newPosition: i32) {
        let parent = self.nodes[oldPosition as usize].parent;
        if self.nodes[parent as usize].left == oldPosition {
            self.nodes[parent as usize].left = newPosition;
        } else {
            self.nodes[parent as usize].right = newPosition;
        }
        self.nodes[newPosition as usize] = self.nodes[oldPosition as usize];
        let left = self.nodes[newPosition as usize].left;
        self.nodes[left as usize].parent = newPosition;
        let right = self.nodes[newPosition as usize].right;
        self.nodes[right as usize].parent = newPosition;
        self.nodes[oldPosition as usize].parent = 0;
    }

    fn FindPredecessor(&mut self, position: i32) -> i32 {
        let mut next: i32 = self.nodes[position as usize].left;
        while self.nodes[next as usize].right != 0 {
            next = self.nodes[next as usize].right;
        }
        next
    }
}

impl Default for LzssTree {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// LzEncodeQueue
// ---------------------------------------------------------------------------

pub struct LzEncodeQueueNode {
    pub entry: Pbg3Entry,
    pub next: *mut LzEncodeQueueNode,
}

pub struct LzEncodeQueue {
    pub first: *mut LzEncodeQueueNode,
    pub last: *mut LzEncodeQueueNode,
    pub count: u32,
}

impl LzEncodeQueue {
    pub fn new() -> LzEncodeQueue {
        LzEncodeQueue {
            first: core::ptr::null_mut(),
            last: core::ptr::null_mut(),
            count: 0,
        }
    }

    pub fn Push(&mut self, entry: &Pbg3Entry) {
        let node = Box::into_raw(Box::new(LzEncodeQueueNode {
            entry: *entry,
            next: core::ptr::null_mut(),
        }));
        if node.is_null() {
            return;
        }
        unsafe {
            if !self.last.is_null() {
                (*self.last).next = node;
            } else {
                self.first = node;
            }
            (*node).next = core::ptr::null_mut();
        }
        self.last = node;
        self.count = self.count.wrapping_add(1);
    }

    pub fn Pop(&mut self, entry: &mut Pbg3Entry) {
        if self.count == 0 {
            return;
        }
        unsafe {
            *entry = (*self.first).entry;
            let old = self.first;
            self.first = (*self.first).next;
            if self.first.is_null() {
                self.last = core::ptr::null_mut();
            }
            drop(Box::from_raw(old));
        }
        self.count -= 1;
    }
}

impl Default for LzEncodeQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LzEncodeQueue {
    fn drop(&mut self) {
        if self.count != 0 {
            unsafe {
                while !self.first.is_null() {
                    let old = self.first;
                    self.first = (*self.first).next;
                    drop(Box::from_raw(old));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// LzEncode : protected LzssTree
// ---------------------------------------------------------------------------

pub struct LzEncode {
    pub tree: LzssTree,
    pub writer: *mut Pbg3Writer,
    pub entryCount: u32,
    pub entries: *mut LzEncodeQueue,
}

impl LzEncode {
    pub fn new() -> LzEncode {
        LzEncode {
            tree: LzssTree::new(),
            writer: core::ptr::null_mut(),
            entryCount: 0,
            entries: core::ptr::null_mut(),
        }
    }

    pub unsafe fn Open(&mut self, path: &str) -> BOOL {
        if FALSE == self.Close() {
            return FALSE;
        }
        self.writer = Box::into_raw(Box::new(Pbg3Writer::new()));
        if self.writer.is_null() {
            return FALSE;
        }
        if FALSE == (*self.writer).OpenArchive(path) {
            drop(Box::from_raw(self.writer));
            self.writer = core::ptr::null_mut();
            return FALSE;
        }
        self.entryCount = 0;
        self.entries = Box::into_raw(Box::new(LzEncodeQueue::new()));
        if self.entries.is_null() {
            drop(Box::from_raw(self.writer));
            self.writer = core::ptr::null_mut();
            return FALSE;
        }
        (*self.writer).WriteInt(PBG3_MAGIC);
        (*self.writer).WriteInt(0);
        (*self.writer).WriteInt(0);
        (*self.writer).WriteChar(0);
        TRUE
    }

    pub unsafe fn Close(&mut self) -> BOOL {
        if self.writer.is_null() {
            return TRUE;
        }
        if self.entries.is_null() {
            return FALSE;
        }
        (*self.writer).SeekToNextByte();
        let tableOffset: u32 = (*self.writer).file.Tell();
        let mut entry = Pbg3Entry::zeroed();
        for _ in 0..self.entryCount {
            (*self.entries).Pop(&mut entry);
            (*self.writer).WriteVarInt(entry.lastWriteTime.dwHighDateTime);
            (*self.writer).WriteVarInt(entry.lastWriteTime.dwLowDateTime);
            (*self.writer).WriteVarInt(entry.checksum);
            (*self.writer).WriteVarInt(entry.dataOffset);
            (*self.writer).WriteVarInt(entry.uncompressedSize);
            (*self.writer).WriteString(entry.filename.as_ptr());
        }
        (*self.writer).SeekToOffset(4);
        (*self.writer).WriteVarInt(self.entryCount);
        (*self.writer).WriteVarInt(tableOffset);
        (*self.writer).SeekToNextByte();
        (*self.writer).Close();
        drop(Box::from_raw(self.writer));
        self.writer = core::ptr::null_mut();
        drop(Box::from_raw(self.entries));
        self.entries = core::ptr::null_mut();
        self.entryCount = 0;
        TRUE
    }

    pub unsafe fn Encode(
        &mut self,
        input: *mut (dyn IPbg3ReaderVtbl + 'static),
        name: Option<&str>,
    ) -> BOOL {
        if self.writer.is_null() {
            return FALSE;
        }
        if input.is_null() {
            return FALSE;
        }
        let name = match name {
            Some(n) => n,
            None => return FALSE,
        };

        let mut entry = Pbg3Entry::zeroed();
        entry.dataOffset = (*self.writer).file.Tell();
        if FALSE == (*input).SeekToOffset(0) {
            return FALSE;
        }
        if FALSE == (*self.writer).SeekToNextByte() {
            return FALSE;
        }
        (*self.writer).ResetChecksum();
        self.tree.Reset();

        let mut i: i32;
        let mut c: i32;
        let mut available: i32;
        let mut head: i32;
        let mut consumed: i32;
        let mut matchLength: i32;
        let mut matchPosition: i32;

        head = 1;
        i = 0;
        while i < LZSS_LOOKAHEAD_MAX {
            c = (*input).ReadByte();
            if c == PBG_EOF {
                break;
            }
            self.tree.window[(head + i) as usize] = c as u8;
            i += 1;
        }
        available = i;
        self.tree.SetRoot(head);
        matchLength = 0;
        matchPosition = 0;
        while available > 0 {
            if matchLength > available {
                matchLength = available;
            }
            if matchLength <= LZSS_BREAKEVEN - 1 {
                consumed = 1;
                (*self.writer).WriteBit(1);
                (*self.writer).WriteBits(self.tree.window[head as usize] as u32, 8);
            } else {
                (*self.writer).WriteBit(0);
                (*self.writer).WriteBits(matchPosition as u32, LZSS_OFFSET_BITS);
                (*self.writer).WriteBits((matchLength - LZSS_BREAKEVEN) as u32, LZSS_LENGTH_BITS);
                consumed = matchLength;
            }
            i = 0;
            while i < consumed {
                let dictPos = LZSS_DICTPOS_MOD(head, LZSS_LOOKAHEAD_MAX);
                self.tree.Delete(dictPos);
                c = (*input).ReadByte();
                if c == PBG_EOF {
                    available -= 1;
                } else {
                    self.tree.window[LZSS_DICTPOS_MOD(head, LZSS_LOOKAHEAD_MAX) as usize] = c as u8;
                }
                head = LZSS_DICTPOS_MOD(head, 1);
                if available != 0 {
                    matchLength = self.tree.Insert(head, &mut matchPosition as *mut i32);
                }
                i += 1;
            }
        }
        (*self.writer).WriteBit(0);
        (*self.writer).WriteBits(0, LZSS_OFFSET_BITS);
        if FALSE == (*self.writer).SeekToNextByte() {
            return FALSE;
        }
        entry.checksum = (*self.writer).GetChecksum();
        entry.uncompressedSize = (*input).GetSize();
        (*input).GetLastWriteTime(&mut entry.lastWriteTime as *mut _);

        // strcpy(entry.filename, name); bounded to avoid overflowing [u8; 256].
        let nameBytes = name.as_bytes();
        let nameLen = nameBytes.len().min(255);
        entry.filename[..nameLen].copy_from_slice(&nameBytes[..nameLen]);
        entry.filename[nameLen] = 0;

        (*self.entries).Push(&entry);
        (*input).SeekToOffset(0);
        self.entryCount = self.entryCount.wrapping_add(1);
        TRUE
    }
}

impl Default for LzEncode {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LzEncode {
    fn drop(&mut self) {
        unsafe {
            self.Close();
        }
    }
}
