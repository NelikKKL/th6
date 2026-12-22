//! Port of `Ending.hpp` + `Ending.cpp`.
//!
//! Transliteration of the ending / staff-roll script interpreter. The ending
//! script file is read byte-by-byte through `endFileDataPtr` exactly like the
//! original (parameters are NUL-separated, lines are CR/LF separated).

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
use crate::Chain::*;
use crate::GameManager::g_GameManager;
use crate::Global::*;
use crate::ScreenEffect::ScreenEffect_DrawRect;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::*;
use crate::i18n::*;

// ---------------------------------------------------------------------------
// Ending.hpp constants / enums
// ---------------------------------------------------------------------------

/// `EndingFadeType` enum values.
pub type EndingFadeType = i32;
pub const ENDING_FADE_TYPE_NO_FADE: EndingFadeType = 0;
pub const ENDING_FADE_TYPE_FADE_IN_BLACK: EndingFadeType = 1;
pub const ENDING_FADE_TYPE_FADE_OUT_BLACK: EndingFadeType = 2;
pub const ENDING_FADE_TYPE_FADE_IN_WHITE: EndingFadeType = 3;
pub const ENDING_FADE_TYPE_FADE_OUT_WHITE: EndingFadeType = 4;

pub const END_READ_OPCODE: u8 = b'@';

pub const END_OPCODE_FADE_IN_BLACK: u8 = b'0';
pub const END_OPCODE_FADE_OUT_BLACK: u8 = b'1';
pub const END_OPCODE_FADE_IN_WHITE: u8 = b'2';
pub const END_OPCODE_FADE_OUT_WHITE: u8 = b'3';
pub const END_OPCODE_ANM_SET_SLOT: u8 = b'a';
pub const END_OPCODE_BACKGROUND: u8 = b'b';
pub const END_OPCODE_TEXT_COLOR: u8 = b'c';
pub const END_OPCODE_MUSIC: u8 = b'm';
pub const END_OPCODE_WAIT_CLEAR: u8 = b'r';
pub const END_OPCODE_SET_DELAY: u8 = b's';
pub const END_OPCODE_BACKGROUND_SCROLL_SET: u8 = b'v';
pub const END_OPCODE_WAIT: u8 = b'w';
pub const END_OPCODE_END_DELETE: u8 = b'z';
pub const END_OPCODE_END_SWITCH: u8 = b'F';
pub const END_OPCODE_MUSIC_FADE_OUT: u8 = b'M';
pub const END_OPCODE_CLEAR: u8 = b'R';
pub const END_OPCODE_BACKGROUND_SCROLL: u8 = b'V';

pub const SPRITES_PER_LINE_GROUP: i32 = 2;
pub const END_VM_COUNT: usize = 16;

// Constants from Global.hpp / Player.hpp / ResultScreen.hpp used here.
const CHARACTER_COUNT: usize = 2;
const SHOTTYPES_PER_CHARACTER: usize = 2;
const SHOTTYPE_COUNT: usize = CHARACTER_COUNT * SHOTTYPES_PER_CHARACTER;
const REIMU: i32 = 0;
const MARISA: i32 = 1;
const SHOT_TYPE_A: i32 = 0;
const SHOT_TYPE_B: i32 = 1;
const ALL_CLEARED: u8 = 99;

#[inline]
fn SHOTTYPE_ID(character: i32, shottype: i32) -> i32 {
    character * SHOTTYPES_PER_CHARACTER as i32 + shottype
}

#[inline]
unsafe fn CURRENT_SHOTTYPE() -> i32 {
    SHOTTYPE_ID(g_GameManager.character as i32, g_GameManager.shotType as i32)
}

// ---------------------------------------------------------------------------
// Ending struct
// ---------------------------------------------------------------------------

