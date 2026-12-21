//! Port of `Gui.hpp` + `Gui.cpp` (build 1.02h).

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::AnmIdx::*;
use crate::AnmManager::*;
use crate::AsciiManager::g_AsciiManager;
use crate::Chain::*;
use crate::GameManager::{
    g_GameManager, ExtraStage, Stage1, Stage2, Stage3, Stage4, Stage5, Stage6, MAX_POWER,
};
use crate::Global::*;
use crate::SoundPlayer::{g_SoundPlayer, SOUND_SPELLCARD, SOUND_TIMER_WARNING};
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::*;
use crate::i18n::*;

// ---------------------------------------------------------------------------
// Gui.hpp
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiRedrawCounters {
    pub lifeIcons: u32,
    pub bombIcons: u32,
    pub powerGauge: u32,
    pub grazeCounter: u32,
    pub pointItemCounter: u32,
}

impl GuiRedrawCounters {
    pub fn from_bits(bits: u32) -> GuiRedrawCounters {
        GuiRedrawCounters {
            lifeIcons: bits & 3,
            bombIcons: (bits >> 2) & 3,
            powerGauge: (bits >> 4) & 3,
            grazeCounter: (bits >> 6) & 3,
            pointItemCounter: (bits >> 8) & 3,
        }
    }
    pub fn bits(&self) -> u32 {
        (self.lifeIcons & 3)
            | ((self.bombIcons & 3) << 2)
            | ((self.powerGauge & 3) << 4)
            | ((self.grazeCounter & 3) << 6)
            | ((self.pointItemCounter & 3) << 8)
    }
}

pub const MSG_SCRIPTS_PER_CHARACTER: i32 = 10;

#[inline]
pub fn MSG_SCRIPT_ID(character: i32, num: i32) -> i32 {
    num + character * MSG_SCRIPTS_PER_CHARACTER
}

pub struct Gui {
    pub redrawFrames: GuiRedrawCounters,
    pub r#impl: *mut GuiImpl,
    pub bombNameBarLength: f32,
    pub spellcardNameBarLength: f32,
    pub bossUIAlpha: u32,
    pub bossLifeCount: i32,
    pub spellcardSecondsRemaining: i32,
    pub lastSpellcardSecondsRemaining: i32,
    pub bossPresent: bool,
    pub bossHealthBarValue: f32,
    pub bossHealthBarDisplay: f32,
}

impl Gui {
    pub const fn new() -> Gui {
        unsafe { core::mem::zeroed() }
    }

    pub fn SetBossHealthBar(&mut self, val: f32) {
        self.bossHealthBarValue = val;
    }

    pub fn SetSpellcardSeconds(&mut self, val: i32) {
        self.spellcardSecondsRemaining = val;
    }

    pub fn SetLives(&mut self, lives: i32) {
        self.bossLifeCount = lives;
    }

    pub fn SetBossPresent(&mut self, bossPresent: bool) -> bool {
        self.bossPresent = bossPresent;
        bossPresent
    }

    pub fn IsBossPresent(&self) -> bool {
        self.bossPresent
    }

    pub fn SpellcardSecondsRemaining(&self) -> i32 {
        self.spellcardSecondsRemaining
    }

