//! Port of `MainMenu.hpp` + `MainMenu.cpp` (build 1.02h).
//!
//! Covers chain registration, title screen, options, key config, difficulty /
//! character / shot-type selection, practice level select, replay menu and
//! score/music-room transition states.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables)]

use core::ffi::c_void;

use crate::AnmIdx::*;
use crate::AnmManager::{g_AnmManager, AnmColorOp_Add, AnmVm};
use crate::AsciiManager::g_AsciiManager;
use crate::Chain::*;
use crate::DebugPrint::DebugPrint;
use crate::GameManager::{
    g_GameManager, CHARACTER_COUNT, CURRENT_SHOTTYPE, ExtraStage, SHOTTYPE_ID,
    SHOTTYPES_PER_CHARACTER, SHOTTYPE_COUNT, STAGE_COUNT, STAGE_INDEX, Stage1, Stage4,
};
use crate::Global::*;
use crate::Player::{MARISA, REIMU, SHOT_TYPE_A, SHOT_TYPE_B};
use crate::ReplayData::{ReplayData, ReplayStageData};
use crate::ReplayManager::ValidateReplayData;
use crate::ResultScreen::{OpenScore, ParseClrd, ParsePscr, ReleaseScoreDat, Pscr};
use crate::ScreenEffect::{ScreenEffect_RegisterChain, SCREEN_EFFECT_FADE_IN};
use crate::SoundPlayer::{g_SoundPlayer, SOUND_MENU_CANCEL, SOUND_MENU_SELECT, SOUND_MOVE_CURSOR};
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::{self, *};
use crate::host;
use crate::i18n::*;

// ---------------------------------------------------------------------------
// Constants from MainMenu.hpp / MainMenu.cpp
// ---------------------------------------------------------------------------

pub const REPLAYS_PER_PAGE: i32 = 15;
pub const NORMAL_REPLAY_COUNT: i32 = REPLAYS_PER_PAGE;
pub const USER_REPLAY_PAGES: i32 = 3;
pub const USER_REPLAY_COUNT: i32 = USER_REPLAY_PAGES * REPLAYS_PER_PAGE;
pub const TOTAL_REPLAY_COUNT: i32 = NORMAL_REPLAY_COUNT + USER_REPLAY_COUNT;

// enum MenuState
pub const STATE_STARTUP: i32 = 0;
pub const STATE_PRE_INPUT: i32 = 1;
pub const STATE_MAIN_MENU: i32 = 2;
pub const STATE_OPTIONS: i32 = 3;
pub const STATE_QUIT: i32 = 4;
pub const STATE_KEYCONFIG: i32 = 5;
pub const STATE_DIFFICULTY_LOAD: i32 = 6;
pub const STATE_DIFFICULTY_SELECT: i32 = 7;
pub const STATE_CHARACTER_LOAD: i32 = 8;
pub const STATE_CHARACTER_SELECT: i32 = 9;
pub const STATE_SCORE: i32 = 10;
pub const STATE_SHOT_SELECT: i32 = 11;
pub const STATE_REPLAY_LOAD: i32 = 12;
pub const STATE_REPLAY_ANIM: i32 = 13;
pub const STATE_REPLAY_UNLOAD: i32 = 14;
pub const STATE_REPLAY_SELECT: i32 = 15;
pub const STATE_MUSIC_ROOM: i32 = 16;
pub const STATE_PRACTICE_LVL_SELECT: i32 = 17;

// enum CursorMovement
pub const CURSOR_MOVE_UP: i32 = -1;
pub const CURSOR_DONT_MOVE: i32 = 0;
pub const CURSOR_MOVE_DOWN: i32 = 1;

// enum TitleScreenCursor
pub const TITLE_CURSOR_START: i32 = 0;
pub const TITLE_CURSOR_EXTRA_START: i32 = 1;
pub const TITLE_CURSOR_PRACTICE_START: i32 = 2;
pub const TITLE_CURSOR_REPLAY: i32 = 3;
pub const TITLE_CURSOR_SCORE: i32 = 4;
pub const TITLE_CURSOR_MUSIC_ROOM: i32 = 5;
pub const TITLE_CURSOR_OPTION: i32 = 6;
pub const TITLE_CURSOR_QUIT: i32 = 7;

// enum OptionsCursor
pub const OPTIONS_CURSOR_LIFECOUNT: i32 = 0;
pub const OPTIONS_CURSOR_BOMBCOUNT: i32 = 1;
pub const OPTIONS_CURSOR_COLORMODE: i32 = 2;
pub const OPTIONS_CURSOR_MUSICMODE: i32 = 3;
pub const OPTIONS_CURSOR_PLAYSOUNDS: i32 = 4;
pub const OPTIONS_CURSOR_SCREENMODE: i32 = 5;
pub const OPTIONS_CURSOR_SETDEFAULT: i32 = 6;
pub const OPTIONS_CURSOR_KEYCONFIG: i32 = 7;
pub const OPTIONS_CURSOR_EXIT: i32 = 8;

// 1.02h constants (BUILT_SINCE(102)).
pub const KEY_CONFIG_BUTTON_COUNT: i32 = 9;
pub const MENU_VMS_SCREEN_MODE: i32 = 72;
pub const MENU_VMS_TITLE_COUNT: i32 = 80;
pub const MENU_VMS_DIFFICULTY_SELECT: i32 = 81;
pub const MENU_VMS_CHARACTER_SELECT: i32 = 86;
pub const MENU_VMS_SHOTTYPE_SELECT: i32 = 92;
pub const MENU_VMS_REPLAY: i32 = 96;
pub const MENU_KEY_CONFIG_HIGHLIGHT_OFFSET: i32 = 115;

pub const TITLE_SCREEN_DEMO_DELAY: i32 = 720;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[inline]
fn cstr_u8<'a>(arr: &'a [u8]) -> &'a str {
    let len = arr.iter().position(|&c| c == 0).unwrap_or(arr.len());
    core::str::from_utf8(&arr[..len]).unwrap_or("")
}

unsafe fn cstr_ptr_to_string(p: *const u8) -> String {
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf8_lossy(core::slice::from_raw_parts(p, len)).into_owned()
}

fn write_cstr(dst: &mut [u8], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0;
}

unsafe fn copy_cstr(dst: *mut u8, s: &[u8]) {
    core::ptr::copy_nonoverlapping(s.as_ptr(), dst, s.len());
    *dst.add(s.len()) = 0;
}

// ---------------------------------------------------------------------------
// MainMenu struct
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct MainMenu {
    pub vm: [AnmVm; 122],
    pub cursor: i32,
    // unreferenced_fields(0x40) omitted
    pub unk_81e4: u32,
    pub chosenReplay: i32,
    pub replayFilesNum: i32,
    pub gameState: i32,
    pub stateTimer: i32,
    pub idleFrames: i32,
    pub minimumOpacity: D3DCOLOR,
    pub menuTextColor: D3DCOLOR,
    pub selectedColor: D3DCOLOR,
    pub unselectedColor: D3DCOLOR,
    pub numFramesSinceActive: i32,
    pub framesActive: u32,
    pub framesInactive: u32,
    // unreferenced_fields(0x4) omitted
    pub controlMapping: ControllerMapping,
    // unreferenced_fields(sizeof(ControllerButton)) omitted
    pub colorMode16bit: u8,
    pub windowed: u8,
    pub frameskipConfig: u8,
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    pub replayFilePaths: [[u8; 512]; TOTAL_REPLAY_COUNT as usize],
    pub replayNames: [[u8; 8]; TOTAL_REPLAY_COUNT as usize],
    pub replayFileData: [ReplayData; TOTAL_REPLAY_COUNT as usize],
    pub currentReplay: *mut ReplayData,
    pub timeRelatedArrSize: i32,
    pub timeRelatedArr: [f32; 16],
    // unreferenced_fields(0x4) omitted
    pub unk_10f28: u32,
    pub frameCountForRefreshRateCalc: i32,
    pub lastFrameTime: u32,
}

impl MainMenu {
    pub const fn new() -> MainMenu {
        unsafe { core::mem::zeroed() }
    }
}

