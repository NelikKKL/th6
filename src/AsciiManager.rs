//! Port of `AsciiManager.hpp` + `AsciiManager.cpp` (build 1.02h).

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::AnmIdx::*;
use crate::AnmManager::*;
use crate::Chain::*;
use crate::Global::*;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::*;
use crate::GameManager::{g_GameManager, MAX_CONTINUE_CREDITS};

// ---------------------------------------------------------------------------
// AsciiManager.hpp constants / structs
// ---------------------------------------------------------------------------

pub const TEXT_RIGHT_ARROW: u8 = 0x7f;

pub const ASCII_SCORE_POPUPS_COUNT: usize = 512;
pub const ASCII_STAR_POPUPS_COUNT: usize = 3;
pub const ASCII_TOTAL_POPUPS_COUNT: usize = ASCII_SCORE_POPUPS_COUNT + ASCII_STAR_POPUPS_COUNT;

pub const ASCII_SCORE_POPUPS_START: usize = 0;
pub const ASCII_STAR_POPUPS_START: usize = ASCII_SCORE_POPUPS_COUNT;

pub const ASCII_STRING_COUNT: usize = 256;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct AsciiManagerString {
    pub text: [u8; 64],
    pub position: D3DXVECTOR3,
    pub color: D3DCOLOR,
    pub scale: Float2,
    /// If true, we are drawing the currently selected element of the MainMenu
    /// class.
    pub isSelected: BOOL,
    /// If true, we are drawing an element of the Gui class.
    pub isGui: BOOL,
}

impl Default for AsciiManagerString {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct AsciiManagerPopup {
    pub digits: [u8; 8],
    pub position: D3DXVECTOR3,
    pub color: D3DCOLOR,
    pub timer: ZunTimer,
    pub inUse: u8,
    pub characterCount: u8,
}

impl Default for AsciiManagerPopup {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

pub struct StageMenu {
    /// Current state of this menu.
    pub curState: u32,
    /// Number of frames since last state change.
    pub stateTimer: i32,
    pub vms: [AnmVm; 6],
    pub background: AnmVm,
}

impl StageMenu {
    pub const fn new() -> StageMenu {
        unsafe { core::mem::zeroed() }
    }
}

/// The AsciiManager is responsible for drawing various textual elements on the
/// screen (FPS counter, in-game menus, popups, etc.).
pub struct AsciiManager {
    pub fontVm: AnmVm,
    pub popupVm: AnmVm,
    pub strings: [AsciiManagerString; ASCII_STRING_COUNT],
    pub numStrings: i32,
    pub color: D3DCOLOR,
    pub scale: Float2,
    /// If true, we are drawing an element of the Gui class.
    pub isGui: BOOL,
    /// If true, we are drawing the currently selected element of the MainMenu.
    pub isSelected: BOOL,
    pub nextScorePopup: i32,
    pub nextStarPopup: i32,
    /// Menu shown when the player presses the menu button while in-game.
    pub gameMenu: StageMenu,
    /// Menu shown when the player dies after losing their last life.
    pub retryMenu: StageMenu,
    pub popups: [AsciiManagerPopup; ASCII_TOTAL_POPUPS_COUNT],
}

pub const POWER_UP_DIGIT_HACK: u8 = 10;

impl AsciiManager {
    pub const fn new() -> AsciiManager {
        unsafe { core::mem::zeroed() }
    }

    pub unsafe fn InitializeVms(&mut self) {
        *self = core::mem::zeroed();

        self.color = COLOR_WHITE;
        self.scale.x = 1.0;
        self.scale.y = 1.0;

        self.popupVm.flags.anchor = AnmVmAnchor_TopLeft;

        (*g_AnmManager).SetNewSprite(&mut self.popupVm, 0);
        // BUG: That's not how your sprite numbers work ZUN
        (*g_AnmManager).SetNewSprite(&mut self.fontVm, ' ' as i32);

        self.popupVm.pos.z = 0.1;
        self.isSelected = FALSE;
    }

