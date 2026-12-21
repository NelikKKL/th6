//! Port of `ResultScreen.hpp` + `ResultScreen.cpp`.
//!
//! This module owns the result screen state machine, the high-score table
//! (`score.dat`) reader/writer and the replay save/overwrite menus. The
//! on-disk `score.dat` header is serialized explicitly at its original
//! 0x14-byte offsets so the file format is independent of host pointer size.

#![allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code,
    unused_variables,
    unused_assignments,
    unused_mut,
    static_mut_refs
)]

use core::ffi::c_void;

use crate::AnmIdx::*;
use crate::AnmManager::*;
use crate::AsciiManager::g_AsciiManager;
use crate::Chain::*;
use crate::DebugPrint::DebugPrint;
use crate::GameManager::g_GameManager;
use crate::Global::*;
use crate::ReplayData::ReplayData;
use crate::ReplayManager::{SaveReplay, ValidateReplayData};
use crate::SoundPlayer::g_SoundPlayer;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::{self, *};
use crate::i18n::*;

// ---------------------------------------------------------------------------
// ResultScreen.hpp constants
// ---------------------------------------------------------------------------

/// `DEFAULT_MAGIC "DMYS"` as the little-endian u32 stored in `Hscr.base.magic`.
pub const DEFAULT_MAGIC: u32 = 0x5359_4D44; // "DMYS"
pub const TH6K_MAGIC: u32 = 0x4B36_4854; // "TH6K"
pub const HSCR_MAGIC: u32 = 0x5243_5348; // "HSCR"
pub const CLRD_MAGIC: u32 = 0x4452_4C43; // "CLRD"
pub const PSCR_MAGIC: u32 = 0x5243_5350; // "PSCR"
pub const CATK_MAGIC: u32 = 0x4B54_4143; // "CATK"

pub const HSCR_NUM_DIFFICULTIES: usize = 5;
pub const HSCR_NUM_SCORES_SLOTS: usize = 10;

pub const PSCR_NUM_STAGES: usize = 6;
pub const PSCR_NUM_DIFFICULTIES: usize = 4;

pub const CLRD_NUM_DIFFICULTIES: usize = 5;

pub const CATK_COUNT: usize = 64;

pub const TH6K_VERSION: u8 = 16;

pub const RESULT_KEYBOARD_COLUMNS: i32 = 16;
pub const RESULT_KEYBOARD_ROWS: i32 = 6;
pub const RESULT_KEYBOARD_CHARACTERS: i32 =
    RESULT_KEYBOARD_COLUMNS * RESULT_KEYBOARD_ROWS;
pub const RESULT_KEYBOARD_SPACE: i32 = 94;
pub const RESULT_KEYBOARD_END: i32 = 95;

pub const SCORE_DAT_FILE_BUFFER_SIZE: usize = 0xa0000;

pub const ALL_CLEARED: u8 = 99;

pub const MAX_SPELL_ATTEMPTS: u16 = 9999;

// Constants used by the ported file (from Global.hpp / Player.hpp / MainMenu.hpp).
pub const CHARACTER_COUNT: usize = 2;
pub const SHOTTYPES_PER_CHARACTER: usize = 2;
pub const SHOTTYPE_COUNT: usize = CHARACTER_COUNT * SHOTTYPES_PER_CHARACTER;
pub const MAX_NAME_LENGTH: usize = 8;
pub const NORMAL_REPLAY_COUNT: usize = 15;
pub const REPLAYS_PER_PAGE: usize = 15;
pub const SPELLS_PER_PAGE: i32 = 10;
pub const TOTAL_SPELL_PAGES: i32 =
    (CATK_COUNT / SPELLS_PER_PAGE as usize
        + if CATK_COUNT % SPELLS_PER_PAGE as usize != 0 { 1 } else { 0 }) as i32;
pub const FLOAT_NOT_SET_VAL: f32 = -999.0;

const SHOT_TYPE_A: i32 = 0;
const SHOT_TYPE_B: i32 = 1;
const REIMU: i32 = 0;
const MARISA: i32 = 1;
const ExtraStage: i32 = 7;

// SoundIdx values used by ResultScreen.cpp (SoundPlayer.hpp).
const SOUND_MENU_SELECT: i32 = 10;
const SOUND_MENU_CANCEL: i32 = 11;
const SOUND_MOVE_CURSOR: i32 = 12;
const SOUND_EXTEND: i32 = 28;

// Size of the on-disk ScoreDat header (`ZUN_ASSERT_TYPE(ScoreDat, 0x14, 4)`).
const SCORE_DAT_HEADER_SIZE: usize = 0x14;

#[inline]
fn SHOTTYPE_ID(character: i32, shottype: i32) -> i32 {
    character * SHOTTYPES_PER_CHARACTER as i32 + shottype
}

#[inline]
unsafe fn CURRENT_SHOTTYPE() -> i32 {
    SHOTTYPE_ID(g_GameManager.character as i32, g_GameManager.shotType as i32)
}

// ---------------------------------------------------------------------------
// ResultScreen.cpp enums
// ---------------------------------------------------------------------------

pub const RESULT_SCREEN_STATE_INIT: i32 = 0;
pub const RESULT_SCREEN_STATE_CHOOSING_DIFFICULTY: i32 = 1;
pub const RESULT_SCREEN_STATE_EXITING: i32 = 2;
pub const RESULT_SCREEN_STATE_BEST_SCORES_EASY: i32 = 3;
pub const RESULT_SCREEN_STATE_BEST_SCORES_NORMAL: i32 = 4;
pub const RESULT_SCREEN_STATE_BEST_SCORES_HARD: i32 = 5;
pub const RESULT_SCREEN_STATE_BEST_SCORES_LUNATIC: i32 = 6;
pub const RESULT_SCREEN_STATE_BEST_SCORES_EXTRA: i32 = 7;
pub const RESULT_SCREEN_STATE_SPELLCARDS: i32 = 8;
pub const RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME: i32 = 9;
pub const RESULT_SCREEN_STATE_SAVE_REPLAY_QUESTION: i32 = 10;
pub const RESULT_SCREEN_STATE_CANT_SAVE_REPLAY: i32 = 11;
pub const RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE: i32 = 12;
pub const RESULT_SCREEN_STATE_WRITING_REPLAY_NAME: i32 = 13;
pub const RESULT_SCREEN_STATE_OVERWRITE_REPLAY_FILE: i32 = 14;
pub const RESULT_SCREEN_STATE_STATS_SCREEN: i32 = 15;
pub const RESULT_SCREEN_STATE_STATS_TO_SAVE_TRANSITION: i32 = 16;
pub const RESULT_SCREEN_STATE_EXIT: i32 = 17;

pub const RESULT_SCREEN_CURSOR_EASY: i32 = 0;
pub const RESULT_SCREEN_CURSOR_NORMAL: i32 = 1;
pub const RESULT_SCREEN_CURSOR_HARD: i32 = 2;
pub const RESULT_SCREEN_CURSOR_LUNATIC: i32 = 3;
pub const RESULT_SCREEN_CURSOR_EXTRA: i32 = 4;
pub const RESULT_SCREEN_CURSOR_SPELLCARDS: i32 = 5;
pub const RESULT_SCREEN_CURSOR_EXIT: i32 = 6;