pub static mut g_MainMenu: MainMenu = MainMenu::new();

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn MainMenu_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let menu = arg as *mut MainMenu;

    if (*menu).timeRelatedArrSize < (*menu).timeRelatedArr.len() as i32 {
        // timeBeginPeriod(1) / timeEndPeriod(1) have no web equivalent.
        if (*menu).lastFrameTime == 0 {
            (*menu).lastFrameTime = host::time_ms();
        }
        let time: u32 = host::time_ms();
        (*menu).frameCountForRefreshRateCalc += 1;
        let deltaTime = time.wrapping_sub((*menu).lastFrameTime) as i32;
        if deltaTime >= 700 {
            (*menu).lastFrameTime = time;
            (*menu).frameCountForRefreshRateCalc = 0;
        } else if deltaTime >= 500 {
            let deltaTimeAsMs = deltaTime as f32 / 1000.0;
            let deltaTimeAsFrames = (*menu).frameCountForRefreshRateCalc as f32 * 1000.0 / deltaTime as f32;
            if deltaTimeAsFrames >= 57.0 {
                (*menu).timeRelatedArr[(*menu).timeRelatedArrSize as usize] = deltaTimeAsFrames;
                (*menu).timeRelatedArrSize += 1;
            }
            (*menu).lastFrameTime = time;
            (*menu).frameCountForRefreshRateCalc = 0;
        }
    }

    'switch: loop {
        match (*menu).gameState {
            STATE_STARTUP | STATE_PRE_INPUT => {
                if (*menu).gameState == STATE_STARTUP {
                    let startedUp = (*menu).BeginStartup();
                    if startedUp == ZUN_ERROR {
                        return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                    }
                }
                // STATE_PRE_INPUT
                (*menu).idleFrames += 1;
                if IS_PRESSED(TH_BUTTON_ANY) {
                    (*menu).idleFrames = 0;
                }
                if (*menu).idleFrames >= TITLE_SCREEN_DEMO_DELAY {
                    // 1.02g+: goto load_menu_rpy
                    MainMenu_StartDemo(menu);
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                if (*menu).WeirdSecondInputCheck() != 0 {
                    break 'switch;
                }
                (*menu).idleFrames = 0;
                // fallthrough to STATE_MAIN_MENU
                (*menu).DrawStartMenu();
                if IS_PRESSED(TH_BUTTON_ANY) {
                    (*menu).idleFrames = 0;
                }
                (*menu).idleFrames += 1;
                if (*menu).idleFrames >= TITLE_SCREEN_DEMO_DELAY {
                    MainMenu_StartDemo(menu);
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            STATE_MAIN_MENU => {
                (*menu).DrawStartMenu();
                if IS_PRESSED(TH_BUTTON_ANY) {
                    (*menu).idleFrames = 0;
                }
                (*menu).idleFrames += 1;
                if (*menu).idleFrames >= TITLE_SCREEN_DEMO_DELAY {
                    MainMenu_StartDemo(menu);
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            STATE_REPLAY_LOAD | STATE_REPLAY_ANIM | STATE_REPLAY_UNLOAD | STATE_REPLAY_SELECT => {
                if (*menu).ReplayHandling() != 0 {
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            STATE_OPTIONS => {
                if (*menu).OnUpdateOptionsMenu() != 0 {
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            STATE_KEYCONFIG => {
                MoveCursor(menu, KEY_CONFIG_BUTTON_COUNT + 2);
                let mut vmList = (*menu).vm.as_mut_ptr().add(34);
                for i in 0..KEY_CONFIG_BUTTON_COUNT + 2 {
                    DrawMenuItem(
                        vmList,
                        i,
                        (*menu).cursor,
                        (*menu).selectedColor,
                        (*menu).unselectedColor,
                        MENU_KEY_CONFIG_HIGHLIGHT_OFFSET,
                    );
                    vmList = vmList.add(1);
                }
                let mappingPtr =
                    &mut (*menu).controlMapping as *mut ControllerMapping as *mut ControllerButton;
                for i in 0..KEY_CONFIG_BUTTON_COUNT {
                    if IS_INVALID_BUTTON(*mappingPtr.add(i as usize)) {
                        (*vmList).flags.isVisibleOverride = 0;
                        vmList = vmList.add(1);
                        continue;
                    }
                    (*vmList).flags.isVisibleOverride = 1;
                    DrawMenuItem(
                        vmList,
                        i,
                        (*menu).cursor,
                        (*menu).selectedColor,
                        (*menu).unselectedColor,
                        MENU_KEY_CONFIG_HIGHLIGHT_OFFSET,
                    );
                    vmList = vmList.add(1);
                }
                for i in 0..KEY_CONFIG_BUTTON_COUNT * 2 {
                    let mapping = *mappingPtr.add((i / 2) as usize);
                    if IS_INVALID_BUTTON(mapping) {
                        (*vmList).flags.isVisibleOverride = 0;
                        vmList = vmList.add(1);
                        continue;
                    }
                    (*vmList).flags.isVisibleOverride = 1;
                    if i % 2 == 0 {
                        (*g_AnmManager)
                            .SetSprite(vmList, mapping as i32 / 10 + ANM_SPRITE_TITLE01_START);
                    } else {
                        (*g_AnmManager)
                            .SetSprite(vmList, mapping as i32 % 10 + ANM_SPRITE_TITLE01_START);
                    }
                    (*vmList).baseSpriteId = (*vmList).spriteId;
                    DrawMenuItem(
                        vmList,
                        i / 2,
                        (*menu).cursor,
                        (*menu).selectedColor,
                        (*menu).unselectedColor,
                        (*menu).vm.len() as i32,
                    );
                    vmList = vmList.add(1);
                }

                if (*menu).stateTimer >= 32 {
                    static mut g_LastJoystickInput: ControllerButton = TH_BUTTON_DOWN as ControllerButton;

                    let controllerData = Controller::GetControllerState();
                    let mut idx: ControllerButton = 0;
                    while idx < 32 {
                        if (*controllerData.add(idx as usize) & 0x80) != 0 {
                            break;
                        }
                        idx += 1;
                    }
                    if idx < 32 && g_LastJoystickInput != idx {
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        match (*menu).cursor {
                            x if x == TH_BUTTON_SHOOT_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.shootButton, TRUE);
                                (*menu).controlMapping.shootButton = idx;
                            }
                            x if x == TH_BUTTON_BOMB_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.bombButton, FALSE);
                                (*menu).controlMapping.bombButton = idx;
                            }
                            x if x == TH_BUTTON_FOCUS_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.focusButton, TRUE);
                                (*menu).controlMapping.focusButton = idx;
                            }
                            x if x == TH_BUTTON_MENU_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.menuButton, FALSE);
                                (*menu).controlMapping.menuButton = idx;
                            }
                            x if x == TH_BUTTON_UP_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.upButton, FALSE);
                                (*menu).controlMapping.upButton = idx;
                            }
                            x if x == TH_BUTTON_DOWN_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.downButton, FALSE);
                                (*menu).controlMapping.downButton = idx;
                            }
                            x if x == TH_BUTTON_LEFT_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.leftButton, FALSE);
                                (*menu).controlMapping.leftButton = idx;
                            }
                            x if x == TH_BUTTON_RIGHT_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.rightButton, FALSE);
                                (*menu).controlMapping.rightButton = idx;
                            }
                            x if x == TH_BUTTON_SKIP_IDX => {
                                SwapMapping(menu, idx, (*menu).controlMapping.skipButton, FALSE);
                                (*menu).controlMapping.skipButton = idx;
                            }
                            _ => {}
                        }
                    }
                    g_LastJoystickInput = idx;

                    if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                        match (*menu).cursor {
                            x if x == KEY_CONFIG_BUTTON_COUNT => {
                                let mappingData = ControllerMapping {
                                    shootButton: 0,
                                    bombButton: 1,
                                    focusButton: 0,
                                    menuButton: INVALID_BUTTON,
                                    upButton: INVALID_BUTTON,
                                    downButton: INVALID_BUTTON,
                                    leftButton: INVALID_BUTTON,
                                    rightButton: INVALID_BUTTON,
                                    skipButton: INVALID_BUTTON,
                                };
                                (*menu).controlMapping = mappingData;
                            }
                            x if x == KEY_CONFIG_BUTTON_COUNT + 1 => {
                                (*menu).gameState = STATE_OPTIONS;
                                (*menu).stateTimer = 0;
                                for i in 0..(*menu).vm.len() {
                                    (*menu).vm[i].pendingInterrupt = 3;
                                }
                                (*menu).cursor = OPTIONS_CURSOR_KEYCONFIG;
                                g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                                g_ControllerMapping = (*menu).controlMapping;
                                g_Supervisor.cfg.controllerMapping = (*menu).controlMapping;
                            }
                            _ => {}
                        }
                    }
                }
                break 'switch;
            }
            STATE_DIFFICULTY_LOAD => {
                if (*menu).stateTimer == 60 {
                    if LoadDiffCharSelect(menu) != ZUN_SUCCESS {
                        g_GameErrorContext.Log(TH_ERR_MAINMENU_LOAD_SELECT_SCREEN_FAILED);
                        g_Supervisor.curState = SUPERVISOR_STATE_EXITSUCCESS;
                        return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                    }
                    (*menu).gameState = STATE_DIFFICULTY_SELECT;
                    (*menu).minimumOpacity = 0;
                    (*menu).framesInactive = (*menu).framesActive;
                    (*menu).framesActive = 0;
                    if g_GameManager.difficulty < EXTRA as i32 {
                        for i in 0..(*menu).vm.len() {
                            (*menu).vm[i].pendingInterrupt = 6;
                        }
                        (*menu).cursor = g_Supervisor.cfg.defaultDifficulty as i32;
                    } else {
                        for i in 0..(*menu).vm.len() {
                            (*menu).vm[i].pendingInterrupt = 18;
                        }
                        (*menu).cursor = 0;
                    }
                }
                break 'switch;
            }
            STATE_CHARACTER_LOAD => {
                if (*menu).stateTimer == 36 {
                    (*menu).gameState = STATE_STARTUP;
                    (*menu).stateTimer = 0;
                }
                break 'switch;
            }
            STATE_DIFFICULTY_SELECT => {
                let mut vmList =
                    (*menu).vm.as_mut_ptr().add(MENU_VMS_DIFFICULTY_SELECT as usize);
                if g_GameManager.difficulty < EXTRA as i32 {
                    MoveCursor(menu, 4);
                    for i in 0..4 {
                        if i != (*menu).cursor {
                            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                                (*vmList).color = 0x60000000;
                            } else {
                                (*vmList).color = 0x60ffffff;
                            }
                            (*vmList).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                            (*vmList).colorInterpDuration = 0;
                        } else {
                            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                                (*vmList).color = COLOR_BLACK;
                            } else {
                                (*vmList).color = COLOR_WHITE;
                            }
                            (*vmList).offset = D3DXVECTOR3::new(-6.0, -6.0, 0.0);
                        }
                        vmList = vmList.add(1);
                    }
                    (*vmList).flags.isVisibleOverride = 0;
                } else {
                    for _i in 0..4 {
                        (*vmList).flags.isVisibleOverride = 0;
                        vmList = vmList.add(1);
                    }
                    for _i in 4..5 {
                        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                            (*vmList).color = COLOR_BLACK;
                        } else {
                            (*vmList).color = COLOR_WHITE;
                        }
                        (*vmList).offset = D3DXVECTOR3::new(-6.0, -6.0, 0.0);
                        vmList = vmList.add(1);
                    }
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    (*menu).gameState = STATE_CHARACTER_LOAD;
                    (*menu).stateTimer = 0;
                    for i in 0..(*menu).vm.len() {
                        (*menu).vm[i].pendingInterrupt = 4;
                    }
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    if g_GameManager.difficulty < EXTRA as i32 {
                        g_Supervisor.cfg.defaultDifficulty = (*menu).cursor as u8;
                        if g_GameManager.isInPracticeMode == 0 {
                            (*menu).cursor = TITLE_CURSOR_START;
                        } else {
                            (*menu).cursor = TITLE_CURSOR_PRACTICE_START;
                        }
                    } else {
                        (*menu).cursor = TITLE_CURSOR_EXTRA_START;
                    }
                    break 'switch;
                } else if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                    (*menu).gameState = STATE_CHARACTER_SELECT;
                    (*menu).stateTimer = 0;
                    for i in 0..(*menu).vm.len() {
                        (*menu).vm[i].pendingInterrupt = 7;
                    }
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    if g_GameManager.difficulty < EXTRA as i32 {
                        let idx = MENU_VMS_DIFFICULTY_SELECT + (*menu).cursor;
                        (*menu).vm[idx as usize].pendingInterrupt = 8;
                        g_GameManager.difficulty = (*menu).cursor;
                        (*menu).cursor = g_GameManager.character as i32;
                    } else {
                        let idx = MENU_VMS_DIFFICULTY_SELECT + EXTRA as i32;
                        (*menu).vm[idx as usize].pendingInterrupt = 8;
                        g_GameManager.difficulty = EXTRA as i32;
                        if g_GameManager
                            .HasExtraUnlocked(g_GameManager.character as i32, SHOT_TYPE_A)
                            != 0
                            || g_GameManager
                                .HasExtraUnlocked(g_GameManager.character as i32, SHOT_TYPE_B)
                                != 0
                        {
                            (*menu).cursor = g_GameManager.character as i32;
                        } else {
                            (*menu).cursor = 1 - g_GameManager.character as i32;
                        }
                    }
                    g_Supervisor.cfg.defaultDifficulty = g_GameManager.difficulty as u8;
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                    for i in 0..CHARACTER_COUNT {
                        if i != (*menu).cursor {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    break 'switch;
                }
                break 'switch;
            }
            STATE_CHARACTER_SELECT => {
                if (*menu).stateTimer < 30 {
                    break 'switch;
                }
                let mut skip_to_here = false;
                if WAS_PRESSED_REPEATING(TH_BUTTON_LEFT) {
                    (*menu).cursor += 1;
                    if (*menu).cursor >= CHARACTER_COUNT {
                        (*menu).cursor -= CHARACTER_COUNT;
                    }
                    if g_GameManager.difficulty == EXTRA as i32
                        && g_GameManager.HasExtraUnlocked((*menu).cursor, SHOT_TYPE_A) == 0
                        && g_GameManager.HasExtraUnlocked((*menu).cursor, SHOT_TYPE_B) == 0
                    {
                        (*menu).cursor -= 1;
                        if (*menu).cursor < 0 {
                            (*menu).cursor += CHARACTER_COUNT;
                        }
                        skip_to_here = true;
                    } else {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        let mut vmList =
                            (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                        for i in 0..CHARACTER_COUNT {
                            let p = if i == (*menu).cursor { 9 } else { 12 };
                            (*vmList).pendingInterrupt = p;
                            (*vmList.add(1)).pendingInterrupt = p;
                            vmList = vmList.add(2);
                        }
                    }
                }
                if !skip_to_here && WAS_PRESSED_REPEATING(TH_BUTTON_RIGHT) {
                    (*menu).cursor -= 1;
                    if (*menu).cursor < 0 {
                        (*menu).cursor += CHARACTER_COUNT;
                    }
                    if g_GameManager.difficulty == EXTRA as i32
                        && g_GameManager.HasExtraUnlocked((*menu).cursor, SHOT_TYPE_A) == 0
                        && g_GameManager.HasExtraUnlocked((*menu).cursor, SHOT_TYPE_B) == 0
                    {
                        (*menu).cursor += 1;
                        if (*menu).cursor >= CHARACTER_COUNT {
                            (*menu).cursor -= CHARACTER_COUNT;
                        }
                        skip_to_here = true;
                    } else {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        let mut vmList =
                            (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                        for i in 0..CHARACTER_COUNT {
                            let p = if i == (*menu).cursor { 10 } else { 11 };
                            (*vmList).pendingInterrupt = p;
                            (*vmList.add(1)).pendingInterrupt = p;
                            vmList = vmList.add(2);
                        }
                    }
                }
                // here:
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    (*menu).gameState = STATE_DIFFICULTY_SELECT;
                    (*menu).stateTimer = 0;
                    if g_GameManager.difficulty < EXTRA as i32 {
                        for i in 0..(*menu).vm.len() {
                            (*menu).vm[i].pendingInterrupt = 6;
                        }
                        (*menu).cursor = g_Supervisor.cfg.defaultDifficulty as i32;
                    } else {
                        for i in 0..(*menu).vm.len() {
                            (*menu).vm[i].pendingInterrupt = 18;
                        }
                        (*menu).cursor = 0;
                    }
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    break 'switch;
                }
                if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                    (*menu).gameState = STATE_SHOT_SELECT;
                    (*menu).stateTimer = 0;
                    for i in 0..(*menu).vm.len() {
                        (*menu).vm[i].pendingInterrupt = 13;
                    }
                    let idx = g_GameManager.difficulty + MENU_VMS_DIFFICULTY_SELECT;
                    (*menu).vm[idx as usize].pendingInterrupt = 0;
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                    for i in 0..CHARACTER_COUNT {
                        if i != (*menu).cursor {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_SHOTTYPE_SELECT as usize);
                    for i in 0..SHOTTYPES_PER_CHARACTER {
                        if i != (*menu).cursor {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    g_GameManager.character = (*menu).cursor as u8;
                    if g_GameManager.difficulty < EXTRA as i32 {
                        (*menu).cursor = g_GameManager.shotType as i32;
                    } else {
                        if g_GameManager
                            .HasExtraUnlocked(
                                g_GameManager.character as i32,
                                g_GameManager.shotType as i32,
                            )
                            != 0
                        {
                            (*menu).cursor = g_GameManager.shotType as i32;
                        } else {
                            (*menu).cursor = 1 - g_GameManager.shotType as i32;
                        }
                    }
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                }
                break 'switch;
            }
            STATE_SHOT_SELECT => {
                MoveCursor(menu, SHOTTYPES_PER_CHARACTER);
                if g_GameManager.difficulty == EXTRA as i32
                    && g_GameManager
                        .HasExtraUnlocked(g_GameManager.character as i32, (*menu).cursor)
                        == 0
                {
                    (*menu).cursor = 1 - (*menu).cursor;
                }
                let mut vmList = (*menu).vm.as_mut_ptr().add(MENU_VMS_SHOTTYPE_SELECT as usize);
                for _i in 0..SHOTTYPES_PER_CHARACTER {
                    (*vmList.add(1)).flags.colorOp = AnmColorOp_Add as u32;
                    vmList = vmList.add(2);
                }
                let mut vmList = (*menu).vm.as_mut_ptr().add(
                    (MENU_VMS_SHOTTYPE_SELECT
                        + g_GameManager.character as i32 * SHOTTYPES_PER_CHARACTER)
                        as usize,
                );
                for i in 0..SHOTTYPES_PER_CHARACTER {
                    (*vmList).flags.colorOp = AnmColorOp_Add as u32;
                    (*vmList).flags.isVisible = 1;
                    if i != (*menu).cursor {
                        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                            (*vmList).color = 0xa0000000;
                        } else {
                            (*vmList).color = 0xa0d0d0d0;
                        }
                        (*vmList).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                    } else {
                        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                            (*vmList).color = 0xff202020;
                        } else {
                            (*vmList).color = COLOR_WHITE;
                        }
                        (*vmList).offset = D3DXVECTOR3::new(-6.0, -6.0, 0.0);
                    }
                    vmList = vmList.add(1);
                }
                if (*menu).stateTimer < 30 {
                    break 'switch;
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    (*menu).gameState = STATE_CHARACTER_SELECT;
                    (*menu).stateTimer = 0;
                    for i in 0..(*menu).vm.len() {
                        (*menu).vm[i].pendingInterrupt = 7;
                    }
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_SHOTTYPE_SELECT as usize);
                    for i in 0..SHOTTYPES_PER_CHARACTER {
                        if i != g_GameManager.character as i32 {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    let idx = MENU_VMS_DIFFICULTY_SELECT + g_GameManager.difficulty;
                    (*menu).vm[idx as usize].pendingInterrupt = 0;
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    g_GameManager.shotType = (*menu).cursor as u8;
                    (*menu).cursor = g_GameManager.character as i32;
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                    for i in 0..CHARACTER_COUNT {
                        if i != (*menu).cursor {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    break 'switch;
                } else if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                    g_GameManager.shotType = (*menu).cursor as u8;
                    if g_GameManager.isInPracticeMode == 0 {
                        if g_GameManager.difficulty < EXTRA as i32 {
                            g_GameManager.currentStage = STAGE_INDEX(Stage1);
                        } else {
                            g_GameManager.currentStage = STAGE_INDEX(ExtraStage);
                        }
                        // something:
                        return MainMenu_StartGame(menu);
                    }
                    (*menu).gameState = STATE_PRACTICE_LVL_SELECT;
                    (*menu).stateTimer = 0;
                    for i in 0..(*menu).vm.len() {
                        (*menu).vm[i].pendingInterrupt = 19;
                    }
                    let idx = MENU_VMS_DIFFICULTY_SELECT + g_GameManager.difficulty;
                    (*menu).vm[idx as usize].pendingInterrupt = 0;
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                    for i in 0..CHARACTER_COUNT {
                        if i != g_GameManager.character as i32 {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_SHOTTYPE_SELECT as usize);
                    for i in 0..SHOTTYPES_PER_CHARACTER {
                        if i != g_GameManager.character as i32 {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    (*menu).cursor = g_GameManager.menuCursorBackup as i32;
                    let shottype = CURRENT_SHOTTYPE();
                    let mut stagesCleared = (g_GameManager.clrd[shottype as usize].stagesCleared
                        [g_GameManager.difficulty as usize]
                        as i32)
                        .min(6);
                    if g_GameManager.difficulty == EASY as i32 && stagesCleared == 6 {
                        stagesCleared = 5;
                    }
                    if (*menu).cursor >= stagesCleared {
                        (*menu).cursor = 0;
                    }
                }
                break 'switch;
            }
            STATE_PRACTICE_LVL_SELECT => {
                let shottype = CURRENT_SHOTTYPE();
                let mut chosenStage = (g_GameManager.clrd[shottype as usize].stagesCleared
                    [g_GameManager.difficulty as usize]
                    as i32)
                    .min(6);
                if g_GameManager.difficulty == EASY as i32 && chosenStage == 6 {
                    chosenStage = 5;
                }
                MoveCursor(menu, chosenStage);
                if (*menu).stateTimer < 30 {
                    break 'switch;
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    (*menu).gameState = STATE_SHOT_SELECT;
                    (*menu).stateTimer = 0;
                    for i in 0..(*menu).vm.len() {
                        (*menu).vm[i].pendingInterrupt = 13;
                    }
                    let idx = MENU_VMS_DIFFICULTY_SELECT + g_GameManager.difficulty;
                    (*menu).vm[idx as usize].pendingInterrupt = 0;
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_CHARACTER_SELECT as usize);
                    for i in 0..CHARACTER_COUNT {
                        if i != g_GameManager.character as i32 {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    let mut vmList =
                        (*menu).vm.as_mut_ptr().add(MENU_VMS_SHOTTYPE_SELECT as usize);
                    for i in 0..SHOTTYPES_PER_CHARACTER {
                        if i != g_GameManager.character as i32 {
                            (*vmList).pendingInterrupt = 0;
                            (*vmList.add(1)).pendingInterrupt = 0;
                        }
                        vmList = vmList.add(2);
                    }
                    (*menu).cursor = g_GameManager.shotType as i32;
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    break 'switch;
                } else if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                    g_GameManager.currentStage = (*menu).cursor;
                    g_GameManager.menuCursorBackup = (*menu).cursor as u32;
                    // goto something:
                    return MainMenu_StartGame(menu);
                }
                break 'switch;
            }
            STATE_QUIT => {
                if (*menu).stateTimer >= 60 {
                    g_Supervisor.curState = SUPERVISOR_STATE_EXITSUCCESS;
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            STATE_SCORE => {
                if (*menu).stateTimer >= 60 {
                    g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN;
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            STATE_MUSIC_ROOM => {
                if (*menu).stateTimer >= 60 {
                    g_Supervisor.curState = SUPERVISOR_STATE_MUSICROOM;
                    return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
                }
                break 'switch;
            }
            _ => break 'switch,
        }
    }

    (*menu).stateTimer += 1;
    for i in 0..(*menu).vm.len() {
        let vm = (*menu).vm.as_mut_ptr().add(i);
        if (*g_AnmManager).ShouldDraw(vm) != 0 {
            (*g_AnmManager).RunAnm(vm);
        }
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe fn MainMenu_StartDemo(menu: *mut MainMenu) {
    let _ = menu;
    g_GameManager.isInReplay = TRUE;
    g_GameManager.demoMode = 1;
    g_GameManager.demoFrames = 0;
    g_Supervisor.framerateMultiplier = 1.0;
    copy_cstr(
        g_GameManager.replayPath.as_mut_ptr() as *mut u8,
        b"data/demo/demo00.rpy",
    );
    g_GameManager.currentStage = STAGE_INDEX(Stage4);
    g_GameManager.difficulty = LUNATIC as i32;
    g_Supervisor.curState = SUPERVISOR_STATE_GAMEMANAGER;
}

/// Shared `something:` target from STATE_SHOT_SELECT / STATE_PRACTICE_LVL_SELECT.
unsafe fn MainMenu_StartGame(menu: *mut MainMenu) -> ChainCallbackResult {
    let mut local_48: f32;
    g_GameManager.livesRemaining = g_Supervisor.cfg.lifeCount as i8;
    g_GameManager.bombsRemaining = g_Supervisor.cfg.bombCount as i8;
    if g_GameManager.difficulty == EXTRA as i32 || g_GameManager.isInPracticeMode != 0 {
        g_GameManager.livesRemaining = DEFAULT_LIFE_COUNT as i8;
        g_GameManager.bombsRemaining = DEFAULT_BOMB_COUNT as i8;
    }
    g_Supervisor.curState = SUPERVISOR_STATE_GAMEMANAGER;
    g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
    g_GameManager.isInReplay = FALSE;
    local_48 = 0.0;
    if (*menu).timeRelatedArrSize >= 2 {
        let mut i: i32 = 0;
        while i < (*menu).timeRelatedArrSize {
            local_48 = local_48 + (*menu).timeRelatedArr[i as usize];
            i += 1;
        }
        local_48 = local_48 / i as f32;
    } else {
        local_48 = 60.0;
    }

    let refreshRate: f32;
    if local_48 >= 155.0 {
        refreshRate = 60.0 / 160.0;
    } else if local_48 >= 135.0 {
        refreshRate = 60.0 / 150.0;
    } else if local_48 >= 110.0 {
        refreshRate = 60.0 / 120.0;
    } else if local_48 >= 95.0 {
        refreshRate = 60.0 / 100.0;
    } else if local_48 >= 87.5 {
        refreshRate = 60.0 / 90.0;
    } else if local_48 >= 82.5 {
        refreshRate = 60.0 / 85.0;
    } else if local_48 >= 77.5 {
        refreshRate = 60.0 / 80.0;
    } else if local_48 >= 73.5 {
        refreshRate = 60.0 / 75.0;
    } else if local_48 >= 68.0 {
        refreshRate = 60.0 / 70.0;
    } else {
        refreshRate = 1.0;
    }
    DebugPrint(&format!("Reflesh Rate = {}\n", 60.0 / refreshRate));
    g_Supervisor.framerateMultiplier = refreshRate;
    g_Supervisor.StopAudio();
    CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB
}

pub unsafe extern "C" fn MainMenu_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let menu = arg as *mut MainMenu;
    let mut window = FloatRect {
        left: 0.0,
        top: 0.0,
        right: GAME_WINDOW_WIDTH as f32,
        bottom: GAME_WINDOW_HEIGHT as f32,
    };
    if (*menu).gameState == STATE_STARTUP {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    (*g_AnmManager).ClearTexture();
    (*g_AnmManager).CopySurfaceToBackBuffer(0, 0, 0, 0, 0);
    if (*menu).framesActive != 0 {
        // This is confusing. framesActive/framesInactive appear to be unsigned,
        // due to how they get loaded. But this comparison is signed somehow.
        if (*menu).numFramesSinceActive < (*menu).framesActive as i32 {
            (*menu).numFramesSinceActive += 1;
        }
        let targetOpacity = COLOR_ALPHA((*menu).menuTextColor) as i32
            - COLOR_ALPHA((*menu).minimumOpacity) as i32;
        let alpha = (targetOpacity * (*menu).numFramesSinceActive) as u32
            / (*menu).framesActive
            + COLOR_ALPHA((*menu).minimumOpacity);
        crate::ScreenEffect::ScreenEffect_DrawRect(
            &mut window as *mut FloatRect,
            COLOR_SET_ALPHA((*menu).menuTextColor, alpha),
        );
    } else if (*menu).numFramesSinceActive != 0 {
        (*menu).numFramesSinceActive -= 1;
        let targetOpacity = COLOR_ALPHA((*menu).menuTextColor) as i32
            - COLOR_ALPHA((*menu).minimumOpacity) as i32;
        let alpha = (targetOpacity * (*menu).numFramesSinceActive) as u32
            / (*menu).framesInactive
            + COLOR_ALPHA((*menu).minimumOpacity);
        crate::ScreenEffect::ScreenEffect_DrawRect(
            &mut window as *mut FloatRect,
            COLOR_SET_ALPHA((*menu).menuTextColor, alpha),
        );
    }
    let mut vm = (*menu).vm.as_mut_ptr();
    for _i in 0..MENU_VMS_REPLAY + 2 {
        if (*g_AnmManager).ShouldDraw(vm) != 0 {
            let posBackup = (*vm).pos;
            (*vm).pos += (*vm).offset;
            (*g_AnmManager).Draw2DRotated(vm);
            (*vm).pos = posBackup;
        }
        vm = vm.add(1);
    }
    if matches!(
        (*menu).gameState,
        STATE_REPLAY_ANIM | STATE_REPLAY_UNLOAD | STATE_REPLAY_SELECT
    ) {
        (*menu).DrawReplayMenu();
    }
    // C++ switch falls through from the replay cases to `default:`.
    (*menu).ChoosePracticeLevel();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

// ---------------------------------------------------------------------------
// Cursor / drawing helpers
// ---------------------------------------------------------------------------

unsafe fn MoveCursor(menu: *mut MainMenu, menuLength: i32) -> i32 {
    if WAS_PRESSED_REPEATING(TH_BUTTON_UP) {
        (*menu).cursor -= 1;
        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        if (*menu).cursor < 0 {
            (*menu).cursor = menuLength - 1;
        }
        if (*menu).cursor >= menuLength {
            (*menu).cursor = 0;
        }
        return CURSOR_MOVE_UP;
    }

    if WAS_PRESSED_REPEATING(TH_BUTTON_DOWN) {
        (*menu).cursor += 1;
        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
        if (*menu).cursor < 0 {
            (*menu).cursor = menuLength - 1;
        }
        if (*menu).cursor >= menuLength {
            (*menu).cursor = 0;
        }
        return CURSOR_MOVE_DOWN;
    }

    CURSOR_DONT_MOVE
}

unsafe fn SwapMapping(
    menu: *mut MainMenu,
    btnPressed: ControllerButton,
    oldMapping: ControllerButton,
    unk: BOOL,
) {
    if unk == 0 && (*menu).controlMapping.shootButton == btnPressed {
        (*menu).controlMapping.shootButton = oldMapping;
    }
    if (*menu).controlMapping.bombButton == btnPressed {
        (*menu).controlMapping.bombButton = oldMapping;
    }
    if unk == 0 && (*menu).controlMapping.focusButton == btnPressed {
        (*menu).controlMapping.focusButton = oldMapping;
    }
    if (*menu).controlMapping.upButton == btnPressed {
        (*menu).controlMapping.upButton = oldMapping;
    }
    if (*menu).controlMapping.downButton == btnPressed {
        (*menu).controlMapping.downButton = oldMapping;
    }
    if (*menu).controlMapping.leftButton == btnPressed {
        (*menu).controlMapping.leftButton = oldMapping;
    }
    if (*menu).controlMapping.rightButton == btnPressed {
        (*menu).controlMapping.rightButton = oldMapping;
    }
    if (*menu).controlMapping.menuButton == btnPressed {
        (*menu).controlMapping.menuButton = oldMapping;
    }
    if (*menu).controlMapping.skipButton == btnPressed {
        (*menu).controlMapping.skipButton = oldMapping;
    }
}

unsafe fn DrawMenuItem(
    vm: *mut AnmVm,
    itemNumber: i32,
    cursor: i32,
    currentItemColor: D3DCOLOR,
    otherItemColor: D3DCOLOR,
    sprite: i32,
) {
    if itemNumber == cursor {
        if g_Supervisor.IsSoftwareTexturing() == 0 {
            (*vm).color = currentItemColor;
        } else {
            (*g_AnmManager).SetSprite(vm, (*vm).baseSpriteId as i32 + sprite);
            (*vm).color = COLOR_COMBINE_ALPHA(COLOR_WHITE, currentItemColor);
        }
        (*vm).offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
    } else {
        if g_Supervisor.IsSoftwareTexturing() == 0 {
            (*vm).color = otherItemColor;
        } else {
            (*g_AnmManager).SetSprite(vm, (*vm).baseSpriteId as i32);
            (*vm).color = COLOR_COMBINE_ALPHA(COLOR_WHITE, otherItemColor);
        }
        (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
    }
}

// ---------------------------------------------------------------------------
// MainMenu methods
// ---------------------------------------------------------------------------

impl MainMenu {
    pub unsafe fn BeginStartup(&mut self) -> ZunResult {
        if LoadTitleAnm(self as *mut MainMenu) != ZUN_SUCCESS {
            g_Supervisor.curState = SUPERVISOR_STATE_EXITSUCCESS;
            return ZUN_ERROR;
        }
        if g_Supervisor.startupTimeBeforeMenuMusic > 0 {
            let mut time = host::time_ms();
            while time.wrapping_sub(g_Supervisor.startupTimeBeforeMenuMusic) >= 0
                && time.wrapping_sub(g_Supervisor.startupTimeBeforeMenuMusic) < 3000
            {
                time = host::time_ms();
            }
            g_Supervisor.startupTimeBeforeMenuMusic = 0;
            g_Supervisor.PlayAudio("bgm/th06_01.mid");
        }
        for i in 0..self.vm.len() {
            self.vm[i].pendingInterrupt = 1;
            self.vm[i].flags.colorOp = AnmColorOp_Add as u32;
            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                self.vm[i].color = COLOR_BLACK;
            } else {
                self.vm[i].color = COLOR_WHITE;
            }
            self.vm[i].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        }
        self.gameState = STATE_PRE_INPUT;
        ZUN_SUCCESS
    }

    pub unsafe fn WeirdSecondInputCheck(&mut self) -> BOOL {
        if self.stateTimer < 30 {
            return TRUE;
        }

        if !WAS_PRESSED_REPEATING(
            TH_BUTTON_SELECTMENU | TH_BUTTON_BOMB | TH_BUTTON_MENU | TH_BUTTON_Q | TH_BUTTON_S,
        ) {
            return TRUE;
        }

        self.stateTimer = 0;
        self.gameState = STATE_MAIN_MENU;
        for i in 0..self.vm.len() {
            self.vm[i].pendingInterrupt = 2;
        }
        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
            self.vm[self.cursor as usize].color = COLOR_RED;
        } else {
            self.vm[self.cursor as usize].color = COLOR_PINK;
        }
        self.vm[self.cursor as usize].offset = D3DXVECTOR3::new(-6.0, -6.0, 0.0);

        self.minimumOpacity = 0;
        self.menuTextColor = COLOR_MENU_ACTIVE_BACKGROUND;
        self.numFramesSinceActive = 0;
        self.framesActive = 60;
        FALSE
    }

    pub unsafe fn DrawStartMenu(&mut self) -> ZunResult {
        let moveDir = MoveCursor(self as *mut MainMenu, 8);
        if self.cursor == TITLE_CURSOR_EXTRA_START
            && g_GameManager.HasExtraUnlocked(REIMU, SHOT_TYPE_A) == 0
            && g_GameManager.HasExtraUnlocked(REIMU, SHOT_TYPE_B) == 0
            && g_GameManager.HasExtraUnlocked(MARISA, SHOT_TYPE_A) == 0
            && g_GameManager.HasExtraUnlocked(MARISA, SHOT_TYPE_B) == 0
        {
            self.cursor += moveDir;
        }
        let mut vm = self.vm.as_mut_ptr();
        for i in 0..8 {
            DrawMenuItem(
                vm,
                i,
                self.cursor,
                COLOR_RED,
                COLOR_START_MENU_ITEM_INACTIVE,
                self.vm.len() as i32,
            );
            vm = vm.add(1);
        }
        if self.stateTimer >= 20 {
            if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                match self.cursor {
                    x if x == TITLE_CURSOR_START => {
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 4;
                        }
                        self.gameState = STATE_DIFFICULTY_LOAD;
                        g_GameManager.isInPracticeMode = 0;
                        if g_GameManager.difficulty >= EXTRA as i32 {
                            g_GameManager.difficulty = NORMAL as i32;
                        }
                        if g_Supervisor.cfg.defaultDifficulty >= EXTRA as u8 {
                            g_Supervisor.cfg.defaultDifficulty = NORMAL;
                        }
                        self.stateTimer = 0;
                        self.minimumOpacity = 0x40000000;
                        self.menuTextColor = COLOR_BLACK;
                        self.numFramesSinceActive = 0;
                        self.framesActive = 60;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }
                    x if x == TITLE_CURSOR_EXTRA_START => {
                        if g_GameManager.HasExtraUnlocked(REIMU, SHOT_TYPE_A) != 0
                            || g_GameManager.HasExtraUnlocked(REIMU, SHOT_TYPE_B) != 0
                            || g_GameManager.HasExtraUnlocked(MARISA, SHOT_TYPE_A) != 0
                            || g_GameManager.HasExtraUnlocked(MARISA, SHOT_TYPE_B) != 0
                        {
                            for i in 0..self.vm.len() {
                                self.vm[i].pendingInterrupt = 4;
                            }
                            self.gameState = STATE_DIFFICULTY_LOAD;
                            g_GameManager.isInPracticeMode = 0;
                            g_GameManager.difficulty = EXTRA as i32;
                            self.stateTimer = 0;
                            self.minimumOpacity = 0x40000000;
                            self.menuTextColor = COLOR_BLACK;
                            self.numFramesSinceActive = 0;
                            self.framesActive = 60;
                            g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        } else {
                            g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                        }
                    }
                    x if x == TITLE_CURSOR_PRACTICE_START => {
                        g_GameManager.isInPracticeMode = 1;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 4;
                        }
                        self.gameState = STATE_DIFFICULTY_LOAD;
                        if g_GameManager.difficulty >= EXTRA as i32 {
                            g_GameManager.difficulty = NORMAL as i32;
                        }
                        if g_Supervisor.cfg.defaultDifficulty >= EXTRA as u8 {
                            g_Supervisor.cfg.defaultDifficulty = NORMAL;
                        }
                        self.stateTimer = 0;
                        self.minimumOpacity = 0x40000000;
                        self.menuTextColor = COLOR_BLACK;
                        self.numFramesSinceActive = 0;
                        self.framesActive = 60;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }
                    x if x == TITLE_CURSOR_REPLAY => {
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 4;
                        }
                        self.gameState = STATE_REPLAY_LOAD;
                        g_GameManager.isInPracticeMode = 0;
                        self.stateTimer = 0;
                        self.minimumOpacity = 0x40000000;
                        self.menuTextColor = COLOR_BLACK;
                        self.numFramesSinceActive = 0;
                        self.framesActive = 60;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }
                    x if x == TITLE_CURSOR_SCORE => {
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 4;
                        }
                        self.gameState = STATE_SCORE;
                        self.stateTimer = 0;
                        self.minimumOpacity = 0x40000000;
                        self.menuTextColor = COLOR_BLACK;
                        self.numFramesSinceActive = 0;
                        self.framesActive = 60;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }
                    x if x == TITLE_CURSOR_MUSIC_ROOM => {
                        self.gameState = STATE_MUSIC_ROOM;
                        self.stateTimer = 0;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 4;
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }
                    x if x == TITLE_CURSOR_OPTION => {
                        self.gameState = STATE_OPTIONS;
                        self.stateTimer = 0;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 3;
                        }
                        self.cursor = OPTIONS_CURSOR_LIFECOUNT;
                        self.colorMode16bit = g_Supervisor.cfg.colorMode16bit;
                        self.windowed = g_Supervisor.cfg.windowed;
                        self.frameskipConfig = g_Supervisor.cfg.frameskipConfig;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                    }
                    x if x == TITLE_CURSOR_QUIT => {
                        self.gameState = STATE_QUIT;
                        self.stateTimer = 0;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 4;
                        }
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    }
                    _ => {}
                }
            }
            if WAS_PRESSED(TH_BUTTON_Q) {
                self.gameState = STATE_QUIT;
                self.stateTimer = 0;
                for i in 0..self.vm.len() {
                    self.vm[i].pendingInterrupt = 4;
                }
                g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
            }
            if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                self.cursor = TITLE_CURSOR_QUIT;
                g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
            }
        }
        ZUN_SUCCESS
    }

    pub unsafe fn ReplayHandling(&mut self) -> BOOL {
        match self.gameState {
            STATE_REPLAY_LOAD => {
                if self.stateTimer == 60 {
                    if LoadReplayMenu(self as *mut MainMenu) != ZUN_SUCCESS {
                        g_GameErrorContext.Log(TH_ERR_MAINMENU_LOAD_SELECT_SCREEN_FAILED);
                        g_Supervisor.curState = SUPERVISOR_STATE_EXITSUCCESS;
                        return FALSE;
                    } else {
                        let mut replayFileIdx: u32 = 0;
                        for i in 0..REPLAYS_PER_PAGE {
                            let replayFilePath = format!("./replay/th6_{:02}.rpy", i + 1);
                            let replayData = FileSystem::OpenPath(&replayFilePath, EXTERNAL_FILE)
                                as *mut ReplayData;
                            if replayData.is_null() {
                                continue;
                            }
                            if ValidateReplayData(replayData, g_ReadFileSize) == ZUN_SUCCESS {
                                core::ptr::copy_nonoverlapping(
                                    replayData,
                                    self.replayFileData
                                        .as_mut_ptr()
                                        .add(replayFileIdx as usize),
                                    1,
                                );
                                write_cstr(
                                    &mut self.replayFilePaths[replayFileIdx as usize],
                                    &replayFilePath,
                                );
                                write_cstr(
                                    &mut self.replayNames[replayFileIdx as usize],
                                    &format!("No.{:02}", i + 1),
                                );
                                replayFileIdx += 1;
                            }
                            ZUN_FREE(replayData as *mut u8);
                        }
                        // TODO(port): Win32 _mkdir/_chdir/FindFirstFile/FindNextFile are not
                        // available through host.rs. User replays (th6_ud????.rpy) are not
                        // enumerated yet; only the 15 numbered replays are loaded above.
                        self.replayFilesNum = replayFileIdx as i32;
                        self.minimumOpacity = 0;
                        self.framesInactive = self.framesActive;
                        self.framesActive = 0;
                        self.gameState = STATE_REPLAY_ANIM;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 15;
                        }
                        self.cursor = 0;
                    }
                }
            }
            STATE_REPLAY_UNLOAD => {
                if self.stateTimer == 36 {
                    self.gameState = STATE_STARTUP;
                    self.stateTimer = 0;
                }
            }
            STATE_REPLAY_ANIM => {
                if self.stateTimer < 40 {
                    return FALSE;
                }
                if self.replayFilesNum != 0 {
                    MoveCursor(self as *mut MainMenu, self.replayFilesNum);
                    self.chosenReplay = self.cursor;
                    if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                        self.gameState = STATE_REPLAY_SELECT;
                        let mut anmVm = self
                            .vm
                            .as_mut_ptr()
                            .add((MENU_VMS_REPLAY + 1) as usize);
                        for _i in 0..25 {
                            (*anmVm).pendingInterrupt = 17;
                            anmVm = anmVm.add(1);
                        }
                        let anmVm = self.vm.as_mut_ptr().add(
                            (MENU_VMS_REPLAY + 3 + self.chosenReplay) as usize,
                        );
                        (*anmVm).pendingInterrupt = 16;
                        self.stateTimer = 0;
                        self.cursor = 0;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);
                        self.currentReplay = FileSystem::OpenPath(
                            cstr_u8(&self.replayFilePaths[self.chosenReplay as usize]),
                            EXTERNAL_FILE,
                        ) as *mut ReplayData;
                        ValidateReplayData(self.currentReplay, g_ReadFileSize);
                        for i in 0..STAGE_COUNT {
                            let off = (*self.currentReplay).stageReplayData[i as usize];
                            if !off.is_null() {
                                let base = self.currentReplay as usize;
                                (*self.currentReplay).stageReplayData[i as usize] =
                                    (base + off as usize) as *mut ReplayStageData;
                            }
                        }

                        while self.replayFileData[self.chosenReplay as usize].stageReplayData
                            [self.cursor as usize]
                            .is_null()
                        {
                            self.cursor += 1;
                            if self.cursor >= STAGE_COUNT {
                                return FALSE;
                            }
                        }
                    }
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    self.gameState = STATE_REPLAY_UNLOAD;
                    self.stateTimer = 0;
                    for i in 0..self.vm.len() {
                        self.vm[i].pendingInterrupt = 4;
                    }
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    self.cursor = TITLE_CURSOR_START;
                }
            }
            STATE_REPLAY_SELECT => {
                if self.stateTimer < 40 {
                    return FALSE;
                }
                let moveDir = MoveCursor(self as *mut MainMenu, STAGE_COUNT);
                if moveDir < 0 {
                    while self.replayFileData[self.chosenReplay as usize].stageReplayData
                        [self.cursor as usize]
                        .is_null()
                    {
                        self.cursor -= 1;
                        if self.cursor < 0 {
                            self.cursor = STAGE_COUNT - 1;
                        }
                    }
                } else if moveDir > 0 {
                    while self.replayFileData[self.chosenReplay as usize].stageReplayData
                        [self.cursor as usize]
                        .is_null()
                    {
                        self.cursor += 1;
                        if self.cursor >= STAGE_COUNT {
                            self.cursor = 0;
                        }
                    }
                }
                let cur = self.currentReplay.add(self.cursor as usize);
                let stageDataNonNull =
                    !core::ptr::addr_of!((*cur).stageReplayData).is_null();
                if WAS_PRESSED(TH_BUTTON_SELECTMENU) && stageDataNonNull {
                    let cr = self.currentReplay;
                    g_GameManager.isInReplay = TRUE;
                    g_Supervisor.framerateMultiplier = 1.0;
                    let path = cstr_u8(&self.replayFilePaths[self.chosenReplay as usize]);
                    copy_cstr(
                        g_GameManager.replayPath.as_mut_ptr() as *mut u8,
                        path.as_bytes(),
                    );
                    g_GameManager.difficulty = (*cr).difficulty as i32;
                    g_GameManager.character =
                        (*cr).shottypeId / SHOTTYPES_PER_CHARACTER as u8;
                    g_GameManager.shotType =
                        (*cr).shottypeId % SHOTTYPES_PER_CHARACTER as u8;
                    let mut i = 0;
                    while (*cr).stageReplayData[i as usize].is_null() {
                        i += 1;
                    }
                    let stage = (*cr).stageReplayData[i as usize];
                    g_GameManager.livesRemaining = (*stage).livesRemaining;
                    g_GameManager.bombsRemaining = (*stage).bombsRemaining;
                    ZUN_FREE(cr as *mut u8);
                    self.currentReplay = core::ptr::null_mut();
                    g_GameManager.currentStage = self.cursor;
                    g_Supervisor.curState = SUPERVISOR_STATE_GAMEMANAGER;
                    return TRUE;
                }
                if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
                    ZUN_FREE(self.currentReplay as *mut u8);
                    self.currentReplay = core::ptr::null_mut();
                    self.gameState = STATE_REPLAY_ANIM;
                    self.stateTimer = 0;
                    for i in 0..self.vm.len() {
                        self.vm[i].pendingInterrupt = 4;
                    }
                    g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                    self.gameState = STATE_REPLAY_ANIM;
                    for i in 0..self.vm.len() {
                        self.vm[i].pendingInterrupt = 15;
                    }
                    self.cursor = self.chosenReplay;
                }
            }
            _ => {}
        }
        FALSE
    }

    pub unsafe fn DrawReplayMenu(&mut self) -> ZunResult {
        const g_StageList: [&str; 7] = [
            "Stage1", "Stage2", "Stage3", "Stage4", "Stage5", "Stage6", "Extra ",
        ];
        const g_ShortCharacterList: [&str; 4] = ["ReimuA ", "ReimuB ", "MarisaA", "MarisaB"];
        const g_DifficultyList: [&str; 5] = ["Easy   ", "Normal ", "Hard   ", "Lunatic", "Extra  "];

        let mut vm = self.vm.as_mut_ptr().add((MENU_VMS_REPLAY + 2) as usize);
        g_AsciiManager.AddString(&(*vm).pos, "No.   Name      Date     Player   Rank");

        let mut i = self.chosenReplay - self.chosenReplay % REPLAYS_PER_PAGE;
        let replayAmount = i;
        while i < replayAmount + REPLAYS_PER_PAGE {
            if i >= self.replayFilesNum {
                break;
            }
            vm = vm.add(1);
            if g_Supervisor.IsSoftwareTexturing() == 0 {
                if i == self.chosenReplay {
                    g_AsciiManager.color = COLOR_LIGHT_RED;
                } else {
                    g_AsciiManager.color = COLOR_GREY;
                }
            } else {
                let isSelected = (i == self.chosenReplay) as BOOL;
                g_AsciiManager.SetIsSelected(isSelected);
                if i == self.chosenReplay {
                    g_AsciiManager.color = COLOR_WHITE;
                } else {
                    g_AsciiManager.color = COLOR_GREY;
                }
            }

            let rd = &self.replayFileData[i as usize];
            let name = cstr_ptr_to_string(rd.name.as_ptr() as *const u8);
            let date = cstr_ptr_to_string(rd.date.as_ptr() as *const u8);
            let text = format!(
                "{} {:>8}  {:>8} {:>7}  {:>7}",
                cstr_u8(&self.replayNames[i as usize]),
                name,
                date,
                g_ShortCharacterList[rd.shottypeId as usize],
                g_DifficultyList[rd.difficulty as usize]
            );
            g_AsciiManager.AddString(&(*vm).pos, &text);
            i += 1;
        }
        if self.gameState == STATE_REPLAY_SELECT && !self.currentReplay.is_null() {
            g_AsciiManager.color = COLOR_WHITE;
            g_AsciiManager.SetIsSelected(FALSE);

            let vm = self.vm.as_mut_ptr().add((MENU_VMS_REPLAY + 1) as usize);
            let text = format!(
                "       {:2.3}%",
                (*self.currentReplay).slowdownRate
            );
            g_AsciiManager.AddString(&(*vm).pos, &text);

            let mut vm = self.vm.as_mut_ptr().add((MENU_VMS_REPLAY + 18) as usize);
            g_AsciiManager.AddString(&(*vm).pos, "Stage  LastScore");

            for i in 0..7 {
                vm = vm.add(1);
                if g_Supervisor.IsSoftwareTexturing() == 0 {
                    if i == self.cursor {
                        g_AsciiManager.color = COLOR_LIGHT_RED;
                    } else {
                        g_AsciiManager.color = COLOR_GREY;
                    }
                } else {
                    let isSelected = (i == self.cursor) as BOOL;
                    g_AsciiManager.SetIsSelected(isSelected);
                    if i == self.cursor {
                        g_AsciiManager.color = COLOR_WHITE;
                    } else {
                        g_AsciiManager.color = COLOR_GREY;
                    }
                }
                let stage = (*self.currentReplay).stageReplayData[i as usize];
                if !stage.is_null() {
                    let text = format!("{} {:>9}", g_StageList[i as usize], (*stage).score);
                    g_AsciiManager.AddString(&(*vm).pos, &text);
                } else {
                    let text = format!("{} ---------", g_StageList[i as usize]);
                    g_AsciiManager.AddString(&(*vm).pos, &text);
                }
            }
        }
        g_AsciiManager.color = COLOR_WHITE;
        g_AsciiManager.SetIsSelected(FALSE);
        ZUN_SUCCESS
    }

    pub unsafe fn ColorMenuItem(
        &mut self,
        vm: *mut AnmVm,
        item: i32,
        subItem: i32,
        subItemSelected: i32,
    ) {
        if subItem != subItemSelected {
            if g_Supervisor.IsSoftwareTexturing() == 0 {
                (*vm).color = COLOR_MENU_ITEM_DEFAULT;
            } else {
                (*g_AnmManager).SetSprite(vm, (*vm).baseSpriteId as i32);
            }
            (*vm).scaleX = 1.0;
            (*vm).scaleY = 1.0;
            (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        } else {
            if g_Supervisor.IsSoftwareTexturing() == 0 {
                (*vm).color = COLOR_MENU_ITEM_HIGHLIGHT;
            } else if (*vm).baseSpriteId < ANM_OFFSET_TITLE04 as i16 {
                (*g_AnmManager).SetSprite(
                    vm,
                    (*vm).baseSpriteId as i32 + (ANM_OFFSET_TITLE01S - ANM_OFFSET_TITLE01),
                );
            } else {
                (*g_AnmManager).SetSprite(
                    vm,
                    (*vm).baseSpriteId as i32 + (ANM_OFFSET_TITLE04S - ANM_OFFSET_TITLE04),
                );
            }
            (*vm).offset = D3DXVECTOR3::new(-2.0, -2.0, 0.0);
        }

        if item != self.cursor {
            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                (*vm).color = COLOR_SET_ALPHA((*vm).color, 0x80);
            } else {
                (*vm).color = COLOR_SET_ALPHA((*vm).color, 0x80);
            }
            (*vm).offset += D3DXVECTOR3::new(0.0, 0.0, 0.0);
        } else {
            if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
                (*vm).color = COLOR_SET_ALPHA((*vm).color, 0xff);
            } else {
                (*vm).color = COLOR_SET_ALPHA((*vm).color, 0xff);
            }
            (*vm).offset += D3DXVECTOR3::new(-4.0, -4.0, 0.0);
        }
    }

    pub unsafe fn OnUpdateOptionsMenu(&mut self) -> BOOL {
        MoveCursor(self as *mut MainMenu, 9);
        let mut optionsVm = self.vm.as_mut_ptr().add(8);
        for i in 0..9 {
            if i >= 5 && i <= 7 {
                let vm = self
                    .vm
                    .as_mut_ptr()
                    .add((i + (MENU_VMS_SCREEN_MODE - 5)) as usize);
                self.ColorMenuItem(vm, i, i, self.cursor);
            } else {
                self.ColorMenuItem(optionsVm, i, i, self.cursor);
                optionsVm = optionsVm.add(1);
            }
        }

        for i in 0..5 {
            self.ColorMenuItem(
                optionsVm,
                OPTIONS_CURSOR_LIFECOUNT,
                i,
                g_Supervisor.cfg.lifeCount as i32,
            );
            optionsVm = optionsVm.add(1);
        }

        for i in 0..4 {
            self.ColorMenuItem(
                optionsVm,
                OPTIONS_CURSOR_BOMBCOUNT,
                i,
                g_Supervisor.cfg.bombCount as i32,
            );
            optionsVm = optionsVm.add(1);
        }
        for i in 0..2 {
            self.ColorMenuItem(
                optionsVm,
                OPTIONS_CURSOR_COLORMODE,
                i,
                g_Supervisor.cfg.colorMode16bit as i32,
            );
            optionsVm = optionsVm.add(1);
        }
        for i in 0..2 {
            self.ColorMenuItem(
                optionsVm,
                OPTIONS_CURSOR_PLAYSOUNDS,
                i,
                g_Supervisor.cfg.playSounds as i32,
            );
            optionsVm = optionsVm.add(1);
        }
        optionsVm = self
            .vm
            .as_mut_ptr()
            .add((MENU_VMS_SCREEN_MODE + 5) as usize);

        for i in 0..3 {
            self.ColorMenuItem(
                optionsVm,
                OPTIONS_CURSOR_MUSICMODE,
                i,
                g_Supervisor.cfg.musicMode as i32,
            );
            optionsVm = optionsVm.add(1);
        }
        optionsVm = self
            .vm
            .as_mut_ptr()
            .add((MENU_VMS_SCREEN_MODE + 3) as usize);
        for i in 0..2 {
            self.ColorMenuItem(
                optionsVm,
                OPTIONS_CURSOR_SCREENMODE,
                i,
                self.windowed as i32,
            );
            optionsVm = optionsVm.add(1);
        }
        if self.stateTimer >= 32 {
            if WAS_PRESSED_REPEATING(TH_BUTTON_LEFT) {
                match self.cursor {
                    x if x == OPTIONS_CURSOR_LIFECOUNT => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        if g_Supervisor.cfg.lifeCount <= 0 {
                            g_Supervisor.cfg.lifeCount = 5;
                        }
                        g_Supervisor.cfg.lifeCount -= 1;
                    }
                    x if x == OPTIONS_CURSOR_BOMBCOUNT => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        if g_Supervisor.cfg.bombCount <= 0 {
                            g_Supervisor.cfg.bombCount = 4;
                        }
                        g_Supervisor.cfg.bombCount -= 1;
                    }
                    x if x == OPTIONS_CURSOR_COLORMODE => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        if g_Supervisor.cfg.colorMode16bit <= 0 {
                            g_Supervisor.cfg.colorMode16bit = 2;
                        }
                        g_Supervisor.cfg.colorMode16bit -= 1;
                    }
                    x if x == OPTIONS_CURSOR_MUSICMODE => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        g_Supervisor.StopAudio();
                        if g_Supervisor.cfg.musicMode <= OFF {
                            g_Supervisor.cfg.musicMode = MIDI + 1;
                        }
                        g_Supervisor.cfg.musicMode -= 1;
                        g_Supervisor.SetupMidiPlayback("bgm/th06_01.mid");
                        g_Supervisor.PlayAudio("bgm/th06_01.mid");
                    }
                    x if x == OPTIONS_CURSOR_PLAYSOUNDS => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        if g_Supervisor.cfg.playSounds <= 0 {
                            g_Supervisor.cfg.playSounds = 2;
                        }
                        g_Supervisor.cfg.playSounds -= 1;
                    }
                    x if x == OPTIONS_CURSOR_SCREENMODE => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        if self.windowed <= 0 {
                            self.windowed = 2;
                        }
                        self.windowed -= 1;
                    }
                    _ => {}
                }
            }
            if WAS_PRESSED(TH_BUTTON_MENU | TH_BUTTON_BOMB) {
                self.cursor = OPTIONS_CURSOR_EXIT;
                g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
            }
            if WAS_PRESSED_REPEATING(TH_BUTTON_RIGHT) {
                match self.cursor {
                    x if x == OPTIONS_CURSOR_LIFECOUNT => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        g_Supervisor.cfg.lifeCount += 1;
                        if g_Supervisor.cfg.lifeCount >= 5 {
                            g_Supervisor.cfg.lifeCount = 0;
                        }
                    }
                    x if x == OPTIONS_CURSOR_BOMBCOUNT => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        g_Supervisor.cfg.bombCount += 1;
                        if g_Supervisor.cfg.bombCount >= 4 {
                            g_Supervisor.cfg.bombCount = 0;
                        }
                    }
                    x if x == OPTIONS_CURSOR_COLORMODE => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        g_Supervisor.cfg.colorMode16bit += 1;
                        if g_Supervisor.cfg.colorMode16bit >= 2 {
                            g_Supervisor.cfg.colorMode16bit = 0;
                        }
                    }
                    x if x == OPTIONS_CURSOR_MUSICMODE => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        g_Supervisor.StopAudio();
                        g_Supervisor.cfg.musicMode += 1;
                        if g_Supervisor.cfg.musicMode >= MIDI + 1 {
                            g_Supervisor.cfg.musicMode = OFF;
                        }
                        g_Supervisor.SetupMidiPlayback("bgm/th06_01.mid");
                        g_Supervisor.PlayAudio("bgm/th06_01.mid");
                    }
                    x if x == OPTIONS_CURSOR_PLAYSOUNDS => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        g_Supervisor.cfg.playSounds += 1;
                        if g_Supervisor.cfg.playSounds >= 2 {
                            g_Supervisor.cfg.playSounds = 0;
                        }
                    }
                    x if x == OPTIONS_CURSOR_SCREENMODE => {
                        g_SoundPlayer.PlaySoundId(SOUND_MOVE_CURSOR);
                        self.windowed += 1;
                        if self.windowed >= 2 {
                            self.windowed = 0;
                        }
                    }
                    _ => {}
                }
            }
            if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
                match self.cursor {
                    x if x == OPTIONS_CURSOR_KEYCONFIG => {
                        self.gameState = STATE_KEYCONFIG;
                        self.stateTimer = 0;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 5;
                        }
                        self.cursor = TH_BUTTON_SHOOT_IDX;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_SELECT);

                        self.controlMapping = g_ControllerMapping;

                        g_ControllerMapping.upButton = INVALID_BUTTON;
                        g_ControllerMapping.downButton = INVALID_BUTTON;
                    }
                    x if x == OPTIONS_CURSOR_SETDEFAULT => {
                        g_Supervisor.StopAudio();
                        g_Supervisor.cfg.lifeCount = DEFAULT_LIFE_COUNT;
                        g_Supervisor.cfg.bombCount = DEFAULT_BOMB_COUNT;
                        g_Supervisor.cfg.musicMode = WAV;
                        g_Supervisor.cfg.playSounds = 1;
                        g_Supervisor.cfg.defaultDifficulty = NORMAL;
                        g_Supervisor.cfg.windowed = 0;
                        g_Supervisor.cfg.frameskipConfig = 0;
                        g_Supervisor.SetupMidiPlayback("bgm/th06_01.mid");
                        g_Supervisor.PlayAudio("bgm/th06_01.mid");
                    }
                    x if x == OPTIONS_CURSOR_EXIT => {
                        self.gameState = STATE_MAIN_MENU;
                        self.stateTimer = 0;
                        for i in 0..self.vm.len() {
                            self.vm[i].pendingInterrupt = 2;
                        }
                        self.cursor = TITLE_CURSOR_OPTION;
                        g_SoundPlayer.PlaySoundId(SOUND_MENU_CANCEL);
                        if self.colorMode16bit != g_Supervisor.cfg.colorMode16bit
                            || self.windowed != g_Supervisor.cfg.windowed
                            || self.frameskipConfig != g_Supervisor.cfg.frameskipConfig
                        {
                            g_Supervisor.cfg.frameskipConfig = self.frameskipConfig;
                            g_Supervisor.cfg.windowed = self.windowed;
                            g_Supervisor.curState = SUPERVISOR_STATE_EXITERROR;
                            return TRUE;
                        }
                    }
                    _ => {}
                }
            }
        }
        FALSE
    }

    pub unsafe fn ChoosePracticeLevel(&mut self) -> ZunResult {
        if self.gameState == STATE_PRACTICE_LVL_SELECT {
            let mut textPos = D3DXVECTOR3::new(320.0, 200.0, 0.0);
            let alpha: u32 = if self.stateTimer < 30 {
                RAMP_UP(255.0, self.stateTimer as f32, 30.0) as u32
            } else {
                255
            };
            let shottype = CURRENT_SHOTTYPE();

            let mut reachedStage =
                (g_GameManager.clrd[shottype as usize].stagesCleared
                    [g_GameManager.difficulty as usize] as i32)
                    .min(6);
            if g_GameManager.difficulty == EASY as i32 && reachedStage == 6 {
                reachedStage = 5;
            }

            for i in 0..reachedStage {
                if i == self.cursor {
                    g_AsciiManager.color = COLOR_SET_ALPHA(0x00C0F0F0, alpha);
                } else {
                    g_AsciiManager.color = COLOR_SET_ALPHA(0x0080C0C0, alpha >> 1);
                }
                let score = g_GameManager.pscr[shottype as usize][i as usize]
                    [g_GameManager.difficulty as usize]
                    .score;
                let text = format!("STAGE {}  {:09}", i + 1, score);
                g_AsciiManager.AddString(&textPos, &text);
                textPos.y += 24.0;
            }
            g_AsciiManager.color = COLOR_WHITE;
        }
        ZUN_SUCCESS
    }
}