    pub unsafe fn IsStageFinished(&self) -> BOOL {
        if IS_VALID_SPRITE_ID((*self.r#impl).stageResultScreen.spriteId as i32)
            && (*self.r#impl).stageResultScreen.IsStopped() != 0
        {
            TRUE
        } else {
            FALSE
        }
    }

    pub unsafe fn EndPlayerSpellcard(&mut self) {
        (*self.r#impl).bombSpellcardName.pendingInterrupt = 1;
    }

    pub unsafe fn EndEnemySpellcard(&mut self) {
        (*self.r#impl).enemySpellcardName.pendingInterrupt = 1;
    }

    pub unsafe fn IsDialogueSkippable(&self) -> BOOL {
        (*self.r#impl).msg.dialogueSkippable as BOOL
    }

    pub unsafe fn ShowBonusScore(&mut self, bonusScore: u32) {
        (*self.r#impl).bonusScore.pos = D3DXVECTOR3::new(416.0, 32.0, 0.0);
        (*self.r#impl).bonusScore.isShown = TRUE;
        (*self.r#impl).bonusScore.timer.SetCurrent(0);
        (*self.r#impl).bonusScore.fmtArg = bonusScore as i32;
    }

    pub unsafe fn ShowFullPowerMode(&mut self, fmtArg: i32) {
        (*self.r#impl).fullPowerMode.pos = D3DXVECTOR3::new(416.0, 232.0, 0.0);
        (*self.r#impl).fullPowerMode.isShown = TRUE;
        (*self.r#impl).fullPowerMode.timer.SetCurrent(0);
        (*self.r#impl).fullPowerMode.fmtArg = fmtArg;
    }

    pub unsafe fn ShowSpellcardBonus(&mut self, spellcardScore: u32) {
        (*self.r#impl).spellCardBonus.pos = D3DXVECTOR3::new(224.0, 16.0, 0.0);
        (*self.r#impl).spellCardBonus.isShown = TRUE;
        (*self.r#impl).spellCardBonus.timer.SetCurrent(0);
        (*self.r#impl).spellCardBonus.fmtArg = spellcardScore as i32;
    }

    pub unsafe fn ShowBombNamePortrait(&mut self, sprite: u32, bombName: &str) {
        (*g_AnmManager).SetScript(&mut (*self.r#impl).playerSpellcardPortrait, ANM_SCRIPT_FACE_BOMB_PORTRAIT);
        (*g_AnmManager).SetSprite(&mut (*self.r#impl).playerSpellcardPortrait, sprite as i32);
        (*g_AnmManager).SetScript(&mut (*self.r#impl).bombSpellcardName, ANM_SCRIPT_TEXT_BOMB_NAME);
        (*g_AnmManager).DrawTextToTextureLeft(
            &mut (*self.r#impl).bombSpellcardName,
            COLOR_RGB(COLOR_BARELY_BLUE),
            COLOR_RGB(COLOR_BLACK),
            bombName,
        );
        self.bombNameBarLength =
            crate::sjis::text_units(bombName) as f32 * DEFAULT_ANM_FONT_SIZE as f32 / 2.0 + 16.0;
        g_Supervisor.forceRedrawFrames = 3;
        g_SoundPlayer.PlaySoundId(SOUND_SPELLCARD);
    }

    pub unsafe fn ShowSpellcard(&mut self, spellcardSprite: i32, spellcardName: &str) {
        // The ECL string is raw Shift-JIS bytes; convert to UTF-8 for the host.
        let spellcardName = crate::sjis::decode(spellcardName.as_bytes());
        let spellcardName = spellcardName.as_str();
        (*g_AnmManager).SetScript(
            &mut (*self.r#impl).enemySpellcardPortrait,
            ANM_SCRIPT_FACE_ENEMY_SPELLCARD_PORTRAIT,
        );
        (*g_AnmManager).SetSprite(
            &mut (*self.r#impl).enemySpellcardPortrait,
            ANM_SPRITE_FACE_STAGE_START + spellcardSprite,
        );
        (*g_AnmManager).SetScript(&mut (*self.r#impl).enemySpellcardName, ANM_SCRIPT_TEXT_ENEMY_SPELLCARD_NAME);
        (*g_AnmManager).DrawTextToTextureRight(
            &mut (*self.r#impl).enemySpellcardName,
            COLOR_RGB(COLOR_BARELY_RED),
            COLOR_RGB(COLOR_BLACK),
            spellcardName,
        );
        self.spellcardNameBarLength =
            crate::sjis::text_units(spellcardName) as f32 * DEFAULT_ANM_FONT_SIZE as f32 / 2.0 + 16.0;
        g_SoundPlayer.PlaySoundId(SOUND_SPELLCARD);
    }

    pub unsafe fn MsgWait(&self) -> BOOL {
        if (*self.r#impl).msg.ignoreWaitCounter > 0 {
            return FALSE;
        }
        if IS_VALID_SCRIPT_ID((*self.r#impl).msg.currentMsgId) {
            TRUE
        } else {
            FALSE
        }
    }

    pub unsafe fn IsMsgActive(&self) -> BOOL {
        if IS_VALID_SCRIPT_ID((*self.r#impl).msg.currentMsgId) {
            TRUE
        } else {
            FALSE
        }
    }

    pub unsafe fn MsgRead(&mut self, msgId: i32) {
        (*self.r#impl).MsgRead(msgId);
        g_Supervisor.forceRedrawFrames = 3;
    }

    pub unsafe fn FreeMsgFile(&mut self) {
        if !self.r#impl.is_null() {
            let p = (*self.r#impl).msg.msgFile;
            if !p.is_null() {
                ZUN_FREE(p as *mut u8);
                (*self.r#impl).msg.msgFile = core::ptr::null_mut();
            }
        }
    }

    pub unsafe fn LoadMsg(&mut self, path: &str) -> ZunResult {
        self.FreeMsgFile();
        (*self.r#impl).msg.msgFile = FileSystem::OpenPath(path, FALSE) as *mut MsgRawHeader;
        if (*self.r#impl).msg.msgFile.is_null() {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_GUI_MSG_FILE_CORRUPTED, path));
            return ZUN_ERROR;
        }
        (*self.r#impl).msg.currentMsgId = NO_SCRIPT as i32;
        (*self.r#impl).msg.currentInstr = core::ptr::null_mut();
        // NOTE: instruction offsets in the file are resolved on access by
        // `msg_instr_ptr` (the original converts them to pointers in-place).
        ZUN_SUCCESS
    }

    pub unsafe fn ActualAddedCallback(&mut self) -> ZunResult {
        if g_Supervisor.IsNotLoadingNextStage() != 0 {
            *self.r#impl = core::mem::zeroed();
            if (*g_AnmManager).LoadAnm(ANM_FILE_FRONT, "data/front.anm", ANM_OFFSET_FRONT) != ZUN_SUCCESS {
                return ZUN_ERROR;
            }
            if (*g_AnmManager).LoadAnm(ANM_FILE_LOADING, "data/loading.anm", ANM_OFFSET_LOADING) != ZUN_SUCCESS {
                return ZUN_ERROR;
            }
            (*self.r#impl).stageResultScreen.spriteId = NO_SPRITE;
            match g_GameManager.character {
                0 => {
                    // REIMU
                    if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_CHARA_A, "data/face00a.anm", ANM_OFFSET_FACE_CHARA_A)
                        != ZUN_SUCCESS
                    {
                        return ZUN_ERROR;
                    }
                    if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_CHARA_B, "data/face00b.anm", ANM_OFFSET_FACE_CHARA_B)
                        != ZUN_SUCCESS
                    {
                        return ZUN_ERROR;
                    }
                    if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_CHARA_C, "data/face00c.anm", ANM_OFFSET_FACE_CHARA_C)
                        != ZUN_SUCCESS
                    {
                        return ZUN_ERROR;
                    }
                }
                1 => {
                    // MARISA
                    if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_CHARA_A, "data/face01a.anm", ANM_OFFSET_FACE_CHARA_A)
                        != ZUN_SUCCESS
                    {
                        return ZUN_ERROR;
                    }
                    if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_CHARA_B, "data/face01b.anm", ANM_OFFSET_FACE_CHARA_B)
                        != ZUN_SUCCESS
                    {
                        return ZUN_ERROR;
                    }
                    if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_CHARA_C, "data/face01c.anm", ANM_OFFSET_FACE_CHARA_C)
                        != ZUN_SUCCESS
                    {
                        return ZUN_ERROR;
                    }
                }
                _ => {}
            }
        } else {
            (*g_AnmManager).SetScript(
                &mut (*self.r#impl).stageResultScreen,
                ANM_SCRIPT_LOADING_SHOW_LOADING_SCREEN,
            );
            (*self.r#impl).stageResultScreen.pendingInterrupt = 1;
        }
        match g_GameManager.currentStage {
            Stage1 => {
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face03a.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_B, "data/face03b.anm", ANM_OFFSET_FACE_STAGE_B)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg1.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            Stage2 => {
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face05a.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg2.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            Stage3 => {
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face06a.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_B, "data/face06b.anm", ANM_OFFSET_FACE_STAGE_B)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg3.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            Stage4 => {
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face08a.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_B, "data/face08b.anm", ANM_OFFSET_FACE_STAGE_B)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg4.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            Stage5 => {
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face09a.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_B, "data/face09b.anm", ANM_OFFSET_FACE_STAGE_B)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg5.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            Stage6 => {
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face09b.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_B, "data/face10a.anm", ANM_OFFSET_FACE_STAGE_B)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_C, "data/face10b.anm", ANM_OFFSET_FACE_STAGE_C)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg6.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
            _ => {
                // ExtraStage
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face08a.anm", ANM_OFFSET_FACE_STAGE_A)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_B, "data/face12a.anm", ANM_OFFSET_FACE_STAGE_B)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_C, "data/face12b.anm", ANM_OFFSET_FACE_STAGE_C)
                    != ZUN_SUCCESS
                {
                    return ZUN_ERROR;
                }
                if self.LoadMsg("data/msg7.dat") != ZUN_SUCCESS {
                    return ZUN_ERROR;
                }
            }
        }
        if g_Supervisor.IsNotLoadingNextStage() != 0 {
            for i in 0..26 {
                (*g_AnmManager).SetScript(&mut (*self.r#impl).vms[i], ANM_SCRIPT_FRONT_START + i as i32);
            }
        }
        self.bossPresent = false;
        (*self.r#impl).bossHealthBarState = BOSS_BAR_HIDDEN;
        self.bossHealthBarValue = 0.0;
        self.bossHealthBarDisplay = 0.0;
        (*g_AnmManager).SetScript(
            &mut (*self.r#impl).playerSpellcardPortrait,
            ANM_SCRIPT_FACE_BOMB_PORTRAIT,
        );
        (*g_AnmManager).SetScript(
            &mut (*self.r#impl).enemySpellcardPortrait,
            ANM_SCRIPT_FACE_ENEMY_SPELLCARD_PORTRAIT,
        );
        (*g_AnmManager).SetScript(&mut (*self.r#impl).bombSpellcardName, ANM_SCRIPT_TEXT_BOMB_NAME);
        (*g_AnmManager).SetScript(
            &mut (*self.r#impl).enemySpellcardName,
            ANM_SCRIPT_TEXT_ENEMY_SPELLCARD_NAME,
        );
        (*g_AnmManager).SetScript(
            &mut (*self.r#impl).bombSpellcardBackground,
            ANM_SCRIPT_FRONT_BOMB_NAME_BACKGROUND,
        );
        (*g_AnmManager).SetScript(
            &mut (*self.r#impl).enemySpellcardBackground,
            ANM_SCRIPT_FRONT_ENEMY_SPELLCARD_BACKGROUND,
        );
        (*self.r#impl).playerSpellcardPortrait.currentInstruction = core::ptr::null_mut();
        (*self.r#impl).bombSpellcardName.currentInstruction = core::ptr::null_mut();
        (*self.r#impl).enemySpellcardPortrait.currentInstruction = core::ptr::null_mut();
        (*self.r#impl).enemySpellcardName.currentInstruction = core::ptr::null_mut();
        (*self.r#impl).playerSpellcardPortrait.flags.isVisible = 0;
        (*self.r#impl).bombSpellcardName.flags.isVisible = 0;
        (*self.r#impl).enemySpellcardPortrait.flags.isVisible = 0;
        (*self.r#impl).enemySpellcardName.flags.isVisible = 0;
        (*self.r#impl).bombSpellcardName.fontWidth = DEFAULT_ANM_FONT_SIZE as u8;
        (*self.r#impl).bombSpellcardName.fontHeight = DEFAULT_ANM_FONT_SIZE as u8;
        (*self.r#impl).enemySpellcardName.fontWidth = DEFAULT_ANM_FONT_SIZE as u8;
        (*self.r#impl).enemySpellcardName.fontHeight = DEFAULT_ANM_FONT_SIZE as u8;
        (*g_AnmManager).SetScript(&mut (*self.r#impl).stageNameSprite, ANM_SCRIPT_TEXT_STAGE_NAME);
        (*g_AnmManager).SetScript(&mut (*self.r#impl).songNameSprite, ANM_SCRIPT_TEXT_SONG_NAME);
        let stdFile = crate::Stage::g_Stage.stdFile;
        let stageName = crate::sjis::decode(&(*stdFile).stageName);
        (*g_AnmManager).DrawTextToTextureCenter(
            &mut (*self.r#impl).stageNameSprite,
            COLOR_RGB(COLOR_LIGHTCYAN),
            COLOR_RGB(COLOR_BLACK),
            &stageName,
        );
        (*self.r#impl).songNameSprite.fontWidth = (DEFAULT_ANM_FONT_SIZE + 1) as u8;
        (*self.r#impl).songNameSprite.fontHeight = (DEFAULT_ANM_FONT_SIZE + 1) as u8;
        let songName = crate::sjis::decode(&(*stdFile).songNames[0]);
        let songText = crate::th_fmt!(TH_SONG_NAME, songName);
        (*g_AnmManager).DrawTextToTextureRight(
            &mut (*self.r#impl).songNameSprite,
            COLOR_RGB(COLOR_LIGHTCYAN),
            COLOR_RGB(COLOR_BLACK),
            &songText,
        );
        (*self.r#impl).msg.currentMsgId = NO_SCRIPT as i32;
        (*self.r#impl).finishedStage = FALSE;
        (*self.r#impl).bonusScore.isShown = FALSE;
        (*self.r#impl).fullPowerMode.isShown = FALSE;
        (*self.r#impl).spellCardBonus.isShown = FALSE;
        self.redrawFrames.lifeIcons = 2;
        self.redrawFrames.bombIcons = 2;
        self.redrawFrames.grazeCounter = 2;
        self.redrawFrames.pointItemCounter = 2;
        self.redrawFrames.powerGauge = 2;
        ZUN_SUCCESS
    }

    pub unsafe fn UpdateStageElements(&mut self) {
        let imp = self.r#impl;
        for i in 0..26usize {
            if i == 19 && !IS_VALID_SCRIPT_ID((*imp).msg.currentMsgId) {
                if self.bossPresent {
                    if (*imp).bossHealthBarState == BOSS_BAR_HIDDEN {
                        (*g_AnmManager).SetScript(&mut (*imp).vms[i], ANM_SCRIPT_FRONT_ENEMY_TEXT_FADE_IN);
                        (*imp).bossHealthBarState = BOSS_BAR_FADING_IN;
                        self.bossUIAlpha = 0;
                    } else {
                        if (*g_AnmManager).RunAnm(&mut (*imp).vms[i]) != SCRIPT_RUNNING {
                            (*imp).bossHealthBarState = BOSS_BAR_SHOWN;
                        }
                        if self.bossUIAlpha < 256 - 4 {
                            self.bossUIAlpha += 4;
                        } else {
                            self.bossUIAlpha = 255;
                        }
                    }
                } else if (*imp).bossHealthBarState != BOSS_BAR_HIDDEN {
                    if (*imp).bossHealthBarState <= BOSS_BAR_SHOWN {
                        (*g_AnmManager).SetScript(&mut (*imp).vms[i], ANM_SCRIPT_FRONT_ENEMY_TEXT_FADE_OUT);
                        (*imp).bossHealthBarState = BOSS_BAR_FADING_OUT;
                    }
                    if self.bossUIAlpha > 0 {
                        self.bossUIAlpha -= 4;
                    } else {
                        self.bossUIAlpha = 0;
                    }
                    if (*g_AnmManager).RunAnm(&mut (*imp).vms[i]) != SCRIPT_RUNNING {
                        (*imp).bossHealthBarState = BOSS_BAR_HIDDEN;
                        self.bossHealthBarDisplay = 0.0;
                        self.bossUIAlpha = 0;
                    }
                }
                if (*imp).bossHealthBarState >= BOSS_BAR_SHOWN {
                    if self.bossHealthBarValue > self.bossHealthBarDisplay {
                        self.bossHealthBarDisplay += 0.01;
                        if self.bossHealthBarValue < self.bossHealthBarDisplay {
                            self.bossHealthBarDisplay = self.bossHealthBarValue;
                        }
                    } else if self.bossHealthBarValue < self.bossHealthBarDisplay {
                        self.bossHealthBarDisplay -= 0.02;
                        if self.bossHealthBarValue > self.bossHealthBarDisplay {
                            self.bossHealthBarDisplay = self.bossHealthBarValue;
                        }
                    }
                }
            } else {
                (*g_AnmManager).RunAnm(&mut (*imp).vms[i]);
            }
        }
        (*g_AnmManager).RunAnm(&mut (*imp).stageNameSprite);
        (*g_AnmManager).RunAnm(&mut (*imp).songNameSprite);
        (*g_AnmManager).RunAnm(&mut (*imp).playerSpellcardPortrait);
        (*g_AnmManager).RunAnm(&mut (*imp).bombSpellcardName);
        (*g_AnmManager).RunAnm(&mut (*imp).enemySpellcardPortrait);
        (*g_AnmManager).RunAnm(&mut (*imp).enemySpellcardName);
        if IS_VALID_SPRITE_ID((*imp).stageResultScreen.spriteId as i32)
            && (*g_AnmManager).RunAnm(&mut (*imp).stageResultScreen) != SCRIPT_RUNNING
        {
            (*imp).stageResultScreen.spriteId = NO_SPRITE;
        }
        if (*imp).bonusScore.isShown != 0 {
            if (*imp).bonusScore.timer < 30 {
                (*imp).bonusScore.pos.x =
                    GAME_REGION_POS_RIGHT + RAMP_UP(-312.0, timer_f32(&(*imp).bonusScore.timer), 30.0);
            } else {
                (*imp).bonusScore.pos.x = 104.0;
            }
            if (*imp).bonusScore.timer >= 250 {
                (*imp).bonusScore.isShown = FALSE;
            }
            (*imp).bonusScore.timer.Tick();
        }
        if (*imp).fullPowerMode.isShown != 0 {
            if (*imp).fullPowerMode.timer < 30 {
                (*imp).fullPowerMode.pos.x =
                    GAME_REGION_POS_RIGHT + -312.0 * timer_f32(&(*imp).fullPowerMode.timer) / 30.0;
            } else {
                (*imp).fullPowerMode.pos.x = 104.0;
            }
            if (*imp).fullPowerMode.timer >= 180 {
                (*imp).fullPowerMode.isShown = FALSE;
            }
            (*imp).fullPowerMode.timer.Tick();
        }
        if (*imp).spellCardBonus.isShown != 0 {
            if (*imp).spellCardBonus.timer >= 280 {
                (*imp).spellCardBonus.isShown = FALSE;
            }
            (*imp).spellCardBonus.timer.Tick();
        }
        if (*imp).finishedStage == TRUE {
            let mut stageScore: i32 = 0;
            stageScore += g_GameManager.currentStage * 1000;
            stageScore += g_GameManager.grazeInStage * 10;
            stageScore += g_GameManager.currentPower as i32 * 100;
            stageScore *= g_GameManager.pointItemsCollectedInStage as i32;
            if g_GameManager.currentStage >= Stage6 {
                stageScore += g_GameManager.GetLives() * 3000000;
                stageScore += g_GameManager.GetBombs() * 1000000;
            }
            match g_GameManager.difficulty {
                x if x == EASY as i32 => {
                    stageScore /= 2;
                    stageScore -= stageScore % 10;
                }
                x if x == HARD as i32 => {
                    stageScore = stageScore * 12 / 10;
                    stageScore -= stageScore % 10;
                }
                x if x == LUNATIC as i32 => {
                    stageScore = stageScore * 15 / 10;
                    stageScore -= stageScore % 10;
                }
                x if x == EXTRA as i32 => {
                    stageScore *= 2;
                    stageScore -= stageScore % 10;
                }
                _ => {}
            }
            match g_Supervisor.defaultConfig.lifeCount {
                3 => {
                    stageScore = stageScore * 5 / 10;
                    stageScore -= stageScore % 10;
                }
                4 => {
                    stageScore = stageScore * 2 / 10;
                    stageScore -= stageScore % 10;
                }
                _ => {}
            }
            (*imp).stageScore = stageScore as u32;
            g_GameManager.AddScore(stageScore);
            (*imp).finishedStage += 1;
        }
    }

    pub unsafe fn DrawGameScene(&mut self) {
        let imp = self.r#impl;
        if !IS_VALID_SCRIPT_ID((*imp).msg.currentMsgId)
            && (self.bossPresent as i32 + (*imp).bossHealthBarState as i32) > 0
        {
            (*g_AnmManager).Draw2D(&mut (*imp).vms[19]);
            {
                let vm = &mut (*imp).vms[21];
                vm.flags.anchor = AnmVmAnchor_TopLeft;
                vm.scaleX = (self.bossHealthBarDisplay * 288.0) / 14.0;
                vm.pos.x = 96.0;
                vm.pos.y = 24.0;
                vm.pos.z = 0.0;
                (*g_AnmManager).Draw2D(vm);
            }
            let mut textPos = D3DXVECTOR3::new(80.0, 16.0, 0.0);
            g_AsciiManager.SetColor(COLOR_SET_ALPHA(COLOR_LIGHT_YELLOW, self.bossUIAlpha));
            g_AsciiManager.AddFormatText(&textPos, &format!("{}", self.bossLifeCount));
            textPos = D3DXVECTOR3::new(384.0, 16.0, 0.0);

            let bossLivesColor;
            if self.spellcardSecondsRemaining >= 20 {
                bossLivesColor = COLOR1;
            } else if self.spellcardSecondsRemaining >= 10 {
                bossLivesColor = COLOR2;
            } else if self.spellcardSecondsRemaining >= 5 {
                bossLivesColor = COLOR3;
            } else {
                bossLivesColor = COLOR4;
            }

            g_AsciiManager.SetColor(COLOR_SET_UNMASKED(bossLivesColor, self.bossUIAlpha));
            let cappedSpellcardSecondsRemaining = self.spellcardSecondsRemaining.min(99);
            if cappedSpellcardSecondsRemaining < 10
                && self.lastSpellcardSecondsRemaining != self.spellcardSecondsRemaining
            {
                g_SoundPlayer.PlaySoundId(SOUND_TIMER_WARNING);
            }
            g_AsciiManager.AddFormatText(&textPos, &format!("{:02}", cappedSpellcardSecondsRemaining));
            g_AsciiManager.SetColor(COLOR_WHITE);
            self.lastSpellcardSecondsRemaining = self.spellcardSecondsRemaining;
        }
        g_Supervisor.viewport.X = 0;
        g_Supervisor.viewport.Y = 0;
        g_Supervisor.viewport.Width = GAME_WINDOW_WIDTH as u32;
        g_Supervisor.viewport.Height = GAME_WINDOW_HEIGHT as u32;
        crate::dx::dev().SetViewport(&g_Supervisor.viewport);
        {
            let vm = &mut (*imp).vms[6];
            if g_Supervisor.IsMinimumGraphicsMode() == 0
                && (!vm.currentInstruction.is_null()
                    || g_Supervisor.forceRedrawFrames != 0
                    || g_Supervisor.ShouldForceBackbufferClear() != 0)
            {
                let mut yPos = 0.0f32;
                while yPos < 464.0 {
                    vm.pos = D3DXVECTOR3::new(0.0, yPos, 0.49);
                    (*g_AnmManager).Draw2D(vm);
                    yPos += 32.0;
                }
                let mut xPos = 416.0f32;
                while xPos < 624.0 {
                    let mut yPos = 0.0f32;
                    while yPos < 464.0 {
                        vm.pos = D3DXVECTOR3::new(xPos, yPos, 0.49);
                        (*g_AnmManager).Draw2D(vm);
                        yPos += 32.0;
                    }
                    xPos += 32.0;
                }
                {
                    let vm = &mut (*imp).vms[7];
                    let mut xPos = 32.0f32;
                    while xPos < 416.0 {
                        vm.pos = D3DXVECTOR3::new(xPos, 0.0, 0.49);
                        (*g_AnmManager).Draw2D(vm);
                        xPos += 32.0;
                    }
                }
                {
                    let vm = &mut (*imp).vms[8];
                    let mut xPos = 32.0f32;
                    while xPos < 416.0 {
                        vm.pos = D3DXVECTOR3::new(xPos, 464.0, 0.49);
                        (*g_AnmManager).Draw2D(vm);
                        xPos += 32.0;
                    }
                }
                (*g_AnmManager).Draw2DRotated(&mut (*imp).vms[5]);
                (*g_AnmManager).Draw2DRotated(&mut (*imp).vms[0]);
                (*g_AnmManager).Draw2DRotated(&mut (*imp).vms[1]);
                (*g_AnmManager).Draw2DRotated(&mut (*imp).vms[3]);
                (*g_AnmManager).Draw2DRotated(&mut (*imp).vms[4]);
                (*g_AnmManager).Draw2DRotated(&mut (*imp).vms[2]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[9]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[10]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[11]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[12]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[13]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[14]);
                (*g_AnmManager).Draw2D(&mut (*imp).vms[15]);
                self.redrawFrames.lifeIcons = 2;
                self.redrawFrames.bombIcons = 2;
                self.redrawFrames.grazeCounter = 2;
                self.redrawFrames.pointItemCounter = 2;
                self.redrawFrames.powerGauge = 2;
            }
        }
        if g_Supervisor.IsMinimumGraphicsMode() == 0 {
            let vm = &mut (*imp).vms[22];
            let xPos = 496.0;
            vm.pos = D3DXVECTOR3::new(xPos, 58.0, 0.49);
            (*g_AnmManager).Draw2D(vm);
            vm.pos = D3DXVECTOR3::new(xPos, 82.0, 0.49);
            (*g_AnmManager).Draw2D(vm);
            if self.redrawFrames.lifeIcons != 0 {
                vm.pos = D3DXVECTOR3::new(xPos, 122.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
            }
            if self.redrawFrames.bombIcons != 0 {
                vm.pos = D3DXVECTOR3::new(xPos, 146.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
            }
            if self.redrawFrames.powerGauge != 0 {
                vm.pos = D3DXVECTOR3::new(xPos, 186.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
            }
            if self.redrawFrames.grazeCounter != 0 {
                vm.pos = D3DXVECTOR3::new(xPos, 206.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
            }
            if self.redrawFrames.pointItemCounter != 0 {
                vm.pos = D3DXVECTOR3::new(xPos, 226.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
            }
            vm.pos = D3DXVECTOR3::new(488.0, 464.0, 0.49);
            (*g_AnmManager).Draw2D(vm);
            vm.pos = D3DXVECTOR3::new(0.0, 464.0, 0.49);
            (*g_AnmManager).Draw2D(vm);
        }
        if self.redrawFrames.lifeIcons != 0 || g_Supervisor.IsMinimumGraphicsMode() != 0 {
            let vm = &mut (*imp).vms[16];
            let mut xPos = 496.0f32;
            let mut i = 0;
            while i < g_GameManager.GetLives() {
                vm.pos = D3DXVECTOR3::new(xPos, 122.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
                i += 1;
                xPos += 16.0;
            }
        }
        if self.redrawFrames.bombIcons != 0 || g_Supervisor.IsMinimumGraphicsMode() != 0 {
            let vm = &mut (*imp).vms[17];
            let mut xPos = 496.0f32;
            let mut i = 0;
            while i < g_GameManager.GetBombs() {
                vm.pos = D3DXVECTOR3::new(xPos, 146.0, 0.49);
                (*g_AnmManager).Draw2D(vm);
                i += 1;
                xPos += 16.0;
            }
        }
        if self.redrawFrames.powerGauge != 0 || g_Supervisor.IsMinimumGraphicsMode() != 0 {
            if g_GameManager.currentPower > 0 {
                let mut vertices: [VertexDiffuseXyzrwh; 4] = [VertexDiffuseXyzrwh::default(); 4];
                vertices[0].position = D3DXVECTOR3::new(496.0, 186.0, 0.1);
                vertices[1].position = D3DXVECTOR3::new(g_GameManager.currentPower as f32 + 496.0 + 0.0, 186.0, 0.1);
                vertices[2].position = D3DXVECTOR3::new(496.0, 202.0, 0.1);
                vertices[3].position = D3DXVECTOR3::new(g_GameManager.currentPower as f32 + 496.0 + 0.0, 202.0, 0.1);

                vertices[0].diffuse = 0xe0e0e0ff;
                vertices[2].diffuse = 0xe0e0e0ff;
                vertices[1].diffuse = 0x80e0e0ff;
                vertices[3].diffuse = 0x80e0e0ff;

                for v in vertices.iter_mut() {
                    v.position_w = 1.0;
                }

                if g_Supervisor.IsColorCompositingDisabled() == 0 {
                    crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_SELECTARG1);
                    crate::dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_SELECTARG1);
                }
                crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_DIFFUSE);
                crate::dx::dev().SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_DIFFUSE);
                if g_Supervisor.IsDepthTestDisabled() == 0 {
                    crate::dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_ALWAYS);
                    crate::dx::dev().SetRenderState(D3DRS_ZWRITEENABLE, FALSE as u32);
                }
                crate::dx::dev().SetVertexShader(D3DFVF_DIFFUSE | D3DFVF_XYZRHW);
                crate::dx::dev().DrawPrimitiveUP(
                    D3DPT_TRIANGLESTRIP,
                    2,
                    vertices.as_ptr() as *const c_void,
                    core::mem::size_of::<VertexDiffuseXyzrwh>() as u32,
                );
                (*g_AnmManager).ClearVertexShader();
                (*g_AnmManager).ClearColorOp();
                (*g_AnmManager).ClearBlendMode();
                (*g_AnmManager).ClearZWrite();
                if g_Supervisor.IsColorCompositingDisabled() == 0 {
                    crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_MODULATE);
                    crate::dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE);
                }
                crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_TEXTURE);
                crate::dx::dev().SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_TEXTURE);
                if (g_GameManager.currentPower as i32) >= MAX_POWER {
                    let vm = &mut (*imp).vms[18];
                    vm.pos = D3DXVECTOR3::new(496.0, 186.0, 0.0);
                    (*g_AnmManager).Draw2D(vm);
                }
            }
            if (g_GameManager.currentPower as i32) < MAX_POWER {
                g_AsciiManager.AddFormatText(
                    &D3DXVECTOR3::new(496.0, 186.0, 0.0),
                    &format!("{}", g_GameManager.currentPower),
                );
            }
        }
        {
            let mut elemPos = D3DXVECTOR3::new(496.0, 82.0, 0.0);
            g_AsciiManager.AddFormatText(&elemPos, &format!("{:09}", g_GameManager.guiScore));
            elemPos = D3DXVECTOR3::new(496.0, 58.0, 0.0);
            g_AsciiManager.AddFormatText(&elemPos, &format!("{:09}", g_GameManager.highScore));
            if self.redrawFrames.grazeCounter != 0 || g_Supervisor.IsMinimumGraphicsMode() != 0 {
                elemPos = D3DXVECTOR3::new(496.0, 206.0, 0.0);
                g_AsciiManager.AddFormatText(&elemPos, &format!("{}", g_GameManager.grazeInStage));
            }
            if self.redrawFrames.pointItemCounter != 0 || g_Supervisor.IsMinimumGraphicsMode() != 0 {
                elemPos = D3DXVECTOR3::new(496.0, 226.0, 0.0);
                g_AsciiManager.AddFormatText(
                    &elemPos,
                    &format!("{}", g_GameManager.pointItemsCollectedInStage),
                );
            }
        }
        if self.redrawFrames.lifeIcons != 0 {
            self.redrawFrames.lifeIcons -= 1;
        }
        if self.redrawFrames.powerGauge != 0 {
            self.redrawFrames.powerGauge -= 1;
        }
        if self.redrawFrames.bombIcons != 0 {
            self.redrawFrames.bombIcons -= 1;
        }
        if self.redrawFrames.grazeCounter != 0 {
            self.redrawFrames.grazeCounter -= 1;
        }
        if self.redrawFrames.pointItemCounter != 0 {
            self.redrawFrames.pointItemCounter -= 1;
        }
    }

    pub unsafe fn DrawStageElements(&mut self) {
        let imp = self.r#impl;
        if (*imp).stageNameSprite.IsVisible() != 0 {
            let mut stageTextPos = D3DXVECTOR3::new(168.0, 198.0, 0.0);

            if g_GameManager.demoMode == 0 {
                (*g_AnmManager).Draw3D(&mut (*imp).stageNameSprite);

                g_AsciiManager.SetColor(COLOR_COMBINE_ALPHA(
                    COLOR_SUNSHINEYELLOW,
                    (*imp).stageNameSprite.color,
                ));

                if g_GameManager.currentStage < Stage6 {
                    stageTextPos.x = 168.0;
                    g_AsciiManager.AddFormatText(
                        &stageTextPos,
                        &format!("STAGE {}", g_GameManager.currentStage),
                    );
                } else if g_GameManager.currentStage == Stage6 {
                    stageTextPos.x = 136.0;
                    g_AsciiManager.AddFormatText(&stageTextPos, "FINAL STAGE");
                } else {
                    stageTextPos.x = 136.0;
                    g_AsciiManager.AddFormatText(&stageTextPos, "EXTRA STAGE");
                }
            } else {
                g_AsciiManager.SetColor(COLOR_COMBINE_ALPHA(
                    COLOR_SUNSHINEYELLOW,
                    (*imp).stageNameSprite.color,
                ));

                stageTextPos.x = 136.0;

                g_AsciiManager.AddFormatText(&stageTextPos, " DEMO PLAY");
            }
            g_AsciiManager.SetColor(COLOR_WHITE);
        }

        if (*imp).songNameSprite.IsVisible() != 0 && g_GameManager.demoMode == 0 {
            (*g_AnmManager).Draw3D(&mut (*imp).songNameSprite);
        }
        if (*imp).playerSpellcardPortrait.IsVisible() != 0 {
            (*g_AnmManager).Draw2D(&mut (*imp).playerSpellcardPortrait);
        }
        if (*imp).enemySpellcardPortrait.IsVisible() != 0 {
            (*g_AnmManager).Draw2D(&mut (*imp).enemySpellcardPortrait);
        }

        if (*imp).bombSpellcardName.IsVisible() != 0 {
            (*imp).bombSpellcardBackground.pos = (*imp).bombSpellcardName.pos;
            (*imp).bombSpellcardBackground.pos.x +=
                self.bombNameBarLength * 16.0 / 15.0 / 2.0 + -128.0 - 16.0;
            (*imp).bombSpellcardBackground.scaleX = self.bombNameBarLength / 14.0;
            (*g_AnmManager).Draw2D(&mut (*imp).bombSpellcardBackground);
            (*g_AnmManager).Draw2D(&mut (*imp).bombSpellcardName);
        }
        if (*imp).enemySpellcardName.IsVisible() != 0 {
            (*imp).enemySpellcardBackground.pos = (*imp).enemySpellcardName.pos;
            (*imp).enemySpellcardBackground.pos.x +=
                128.0 - self.spellcardNameBarLength * 16.0 / 15.0 / 2.0;
            (*imp).enemySpellcardBackground.scaleX = self.spellcardNameBarLength / 14.0;
            (*g_AnmManager).Draw2D(&mut (*imp).enemySpellcardBackground);
            (*g_AnmManager).Draw2D(&mut (*imp).enemySpellcardName);
        }
        if IS_VALID_SPRITE_ID((*imp).stageResultScreen.spriteId as i32) {
            g_Supervisor.viewport.X = g_GameManager.gameRegionPosition.x as u32;
            g_Supervisor.viewport.Y = g_GameManager.gameRegionPosition.y as u32;
            g_Supervisor.viewport.Width = g_GameManager.gameRegionSize.x as u32;
            g_Supervisor.viewport.Height = g_GameManager.gameRegionSize.y as u32;

            crate::dx::dev().SetViewport(&g_Supervisor.viewport);
            (*g_AnmManager).Draw2D(&mut (*imp).stageResultScreen);
        }
    }
}

pub static mut g_Gui: Gui = Gui::new();
pub static mut g_GuiExecChain: ChainElem = ChainElem::zeroed();
pub static mut g_GuiDrawChain: ChainElem = ChainElem::zeroed();

// ---------------------------------------------------------------------------
// Gui.cpp internals
// ---------------------------------------------------------------------------

// enum MsgOpcode
const MSG_OPCODE_MSG_DELETE: u8 = 0;
const MSG_OPCODE_PORTRAIT_ANM_SCRIPT: u8 = 1;
const MSG_OPCODE_PORTRAIT_ANM_SPRITE: u8 = 2;
const MSG_OPCODE_TEXT_DIALOGUE: u8 = 3;
const MSG_OPCODE_WAIT: u8 = 4;
const MSG_OPCODE_ANM_INTERRUPT: u8 = 5;
const MSG_OPCODE_ECL_RESUME: u8 = 6;
const MSG_OPCODE_MUSIC: u8 = 7;
const MSG_OPCODE_TEXT_INTRO: u8 = 8;
const MSG_OPCODE_STAGE_RESULTS: u8 = 9;
const MSG_OPCODE_MSG_HALT: u8 = 10;
const MSG_OPCODE_STAGE_END: u8 = 11;
const MSG_OPCODE_MUSIC_FADE_OUT: u8 = 12;
const MSG_OPCODE_MSG_FLAG_WAIT_SKIPPABLE: u8 = 13;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct MsgRawInstr {
    pub time: u16,
    pub opcode: u8,
    pub argSize: u8,
    // followed by `args[argSize]` bytes
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct MsgRawHeader {
    pub numInstrs: i32,
    // followed by `MsgRawInstr *instrs[numInstrs]` (stored as 32-bit offsets)
}

const MSG_PORTRAIT_COUNT: i32 = 2;
const MSG_DIALOGUE_LINE_COUNT: i32 = 2;

#[repr(C)]
pub struct MsgVm {
    pub msgFile: *mut MsgRawHeader,
    pub currentInstr: *mut MsgRawInstr,
    pub currentMsgId: i32,
    pub scriptTimer: ZunTimer,
    pub framesElapsedDuringPause: i32,
    pub portraits: [AnmVm; 2],
    pub dialogueLines: [AnmVm; 2],
    pub introLines: [AnmVm; 2],
    pub textColors: [D3DCOLOR; 4],
    pub textShadowColors: [D3DCOLOR; 4],
    pub fontSize: u32,
    pub ignoreWaitCounter: u32,
    pub dialogueSkippable: u8,
}

impl Default for MsgVm {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct GuiFormattedText {
    pub pos: D3DXVECTOR3,
    pub fmtArg: i32,
    pub isShown: BOOL,
    pub timer: ZunTimer,
}

// enum BossHealthBarState
const BOSS_BAR_HIDDEN: u8 = 0;
const BOSS_BAR_FADING_IN: u8 = 1;
const BOSS_BAR_SHOWN: u8 = 2;
const BOSS_BAR_FADING_OUT: u8 = 3;

pub struct GuiImpl {
    pub vms: [AnmVm; 26],
    pub bossHealthBarState: u8,
    pub stageNameSprite: AnmVm,
    pub songNameSprite: AnmVm,
    pub playerSpellcardPortrait: AnmVm,
    pub enemySpellcardPortrait: AnmVm,
    pub bombSpellcardName: AnmVm,
    pub enemySpellcardName: AnmVm,
    pub bombSpellcardBackground: AnmVm,
    pub enemySpellcardBackground: AnmVm,
    pub stageResultScreen: AnmVm,
    pub msg: MsgVm,
    pub finishedStage: BOOL,
    pub stageScore: u32,
    pub bonusScore: GuiFormattedText,
    pub fullPowerMode: GuiFormattedText,
    pub spellCardBonus: GuiFormattedText,
}

impl GuiImpl {
    pub const fn new() -> GuiImpl {
        unsafe { core::mem::zeroed() }
    }
}

static COLOR1: D3DCOLOR = 0xa0d0ff;
static COLOR2: D3DCOLOR = 0xa080ff;
static COLOR3: D3DCOLOR = 0xe080c0;
static COLOR4: D3DCOLOR = 0xff4040;

#[inline]
unsafe fn cstr_slice(bytes: &[u8]) -> &str {
    let len = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
    core::str::from_utf8_unchecked(&bytes[..len])
}

#[inline]
fn timer_f32(t: &ZunTimer) -> f32 {
    t.current as f32 + t.subFrame
}

/// Resolves `msgFile->instrs[idx]`: the file stores 32-bit offsets relative to
/// the header, the original `LoadMsg` converts them to pointers in place.
#[inline]
unsafe fn msg_instr_ptr(msgFile: *mut MsgRawHeader, idx: i32) -> *mut MsgRawInstr {
    let off = *((msgFile as *const u8).add(4 + idx as usize * 4) as *const u32);
    (msgFile as *mut u8).add(off as usize) as *mut MsgRawInstr
}

#[inline]
unsafe fn msg_args(instr: *const MsgRawInstr) -> *const u8 {
    (instr as *const u8).add(4)
}

#[inline]
unsafe fn arg_i32(args: *const u8, num: usize) -> i32 {
    core::ptr::read_unaligned((args as *const i32).add(num))
}

#[inline]
unsafe fn arg_short(args: *const u8, num: usize) -> i16 {
    core::ptr::read_unaligned((args as *const i16).add(num))
}

#[inline]
unsafe fn arg_byte(args: *const u8, num: usize) -> u8 {
    *args.add(num)
}

#[inline]
unsafe fn arg_string(args: *const u8, offset: usize) -> String {
    let p = args.add(offset);
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
    }
    crate::sjis::decode(core::slice::from_raw_parts(p, len))
}

impl GuiImpl {
    pub unsafe fn MsgRead(&mut self, msgId: i32) {
        if self.msg.msgFile.is_null() || (*self.msg.msgFile).numInstrs <= msgId {
            return;
        }
        let msgFile = self.msg.msgFile;
        self.msg = core::mem::zeroed();
        self.msg.currentMsgId = msgId;
        self.msg.msgFile = msgFile;
        self.msg.currentInstr = msg_instr_ptr(msgFile, msgId);
        self.msg.dialogueLines[0].scriptId = NO_SCRIPT;
        self.msg.dialogueLines[1].scriptId = NO_SCRIPT;
        self.msg.fontSize = DEFAULT_ANM_FONT_SIZE as u32;
        self.msg.textColors[0] = COLOR_RGB(COLOR_GUI_1);
        self.msg.textColors[1] = COLOR_RGB(COLOR_GUI_2);
        self.msg.textShadowColors[0] = COLOR_RGB(COLOR_BLACK);
        self.msg.textShadowColors[1] = COLOR_RGB(COLOR_BLACK);
        self.msg.dialogueSkippable = 1;
        if g_GameManager.currentStage == Stage6
            && (msgId == MSG_SCRIPT_ID(0, 0) || msgId == MSG_SCRIPT_ID(1, 0))
        {
            (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff06.anm", ANM_OFFSET_EFFECTS);
        } else if g_GameManager.currentStage == ExtraStage
            && (msgId == MSG_SCRIPT_ID(0, 0) || msgId == MSG_SCRIPT_ID(1, 0))
        {
            (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff07.anm", ANM_OFFSET_EFFECTS);
            (*g_AnmManager).LoadAnm(ANM_FILE_FACE_STAGE_A, "data/face12c.anm", ANM_OFFSET_FACE_STAGE_A);
        }
    }

    pub unsafe fn RunMsg(&mut self) -> ZunResult {
        if !IS_VALID_SCRIPT_ID(self.msg.currentMsgId) {
            return ZUN_ERROR;
        }
        if self.msg.ignoreWaitCounter > 0 {
            self.msg.ignoreWaitCounter -= 1;
        }
        if self.msg.dialogueSkippable != 0 && IS_PRESSED(TH_BUTTON_SKIP) {
            self.msg.scriptTimer.SetCurrent((*self.msg.currentInstr).time as i32);
        }
        'run: loop {
            if !(self.msg.scriptTimer >= (*self.msg.currentInstr).time as i32) {
                break;
            }
            let instr = self.msg.currentInstr;
            let args = msg_args(instr);
            match (*instr).opcode {
                MSG_OPCODE_MSG_DELETE => {
                    self.msg.currentMsgId = -1;
                    return ZUN_ERROR;
                }
                MSG_OPCODE_PORTRAIT_ANM_SCRIPT => {
                    let p0 = arg_short(args, 0);
                    let p1 = arg_short(args, 1);
                    let script = p1 as i32
                        + if p0 == 0 {
                            ANM_SCRIPT_FACE_START
                        } else {
                            ANM_SCRIPT_FACE_START + 2
                        };
                    (*g_AnmManager).SetScript(&mut self.msg.portraits[p0 as usize], script);
                }
                MSG_OPCODE_PORTRAIT_ANM_SPRITE => {
                    let p0 = arg_short(args, 0);
                    let p1 = arg_short(args, 1);
                    let sprite = p1 as i32
                        + if p0 == 0 {
                            ANM_SCRIPT_FACE_START
                        } else {
                            ANM_SCRIPT_FACE_START + 8
                        };
                    (*g_AnmManager).SetSprite(&mut self.msg.portraits[p0 as usize], sprite);
                }
                MSG_OPCODE_TEXT_DIALOGUE => {
                    let p0 = arg_short(args, 0) as usize;
                    let p1 = arg_short(args, 1) as usize;
                    if p1 == 0 && IS_VALID_SCRIPT_ID(self.msg.dialogueLines[1].scriptId as i32) {
                        (*g_AnmManager).DrawTextToTextureLeft(
                            &mut self.msg.dialogueLines[1],
                            self.msg.textColors[p0],
                            self.msg.textShadowColors[p0],
                            " ",
                        );
                    }
                    (*g_AnmManager).SetScript(
                        &mut self.msg.dialogueLines[p1],
                        ANM_SCRIPT_TEXT_DIALOGUE_LINES + p1 as i32,
                    );
                    self.msg.dialogueLines[p1].fontWidth = self.msg.fontSize as u8;
                    self.msg.dialogueLines[p1].fontHeight = self.msg.fontSize as u8;
                    (*g_AnmManager).DrawTextToTextureLeft(
                        &mut self.msg.dialogueLines[p1],
                        self.msg.textColors[p0],
                        self.msg.textShadowColors[p0],
                        &arg_string(args, 4),
                    );
                    self.msg.framesElapsedDuringPause = 0;
                }
                MSG_OPCODE_WAIT => {
                    if self.msg.dialogueSkippable == 0 || !IS_PRESSED(TH_BUTTON_SKIP) {
                        if !WAS_PRESSED(TH_BUTTON_SHOOT) || self.msg.framesElapsedDuringPause < 8 {
                            if self.msg.framesElapsedDuringPause >= arg_i32(args, 0) {
                                // break out of the switch, advance instruction
                            } else {
                                self.msg.framesElapsedDuringPause += 1;
                                break 'run;
                            }
                        }
                    }
                }
                MSG_OPCODE_ANM_INTERRUPT => {
                    let p0 = arg_short(args, 0);
                    if (p0 as i32) < MSG_PORTRAIT_COUNT {
                        self.msg.portraits[p0 as usize].pendingInterrupt = arg_byte(args, 2) as i16;
                    } else {
                        self.msg.dialogueLines[(p0 as i32 - MSG_PORTRAIT_COUNT) as usize].pendingInterrupt =
                            arg_byte(args, 2) as i16;
                    }
                }
                MSG_OPCODE_ECL_RESUME => {
                    self.msg.ignoreWaitCounter += 1;
                }
                MSG_OPCODE_MUSIC => {
                    (*g_AnmManager).SetScript(&mut self.songNameSprite, ANM_SCRIPT_TEXT_SONG_NAME);
                    self.songNameSprite.fontWidth = (DEFAULT_ANM_FONT_SIZE + 1) as u8;
                    self.songNameSprite.fontHeight = (DEFAULT_ANM_FONT_SIZE + 1) as u8;
                    let songIdx = arg_i32(args, 0) as usize;
                    let stdFile = crate::Stage::g_Stage.stdFile;
                    let songName = crate::sjis::decode(&(*stdFile).songNames[songIdx]);
                    let songText = crate::th_fmt!(TH_SONG_NAME, songName);
                    (*g_AnmManager).DrawTextToTextureRight(
                        &mut self.songNameSprite,
                        COLOR_RGB(COLOR_LIGHTCYAN),
                        COLOR_RGB(COLOR_BLACK),
                        &songText,
                    );
                    if g_Supervisor.PlayMidiFile(songIdx as i32) != 0 {
                        let songPath = cstr_slice(&(*stdFile).songPaths[songIdx]).to_string();
                        g_Supervisor.PlayAudio(&songPath);
                    }
                }
                MSG_OPCODE_TEXT_INTRO => {
                    let p0 = arg_short(args, 0) as usize;
                    let p1 = arg_short(args, 1) as usize;
                    (*g_AnmManager).SetScript(
                        &mut self.msg.introLines[p1],
                        ANM_SCRIPT_TEXT_INTRO_LINES + p1 as i32,
                    );
                    (*g_AnmManager).DrawTextToTextureRight(
                        &mut self.msg.introLines[p1],
                        self.msg.textColors[p0],
                        self.msg.textShadowColors[p0],
                        &arg_string(args, 4),
                    );
                    self.msg.framesElapsedDuringPause = 0;
                }
                MSG_OPCODE_STAGE_RESULTS => {
                    self.finishedStage = TRUE;
                    if g_GameManager.currentStage < Stage6 {
                        (*g_AnmManager).SetScript(
                            &mut self.stageResultScreen,
                            ANM_SCRIPT_LOADING_SHOW_LOADING_SCREEN,
                        );
                    } else {
                        // TODO: Is this to prevent earning extra lives during the final score tally?
                        g_GameManager.livesEarned = -1;
                    }
                }
                MSG_OPCODE_MSG_HALT => {
                    break 'run;
                }
                MSG_OPCODE_STAGE_END => {
                    g_GameManager.guiScore = g_GameManager.score;
                    if g_GameManager.isInPracticeMode != 0 {
                        g_GameManager.guiScore = g_GameManager.score;
                        g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN_FROMGAME;
                        break 'run;
                    }
                    if g_GameManager.currentStage < Stage5
                        || (g_GameManager.difficulty != EASY as i32
                            && g_GameManager.currentStage == Stage5)
                    {
                        g_Supervisor.curState = SUPERVISOR_STATE_NEXT_STAGE;
                    } else if g_GameManager.isInReplay == 0 {
                        if g_GameManager.difficulty == EXTRA as i32 {
                            g_GameManager.isGameCompleted = 1;
                            g_GameManager.guiScore = g_GameManager.score;
                            g_Supervisor.curState = SUPERVISOR_STATE_RESULTSCREEN_FROMGAME;
                            break 'run;
                        } else {
                            g_Supervisor.curState = SUPERVISOR_STATE_ENDING;
                        }
                    } else {
                        g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU_REPLAY;
                    }
                    break 'run;
                }
                MSG_OPCODE_MUSIC_FADE_OUT => {
                    g_Supervisor.FadeOutMusic(4.0);
                }
                MSG_OPCODE_MSG_FLAG_WAIT_SKIPPABLE => {
                    self.msg.dialogueSkippable = arg_i32(args, 0) as u8;
                }
                _ => {}
            }
            self.msg.currentInstr =
                (instr as *mut u8).add(4 + (*instr).argSize as usize) as *mut MsgRawInstr;
        }
        self.msg.scriptTimer.Tick();
        (*g_AnmManager).RunAnm(&mut self.msg.portraits[0]);
        (*g_AnmManager).RunAnm(&mut self.msg.portraits[1]);
        (*g_AnmManager).RunAnm(&mut self.msg.dialogueLines[0]);
        (*g_AnmManager).RunAnm(&mut self.msg.dialogueLines[1]);
        (*g_AnmManager).RunAnm(&mut self.msg.introLines[0]);
        (*g_AnmManager).RunAnm(&mut self.msg.introLines[1]);
        if self.msg.scriptTimer < 60
            && self.msg.dialogueSkippable != 0
            && IS_PRESSED(TH_BUTTON_SKIP)
        {
            self.msg.scriptTimer.SetCurrent(60);
        }
        ZUN_SUCCESS
    }

    pub unsafe fn DrawDialogue(&mut self) -> ZunResult {
        if !IS_VALID_SCRIPT_ID(self.msg.currentMsgId) {
            return ZUN_ERROR;
        }
        if g_GameManager.currentStage == Stage6
            && (self.msg.currentMsgId == MSG_SCRIPT_ID(0, 1) || self.msg.currentMsgId == MSG_SCRIPT_ID(1, 1))
        {
            return ZUN_SUCCESS;
        }
        let dialogueBoxHeight = if self.msg.scriptTimer < 60 {
            timer_f32(&self.msg.scriptTimer) * 48.0 / 60.0
        } else {
            48.0
        };
        let mut vertices: [VertexDiffuseXyzrwh; 4] = [VertexDiffuseXyzrwh::default(); 4];
        let regionX = g_GameManager.gameRegionPosition.x;
        let regionW = g_GameManager.gameRegionSize.x;
        vertices[0].position = D3DXVECTOR3::new(
            regionX + (regionW - 256.0) / 2.0 - 16.0,
            384.0,
            0.0,
        );
        vertices[1].position = D3DXVECTOR3::new(
            regionX + (regionW - 256.0) / 2.0 + 256.0 + 16.0,
            384.0,
            0.0,
        );
        vertices[2].position = D3DXVECTOR3::new(
            regionX + (regionW - 256.0) / 2.0 - 16.0,
            384.0 + dialogueBoxHeight,
            0.0,
        );
        vertices[3].position = D3DXVECTOR3::new(
            regionX + (regionW - 256.0) / 2.0 + 256.0 + 16.0,
            384.0 + dialogueBoxHeight,
            0.0,
        );

        vertices[0].diffuse = COLOR_SET_ALPHA(COLOR_BLACK, 0xd0);
        vertices[1].diffuse = vertices[0].diffuse;
        vertices[2].diffuse = COLOR_SET_ALPHA(COLOR_BLACK, 0x90);
        vertices[3].diffuse = vertices[2].diffuse;
        for v in vertices.iter_mut() {
            v.position_w = 1.0;
        }
        (*g_AnmManager).Draw2D(&mut self.msg.portraits[0]);
        (*g_AnmManager).Draw2D(&mut self.msg.portraits[1]);
        if g_Supervisor.IsColorCompositingDisabled() == 0 {
            crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_SELECTARG1);
            crate::dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_SELECTARG1);
        }
        crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_DIFFUSE);
        crate::dx::dev().SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_DIFFUSE);
        if g_Supervisor.IsDepthTestDisabled() == 0 {
            crate::dx::dev().SetRenderState(D3DRS_ZWRITEENABLE, FALSE as u32);
        }
        crate::dx::dev().SetVertexShader(D3DFVF_DIFFUSE | D3DFVF_XYZRHW);
        crate::dx::dev().DrawPrimitiveUP(
            D3DPT_TRIANGLESTRIP,
            2,
            vertices.as_ptr() as *const c_void,
            core::mem::size_of::<VertexDiffuseXyzrwh>() as u32,
        );
        (*g_AnmManager).ClearVertexShader();
        (*g_AnmManager).ClearColorOp();
        (*g_AnmManager).ClearBlendMode();
        (*g_AnmManager).ClearZWrite();
        if g_Supervisor.IsColorCompositingDisabled() == 0 {
            crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_MODULATE);
            crate::dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE);
        }
        crate::dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_TEXTURE);
        crate::dx::dev().SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_TEXTURE);
        (*g_AnmManager).Draw2D(&mut self.msg.dialogueLines[0]);
        (*g_AnmManager).Draw2D(&mut self.msg.dialogueLines[1]);
        (*g_AnmManager).Draw2D(&mut self.msg.introLines[0]);
        (*g_AnmManager).Draw2D(&mut self.msg.introLines[1]);
        ZUN_SUCCESS
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn Gui_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let gui = arg as *mut Gui;

    if g_GameManager.isTimeStopped != 0 {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    (*gui).UpdateStageElements();
    (*(*gui).r#impl).RunMsg();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Gui_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let gui = arg as *mut Gui;

    crate::dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_ALWAYS);
    let imp = (*gui).r#impl;
    if (*imp).finishedStage != 0 {
        let mut stringPos = D3DXVECTOR3::new(GAME_REGION_POS_X + 42.0, GAME_REGION_POS_Y + 112.0, 0.0);
        g_AsciiManager.SetColor(COLOR_SUNSHINEYELLOW);
        if g_GameManager.currentStage < Stage6 {
            g_AsciiManager.AddFormatText(&stringPos, "Stage Clear\n\n");
        } else {
            g_AsciiManager.AddFormatText(&stringPos, "All Clear!\n\n");
        }

        stringPos.y += 32.0;
        g_AsciiManager.SetColor(COLOR_WHITE);
        g_AsciiManager.AddFormatText(
            &stringPos,
            &format!("Stage * 1000 = {:5}\n", g_GameManager.currentStage * 1000),
        );

        stringPos.y += 16.0;
        g_AsciiManager.SetColor(COLOR_LAVENDER);
        g_AsciiManager.AddFormatText(
            &stringPos,
            &format!("Power *  100 = {:5}\n", g_GameManager.currentPower as i32 * 100),
        );

        stringPos.y += 16.0;
        g_AsciiManager.SetColor(COLOR_LIGHTBLUE);
        g_AsciiManager.AddFormatText(
            &stringPos,
            &format!("Graze *   10 = {:5}\n", g_GameManager.grazeInStage * 10),
        );

        stringPos.y += 16.0;
        g_AsciiManager.SetColor(COLOR_LIGHT_RED);
        g_AsciiManager.AddFormatText(
            &stringPos,
            &format!("    * Point Item {:3}\n", g_GameManager.pointItemsCollectedInStage),
        );

        if g_GameManager.currentStage >= Stage6 {
            stringPos.y += 16.0;
            g_AsciiManager.SetColor(COLOR_LIGHT_YELLOW);
            g_AsciiManager.AddFormatText(
                &stringPos,
                &format!("Player    = {:8}\n", g_GameManager.GetLives() * 3000000),
            );
            stringPos.y += 16.0;
            g_AsciiManager.AddFormatText(
                &stringPos,
                &format!("Bomb      = {:8}\n", g_GameManager.GetBombs() * 1000000),
            );
        }

        stringPos.y += 32.0;
        match g_GameManager.difficulty {
            x if x == EASY as i32 => {
                g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                g_AsciiManager.AddFormatText(&stringPos, "Easy Rank      * 0.5\n");
            }
            x if x == NORMAL as i32 => {
                g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                g_AsciiManager.AddFormatText(&stringPos, "Normal Rank    * 1.0\n");
            }
            x if x == HARD as i32 => {
                g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                g_AsciiManager.AddFormatText(&stringPos, "Hard Rank      * 1.2\n");
            }
            x if x == LUNATIC as i32 => {
                g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                g_AsciiManager.AddFormatText(&stringPos, "Lunatic Rank   * 1.5\n");
            }
            x if x == EXTRA as i32 => {
                g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                g_AsciiManager.AddFormatText(&stringPos, "Extra Rank     * 2.0\n");
            }
            _ => {}
        }

        stringPos.y += 16.0;
        if g_GameManager.difficulty < EXTRA as i32 && g_GameManager.isInPracticeMode == 0 {
            match g_Supervisor.defaultConfig.lifeCount {
                3 => {
                    g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                    g_AsciiManager.AddFormatText(&stringPos, "Player Penalty * 0.5\n");
                    stringPos.y += 16.0;
                }
                4 => {
                    g_AsciiManager.SetColor(COLOR_LIGHT_RED);
                    g_AsciiManager.AddFormatText(&stringPos, "Player Penalty * 0.2\n");
                    stringPos.y += 16.0;
                }
                _ => {}
            }
        }
        g_AsciiManager.SetColor(COLOR_WHITE);
        g_AsciiManager.AddFormatText(&stringPos, &format!("Total     = {:8}", (*imp).stageScore));
        g_AsciiManager.SetColor(COLOR_WHITE);
    }

    (*imp).DrawDialogue();
    (*gui).DrawStageElements();
    (*gui).DrawGameScene();
    g_AsciiManager.SetIsGuiMode(TRUE);
    if (*imp).bonusScore.isShown != 0 {
        g_AsciiManager.SetColor(COLOR_LIGHT_YELLOW);
        g_AsciiManager.AddFormatText(
            &(*imp).bonusScore.pos,
            &format!("BONUS {:8}", (*imp).bonusScore.fmtArg),
        );
        g_AsciiManager.SetColor(COLOR_WHITE);
    }
    if (*imp).fullPowerMode.isShown != 0 {
        g_AsciiManager.SetColor(COLOR_PALEBLUE);
        g_AsciiManager.AddFormatText(&(*imp).fullPowerMode.pos, "Full Power Mode!!");
        g_AsciiManager.SetColor(COLOR_WHITE);
    }
    if (*imp).spellCardBonus.isShown != 0 {
        g_AsciiManager.SetColor(COLOR_RED);

        (*imp).spellCardBonus.pos.x =
            (GAME_REGION_WIDTH - ("Spell Card Bonus!".len() as f32 * 16.0)) / 2.0 + GAME_REGION_POS_X;
        (*imp).spellCardBonus.pos.y = GAME_REGION_POS_Y + 64.0;
        g_AsciiManager.AddFormatText(&(*imp).spellCardBonus.pos, "Spell Card Bonus!");

        (*imp).spellCardBonus.pos.y += 16.0;
        let spellCardBonusStr = format!("+{}", (*imp).spellCardBonus.fmtArg);
        (*imp).spellCardBonus.pos.x =
            (GAME_REGION_WIDTH - (spellCardBonusStr.len() as f32 * 32.0)) / 2.0 + GAME_REGION_POS_X;
        g_AsciiManager.SetScale(2.0, 2.0);
        g_AsciiManager.SetColor(COLOR_LIGHT_RED);
        g_AsciiManager.AddString(&(*imp).spellCardBonus.pos, &spellCardBonusStr);

        g_AsciiManager.SetScale(1.0, 1.0);
        g_AsciiManager.SetColor(COLOR_WHITE);
    }
    g_AsciiManager.SetIsGuiMode(FALSE);
    crate::dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_LESSEQUAL);
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Gui_AddedCallback(arg: *mut c_void) -> ZunResult {
    let gui = arg as *mut Gui;
    (*gui).ActualAddedCallback()
}

pub unsafe extern "C" fn Gui_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let gui = arg as *mut Gui;
    (*g_AnmManager).UnloadAnm(ANM_FILE_FACE_STAGE_A);
    (*g_AnmManager).UnloadAnm(ANM_FILE_FACE_STAGE_B);
    (*g_AnmManager).UnloadAnm(ANM_FILE_FACE_STAGE_C);
    (*gui).FreeMsgFile();
    if g_Supervisor.IsNotLoadingNextStage() != 0 {
        (*g_AnmManager).UnloadAnm(ANM_FILE_FRONT);
        (*g_AnmManager).UnloadAnm(ANM_FILE_LOADING);
        (*g_AnmManager).UnloadAnm(ANM_FILE_FACE_CHARA_A);
        (*g_AnmManager).UnloadAnm(ANM_FILE_FACE_CHARA_B);
        (*g_AnmManager).UnloadAnm(ANM_FILE_FACE_CHARA_C);
        if !(*gui).r#impl.is_null() {
            drop(Box::from_raw((*gui).r#impl));
            (*gui).r#impl = core::ptr::null_mut();
        }
    }
    ZUN_SUCCESS
}

pub unsafe fn Gui_RegisterChain() -> ZunResult {
    let gui: *mut Gui = &raw mut g_Gui;
    if g_Supervisor.IsNotLoadingNextStage() != 0 {
        *gui = core::mem::zeroed();
        (*gui).r#impl = Box::into_raw(Box::new(GuiImpl::new()));
    }
    g_GuiExecChain.SetCallback(Some(Gui_OnUpdate));
    g_GuiExecChain.addedCallback = Some(Gui_AddedCallback);
    g_GuiExecChain.deletedCallback = Some(Gui_DeletedCallback);
    g_GuiExecChain.arg = gui as *mut c_void;
    if g_FuncChain.AddToCalcChain(&raw mut g_GuiExecChain, TH_CHAIN_PRIO_CALC_GUI) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    g_GuiDrawChain.SetCallback(Some(Gui_OnDraw));
    g_GuiDrawChain.arg = gui as *mut c_void;
    g_FuncChain.AddToDrawChain(&raw mut g_GuiDrawChain, TH_CHAIN_PRIO_DRAW_GUI);
    ZUN_SUCCESS
}

pub unsafe fn Gui_CutChain() {
    g_FuncChain.Cut(&raw mut g_GuiExecChain);
    g_FuncChain.Cut(&raw mut g_GuiDrawChain);
}
