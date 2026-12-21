//! Port of `GameManager.hpp` + `GameManager.cpp` (build 1.02h).

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::Chain::*;
use crate::Global::*;
use crate::ResultScreen::*;
use crate::SoundPlayer::{g_SoundPlayer, SOUND_EXTEND};
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::*;
use crate::i18n::*;

// ---------------------------------------------------------------------------
// GameManager.hpp constants / enums
// ---------------------------------------------------------------------------

pub const EASY_DIFFICULTY: i32 = 0;
pub const NORMAL_DIFFICULTY: i32 = 1;
pub const HARD_DIFFICULTY: i32 = 2;
pub const LUNATIC_DIFFICULTY: i32 = 3;
pub const EXTRA_DIFFICULTY: i32 = 4;

// enum StageNumber
pub const DummyStage: i32 = 0;
pub const Stage1: i32 = 1;
pub const Stage2: i32 = 2;
pub const Stage3: i32 = 3;
pub const Stage4: i32 = 4;
pub const Stage5: i32 = 5;
pub const Stage6: i32 = 6;
pub const ExtraStage: i32 = 7;

pub const STAGE_COUNT: i32 = 7;
pub const MAIN_GAME_STAGE_COUNT: i32 = STAGE_COUNT - 1;

#[inline]
pub fn STAGE_INDEX(num: i32) -> i32 {
    num - 1
}

pub const POWER_PER_LEVEL: i32 = 16;

// enum PowerLevels
pub const LEVEL_0: i32 = 0;
pub const LEVEL_1: i32 = POWER_PER_LEVEL / 2;
pub const LEVEL_2: i32 = POWER_PER_LEVEL;
pub const LEVEL_3: i32 = POWER_PER_LEVEL * 2;
pub const LEVEL_4: i32 = POWER_PER_LEVEL * 3;
pub const LEVEL_5: i32 = POWER_PER_LEVEL * 4;
pub const LEVEL_6: i32 = POWER_PER_LEVEL * 5;
pub const LEVEL_7: i32 = POWER_PER_LEVEL * 6;
pub const LEVEL_8: i32 = POWER_PER_LEVEL * 8 - 1; // BUG(?)
pub const MAX_POWER: i32 = POWER_PER_LEVEL * 8;
pub const LEVEL_UNREACHABLE: i32 = 999;

pub const MAX_CONTINUE_CREDITS: i32 = 3;

// Global.hpp shot-type constants (used by GameManager.hpp).
pub const CHARACTER_COUNT: i32 = 2;
pub const SHOTTYPES_PER_CHARACTER: i32 = 2;
pub const SHOTTYPE_COUNT: i32 = CHARACTER_COUNT * SHOTTYPES_PER_CHARACTER;

#[inline]
pub fn SHOTTYPE_ID(character: i32, shottype: i32) -> i32 {
    character * SHOTTYPES_PER_CHARACTER + shottype
}

/// `CURRENT_SHOTTYPE()` macro.
#[inline]
pub unsafe fn CURRENT_SHOTTYPE() -> i32 {
    SHOTTYPE_ID(g_GameManager.character as i32, g_GameManager.shotType as i32)
}

