//! Port of `EnemyManager.hpp` + `EnemyManager.cpp`.
//!
//! Owns the enemy array, the stage timeline interpreter, the calc/draw chain
//! callbacks and the per-enemy update logic.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ffi::c_void;
use core::ptr::{addr_of_mut, null_mut};

use crate::AnmIdx::*;
use crate::AnmManager::{
    g_AnmManager, AnmColorOp_Add, AnmColorOp_Modulate, AnmVm, IS_VALID_SCRIPT_ID, NO_SCRIPT,
    SCRIPT_RUNNING,
};
use crate::BulletManager::g_BulletManager;
use crate::Chain::{
    g_FuncChain, ChainElem, CHAIN_CALLBACK_RESULT_CONTINUE, TH_CHAIN_PRIO_CALC_ENEMYMANAGER,
    TH_CHAIN_PRIO_DRAW_ENEMYMANAGER,
};
use crate::EclManager::{g_EclManager, TimelineInstr, TimelineInstr_args, TimelineEnemyCreateArgs};
use crate::EffectManager::g_EffectManager;
use crate::Enemy::*;
use crate::GameManager::g_GameManager;
use crate::Global::*;
use crate::Gui::g_Gui;
use crate::ItemManager::g_ItemManager;
use crate::Player::g_Player;
use crate::SoundPlayer::g_SoundPlayer;
use crate::ZunMath::{FloatRect, ZUN_PI};
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{D3DCOLOR, D3DXVECTOR3};
use crate::i18n::*;

// ---------------------------------------------------------------------------
// Mirrored values from headers owned by other modules
// ---------------------------------------------------------------------------

// GameManager.hpp
const EASY: i32 = 0;
const Stage5: i32 = 5;

// ItemManager.hpp
const ITEM_RANDOM_ITEM: i32 = -1;
const ITEM_POWER_SMALL: i32 = 0;
const ITEM_POINT: i32 = 1;
const ITEM_POWER_BIG: i32 = 2;

// EffectManager.hpp
const PARTICLE_POP: i32 = 0;
const SPARK_TYPE_WHITE: i32 = 0;
const PARTICLE_SPARK: i32 = 4;

// SoundPlayer.hpp
const SOUND_ENEMY_DIE: i32 = 2;
const SOUND_ENEMY_HIT: i32 = 20;

// BulletManager.hpp
const BULLET_CLEAR: i32 = 0;
const BULLET_CANCEL: i32 = 1;

// Player.hpp
const COLLISION_HIT: i32 = 1;

// Gui.hpp
const MSG_SCRIPTS_PER_CHARACTER: i32 = 10;

// ---------------------------------------------------------------------------
// Spellcard
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Spellcard {
    pub isCapturing: BOOL,
    pub ticksActive: u32,
    pub captureScore: i32,
    pub id: u32,
    pub usedBombTick: u32,
}

impl Default for Spellcard {
    fn default() -> Spellcard {
        unsafe { core::mem::zeroed() }
    }
}

pub const MAX_ENEMY_COUNT: usize = 256;
pub const MAX_BOSS_COUNT: usize = 8;

// ---------------------------------------------------------------------------
// Item tables
// ---------------------------------------------------------------------------

const ITEM_SPAWNS: u16 = 3;
const ITEM_TABLES: u16 = 8;

// clang-format off
static g_RandomItems: [u8; 32] = [
    ITEM_POWER_SMALL as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POINT as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POINT as u8,
    ITEM_POINT as u8,
    ITEM_POINT as u8,
    ITEM_POWER_SMALL as u8,
    ITEM_POWER_BIG as u8,
];
// clang-format on

// ---------------------------------------------------------------------------
// Chain globals / EnemyManager
// ---------------------------------------------------------------------------

pub static mut g_EnemyManagerCalcChain: ChainElem = ChainElem::zeroed();
pub static mut g_EnemyDrawChain: ChainElem = ChainElem::zeroed();

