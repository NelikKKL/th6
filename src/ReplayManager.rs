//! Port of `ReplayManager.hpp` + `ReplayManager.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments, unused_mut)]

use core::ffi::{c_char, c_void, CStr};
use std::ffi::CString;
use crate::Chain::*;
use crate::DebugPrint::DebugPrint;
use crate::GameManager::{
    g_GameManager, Stage2, CURRENT_SHOTTYPE, SHOTTYPES_PER_CHARACTER, STAGE_COUNT, STAGE_INDEX,
};
use crate::Global::{
    g_CountFramesInputsWereHeld, g_CurFrameInput, g_IsEigthFrameInput, g_PreviousFrameKeys,
    g_ReadFileSize, g_Rng, FileSystem, ZUN_ALLOC, ZUN_FREE, TH_BUTTON_BOMB, TH_BUTTON_DIRECTION,
    TH_BUTTON_FOCUS, TH_BUTTON_SHOOT, TH_BUTTON_SKIP,
};
use crate::ReplayData::*;
use crate::Supervisor::{g_Supervisor, REPLAY_VERSION};
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;

// ---------------------------------------------------------------------------
// ReplayManager.hpp
// ---------------------------------------------------------------------------

pub const REPLAY_MAGIC: &[u8; 4] = b"T6RP";

pub const REPLAY_RECORDING: i32 = 0;
pub const REPLAY_PLAYBACK: i32 = 1;

// Recording reserves this many bytes; saved stages contain only the used input records.
pub const STAGE_REPLAY_BUFFER_SIZE: usize = 0x69780;

pub const STAGE_COUNT_USIZE: usize = STAGE_COUNT as usize;

const TH_BUTTON_REPLAY_CAPTURE: u16 =
    TH_BUTTON_SHOOT | TH_BUTTON_BOMB | TH_BUTTON_FOCUS | TH_BUTTON_SKIP | TH_BUTTON_DIRECTION;

#[repr(C)]
pub struct ReplayManager {
    pub frameNum: i32,
    pub replayData: *mut ReplayData,
    pub replayMode: i32,
    pub replayPath: *const c_char,
    // unreferenced_fields(0x34)
    pub unk44: u16,
    pub replayInputs: *mut ReplayInputData,
    pub replayInputStageBookmarks: [*mut ReplayInputData; STAGE_COUNT_USIZE],
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    pub calcChainPlaybackSkipDialog: *mut ChainElem,
}

impl ReplayManager {
    pub fn new() -> ReplayManager {
        ReplayManager {
            frameNum: 0,
            replayData: core::ptr::null_mut(),
            replayMode: 0,
            replayPath: core::ptr::null(),
            unk44: 0,
            replayInputs: core::ptr::null_mut(),
            replayInputStageBookmarks: [core::ptr::null_mut(); STAGE_COUNT_USIZE],
            calcChain: core::ptr::null_mut(),
            drawChain: core::ptr::null_mut(),
            calcChainPlaybackSkipDialog: core::ptr::null_mut(),
        }
    }

    pub fn GetMode(&self) -> i32 {
        self.replayMode
    }
}

pub static mut g_ReplayManager: *mut ReplayManager = core::ptr::null_mut();

/// `REPLAY_STAGE_DATA_SIZE(mgr, stage)`.
#[inline]
unsafe fn REPLAY_STAGE_DATA_SIZE(mgr: *mut ReplayManager, stage: usize) -> usize {
    ((*mgr).replayInputStageBookmarks[stage] as isize
        - (*(*mgr).replayData).stageReplayData[stage] as isize) as usize
}

#[inline]
unsafe fn cstr_to_str<'a>(ptr: *const c_char) -> &'a str {
    if ptr.is_null() {
        return "";
    }
    CStr::from_ptr(ptr).to_str().unwrap_or("")
}

/// `effect->timer = value` for the local `ZunTimer` helper (used by
/// `_strdate`-style timestamps in replays).
fn _strdate(date: &mut [u8; 9]) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0) as i64;
        let days = secs / 86400;
        // Howard Hinnant's civil_from_days.
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = (z - era * 146097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let mut y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        y += if m <= 2 { 1 } else { 0 };
        let s = format!("{:02}/{:02}/{:02}", m, d, y.rem_euclid(100));
        date[..8].copy_from_slice(&s.as_bytes()[..8]);
        date[8] = 0;
    }
    #[cfg(target_arch = "wasm32")]
    {
        // TODO: the web host exposes no date API yet; fixed placeholder date.
        date.copy_from_slice(b"01/01/26\0");
    }
}