// ---------------------------------------------------------------------------
// GameManager struct
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct GameManager {
    pub guiScore: u32,
    pub score: u32,
    pub nextScoreIncrement: u32,
    pub highScore: u32,
    pub difficulty: i32,
    pub grazeInStage: i32,
    pub grazeInTotal: i32,
    pub isInReplay: BOOL,
    pub deaths: i32,
    pub bombsUsed: i32,
    pub spellcardsCaptured: i32,
    pub isTimeStopped: i8,
    pub catk: [Catk; 64],
    pub clrd: [Clrd; 4],
    pub pscr: [[[Pscr; 4]; 6]; 4],
    pub currentPower: u16,
    pub pointItemsCollectedInStage: u16,
    pub pointItemsCollected: u16,
    pub continuesUsed: u8,
    pub fullPowerScoreIdx: i8,
    pub livesRemaining: i8,
    pub bombsRemaining: i8,
    pub livesEarned: i8,
    pub character: u8,
    pub shotType: u8,
    pub isInGameMenu: u8,
    pub isInRetryMenu: u8,
    pub isInGameplay: i32,
    pub isGameCompleted: u8,
    pub isInPracticeMode: u8,
    pub demoMode: u8,
    pub demoFrames: i32,
    pub replayPath: [u8; 256],
    pub unused_array_field: [u8; 256],
    pub randomSeed: u16,
    pub gameFrames: u32,
    pub currentStage: i32,
    pub menuCursorBackup: u32,
    pub gameRegionPosition: Float2,
    pub gameRegionSize: Float2,
    pub playerMovementAreaTopLeftPos: Float2,
    pub playerMovementAreaSize: Float2,
    pub cameraDistance: f32,
    pub stageCameraFacingDir: D3DXVECTOR3,
    pub gameplayTicks: i32,
    pub rank: i32,
    pub maxRank: i32,
    pub minRank: i32,
    pub subRank: i32,
}

impl GameManager {
    pub const fn new() -> GameManager {
        let mut gm: GameManager = unsafe { core::mem::zeroed() };
        gm.gameRegionPosition.x = GAME_REGION_POS_X;
        gm.gameRegionPosition.y = GAME_REGION_POS_Y;
        gm.gameRegionSize.x = GAME_REGION_WIDTH;
        gm.gameRegionSize.y = GAME_REGION_HEIGHT;
        gm
    }

    pub fn HasExtraUnlocked(&self, character: i32, shottype: i32) -> BOOL {
        let clrd = &self.clrd[SHOTTYPE_ID(character, shottype) as usize];
        if clrd.stagesClearedWithoutContinues[NORMAL as usize] == ALL_CLEARED as u8
            || clrd.stagesClearedWithoutContinues[HARD as usize] == ALL_CLEARED as u8
            || clrd.stagesClearedWithoutContinues[LUNATIC as usize] == ALL_CLEARED as u8
        {
            TRUE
        } else {
            FALSE
        }
    }

    pub fn GetLives(&self) -> i32 {
        self.livesRemaining as i32
    }

    pub fn GetBombs(&self) -> i32 {
        self.bombsRemaining as i32
    }

    pub unsafe fn IncreaseSubrank(&mut self, amount: i32) {
        self.subRank += amount;
        while self.subRank >= 100 {
            self.rank += 1;
            self.subRank -= 100;
        }
        if self.rank > self.maxRank {
            self.rank = self.maxRank;
        }
    }

    pub unsafe fn DecreaseSubrank(&mut self, amount: i32) {
        self.subRank -= amount;
        while self.subRank < 0 {
            self.rank -= 1;
            self.subRank += 100;
        }
        if self.rank < self.minRank {
            self.rank = self.minRank;
        }
    }

    pub unsafe fn IsInBounds(&self, x: f32, y: f32, width: f32, height: f32) -> BOOL {
        if width / 2.0 + x < GAME_REGION_LEFT {
            return FALSE;
        }
        if (x - width / 2.0) > g_GameManager.gameRegionSize.x {
            return FALSE;
        }
        if height / 2.0 + y < GAME_REGION_TOP {
            return FALSE;
        }
        if y - height / 2.0 > g_GameManager.gameRegionSize.y {
            return FALSE;
        }
        TRUE
    }

    pub fn AddScore(&mut self, points: i32) {
        self.score = self.score.wrapping_add(points as u32);
    }

    pub fn RankLerpInt(&self, minVal: i32, maxVal: i32) -> i32 {
        self.rank * (maxVal - minVal) / 32 + minVal
    }

    pub fn RankLerpFloat(&self, minVal: f32, maxVal: f32) -> f32 {
        self.rank as f32 * (maxVal - minVal) / 32.0 + minVal
    }
}