    pub unsafe fn DrawStrings(&mut self) {
        let mut guiString: BOOL = TRUE;
        self.fontVm.flags.isVisible = 1;
        self.fontVm.flags.anchor = AnmVmAnchor_TopLeft;

        for i in 0..self.numStrings as usize {
            let string = self.strings[i];
            self.fontVm.pos = string.position;
            self.fontVm.scaleX = string.scale.x;
            self.fontVm.scaleY = string.scale.y;
            let charWidth = 14.0 * string.scale.x;
            if guiString != string.isGui {
                guiString = string.isGui;
                if guiString != 0 {
                    g_Supervisor.viewport.X = g_GameManager.gameRegionPosition.x as u32;
                    g_Supervisor.viewport.Y = g_GameManager.gameRegionPosition.y as u32;
                    g_Supervisor.viewport.Width = g_GameManager.gameRegionSize.x as u32;
                    g_Supervisor.viewport.Height = g_GameManager.gameRegionSize.y as u32;
                    crate::dx::dev().SetViewport(&g_Supervisor.viewport);
                } else {
                    g_Supervisor.viewport.X = 0;
                    g_Supervisor.viewport.Y = 0;
                    g_Supervisor.viewport.Width = GAME_WINDOW_WIDTH as u32;
                    g_Supervisor.viewport.Height = GAME_WINDOW_HEIGHT as u32;
                    crate::dx::dev().SetViewport(&g_Supervisor.viewport);
                }
            }
            let mut textIdx: usize = 0;
            while string.text[textIdx] != 0 {
                let ch = string.text[textIdx];
                if ch == b'\n' {
                    self.fontVm.pos.y = 16.0 * string.scale.y + self.fontVm.pos.y;
                    self.fontVm.pos.x = string.position.x;
                } else if ch == b' ' {
                    self.fontVm.pos.x += charWidth;
                } else {
                    if string.isSelected == 0 {
                        self.fontVm.sprite = (*g_AnmManager)
                            .GetSprite(ch as i32 + ANM_SPRITE_ASCII_FONT_SPRITE(' ' as i32));
                        self.fontVm.color = string.color;
                    } else {
                        self.fontVm.sprite = (*g_AnmManager)
                            .GetSprite(ch as i32 + ANM_SPRITE_ASCIIS_FONT_SPRITE(' ' as i32));
                        self.fontVm.color = COLOR_WHITE;
                    }
                    (*g_AnmManager).Draw2D(&mut self.fontVm);
                    self.fontVm.pos.x += charWidth;
                }
                textIdx += 1;
            }
        }
    }

    pub unsafe fn DrawPopupsWithHwVertexProcessing(&mut self) {
        g_Supervisor.viewport.X = g_GameManager.gameRegionPosition.x as u32;
        g_Supervisor.viewport.Y = g_GameManager.gameRegionPosition.y as u32;
        g_Supervisor.viewport.Width = g_GameManager.gameRegionSize.x as u32;
        g_Supervisor.viewport.Height = g_GameManager.gameRegionSize.y as u32;
        crate::dx::dev().SetViewport(&g_Supervisor.viewport);

        for i in 0..ASCII_TOTAL_POPUPS_COUNT {
            let currentPopup = self.popups[i];
            if currentPopup.inUse == 0 {
                continue;
            }

            self.popupVm.pos.x = currentPopup.position.x - currentPopup.characterCount as f32 * 4.0;
            self.popupVm.pos.y = currentPopup.position.y;
            self.popupVm.color = currentPopup.color;

            let mut j = currentPopup.characterCount as i32;
            while j > 0 {
                let currentDigit = currentPopup.digits[(j - 1) as usize];
                self.popupVm.sprite = (*g_AnmManager).GetSprite(currentDigit as i32 + ANM_SPRITE_SCORE_TEXT);
                if currentDigit >= POWER_UP_DIGIT_HACK {
                    // Dimensions of the "Power Up" text
                    self.popupVm.matrix.m[0][0] = 48.0 / 256.0;
                    self.popupVm.matrix.m[1][1] = 8.0 / 256.0;
                    (*g_AnmManager).Draw3D(&mut self.popupVm);
                    // Dimensions of normal popup text
                    self.popupVm.matrix.m[0][0] = 8.0 / 256.0;
                    self.popupVm.matrix.m[1][1] = 8.0 / 256.0;
                } else {
                    (*g_AnmManager).Draw3D(&mut self.popupVm);
                }

                self.popupVm.pos.x += 8.0;
                j -= 1;
            }
        }
    }

    pub unsafe fn DrawPopupsWithoutHwVertexProcessing(&mut self) {
        g_Supervisor.viewport.X = g_GameManager.gameRegionPosition.x as u32;
        g_Supervisor.viewport.Y = g_GameManager.gameRegionPosition.y as u32;
        g_Supervisor.viewport.Width = g_GameManager.gameRegionSize.x as u32;
        g_Supervisor.viewport.Height = g_GameManager.gameRegionSize.y as u32;
        crate::dx::dev().SetViewport(&g_Supervisor.viewport);

        for i in 0..ASCII_TOTAL_POPUPS_COUNT {
            let currentPopup = self.popups[i];
            if currentPopup.inUse == 0 {
                continue;
            }

            self.popupVm.pos.x = currentPopup.position.x - currentPopup.characterCount as f32 * 4.0;
            self.popupVm.pos.y = currentPopup.position.y;
            self.popupVm.color = currentPopup.color;

            let mut j = currentPopup.characterCount as i32;
            while j > 0 {
                let currentDigit = currentPopup.digits[(j - 1) as usize];
                self.popupVm.sprite = (*g_AnmManager).GetSprite(currentDigit as i32 + ANM_SPRITE_SCORE_TEXT);
                if currentDigit >= POWER_UP_DIGIT_HACK {
                    // Dimensions of the "Power Up" text
                    self.popupVm.matrix.m[0][0] = 48.0 / 256.0;
                    self.popupVm.matrix.m[1][1] = 8.0 / 256.0;
                    (*g_AnmManager).Draw2D(&mut self.popupVm);
                    // Dimensions of normal popup text
                    self.popupVm.matrix.m[0][0] = 8.0 / 256.0;
                    self.popupVm.matrix.m[1][1] = 8.0 / 256.0;
                } else {
                    (*g_AnmManager).Draw3D(&mut self.popupVm);
                }

                self.popupVm.pos.x += 8.0;
                j -= 1;
            }
        }
    }