// ---------------------------------------------------------------------------
// Load helpers
// ---------------------------------------------------------------------------

pub unsafe fn LoadTitleAnm(menu: *mut MainMenu) -> ZunResult {
    let _ = g_Supervisor.LoadPbg3(TL_PBG3_INDEX, TH_TL_DAT_FILE);
    for i in ANM_FILE_SELECT01..=ANM_FILE_REPLAY {
        (*g_AnmManager).UnloadAnm(i);
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_TITLE01, "data/title01.anm", ANM_OFFSET_TITLE01)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_TITLE02, "data/title02.anm", ANM_OFFSET_TITLE02)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_TITLE03, "data/title03.anm", ANM_OFFSET_TITLE03)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_TITLE04, "data/title04.anm", ANM_OFFSET_TITLE04)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_TITLE01S, "data/title01s.anm", ANM_OFFSET_TITLE01S)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_TITLE04S, "data/title04s.anm", ANM_OFFSET_TITLE04S)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    for i in 0..MENU_VMS_TITLE_COUNT {
        let vm = (*menu).vm.as_mut_ptr().add(i as usize);
        (*g_AnmManager).SetNewScript(vm, ANM_SCRIPT_TITLE01_START + i);
        (*vm).flags.isVisible = 0;
        (*vm).baseSpriteId = (*vm).spriteId;
        (*vm).flags.zWriteDisable = 1;
    }

    if (*g_AnmManager).LoadSurface(0, "data/title/title00.jpg") != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    ZUN_SUCCESS
}