pub struct Ending {
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    pub backgroundPos: Float2,
    pub backgroundScrollSpeed: f32,
    pub vms: [AnmVm; END_VM_COUNT],
    pub endFileData: *mut u8,
    pub hasSeenEnding: BOOL,
    pub scriptTime: ZunTimer,
    pub pauseTimer: ZunTimer,
    pub clearTimer: ZunTimer,
    pub minWaitClearFrames: i32,
    pub minWaitPauseFrames: i32,
    pub longDelay: i32,
    pub shortDelay: i32,
    pub textLine: i32,
    pub textColor: D3DCOLOR,
    pub fadeColor: D3DCOLOR,
    pub fadeTimer: i32,
    pub fadeDuration: i32,
    pub fadeType: EndingFadeType,
    pub endFileDataPtr: *const u8,
}

// ---------------------------------------------------------------------------
// Small C-string helpers
// ---------------------------------------------------------------------------

#[inline]
unsafe fn cstr_to_str<'a>(p: *const u8) -> &'a str {
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
    }
    core::str::from_utf8_unchecked(core::slice::from_raw_parts(p, len))
}

/// `atoi` for the ASCII integer parameters stored in `.end` files.
unsafe fn c_atoi(p: *const u8) -> i32 {
    let mut q = p;
    while *q == b' ' || *q == b'\t' || *q == b'\n' || *q == b'\r' || *q == 0x0b || *q == 0x0c {
        q = q.add(1);
    }
    let mut sign = 1i64;
    if *q == b'-' {
        sign = -1;
        q = q.add(1);
    } else if *q == b'+' {
        q = q.add(1);
    }
    let mut value = 0i64;
    while *q >= b'0' && *q <= b'9' {
        value = value * 10 + (*q - b'0') as i64;
        q = q.add(1);
    }
    (value * sign) as i32
}

impl Ending {
    /// `Ending::Ending()` — `ZERO_MEMORY(this)` followed by the constructor
    /// assignments.
    pub fn new() -> Ending {
        let mut ending: Ending = unsafe { core::mem::zeroed() };
        ending.longDelay = 8;
        ending.pauseTimer.SetCurrent(0);
        ending.scriptTime.SetCurrent(0);
        ending.backgroundPos.x = 0.0;
        ending.backgroundPos.y = 0.0;
        ending.backgroundScrollSpeed = 0.0;
        ending
    }

    pub unsafe fn ReadEndFileParameter(&mut self) -> i32 {
        let readResult = c_atoi(self.endFileDataPtr);
        while *self.endFileDataPtr != 0 {
            self.endFileDataPtr = self.endFileDataPtr.add(1);
        }
        while *self.endFileDataPtr == 0 {
            self.endFileDataPtr = self.endFileDataPtr.add(1);
        }
        readResult
    }

    pub unsafe fn FadingEffect(&mut self) {
        let mut endingRect = FloatRect {
            left: 0.0,
            top: 0.0,
            right: GAME_WINDOW_WIDTH as f32,
            bottom: GAME_WINDOW_HEIGHT as f32,
        };

        match self.fadeType {
            ENDING_FADE_TYPE_FADE_IN_BLACK => {
                if self.fadeTimer >= self.fadeDuration {
                    self.fadeType = ENDING_FADE_TYPE_NO_FADE;
                    self.fadeColor = COLOR_TRANSPARENT;
                } else {
                    // RAMP_DOWN(255, fadeTimer, fadeDuration) with integer operands.
                    let alpha = 255 - (self.fadeTimer * 255 / self.fadeDuration);
                    self.fadeColor = COLOR_SET_ALPHA(COLOR_BLACK, alpha as u32);
                    self.fadeTimer += 1;
                }
            }
            ENDING_FADE_TYPE_FADE_OUT_BLACK => {
                if self.fadeTimer >= self.fadeDuration {
                    self.fadeColor = COLOR_BLACK;
                } else {
                    // RAMP_UP(255, fadeTimer, fadeDuration) with integer operands.
                    let alpha = self.fadeTimer * 255 / self.fadeDuration;
                    self.fadeColor = COLOR_SET_ALPHA(COLOR_BLACK, alpha as u32);
                    self.fadeTimer += 1;
                }
            }
            ENDING_FADE_TYPE_FADE_IN_WHITE => {
                if self.fadeTimer >= self.fadeDuration {
                    self.fadeType = ENDING_FADE_TYPE_NO_FADE;
                    self.fadeColor = COLOR_TRANSPARENT;
                } else {
                    let alpha = 255 - (self.fadeTimer * 255 / self.fadeDuration);
                    self.fadeColor = COLOR_SET_ALPHA(COLOR_WHITE, alpha as u32);
                    self.fadeTimer += 1;
                }
            }
            ENDING_FADE_TYPE_FADE_OUT_WHITE => {
                if self.fadeTimer >= self.fadeDuration {
                    self.fadeColor = COLOR_WHITE;
                } else {
                    let alpha = self.fadeTimer * 255 / self.fadeDuration;
                    self.fadeColor = COLOR_SET_ALPHA(COLOR_WHITE, alpha as u32);
                    self.fadeTimer += 1;
                }
            }
            ENDING_FADE_TYPE_NO_FADE => {
                self.fadeColor = COLOR_TRANSPARENT;
            }
            _ => {}
        }

        if (self.fadeColor & COLOR_ALPHA_MASK) != COLOR_TRANSPARENT {
            ScreenEffect_DrawRect(&mut endingRect as *mut FloatRect, self.fadeColor);
        }
    }