// ---------------------------------------------------------------------------
// Calc / draw callbacks
// ---------------------------------------------------------------------------

unsafe extern "C" fn ReplayManager_OnUpdateRecord(arg: *mut c_void) -> ChainCallbackResult {
    let mgr = arg as *mut ReplayManager;
    if g_GameManager.isInGameplay == 0 {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    let inputs: u16 = g_CurFrameInput & TH_BUTTON_REPLAY_CAPTURE;
    if inputs != (*(*mgr).replayInputs).inputKey {
        (*mgr).replayInputs = (*mgr).replayInputs.add(1);
        let stageIdx = STAGE_INDEX(g_GameManager.currentStage) as usize;
        (*mgr).replayInputStageBookmarks[stageIdx] = (*mgr).replayInputs.add(1);
        (*(*mgr).replayInputs).frameNum = (*mgr).frameNum;
        (*(*mgr).replayInputs).inputKey = inputs;
    }
    (*mgr).frameNum += 1;
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ReplayManager_OnUpdatePlaybackFastForward(arg: *mut c_void) -> ChainCallbackResult {
    let mgr = arg as *mut ReplayManager;
    if g_GameManager.isInGameplay == 0 {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    if crate::Gui::g_Gui.IsMsgActive() != 0
        && crate::Gui::g_Gui.IsDialogueSkippable() != 0
        && (*mgr).frameNum % 3 != 2
    {
        return CHAIN_CALLBACK_RESULT_RESTART_FROM_FIRST_JOB;
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ReplayManager_OnUpdatePlayback(arg: *mut c_void) -> ChainCallbackResult {
    let mgr = arg as *mut ReplayManager;
    if g_GameManager.isInGameplay == 0 {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }

    while (*mgr).frameNum >= (*(*mgr).replayInputs.add(1)).frameNum {
        (*mgr).replayInputs = (*mgr).replayInputs.add(1);
    }
    g_CurFrameInput =
        (g_CurFrameInput & !TH_BUTTON_REPLAY_CAPTURE) | (*(*mgr).replayInputs).inputKey;
    g_IsEigthFrameInput = 0;
    if g_PreviousFrameKeys == g_CurFrameInput {
        if g_CountFramesInputsWereHeld >= 30 {
            if g_CountFramesInputsWereHeld % 8 == 0 {
                g_IsEigthFrameInput = 1;
            }
            if g_CountFramesInputsWereHeld >= 38 {
                g_CountFramesInputsWereHeld = 30;
            }
        }
        g_CountFramesInputsWereHeld = g_CountFramesInputsWereHeld.wrapping_add(1);
    } else {
        g_CountFramesInputsWereHeld = 0;
    }
    (*mgr).frameNum += 1;
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ReplayManager_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    CHAIN_CALLBACK_RESULT_CONTINUE
}

// ---------------------------------------------------------------------------
// Replay validation
// ---------------------------------------------------------------------------

pub unsafe fn ValidateReplayData(data: *mut ReplayData, fileSize: i32) -> ZunResult {
    let decryptedData = data;

    if decryptedData.is_null() {
        return ZUN_ERROR;
    }

    if (*decryptedData).magic != *REPLAY_MAGIC {
        return ZUN_ERROR;
    }

    /* Deobfuscate the replay decryptedData */
    let base = decryptedData as *mut u8;
    let rngValue3_offset = core::mem::offset_of!(ReplayData, rngValue3);
    let key_offset = core::mem::offset_of!(ReplayData, key);
    let mut obfuscateCursor = base.add(rngValue3_offset);
    let mut obfOffset = (*decryptedData).key as u8;
    let obfLen = fileSize - rngValue3_offset as i32;
    if obfLen > 0 {
        for _i in 0..obfLen {
            *obfuscateCursor = (*obfuscateCursor).wrapping_sub(obfOffset);
            obfuscateCursor = obfuscateCursor.add(1);
            obfOffset = obfOffset.wrapping_add(7);
        }
    }

    /* Calculate the checksum */
    /* (0x3f000318 + key + sum(c for c in decryptedData)) % (2 ** 32) */
    let mut checksumCursor = base.add(key_offset);
    let mut checksum: u32 = 0x3f000318;
    let csumLen = fileSize - key_offset as i32;
    if csumLen > 0 {
        for _i in 0..csumLen {
            checksum = checksum.wrapping_add(*checksumCursor as u32);
            checksumCursor = checksumCursor.add(1);
        }
    }

    if checksum != (*decryptedData).checksum as u32 {
        return ZUN_ERROR;
    }

    if (*decryptedData).version as i32 != REPLAY_VERSION {
        return ZUN_ERROR;
    }

    ZUN_SUCCESS
}

// ---------------------------------------------------------------------------
// Chain added / deleted callbacks
// ---------------------------------------------------------------------------

unsafe extern "C" fn ReplayManager_AddedCallbackRecord(arg: *mut c_void) -> ZunResult {
    let mgr = arg as *mut ReplayManager;
    (*mgr).frameNum = 0;
    if (*mgr).replayData.is_null() {
        let replayData = ZUN_ALLOC(core::mem::size_of::<ReplayData>()) as *mut ReplayData;
        core::ptr::write_bytes(replayData as *mut u8, 0, core::mem::size_of::<ReplayData>());
        (*mgr).replayData = replayData; // BUG: allocated with new, cleaned up with free
        (*replayData).magic.copy_from_slice(REPLAY_MAGIC);
        (*replayData).shottypeId = CURRENT_SHOTTYPE() as u8;
        (*replayData).version = REPLAY_VERSION as u16;
        (*replayData).difficulty = g_GameManager.difficulty as u8;
        (&mut (*replayData).name)[..4].copy_from_slice(&b"NO NAME"[..4]); // why is this 4
        for i in 0..STAGE_COUNT_USIZE {
            (*replayData).stageReplayData[i] = core::ptr::null_mut();
        }
    } else {
        let prevIdx = STAGE_INDEX(g_GameManager.currentStage) as usize;
        let oldStageReplayData = (*(*mgr).replayData).stageReplayData[prevIdx - 1];
        if oldStageReplayData.is_null() {
            return ZUN_ERROR;
        }
        (*oldStageReplayData).score = g_GameManager.score as i32;
    }
    let stageIdx = STAGE_INDEX(g_GameManager.currentStage) as usize;
    if !(*(*mgr).replayData).stageReplayData[stageIdx].is_null() {
        DebugPrint("error : replay.cpp");
    }
    let stageReplayData = ZUN_ALLOC(STAGE_REPLAY_BUFFER_SIZE) as *mut ReplayStageData;
    core::ptr::write_bytes(stageReplayData as *mut u8, 0, STAGE_REPLAY_BUFFER_SIZE);
    (*(*mgr).replayData).stageReplayData[stageIdx] = stageReplayData;
    (*stageReplayData).bombsRemaining = g_GameManager.bombsRemaining;
    (*stageReplayData).livesRemaining = g_GameManager.livesRemaining;
    (*stageReplayData).power = g_GameManager.currentPower as u8;
    (*stageReplayData).rank = g_GameManager.rank as u8;
    (*stageReplayData).pointItemsCollected = g_GameManager.pointItemsCollected as i16;
    (*stageReplayData).randomSeed = g_GameManager.randomSeed as i16;
    (*stageReplayData).fullPowerScoreIdx = g_GameManager.fullPowerScoreIdx;
    let replayInputs = (*stageReplayData).replayInputs.as_mut_ptr();
    (*mgr).replayInputs = replayInputs;
    (*replayInputs).frameNum = 0;
    (*replayInputs).inputKey = 0;
    (*mgr).unk44 = 0;
    ZUN_SUCCESS
}

unsafe extern "C" fn ReplayManager_AddedCallbackPlayback(arg: *mut c_void) -> ZunResult {
    let mgr = arg as *mut ReplayManager;
    (*mgr).frameNum = 0;
    if (*mgr).replayData.is_null() {
        let path = cstr_to_str((*mgr).replayPath);
        let isExternal = if g_GameManager.demoMode == 0 { TRUE } else { FALSE };
        (*mgr).replayData = FileSystem::OpenPath(path, isExternal) as *mut ReplayData;
        if ValidateReplayData((*mgr).replayData, g_ReadFileSize) != ZUN_SUCCESS {
            return ZUN_ERROR;
        }
        for i in 0..STAGE_COUNT_USIZE {
            if !(*(*mgr).replayData).stageReplayData[i].is_null() {
                (*(*mgr).replayData).stageReplayData[i] = (((*(*mgr).replayData).stageReplayData[i]
                    as isize)
                    + ((*mgr).replayData as isize))
                    as *mut ReplayStageData;
            }
        }
    }
    let stageIdx = STAGE_INDEX(g_GameManager.currentStage) as usize;
    if (*(*mgr).replayData).stageReplayData[stageIdx].is_null() {
        return ZUN_ERROR;
    }

    let replayData = (*(*mgr).replayData).stageReplayData[stageIdx];
    let shottype = (*(*mgr).replayData).shottypeId as i32;
    g_GameManager.character = (shottype / SHOTTYPES_PER_CHARACTER) as u8;
    g_GameManager.shotType = (shottype % SHOTTYPES_PER_CHARACTER) as u8;
    g_GameManager.difficulty = (*(*mgr).replayData).difficulty as i32;
    g_GameManager.pointItemsCollected = (*replayData).pointItemsCollected as u16;
    g_Rng.Initialize((*replayData).randomSeed as u16);
    g_GameManager.rank = (*replayData).rank as i32;
    g_GameManager.livesRemaining = (*replayData).livesRemaining;
    g_GameManager.bombsRemaining = (*replayData).bombsRemaining;
    g_GameManager.currentPower = (*replayData).power as u16;
    (*mgr).replayInputs = (*replayData).replayInputs.as_mut_ptr();
    g_GameManager.fullPowerScoreIdx = (*replayData).fullPowerScoreIdx;
    if g_GameManager.currentStage >= Stage2
        && (*(*mgr).replayData).stageReplayData[STAGE_INDEX(g_GameManager.currentStage) as usize - 1]
            .is_null() == false
    {
        let prev =
            (*(*mgr).replayData).stageReplayData[STAGE_INDEX(g_GameManager.currentStage) as usize - 1];
        g_GameManager.score = (*prev).score as u32;
        g_GameManager.guiScore = g_GameManager.score;
    }
    ZUN_SUCCESS
}

unsafe extern "C" fn ReplayManager_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let mgr = arg as *mut ReplayManager;
    g_FuncChain.Cut((*mgr).drawChain);
    (*mgr).drawChain = core::ptr::null_mut();
    if !(*mgr).calcChainPlaybackSkipDialog.is_null() {
        g_FuncChain.Cut((*mgr).calcChainPlaybackSkipDialog);
        (*mgr).calcChainPlaybackSkipDialog = core::ptr::null_mut();
    }
    if !g_ReplayManager.is_null() {
        ZUN_FREE((*g_ReplayManager).replayData as *mut u8);
    }
    if !(*mgr).replayPath.is_null() {
        drop(CString::from_raw((*mgr).replayPath as *mut c_char));
        (*mgr).replayPath = core::ptr::null();
    }
    drop(Box::from_raw(mgr));
    g_ReplayManager = core::ptr::null_mut();
    ZUN_SUCCESS
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub unsafe fn ReplayManager_RegisterChain(replayMode: i32, replayPath: &str) -> ZunResult {
    if g_Supervisor.framerateMultiplier < 0.99 && replayMode == REPLAY_RECORDING {
        return ZUN_SUCCESS;
    }
    g_Supervisor.framerateMultiplier = 1.0;
    if g_ReplayManager.is_null() {
        let replayMgr = Box::into_raw(Box::new(ReplayManager::new()));
        g_ReplayManager = replayMgr;
        (*replayMgr).replayData = core::ptr::null_mut();
        (*replayMgr).replayMode = replayMode;
        let pathC = CString::new(replayPath).unwrap_or_else(|_| CString::new("").unwrap());
        (*replayMgr).replayPath = pathC.into_raw() as *const c_char;
        match replayMode {
            REPLAY_RECORDING => {
                (*replayMgr).calcChain = g_FuncChain.CreateElem(Some(ReplayManager_OnUpdateRecord));
                (*(*replayMgr).calcChain).addedCallback = Some(ReplayManager_AddedCallbackRecord);
                (*(*replayMgr).calcChain).deletedCallback = Some(ReplayManager_DeletedCallback);
                (*replayMgr).drawChain = g_FuncChain.CreateElem(Some(ReplayManager_OnDraw));
                (*(*replayMgr).calcChain).arg = replayMgr as *mut c_void;
                if g_FuncChain.AddToCalcChain(
                    (*replayMgr).calcChain,
                    TH_CHAIN_PRIO_CALC_REPLAYMANAGER_RECORD,
                ) != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                (*replayMgr).calcChainPlaybackSkipDialog = core::ptr::null_mut();
            }
            REPLAY_PLAYBACK => {
                (*replayMgr).calcChain = g_FuncChain.CreateElem(Some(ReplayManager_OnUpdatePlayback));
                (*(*replayMgr).calcChain).addedCallback = Some(ReplayManager_AddedCallbackPlayback);
                (*(*replayMgr).calcChain).deletedCallback = Some(ReplayManager_DeletedCallback);
                (*replayMgr).drawChain = g_FuncChain.CreateElem(Some(ReplayManager_OnDraw));
                (*(*replayMgr).calcChain).arg = replayMgr as *mut c_void;
                if g_FuncChain.AddToCalcChain(
                    (*replayMgr).calcChain,
                    TH_CHAIN_PRIO_CALC_REPLAYMANAGER_PLAYBACK,
                ) != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                (*replayMgr).calcChainPlaybackSkipDialog =
                    g_FuncChain.CreateElem(Some(ReplayManager_OnUpdatePlaybackFastForward));
                (*(*replayMgr).calcChainPlaybackSkipDialog).arg = replayMgr as *mut c_void;
                g_FuncChain.AddToCalcChain(
                    (*replayMgr).calcChainPlaybackSkipDialog,
                    TH_CHAIN_PRIO_CALC_REPLAYMANAGER_PLAYBACK_FAST_FORWARD,
                );
            }
            _ => {}
        }
        if !(*replayMgr).drawChain.is_null() {
            (*(*replayMgr).drawChain).arg = replayMgr as *mut c_void;
            g_FuncChain.AddToDrawChain(
                (*replayMgr).drawChain,
                TH_CHAIN_PRIO_DRAW_REPLAYMANAGER,
            );
        }
    } else {
        match replayMode {
            REPLAY_RECORDING => {
                ReplayManager_AddedCallbackRecord(g_ReplayManager as *mut c_void);
            }
            REPLAY_PLAYBACK => {
                return ReplayManager_AddedCallbackPlayback(g_ReplayManager as *mut c_void);
            }
            _ => {}
        }
    }
    ZUN_SUCCESS
}

pub unsafe fn StopRecordingReplay() {
    let mgr = g_ReplayManager;
    if !mgr.is_null() {
        (*mgr).replayInputs = (*mgr).replayInputs.add(1);
        (*(*mgr).replayInputs).frameNum = (*mgr).frameNum;
        (*(*mgr).replayInputs).inputKey = 0;
        (*mgr).replayInputs = (*mgr).replayInputs.add(1);
        (*(*mgr).replayInputs).frameNum = 9999999;
        (*(*mgr).replayInputs).inputKey = 0;
        let stageIdx = STAGE_INDEX(g_GameManager.currentStage) as usize;
        (*mgr).replayInputStageBookmarks[stageIdx] = (*mgr).replayInputs.add(1);
    }
}

pub unsafe fn SaveReplay(replayPath: Option<&str>, replayName: Option<&str>) {
    if !g_ReplayManager.is_null() {
        let mgr = g_ReplayManager;
        if (*mgr).GetMode() == REPLAY_RECORDING {
            if let Some(replayPath) = replayPath {
                let mut replayCopy: ReplayData = *(*mgr).replayData;
                StopRecordingReplay();
                let mut stageReplayPos: u32 = core::mem::size_of::<ReplayData>() as u32;
                for i in 0..STAGE_COUNT_USIZE {
                    if !(*(*mgr).replayData).stageReplayData[i].is_null() {
                        replayCopy.stageReplayData[i] = stageReplayPos as *mut ReplayStageData;
                        stageReplayPos += REPLAY_STAGE_DATA_SIZE(mgr, i) as u32;
                    }
                }
                DebugPrint(&format!("{} write ...\n", replayPath));
                replayCopy.score = g_GameManager.guiScore as i32;
                let mut slowDown = (g_Supervisor.effectiveTotalFrameTime
                    / g_Supervisor.targetTotalFrameTime
                    - 0.5)
                    * 2.0;
                if slowDown < 0.0 {
                    slowDown = 0.0;
                } else if slowDown >= 1.0 {
                    slowDown = 1.0;
                }
                replayCopy.slowdownRate = (1.0 - slowDown) * 100.0;
                replayCopy.slowdownRate2 = replayCopy.slowdownRate + 1.12;
                replayCopy.slowdownRate3 = replayCopy.slowdownRate + 2.34;
                let stageIdx = STAGE_INDEX(g_GameManager.currentStage) as usize;
                let curStage = (*(*mgr).replayData).stageReplayData[stageIdx];
                (*curStage).score = g_GameManager.score as i32;
                if let Some(replayName) = replayName {
                    replayCopy.name = [0u8; MAX_NAME_LENGTH + 1];
                    let bytes = replayName.as_bytes();
                    let n = bytes.len().min(MAX_NAME_LENGTH);
                    replayCopy.name[..n].copy_from_slice(&bytes[..n]);
                }
                _strdate(&mut replayCopy.date);
                replayCopy.key = (g_Rng.GetRandomU16InRange(128) + 64) as i8;
                replayCopy.rngValue3 = g_Rng.GetRandomU16InRange(256) as i8;
                replayCopy.rngValue1 = g_Rng.GetRandomU16InRange(256) as u8;
                replayCopy.rngValue2 = g_Rng.GetRandomU16InRange(256) as u8;

                // Calculate the checksum.
                let key_offset = core::mem::offset_of!(ReplayData, key);
                let mut checksumCursor =
                    (&replayCopy as *const ReplayData as *const u8).add(key_offset);
                let mut checksum: u32 = 0x3f000318;
                for _i in 0..(core::mem::size_of::<ReplayData>() - key_offset) {
                    checksum = checksum.wrapping_add(*checksumCursor as u32);
                    checksumCursor = checksumCursor.add(1);
                }
                for i in 0..STAGE_COUNT_USIZE {
                    if !(*(*mgr).replayData).stageReplayData[i].is_null() {
                        let mut checksumCursor =
                            (*(*mgr).replayData).stageReplayData[i] as *const u8;
                        let len = REPLAY_STAGE_DATA_SIZE(mgr, i);
                        for _csumStagePos in 0..len {
                            checksum = checksum.wrapping_add(*checksumCursor as u32);
                            checksumCursor = checksumCursor.add(1);
                        }
                    }
                }
                replayCopy.checksum = checksum as i32;

                // Obfuscate the data.
                let rngValue3_offset = core::mem::offset_of!(ReplayData, rngValue3);
                let mut obfuscateCursor =
                    (&mut replayCopy as *mut ReplayData as *mut u8).add(rngValue3_offset);
                let mut obfOffset = replayCopy.key as u8;
                for _i in 0..(core::mem::size_of::<ReplayData>() - rngValue3_offset) {
                    *obfuscateCursor = (*obfuscateCursor).wrapping_add(obfOffset);
                    obfuscateCursor = obfuscateCursor.add(1);
                    obfOffset = obfOffset.wrapping_add(7);
                }
                for i in 0..STAGE_COUNT_USIZE {
                    if !(*(*mgr).replayData).stageReplayData[i].is_null() {
                        let mut obfuscateCursor =
                            (*(*mgr).replayData).stageReplayData[i] as *mut u8;
                        let len = REPLAY_STAGE_DATA_SIZE(mgr, i);
                        for _obfStagePos in 0..len {
                            *obfuscateCursor = (*obfuscateCursor).wrapping_add(obfOffset);
                            obfuscateCursor = obfuscateCursor.add(1);
                            obfOffset = obfOffset.wrapping_add(7);
                        }
                    }
                }

                // Write the data to the replay file.
                let mut fileData: Vec<u8> = Vec::new();
                let header = core::slice::from_raw_parts(
                    &replayCopy as *const ReplayData as *const u8,
                    core::mem::size_of::<ReplayData>(),
                );
                fileData.extend_from_slice(header);
                for i in 0..STAGE_COUNT_USIZE {
                    if !(*(*mgr).replayData).stageReplayData[i].is_null() {
                        let p = (*(*mgr).replayData).stageReplayData[i] as *const u8;
                        let len = REPLAY_STAGE_DATA_SIZE(mgr, i);
                        fileData.extend_from_slice(core::slice::from_raw_parts(p, len));
                    }
                }
                FileSystem::WriteDataToFile(
                    replayPath,
                    fileData.as_ptr() as *const c_void,
                    fileData.len(),
                );
            }
            for i in 0..STAGE_COUNT_USIZE {
                if !(*(*g_ReplayManager).replayData).stageReplayData[i].is_null() {
                    DebugPrint(&format!("Replay Size {}\n", REPLAY_STAGE_DATA_SIZE(mgr, i)));
                    ZUN_FREE((*(*g_ReplayManager).replayData).stageReplayData[i] as *mut u8);
                }
            }
        }
        g_FuncChain.Cut((*g_ReplayManager).calcChain);
    }
}