pub unsafe fn LoadDiffCharSelect(menu: *mut MainMenu) -> ZunResult {
    for i in ANM_FILE_TITLE01..=ANM_FILE_TITLE04 {
        (*g_AnmManager).UnloadAnm(i);
    }
    if (*g_AnmManager).LoadSurface(0, "data/title/select00.jpg") != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SELECT01, "data/select01.anm", ANM_OFFSET_SELECT01)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SELECT02, "data/select02.anm", ANM_OFFSET_SELECT02)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SELECT03, "data/select03.anm", ANM_OFFSET_SELECT03)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SELECT04, "data/select04.anm", ANM_OFFSET_SELECT04)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SELECT05, "data/select05.anm", ANM_OFFSET_SELECT05)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SLPL00A, "data/slpl00a.anm", ANM_OFFSET_SLPL00A)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SLPL00B, "data/slpl00b.anm", ANM_OFFSET_SLPL00B)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SLPL01A, "data/slpl01a.anm", ANM_OFFSET_SLPL01A)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_SLPL01B, "data/slpl01b.anm", ANM_OFFSET_SLPL01B)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }
    let mut vm = (*menu)
        .vm
        .as_mut_ptr()
        .add(MENU_VMS_TITLE_COUNT as usize);
    for i in ANM_SCRIPT_SELECT01_START..=ANM_SCRIPT_SELECT01_END {
        (*g_AnmManager).SetNewScript(vm, i);
        (*vm).flags.isVisible = 0;
        (*vm).flags.colorOp = AnmColorOp_Add as u32;
        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
            (*vm).color = COLOR_BLACK;
        } else {
            (*vm).color = COLOR_WHITE;
        }
        (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        (*vm).baseSpriteId = (*vm).spriteId;
        (*vm).flags.zWriteDisable = 1;
        vm = vm.add(1);
    }
    ZUN_SUCCESS
}