pub static mut g_GameManager: GameManager = GameManager::new();

pub static mut g_GameMgrCalcChainElem: ChainElem = ChainElem::zeroed();
pub static mut g_GameManagerOnDrawChain: ChainElem = ChainElem::zeroed();

static g_ExtraLivesScores: [u32; 5] = [10000000, 20000000, 40000000, 60000000, 1900000000];

#[repr(C)]
#[derive(Copy, Clone)]
pub struct DifficultyInfo {
    pub rank: u32,
    pub minRank: u32,
    pub maxRank: u32,
}

const MAX_SCORE: i32 = 999999999;

const DEMO_FADEOUT_FRAMES: i32 = 3600;
const DEMO_FRAMES: i32 = 3720;

const GUI_SCORE_STEP: u32 = 78910;

const MAX_LIVES: i32 = 8;

#[inline]
unsafe fn cstr_slice(bytes: &[u8]) -> &str {
    let len = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
    core::str::from_utf8_unchecked(&bytes[..len])
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn GameManager_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let gameManager = arg as *mut GameManager;

    if (*gameManager).demoMode != 0 {
        if WAS_PRESSED(TH_BUTTON_ANY) {
            g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
        }
        (*gameManager).demoFrames += 1;
        if (*gameManager).demoFrames == DEMO_FADEOUT_FRAMES {
            crate::ScreenEffect::ScreenEffect_RegisterChain(
                crate::ScreenEffect::SCREEN_EFFECT_FADE_OUT,
                120,
                COLOR_RGB(COLOR_BLACK),
                0,
                0,
            );
        }
        if (*gameManager).demoFrames >= DEMO_FRAMES {
            g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
        }
    }
    if (*gameManager).isInRetryMenu == 0
        && (*gameManager).isInGameMenu == 0
        && (*gameManager).demoMode == 0
        && WAS_PRESSED(TH_BUTTON_MENU)
    {
        (*gameManager).isInGameMenu = 1;
        g_GameManager.gameRegionPosition.x = GAME_REGION_POS_X;
        g_GameManager.gameRegionPosition.y = GAME_REGION_POS_Y;
        g_GameManager.gameRegionSize.x = GAME_REGION_WIDTH;
        g_GameManager.gameRegionSize.y = GAME_REGION_HEIGHT;
        g_Supervisor.forceRedrawFrames = 3;
    }

    (*gameManager).isInGameplay = if (*gameManager).isInRetryMenu == 0 && (*gameManager).isInGameMenu == 0 {
        TRUE
    } else {
        FALSE
    };

    g_Supervisor.viewport.X = (*gameManager).gameRegionPosition.x as u32;
    g_Supervisor.viewport.Y = (*gameManager).gameRegionPosition.y as u32;
    g_Supervisor.viewport.Width = (*gameManager).gameRegionSize.x as u32;
    g_Supervisor.viewport.Height = (*gameManager).gameRegionSize.y as u32;
    g_Supervisor.viewport.MinZ = 0.5;
    g_Supervisor.viewport.MaxZ = 1.0;

    SetupCamera(0.0);

    crate::dx::dev().SetViewport(&g_Supervisor.viewport);
    crate::dx::dev().Clear(
        0,
        core::ptr::null(),
        D3DCLEAR_ZBUFFER,
        crate::Stage::g_Stage.sky.fogColor,
        1.0,
        0,
    );

    // Seems like gameManager->isInGameMenu was supposed to have 3 states, but all the times it ends up checking both
    if (*gameManager).isInGameMenu == 1 || (*gameManager).isInGameMenu == 2 || (*gameManager).isInRetryMenu != 0 {
        return CHAIN_CALLBACK_RESULT_BREAK;
    }

    if (*gameManager).score >= (MAX_SCORE + 1) as u32 {
        (*gameManager).score = (MAX_SCORE - 9) as u32;
    }
    if (*gameManager).guiScore != (*gameManager).score {
        if (*gameManager).score < (*gameManager).guiScore {
            (*gameManager).score = (*gameManager).guiScore;
        }

        let mut scoreIncrement = ((*gameManager).score - (*gameManager).guiScore) >> 5;
        if scoreIncrement >= GUI_SCORE_STEP {
            scoreIncrement = GUI_SCORE_STEP;
        } else if scoreIncrement < 10 {
            scoreIncrement = 10;
        }
        scoreIncrement -= scoreIncrement % 10;

        if (*gameManager).nextScoreIncrement < scoreIncrement {
            (*gameManager).nextScoreIncrement = scoreIncrement;
        }
        if (*gameManager).guiScore + (*gameManager).nextScoreIncrement > (*gameManager).score {
            (*gameManager).nextScoreIncrement = (*gameManager).score - (*gameManager).guiScore;
        }

        (*gameManager).guiScore += (*gameManager).nextScoreIncrement;
        if (*gameManager).guiScore >= (*gameManager).score {
            (*gameManager).nextScoreIncrement = 0;
            (*gameManager).guiScore = (*gameManager).score;
        }
        if (*gameManager).livesEarned >= 0
            && g_ExtraLivesScores[(*gameManager).livesEarned as usize] <= (*gameManager).guiScore
        {
            if ((*gameManager).livesRemaining as i32) < MAX_LIVES {
                (*gameManager).livesRemaining += 1;
                g_SoundPlayer.PlaySoundId(SOUND_EXTEND);
            }
            crate::Gui::g_Gui.redrawFrames.lifeIcons = 2;
            (*gameManager).livesEarned += 1;
            (*gameManager).IncreaseSubrank(200);
        }
        if (*gameManager).highScore < (*gameManager).guiScore {
            (*gameManager).highScore = (*gameManager).guiScore;
        }
    }
    (*gameManager).gameFrames = (*gameManager).gameFrames.wrapping_add(1);
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn GameManager_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let gameManager = arg as *mut GameManager;

    if (*gameManager).isInGameMenu != 0 {
        (*gameManager).isInGameMenu = 2;
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn GameManager_AddedCallback(arg: *mut c_void) -> ZunResult {
    let mgr = arg as *mut GameManager;

    const g_EclFiles: [&str; 8] = [
        "dummy",
        "data/ecldata1.ecl",
        "data/ecldata2.ecl",
        "data/ecldata3.ecl",
        "data/ecldata4.ecl",
        "data/ecldata5.ecl",
        "data/ecldata6.ecl",
        "data/ecldata7.ecl",
    ];
    const g_AnmStageFiles: [[Option<&str>; 2]; 8] = [
        [Some("dummy"), Some("dummy")],
        [Some("data/stg1enm.anm"), Some("data/stg1enm2.anm")],
        [Some("data/stg2enm.anm"), Some("data/stg2enm2.anm")],
        [Some("data/stg3enm.anm"), None],
        [Some("data/stg4enm.anm"), None],
        [Some("data/stg5enm.anm"), Some("data/stg5enm2.anm")],
        [Some("data/stg6enm.anm"), Some("data/stg6enm2.anm")],
        [Some("data/stg7enm.anm"), Some("data/stg7enm2.anm")],
    ];
    const g_DifficultyInfoForReplay: [DifficultyInfo; 5] = [
        // rank, minRank, maxRank
        /* EASY    */ DifficultyInfo { rank: 16, minRank: 12, maxRank: 20 },
        /* NORMAL  */ DifficultyInfo { rank: 16, minRank: 10, maxRank: 32 },
        /* HARD    */ DifficultyInfo { rank: 16, minRank: 10, maxRank: 32 },
        /* LUNATIC */ DifficultyInfo { rank: 16, minRank: 10, maxRank: 32 },
        /* EXTRA   */ DifficultyInfo { rank: 16, minRank: 14, maxRank: 18 },
    ];
    const g_DifficultyInfo: [DifficultyInfo; 5] = [
        // rank, minRank, maxRank
        /* EASY    */ DifficultyInfo { rank: 16, minRank: 12, maxRank: 20 },
        /* NORMAL  */ DifficultyInfo { rank: 16, minRank: 10, maxRank: 32 },
        /* HARD    */ DifficultyInfo { rank: 16, minRank: 10, maxRank: 32 },
        /* LUNATIC */ DifficultyInfo { rank: 16, minRank: 10, maxRank: 32 },
        /* EXTRA   */ DifficultyInfo { rank: 16, minRank: 14, maxRank: 18 },
    ];

    let mut failedToLoadReplay = false;
    crate::dx::dev().ResourceManagerDiscardBytes(0);

    if g_Supervisor.curState != SUPERVISOR_STATE_NEXT_STAGE {
        g_Supervisor.defaultConfig.bombCount = g_GameManager.bombsRemaining as u8;
        g_Supervisor.defaultConfig.lifeCount = g_GameManager.livesRemaining as u8;
        (*mgr).gameRegionPosition.x = GAME_REGION_POS_X;
        (*mgr).gameRegionPosition.y = GAME_REGION_POS_Y;
        (*mgr).gameRegionSize.x = GAME_REGION_WIDTH;
        (*mgr).gameRegionSize.y = GAME_REGION_HEIGHT;
        (*mgr).playerMovementAreaTopLeftPos.x = GAME_REGION_LEFT + 8.0;
        (*mgr).playerMovementAreaTopLeftPos.y = GAME_REGION_TOP + 16.0;
        (*mgr).playerMovementAreaSize.x = GAME_REGION_WIDTH - (8.0 * 2.0);
        (*mgr).playerMovementAreaSize.y = GAME_REGION_HEIGHT - (16.0 * 2.0);
        (*mgr).gameplayTicks = 0;
        (*mgr).guiScore = 0;
        (*mgr).score = 0;
        (*mgr).nextScoreIncrement = 0;
        (*mgr).highScore = 100000;
        (*mgr).currentPower = 0;
        (*mgr).continuesUsed = 0;
        if (*mgr).currentStage >= STAGE_INDEX(ExtraStage) {
            (*mgr).difficulty = EXTRA as i32;
        }
        if (*mgr).difficulty < EXTRA as i32 {
            (*mgr).livesEarned = 0;
        } else {
            // Disable earning more lives
            (*mgr).livesEarned = (g_ExtraLivesScores.len() - 1) as i8;
        }
        g_GameManager.fullPowerScoreIdx = 0;
        (*mgr).rank = 8;
        (*mgr).grazeInTotal = 0;
        (*mgr).pointItemsCollected = 0;

        for i in 0..CATK_COUNT as i32 {
            let catk = &mut (*mgr).catk[i as usize];
            // Randomize catk content.
            let words = core::mem::size_of::<Catk>() / core::mem::size_of::<u16>();
            let p = catk as *mut Catk as *mut u16;
            for j in 0..words {
                *p.add(j) = g_Rng.GetRandomU16();
            }
            catk.base.magic = CATK_MAGIC as u32;
            catk.base.unkLen = core::mem::size_of::<Catk>() as u16;
            catk.base.length = core::mem::size_of::<Catk>() as u16;
            catk.base.version = TH6K_VERSION as u8;
            catk.idx = i as u16;
            catk.attempts = 0;
            catk.captures = 0;
        }
        {
            let scoredat = OpenScore("score.dat");
            g_GameManager.highScore = GetHighScore(
                scoredat,
                core::ptr::null_mut(),
                CURRENT_SHOTTYPE() as u32,
                g_GameManager.difficulty as u32,
            );
            ParseCatk(scoredat, (*mgr).catk.as_mut_ptr());
            ParseClrd(scoredat, (*mgr).clrd.as_mut_ptr());
            ParsePscr(scoredat, (*mgr).pscr.as_mut_ptr() as *mut Pscr);
            if (*mgr).isInPracticeMode != 0 {
                g_GameManager.highScore = (*mgr).pscr[CURRENT_SHOTTYPE() as usize]
                    [g_GameManager.currentStage as usize][g_GameManager.difficulty as usize]
                    .score as u32;
            }
            ReleaseScoreDat(scoredat);
        }
        (*mgr).rank = g_DifficultyInfo[g_GameManager.difficulty as usize].rank as i32;
        (*mgr).minRank = g_DifficultyInfo[g_GameManager.difficulty as usize].minRank as i32;
        (*mgr).maxRank = g_DifficultyInfo[g_GameManager.difficulty as usize].maxRank as i32;
        (*mgr).deaths = 0;
        (*mgr).bombsUsed = 0;
        (*mgr).spellcardsCaptured = 0;
    } else {
        (*mgr).guiScore = (*mgr).score;
        (*mgr).nextScoreIncrement = 0;
    }
    (*mgr).subRank = 0;
    (*mgr).pointItemsCollectedInStage = 0;
    (*mgr).grazeInStage = 0;
    (*mgr).isInGameMenu = 0;
    (*mgr).currentStage += 1; // NOTE: this really should've been after the if
    if g_GameManager.isInReplay == 0 {
        let shottype = CURRENT_SHOTTYPE();
        if (*mgr).continuesUsed == 0
            && ((*mgr).clrd[shottype as usize].stagesClearedWithoutContinues
                [g_GameManager.difficulty as usize] as i32)
                < (*mgr).currentStage - 1
        {
            (*mgr).clrd[shottype as usize].stagesClearedWithoutContinues
                [g_GameManager.difficulty as usize] = ((*mgr).currentStage - 1) as u8;
        }
        if ((*mgr).clrd[shottype as usize].stagesCleared[g_GameManager.difficulty as usize] as i32)
            < (*mgr).currentStage - 1
        {
            (*mgr).clrd[shottype as usize].stagesCleared[g_GameManager.difficulty as usize] =
                ((*mgr).currentStage - 1) as u8;
        }
    }
    if (*mgr).isInPracticeMode != 0 {
        match (*mgr).currentStage {
            Stage1 => {}
            Stage2 => {
                (*mgr).currentPower = (MAX_POWER / 2) as u16;
            }
            _ => {
                (*mgr).currentPower = MAX_POWER as u16;
            }
        }
    }
    g_Supervisor.LoadPbg3(CM_PBG3_INDEX, TH_CM_DAT_FILE);
    g_Supervisor.LoadPbg3(ST_PBG3_INDEX, TH_ST_DAT_FILE);
    if g_GameManager.isInReplay == TRUE {
        let replayPath = cstr_slice(&g_GameManager.replayPath).to_string();
        if crate::ReplayManager::ReplayManager_RegisterChain(1, &replayPath) != ZUN_SUCCESS {
            failedToLoadReplay = true;
        }
        while ((*mgr).livesEarned as usize) < g_ExtraLivesScores.len()
            && g_ExtraLivesScores[(*mgr).livesEarned as usize] <= (*mgr).guiScore
        {
            (*mgr).livesEarned += 1;
        }
        (*mgr).minRank = g_DifficultyInfoForReplay[g_GameManager.difficulty as usize].minRank as i32;
        (*mgr).maxRank = g_DifficultyInfoForReplay[g_GameManager.difficulty as usize].maxRank as i32;
    }
    g_Rng.ResetGenerationCount();
    (*mgr).randomSeed = g_Rng.GetSeed();
    if crate::Stage::Stage_RegisterChain((*mgr).currentStage as u32) != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_STAGE);
        return ZUN_ERROR;
    }

    if crate::Player::Player_RegisterChain(0) != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_PLAYER);
        return ZUN_ERROR;
    }
    if crate::BulletManager::BulletManager_RegisterChain("data/etama.anm") != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_BULLETMANAGER);
        return ZUN_ERROR;
    }
    if crate::EnemyManager::EnemyManager_RegisterChain(
        g_AnmStageFiles[(*mgr).currentStage as usize][0],
        g_AnmStageFiles[(*mgr).currentStage as usize][1],
    ) != ZUN_SUCCESS
    {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_ENEMYMANAGER);
        return ZUN_ERROR;
    }
    if crate::EclManager::g_EclManager.Load(g_EclFiles[(*mgr).currentStage as usize]) != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_ECLMANAGER);
        return ZUN_ERROR;
    }
    if crate::EffectManager::EffectManager_RegisterChain() != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_EFFECTMANAGER);
        return ZUN_ERROR;
    }
    if crate::Gui::Gui_RegisterChain() != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_GAMEMANAGER_FAILED_TO_INITIALIZE_GUI);
        return ZUN_ERROR;
    }
    if g_GameManager.isInReplay == 0 {
        crate::ReplayManager::ReplayManager_RegisterChain(0, "replay/th6_00.rpy");
    }
    if g_GameManager.demoMode == 0 {
        // Read boss battle, and store it for use when boss is started.
        let stdFile = crate::Stage::g_Stage.stdFile;
        let bossPath = cstr_slice(&(*stdFile).songPaths[1]).to_string();
        g_Supervisor.ReadMidiFile(1, &bossPath);
        // Immediately start playing this level's theme.
        let stagePath = cstr_slice(&(*stdFile).songPaths[0]).to_string();
        g_Supervisor.PlayAudio(&stagePath);
    }
    (*mgr).isInRetryMenu = 0;
    (*mgr).isInGameplay = TRUE;
    if g_Supervisor.curState != SUPERVISOR_STATE_NEXT_STAGE {
        g_Supervisor.effectiveTotalFrameTime = 0.0;
        g_Supervisor.targetTotalFrameTime = 0.0;
    }
    (*mgr).isTimeStopped = 0;
    (*mgr).score = 0;
    (*mgr).isGameCompleted = 0;
    crate::AsciiManager::g_AsciiManager.InitializeVms();
    if failedToLoadReplay {
        g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
    }
    // The browser back buffer is persistent (like D3D's), but the original HUD
    // is only redrawn while the intro/force-redraw window is open. Keep the
    // window open long enough to cover the loading logo's fade-out ghost.
    g_Supervisor.forceRedrawFrames = 600;
    ZUN_SUCCESS
}