// ---------------------------------------------------------------------------
// On-disk / in-memory structs from ResultScreen.hpp
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct Th6k {
    pub magic: u32,
    pub length: u16,
    pub unkLen: u16,
    pub version: u8,
    pub flag_9: u8,
    pub _padding: [u8; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Catk {
    pub base: Th6k,
    pub captureScore: i32,
    pub idx: u16,
    pub nameCsum: u8,
    pub recentShotTypes: [u8; 5],
    pub name: [u8; 34],
    pub _padding: [u8; 2],
    pub attempts: u16,
    pub captures: u16,
}

impl Default for Catk {
    fn default() -> Self {
        // [u8; 34] does not implement Default on older compilers.
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct Clrd {
    pub base: Th6k,
    pub stagesClearedWithoutContinues: [u8; CLRD_NUM_DIFFICULTIES],
    pub stagesCleared: [u8; CLRD_NUM_DIFFICULTIES],
    pub shottypeId: u8,
    pub _padding: [u8; 1],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct Pscr {
    pub base: Th6k,
    pub score: i32,
    pub shottypeId: u8,
    pub difficulty: u8,
    pub stage: u8,
    pub _padding: [u8; 1],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct Hscr {
    pub base: Th6k,
    pub score: u32,
    pub shottypeId: u8,
    pub difficulty: u8,
    pub stage: u8,
    pub name: [u8; MAX_NAME_LENGTH + 1],
}

#[repr(C)]
pub struct ScoreListNode {
    pub prev: *mut ScoreListNode,
    pub next: *mut ScoreListNode,
    pub data: *mut Hscr,
}

impl ScoreListNode {
    pub fn new() -> ScoreListNode {
        ScoreListNode {
            prev: core::ptr::null_mut(),
            next: core::ptr::null_mut(),
            data: core::ptr::null_mut(),
        }
    }
}

/// `score.dat` header. `data` is a Rust-side addition: the original keeps the
/// file buffer itself as `ScoreDat` (valid on 32-bit where the header is
/// 0x14 bytes); keeping the data buffer separately keeps the 64-bit native
/// build working as well.
#[repr(C)]
pub struct ScoreDat {
    pub xorseed: [u8; 2],
    pub csum: u16,
    pub unk_8: u16,
    pub unk_9: u8,
    pub _padding: [u8; 1],
    pub dataOffset: u32,
    pub scores: *mut ScoreListNode,
    pub fileLen: u32,
    pub data: *mut u8,
}

// ---------------------------------------------------------------------------
// ResultScreen struct
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct ResultScreen {
    pub scoreDat: *mut ScoreDat,
    pub stateTimer: i32,
    pub state: i32,
    pub lastResultScreenState: i32,
    pub cursor: i32,
    pub savedCursorScores: i32,
    pub savedCursorSpellcards: i32,
    pub replayNumber: i32,
    pub keyboardCursor: i32,
    pub character: i32,
    pub spellPageNum: i32,
    pub difficulty: i32,
    pub cheatCodeStep: i32,
    pub replayName: [u8; MAX_NAME_LENGTH + 1],
    pub vms: [AnmVm; 38],
    pub textLineVms: [AnmVm; 16],
    pub unk_39a0: AnmVm,
    pub scores: [[ScoreListNode; SHOTTYPE_COUNT]; HSCR_NUM_DIFFICULTIES],
    pub defaultScore:
        [[[Hscr; HSCR_NUM_SCORES_SLOTS]; SHOTTYPE_COUNT]; HSCR_NUM_DIFFICULTIES],
    pub hscr: Hscr,
    pub fileHeader: Th6k,
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    pub replays: [ReplayData; NORMAL_REPLAY_COUNT],
    pub defaultReplay: ReplayData,
}

impl ResultScreen {
    /// `ResultScreen::ResultScreen()` — `ZERO_MEMORY(this)` then `cursor = NORMAL`.
    pub fn new() -> ResultScreen {
        let mut rs: ResultScreen = unsafe { core::mem::zeroed() };
        rs.cursor = RESULT_SCREEN_CURSOR_NORMAL;
        rs
    }
}

impl Drop for ResultScreen {
    fn drop(&mut self) {
        // ~ResultScreen(): ZUN_FREE(this->scoreDat)
        unsafe {
            ZUN_FREE(self.scoreDat as *mut u8);
        }
    }
}

// ---------------------------------------------------------------------------
// Static lists from ResultScreen.cpp
// ---------------------------------------------------------------------------

const g_AlphabetList: &str = TH_KEYBOARD;

const g_CharacterList: [&str; 6] = [
    TH_HAKUREI_REIMU_SPIRIT,
    TH_HAKUREI_REIMU_DREAM,
    TH_KIRISAME_MARISA_DEVIL,
    TH_KIRISAME_MARISA_LOVE,
    TH_SATSUKI_RIN_FLOWER,
    TH_SATSUKI_RIN_WIND,
];

const DEFAULT_HIGH_SCORE_NAME: &[u8] = b"Nanashi ";

// ---------------------------------------------------------------------------
// Small helpers (byte-order safe file access, C strings)
// ---------------------------------------------------------------------------

#[inline]
unsafe fn read_u16_le(p: *const u8, off: usize) -> u16 {
    let b = core::slice::from_raw_parts(p.add(off), 2);
    u16::from_le_bytes([b[0], b[1]])
}

#[inline]
unsafe fn read_u32_le(p: *const u8, off: usize) -> u32 {
    let b = core::slice::from_raw_parts(p.add(off), 4);
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

#[inline]
unsafe fn write_u16_le(p: *mut u8, off: usize, v: u16) {
    let b = v.to_le_bytes();
    *p.add(off) = b[0];
    *p.add(off + 1) = b[1];
}

#[inline]
unsafe fn write_u32_le(p: *mut u8, off: usize, v: u32) {
    let b = v.to_le_bytes();
    *p.add(off) = b[0];
    *p.add(off + 1) = b[1];
    *p.add(off + 2) = b[2];
    *p.add(off + 3) = b[3];
}

#[inline]
unsafe fn cstr_to_str<'a>(p: *const u8) -> &'a str {
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
    }
    core::str::from_utf8_unchecked(core::slice::from_raw_parts(p, len))
}

/// `strcpy(dst, src)` bounded by `max` (including the terminating NUL).
#[inline]
unsafe fn copy_cstr(dst: *mut u8, src: *const u8, max: usize) {
    let mut i = 0usize;
    while i + 1 < max && *src.add(i) != 0 {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
    *dst.add(i) = 0;
}

/// `strcpy(dst, literal)` where the literal has no NUL terminator.
#[inline]
unsafe fn copy_cstr_bytes(dst: *mut u8, src: &[u8], max: usize) {
    let n = src.len().min(max - 1);
    core::ptr::copy_nonoverlapping(src.as_ptr(), dst, n);
    *dst.add(n) = 0;
}

#[inline]
unsafe fn ScoreDat_data(scoreData: *mut ScoreDat) -> *mut u8 {
    if (*scoreData).data.is_null() {
        core::ptr::null_mut()
    } else {
        (*scoreData).data.add((*scoreData).dataOffset as usize)
    }
}

#[inline]
unsafe fn GET_NAME_CURSOR(resultScreen: *mut ResultScreen) -> i32 {
    if (*resultScreen).cursor >= MAX_NAME_LENGTH as i32 {
        MAX_NAME_LENGTH as i32 - 1
    } else {
        (*resultScreen).cursor
    }
}

/// Replacement for MSVC `_strdate(char[9])`.
unsafe fn _strdate(dest: *mut u8) {
    // TODO(port): no calendar/date API in host.rs; write a fixed placeholder
    // date until the host exposes the real date.
    let s = b"01/01/00\0";
    core::ptr::copy_nonoverlapping(s.as_ptr(), dest, 9);
}

/// Replacement for `_mkdir("replay")`.
unsafe fn _mkdir_replay() {
    // TODO(port): host virtual filesystem has no mkdir; directories are
    // implicit in web/js/fs.js.
}

// ---------------------------------------------------------------------------
// High-score list helpers
// ---------------------------------------------------------------------------

unsafe fn LinkScore(prevNode: *mut ScoreListNode, newScore: *mut Hscr) -> i32 {
    let mut scoresAmount = 0;
    let mut prevNode = prevNode;
    while !(*prevNode).next.is_null() {
        let nextData = (*(*prevNode).next).data;
        if !nextData.is_null() && (*nextData).score <= (*newScore).score {
            break;
        }
        prevNode = (*prevNode).next;
        scoresAmount += 1;
    }

    let nextNode = (*prevNode).next;
    let node = ZUN_ALLOC(core::mem::size_of::<ScoreListNode>()) as *mut ScoreListNode;
    (*node).prev = prevNode;
    (*node).next = nextNode;
    (*node).data = newScore;
    (*prevNode).next = node;
    scoresAmount
}

unsafe fn FreeAllScores(scores: *mut ScoreListNode) {
    let mut scores = (*scores).next;
    while !scores.is_null() {
        let next = (*scores).next;
        ZUN_FREE(scores as *mut u8);
        scores = next;
    }
}

// ---------------------------------------------------------------------------
// score.dat reading / writing
// ---------------------------------------------------------------------------

pub unsafe fn OpenScore(path: &str) -> *mut ScoreDat {
    let mut fileBytes: *mut u8 = FileSystem::OpenPath(path, EXTERNAL_FILE);
    let mut failed = false;

    if fileBytes.is_null() {
        failed = true;
    } else if g_ReadFileSize < SCORE_DAT_HEADER_SIZE as i32 {
        ZUN_FREE(fileBytes);
        fileBytes = core::ptr::null_mut();
        failed = true;
    } else {
        let mut remainingData = g_ReadFileSize - 2;
        let mut checksum: u16 = 0;
        let mut xorValue: u8 = 0;
        let mut bytesShifted: i32 = 0;
        let mut bytes = fileBytes.add(1);

        while remainingData > 0 {
            xorValue = xorValue.wrapping_add(*bytes);
            // Invert top 3 bits and bottom 5 bits
            xorValue = ((xorValue & 0xe0) >> 5) | ((xorValue & 0x1f) << 3);
            // xor one byte later with the resulting inverted bits
            *bytes.add(1) ^= xorValue;
            if bytesShifted >= 2 {
                checksum = checksum.wrapping_add(*bytes.add(1) as u16);
            }
            bytes = bytes.add(1);
            remainingData -= 1;
            bytesShifted += 1;
        }

        if read_u16_le(fileBytes, 2) != checksum {
            ZUN_FREE(fileBytes);
            fileBytes = core::ptr::null_mut();
            failed = true;
        } else {
            let fileLen = read_u32_le(fileBytes, 16) as i32;
            let dataOffset = read_u32_le(fileBytes, 8) as i32;
            let mut decryptedFilePointer = fileBytes.add(dataOffset as usize);
            let mut remainingLen = fileLen - dataOffset;
            while remainingLen > 0 {
                if read_u32_le(decryptedFilePointer, 0) == TH6K_MAGIC {
                    break;
                }
                let length = read_u16_le(decryptedFilePointer, 4) as usize;
                decryptedFilePointer = decryptedFilePointer.add(length);
                // NOTE: the original subtracts the *next* entry's length
                // here (after advancing); preserved verbatim.
                let nextLen = read_u16_le(decryptedFilePointer, 4) as i32;
                remainingLen -= nextLen;
            }
            if remainingLen <= 0 {
                ZUN_FREE(fileBytes);
                fileBytes = core::ptr::null_mut();
                failed = true;
            }
        }
    }

    let sd = ZUN_ALLOC(core::mem::size_of::<ScoreDat>()) as *mut ScoreDat;
    core::ptr::write_bytes(sd as *mut u8, 0, core::mem::size_of::<ScoreDat>());

    if failed {
        // FAILED_TO_READ:
        (*sd).dataOffset = SCORE_DAT_HEADER_SIZE as u32;
        (*sd).fileLen = SCORE_DAT_HEADER_SIZE as u32;
        (*sd).data = core::ptr::null_mut();
    } else {
        (*sd).xorseed = [*fileBytes, *fileBytes.add(1)];
        (*sd).csum = read_u16_le(fileBytes, 2);
        (*sd).unk_8 = read_u16_le(fileBytes, 4);
        (*sd).unk_9 = *fileBytes.add(6);
        (*sd).dataOffset = read_u32_le(fileBytes, 8);
        (*sd).fileLen = read_u32_le(fileBytes, 16);
        (*sd).data = fileBytes;
    }

    (*sd).scores = ZUN_ALLOC(core::mem::size_of::<ScoreListNode>()) as *mut ScoreListNode;
    (*(*sd).scores).next = core::ptr::null_mut();
    (*(*sd).scores).data = core::ptr::null_mut();
    (*(*sd).scores).prev = core::ptr::null_mut();
    sd
}

pub unsafe fn GetHighScore(
    scoreDat: *mut ScoreDat,
    node: *mut ScoreListNode,
    shottypeId: u32,
    difficulty: u32,
) -> u32 {
    let scoreData = scoreDat;

    if node.is_null() {
        FreeAllScores((*scoreData).scores);
        (*(*scoreData).scores).next = core::ptr::null_mut();
        (*(*scoreData).scores).data = core::ptr::null_mut();
        (*(*scoreData).scores).prev = core::ptr::null_mut();
    }

    let mut remainingSize = (*scoreData).fileLen as i32;
    let mut highScore = ScoreDat_data(scoreData) as *mut Hscr;
    remainingSize -= (*scoreData).dataOffset as i32;

    while remainingSize > 0 {
        if (*highScore).base.magic == HSCR_MAGIC
            && (*highScore).base.version == TH6K_VERSION
            && (*highScore).shottypeId as u32 == shottypeId
            && (*highScore).difficulty as u32 == difficulty
        {
            if !node.is_null() {
                LinkScore(node, highScore);
            } else {
                LinkScore((*scoreData).scores, highScore);
            }
        }

        let length = (*highScore).base.length as i32;
        remainingSize -= length;
        highScore = (highScore as *mut u8).add(length as usize) as *mut Hscr;
    }

    if !(*(*scoreData).scores).next.is_null() {
        // ZUN_MIN?
        let topScore = (*(*(*scoreData).scores).next).data;
        if !topScore.is_null() && (*topScore).score > 1000000 {
            (*topScore).score
        } else {
            1000000
        }
    } else {
        1000000
    }
}

pub unsafe fn ParseCatk(scoreDat: *mut ScoreDat, outCatk: *mut Catk) -> ZunResult {
    let sd = scoreDat;

    if outCatk.is_null() {
        return ZUN_ERROR;
    }

    let mut curCatk = ScoreDat_data(sd) as *mut Catk;
    let mut remainingSize = (*sd).fileLen as i32 - (*sd).dataOffset as i32;

    while remainingSize > 0 {
        if (*curCatk).base.magic == CATK_MAGIC && (*curCatk).base.version == TH6K_VERSION {
            if (*curCatk).idx as usize >= CATK_COUNT {
                break;
            }

            *outCatk.add((*curCatk).idx as usize) = *curCatk;
        }
        let length = (*curCatk).base.length as i32;
        remainingSize -= length;
        curCatk = (curCatk as *mut u8).add(length as usize) as *mut Catk;
    }
    ZUN_SUCCESS
}

pub unsafe fn ParseClrd(scoreDat: *mut ScoreDat, outClrd: *mut Clrd) -> ZunResult {
    let sd = scoreDat;

    if outClrd.is_null() {
        return ZUN_ERROR;
    }

    for shottype in 0..SHOTTYPE_COUNT {
        let out = outClrd.add(shottype);
        core::ptr::write_bytes(out as *mut u8, 0, core::mem::size_of::<Clrd>());

        (*out).base.magic = CLRD_MAGIC;
        (*out).base.unkLen = core::mem::size_of::<Clrd>() as u16;
        (*out).base.length = core::mem::size_of::<Clrd>() as u16;
        (*out).base.version = TH6K_VERSION;
        (*out).shottypeId = shottype as u8;

        for difficulty in 0..CLRD_NUM_DIFFICULTIES {
            (*out).stagesClearedWithoutContinues[difficulty] = 1;
            (*out).stagesCleared[difficulty] = 1;
        }
    }

    let mut curClrd = ScoreDat_data(sd) as *mut Clrd;
    let mut remainingSize = (*sd).fileLen as i32 - (*sd).dataOffset as i32;

    while remainingSize > 0 {
        if (*curClrd).base.magic == CLRD_MAGIC && (*curClrd).base.version == TH6K_VERSION {
            if (*curClrd).shottypeId as usize >= SHOTTYPE_COUNT {
                break;
            }

            *outClrd.add((*curClrd).shottypeId as usize) = *curClrd;
        }
        let length = (*curClrd).base.length as i32;
        remainingSize -= length;
        curClrd = (curClrd as *mut u8).add(length as usize) as *mut Clrd;
    }
    ZUN_SUCCESS
}

pub unsafe fn ParsePscr(scoreDat: *mut ScoreDat, outPscr: *mut Pscr) -> ZunResult {
    let sd = scoreDat;

    if outPscr.is_null() {
        return ZUN_ERROR;
    }

    let mut pscr = outPscr;
    for shottype in 0..SHOTTYPE_COUNT {
        for stage in 0..PSCR_NUM_STAGES {
            for difficulty in 0..PSCR_NUM_DIFFICULTIES {
                core::ptr::write_bytes(pscr as *mut u8, 0, core::mem::size_of::<Pscr>());

                (*pscr).base.magic = PSCR_MAGIC;
                (*pscr).base.unkLen = core::mem::size_of::<Pscr>() as u16;
                (*pscr).base.length = core::mem::size_of::<Pscr>() as u16;
                (*pscr).base.version = TH6K_VERSION;
                (*pscr).shottypeId = shottype as u8;
                (*pscr).difficulty = difficulty as u8;
                (*pscr).stage = stage as u8;
                pscr = pscr.add(1);
            }
        }
    }

    let mut curPscr = ScoreDat_data(sd) as *mut Pscr;
    let mut remainingSize = (*sd).fileLen as i32 - (*sd).dataOffset as i32;

    while remainingSize > 0 {
        if (*curPscr).base.magic == PSCR_MAGIC && (*curPscr).base.version == TH6K_VERSION {
            let p = curPscr;
            if (*p).shottypeId as usize >= SHOTTYPE_COUNT
                || (*p).difficulty as usize >= PSCR_NUM_DIFFICULTIES + 1
                || (*p).stage as usize >= PSCR_NUM_STAGES + 1
            {
                break;
            }

            let idx = (*p).shottypeId as usize * PSCR_NUM_STAGES * SHOTTYPE_COUNT
                + (*p).stage as usize * PSCR_NUM_DIFFICULTIES
                + (*p).difficulty as usize;
            *outPscr.add(idx) = *p;
        }
        let length = (*curPscr).base.length as i32;
        remainingSize -= length;
        curPscr = (curPscr as *mut u8).add(length as usize) as *mut Pscr;
    }
    ZUN_SUCCESS
}

pub unsafe fn ReleaseScoreDat(scoreDat: *mut ScoreDat) {
    FreeAllScores((*scoreDat).scores);
    ZUN_FREE((*scoreDat).scores as *mut u8);
    if !(*scoreDat).data.is_null() {
        ZUN_FREE((*scoreDat).data);
    }
    ZUN_FREE(scoreDat as *mut u8);
}

pub unsafe fn WriteScore(resultScreen: *mut ResultScreen) {
    let mut sizeOfFile: i32 = 0;

    let fileBuffer = ZUN_ALLOC(SCORE_DAT_FILE_BUFFER_SIZE);

    // Header placeholder (sizeof(ScoreDat) = 0x14); fields are filled in at
    // the end, matching the original's memcpy + later field assignments.
    core::ptr::write_bytes(fileBuffer, 0, SCORE_DAT_HEADER_SIZE);
    sizeOfFile += SCORE_DAT_HEADER_SIZE as i32;

    (*resultScreen).fileHeader.magic = TH6K_MAGIC;
    (*resultScreen).fileHeader.unkLen = core::mem::size_of::<Th6k>() as u16;
    (*resultScreen).fileHeader.length = core::mem::size_of::<Th6k>() as u16;
    (*resultScreen).fileHeader.version = TH6K_VERSION;

    core::ptr::copy_nonoverlapping(
        core::ptr::addr_of!((*resultScreen).fileHeader) as *const u8,
        fileBuffer.add(sizeOfFile as usize),
        core::mem::size_of::<Th6k>(),
    );
    sizeOfFile += core::mem::size_of::<Th6k>() as i32;

    for difficulty in 0..HSCR_NUM_DIFFICULTIES {
        for shottype in 0..SHOTTYPE_COUNT {
            let mut scoreNode = (*resultScreen).scores[difficulty][shottype].next;
            let mut highScoreSlot = 0;
            while !scoreNode.is_null() {
                if (*(*scoreNode).data).base.magic == HSCR_MAGIC {
                    let data = (*scoreNode).data;
                    (*data).shottypeId = shottype as u8;
                    (*data).difficulty = difficulty as u8;
                    (*data).base.unkLen = core::mem::size_of::<Hscr>() as u16;
                    (*data).base.length = core::mem::size_of::<Hscr>() as u16;
                    (*data).base.version = TH6K_VERSION;
                    (*data).base.flag_9 = 0;
                    core::ptr::copy_nonoverlapping(
                        data as *const u8,
                        fileBuffer.add(sizeOfFile as usize),
                        core::mem::size_of::<Hscr>(),
                    );
                    sizeOfFile += core::mem::size_of::<Hscr>() as i32;
                }
                scoreNode = (*scoreNode).next;
                highScoreSlot += 1;

                if highScoreSlot >= HSCR_NUM_SCORES_SLOTS as i32 {
                    break;
                }
            }
        }
    }

    let mut clrd = g_GameManager.clrd.as_mut_ptr();
    for _difficulty in 0..SHOTTYPE_COUNT {
        (*clrd).base.magic = CLRD_MAGIC;
        (*clrd).base.unkLen = core::mem::size_of::<Clrd>() as u16;
        (*clrd).base.length = core::mem::size_of::<Clrd>() as u16;
        (*clrd).base.version = TH6K_VERSION;
        core::ptr::copy_nonoverlapping(
            clrd as *const u8,
            fileBuffer.add(sizeOfFile as usize),
            core::mem::size_of::<Clrd>(),
        );
        sizeOfFile += core::mem::size_of::<Clrd>() as i32;
        clrd = clrd.add(1);
    }

    let mut catk = g_GameManager.catk.as_mut_ptr();
    for difficulty in 0..CATK_COUNT {
        if (*catk).base.magic == CATK_MAGIC {
            (*catk).idx = difficulty as u16;
            (*catk).base.unkLen = core::mem::size_of::<Catk>() as u16;
            (*catk).base.length = core::mem::size_of::<Catk>() as u16;
            (*catk).base.version = TH6K_VERSION;
            core::ptr::copy_nonoverlapping(
                catk as *const u8,
                fileBuffer.add(sizeOfFile as usize),
                core::mem::size_of::<Catk>(),
            );
            sizeOfFile += core::mem::size_of::<Catk>() as i32;
        }
        catk = catk.add(1);
    }

    let mut pscr = g_GameManager.pscr.as_mut_ptr() as *mut Pscr;
    for _difficulty in 0..PSCR_NUM_DIFFICULTIES {
        for _stage in 0..PSCR_NUM_STAGES {
            for _shotType in 0..SHOTTYPE_COUNT {
                if (*pscr).score != 0 {
                    core::ptr::copy_nonoverlapping(
                        pscr as *const u8,
                        fileBuffer.add(sizeOfFile as usize),
                        core::mem::size_of::<Pscr>(),
                    );
                    sizeOfFile += core::mem::size_of::<Pscr>() as i32;
                }
                pscr = pscr.add(1);
            }
        }
    }

    let sd = (*resultScreen).scoreDat;
    let xs0 = (*sd).xorseed[0];
    let scoresPtr = (*sd).scores as usize as u32;

    *fileBuffer.add(0) = xs0;
    write_u16_le(fileBuffer, 2, 0);
    write_u16_le(fileBuffer, 4, 0x10);
    *fileBuffer.add(7) = 0;
    write_u32_le(fileBuffer, 8, core::mem::size_of::<Pscr>() as u32);
    write_u32_le(fileBuffer, 12, scoresPtr);
    write_u32_le(fileBuffer, 16, sizeOfFile as u32);

    let x1 = g_Rng.GetRandomU16InRange(0x100) as u8;
    *fileBuffer.add(1) = x1;
    let u9 = g_Rng.GetRandomU16InRange(0x100) as u8;
    *fileBuffer.add(6) = u9;

    let mut csum: u16 = 0;
    for remainingSize in 4..sizeOfFile {
        csum = csum.wrapping_add(*fileBuffer.add(remainingSize as usize) as u16);
    }
    write_u16_le(fileBuffer, 2, csum);

    let mut xorValue: u8 = *fileBuffer.add(1);
    let mut bytes = fileBuffer.add(1);
    let mut remainingSize = sizeOfFile - 2;

    while remainingSize > 0 {
        let originalByte = *bytes.add(1);
        xorValue = ((xorValue & 0xe0) >> 5) | ((xorValue & 0x1f) << 3);
        *bytes.add(1) ^= xorValue;
        xorValue = xorValue.wrapping_add(originalByte);
        bytes = bytes.add(1);
        remainingSize -= 1;
    }

    FileSystem::WriteDataToFile(
        "score.dat",
        fileBuffer as *const c_void,
        sizeOfFile as usize,
    );
    ZUN_FREE(fileBuffer);
}

// ---------------------------------------------------------------------------
// ResultScreen methods
// ---------------------------------------------------------------------------

impl ResultScreen {
    pub unsafe fn LinkScoreEx(&mut self, out: *mut Hscr, difficulty: i32, shottype: i32) -> i32 {
        LinkScore(
            &mut self.scores[difficulty as usize][shottype as usize] as *mut ScoreListNode,
            out,
        )
    }

    pub unsafe fn FreeScore(&mut self, difficulty: i32, shottype: i32) {
        FreeAllScores(
            &mut self.scores[difficulty as usize][shottype as usize] as *mut ScoreListNode,
        );
    }
}

unsafe fn ResultScreen_ReturnToStatsScreen(resultScreen: *mut ResultScreen) {
    (*resultScreen).state = RESULT_SCREEN_STATE_STATS_SCREEN;
    (*resultScreen).stateTimer = 0;

    for i in 0..38 {
        (*resultScreen).vms[i].pendingInterrupt = 2;
    }
    copy_cstr(
        (*resultScreen).replayName.as_mut_ptr(),
        (*resultScreen).hscr.name.as_ptr(),
        MAX_NAME_LENGTH + 1,
    );
}

// ---------------------------------------------------------------------------
// ResultScreen::HandleResultKeyboard
// ---------------------------------------------------------------------------

impl ResultScreen {
    pub unsafe fn HandleResultKeyboard(&mut self) -> i32 {
        let rs = self as *mut ResultScreen;

        if (*rs).stateTimer == 0 {
            (*rs).character = g_GameManager.character as i32;
            (*rs).difficulty = g_GameManager.difficulty;

            for i in 0..38 {
                (*rs).vms[i].pendingInterrupt = ((*rs).difficulty + 3) as i16;
            }

            let cA = g_CharacterList[SHOTTYPE_ID((*rs).character, SHOT_TYPE_A) as usize];
            {
                let vm = &mut (*rs).textLineVms[SHOT_TYPE_A as usize] as *mut AnmVm;
                (*g_AnmManager).DrawTextToTextureCenter(
                    vm,
                    COLOR_RGB(COLOR_WHITE),
                    COLOR_RGB(COLOR_BLACK),
                    cA,
                );
            }
            if g_GameManager.shotType as i32 != SHOT_TYPE_A {
                (*rs).textLineVms[0].color = COLOR_TRANSPARENT_WHITE;
            }

            let cB = g_CharacterList[SHOTTYPE_ID((*rs).character, SHOT_TYPE_B) as usize];
            {
                let vm = &mut (*rs).textLineVms[SHOT_TYPE_B as usize] as *mut AnmVm;
                (*g_AnmManager).DrawTextToTextureCenter(
                    vm,
                    COLOR_RGB(COLOR_WHITE),
                    COLOR_RGB(COLOR_BLACK),
                    cB,
                );
            }
            if g_GameManager.shotType as i32 != SHOT_TYPE_B {
                (*rs).textLineVms[1].color = COLOR_TRANSPARENT_WHITE;
            }

            (*rs).hscr.shottypeId =
                SHOTTYPE_ID((*rs).character, g_GameManager.shotType as i32) as u8;
            (*rs).hscr.difficulty = (*rs).difficulty as u8;
            (*rs).hscr.score = g_GameManager.score;
            (*rs).hscr.base.version = TH6K_VERSION;
            (*rs).hscr.base.magic = HSCR_MAGIC;

            if g_GameManager.isGameCompleted == 0 {
                (*rs).hscr.stage = g_GameManager.currentStage as u8;
            } else {
                (*rs).hscr.stage = ALL_CLEARED;
            }

            (*rs).hscr.base.flag_9 = 1;
            for b in (*rs).hscr.name.iter_mut() {
                *b = b' ';
            }
            (*rs).hscr.name[MAX_NAME_LENGTH] = 0;

            let hscrPtr = core::ptr::addr_of_mut!((*rs).hscr);
            if (*rs).LinkScoreEx(
                hscrPtr,
                (*rs).difficulty,
                SHOTTYPE_ID((*rs).character, g_GameManager.shotType as i32),
            ) >= HSCR_NUM_SCORES_SLOTS as i32
            {
                // RETURN_TO_STATS_SCREEN_WITHOUT_SOUND
                ResultScreen_ReturnToStatsScreen(rs);
                return 0;
            }

            (*rs).cursor = 0;
            (*rs).replayName[0] = 0;
        }
        if (*rs).stateTimer < 30 {
            return 0;
        }
        if WAS_PRESSED_REPEATING(TH_BUTTON_UP) {
            // up_press_skip_spaces:
            loop {
                (*rs).keyboardCursor -= RESULT_KEYBOARD_COLUMNS;

                if (*rs).keyboardCursor < 0 {
                    (*rs).keyboardCursor += RESULT_KEYBOARD_CHARACTERS;
                }

                if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                    break;
                }
            }
            g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        }
        if WAS_PRESSED_REPEATING(TH_BUTTON_DOWN) {
            // down_press_skip_spaces:
            loop {
                (*rs).keyboardCursor += RESULT_KEYBOARD_COLUMNS;

                if (*rs).keyboardCursor >= RESULT_KEYBOARD_CHARACTERS {
                    (*rs).keyboardCursor -= RESULT_KEYBOARD_CHARACTERS;
                }

                if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                    break;
                }
            }
            g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        }
        if WAS_PRESSED_REPEATING(TH_BUTTON_LEFT) {
            // left_press_skip_spaces:
            loop {
                (*rs).keyboardCursor -= 1;

                if (*rs).keyboardCursor % RESULT_KEYBOARD_COLUMNS
                    == RESULT_KEYBOARD_COLUMNS - 1
                {
                    (*rs).keyboardCursor += RESULT_KEYBOARD_COLUMNS;
                }

                if (*rs).keyboardCursor < 0 {
                    (*rs).keyboardCursor = RESULT_KEYBOARD_COLUMNS - 1;
                }

                if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                    break;
                }
            }
            g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        }
        if WAS_PRESSED_REPEATING(TH_BUTTON_RIGHT) {
            // right_press_skip_spaces:
            loop {
                (*rs).keyboardCursor += 1;

                if !((*rs).keyboardCursor % RESULT_KEYBOARD_COLUMNS != 0) {
                    (*rs).keyboardCursor -= RESULT_KEYBOARD_COLUMNS;
                }

                if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                    break;
                }
            }
            g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        }

        let mut goto_stats = false;
        if WAS_PRESSED_REPEATING(TH_BUTTON_SELECTMENU) {
            let replayNameIdx = GET_NAME_CURSOR(rs);

            if (*rs).keyboardCursor < RESULT_KEYBOARD_SPACE {
                (*rs).hscr.name[replayNameIdx as usize] =
                    g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize];
            } else if (*rs).keyboardCursor == RESULT_KEYBOARD_SPACE {
                (*rs).hscr.name[replayNameIdx as usize] = b' ';
            } else {
                // goto RETURN_TO_STATS_SCREEN
                goto_stats = true;
            }

            if !goto_stats {
                if (*rs).cursor < MAX_NAME_LENGTH as i32 {
                    (*rs).cursor += 1;
                    if (*rs).cursor == MAX_NAME_LENGTH as i32 {
                        (*rs).keyboardCursor = RESULT_KEYBOARD_END;
                    }
                }
                g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
            }
        }

        if !goto_stats {
            if WAS_PRESSED_REPEATING(TH_BUTTON_RETURNMENU) {
                let replayNameIdx = GET_NAME_CURSOR(rs);

                if (*rs).cursor > 0 {
                    (*rs).cursor -= 1;
                    (*rs).hscr.name[replayNameIdx as usize] = b' ';
                }
                g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
            }
            if WAS_PRESSED(TH_BUTTON_MENU) {
                // RETURN_TO_STATS_SCREEN:
                goto_stats = true;
            }
        }

        if goto_stats {
            g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
            ResultScreen_ReturnToStatsScreen(rs);
        }
        0
    }
}

// ---------------------------------------------------------------------------
// ResultScreen::HandleReplaySaveKeyboard
// ---------------------------------------------------------------------------

impl ResultScreen {
    pub unsafe fn HandleReplaySaveKeyboard(&mut self) -> i32 {
        let rs = self as *mut ResultScreen;
        loop {
            match (*rs).state {
                RESULT_SCREEN_STATE_SAVE_REPLAY_QUESTION => {
                    if (*rs).stateTimer == 60 {
                        let saveInterrupt: i32;
                        if g_GameManager.continuesUsed != 0 {
                            saveInterrupt = 12;
                        } else if g_Supervisor.framerateMultiplier < 0.99 {
                            saveInterrupt = 13;
                        } else {
                            saveInterrupt = 9;
                        }
                        // NOTE: original loops 38 times starting at vms[1],
                        // writing one element past the array; clamped to the
                        // valid range 1..38 here.
                        for i in 1..38 {
                            (*rs).vms[i].pendingInterrupt = saveInterrupt as i16;
                        }
                        if saveInterrupt != 9 {
                            (*rs).state = RESULT_SCREEN_STATE_CANT_SAVE_REPLAY;
                        }
                        (*rs).cursor = 0;
                    }
                    {
                        let vm = (*rs).vms.as_mut_ptr().add(16);
                        if (*rs).cursor == 0 {
                            (*vm).color = COLOR_COMBINE_ALPHA(COLOR_PASTEL_RED, (*vm).color);
                            (*(vm.add(1))).color =
                                COLOR_COMBINE_ALPHA(COLOR_ASHEN_GREY, (*(vm.add(1))).color);
                        } else {
                            (*vm).color =
                                COLOR_COMBINE_ALPHA(COLOR_ASHEN_GREY, (*vm).color);
                            (*(vm.add(1))).color =
                                COLOR_COMBINE_ALPHA(COLOR_PASTEL_RED, (*(vm.add(1))).color);
                        }
                    }
                    if (*rs).stateTimer < 80 {
                        return 0;
                    }
                    MoveResultCursorHorizontally(rs, 2);
                    if WAS_PRESSED(TH_BUTTON_RETURNMENU) || WAS_PRESSED(TH_BUTTON_MENU) {
                        // EXIT_WITH_SOUND
                        (*rs).stateTimer = 0;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                        (*rs).state = RESULT_SCREEN_STATE_EXITING;
                        for i in 0..38 {
                            (*rs).vms[i].pendingInterrupt = 2;
                        }
                        break;
                    }
                    if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                        if (*rs).cursor == 0 {
                            // GO_TO_CHOOSE_REPLAY_FILE:
                            g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                            (*rs).state = RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE;
                            for i in 0..38 {
                                (*rs).vms[i].pendingInterrupt = 10;
                            }
                            (*rs).stateTimer = 0;
                            // goto CHOOSE_REPLAY_FILE
                            continue;
                        } else {
                            // EXIT_WITH_SOUND
                            (*rs).stateTimer = 0;
                            g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                            (*rs).state = RESULT_SCREEN_STATE_EXITING;
                            for i in 0..38 {
                                (*rs).vms[i].pendingInterrupt = 2;
                            }
                            break;
                        }
                    }
                    break;
                }
                RESULT_SCREEN_STATE_CANT_SAVE_REPLAY => {
                    if (*rs).stateTimer < 20 {
                        return 0;
                    }

                    if WAS_PRESSED(TH_BUTTON_SELECTMENU)
                        || WAS_PRESSED(TH_BUTTON_RETURNMENU)
                    {
                        (*rs).stateTimer = 0;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                        (*rs).state = RESULT_SCREEN_STATE_EXITING;
                        for i in 0..38 {
                            (*rs).vms[i].pendingInterrupt = 2;
                        }
                    }
                    break;
                }
                RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE => {
                    // CHOOSE_REPLAY_FILE:
                    if (*rs).stateTimer == 0 {
                        _mkdir_replay();
                        for i in 0..NORMAL_REPLAY_COUNT {
                            let replayToReadPath = format!("./replay/th6_{:02}.rpy", i + 1);
                            let replayLoaded = FileSystem::OpenPath(
                                &replayToReadPath,
                                EXTERNAL_FILE,
                            ) as *mut ReplayData;
                            if replayLoaded.is_null() {
                                continue;
                            }
                            if ValidateReplayData(replayLoaded, g_ReadFileSize) == ZUN_SUCCESS {
                                core::ptr::copy_nonoverlapping(
                                    replayLoaded,
                                    core::ptr::addr_of_mut!((*rs).replays[i]),
                                    1,
                                );
                            }
                            ZUN_FREE(replayLoaded as *mut u8);
                        }
                    }

                    if (*rs).stateTimer < 20 {
                        return 0;
                    }

                    MoveResultCursor(rs, NORMAL_REPLAY_COUNT as i32);
                    (*rs).replayNumber = (*rs).cursor;
                    if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        (*rs).replayNumber = (*rs).cursor;
                        (*rs).stateTimer = 0;
                        _strdate(core::ptr::addr_of_mut!((*rs).defaultReplay.date) as *mut u8);
                        (*rs).defaultReplay.score = g_GameManager.score as i32;
                        let rp = core::ptr::addr_of!((*rs).replays[(*rs).cursor as usize])
                            as *const ReplayData;
                        let magicOk = read_u32_le(rp as *const u8, 0) == 0x5052_3454; // "T6RP"
                        if !magicOk || (*rp).version as i32 != REPLAY_VERSION {
                            for i in 0..38 {
                                (*rs).vms[i].pendingInterrupt = 15;
                            }
                            let vm = (*rs).vms.as_mut_ptr().add((*rs).replayNumber as usize + 22);
                            (*vm).pendingInterrupt = 14;
                            (*rs).state = RESULT_SCREEN_STATE_WRITING_REPLAY_NAME;
                        } else {
                            for i in 0..38 {
                                (*rs).vms[i].pendingInterrupt = 11;
                            }
                            let vm = (*rs).vms.as_mut_ptr().add((*rs).replayNumber as usize + 22);
                            (*vm).pendingInterrupt = 14;
                            (*rs).state = RESULT_SCREEN_STATE_OVERWRITE_REPLAY_FILE;
                        }
                        (*rs).cursor = 0;
                        (*rs).keyboardCursor = 0;
                    }
                    if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                        (*rs).state = RESULT_SCREEN_STATE_SAVE_REPLAY_QUESTION;
                        for i in 0..38 {
                            (*rs).vms[i].pendingInterrupt = 2;
                        }
                        (*rs).stateTimer = 0;
                    }
                    break;
                }
                RESULT_SCREEN_STATE_WRITING_REPLAY_NAME => {
                    if (*rs).stateTimer < 30 {
                        return 0;
                    }
                    if WAS_PRESSED_REPEATING(TH_BUTTON_UP) {
                        loop {
                            (*rs).keyboardCursor -= RESULT_KEYBOARD_COLUMNS;

                            if (*rs).keyboardCursor < 0 {
                                (*rs).keyboardCursor += RESULT_KEYBOARD_CHARACTERS;
                            }

                            if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                                break;
                            }
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                    }
                    if WAS_PRESSED_REPEATING(TH_BUTTON_DOWN) {
                        loop {
                            (*rs).keyboardCursor += RESULT_KEYBOARD_COLUMNS;

                            if (*rs).keyboardCursor >= RESULT_KEYBOARD_CHARACTERS {
                                (*rs).keyboardCursor -= RESULT_KEYBOARD_CHARACTERS;
                            }

                            if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                                break;
                            }
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                    }
                    if WAS_PRESSED_REPEATING(TH_BUTTON_LEFT) {
                        loop {
                            (*rs).keyboardCursor -= 1;

                            if (*rs).keyboardCursor % RESULT_KEYBOARD_COLUMNS
                                == RESULT_KEYBOARD_COLUMNS - 1
                            {
                                (*rs).keyboardCursor += RESULT_KEYBOARD_COLUMNS;
                            }

                            if (*rs).keyboardCursor < 0 {
                                (*rs).keyboardCursor = RESULT_KEYBOARD_COLUMNS - 1;
                            }

                            if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                                break;
                            }
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                    }
                    if WAS_PRESSED_REPEATING(TH_BUTTON_RIGHT) {
                        loop {
                            (*rs).keyboardCursor += 1;

                            if (*rs).keyboardCursor % RESULT_KEYBOARD_COLUMNS == 0 {
                                (*rs).keyboardCursor -= RESULT_KEYBOARD_COLUMNS;
                            }

                            if g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize] != b' ' {
                                break;
                            }
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                    }
                    if WAS_PRESSED_REPEATING(TH_BUTTON_SELECTMENU) {
                        let replayNameCharacter = GET_NAME_CURSOR(rs);

                        if (*rs).keyboardCursor < RESULT_KEYBOARD_SPACE {
                            (*rs).replayName[replayNameCharacter as usize] =
                                g_AlphabetList.as_bytes()[(*rs).keyboardCursor as usize];
                        } else if (*rs).keyboardCursor == RESULT_KEYBOARD_SPACE {
                            (*rs).replayName[replayNameCharacter as usize] = b' ';
                        } else {
                            let replayPath =
                                format!("./replay/th6_{:02}.rpy", (*rs).replayNumber + 1);
                            let replayName = cstr_to_str((*rs).replayName.as_ptr());
                            SaveReplay(Some(replayPath.as_str()), Some(replayName));
                            (*rs).stateTimer = 0;
                            (*rs).state = RESULT_SCREEN_STATE_EXITING;
                            for i in 0..38 {
                                (*rs).vms[i].pendingInterrupt = 2;
                            }
                        }
                        if (*rs).cursor < MAX_NAME_LENGTH as i32 {
                            (*rs).cursor += 1;
                            if (*rs).cursor == MAX_NAME_LENGTH as i32 {
                                (*rs).keyboardCursor = RESULT_KEYBOARD_END;
                            }
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }

                    if WAS_PRESSED_REPEATING(TH_BUTTON_RETURNMENU) {
                        let replayNameCharacter = GET_NAME_CURSOR(rs);

                        if (*rs).cursor > 0 {
                            (*rs).cursor -= 1;
                            (*rs).replayName[replayNameCharacter as usize] = b' ';
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    }
                    if WAS_PRESSED(TH_BUTTON_MENU) {
                        // goto GO_TO_CHOOSE_REPLAY_FILE
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        (*rs).state = RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE;
                        for i in 0..38 {
                            (*rs).vms[i].pendingInterrupt = 10;
                        }
                        (*rs).stateTimer = 0;
                        continue;
                    }
                    break;
                }
                RESULT_SCREEN_STATE_OVERWRITE_REPLAY_FILE => {
                    {
                        let vm = (*rs).vms.as_mut_ptr().add(16);
                        if (*rs).cursor == 0 {
                            (*vm).color = COLOR_COMBINE_ALPHA(COLOR_PASTEL_RED, (*vm).color);
                            (*(vm.add(1))).color =
                                COLOR_COMBINE_ALPHA(COLOR_ASHEN_GREY, (*(vm.add(1))).color);
                        } else {
                            (*vm).color =
                                COLOR_COMBINE_ALPHA(COLOR_ASHEN_GREY, (*vm).color);
                            (*(vm.add(1))).color =
                                COLOR_COMBINE_ALPHA(COLOR_PASTEL_RED, (*(vm.add(1))).color);
                        }
                    }

                    if (*rs).stateTimer < 20 {
                        return 0;
                    }
                    MoveResultCursorHorizontally(rs, 2);

                    if WAS_PRESSED(TH_BUTTON_RETURNMENU) || WAS_PRESSED(TH_BUTTON_MENU) {
                        // goto GO_TO_CHOOSE_REPLAY_FILE
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        (*rs).state = RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE;
                        for i in 0..38 {
                            (*rs).vms[i].pendingInterrupt = 10;
                        }
                        (*rs).stateTimer = 0;
                        continue;
                    }

                    if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                        (*rs).stateTimer = 0;
                        if (*rs).cursor == 0 {
                            for i in 0..38 {
                                (*rs).vms[i].pendingInterrupt = 15;
                            }
                            let vm =
                                (*rs).vms.as_mut_ptr().add((*rs).replayNumber as usize + 22);
                            (*vm).pendingInterrupt = 14;
                            (*rs).state = RESULT_SCREEN_STATE_WRITING_REPLAY_NAME;
                            break;
                        }
                        // goto GO_TO_CHOOSE_REPLAY_FILE
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        (*rs).state = RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE;
                        for i in 0..38 {
                            (*rs).vms[i].pendingInterrupt = 10;
                        }
                        (*rs).stateTimer = 0;
                        continue;
                    }
                    break;
                }
                _ => break,
            }
        }
        0
    }
}