    pub unsafe fn AddString(&mut self, position: &D3DXVECTOR3, text: &str) {
        if self.numStrings >= ASCII_STRING_COUNT as i32 {
            return;
        }

        let idx = self.numStrings as usize;
        self.numStrings += 1;
        let curString = &mut self.strings[idx];
        // Hello unguarded strcpy my old friend. If text is bigger than 64
        // characters, kboom. (Clamped to the buffer size in the port.)
        let bytes = text.as_bytes();
        let n = bytes.len().min(curString.text.len() - 1);
        curString.text[..n].copy_from_slice(&bytes[..n]);
        curString.text[n] = 0;
        curString.position = *position;
        curString.color = self.color;
        curString.scale.x = self.scale.x;
        curString.scale.y = self.scale.y;
        curString.isGui = self.isGui;
        if g_Supervisor.IsSoftwareTexturing() != 0 {
            curString.isSelected = self.isSelected;
        } else {
            curString.isSelected = FALSE;
        }
    }

    /// C++ variadic `AddFormatText`; callers format the string with `format!`.
    pub unsafe fn AddFormatText(&mut self, position: &D3DXVECTOR3, text: &str) {
        self.AddString(position, text);
    }

    pub unsafe fn CreateScorePopup(&mut self, position: &D3DXVECTOR3, mut score: i32, color: D3DCOLOR) {
        if self.nextScorePopup >= ASCII_SCORE_POPUPS_COUNT as i32 {
            self.nextScorePopup = 0;
        }

        let idx = ASCII_SCORE_POPUPS_START + self.nextScorePopup as usize;
        let popup = &mut self.popups[idx];
        popup.inUse = 1;
        let mut characterCount: i32 = 0;

        // Negative "scores" display "PowerUp" instead
        if score >= 0 {
            while score != 0 {
                popup.digits[characterCount as usize] = (score % 10) as u8;
                characterCount += 1;
                score /= 10;
            }
        } else {
            popup.digits[characterCount as usize] = POWER_UP_DIGIT_HACK;
            characterCount += 1;
        }

        if characterCount == 0 {
            popup.digits[characterCount as usize] = 0;
            characterCount += 1;
        }

        popup.characterCount = characterCount as u8;
        popup.color = color;
        popup.timer.SetCurrent(0);
        popup.position = *position;

        self.nextScorePopup += 1;
    }

    pub unsafe fn CreateStarPopup(&mut self, position: &D3DXVECTOR3, mut score: i32, color: D3DCOLOR) {
        if self.nextStarPopup >= ASCII_STAR_POPUPS_COUNT as i32 {
            self.nextStarPopup = 0;
        }

        let idx = ASCII_STAR_POPUPS_START + self.nextStarPopup as usize;
        let popup = &mut self.popups[idx];
        popup.inUse = 1;
        let mut characterCount: i32 = 0;

        // Negative "scores" display "PowerUp" instead
        if score >= 0 {
            while score != 0 {
                popup.digits[characterCount as usize] = (score % 10) as u8;
                characterCount += 1;
                score /= 10;
            }
        } else {
            popup.digits[characterCount as usize] = POWER_UP_DIGIT_HACK;
            characterCount += 1;
        }

        if characterCount == 0 {
            popup.digits[characterCount as usize] = 0;
            characterCount += 1;
        }

        popup.characterCount = characterCount as u8;
        popup.color = color;
        popup.timer.SetCurrent(0);
        popup.position = *position;

        self.nextStarPopup += 1;
    }

    pub fn ResetStrings(&mut self) {
        self.numStrings = 0;
    }

    pub fn SetColor(&mut self, color: D3DCOLOR) {
        self.color = color;
    }

    pub fn SetScale(&mut self, x: f32, y: f32) {
        self.scale.x = x;
        self.scale.y = y;
    }

    pub fn SetIsGuiMode(&mut self, isGui: BOOL) {
        self.isGui = isGui;
    }