unsafe extern "C" fn GameManager_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let mgr = arg as *mut GameManager;

    crate::dx::dev().ResourceManagerDiscardBytes(0);
    if g_GameManager.demoMode == 0 {
        g_Supervisor.StopAudio();
    }
    crate::Stage::Stage_CutChain();
    crate::BulletManager::BulletManager_CutChain();
    crate::Player::Player_CutChain();
    crate::EnemyManager::EnemyManager_CutChain();
    crate::EclManager::g_EclManager.Unload();
    crate::EffectManager::EffectManager_CutChain();
    crate::Gui::Gui_CutChain();
    crate::ReplayManager::StopRecordingReplay();
    (*mgr).isInGameplay = FALSE;
    crate::AsciiManager::g_AsciiManager.InitializeVms();
    ZUN_SUCCESS
}

pub unsafe fn GameManager_RegisterChain() -> ZunResult {
    let mgr: *mut GameManager = &raw mut g_GameManager;

    g_GameMgrCalcChainElem.SetCallback(Some(GameManager_OnUpdate));
    g_GameMgrCalcChainElem.addedCallback = Some(GameManager_AddedCallback);
    g_GameMgrCalcChainElem.deletedCallback = Some(GameManager_DeletedCallback);
    g_GameMgrCalcChainElem.arg = mgr as *mut c_void;

    (*mgr).gameFrames = 0;

    if g_FuncChain.AddToCalcChain(&raw mut g_GameMgrCalcChainElem, TH_CHAIN_PRIO_CALC_GAMEMANAGER) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    g_GameManagerOnDrawChain.SetCallback(Some(GameManager_OnDraw));
    g_GameManagerOnDrawChain.arg = mgr as *mut c_void;
    g_FuncChain.AddToDrawChain(&raw mut g_GameManagerOnDrawChain, TH_CHAIN_PRIO_DRAW_GAMEMANAGER);
    ZUN_SUCCESS
}