    /// `break_parser:` tail shared by the early returns and the end of
    /// `ParseEndFile`.
    #[inline]
    unsafe fn BreakParser(&mut self) -> ZunResult {
        self.scriptTime.Tick();
        self.backgroundPos.y -= self.backgroundScrollSpeed;
        if self.backgroundPos.y <= 0.0 {
            self.backgroundPos.y = 0.0;
            self.backgroundScrollSpeed = 0.0;
        }
        ZUN_SUCCESS
    }

    pub unsafe fn ParseEndFile(&mut self) -> ZunResult {
        let mut textBuffer: [u8; 38] = [0u8; 38];

        let mut firstLineDisplayed: BOOL = FALSE;
        let mut charactersRead: i32 = 0;

        if self.clearTimer.current > 0 {
            self.clearTimer.Decrement(1);
            if self.minWaitClearFrames != 0 {
                self.minWaitClearFrames -= 1;
            } else if WAS_PRESSED(TH_BUTTON_SELECTMENU)
                || (self.hasSeenEnding != 0 && IS_PRESSED(TH_BUTTON_SKIP))
            {
                self.clearTimer.current = 0;
            }
            if self.clearTimer.current <= 0 {
                core::ptr::write_bytes(self.vms.as_mut_ptr(), 0, END_VM_COUNT);
                self.textLine = 0;
            } else {
                return self.BreakParser();
            }
        }

        if self.pauseTimer.current > 0 {
            self.pauseTimer.Decrement(1);

            if self.minWaitPauseFrames != 0 {
                self.minWaitPauseFrames -= 1;
            } else if WAS_PRESSED(TH_BUTTON_SELECTMENU)
                || (self.hasSeenEnding != 0 && IS_PRESSED(TH_BUTTON_SKIP))
            {
                self.pauseTimer.current = 0;
            }
            return self.BreakParser();
        }

        'parse: loop {
            let c = *self.endFileDataPtr;
            match c {
                END_READ_OPCODE => {
                    // If there is an @ symbol, that means we have an opcode to read.
                    self.endFileDataPtr = self.endFileDataPtr.add(1);
                    let opcode = *self.endFileDataPtr;
                    match opcode {
                        END_OPCODE_BACKGROUND => {
                            // background(jpg_file)
                            let path = cstr_to_str(self.endFileDataPtr.add(1));
                            if (*g_AnmManager).LoadSurface(0, path) != ZUN_SUCCESS {
                                return ZUN_ERROR;
                            }
                        }
                        END_OPCODE_ANM_SET_SLOT => {
                            // anm(vmIndex, scriptId, spriteId)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            let vmIndex = self.ReadEndFileParameter();
                            let scriptId = self.ReadEndFileParameter();
                            let spriteId = self.ReadEndFileParameter();
                            let vm = &mut self.vms[vmIndex as usize] as *mut AnmVm;
                            (*g_AnmManager).SetNewScript(vm, ANM_OFFSET_STAFF01 + scriptId);
                            (*g_AnmManager).SetSprite(vm, ANM_OFFSET_STAFF01 + spriteId);
                        }
                        END_OPCODE_BACKGROUND_SCROLL => {
                            // scrollbg(scrollBGDistance, scrollBGDuration)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            let scrollBGDistance = self.ReadEndFileParameter();
                            let scrollBGDuration = self.ReadEndFileParameter();
                            self.backgroundScrollSpeed =
                                scrollBGDistance as f32 / scrollBGDuration as f32;
                        }
                        END_OPCODE_BACKGROUND_SCROLL_SET => {
                            // setscroll(newVertCoordinate)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.backgroundPos.y = self.ReadEndFileParameter() as f32;
                        }
                        END_OPCODE_END_SWITCH => {
                            // exec(endfile)
                            let path = cstr_to_str(self.endFileDataPtr.add(1));
                            if self.LoadEnding(path) != ZUN_SUCCESS {
                                return ZUN_ERROR;
                            }
                            charactersRead = 0;
                            firstLineDisplayed = FALSE;
                            for shottype in 0..SHOTTYPE_COUNT {
                                for difficulty in 0..EXTRA as usize {
                                    if g_GameManager.clrd[shottype]
                                        .stagesClearedWithoutContinues[difficulty]
                                        == ALL_CLEARED
                                        || g_GameManager.clrd[shottype].stagesCleared[difficulty]
                                            == ALL_CLEARED
                                    {
                                        self.hasSeenEnding = TRUE;
                                        break;
                                    }
                                }
                            }
                            // fallthrough into END_OPCODE_CLEAR
                            for i in 0..END_VM_COUNT {
                                // NOTE: Normally 0 is a valid script ID
                                self.vms[i].scriptId = 0;
                            }
                        }
                        END_OPCODE_CLEAR => {
                            // staffroll()
                            for i in 0..END_VM_COUNT {
                                // NOTE: Normally 0 is a valid script ID
                                self.vms[i].scriptId = 0;
                            }
                        }
                        END_OPCODE_MUSIC => {
                            // musicplay(file)
                            g_Supervisor.PlayAudio(cstr_to_str(self.endFileDataPtr.add(1)));
                        }
                        END_OPCODE_MUSIC_FADE_OUT => {
                            // musicfade(duration)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            let musicFadeFrames = self.ReadEndFileParameter() as f32;
                            g_Supervisor.FadeOutMusic(musicFadeFrames);
                        }
                        END_OPCODE_SET_DELAY => {
                            // setdelay(longDelay, shortDelay)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.longDelay = self.ReadEndFileParameter();
                            self.shortDelay = self.ReadEndFileParameter();
                        }
                        END_OPCODE_TEXT_COLOR => {
                            // color(bgr_color)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.textColor = self.ReadEndFileParameter() as u32;
                        }
                        END_OPCODE_WAIT_CLEAR => {
                            // waitreset(maxframes, minframes)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            let clearMaxFrames = self.ReadEndFileParameter();
                            self.clearTimer.SetCurrent(clearMaxFrames);
                            self.minWaitClearFrames = self.ReadEndFileParameter();
                            // Skip to end of line
                            while *self.endFileDataPtr != b'\n' && *self.endFileDataPtr != b'\r' {
                                self.endFileDataPtr = self.endFileDataPtr.add(1);
                            }
                            // Skip to start of next line
                            while *self.endFileDataPtr == b'\n' || *self.endFileDataPtr == b'\r' {
                                self.endFileDataPtr = self.endFileDataPtr.add(1);
                            }
                            break 'parse;
                        }
                        END_OPCODE_WAIT => {
                            // wait(maxFrames, minFrames)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            let pauseMaxFrames = self.ReadEndFileParameter();
                            self.pauseTimer.SetCurrent(pauseMaxFrames);
                            self.minWaitPauseFrames = self.ReadEndFileParameter();
                            // Skip to end of line
                            while *self.endFileDataPtr != b'\n' && *self.endFileDataPtr != b'\r' {
                                self.endFileDataPtr = self.endFileDataPtr.add(1);
                            }
                            // Skip to start of next line
                            while *self.endFileDataPtr == b'\n' || *self.endFileDataPtr == b'\r' {
                                self.endFileDataPtr = self.endFileDataPtr.add(1);
                            }
                            break 'parse;
                        }
                        END_OPCODE_FADE_IN_BLACK => {
                            // fadeinblack(frames). UNUSED
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.fadeType = ENDING_FADE_TYPE_FADE_IN_BLACK;
                            self.fadeTimer = 0;
                            self.fadeDuration = self.ReadEndFileParameter();
                        }
                        END_OPCODE_FADE_OUT_BLACK => {
                            // fadeoutblack(frames). UNUSED
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.fadeType = ENDING_FADE_TYPE_FADE_OUT_BLACK;
                            self.fadeTimer = 0;
                            self.fadeDuration = self.ReadEndFileParameter();
                        }
                        END_OPCODE_FADE_IN_WHITE => {
                            // fadein(frames)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.fadeType = ENDING_FADE_TYPE_FADE_IN_WHITE;
                            self.fadeTimer = 0;
                            self.fadeDuration = self.ReadEndFileParameter();
                        }
                        END_OPCODE_FADE_OUT_WHITE => {
                            // fadeout(frames)
                            self.endFileDataPtr = self.endFileDataPtr.add(1);
                            self.fadeType = ENDING_FADE_TYPE_FADE_OUT_WHITE;
                            self.fadeTimer = 0;
                            self.fadeDuration = self.ReadEndFileParameter();
                        }
                        END_OPCODE_END_DELETE => {
                            return ZUN_ERROR;
                        }
                        _ => {}
                    }

                    // Skip to end of line
                    while *self.endFileDataPtr != b'\n' && *self.endFileDataPtr != b'\r' {
                        self.endFileDataPtr = self.endFileDataPtr.add(1);
                    }
                    // Skip to start of next line
                    while *self.endFileDataPtr == b'\n' || *self.endFileDataPtr == b'\r' {
                        self.endFileDataPtr = self.endFileDataPtr.add(1);
                    }
                }
                b'\0' | b'\n' | b'\r' => {
                    // When encountered a breakline or null byte, display the text
                    // already loaded in textBuffer.
                    if charactersRead != 0 {
                        let vmIndex = firstLineDisplayed + self.textLine * SPRITES_PER_LINE_GROUP;
                        let vm = &mut self.vms[vmIndex as usize] as *mut AnmVm;
                        (*g_AnmManager).SetScript(
                            vm,
                            ANM_SCRIPT_TEXT_ENDING_TEXT + vmIndex,
                        );
                        (*g_AnmManager).DrawTextToTextureLeft(
                            vm,
                            self.textColor,
                            COLOR_END_TEXT_SHADOW,
                            &crate::sjis::decode(&textBuffer),
                        );
                    }
                    // Skip to start of next line
                    while *self.endFileDataPtr == b'\n'
                        || *self.endFileDataPtr == 0
                        || *self.endFileDataPtr == b'\r'
                    {
                        self.endFileDataPtr = self.endFileDataPtr.add(1);
                    }

                    if IS_PRESSED(TH_BUTTON_SELECTMENU) {
                        self.pauseTimer.SetCurrent(self.shortDelay);
                        self.minWaitPauseFrames = self.shortDelay;
                    } else {
                        self.pauseTimer.SetCurrent(self.longDelay);
                        self.minWaitPauseFrames = self.longDelay;
                    }
                    self.textLine += 1;
                    break 'parse;
                }
                _ => {
                    // END_OPCODE_TEXT_DIALOGUE
                    // Read 2 characters at a time
                    let idx = charactersRead as usize;
                    textBuffer[idx] = *self.endFileDataPtr;
                    textBuffer[idx + 1] = *self.endFileDataPtr.add(1);
                    charactersRead += 2;
                    self.endFileDataPtr = self.endFileDataPtr.add(2);

                    // When reached the character limit, display the text now
                    if charactersRead >= 32 {
                        let vmIndex = firstLineDisplayed + self.textLine * SPRITES_PER_LINE_GROUP;
                        let vm = &mut self.vms[vmIndex as usize] as *mut AnmVm;
                        (*g_AnmManager).SetScript(
                            vm,
                            ANM_SCRIPT_TEXT_ENDING_TEXT + vmIndex,
                        );
                        (*g_AnmManager).DrawTextToTextureLeft(
                            vm,
                            self.textColor,
                            COLOR_END_TEXT_SHADOW,
                            &crate::sjis::decode(&textBuffer),
                        );
                        if firstLineDisplayed != 0 {
                            break 'parse;
                        }
                        firstLineDisplayed = TRUE;
                        charactersRead = 0;

                        textBuffer = [0u8; 38];
                    }
                    // continue;
                }
            }
        }