// ---------------------------------------------------------------------------
// Cursor movement helpers
// ---------------------------------------------------------------------------

unsafe fn MoveResultCursor(resultScreen: *mut ResultScreen, length: i32) {
    if WAS_PRESSED_REPEATING(TH_BUTTON_UP) {
        (*resultScreen).cursor -= 1;
        if (*resultScreen).cursor < 0 {
            (*resultScreen).cursor += length;
        }
        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
    }
    if WAS_PRESSED_REPEATING(TH_BUTTON_DOWN) {
        (*resultScreen).cursor += 1;
        if (*resultScreen).cursor >= length {
            (*resultScreen).cursor -= length;
        }
        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
    }
}

unsafe fn MoveResultCursorHorizontally(
    resultScreen: *mut ResultScreen,
    length: i32,
) -> BOOL {
    if WAS_PRESSED_REPEATING(TH_BUTTON_LEFT) {
        (*resultScreen).cursor -= 1;
        if (*resultScreen).cursor < 0 {
            (*resultScreen).cursor += length;
        }
        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        return TRUE;
    } else if WAS_PRESSED_REPEATING(TH_BUTTON_RIGHT) {
        (*resultScreen).cursor += 1;
        if (*resultScreen).cursor >= length {
            (*resultScreen).cursor -= length;
        }
        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        return TRUE;
    }
    FALSE
}