pub unsafe fn GameManager_CutChain() {
    g_FuncChain.Cut(&raw mut g_GameMgrCalcChainElem);
    g_FuncChain.Cut(&raw mut g_GameManagerOnDrawChain);
}

// ---------------------------------------------------------------------------
// Camera setup
// ---------------------------------------------------------------------------

pub unsafe fn SetupCameraStageBackground(extraRenderDistance: f32) {
    let viewportMiddleWidth = g_Supervisor.viewport.Width as f32 / 2.0;
    let viewportMiddleHeight = g_Supervisor.viewport.Height as f32 / 2.0;
    let aspectRatio = g_Supervisor.viewport.Width as f32 / g_Supervisor.viewport.Height as f32;
    let fov = D3DXToRadian(30.0);
    let cameraDistance = viewportMiddleHeight / (fov / 2.0).tan();
    D3DXMatrixLookAtLH(
        &mut g_Supervisor.viewMatrix,
        &D3DXVECTOR3::new(viewportMiddleWidth, -viewportMiddleHeight, -cameraDistance),
        &D3DXVECTOR3::new(viewportMiddleWidth, -viewportMiddleHeight, 0.0),
        &D3DXVECTOR3::new(0.0, 1.0, 0.0),
    );
    g_GameManager.cameraDistance = cameraDistance.abs();
    D3DXMatrixPerspectiveFovLH(
        &mut g_Supervisor.projectionMatrix,
        fov,
        aspectRatio,
        100.0,
        10000.0 + extraRenderDistance,
    );
    crate::dx::dev().SetTransform(D3DTS_VIEW, &g_Supervisor.viewMatrix);
    crate::dx::dev().SetTransform(D3DTS_PROJECTION, &g_Supervisor.projectionMatrix);
}