        // break_parser:
        self.BreakParser()
    }

    pub unsafe fn LoadEnding(&mut self, endFilePath: &str) -> ZunResult {
        let oldEndFile = self.endFileData;
        // C++ `FileSystem::OpenPath(endFilePath)` uses isExternalResource=false.
        self.endFileData = FileSystem::OpenPath(endFilePath, FALSE);
        if self.endFileData.is_null() {
            g_GameErrorContext.Log(TH_ERR_ENDING_END_FILE_CORRUPTED);
            return ZUN_ERROR;
        } else {
            self.endFileDataPtr = self.endFileData as *const u8;
            self.longDelay = 8;
            self.pauseTimer.SetCurrent(0);
            self.scriptTime.SetCurrent(0);
            if !oldEndFile.is_null() {
                // C++ calls free(oldEndFile); OpenPath memory is owned by
                // ZUN memory manager, so ZUN_FREE is the matching call here.
                ZUN_FREE(oldEndFile);
            }
            return ZUN_SUCCESS;
        }
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn Ending_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let ending = arg as *mut Ending;
    let mut framesSkipped = 0;
    loop {
        if (*ending).ParseEndFile() != ZUN_SUCCESS {
            return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
        }
        for i in 0..END_VM_COUNT {
            // NOTE: Normally 0 is a valid script ID
            if (*ending).vms[i].scriptId != 0 {
                let vm = &mut (*ending).vms[i] as *mut AnmVm;
                (*g_AnmManager).RunAnm(vm);
            }
        }
        if (*ending).hasSeenEnding != 0 && IS_PRESSED(TH_BUTTON_SKIP) && framesSkipped < 4 {
            framesSkipped += 1;
            continue;
        }
        break;
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Ending_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let ending = arg as *mut Ending;
    (*g_AnmManager).CopySurfaceToBackBufferRect(
        0,
        0,
        0,
        (*ending).backgroundPos.x as i32,
        (*ending).backgroundPos.y as i32,
        GAME_WINDOW_WIDTH,
        GAME_WINDOW_HEIGHT,
    );
    for i in 0..END_VM_COUNT {
        // NOTE: Normally 0 is a valid script ID
        if (*ending).vms[i].scriptId != 0 {
            let vm = &mut (*ending).vms[i] as *mut AnmVm;
            (*g_AnmManager).Draw2D(vm);
        }
    }
    (*ending).FadingEffect();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Ending_AddedCallback(arg: *mut c_void) -> ZunResult {
    let ending = arg as *mut Ending;
    let _unusedShottype = CURRENT_SHOTTYPE();

    g_GameManager.isGameCompleted = 1;
    g_Supervisor.isInEnding = 1;
    g_Supervisor.LoadPbg3(ED_PBG3_INDEX, TH_ED_DAT_FILE);
    {
        let anm = &mut *g_AnmManager;
        anm.LoadAnm(ANM_FILE_STAFF01, "data/staff01.anm", ANM_OFFSET_STAFF01);
        anm.LoadAnm(ANM_FILE_STAFF02, "data/staff02.anm", ANM_OFFSET_STAFF02);
        anm.LoadAnm(ANM_FILE_STAFF03, "data/staff03.anm", ANM_OFFSET_STAFF03);

        anm.ClearTexture();
        anm.ClearSprite();
        anm.ClearBlendMode();
        anm.ClearVertexShader();
    }

    let shottype = CURRENT_SHOTTYPE();
    (*ending).hasSeenEnding = FALSE;
    if g_GameManager.continuesUsed == 0 {
        if g_GameManager.clrd[shottype as usize].stagesClearedWithoutContinues
            [g_GameManager.difficulty as usize]
            == ALL_CLEARED
        {
            (*ending).hasSeenEnding = TRUE;
        }

        g_GameManager.clrd[shottype as usize].stagesClearedWithoutContinues
            [g_GameManager.difficulty as usize] = ALL_CLEARED;
    } else {
        if g_GameManager.clrd[shottype as usize].stagesCleared[g_GameManager.difficulty as usize]
            == ALL_CLEARED
        {
            (*ending).hasSeenEnding = TRUE;
        }
    }
    g_GameManager.clrd[shottype as usize].stagesCleared[g_GameManager.difficulty as usize] =
        ALL_CLEARED;

    if g_GameManager.difficulty == EASY as i32 || g_GameManager.continuesUsed != 0 {
        match g_GameManager.character as i32 {
            REIMU => {
                if (*ending).LoadEnding("data/end00b.end") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            MARISA => {
                if (*ending).LoadEnding("data/end10b.end") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            _ => {}
        }
    } else {
        match g_GameManager.character as i32 {
            REIMU => {
                if g_GameManager.shotType as i32 == SHOT_TYPE_A {
                    if (*ending).LoadEnding("data/end00.end") != ZUN_SUCCESS {
                        return ZUN_ERROR;
                    }
                } else {
                    if (*ending).LoadEnding("data/end01.end") != ZUN_SUCCESS {
                        return ZUN_ERROR;
                    }
                }
            }
            MARISA => {
                if g_GameManager.shotType as i32 == SHOT_TYPE_A {
                    if (*ending).LoadEnding("data/end10.end") != ZUN_SUCCESS {
                        return ZUN_ERROR;
                    }
                } else {
                    if (*ending).LoadEnding("data/end11.end") != ZUN_SUCCESS {
                        return ZUN_ERROR;
                    }
                }
            }
            _ => {}
        }
    }
    ZUN_SUCCESS
}

pub unsafe extern "C" fn Ending_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let ending = arg as *mut Ending;
    {
        let anm = &mut *g_AnmManager;
        anm.UnloadAnm(ANM_FILE_STAFF01);
        anm.UnloadAnm(ANM_FILE_STAFF02);
        anm.UnloadAnm(ANM_FILE_STAFF03);

        g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN_FROMGAME;

        anm.UnloadSurface(0);
    }
    ZUN_FREE((*ending).endFileData);

    g_FuncChain.Cut((*ending).drawChain);
    (*ending).drawChain = core::ptr::null_mut();

    // ZUN_DELETE(ending)
    g_ZunMemoryMgr.RemoveFromRegistry(ending as *mut c_void);
    drop(Box::from_raw(ending));

    g_Supervisor.isInEnding = 0;
    g_Supervisor.ReleasePbg3(ED_PBG3_INDEX);
    ZUN_SUCCESS
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

// TEMPORARY debug pointer (removed before the final build).
pub static mut g_DebugEnding: *mut Ending = core::ptr::null_mut();

pub unsafe fn Ending_RegisterChain() -> ZunResult {
    let ending = Box::into_raw(Box::new(Ending::new()));
    g_DebugEnding = ending;
    let _ = g_ZunMemoryMgr.AddToRegistry(
        ending as *mut c_void,
        core::mem::size_of::<Ending>(),
        "Ending",
    );

    (*ending).calcChain = g_FuncChain.CreateElem(Some(Ending_OnUpdate));
    (*(*ending).calcChain).arg = ending as *mut c_void;
    (*(*ending).calcChain).addedCallback = Some(Ending_AddedCallback);
    (*(*ending).calcChain).deletedCallback = Some(Ending_DeletedCallback);
    if g_FuncChain.AddToCalcChain((*ending).calcChain, TH_CHAIN_PRIO_CALC_ENDING) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    (*ending).drawChain = g_FuncChain.CreateElem(Some(Ending_OnDraw));
    (*(*ending).drawChain).arg = ending as *mut c_void;
    g_FuncChain.AddToDrawChain((*ending).drawChain, TH_CHAIN_PRIO_DRAW_ENDING);

    ZUN_SUCCESS
}