pub unsafe fn LoadReplayMenu(menu: *mut MainMenu) -> ZunResult {
    for i in ANM_FILE_TITLE01..=ANM_FILE_TITLE04 {
        (*g_AnmManager).UnloadAnm(i);
    }

    if (*g_AnmManager).LoadSurface(0, "data/title/select00.jpg") != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    if (*g_AnmManager).LoadAnm(ANM_FILE_REPLAY, "data/replay00.anm", ANM_OFFSET_REPLAY)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    let mut vm = (*menu).vm.as_mut_ptr().add(MENU_VMS_REPLAY as usize);
    for i in ANM_SCRIPT_REPLAY_START..=ANM_SCRIPT_REPLAY_END {
        (*g_AnmManager).SetNewScript(vm, i);
        (*vm).flags.isVisible = 0;
        (*vm).flags.colorOp = AnmColorOp_Add as u32;

        if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
            (*vm).color = COLOR_BLACK;
        } else {
            (*vm).color = COLOR_WHITE;
        }
        (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        (*vm).baseSpriteId = (*vm).spriteId;
        (*vm).flags.zWriteDisable = 1;
        vm = vm.add(1);
    }
    ZUN_SUCCESS
}

// ---------------------------------------------------------------------------
// Chain callbacks (added / deleted) and registration
// ---------------------------------------------------------------------------