// ---------------------------------------------------------------------------
// ResultScreen::CheckConfirmButton / DrawFinalStats
// ---------------------------------------------------------------------------

impl ResultScreen {
    pub unsafe fn CheckConfirmButton(&mut self) -> ZunResult {
        match self.state {
            RESULT_SCREEN_STATE_STATS_SCREEN => {
                if self.stateTimer <= 30 {
                    self.vms[37].pendingInterrupt = 16;
                }
                if self.stateTimer >= 90 && WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                    self.vms[37].pendingInterrupt = 2;
                    self.stateTimer = 0;
                    self.state = RESULT_SCREEN_STATE_STATS_TO_SAVE_TRANSITION;
                }
            }
            RESULT_SCREEN_STATE_STATS_TO_SAVE_TRANSITION => {
                if self.stateTimer >= 30 {
                    self.stateTimer = 59;
                    self.state = RESULT_SCREEN_STATE_SAVE_REPLAY_QUESTION;
                }
            }
            _ => {}
        }
        ZUN_SUCCESS
    }

    pub unsafe fn DrawFinalStats(&mut self) -> u32 {
        const g_RightAlignedDifficultyList: [&str; 5] = [
            "     Easy",
            "   Normal",
            "     Hard",
            "  Lunatic",
            "    Extra",
        ];
        const g_DifficultyWeightsList: [f32; 5] = [-30.0, -10.0, 20.0, 30.0, 30.0];
        const g_SpellcardsWeightsList: [f32; 5] = [1.0, 1.5, 1.5, 2.0, 2.5];

        let rs = self as *mut ResultScreen;
        let mut completion: f32;
        let mut rating: f32;
        let mut strPos: D3DXVECTOR3;
        let mut slowdownRate: f32;

        match (*rs).state {
            RESULT_SCREEN_STATE_STATS_SCREEN | RESULT_SCREEN_STATE_STATS_TO_SAVE_TRANSITION => {
                let vm = (*rs).vms.as_mut_ptr().add(37);
                g_AsciiManager.SetColor((*vm).color);
                rating = 0.0;

                const FULL_GAME_DURATION_NORMAL: f32 = 89500.0;
                const FULL_GAME_DURATION_EXTRA: f32 = 39600.0;

                completion = if g_GameManager.difficulty < EXTRA as i32 {
                    g_GameManager.gameplayTicks as f32 / FULL_GAME_DURATION_NORMAL
                } else {
                    g_GameManager.gameplayTicks as f32 / FULL_GAME_DURATION_EXTRA
                };
                strPos = (*vm).pos;
                strPos.x += 224.0;
                strPos.y += 32.0;
                g_AsciiManager.AddFormatText(
                    &strPos,
                    &format!("{:>9}", g_GameManager.guiScore),
                );

                if g_GameManager.guiScore < 2000000 {
                    rating -= 20.0;
                } else if g_GameManager.guiScore < 200000000 {
                    rating += (g_GameManager.guiScore - 2000000) as f32 / 198000000.0 * 60.0
                        - 20.0;
                } else {
                    rating += 40.0;
                }

                strPos.y += 22.0;
                g_AsciiManager.AddString(
                    &strPos,
                    g_RightAlignedDifficultyList[g_GameManager.difficulty as usize],
                );

                rating += g_DifficultyWeightsList[g_GameManager.difficulty as usize];
                strPos.y += 22.0;
                if g_GameManager.difficulty == EASY as i32 || g_GameManager.isGameCompleted == 0 {
                    g_AsciiManager.AddFormatText(
                        &strPos,
                        &format!("    {:3.2}%", completion * 100.0),
                    );
                    rating += completion * 70.0;
                } else {
                    g_AsciiManager.AddFormatText(&strPos, "      100%");
                    rating += 70.0;
                }
                strPos.y += 22.0;
                g_AsciiManager.AddFormatText(
                    &strPos,
                    &format!("{:>9}", g_GameManager.continuesUsed),
                );

                rating -= g_GameManager.continuesUsed as f32 * 10.0;
                strPos.y += 22.0;

                g_AsciiManager.AddFormatText(
                    &strPos,
                    &format!("{:>9}", g_GameManager.deaths),
                );

                rating -= g_GameManager.deaths as f32 * 5.0 - 10.0;

                strPos.y += 22.0;

                g_AsciiManager.AddFormatText(
                    &strPos,
                    &format!("{:>9}", g_GameManager.bombsUsed),
                );

                rating -= g_GameManager.bombsUsed as f32 * 2.0 - 10.0;
                strPos.y += 22.0;

                g_AsciiManager.AddFormatText(
                    &strPos,
                    &format!("{:>9}", g_GameManager.spellcardsCaptured),
                );

                rating += g_GameManager.spellcardsCaptured as f32
                    * g_SpellcardsWeightsList[g_GameManager.difficulty as usize];

                slowdownRate = (g_Supervisor.effectiveTotalFrameTime
                    / g_Supervisor.targetTotalFrameTime
                    - 0.5)
                    * 2.0;

                if slowdownRate < 0.0 {
                    slowdownRate = 0.0;
                } else if slowdownRate >= 1.0 {
                    slowdownRate = 1.0;
                }

                slowdownRate = (1.0 - slowdownRate) * 100.0;

                strPos.y += 22.0;
                g_AsciiManager.AddFormatText(
                    &strPos,
                    &format!("    {:3.2}%", slowdownRate),
                );

                if slowdownRate < 50.0 {
                    rating -= 70.0 * slowdownRate / 100.0;
                } else {
                    rating = FLOAT_NOT_SET_VAL;
                }

                // There are unused sprites that seem like a PC98 style rating
                // system was planned at one point. These calculations are likely
                // a leftover from that.
                if g_GameManager.pointItemsCollected < 800 {
                    rating += 0.01 * g_GameManager.pointItemsCollected as f32;
                } else {
                    rating += 8.0;
                }

                if g_GameManager.grazeInTotal < 5000 {
                    rating += 0.0025 * g_GameManager.grazeInTotal as f32;
                } else {
                    rating += 12.5;
                }

                g_AsciiManager.SetColor(COLOR_WHITE);
            }
            _ => {}
        }
        0
    }
}