#[repr(C)]
pub struct EnemyManager {
    pub stgEnmAnmFilename: Option<&'static str>,
    pub stgEnm2AnmFilename: Option<&'static str>,
    pub enemyTemplate: Enemy,
    pub enemies: [Enemy; MAX_ENEMY_COUNT + 1], // +1 dummy slot
    pub bosses: [*mut Enemy; MAX_BOSS_COUNT],
    pub randomItemSpawnIndex: u16,
    pub randomItemTableIndex: u16,
    pub enemyCount: i32,
    pub pad0: [u8; 4],
    pub spellcard: Spellcard,
    pub pad1: [u8; 4],
    pub timelineInstr: *mut TimelineInstr,
    pub timelineTime: ZunTimer,
}

impl EnemyManager {
    pub const fn new() -> EnemyManager {
        unsafe { core::mem::zeroed() }
    }

    pub unsafe fn Initialize(&mut self) {
        let this = self as *mut EnemyManager;
        core::ptr::write_bytes(
            this as *mut u8,
            0,
            core::mem::size_of::<EnemyManager>(),
        );

        let enemy = &mut (*this).enemyTemplate as *mut Enemy;
        for i in 0..ENEMY_ANM_SLOTS {
            (*enemy).vms[i].scriptId = NO_SCRIPT;
        }
        (*enemy).flags.isSlotOccupied = true;
        (*enemy).phaseTimer.SetCurrent(0);
        (*enemy).flags.isInteractable = true;
        (*enemy).flags.hasContactHitbox = true;
        (*enemy).flags.hasBeenInBounds = false;
        (*enemy).hitboxSize = D3DXVECTOR3::new(12.0, 12.0, 12.0);
        (*enemy).axisSpeed = D3DXVECTOR3::zero();
        (*enemy).angularVelocity = 0.0;
        (*enemy).angle = 0.0;
        (*enemy).acceleration = 0.0;
        (*enemy).speed = 0.0;
        (*enemy).flags.movementMode = EnemyMove_AxisSpeed;
        (*enemy).flags.shootingDisabled = false;
        (*enemy).flags.mirrored = false;
        (*enemy).flags.isBoss = false;
        (*enemy).stackDepth = 0;
        (*enemy).life = 1;
        (*enemy).score = 100;
        (*enemy).deathParticle = PARTICLE_POP as u8;
        (*enemy).deathSparkParticle = SPARK_TYPE_WHITE as u8;
        (*enemy).unkParticle = 0;
        (*enemy).shootInterval = 0;
        (*enemy).shootIntervalTimer.SetCurrent(0);
        (*enemy).shootOffset = D3DXVECTOR3::zero();
        (*enemy).anmPoseLeft = NO_SCRIPT;
        (*enemy).anmPoseRight = NO_SCRIPT;
        (*enemy).anmPoseDefault = NO_SCRIPT;
        (*enemy).flags.isDamageable = true;
        (*enemy).flags.deathMode = EnemyDeath_DespawnNoCallback;
        (*enemy).deathCallbackSub = crate::EclManager::NO_SUB;
        (*enemy).flags.hasMovementBounds = false;
        (*enemy).spellEffectCount = 0;
        (*enemy).pendingInterrupt = -1;
        (*enemy).lifeCallbackThreshold = -1;
        (*enemy).timerCallbackThreshold = -1;
        (*enemy).laserStore = 0;
        (*enemy).hitEffectDelay = 0;
        (*enemy).flags.rotateAnm = false;
        (*enemy).bulletRankSpeedLow = -0.5;
        (*enemy).bulletRankSpeedHigh = 0.5;
    }

    /// `EnemyManager::EnemyManager()`.
    pub unsafe fn EnemyManager(self_: &mut EnemyManager) {
        self_.Initialize();
    }