unsafe extern "C" fn MainMenu_AddedCallback(arg: *mut c_void) -> ZunResult {
    let menu = arg as *mut MainMenu;
    if g_GameManager.demoMode == 0 {
        g_Supervisor.SetupMidiPlayback("bgm/th06_01.mid");
    }

    (*g_AnmManager).ClearScriptRange(ANM_OFFSET_TITLE01, ANM_OFFSET_TITLE01S - ANM_OFFSET_TITLE01);
    (*menu).unk_81e4 = 0;

    match g_Supervisor.prevState {
        x if x == SUPERVISOR_STATE_GAMEMANAGER
            || x == SUPERVISOR_STATE_NEXT_STAGE
            || x == SUPERVISOR_STATE_RESULTSCREEN_FROMGAME =>
        {
            (*menu).cursor = (g_GameManager.difficulty == EXTRA as i32) as i32;
        }
        x if x == SUPERVISOR_STATE_RESULTSCREEN => {
            (*menu).cursor = TITLE_CURSOR_SCORE;
        }
        x if x == SUPERVISOR_STATE_MUSICROOM => {
            (*menu).cursor = TITLE_CURSOR_MUSIC_ROOM;
        }
        _ => {
            (*menu).cursor = TITLE_CURSOR_START;
        }
    }

    if g_GameManager.isInPracticeMode != 0 {
        (*menu).cursor = TITLE_CURSOR_PRACTICE_START;
    }

    g_GameManager.isInPracticeMode = 0;
    if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
        (*menu).unselectedColor = 0x80004000;
        (*menu).selectedColor = 0xff008000;
    } else {
        (*menu).unselectedColor = COLOR_TRANSPARENT_WHITE;
        (*menu).selectedColor = COLOR_WHITE;
    }
    (*menu).minimumOpacity = 0;
    (*menu).menuTextColor = 0x40000000;
    (*menu).numFramesSinceActive = 0;
    (*menu).framesActive = 0;
    (*menu).unk_10f28 = 0x10;
    (*menu).currentReplay = core::ptr::null_mut();
    let scoredat = OpenScore("score.dat");
    ParseClrd(scoredat, g_GameManager.clrd.as_mut_ptr());
    ParsePscr(scoredat, g_GameManager.pscr.as_mut_ptr() as *mut Pscr);
    ReleaseScoreDat(scoredat);
    if g_GameManager.demoMode == 0 {
        if g_Supervisor.startupTimeBeforeMenuMusic == 0 {
            g_Supervisor.PlayAudio("bgm/th06_01.mid");
            let _ = ScreenEffect_RegisterChain(
                SCREEN_EFFECT_FADE_IN,
                120,
                COLOR_RGB(COLOR_WHITE),
                0,
                0,
            );
        } else {
            let _ = ScreenEffect_RegisterChain(
                SCREEN_EFFECT_FADE_IN,
                200,
                COLOR_RGB(COLOR_WHITE),
                0,
                0,
            );
        }
    }
    g_GameManager.demoMode = 0;
    g_GameManager.demoFrames = 0;
    ZUN_SUCCESS
}