// ---------------------------------------------------------------------------
// ResultScreen_OnUpdate
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn ResultScreen_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let resultScreen = arg as *mut ResultScreen;
    let mut need_best_scores = false;

    loop {
        let state = (*resultScreen).state;
        match state {
            RESULT_SCREEN_STATE_EXIT => {
                g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
                return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
            }
            RESULT_SCREEN_STATE_INIT => {
                if (*resultScreen).stateTimer == 0 {
                    for i in 0..38 {
                        let vm = &mut (*resultScreen).vms[i] as *mut AnmVm;
                        (*vm).pendingInterrupt = 1;
                        (*vm).flags.colorOp = AnmColorOp_Add as u32;
                        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                            (*vm).color &= COLOR_BLACK;
                        } else {
                            (*vm).color &= COLOR_WHITE;
                        }
                    }

                    for i in 0..=6 {
                        let vm = &mut (*resultScreen).vms[1 + i as usize] as *mut AnmVm;
                        if i as i32 == (*resultScreen).cursor {
                            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                                (*vm).color = COLOR_DARK_GREY;
                            } else {
                                (*vm).color = COLOR_WHITE;
                            }
                            (*vm).offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                        } else {
                            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                                (*vm).color = COLOR_SET_ALPHA(COLOR_BLACK, 0xb0);
                            } else {
                                (*vm).color = COLOR_SET_ALPHA(COLOR_WHITE, 0xb0);
                            }
                            (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                        }
                    }
                }

                if (*resultScreen).stateTimer < 20 {
                    break;
                }

                (*resultScreen).state += 1;
                (*resultScreen).stateTimer = 0;
                // fallthrough to CHOOSING_DIFFICULTY
                continue;
            }
            RESULT_SCREEN_STATE_CHOOSING_DIFFICULTY => {
                MoveResultCursor(resultScreen, 7);

                for i in 0..=6 {
                    let vm = &mut (*resultScreen).vms[1 + i as usize] as *mut AnmVm;
                    if i as i32 == (*resultScreen).cursor {
                        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                            (*vm).color = COLOR_DARK_GREY;
                        } else {
                            (*vm).color = COLOR_WHITE;
                        }
                        (*vm).offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                    } else {
                        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                            (*vm).color = COLOR_SET_ALPHA(COLOR_BLACK, 0xb0);
                        } else {
                            (*vm).color = COLOR_SET_ALPHA(COLOR_WHITE, 0xb0);
                        }
                        (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                    }
                }

                if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                    match (*resultScreen).cursor {
                        RESULT_SCREEN_CURSOR_EASY
                        | RESULT_SCREEN_CURSOR_NORMAL
                        | RESULT_SCREEN_CURSOR_HARD
                        | RESULT_SCREEN_CURSOR_LUNATIC
                        | RESULT_SCREEN_CURSOR_EXTRA => {
                            for i in 0..38 {
                                (*resultScreen).vms[i].pendingInterrupt =
                                    ((*resultScreen).cursor + 3) as i16;
                            }
                            (*resultScreen).difficulty = (*resultScreen).cursor;

                            (*resultScreen).state = (*resultScreen).cursor
                                + RESULT_SCREEN_STATE_BEST_SCORES_EASY;
                            (*resultScreen).lastResultScreenState = (*resultScreen).state;
                            (*resultScreen).stateTimer = 0;
                            (*resultScreen).cursor = (*resultScreen).savedCursorScores;
                            (*resultScreen).character = -1;
                            (*resultScreen).spellPageNum = -1;
                        }
                        RESULT_SCREEN_CURSOR_SPELLCARDS => {
                            for i in 0..38 {
                                (*resultScreen).vms[i].pendingInterrupt =
                                    ((*resultScreen).cursor + 3) as i16;
                            }
                            (*resultScreen).difficulty = (*resultScreen).cursor;
                            (*resultScreen).state = RESULT_SCREEN_STATE_SPELLCARDS;
                            (*resultScreen).lastResultScreenState = (*resultScreen).state;
                            (*resultScreen).stateTimer = 0;
                            (*resultScreen).character = -1;
                            (*resultScreen).cursor = (*resultScreen).savedCursorSpellcards;
                            (*resultScreen).spellPageNum = -1;
                        }
                        RESULT_SCREEN_CURSOR_EXIT => {
                            for i in 0..38 {
                                (*resultScreen).vms[i].pendingInterrupt = 2;
                            }
                            (*resultScreen).state = RESULT_SCREEN_STATE_EXITING;
                            g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                        }
                        _ => {}
                    }
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    (*resultScreen).cursor = RESULT_SCREEN_CURSOR_EXIT;
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                }
                break;
            }
            RESULT_SCREEN_STATE_EXITING => {
                if (*resultScreen).stateTimer < 60 {
                    break;
                } else {
                    g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
            }
            RESULT_SCREEN_STATE_BEST_SCORES_EXTRA => {
                if IS_PRESSED(TH_BUTTON_FOCUS) || IS_PRESSED(TH_BUTTON_SKIP) {
                    if (*resultScreen).cheatCodeStep < 5 {
                        if WAS_PRESSED(TH_BUTTON_HOME) {
                            (*resultScreen).cheatCodeStep += 1;
                        } else if WAS_PRESSED(TH_BUTTON_WRONG_CHEATCODE) {
                            (*resultScreen).cheatCodeStep = 0;
                        }
                    } else if (*resultScreen).cheatCodeStep < 7 {
                        if WAS_PRESSED(TH_BUTTON_Q) {
                            (*resultScreen).cheatCodeStep += 1;
                        } else if WAS_PRESSED(TH_BUTTON_WRONG_CHEATCODE) {
                            (*resultScreen).cheatCodeStep = 0;
                        }
                    } else if (*resultScreen).cheatCodeStep < 10 {
                        if WAS_PRESSED(TH_BUTTON_S) {
                            (*resultScreen).cheatCodeStep += 1;
                        } else if WAS_PRESSED(TH_BUTTON_WRONG_CHEATCODE) {
                            (*resultScreen).cheatCodeStep = 0;
                        }
                    } else {
                        for shottype in 0..SHOTTYPE_COUNT {
                            for difficulty in 0..HSCR_NUM_DIFFICULTIES {
                                g_GameManager.clrd[shottype]
                                    .stagesClearedWithoutContinues[difficulty] = ALL_CLEARED;
                                g_GameManager.clrd[shottype].stagesCleared[difficulty] =
                                    ALL_CLEARED;
                            }
                        }
                        (*resultScreen).cheatCodeStep = 0;
                        g_SoundPlayer.PlaySoundId(SOUND_EXTEND);
                    }
                } else {
                    (*resultScreen).cheatCodeStep = 0;
                }
                // fallthrough to the shared BEST_SCORES_* body
                need_best_scores = true;
            }
            RESULT_SCREEN_STATE_BEST_SCORES_EASY
            | RESULT_SCREEN_STATE_BEST_SCORES_NORMAL
            | RESULT_SCREEN_STATE_BEST_SCORES_HARD
            | RESULT_SCREEN_STATE_BEST_SCORES_LUNATIC => {
                need_best_scores = true;
            }
            RESULT_SCREEN_STATE_SPELLCARDS => {
                if (*resultScreen).spellPageNum != (*resultScreen).cursor
                    && (*resultScreen).stateTimer == 20
                {
                    (*resultScreen).spellPageNum = (*resultScreen).cursor;
                    for i in ((*resultScreen).spellPageNum * SPELLS_PER_PAGE)
                        ..((*resultScreen).spellPageNum * SPELLS_PER_PAGE + SPELLS_PER_PAGE)
                    {
                        if i >= CATK_COUNT as i32 {
                            break;
                        }
                        let vm = &mut (*resultScreen).textLineVms
                            [(i % SPELLS_PER_PAGE) as usize] as *mut AnmVm;
                        if g_GameManager.catk[i as usize].attempts == 0 {
                            (*g_AnmManager).DrawTextToTextureLeft(
                                vm,
                                COLOR_RGB(COLOR_WHITE),
                                COLOR_RGB(COLOR_BLACK),
                                TH_UNKNOWN_SPELLCARD,
                            );
                        } else {
                            let name = crate::sjis::decode(&g_GameManager.catk[i as usize].name);
                            (*g_AnmManager).DrawTextToTextureLeft(
                                vm,
                                COLOR_RGB(COLOR_WHITE),
                                COLOR_RGB(COLOR_BLACK),
                                &name,
                            );
                        }
                    }
                }
                if (*resultScreen).stateTimer < 30 {
                    break;
                }
                if MoveResultCursorHorizontally(resultScreen, TOTAL_SPELL_PAGES) != 0 {
                    (*resultScreen).stateTimer = 0;
                    for i in 0..38 {
                        (*resultScreen).vms[i].pendingInterrupt =
                            ((*resultScreen).difficulty + 3) as i16;
                    }
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    (*resultScreen).state = RESULT_SCREEN_STATE_INIT;
                    (*resultScreen).stateTimer = 1;
                    for i in 0..38 {
                        (*resultScreen).vms[i].pendingInterrupt = 1;
                    }
                    (*resultScreen).savedCursorSpellcards = (*resultScreen).cursor;
                    (*resultScreen).cursor = (*resultScreen).difficulty;
                }
                break;
            }
            RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME => {
                (*resultScreen).HandleResultKeyboard();
                break;
            }
            RESULT_SCREEN_STATE_SAVE_REPLAY_QUESTION
            | RESULT_SCREEN_STATE_CANT_SAVE_REPLAY
            | RESULT_SCREEN_STATE_CHOOSING_REPLAY_FILE
            | RESULT_SCREEN_STATE_WRITING_REPLAY_NAME
            | RESULT_SCREEN_STATE_OVERWRITE_REPLAY_FILE => {
                (*resultScreen).HandleReplaySaveKeyboard();
                break;
            }
            RESULT_SCREEN_STATE_STATS_SCREEN
            | RESULT_SCREEN_STATE_STATS_TO_SAVE_TRANSITION => {
                (*resultScreen).CheckConfirmButton();
                break;
            }
            _ => {
                break;
            }
        }

        if need_best_scores {
            need_best_scores = false;

            if (*resultScreen).character != (*resultScreen).cursor
                && (*resultScreen).stateTimer == 20
            {
                (*resultScreen).character = (*resultScreen).cursor;
                let cA = g_CharacterList
                    [SHOTTYPE_ID((*resultScreen).character, SHOT_TYPE_A) as usize];
                {
                    let vm = &mut (*resultScreen).textLineVms[0] as *mut AnmVm;
                    (*g_AnmManager).DrawTextToTextureCenter(
                        vm,
                        COLOR_RGB(COLOR_WHITE),
                        COLOR_RGB(COLOR_BLACK),
                        cA,
                    );
                }
                let cB = g_CharacterList
                    [SHOTTYPE_ID((*resultScreen).character, SHOT_TYPE_B) as usize];
                {
                    let vm = &mut (*resultScreen).textLineVms[1] as *mut AnmVm;
                    (*g_AnmManager).DrawTextToTextureCenter(
                        vm,
                        COLOR_RGB(COLOR_WHITE),
                        COLOR_RGB(COLOR_BLACK),
                        cB,
                    );
                }
            }
            if (*resultScreen).stateTimer < 30 {
                break;
            }
            if MoveResultCursorHorizontally(resultScreen, 2) != 0 {
                (*resultScreen).stateTimer = 0;
                for i in 0..38 {
                    (*resultScreen).vms[i].pendingInterrupt =
                        ((*resultScreen).difficulty + 3) as i16;
                }
            }
            if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                (*resultScreen).state = RESULT_SCREEN_STATE_INIT;
                (*resultScreen).stateTimer = 1;
                for i in 0..38 {
                    (*resultScreen).vms[i].pendingInterrupt = 1;
                }
                (*resultScreen).savedCursorScores = (*resultScreen).cursor;
                (*resultScreen).cursor = (*resultScreen).difficulty;
            }

            break;
        }
    }

    for i in 0..38 {
        let vm = &mut (*resultScreen).vms[i] as *mut AnmVm;
        (*g_AnmManager).RunAnm(vm);
    }
    (*resultScreen).stateTimer += 1;
    CHAIN_CALLBACK_RESULT_CONTINUE
}