    pub unsafe fn SpawnEnemy(
        &mut self,
        eclSubId: i32,
        pos: *mut D3DXVECTOR3,
        life: i16,
        itemDrop: i16,
        score: i32,
    ) -> *mut Enemy {
        let mut newEnemy = &mut self.enemies[0] as *mut Enemy;
        for _ in 0..MAX_ENEMY_COUNT {
            if (*newEnemy).flags.isSlotOccupied {
                newEnemy = newEnemy.add(1);
                continue;
            }

            *newEnemy = self.enemyTemplate;

            if life >= 0 {
                (*newEnemy).life = life as i32;
            }

            (*newEnemy).position = *pos;
            g_EclManager.SetContextSub(&mut (*newEnemy).currentContext, eclSubId as i16);
            g_EclManager.RunEcl(newEnemy);
            (*newEnemy).color = (*newEnemy).primaryVm.color;
            (*newEnemy).itemDrop = itemDrop as i8;

            if life >= 0 {
                (*newEnemy).life = life as i32;
            }

            if score >= 0 {
                (*newEnemy).score = score;
            }

            (*newEnemy).maxLife = (*newEnemy).life;
            break;
        }
        newEnemy
    }

    /// `EnemyManager::RunEclTimeline()`.
    pub unsafe fn RunEclTimeline(&mut self) {
        let this = self as *mut EnemyManager;

        if (*this).timelineInstr.is_null() {
            (*this).timelineInstr = g_EclManager.timeline;
        }
        if g_Gui.IsMsgActive() == 0 {
            // Increases the subrank at regular intervals; the interval gets
            // shorter with the number of lives lost.
            let mut subrankIncreaseFrame: i32 = 10 * 4 * 60;
            subrankIncreaseFrame -= g_GameManager.GetLives() * 4 * 60;
            if (*this).timelineTime.HasTicked()
                && ((*this).timelineTime.current % subrankIncreaseFrame) == 0
            {
                g_GameManager.IncreaseSubrank(100);
            }
        }

        while (*(*this).timelineInstr).time >= 0 {
            if (*this).timelineTime == (*(*this).timelineInstr).time as i32 {
                let timelineInstr = (*this).timelineInstr;
                match (*(*this).timelineInstr).opCode as i32 {
                    crate::EclManager::TIMELINE_OPCODE_ENEMY_CREATE => {
                        if !g_Gui.IsBossPresent() {
                            let args = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr)
                                    as *const TimelineEnemyCreateArgs,
                            );
                            let mut pos = args.pos;
                            (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                args.subLife as i16,
                                args.itemDrop as i16,
                                args.score as i32,
                            );
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_DUMMY_CREATE => {
                        if !g_Gui.IsBossPresent() {
                            let mut pos = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr) as *const D3DXVECTOR3,
                            );
                            (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                -1,
                                ITEM_RANDOM_ITEM as i16,
                                -1,
                            );
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_ENEMY_CREATE_MIRROR => {
                        if !g_Gui.IsBossPresent() {
                            let args = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr)
                                    as *const TimelineEnemyCreateArgs,
                            );
                            let mut pos = args.pos;
                            let spawnedEnemy = (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                args.subLife as i16,
                                args.itemDrop as i16,
                                args.score as i32,
                            );
                            (*spawnedEnemy).flags.mirrored = true;
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_DUMMY_CREATE_MIRROR => {
                        if !g_Gui.IsBossPresent() {
                            let mut pos = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr) as *const D3DXVECTOR3,
                            );
                            let spawnedEnemy = (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                -1,
                                ITEM_RANDOM_ITEM as i16,
                                -1,
                            );
                            (*spawnedEnemy).flags.mirrored = true;
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_ENEMY_CREATE_RANDOM => {
                        if !g_Gui.IsBossPresent() {
                            let args = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr)
                                    as *const TimelineEnemyCreateArgs,
                            );
                            let mut pos = args.pos;
                            if crate::EclManager::TIMELINE_POS_NOT_SET(args.pos.x) {
                                pos.x = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.x);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(args.pos.y) {
                                pos.y = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.y);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(args.pos.z) {
                                pos.z = g_Rng.GetRandomF32InRange(800.0);
                            }
                            (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                args.subLife as i16,
                                args.itemDrop as i16,
                                args.score as i32,
                            );
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_DUMMY_CREATE_RANDOM => {
                        if !g_Gui.IsBossPresent() {
                            let mut pos = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr) as *const D3DXVECTOR3,
                            );
                            if crate::EclManager::TIMELINE_POS_NOT_SET(pos.x) {
                                pos.x = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.x);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(pos.y) {
                                pos.y = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.y);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(pos.z) {
                                pos.z = g_Rng.GetRandomF32InRange(800.0);
                            }
                            (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                -1,
                                ITEM_RANDOM_ITEM as i16,
                                -1,
                            );
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_ENEMY_CREATE_MIRROR_RANDOM => {
                        if !g_Gui.IsBossPresent() {
                            let args = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr)
                                    as *const TimelineEnemyCreateArgs,
                            );
                            let mut pos = args.pos;
                            if crate::EclManager::TIMELINE_POS_NOT_SET(args.pos.x) {
                                pos.x = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.x);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(args.pos.y) {
                                pos.y = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.y);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(args.pos.z) {
                                pos.z = g_Rng.GetRandomF32InRange(800.0);
                            }
                            let spawnedEnemy = (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                args.subLife as i16,
                                args.itemDrop as i16,
                                args.score as i32,
                            );
                            (*spawnedEnemy).flags.mirrored = true;
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_DUMMY_CREATE_MIRROR_RANDOM => {
                        if !g_Gui.IsBossPresent() {
                            let mut pos = core::ptr::read_unaligned(
                                TimelineInstr_args(timelineInstr) as *const D3DXVECTOR3,
                            );
                            if crate::EclManager::TIMELINE_POS_NOT_SET(pos.x) {
                                pos.x = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.x);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(pos.y) {
                                pos.y = g_Rng
                                    .GetRandomF32InRange(g_GameManager.playerMovementAreaSize.y);
                            }
                            if crate::EclManager::TIMELINE_POS_NOT_SET(pos.z) {
                                pos.z = g_Rng.GetRandomF32InRange(800.0);
                            }
                            let spawnedEnemy = (*this).SpawnEnemy(
                                (*timelineInstr).arg0 as i32,
                                &mut pos,
                                -1,
                                ITEM_RANDOM_ITEM as i16,
                                -1,
                            );
                            (*spawnedEnemy).flags.mirrored = true;
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_MSG_READ => {
                        if g_GameManager.difficulty == EASY
                            && g_GameManager.currentStage == Stage5
                            && (*timelineInstr).arg0 == 1
                        {
                            g_Gui.MsgRead(
                                (g_GameManager.character as i32) * MSG_SCRIPTS_PER_CHARACTER + 3,
                            );
                        } else {
                            g_Gui.MsgRead(
                                (g_GameManager.character as i32) * MSG_SCRIPTS_PER_CHARACTER
                                    + (*timelineInstr).arg0 as i32,
                            );
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_MSG_WAIT => {
                        if g_Gui.MsgWait() != 0 {
                            (*this).timelineTime.Decrement(1);
                            return;
                        }
                    }
                    crate::EclManager::TIMELINE_OPCODE_BOSS_INTERRUPT => {
                        let args = TimelineInstr_args(timelineInstr) as *const u32;
                        let boss = (*this).bosses[*args as usize];
                        (*boss).pendingInterrupt = *args.add(1) as i32;
                    }
                    crate::EclManager::TIMELINE_OPCODE_PLAYER_POWER => {
                        g_GameManager.currentPower = (*timelineInstr).arg0 as u16;
                    }
                    crate::EclManager::TIMELINE_OPCODE_BOSS_WAIT => {
                        let bossId = (*timelineInstr).arg0 as usize;
                        if !(*this).bosses[bossId].is_null()
                            && (*(*this).bosses[bossId]).flags.isSlotOccupied
                        {
                            (*this).timelineTime.Decrement(1);
                            return;
                        }
                    }
                    _ => {}
                }
            } else if (*this).timelineTime < (*(*this).timelineInstr).time as i32 {
                break;
            }
            (*this).timelineInstr = crate::EclManager::offset_ptr(
                (*this).timelineInstr,
                (*(*this).timelineInstr).size as isize,
            );
        }
        if g_Gui.IsMsgActive() == 0 {
            g_GameManager.gameplayTicks += 1;
        }
    }
}

pub static mut g_EnemyManager: EnemyManager = EnemyManager::new();

// ---------------------------------------------------------------------------
// Spell effects helper
// ---------------------------------------------------------------------------

unsafe fn UpdateSpellEffects(enemy: *mut Enemy) {
    for i in 0..(*enemy).spellEffectCount {
        let effect = (*enemy).spellEffects[i as usize];
        if effect.is_null() {
            continue;
        }

        (*effect).offset = (*enemy).position;
        if (*effect).radius < (*enemy).spellEffectRadius {
            (*effect).radius += 0.3;
        }
        (*effect).angle = ReduceAngleAdd((*effect).angle, ZUN_PI / 100.0);
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn EnemyManager_OnUpdate(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut EnemyManager;
    let mut hitByBomb: BOOL;

    mgr_run_ecl_timeline(mgr);
    let mut curEnemy = addr_of_mut!((*mgr).enemies) as *mut Enemy;
    (*mgr).enemyCount = 0;
    for i in 0..MAX_ENEMY_COUNT {
        if !(*curEnemy).flags.isSlotOccupied {
            curEnemy = curEnemy.add(1);
            continue;
        }
        (*mgr).enemyCount += 1;
        (*curEnemy).Move();
        (*curEnemy).ClampPos();
        if !(*curEnemy).flags.hasBeenInBounds
            && g_GameManager.IsInBounds(
                (*curEnemy).position.x,
                (*curEnemy).position.y,
                (*(*curEnemy).primaryVm.sprite).width,
                (*(*curEnemy).primaryVm.sprite).height,
            ) != 0
        {
            (*curEnemy).flags.hasBeenInBounds = true;
        }
        if (*curEnemy).flags.hasBeenInBounds
            && g_GameManager.IsInBounds(
                (*curEnemy).position.x,
                (*curEnemy).position.y,
                (*(*curEnemy).primaryVm.sprite).width,
                (*(*curEnemy).primaryVm.sprite).height,
            ) == 0
        {
            (*curEnemy).flags.isSlotOccupied = false;
            (*curEnemy).Despawn();
            curEnemy = curEnemy.add(1);
            continue;
        }
        if (*curEnemy).lifeCallbackThreshold >= 0 {
            (*curEnemy).HandleLifeCallback();
        }
        if (*curEnemy).timerCallbackThreshold >= 0 {
            (*curEnemy).HandleTimerCallback();
        }
        if g_EclManager.RunEcl(curEnemy) == ZUN_ERROR {
            (*curEnemy).flags.isSlotOccupied = false;
            (*curEnemy).Despawn();
            curEnemy = curEnemy.add(1);
            continue;
        }
        (*curEnemy).ClampPos();
        (*curEnemy).primaryVm.color = (*curEnemy).color;
        (*g_AnmManager).RunAnm(&mut (*curEnemy).primaryVm);
        (*curEnemy).color = (*curEnemy).primaryVm.color;
        for j in 0..ENEMY_ANM_SLOTS {
            if IS_VALID_SCRIPT_ID((*curEnemy).vms[j].scriptId as i32)
                && (*g_AnmManager).RunAnm(&mut (*curEnemy).vms[j]) != SCRIPT_RUNNING
            {
                (*curEnemy).vms[j].scriptId = NO_SCRIPT;
            }
        }
        hitByBomb = FALSE;
        if (*curEnemy).flags.hasBeenInBounds && !(*curEnemy).flags.isInvisible {
            let enemyLifeBeforeDmg = (*curEnemy).life;
            if (*curEnemy).flags.hasContactHitbox && (*curEnemy).flags.isInteractable {
                let mut enemyHitbox = (*curEnemy).hitboxSize / 1.5;
                if g_Player.CheckCollision(&mut (*curEnemy).position, &mut enemyHitbox)
                    == COLLISION_HIT
                    && (*curEnemy).flags.isInteractable
                    && !(*curEnemy).flags.isBoss
                {
                    (*curEnemy).life -= 10;
                }
            }
            if (*curEnemy).flags.isInteractable {
                let mut damage = g_Player.CalcDamageToEnemy(
                    &mut (*curEnemy).position,
                    &mut (*curEnemy).hitboxSize,
                    &mut hitByBomb,
                );
                if damage >= 70 {
                    damage = 70;
                }
                g_GameManager.score =
                    ((damage / 5) * 10) as u32 + g_GameManager.score;
                if (*mgr).spellcard.ticksActive != 0 {
                    if hitByBomb == FALSE {
                        if damage > 7 {
                            damage /= 7;
                        } else if damage != 0 {
                            damage = 1;
                        }
                    } else if (*mgr).spellcard.usedBombTick != 0 {
                        if damage > 3 {
                            damage /= 3;
                        } else if damage != 0 {
                            damage = 1;
                        }
                    } else {
                        // Bombs used before a spell starts do no damage during spells
                        damage = 0;
                    }
                }
                if (*curEnemy).flags.isDamageable {
                    (*curEnemy).life -= damage;
                }
                if g_Player.homingPosition.y < (*curEnemy).position.y {
                    g_Player.homingPosition = (*curEnemy).position;
                }
            }
            if (*curEnemy).life <= 0 && (*curEnemy).flags.isInteractable {
                (*curEnemy).lifeCallbackThreshold = -1;
                (*curEnemy).timerCallbackThreshold = -1;
                let deathMode = (*curEnemy).flags.deathMode;
                if deathMode == EnemyDeath_SetHpTo1 {
                    (*curEnemy).life = 1;
                    (*curEnemy).flags.isDamageable = false;
                    (*curEnemy).flags.deathMode = EnemyDeath_DespawnNoCallback;
                    g_Gui.SetBossPresent(false);
                    g_EffectManager.SpawnParticles(
                        (*curEnemy).deathParticle as i32,
                        &mut (*curEnemy).position,
                        1,
                        crate::ZunColor::COLOR_WHITE,
                    );
                    g_EffectManager.SpawnParticles(
                        (*curEnemy).deathParticle as i32,
                        &mut (*curEnemy).position,
                        1,
                        crate::ZunColor::COLOR_WHITE,
                    );
                    g_EffectManager.SpawnParticles(
                        (*curEnemy).deathParticle as i32,
                        &mut (*curEnemy).position,
                        1,
                        crate::ZunColor::COLOR_WHITE,
                    );
                } else {
                    if deathMode == EnemyDeath_DisableInteraction {
                        g_GameManager.AddScore((*curEnemy).score);
                        (*curEnemy).flags.isInteractable = false;
                    } else if deathMode == EnemyDeath_DespawnNoCallback {
                        g_GameManager.AddScore((*curEnemy).score);
                        (*curEnemy).flags.isSlotOccupied = false;
                    }

                    if deathMode == EnemyDeath_DisableInteraction
                        || deathMode == EnemyDeath_DespawnNoCallback
                    {
                        if (*curEnemy).flags.isBoss {
                            g_Gui.SetBossPresent(false);
                            ResetSpellEffects(curEnemy);
                        }
                    }

                    // fallthrough (DropItemsOnly)
                    if (*curEnemy).itemDrop >= 0 {
                        g_EffectManager.SpawnParticles(
                            (*curEnemy).deathSparkParticle as i32 + PARTICLE_SPARK,
                            &mut (*curEnemy).position,
                            3,
                            crate::ZunColor::COLOR_WHITE,
                        );
                        g_ItemManager.SpawnItem(
                            &mut (*curEnemy).position,
                            (*curEnemy).itemDrop as i32,
                            hitByBomb,
                        );
                    } else if (*curEnemy).itemDrop as i32 == ITEM_RANDOM_ITEM {
                        if ((*mgr).randomItemSpawnIndex % ITEM_SPAWNS) == 0 {
                            g_EffectManager.SpawnParticles(
                                (*curEnemy).deathSparkParticle as i32 + PARTICLE_SPARK,
                                &mut (*curEnemy).position,
                                6,
                                crate::ZunColor::COLOR_WHITE,
                            );
                            g_ItemManager.SpawnItem(
                                &mut (*curEnemy).position,
                                g_RandomItems[(*mgr).randomItemTableIndex as usize] as i32,
                                hitByBomb,
                            );
                            (*mgr).randomItemTableIndex += 1;
                            if (*mgr).randomItemTableIndex >= g_RandomItems.len() as u16 {
                                (*mgr).randomItemTableIndex = 0;
                            }
                        }
                        (*mgr).randomItemSpawnIndex += 1;
                    }
                    if (*curEnemy).flags.isBoss
                        && g_EnemyManager.spellcard.ticksActive == 0
                    {
                        g_BulletManager.DespawnBulletsForScore(12800, BULLET_CLEAR);
                    }
                    (*curEnemy).life = 0;
                }
                g_SoundPlayer.PlaySoundId((i % 2) as i32 + SOUND_ENEMY_DIE);
                g_EffectManager.SpawnParticles(
                    (*curEnemy).deathParticle as i32,
                    &mut (*curEnemy).position,
                    1,
                    crate::ZunColor::COLOR_WHITE,
                );
                g_EffectManager.SpawnParticles(
                    (*curEnemy).deathSparkParticle as i32 + PARTICLE_SPARK,
                    &mut (*curEnemy).position,
                    4,
                    crate::ZunColor::COLOR_WHITE,
                );
                if crate::EclManager::IS_VALID_SUB_ID((*curEnemy).deathCallbackSub) {
                    (*curEnemy).ResetRank();
                    (*curEnemy).stackDepth = 0;
                    g_EclManager.SetContextSub(
                        &mut (*curEnemy).currentContext,
                        (*curEnemy).deathCallbackSub as i16,
                    );
                    (*curEnemy).deathCallbackSub = crate::EclManager::NO_SUB;
                }
            }
            if (*curEnemy).flags.isBoss && g_Gui.IsMsgActive() == 0 {
                g_Gui.SetBossHealthBar((*curEnemy).LifePercent());
            }
            if (*curEnemy).hitEffectDelay != 0 {
                (*curEnemy).hitEffectDelay -= 1;
                (*curEnemy).primaryVm.flags.colorOp = AnmColorOp_Modulate as u32;
            } else if enemyLifeBeforeDmg > (*curEnemy).life {
                g_SoundPlayer.PlaySoundId(SOUND_ENEMY_HIT);
                (*curEnemy).primaryVm.flags.colorOp = AnmColorOp_Add as u32;
                (*curEnemy).hitEffectDelay = 4;
            } else {
                (*curEnemy).primaryVm.flags.colorOp = AnmColorOp_Modulate as u32;
            }
        }
        UpdateSpellEffects(curEnemy);
        if g_GameManager.isTimeStopped == 0 {
            (*curEnemy).phaseTimer.Tick();
        }
        curEnemy = curEnemy.add(1);
    }
    (*mgr).timelineTime.Tick();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe fn mgr_run_ecl_timeline(mgr: *mut EnemyManager) {
    (*mgr).RunEclTimeline();
}

pub unsafe extern "C" fn EnemyManager_OnDraw(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut EnemyManager;
    let mut curEnemy = addr_of_mut!((*mgr).enemies) as *mut Enemy;

    for _ in 0..MAX_ENEMY_COUNT {
        if !(*curEnemy).flags.isSlotOccupied {
            curEnemy = curEnemy.add(1);
            continue;
        }
        if (*curEnemy).flags.isInvisible {
            curEnemy = curEnemy.add(1);
            continue;
        }

        for j in 0..ENEMY_ANM_SLOTS / 2 {
            let curEnemyVm = &mut (*curEnemy).vms[j] as *mut AnmVm;
            if IS_VALID_SCRIPT_ID((*curEnemyVm).scriptId as i32) {
                if (*curEnemyVm).autoRotate != crate::AnmManager::AnmAutoRotate_Off {
                    (*curEnemyVm).rotation.z = (*curEnemy).angle;
                }
                (*curEnemyVm).pos = (*curEnemy).position + (*curEnemyVm).offset;
                (*curEnemyVm).pos.z = 0.495;
                (*g_AnmManager).Draw3D(curEnemyVm);
            }
        }
        if (*curEnemy).flags.rotateAnm {
            (*curEnemy).primaryVm.rotation.z = (*curEnemy).angle;
        }
        (*curEnemy).primaryVm.pos = (*curEnemy).position + (*curEnemy).primaryVm.offset;
        (*curEnemy).primaryVm.pos.z = 0.494;
        (*g_AnmManager).Draw3D(&mut (*curEnemy).primaryVm);
        for j in ENEMY_ANM_SLOTS / 2..ENEMY_ANM_SLOTS {
            let curEnemyVm = &mut (*curEnemy).vms[j] as *mut AnmVm;
            if IS_VALID_SCRIPT_ID((*curEnemyVm).scriptId as i32) {
                if (*curEnemyVm).autoRotate != crate::AnmManager::AnmAutoRotate_Off {
                    (*curEnemyVm).rotation.z = (*curEnemy).angle;
                }
                (*curEnemyVm).pos = (*curEnemy).position + (*curEnemyVm).offset;
                (*curEnemyVm).pos.z = 0.495;
                (*g_AnmManager).Draw3D(curEnemyVm);
            }
        }
        curEnemy = curEnemy.add(1);
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn EnemyManager_AddedCallback(arg: *mut c_void) -> i32 {
    let enemyManager = arg as *mut EnemyManager;

    if let Some(path) = (*enemyManager).stgEnmAnmFilename {
        if (*g_AnmManager).LoadAnm(ANM_FILE_ENEMY, path, ANM_OFFSET_ENEMY) != ZUN_SUCCESS {
            return ZUN_ERROR;
        }
    }
    if let Some(path) = (*enemyManager).stgEnm2AnmFilename {
        if (*g_AnmManager).LoadAnm(ANM_FILE_ENEMY2, path, ANM_OFFSET_ENEMY) != ZUN_SUCCESS {
            return ZUN_ERROR;
        }
    }

    (*enemyManager).randomItemSpawnIndex = g_Rng.GetRandomU16InRange(ITEM_SPAWNS);
    (*enemyManager).randomItemTableIndex = g_Rng.GetRandomU16InRange(ITEM_TABLES);

    (*enemyManager).spellcard.ticksActive = 0;
    (*enemyManager).timelineInstr = null_mut();

    ZUN_SUCCESS
}

unsafe extern "C" fn EnemyManager_DeletedCallback(arg: *mut c_void) -> i32 {
    (*g_AnmManager).UnloadAnm(ANM_FILE_ENEMY2);
    (*g_AnmManager).UnloadAnm(ANM_FILE_ENEMY);
    ZUN_SUCCESS
}

pub unsafe fn EnemyManager_RegisterChain(
    stgEnm1: Option<&'static str>,
    stgEnm2: Option<&'static str>,
) -> ZunResult {
    let mgr = addr_of_mut!(g_EnemyManager);
    (*mgr).Initialize();
    (*mgr).stgEnmAnmFilename = stgEnm1;
    (*mgr).stgEnm2AnmFilename = stgEnm2;

    let calcChain = addr_of_mut!(g_EnemyManagerCalcChain);
    (*calcChain).SetCallback(Some(EnemyManager_OnUpdate));
    (*calcChain).addedCallback = Some(EnemyManager_AddedCallback);
    (*calcChain).deletedCallback = Some(EnemyManager_DeletedCallback);
    (*calcChain).arg = mgr as *mut c_void;
    if g_FuncChain.AddToCalcChain(calcChain, TH_CHAIN_PRIO_CALC_ENEMYMANAGER) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    let drawChain = addr_of_mut!(g_EnemyDrawChain);
    (*drawChain).SetCallback(Some(EnemyManager_OnDraw));
    (*drawChain).arg = mgr as *mut c_void;
    if g_FuncChain.AddToDrawChain(drawChain, TH_CHAIN_PRIO_DRAW_ENEMYMANAGER) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    ZUN_SUCCESS
}

pub unsafe fn EnemyManager_CutChain() {
    g_FuncChain.Cut(addr_of_mut!(g_EnemyManagerCalcChain));
    g_FuncChain.Cut(addr_of_mut!(g_EnemyDrawChain));
}