pub unsafe fn SetupCamera(extraRenderDistance: f32) {
    let viewportMiddleWidth = g_Supervisor.viewport.Width as f32 / 2.0;
    let viewportMiddleHeight = g_Supervisor.viewport.Height as f32 / 2.0;
    let aspectRatio = g_Supervisor.viewport.Width as f32 / g_Supervisor.viewport.Height as f32;
    let fov = D3DXToRadian(30.0);
    let cameraDistance = viewportMiddleHeight / (fov / 2.0).tan();
    D3DXMatrixLookAtLH(
        &mut g_Supervisor.viewMatrix,
        &D3DXVECTOR3::new(
            viewportMiddleWidth,
            -viewportMiddleHeight,
            -cameraDistance * g_GameManager.stageCameraFacingDir.z,
        ),
        &D3DXVECTOR3::new(
            viewportMiddleWidth + g_GameManager.stageCameraFacingDir.x,
            -viewportMiddleHeight + g_GameManager.stageCameraFacingDir.y,
            0.0,
        ),
        &D3DXVECTOR3::new(0.0, 1.0, 0.0),
    );
    g_GameManager.cameraDistance = cameraDistance.abs();
    D3DXMatrixPerspectiveFovLH(
        &mut g_Supervisor.projectionMatrix,
        fov,
        aspectRatio,
        100.0,
        10000.0 + extraRenderDistance,
    );
    crate::dx::dev().SetTransform(D3DTS_VIEW, &g_Supervisor.viewMatrix);
    crate::dx::dev().SetTransform(D3DTS_PROJECTION, &g_Supervisor.projectionMatrix);
}