// ---------------------------------------------------------------------------
// ResultScreen_OnDraw
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn ResultScreen_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    const g_ShortCharacterList2: [&str; 4] = ["ReimuA ", "ReimuB ", "MarisaA", "MarisaB"];

    let resultScreen = arg as *mut ResultScreen;

    let mut pos: D3DXVECTOR3;
    let mut strPos: D3DXVECTOR3;
    let mut name: [u8; MAX_NAME_LENGTH + 1];

    g_Supervisor.viewport.X = 0;
    g_Supervisor.viewport.Y = 0;
    g_Supervisor.viewport.Width = GAME_WINDOW_WIDTH as u32;
    g_Supervisor.viewport.Height = GAME_WINDOW_HEIGHT as u32;

    dx::dev().SetViewport(&g_Supervisor.viewport);
    (*g_AnmManager).CopySurfaceToBackBuffer(0, 0, 0, 0, 0);

    for i in 0..38 {
        let vm = &mut (*resultScreen).vms[i] as *mut AnmVm;
        pos = (*vm).pos;
        (*vm).pos += (*vm).offset;
        (*g_AnmManager).Draw2D(vm);
        (*vm).pos = pos;
    }
    let vm = (*resultScreen).vms.as_mut_ptr().add(14);
    if (*vm).pos.x < 640.0 {
        if (*resultScreen).lastResultScreenState != RESULT_SCREEN_STATE_SPELLCARDS {
            let mut pos = (*vm).pos;
            (*resultScreen).textLineVms[0].pos = pos;
            {
                let tvm = &mut (*resultScreen).textLineVms[0] as *mut AnmVm;
                (*g_AnmManager).Draw2D(tvm);
            }

            pos.x += 320.0;

            (*resultScreen).textLineVms[1].pos = pos;
            {
                let tvm = &mut (*resultScreen).textLineVms[1] as *mut AnmVm;
                (*g_AnmManager).Draw2D(tvm);
            }

            pos.x -= 320.0;
            pos.y += 18.0;
            pos.y += 18.0;

            let mut nodeA = (*resultScreen).scores[(*resultScreen).difficulty as usize]
                [SHOTTYPE_ID((*resultScreen).character, SHOT_TYPE_A) as usize]
                .next;
            let mut nodeB = (*resultScreen).scores[(*resultScreen).difficulty as usize]
                [SHOTTYPE_ID((*resultScreen).character, SHOT_TYPE_B) as usize]
                .next;
            for i in 0..HSCR_NUM_SCORES_SLOTS {
                if (*resultScreen).state == RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME {
                    if g_GameManager.shotType as i32 == SHOT_TYPE_A {
                        if (*(*nodeA).data).base.flag_9 != 0 {
                            g_AsciiManager.SetColor(COLOR_BARELY_BLUE);

                            // Yes, this seems to be required to match. No, I don't like it either
                            name = [b' '; MAX_NAME_LENGTH + 1];
                            name[MAX_NAME_LENGTH] = 0;

                            name[GET_NAME_CURSOR(resultScreen) as usize] = b'_';
                            g_AsciiManager.AddFormatText(
                                &pos,
                                &format!("   {:>8}", cstr_to_str(name.as_ptr())),
                            );
                        } else {
                            g_AsciiManager
                                .SetColor(COLOR_SET_ALPHA(COLOR_PASTEL_YELLOW, 0x80));
                        }
                    } else {
                        g_AsciiManager.SetColor(0x80ff_c0c0);
                    }
                } else {
                    g_AsciiManager.SetColor(0xffff_c0c0);
                }
                g_AsciiManager.AddFormatText(&pos, &format!("{:>2}", i + 1));

                pos.x += 36.0;
                let dataA = (*nodeA).data;
                if (*dataA).stage as i32 <= 6 {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "{:>8} {:>9}({})",
                            cstr_to_str((*dataA).name.as_ptr()),
                            (*dataA).score,
                            (*dataA).stage
                        ),
                    );
                } else if (*dataA).stage as i32 == ExtraStage {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "{:>8} {:>9}(1)",
                            cstr_to_str((*dataA).name.as_ptr()),
                            (*dataA).score
                        ),
                    );
                } else {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "{:>8} {:>9}(C)",
                            cstr_to_str((*dataA).name.as_ptr()),
                            (*dataA).score
                        ),
                    );
                }
                pos.x += 300.0;
                if (*resultScreen).state == RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME {
                    if g_GameManager.shotType as i32 == SHOT_TYPE_B {
                        if (*(*nodeB).data).base.flag_9 != 0 {
                            g_AsciiManager.SetColor(COLOR_BARELY_RED);

                            name = [b' '; MAX_NAME_LENGTH + 1];
                            name[MAX_NAME_LENGTH] = 0;

                            name[GET_NAME_CURSOR(resultScreen) as usize] = b'_';
                            g_AsciiManager.AddFormatText(
                                &pos,
                                &format!("{:>8}", cstr_to_str(name.as_ptr())),
                            );
                        } else {
                            g_AsciiManager
                                .SetColor(COLOR_SET_ALPHA(COLOR_PASTEL_BLUE, 0xc0));
                        }
                    } else {
                        g_AsciiManager.SetColor(COLOR_SET_ALPHA(COLOR_PASTEL_BLUE, 0x80));
                    }
                } else {
                    g_AsciiManager.SetColor(COLOR_PASTEL_BLUE);
                }
                let dataB = (*nodeB).data;
                if (*dataB).stage as i32 <= 6 {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "{:>8} {:>9}({})",
                            cstr_to_str((*dataB).name.as_ptr()),
                            (*dataB).score,
                            (*dataB).stage
                        ),
                    );
                } else if (*dataB).stage as i32 == ExtraStage {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "{:>8} {:>9}(1)",
                            cstr_to_str((*dataB).name.as_ptr()),
                            (*dataB).score
                        ),
                    );
                } else {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "{:>8} {:>9}(C)",
                            cstr_to_str((*dataB).name.as_ptr()),
                            (*dataB).score
                        ),
                    );
                }
                pos.x -= 336.0;
                pos.y += 18.0;
                nodeA = (*nodeA).next;
                nodeB = (*nodeB).next;
            }
        } else {
            let mut pos = (*vm).pos;
            pos.y += 16.0;

            for i in 0..SPELLS_PER_PAGE {
                let spellcardId = (*resultScreen).spellPageNum * SPELLS_PER_PAGE + i;
                if spellcardId >= CATK_COUNT as i32 {
                    break;
                }

                (*resultScreen).textLineVms[i as usize].pos = pos;
                if g_GameManager.catk[spellcardId as usize].attempts == 0 {
                    g_AsciiManager.SetColor(COLOR_SET_ALPHA(COLOR_PASTEL_BLUE, 0x80));
                } else if g_GameManager.catk[spellcardId as usize].captures == 0 {
                    g_AsciiManager.SetColor(COLOR_DIRTY_PALE_RED);
                } else {
                    g_AsciiManager
                        .SetColor(COLOR_BARELY_BLUE - (i as u32) * 0x080800);
                }
                g_AsciiManager.AddFormatText(
                    &pos,
                    &format!("No.{:02}", spellcardId + 1),
                );

                (*resultScreen).textLineVms[i as usize].pos.x += 96.0;

                {
                    let tvm = &mut (*resultScreen).textLineVms[i as usize] as *mut AnmVm;
                    (*g_AnmManager).Draw2D(tvm);
                }

                pos.x += 368.0;

                g_AsciiManager.AddFormatText(
                    &pos,
                    &format!(
                        "{:>3}/{:>3}",
                        g_GameManager.catk[spellcardId as usize].captures,
                        g_GameManager.catk[spellcardId as usize].attempts
                    ),
                );
                pos.x -= 368.0;
                pos.y += 30.0;
            }
        }
    }
    if (*resultScreen).state == RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME
        || (*resultScreen).state == RESULT_SCREEN_STATE_WRITING_REPLAY_NAME
    {
        pos = D3DXVECTOR3::new(160.0, 356.0, 0.0);

        let mut row = 0i32;
        while row < RESULT_KEYBOARD_ROWS {
            let mut column = 0i32;
            while column < RESULT_KEYBOARD_COLUMNS {
                let mut charPosY: f32 = 0.0;
                let mut charPosX: f32 = 0.0;
                if (*resultScreen).keyboardCursor
                    == row * RESULT_KEYBOARD_COLUMNS + column
                {
                    g_AsciiManager.SetColor(COLOR_PASTEL_YELLOW);
                    if (*resultScreen).stateTimer % 64 < 32 {
                        charPosY = 1.2
                            + 0.8 * ((*resultScreen).stateTimer % 32) as f32 / 32.0;
                    } else {
                        charPosY = 2.0
                            - 0.8 * ((*resultScreen).stateTimer % 32) as f32 / 32.0;
                    }
                    g_AsciiManager.SetScale(charPosY, charPosY);
                    charPosY = -(charPosY - 1.0) * 8.0;
                    charPosX = charPosY;
                } else {
                    g_AsciiManager.SetColor(COLOR_SET_ALPHA(COLOR_LIGHT_GREY, 0x60));
                    g_AsciiManager.SetScale(1.0, 1.0);
                }
                strPos = pos;
                strPos.x += charPosY;
                strPos.y += charPosX;
                let mut keyboardCharacter = [0u8; 16];
                keyboardCharacter[0] = g_AlphabetList.as_bytes()
                    [(row * RESULT_KEYBOARD_COLUMNS + column) as usize];
                keyboardCharacter[1] = 0;

                if row == 5 {
                    if column == 14 {
                        keyboardCharacter[0] = 128; // SP
                    } else if column == 15 {
                        keyboardCharacter[0] = 129; // END
                    }
                }

                let kc = core::str::from_utf8_unchecked(core::slice::from_raw_parts(
                    keyboardCharacter.as_ptr(),
                    1,
                ));
                g_AsciiManager.AddString(&strPos, kc);

                pos.x += 20.0;
                column += 1;
            }
            pos.x -= (column * 20) as f32;
            pos.y += 18.0;
            row += 1;
        }
    }
    g_AsciiManager.SetScale(1.0, 1.0);
    if (*resultScreen).state >= RESULT_SCREEN_STATE_SAVE_REPLAY_QUESTION
        && (*resultScreen).state <= RESULT_SCREEN_STATE_OVERWRITE_REPLAY_FILE
    {
        let mut vm = (*resultScreen).vms.as_mut_ptr().add(15);
        for _i in 0..6 {
            (*g_AnmManager).Draw2D(vm);
            vm = vm.add(1);
        }
        let mut vm = (*resultScreen).vms.as_mut_ptr().add(21);
        pos = (*vm).pos;
        vm = vm.add(1);
        g_AsciiManager.AddFormatText(&pos, "No.   Name     Date     Player Score");
        for i in 0..NORMAL_REPLAY_COUNT {
            pos = (*vm).pos;
            vm = vm.add(1);
            if i as i32 == (*resultScreen).replayNumber {
                g_AsciiManager.SetColor(COLOR_LIGHT_RED);
            } else {
                g_AsciiManager.SetColor(COLOR_GREY);
            }
            if (*resultScreen).state == RESULT_SCREEN_STATE_WRITING_REPLAY_NAME {
                let replayName = cstr_to_str((*resultScreen).replayName.as_ptr());
                let date = cstr_to_str(
                    core::ptr::addr_of!((*resultScreen).defaultReplay.date) as *const u8,
                );
                g_AsciiManager.AddFormatText(
                    &pos,
                    &format!(
                        "No.{:02} {:>8} {:>8} {:>7} {:>9}",
                        i + 1,
                        replayName,
                        date,
                        g_ShortCharacterList2[CURRENT_SHOTTYPE() as usize],
                        (*resultScreen).defaultReplay.score
                    ),
                );
                g_AsciiManager.SetColor(COLOR_BARELY_BLUE);

                name = [b' '; MAX_NAME_LENGTH + 1];
                name[MAX_NAME_LENGTH] = 0;

                name[GET_NAME_CURSOR(resultScreen) as usize] = b'_';
                g_AsciiManager.AddFormatText(
                    &pos,
                    &format!("      {:>8}", cstr_to_str(name.as_ptr())),
                );
            } else {
                let rp = core::ptr::addr_of!((*resultScreen).replays[i]) as *const ReplayData;
                let magicOk = read_u32_le(rp as *const u8, 0) == 0x5052_3454; // "T6RP"
                if !magicOk || (*rp).version as i32 != REPLAY_VERSION {
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!("No.{:02} -------- --/--/-- -------         0", i + 1),
                    );
                } else {
                    let replayName =
                        cstr_to_str(core::ptr::addr_of!((*rp).name) as *const u8);
                    let date =
                        cstr_to_str(core::ptr::addr_of!((*rp).date) as *const u8);
                    g_AsciiManager.AddFormatText(
                        &pos,
                        &format!(
                            "No.{:02} {:>8} {:>8} {:>7} {:>9}",
                            i + 1,
                            replayName,
                            date,
                            g_ShortCharacterList2[(*rp).shottypeId as usize],
                            (*rp).score
                        ),
                    );
                }
            }
        }
    }
    g_AsciiManager.SetColor(COLOR_WHITE);
    (*resultScreen).DrawFinalStats();

    CHAIN_CALLBACK_RESULT_CONTINUE
}