unsafe fn ReleaseTitleAnm() {
    // There's a bit of an off-by-one error here, where it frees
    // ANM_FILE_SELECT01 in addition to the titles. Preserved from C++.
    for i in ANM_FILE_TITLE01..=ANM_FILE_SELECT01 {
        (*g_AnmManager).UnloadAnm(i);
    }
}

unsafe extern "C" fn MainMenu_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let menu = arg as *mut MainMenu;
    dx::dev().ResourceManagerDiscardBytes(0);
    ReleaseTitleAnm();
    for i in ANM_FILE_SELECT01..=ANM_FILE_REPLAY {
        (*g_AnmManager).UnloadAnm(i);
    }
    (*g_AnmManager).UnloadSurface(0);
    (*g_AnmManager).ClearScriptRange(ANM_OFFSET_TITLE01, ANM_OFFSET_TITLE01S - ANM_OFFSET_TITLE01);
    g_FuncChain.Cut((*menu).drawChain);
    (*menu).drawChain = core::ptr::null_mut();

    ZUN_FREE((*menu).currentReplay as *mut u8);
    ZUN_SUCCESS
}

pub unsafe fn MainMenu_RegisterChain(isReplay: BOOL) -> ZunResult {
    let menu: *mut MainMenu = &raw mut g_MainMenu;
    core::ptr::write_bytes(menu as *mut u8, 0, core::mem::size_of::<MainMenu>());

    g_GameManager.isInGameMenu = 0;
    // TODO(port): dx.rs does not expose D3D8 GetAvailableTextureMem(); log 0.
    DebugPrint(&crate::th_fmt!(TH_DBG_MAINMENU_VRAM, 0u32));
    (*menu).gameState = if isReplay != 0 {
        STATE_REPLAY_LOAD
    } else {
        STATE_STARTUP
    };
    g_Supervisor.framerateMultiplier = 0.0;
    let elem = g_FuncChain.CreateElem(Some(MainMenu_OnUpdate));
    (*menu).calcChain = elem;
    (*elem).arg = menu as *mut c_void;
    (*elem).addedCallback = Some(MainMenu_AddedCallback);
    (*elem).deletedCallback = Some(MainMenu_DeletedCallback);
    (*menu).stateTimer = 0;
    if g_FuncChain.AddToCalcChain((*menu).calcChain, TH_CHAIN_PRIO_CALC_MAINMENU) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    let elem = g_FuncChain.CreateElem(Some(MainMenu_OnDraw));
    (*menu).drawChain = elem;
    (*elem).arg = menu as *mut c_void;
    g_FuncChain.AddToDrawChain((*menu).drawChain, TH_CHAIN_PRIO_DRAW_MAINMENU);
    (*menu).lastFrameTime = 0;
    (*menu).stateTimer = 60;
    (*menu).frameCountForRefreshRateCalc = 0;
    ZUN_SUCCESS
}