    pub fn SetIsSelected(&mut self, isSelected: BOOL) {
        self.isSelected = isSelected;
    }
}

pub static mut g_AsciiManager: AsciiManager = AsciiManager::new();

pub static mut g_AsciiMgrCalcChain: ChainElem = ChainElem::zeroed();
pub static mut g_AsciiManagerOnDrawMenusChain: ChainElem = ChainElem::zeroed();
pub static mut g_AsciiManagerOnDrawPopupsChainElem: ChainElem = ChainElem::zeroed();

// ---------------------------------------------------------------------------
// Game menu (pause menu)
// ---------------------------------------------------------------------------

const GAME_MENU_PAUSE_OPENING: u32 = 0;
const GAME_MENU_PAUSE_CURSOR_UNPAUSE: u32 = 1;
const GAME_MENU_PAUSE_CURSOR_QUIT: u32 = 2;
const GAME_MENU_PAUSE_SELECTED_UNPAUSE: u32 = 3;
const GAME_MENU_QUIT_CURSOR_YES: u32 = 4;
const GAME_MENU_QUIT_CURSOR_NO: u32 = 5;
const GAME_MENU_QUIT_SELECTED_YES: u32 = 6;

const GAME_MENU_SPRITE_TITLE_PAUSE: usize = 0;
const GAME_MENU_SPRITE_CURSOR_UNPAUSE: usize = 1;
const GAME_MENU_SPRITE_CURSOR_QUIT: usize = 2;
const GAME_MENU_SPRITE_TITLE_QUIT: usize = 3;
const GAME_MENU_SPRITE_CURSOR_YES: usize = 4;
const GAME_MENU_SPRITE_CURSOR_NO: usize = 5;

const GAME_MENU_SPRITES_START_PAUSE: usize = GAME_MENU_SPRITE_TITLE_PAUSE;
const GAME_MENU_SPRITES_COUNT_PAUSE: usize = 3;
const GAME_MENU_SPRITES_END_PAUSE: usize = GAME_MENU_SPRITES_START_PAUSE + GAME_MENU_SPRITES_COUNT_PAUSE;
const GAME_MENU_SPRITES_START_QUIT: usize = GAME_MENU_SPRITE_TITLE_QUIT;
const GAME_MENU_SPRITES_COUNT_QUIT: usize = 3;
const GAME_MENU_SPRITES_END_QUIT: usize = GAME_MENU_SPRITES_START_QUIT + GAME_MENU_SPRITES_COUNT_QUIT;

impl StageMenu {
    pub unsafe fn OnUpdateGameMenu(&mut self) -> i32 {
        if WAS_PRESSED(TH_BUTTON_MENU) {
            self.curState = GAME_MENU_PAUSE_SELECTED_UNPAUSE;
            for i in 0..6 {
                if self.vms[i].IsVisible() != 0 {
                    self.vms[i].pendingInterrupt = 2;
                }
            }
            self.stateTimer = 0;
            self.background.pendingInterrupt = 1;
        }
        if WAS_PRESSED(TH_BUTTON_Q) {
            self.curState = GAME_MENU_QUIT_SELECTED_YES;
            for i in 0..6 {
                if self.vms[i].IsVisible() != 0 {
                    self.vms[i].pendingInterrupt = 2;
                }
            }
            self.stateTimer = 0;
        }
        match self.curState {
            GAME_MENU_PAUSE_OPENING | GAME_MENU_PAUSE_CURSOR_UNPAUSE => {
                if self.curState == GAME_MENU_PAUSE_OPENING {
                    for i in 0..6 {
                        (*g_AnmManager).SetScript(&mut self.vms[i], i as i32 + 2);
                    }
                    for i in GAME_MENU_SPRITES_START_PAUSE..GAME_MENU_SPRITES_END_PAUSE {
                        self.vms[i].pendingInterrupt = 1;
                    }
                    self.curState += 1;
                    self.stateTimer = 0;
                    if g_Supervisor.lockableBackbuffer != 0 {
                        (*g_AnmManager).RequestBackBufferCopy(
                            ANM_FILE_CAPTURE,
                            GAME_REGION_POS_X as i32,
                            GAME_REGION_POS_Y as i32,
                            GAME_REGION_WIDTH as i32,
                            GAME_REGION_HEIGHT as i32,
                        );
                        (*g_AnmManager).SetScript(&mut self.background, ANM_SCRIPT_CAPTURE_PAUSE_BG);
                        self.background.pos.x = GAME_REGION_POS_X;
                        self.background.pos.y = GAME_REGION_POS_Y;
                        self.background.pos.z = 0.0;
                    }
                }
                // fallthrough: case GAME_MENU_PAUSE_CURSOR_UNPAUSE
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].color = COLOR_LIGHT_RED;
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].color = COLOR_SET_ALPHA(COLOR_GREY, 0x80);
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].scaleX = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].scaleY = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].scaleX = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].scaleY = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                if self.stateTimer >= 4 {
                    if WAS_PRESSED(TH_BUTTON_UP) || WAS_PRESSED(TH_BUTTON_DOWN) {
                        self.curState = GAME_MENU_PAUSE_CURSOR_QUIT;
                    }
                    if WAS_PRESSED(TH_BUTTON_SHOOT) {
                        for i in GAME_MENU_SPRITES_START_PAUSE..GAME_MENU_SPRITES_END_PAUSE {
                            self.vms[i].pendingInterrupt = 2;
                        }
                        self.curState = GAME_MENU_PAUSE_SELECTED_UNPAUSE;
                        self.stateTimer = 0;
                        self.background.pendingInterrupt = 1;
                    }
                }
            }
            GAME_MENU_PAUSE_CURSOR_QUIT => {
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].color = COLOR_SET_ALPHA(COLOR_GREY, 0x80);
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].color = COLOR_LIGHT_RED;
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].scaleX = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].scaleY = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].scaleX = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].scaleY = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_UNPAUSE].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                self.vms[GAME_MENU_SPRITE_CURSOR_QUIT].offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                if self.stateTimer >= 4 {
                    if WAS_PRESSED(TH_BUTTON_UP) || WAS_PRESSED(TH_BUTTON_DOWN) {
                        self.curState = GAME_MENU_PAUSE_CURSOR_UNPAUSE;
                    }
                    if WAS_PRESSED(TH_BUTTON_SHOOT) {
                        for i in GAME_MENU_SPRITES_START_PAUSE..GAME_MENU_SPRITES_END_PAUSE {
                            self.vms[i].pendingInterrupt = 2;
                        }
                        for i in GAME_MENU_SPRITES_START_QUIT..GAME_MENU_SPRITES_END_QUIT {
                            self.vms[i].pendingInterrupt = 1;
                        }
                        self.curState = GAME_MENU_QUIT_CURSOR_NO;
                        self.stateTimer = 0;
                    }
                }
            }
            GAME_MENU_PAUSE_SELECTED_UNPAUSE => {
                /* Close menu, wait 20 frames for the animation? */
                if self.stateTimer >= 20 {
                    self.curState = GAME_MENU_PAUSE_OPENING;
                    g_GameManager.isInGameMenu = 0;
                    for i in 0..6 {
                        self.vms[i].SetInvisible();
                    }
                }
            }
            GAME_MENU_QUIT_CURSOR_YES => {
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].color = COLOR_LIGHT_RED;
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].color = COLOR_SET_ALPHA(COLOR_GREY, 0x80);
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].scaleX = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].scaleY = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].scaleX = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].scaleY = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                if self.stateTimer >= 4 {
                    if WAS_PRESSED(TH_BUTTON_UP) || WAS_PRESSED(TH_BUTTON_DOWN) {
                        self.curState = GAME_MENU_QUIT_CURSOR_NO;
                    }
                    if WAS_PRESSED(TH_BUTTON_SHOOT) {
                        for i in GAME_MENU_SPRITES_START_QUIT..GAME_MENU_SPRITES_END_QUIT {
                            self.vms[i].pendingInterrupt = 2;
                        }
                        self.curState = GAME_MENU_QUIT_SELECTED_YES;
                        self.stateTimer = 0;
                    }
                }
            }
            GAME_MENU_QUIT_CURSOR_NO => {
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].color = COLOR_SET_ALPHA(COLOR_GREY, 0x80);
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].color = COLOR_LIGHT_RED;
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].scaleX = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].scaleY = 1.5;
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].scaleX = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].scaleY = 1.7;
                self.vms[GAME_MENU_SPRITE_CURSOR_YES].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                self.vms[GAME_MENU_SPRITE_CURSOR_NO].offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                if self.stateTimer >= 4 {
                    if WAS_PRESSED(TH_BUTTON_UP) || WAS_PRESSED(TH_BUTTON_DOWN) {
                        self.curState = GAME_MENU_QUIT_CURSOR_YES;
                    }
                    if WAS_PRESSED(TH_BUTTON_SHOOT) {
                        for i in GAME_MENU_SPRITES_START_PAUSE..GAME_MENU_SPRITES_END_PAUSE {
                            self.vms[i].pendingInterrupt = 1;
                        }
                        for i in GAME_MENU_SPRITES_START_QUIT..GAME_MENU_SPRITES_END_QUIT {
                            self.vms[i].pendingInterrupt = 2;
                        }
                        self.curState = GAME_MENU_PAUSE_CURSOR_QUIT;
                        self.stateTimer = 0;
                    }
                }
            }
            GAME_MENU_QUIT_SELECTED_YES => {
                if self.stateTimer >= 20 {
                    self.curState = GAME_MENU_PAUSE_OPENING;
                    g_GameManager.isInGameMenu = 0;
                    g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
                    for i in 0..6 {
                        self.vms[i].SetInvisible();
                    }
                }
            }
            _ => {}
        }
        for i in 0..6 {
            (*g_AnmManager).RunAnm(&mut self.vms[i]);
        }
        if g_Supervisor.lockableBackbuffer != 0 {
            (*g_AnmManager).RunAnm(&mut self.background);
        }
        self.stateTimer += 1;
        0
    }

    pub unsafe fn OnDrawGameMenu(&mut self) {
        if g_GameManager.isInGameMenu != 0 {
            g_Supervisor.viewport.X = g_GameManager.gameRegionPosition.x as u32;
            g_Supervisor.viewport.Y = g_GameManager.gameRegionPosition.y as u32;
            g_Supervisor.viewport.Width = g_GameManager.gameRegionSize.x as u32;
            g_Supervisor.viewport.Height = g_GameManager.gameRegionSize.y as u32;
            crate::dx::dev().SetViewport(&g_Supervisor.viewport);
            if g_Supervisor.lockableBackbuffer != 0 && self.curState != GAME_MENU_PAUSE_OPENING {
                let mut background = self.background;
                background.flags.zWriteDisable = 1;
                (*g_AnmManager).Draw2D(&mut background);
            }
            for i in 0..6 {
                if self.vms[i].IsVisible() != 0 {
                    (*g_AnmManager).Draw2D(&mut self.vms[i]);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Retry menu
// ---------------------------------------------------------------------------

const RETRY_MENU_OPENING: u32 = 0;
const RETRY_MENU_CURSOR_YES: u32 = 1;
const RETRY_MENU_CURSOR_NO: u32 = 2;
const RETRY_MENU_SELECTED_YES: u32 = 3;
const RETRY_MENU_SELECTED_NO: u32 = 4;

const RETRY_MENU_SPRITE_TITLE: usize = 0;
const RETRY_MENU_SPRITE_RETRIES_LABEL: usize = 1;
const RETRY_MENU_SPRITE_YES: usize = 2;
const RETRY_MENU_SPRITE_NO: usize = 3;
const RETRY_MENU_SPRITE_RETRIES_NUMBER: usize = 4;

const RETRY_MENU_SPRITES_START: usize = RETRY_MENU_SPRITE_TITLE;
const RETRY_MENU_SPRITES_COUNT: usize = 4;
const RETRY_MENU_SPRITES_END: usize = RETRY_MENU_SPRITES_START + RETRY_MENU_SPRITES_COUNT;

impl StageMenu {
    pub unsafe fn OnUpdateRetryMenu(&mut self) -> i32 {
        if g_GameManager.isInPracticeMode != 0 {
            g_GameManager.isInRetryMenu = 0;
            g_GameManager.guiScore = g_GameManager.score;
            g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN_FROMGAME;
            return 1;
        }
        if g_GameManager.isInReplay != 0 {
            g_GameManager.isInRetryMenu = 0;
            g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU_REPLAY;
            g_GameManager.guiScore = g_GameManager.score;
            return 1;
        }
        if (g_GameManager.continuesUsed as i32) >= MAX_CONTINUE_CREDITS
            || (g_GameManager.difficulty as i32) >= EXTRA as i32
        {
            g_GameManager.isInRetryMenu = 0;
            g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN_FROMGAME;
            g_GameManager.guiScore = g_GameManager.score;
            return 1;
        }
        let mut run_cursor_yes = false;
        match self.curState {
            RETRY_MENU_OPENING => {
                if self.stateTimer == 0 {
                    for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
                        if i < 2 {
                            (*g_AnmManager).SetScript(&mut self.vms[i], i as i32 + 8);
                        } else {
                            (*g_AnmManager).SetScript(&mut self.vms[i], i as i32 + 4);
                        }
                        self.vms[i].pendingInterrupt = 1;
                    }
                    if g_Supervisor.lockableBackbuffer != 0 {
                        (*g_AnmManager).RequestBackBufferCopy(
                            ANM_FILE_CAPTURE,
                            GAME_REGION_POS_X as i32,
                            GAME_REGION_POS_Y as i32,
                            GAME_REGION_WIDTH as i32,
                            GAME_REGION_HEIGHT as i32,
                        );
                        (*g_AnmManager).SetScript(&mut self.background, ANM_SCRIPT_CAPTURE_PAUSE_BG);
                        self.background.pos.x = GAME_REGION_POS_X;
                        self.background.pos.y = GAME_REGION_POS_Y;
                        self.background.pos.z = 0.0;
                    }
                }
                if self.stateTimer > 8 {
                    // break out of the switch
                } else {
                    self.curState += RETRY_MENU_CURSOR_NO;
                    self.stateTimer = 0;
                    run_cursor_yes = true;
                }
            }
            RETRY_MENU_CURSOR_YES => {
                run_cursor_yes = true;
            }
            RETRY_MENU_CURSOR_NO => {
                self.vms[RETRY_MENU_SPRITE_NO].color = COLOR_LIGHT_RED;
                self.vms[RETRY_MENU_SPRITE_YES].color = COLOR_SET_ALPHA(COLOR_GREY, 0x80);
                self.vms[RETRY_MENU_SPRITE_YES].scaleX = 1.5;
                self.vms[RETRY_MENU_SPRITE_YES].scaleY = 1.5;
                self.vms[RETRY_MENU_SPRITE_NO].scaleX = 1.7;
                self.vms[RETRY_MENU_SPRITE_NO].scaleY = 1.7;
                self.vms[RETRY_MENU_SPRITE_NO].offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
                self.vms[RETRY_MENU_SPRITE_YES].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                if self.stateTimer >= 30 {
                    if WAS_PRESSED(TH_BUTTON_UP) || WAS_PRESSED(TH_BUTTON_DOWN) {
                        self.curState = RETRY_MENU_CURSOR_YES;
                    }
                    if WAS_PRESSED(TH_BUTTON_SHOOT) {
                        for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
                            self.vms[i].pendingInterrupt = 2;
                        }
                        self.curState = RETRY_MENU_SELECTED_NO;
                        self.stateTimer = 0;
                    }
                }
            }
            RETRY_MENU_SELECTED_NO => {
                if self.stateTimer >= 20 {
                    self.curState = RETRY_MENU_OPENING;
                    self.stateTimer = 0;
                    g_GameManager.isInRetryMenu = 0;
                    g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN_FROMGAME;
                    for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
                        self.vms[i].SetInvisible();
                    }
                    g_GameManager.guiScore = g_GameManager.score;
                    return 0;
                }
            }
            RETRY_MENU_SELECTED_YES => {
                if self.stateTimer >= 30 {
                    self.curState = RETRY_MENU_OPENING;
                    self.stateTimer = 0;
                    g_GameManager.isInRetryMenu = 0;
                    for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
                        self.vms[i].SetInvisible();
                    }
                    g_GameManager.continuesUsed = g_GameManager.continuesUsed.wrapping_add(1);
                    g_GameManager.guiScore = g_GameManager.continuesUsed as u32;
                    g_GameManager.nextScoreIncrement = 0;
                    g_GameManager.score = g_GameManager.guiScore;
                    g_GameManager.livesRemaining = g_Supervisor.defaultConfig.lifeCount as i8;
                    g_GameManager.bombsRemaining = g_Supervisor.defaultConfig.bombCount as i8;
                    g_GameManager.grazeInStage = 0;
                    g_GameManager.pointItemsCollectedInStage = 0;
                    g_GameManager.currentPower = 0;
                    g_GameManager.livesEarned = 0;
                    crate::Gui::g_Gui.redrawFrames.lifeIcons = 2;
                    crate::Gui::g_Gui.redrawFrames.bombIcons = 2;
                    crate::Gui::g_Gui.redrawFrames.grazeCounter = 2;
                    crate::Gui::g_Gui.redrawFrames.pointItemCounter = 2;
                    crate::Gui::g_Gui.redrawFrames.powerGauge = 2;
                    return 0;
                }
            }
            _ => {}
        }
        if run_cursor_yes {
            self.vms[RETRY_MENU_SPRITE_YES].color = COLOR_LIGHT_RED;
            self.vms[RETRY_MENU_SPRITE_NO].color = COLOR_SET_ALPHA(COLOR_GREY, 0x80);
            self.vms[RETRY_MENU_SPRITE_YES].scaleX = 1.7;
            self.vms[RETRY_MENU_SPRITE_YES].scaleY = 1.7;
            self.vms[RETRY_MENU_SPRITE_NO].scaleX = 1.5;
            self.vms[RETRY_MENU_SPRITE_NO].scaleY = 1.5;
            self.vms[RETRY_MENU_SPRITE_YES].offset = D3DXVECTOR3::new(-4.0, -4.0, 0.0);
            self.vms[RETRY_MENU_SPRITE_NO].offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
            if self.stateTimer >= 4 {
                if WAS_PRESSED(TH_BUTTON_UP) || WAS_PRESSED(TH_BUTTON_DOWN) {
                    self.curState = RETRY_MENU_CURSOR_NO;
                }
                if WAS_PRESSED(TH_BUTTON_SHOOT) {
                    for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
                        self.vms[i].pendingInterrupt = 2;
                    }
                    self.curState = RETRY_MENU_SELECTED_YES;
                    self.background.pendingInterrupt = 1;
                    self.stateTimer = 0;
                }
            }
        }
        for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
            (*g_AnmManager).RunAnm(&mut self.vms[i]);
        }
        if g_Supervisor.lockableBackbuffer != 0 {
            (*g_AnmManager).RunAnm(&mut self.background);
        }
        self.stateTimer += 1;
        0
    }

    pub unsafe fn OnDrawRetryMenu(&mut self) {
        if g_GameManager.isInRetryMenu != 0 {
            g_Supervisor.viewport.X = g_GameManager.gameRegionPosition.x as u32;
            g_Supervisor.viewport.Y = g_GameManager.gameRegionPosition.y as u32;
            g_Supervisor.viewport.Width = g_GameManager.gameRegionSize.x as u32;
            g_Supervisor.viewport.Height = g_GameManager.gameRegionSize.y as u32;
            crate::dx::dev().SetViewport(&g_Supervisor.viewport);
            if g_Supervisor.lockableBackbuffer != 0
                && (self.curState != RETRY_MENU_OPENING || self.stateTimer > 2)
            {
                (*g_AnmManager).Draw2D(&mut self.background);
            }
            if self.curState == RETRY_MENU_CURSOR_YES || self.curState == RETRY_MENU_CURSOR_NO {
                self.vms[RETRY_MENU_SPRITE_RETRIES_NUMBER] = self.vms[RETRY_MENU_SPRITE_RETRIES_LABEL];
                self.vms[RETRY_MENU_SPRITE_RETRIES_NUMBER].pos.x +=
                    8.0 * self.vms[RETRY_MENU_SPRITE_RETRIES_NUMBER].scaleX;
                self.vms[RETRY_MENU_SPRITE_RETRIES_NUMBER].sprite = (*g_AnmManager).GetSprite(
                    ANM_SPRITE_ASCII_FONT_SPRITE(' ' as i32) + '0' as i32 + MAX_CONTINUE_CREDITS
                        - g_GameManager.continuesUsed as i32,
                );
                (*g_AnmManager).Draw2D(&mut self.vms[RETRY_MENU_SPRITE_RETRIES_NUMBER]);
            }
            for i in RETRY_MENU_SPRITES_START..RETRY_MENU_SPRITES_END {
                if self.vms[i].IsVisible() != 0 {
                    (*g_AnmManager).Draw2D(&mut self.vms[i]);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn AsciiManager_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let mgr = arg as *mut AsciiManager;

    if g_GameManager.isInGameMenu == 0 && g_GameManager.isInRetryMenu == 0 {
        for i in 0..ASCII_TOTAL_POPUPS_COUNT {
            if (*mgr).popups[i].inUse == 0 {
                continue;
            }
            (*mgr).popups[i].position.y -= 0.5 * g_Supervisor.gameSpeed;
            (*mgr).popups[i].timer.Tick();
            if (*mgr).popups[i].timer > 60 {
                (*mgr).popups[i].inUse = 0;
            }
        }
    } else if g_GameManager.isInGameMenu != 0 {
        (*mgr).gameMenu.OnUpdateGameMenu();
    }
    if g_GameManager.isInRetryMenu != 0 {
        (*mgr).retryMenu.OnUpdateRetryMenu();
    }

    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn AsciiManager_OnDrawMenus(arg: *mut c_void) -> ChainCallbackResult {
    let mgr = arg as *mut AsciiManager;

    (*mgr).DrawStrings();
    (*mgr).ResetStrings();
    (*mgr).gameMenu.OnDrawGameMenu();
    (*mgr).retryMenu.OnDrawRetryMenu();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn AsciiManager_OnDrawPopups(arg: *mut c_void) -> ChainCallbackResult {
    let mgr = arg as *mut AsciiManager;

    if g_Supervisor.hasD3dHardwareVertexProcessing != 0 {
        (*mgr).DrawPopupsWithHwVertexProcessing();
    } else {
        (*mgr).DrawPopupsWithoutHwVertexProcessing();
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn AsciiManager_AddedCallback(arg: *mut c_void) -> ZunResult {
    let s = arg as *mut AsciiManager;

    if (*g_AnmManager).LoadAnm(ANM_FILE_ASCII, "data/ascii.anm", ANM_OFFSET_ASCII) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_ASCIIS, "data/asciis.anm", ANM_OFFSET_ASCIIS) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    if (*g_AnmManager).LoadAnm(ANM_FILE_CAPTURE, "data/capture.anm", ANM_OFFSET_CAPTURE) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    (*s).InitializeVms();
    ZUN_SUCCESS
}

unsafe extern "C" fn AsciiManager_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let _s = arg as *mut AsciiManager;

    (*g_AnmManager).UnloadAnm(ANM_FILE_ASCII);
    (*g_AnmManager).UnloadAnm(ANM_FILE_ASCIIS);
    (*g_AnmManager).UnloadAnm(ANM_FILE_CAPTURE);
    ZUN_SUCCESS
}

pub unsafe fn AsciiManager_RegisterChain() -> ZunResult {
    let mgr: *mut AsciiManager = &raw mut g_AsciiManager;

    g_AsciiMgrCalcChain.SetCallback(Some(AsciiManager_OnUpdate));
    g_AsciiMgrCalcChain.addedCallback = Some(AsciiManager_AddedCallback);
    g_AsciiMgrCalcChain.deletedCallback = Some(AsciiManager_DeletedCallback);
    g_AsciiMgrCalcChain.arg = mgr as *mut c_void;
    if g_FuncChain.AddToCalcChain(&raw mut g_AsciiMgrCalcChain, TH_CHAIN_PRIO_CALC_ASCIIMANAGER) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    g_AsciiManagerOnDrawMenusChain.SetCallback(Some(AsciiManager_OnDrawMenus));
    g_AsciiManagerOnDrawMenusChain.arg = mgr as *mut c_void;
    g_FuncChain.AddToDrawChain(&raw mut g_AsciiManagerOnDrawMenusChain, TH_CHAIN_PRIO_DRAW_ASCIIMANAGER_MENUS);

    g_AsciiManagerOnDrawPopupsChainElem.SetCallback(Some(AsciiManager_OnDrawPopups));
    g_AsciiManagerOnDrawPopupsChainElem.arg = mgr as *mut c_void;
    g_FuncChain.AddToDrawChain(&raw mut g_AsciiManagerOnDrawPopupsChainElem, TH_CHAIN_PRIO_DRAW_ASCIIMANAGER_POPUPS);

    ZUN_SUCCESS
}

pub unsafe fn AsciiManager_CutChain() {
    g_FuncChain.Cut(&raw mut g_AsciiMgrCalcChain);
    g_FuncChain.Cut(&raw mut g_AsciiManagerOnDrawMenusChain);

    // What about g_AsciiManagerOnDrawPopupsChainElem? It looks like zun forgot
    // to free it!
    // Since 1.00, this misses the separate popup chain added by the draw split.
}