// ---------------------------------------------------------------------------
// Chain added / deleted callbacks and registration
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn ResultScreen_AddedCallback(arg: *mut c_void) -> ZunResult {
    let resultScreen = arg as *mut ResultScreen;

    if (*resultScreen).state != RESULT_SCREEN_STATE_EXIT {
        if (*g_AnmManager).LoadSurface(0, "data/result/result.jpg") != ZUN_SUCCESS {
            return ZUN_ERROR;
        }

        if (*g_AnmManager).LoadAnm(
            ANM_FILE_RESULT00,
            "data/result00.anm",
            ANM_OFFSET_RESULT00,
        ) != ZUN_SUCCESS
        {
            return ZUN_ERROR;
        }

        if (*g_AnmManager).LoadAnm(
            ANM_FILE_RESULT01,
            "data/result01.anm",
            ANM_OFFSET_RESULT01,
        ) != ZUN_SUCCESS
        {
            return ZUN_ERROR;
        }

        if (*g_AnmManager).LoadAnm(
            ANM_FILE_RESULT02,
            "data/result02.anm",
            ANM_OFFSET_RESULT02,
        ) != ZUN_SUCCESS
        {
            return ZUN_ERROR;
        }

        if (*g_AnmManager).LoadAnm(
            ANM_FILE_RESULT03,
            "data/result03.anm",
            ANM_OFFSET_RESULT03,
        ) != ZUN_SUCCESS
        {
            return ZUN_ERROR;
        }

        for i in 0..38 {
            let vm = &mut (*resultScreen).vms[i] as *mut AnmVm;
            (*vm).pos = D3DXVECTOR3::new(0.0, 0.0, 0.0);
            (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);

            // Execute all the scripts from the start of result00 to the end of result02
            (*g_AnmManager).SetScript(vm, ANM_SCRIPT_RESULT00_START + i as i32);
        }

        for i in 0..16 {
            let vm = &mut (*resultScreen).textLineVms[i] as *mut AnmVm;
            (*g_AnmManager).SetNewSprite(
                vm,
                ANM_SCRIPT_TEXT_RESULTSCREEN_CHARACTER_NAME + i as i32,
            );

            (*vm).pos = D3DXVECTOR3::new(0.0, 0.0, 0.0);

            (*vm).flags.anchor = AnmVmAnchor_TopLeft;

            (*vm).fontWidth = DEFAULT_ANM_FONT_SIZE as u8;
            (*vm).fontHeight = DEFAULT_ANM_FONT_SIZE as u8;
        }
    }

    for i in 0..HSCR_NUM_DIFFICULTIES {
        for shottype in 0..SHOTTYPE_COUNT {
            for slot in 0..HSCR_NUM_SCORES_SLOTS {
                let sc = core::ptr::addr_of_mut!((*resultScreen).defaultScore[i][shottype][slot]);
                (*sc).score = (1000000 - slot as i32 * 100000) as u32;
                (*sc).base.magic = DEFAULT_MAGIC;
                (*sc).difficulty = i as u8;
                (*sc).base.version = TH6K_VERSION;
                (*sc).base.unkLen = core::mem::size_of::<Hscr>() as u16;
                (*sc).base.length = core::mem::size_of::<Hscr>() as u16;
                (*sc).stage = 1;
                (*sc).base.flag_9 = 0;

                (*resultScreen).LinkScoreEx(sc, i as i32, shottype as i32);

                copy_cstr_bytes(
                    (*sc).name.as_mut_ptr(),
                    DEFAULT_HIGH_SCORE_NAME,
                    MAX_NAME_LENGTH + 1,
                );
            }
        }
    }

    (*resultScreen).savedCursorScores = 0;
    (*resultScreen).scoreDat = OpenScore("score.dat");

    for i in 0..HSCR_NUM_DIFFICULTIES {
        for shottype in 0..SHOTTYPE_COUNT {
            GetHighScore(
                (*resultScreen).scoreDat,
                &mut (*resultScreen).scores[i][shottype] as *mut ScoreListNode,
                shottype as u32,
                i as u32,
            );
        }
    }

    if (*resultScreen).state != RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME
        && (*resultScreen).state != RESULT_SCREEN_STATE_EXIT
    {
        ParseCatk((*resultScreen).scoreDat, g_GameManager.catk.as_mut_ptr());
        ParseClrd((*resultScreen).scoreDat, g_GameManager.clrd.as_mut_ptr());
        ParsePscr(
            (*resultScreen).scoreDat,
            g_GameManager.pscr.as_mut_ptr() as *mut Pscr,
        );
    }

    if (*resultScreen).state == RESULT_SCREEN_STATE_EXIT {
        let shot = CURRENT_SHOTTYPE() as usize;
        let stage = (g_GameManager.currentStage - 1) as usize;
        let diff = g_GameManager.difficulty as usize;
        if (g_GameManager.pscr[shot][stage][diff].score as u32) < g_GameManager.score {
            g_GameManager.pscr[shot][stage][diff].score = g_GameManager.score as i32;
        }
    }

    (*resultScreen).unk_39a0.spriteId = NO_SPRITE;

    ZUN_SUCCESS
}

pub unsafe extern "C" fn ResultScreen_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let resultScreen = arg as *mut ResultScreen;
    if !(*resultScreen).scoreDat.is_null() {
        WriteScore(resultScreen);
        ReleaseScoreDat((*resultScreen).scoreDat);
    }

    (*resultScreen).scoreDat = core::ptr::null_mut();
    for difficulty in 0..HSCR_NUM_DIFFICULTIES {
        for shottype in 0..SHOTTYPE_COUNT {
            (*resultScreen).FreeScore(difficulty as i32, shottype as i32);
        }
    }
    {
        let anm = &mut *g_AnmManager;
        anm.UnloadAnm(ANM_FILE_RESULT00);
        anm.UnloadAnm(ANM_FILE_RESULT01);
        anm.UnloadAnm(ANM_FILE_RESULT02);
        anm.UnloadAnm(ANM_FILE_RESULT03);
        anm.UnloadSurface(0);
    }

    g_FuncChain.Cut((*resultScreen).drawChain);

    (*resultScreen).drawChain = core::ptr::null_mut();

    // ZUN_DELETE(resultScreen)
    g_ZunMemoryMgr.RemoveFromRegistry(resultScreen as *mut c_void);
    drop(Box::from_raw(resultScreen));

    ZUN_SUCCESS
}

pub unsafe fn ResultScreen_RegisterChain(fromGame: bool) -> ZunResult {
    let resultScreen = Box::into_raw(Box::new(ResultScreen::new()));
    let _ = g_ZunMemoryMgr.AddToRegistry(
        resultScreen as *mut c_void,
        core::mem::size_of::<ResultScreen>(),
        "ResultScreen",
    );

    DebugPrint(&format!("counat = {}\n", g_GameManager.gameplayTicks));

    (*resultScreen).calcChain = g_FuncChain.CreateElem(Some(ResultScreen_OnUpdate));
    (*(*resultScreen).calcChain).addedCallback = Some(ResultScreen_AddedCallback);
    (*(*resultScreen).calcChain).deletedCallback = Some(ResultScreen_DeletedCallback);
    (*(*resultScreen).calcChain).arg = resultScreen as *mut c_void;

    if fromGame {
        if g_GameManager.isInPracticeMode == 0 {
            (*resultScreen).state = RESULT_SCREEN_STATE_WRITING_HIGHSCORE_NAME;
        } else {
            (*resultScreen).state = RESULT_SCREEN_STATE_EXIT;
        }
    }

    if g_FuncChain.AddToCalcChain(
        (*resultScreen).calcChain,
        TH_CHAIN_PRIO_CALC_RESULTSCREEN,
    ) != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    (*resultScreen).drawChain = g_FuncChain.CreateElem(Some(ResultScreen_OnDraw));
    (*(*resultScreen).drawChain).arg = resultScreen as *mut c_void;
    g_FuncChain.AddToDrawChain(
        (*resultScreen).drawChain,
        TH_CHAIN_PRIO_DRAW_RESULTSCREEN,
    );

    ZUN_SUCCESS
}
