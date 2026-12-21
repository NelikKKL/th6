//! Port of `Player.hpp` + `Player.cpp`.
//!
//! Covers player movement, options, shooting, collision/graze, death/respawn
//! and the bomb state machine. Bomb callbacks live in `BombData.rs`, power
//! tables in `BulletData.rs`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;

use crate::AnmIdx::*;
use crate::AnmManager::*;
use crate::BombData::*;
use crate::BulletData::{g_PowerDataMarisaA, g_PowerDataMarisaB, g_PowerDataReimuA, g_PowerDataReimuB};
use crate::BulletManager::{g_BulletManager, BULLET_CLEAR};
use crate::Chain::*;
use crate::EffectManager::*;
use crate::EnemyManager::g_EnemyManager;
use crate::GameManager::{g_GameManager, LEVEL_1, POWER_PER_LEVEL};
use crate::Global::*;
use crate::Gui::g_Gui;
use crate::ItemManager::*;
use crate::ScreenEffect::*;
use crate::SoundPlayer::{g_SoundPlayer, SOUND_GRAZE, SOUND_PICHUN};
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::*;

// ---------------------------------------------------------------------------
// Helpers for ZunTimer members that ZunTimer.rs does not define yet
// (HasTicked/SetCurrent are inline in ZunTimer.hpp).
// ---------------------------------------------------------------------------

pub trait ZunTimerExt {
    fn HasTicked(&self) -> bool;
    fn SetCurrent(&mut self, value: i32);
    fn AsI32(&self) -> i32;
    fn AsF32(&self) -> f32;
}

impl ZunTimerExt for ZunTimer {
    #[inline]
    fn HasTicked(&self) -> bool {
        self.current != self.previous
    }
    #[inline]
    fn SetCurrent(&mut self, value: i32) {
        self.current = value;
        self.subFrame = 0.0;
        self.previous = -999;
    }
    #[inline]
    fn AsI32(&self) -> i32 {
        self.current
    }
    #[inline]
    fn AsF32(&self) -> f32 {
        self.current as f32 + self.subFrame
    }
}

/// `MULTIPLE_OF(val, mult)` macro from Global.hpp.
#[inline]
pub fn MULTIPLE_OF(val: i32, mult: i32) -> bool {
    val % mult == 0
}

/// `FLOAT_NOT_SET_VAL` macro from Global.hpp.
pub const FLOAT_NOT_SET_VAL: f32 = -999.0;

/// `TRACKED_POSITION_SET(pos)` macro from Player.hpp.
#[inline]
pub fn TRACKED_POSITION_SET(pos: f32) -> bool {
    pos > -100.0
}

// ---------------------------------------------------------------------------
// Enums / constants (Player.hpp)
// ---------------------------------------------------------------------------

// enum PlayerDirection
pub const MOVEMENT_NONE: i32 = 0;
pub const MOVEMENT_UP: i32 = 1;
pub const MOVEMENT_DOWN: i32 = 2;
pub const MOVEMENT_LEFT: i32 = 3;
pub const MOVEMENT_RIGHT: i32 = 4;
pub const MOVEMENT_UP_LEFT: i32 = 5;
pub const MOVEMENT_UP_RIGHT: i32 = 6;
pub const MOVEMENT_DOWN_LEFT: i32 = 7;
pub const MOVEMENT_DOWN_RIGHT: i32 = 8;

// enum Character
pub const REIMU: i32 = 0;
pub const MARISA: i32 = 1;

// enum ShotType
pub const SHOT_TYPE_A: i32 = 0;
pub const SHOT_TYPE_B: i32 = 1;

// enum PlayerBulletType
pub const PLAYER_BULLET_DEFAULT: i16 = 0;
pub const PLAYER_BULLET_HOMING: i16 = 1;
pub const PLAYER_BULLET_ACCELERATE: i16 = 2;
pub const PLAYER_LASER: i16 = 3;

// enum PlayerState
pub const PLAYER_STATE_ALIVE: i8 = 0;
pub const PLAYER_STATE_SPAWNING: i8 = 1;
pub const PLAYER_STATE_DEAD: i8 = 2;
pub const PLAYER_STATE_INVULNERABLE: i8 = 3;

// enum OptionState
pub const OPTION_HIDDEN: i8 = 0;
pub const OPTION_UNFOCUSED: i8 = 1;
pub const OPTION_FOCUSING: i8 = 2;
pub const OPTION_FOCUSED: i8 = 3;
pub const OPTION_UNFOCUSING: i8 = 4;

// enum PlayerBulletState
pub const PLAYER_BULLET_STATE_INACTIVE: i16 = 0;
pub const PLAYER_BULLET_STATE_FIRED: i16 = 1;
pub const PLAYER_BULLET_STATE_COLLIDED: i16 = 2;

// enum CollisionResult
pub const COLLISION_NONE: i32 = 0;
pub const COLLISION_HIT: i32 = 1;
pub const COLLISION_GRAZE: i32 = 2;

// enum GrazeResult
pub const GRAZE_FALSE: i32 = 0;
pub const GRAZE_TRUE: i32 = 1;
pub const CANCELED_BY_BOMB: i32 = 2;

pub const MAX_BOMB_PROJECTILES: usize = 8;
pub const VMS_PER_BOMB_PROJECTILE: usize = 4;

pub const REIMU_A_BOMB_PROJECTILES: usize = 8;
pub const REIMU_B_BOMB_PROJECTILES: usize = 4;
pub const MARISA_A_BOMB_PROJECTILES: usize = 8;
pub const MARISA_B_BOMB_PROJECTILES: usize = 4;

// typedef i32 FireBulletResult;
pub type FireBulletResult = i32;
pub const FBR_STOP_SPAWNING: FireBulletResult = -2;
pub const FBR_SPAWN_MORE: FireBulletResult = -1;

pub const SPAWN_FROM_PLAYER: u8 = 0;
#[inline]
pub const fn SPAWN_FROM_OPTION(idx: u8) -> u8 {
    idx + 1
}

// enum PlayerBulletSpawnIndex
pub const BULLET_SPAWN_PLAYER: u8 = 0;
pub const BULLET_SPAWN_OPTIONS: u8 = 1;

/// `OPTION_SPAWN_INDEX(bullet)` macro.
#[inline]
pub fn OPTION_SPAWN_INDEX(spawnPositionIdx: i16) -> usize {
    (spawnPositionIdx - BULLET_SPAWN_OPTIONS as i16) as usize
}

pub const MAX_PLAYER_BULLETS: usize = 80;
pub const MAX_DAMAGE_REGION_COUNT: usize = 32;
pub const MAX_CANCEL_REGION_COUNT: usize = 16;
pub const PLAYER_SHOT_TIMER_COUNT: usize = 2;
pub const MAX_PLAYER_OPTION_COUNT: usize = 2;

pub const FOCUS_DELAY: i32 = 8;
pub const SHOT_TIMER_MAX: i32 = 30;

// ---------------------------------------------------------------------------
// Structs (Player.hpp)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct PlayerRect {
    pub pos: Float2,
    pub size: Float2,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct PlayerBullet {
    pub vm: AnmVm,
    pub position: D3DXVECTOR3,
    pub size: D3DXVECTOR3,
    pub velocity: Float2,
    pub offset: Float2,
    pub speed: f32,
    pub angle: f32,
    pub lifetime: ZunTimer,
    pub damage: i16,
    pub bulletState: i16,
    pub bulletType: i16,
    pub delayTimerIdx: i16,
    pub spawnPositionIdx: i16,
}

pub type BombCallback = Option<unsafe extern "C" fn(player: *mut Player)>;

pub type FireBulletCallback =
    Option<unsafe extern "C" fn(player: *mut Player, bullet: *mut PlayerBullet, entryIdx: i32, fireTimer: i32) -> FireBulletResult>;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BombInfo {
    pub isActive: BOOL,
    pub duration: i32,
    pub timer: ZunTimer,
    pub calc: BombCallback,
    pub draw: BombCallback,
    pub projectileState: [i32; MAX_BOMB_PROJECTILES],
    pub projectileCustom: [f32; MAX_BOMB_PROJECTILES],
    pub projectilePosition: [D3DXVECTOR3; MAX_BOMB_PROJECTILES],
    pub projectileVelocity: [D3DXVECTOR3; MAX_BOMB_PROJECTILES],
    pub vms: [AnmVm; MAX_BOMB_PROJECTILES * VMS_PER_BOMB_PROJECTILE],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct CharacterData {
    pub linearMovementSpeed: f32,
    pub linearMovementSpeedFocus: f32,
    pub diagonalMovementSpeed: f32,
    pub diagonalMovementSpeedFocus: f32,
    pub fireBulletCallback: FireBulletCallback,
    pub fireBulletFocusCallback: FireBulletCallback,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct ShtEntry {
    pub fireRate: i16,
    pub delay: i16,
    pub offset: Float2,
    pub size: Float2,
    pub angle: f32,
    pub speed: f32,
    pub damage: u16,
    pub spawnPositionIdx: u8,
    pub bulletType: u8,
    pub anmScript: i16,
    pub shootSfx: i16,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct PowerData {
    pub numEntries: i32,
    pub nextPowerThreshold: i32,
    pub entries: *mut ShtEntry,
}

impl Default for PowerData {
    fn default() -> Self {
        PowerData {
            numEntries: 0,
            nextPowerThreshold: 0,
            entries: core::ptr::null_mut(),
        }
    }
}

pub struct Player {
    pub vm: AnmVm,
    pub optionVms: [AnmVm; MAX_PLAYER_OPTION_COUNT + 1],
    pub position: D3DXVECTOR3,
    /// `unused_field(D3DXVECTOR3)` in Player.hpp.
    pub unused_position: D3DXVECTOR3,
    pub hitboxTopLeft: D3DXVECTOR3,
    pub hitboxBottomRight: D3DXVECTOR3,
    pub grabItemTopLeft: D3DXVECTOR3,
    pub grabItemBottomRight: D3DXVECTOR3,
    pub hitboxSize: D3DXVECTOR3,
    pub grabItemSize: D3DXVECTOR3,
    pub optionPosition: [D3DXVECTOR3; MAX_PLAYER_OPTION_COUNT],
    pub damageRegionPosition: [D3DXVECTOR3; MAX_DAMAGE_REGION_COUNT],
    pub damageRegionSize: [D3DXVECTOR3; MAX_DAMAGE_REGION_COUNT],
    pub damageRegionDamage: [i32; MAX_DAMAGE_REGION_COUNT],
    pub damageRegionDamageDealt: [i32; MAX_DAMAGE_REGION_COUNT],
    pub cancelRegions: [PlayerRect; MAX_CANCEL_REGION_COUNT],
    pub shotTimer: [ZunTimer; PLAYER_SHOT_TIMER_COUNT],
    pub speedMultiplierDuringBomb: Float2,
    pub respawnTimer: i32,
    pub bulletGracePeriod: i32,
    pub playerState: i8,
    pub unk_9e1: u8,
    pub optionState: i8,
    pub isFocused: i8,
    pub particleTimer: u8,
    pub focusTimer: ZunTimer,
    pub characterData: CharacterData,
    pub playerDirection: i32,
    pub previousSpeed: Float2,
    pub previousFrameInput: i16,
    pub homingPosition: D3DXVECTOR3,
    pub bullets: [PlayerBullet; MAX_PLAYER_BULLETS],
    pub fireBulletTimer: ZunTimer,
    pub stateTimer: ZunTimer,
    pub fireBulletCallback: FireBulletCallback,
    pub fireBulletFocusCallback: FireBulletCallback,
    pub bomb: BombInfo,
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    pub drawEffectsChain: *mut ChainElem,
}

// ---------------------------------------------------------------------------
// Globals
// ---------------------------------------------------------------------------

pub static mut g_BombData: [BombData; 4] = [
    /* ReimuA  */ BombData { calc: Some(BombReimuACalc), draw: Some(BombReimuADraw) },
    /* ReimuB  */ BombData { calc: Some(BombReimuBCalc), draw: Some(BombReimuBDraw) },
    /* MarisaA */ BombData { calc: Some(BombMarisaACalc), draw: Some(BombMarisaADraw) },
    /* MarisaB */ BombData { calc: Some(BombMarisaBCalc), draw: Some(BombMarisaBDraw) },
];

pub static mut g_CharData: [CharacterData; 5] = [
    /* ReimuA  */ CharacterData {
        linearMovementSpeed: 4.0,
        linearMovementSpeedFocus: 2.0,
        diagonalMovementSpeed: 4.0,
        diagonalMovementSpeedFocus: 2.0,
        fireBulletCallback: Some(FireBulletReimuA),
        fireBulletFocusCallback: Some(FireBulletReimuA),
    },
    /* ReimuB  */ CharacterData {
        linearMovementSpeed: 4.0,
        linearMovementSpeedFocus: 2.0,
        diagonalMovementSpeed: 4.0,
        diagonalMovementSpeedFocus: 2.0,
        fireBulletCallback: Some(FireBulletReimuB),
        fireBulletFocusCallback: Some(FireBulletReimuB),
    },
    /* MarisaA */ CharacterData {
        linearMovementSpeed: 5.0,
        linearMovementSpeedFocus: 2.5,
        diagonalMovementSpeed: 5.0,
        diagonalMovementSpeedFocus: 2.5,
        fireBulletCallback: Some(FireBulletMarisaA),
        fireBulletFocusCallback: Some(FireBulletMarisaA),
    },
    /* MarisaB */ CharacterData {
        linearMovementSpeed: 5.0,
        linearMovementSpeedFocus: 2.5,
        diagonalMovementSpeed: 5.0,
        diagonalMovementSpeedFocus: 2.5,
        fireBulletCallback: Some(FireBulletMarisaB),
        fireBulletFocusCallback: Some(FireBulletMarisaB),
    },
    /* Rin???  */ CharacterData {
        linearMovementSpeed: 4.0,
        linearMovementSpeedFocus: 2.0,
        diagonalMovementSpeed: 4.0,
        diagonalMovementSpeedFocus: 2.0,
        fireBulletCallback: None,
        fireBulletFocusCallback: None,
    },
];

pub static mut g_Player: Player = unsafe { core::mem::zeroed() };

// ---------------------------------------------------------------------------
// Bullet firing
// ---------------------------------------------------------------------------

unsafe fn FireSingleBullet(
    player: *mut Player,
    bullet: *mut PlayerBullet,
    entryIdx: i32,
    fireTimer: i32,
    mut powerData: *mut PowerData,
) -> FireBulletResult {
    while (g_GameManager.currentPower as i32) >= (*powerData).nextPowerThreshold {
        powerData = powerData.add(1);
    }

    let shtEntry = &*(*powerData).entries.add(entryIdx as usize);

    let mut shot = false;
    if shtEntry.bulletType as i16 == PLAYER_LASER {
        let delayTimerIdx = shtEntry.delay as usize;
        if (*player).shotTimer[delayTimerIdx].current == 0 {
            (*player).shotTimer[delayTimerIdx].SetCurrent(shtEntry.fireRate as i32);

            (*bullet).delayTimerIdx = delayTimerIdx as i16;
            (*bullet).spawnPositionIdx = shtEntry.spawnPositionIdx as i16;
            (*bullet).offset.x = shtEntry.offset.x;
            (*bullet).offset.y = shtEntry.offset.y;
            shot = true;
        }
    } else if fireTimer % (shtEntry.fireRate as i32) == shtEntry.delay as i32 {
        shot = true;
    }

    if shot {
        // SHOOT_BULLET:
        // let _pad: [i32; 3]; // Unused D3DXVECTOR3? (no-op in original)

        (*g_AnmManager).SetScript(&mut (*bullet).vm, shtEntry.anmScript as i32);
        if shtEntry.spawnPositionIdx == SPAWN_FROM_PLAYER {
            (*bullet).position = (*player).position;
        } else {
            let idx = OPTION_SPAWN_INDEX(shtEntry.spawnPositionIdx as i16);
            (*bullet).position = (*player).optionPosition[idx];
        }
        (*bullet).position.x += shtEntry.offset.x;
        (*bullet).position.y += shtEntry.offset.y;

        (*bullet).position.z = 0.495;

        (*bullet).size.x = shtEntry.size.x;
        (*bullet).size.y = shtEntry.size.y;
        (*bullet).size.z = 1.0;
        (*bullet).angle = shtEntry.angle;
        (*bullet).speed = shtEntry.speed;

        (*bullet).velocity.x = shtEntry.angle.cos() * shtEntry.speed;
        (*bullet).velocity.y = shtEntry.angle.sin() * shtEntry.speed;

        (*bullet).lifetime.SetCurrent(0);

        (*bullet).bulletType = shtEntry.bulletType as i16;
        (*bullet).damage = shtEntry.damage as i16;
        if shtEntry.shootSfx >= 0 {
            g_SoundPlayer.PlaySoundId(shtEntry.shootSfx as i32);
        }

        return if entryIdx >= (*powerData).numEntries - 1 { 1 } else { 0 };
    }

    if entryIdx >= (*powerData).numEntries - 1 {
        FBR_STOP_SPAWNING
    } else {
        FBR_SPAWN_MORE
    }
}

unsafe extern "C" fn FireBulletReimuA(
    player: *mut Player,
    bullet: *mut PlayerBullet,
    entryIdx: i32,
    fireTimer: i32,
) -> FireBulletResult {
    FireSingleBullet(player, bullet, entryIdx, fireTimer, g_PowerDataReimuA.as_mut_ptr())
}

unsafe extern "C" fn FireBulletReimuB(
    player: *mut Player,
    bullet: *mut PlayerBullet,
    entryIdx: i32,
    fireTimer: i32,
) -> FireBulletResult {
    FireSingleBullet(player, bullet, entryIdx, fireTimer, g_PowerDataReimuB.as_mut_ptr())
}

unsafe extern "C" fn FireBulletMarisaA(
    player: *mut Player,
    bullet: *mut PlayerBullet,
    entryIdx: i32,
    fireTimer: i32,
) -> FireBulletResult {
    FireSingleBullet(player, bullet, entryIdx, fireTimer, g_PowerDataMarisaA.as_mut_ptr())
}

unsafe extern "C" fn FireBulletMarisaB(
    player: *mut Player,
    bullet: *mut PlayerBullet,
    entryIdx: i32,
    fireTimer: i32,
) -> FireBulletResult {
    FireSingleBullet(player, bullet, entryIdx, fireTimer, g_PowerDataMarisaB.as_mut_ptr())
}

unsafe fn SpawnBullets(player: *mut Player, fireTimer: i32) {
    let mut entryIdx: i32 = 0;
    let bullets = (*player).bullets.as_mut_ptr();
    let mut i: usize = 0;
    while i < MAX_PLAYER_BULLETS {
        let curBullet = bullets.add(i);
        if (*curBullet).bulletState != PLAYER_BULLET_STATE_INACTIVE {
            i += 1;
            continue;
        }
        // WHILE_LOOP:
        loop {
            let bulletResult: FireBulletResult;
            if (*player).isFocused == 0 {
                let cb = (*player).fireBulletCallback.unwrap();
                bulletResult = cb(player, curBullet, entryIdx, fireTimer);
            } else {
                let cb = (*player).fireBulletFocusCallback.unwrap();
                bulletResult = cb(player, curBullet, entryIdx, fireTimer);
            }
            // Checks if a bullet was shot
            if bulletResult >= 0 {
                (*curBullet).vm.pos.x = (*curBullet).position.x;
                (*curBullet).vm.pos.y = (*curBullet).position.y;
                (*curBullet).vm.pos.z = 0.495;
                (*curBullet).bulletState = PLAYER_BULLET_STATE_FIRED;
            }
            if bulletResult == FBR_STOP_SPAWNING {
                return;
            }
            // Checks if the final bullet was shot
            if bulletResult > 0 {
                return;
            }
            entryIdx += 1;
            if bulletResult == FBR_SPAWN_MORE {
                continue;
            }
            break;
        }
        i += 1;
    }
}

unsafe fn UpdatePlayerBullets(player: *mut Player) {
    for i in 0..PLAYER_SHOT_TIMER_COUNT {
        if (*player).shotTimer[i].current != 0 {
            (*player).shotTimer[i].Decrement(1);
        }
    }
    let bullets = (*player).bullets.as_mut_ptr();
    for i in 0..MAX_PLAYER_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).bulletState == PLAYER_BULLET_STATE_INACTIVE {
            continue;
        }

        match (*bullet).bulletType {
            PLAYER_BULLET_HOMING => {
                if (*bullet).bulletState == PLAYER_BULLET_STATE_FIRED {
                    if TRACKED_POSITION_SET((*player).homingPosition.x)
                        && (*bullet).lifetime.current < 40
                        && (*bullet).lifetime.HasTicked()
                    {
                        let mut vectorX = (*player).homingPosition.x - (*bullet).position.x;
                        let mut vectorY = (*player).homingPosition.y - (*bullet).position.y;

                        let mut vecLength = (ZUN_SQUARE(vectorX) + ZUN_SQUARE(vectorY)).sqrt()
                            / ((*bullet).speed / 4.0);
                        if vecLength < 1.0 {
                            vecLength = 1.0;
                        }

                        vectorX = vectorX / vecLength + (*bullet).velocity.x;
                        vectorY = vectorY / vecLength + (*bullet).velocity.y;

                        vecLength = (ZUN_SQUARE(vectorX) + ZUN_SQUARE(vectorY)).sqrt();

                        (*bullet).speed = ZUN_MIN(vecLength, 10.0);

                        if (*bullet).speed < 1.0 {
                            (*bullet).speed = 1.0;
                        }

                        (*bullet).velocity.x = vectorX * (*bullet).speed / vecLength;
                        (*bullet).velocity.y = vectorY * (*bullet).speed / vecLength;
                    } else {
                        if (*bullet).speed < 10.0 {
                            (*bullet).speed += 1.0 / 3.0;
                            let vectorX = (*bullet).velocity.x;
                            let vectorY = (*bullet).velocity.y;
                            let vecLength =
                                (ZUN_SQUARE(vectorX) + ZUN_SQUARE(vectorY)).sqrt();
                            (*bullet).velocity.x = vectorX * (*bullet).speed / vecLength;
                            (*bullet).velocity.y = vectorY * (*bullet).speed / vecLength;
                        }
                    }
                }
            }

            PLAYER_BULLET_ACCELERATE => {
                if (*bullet).bulletState == PLAYER_BULLET_STATE_FIRED {
                    (*bullet).velocity.y -= 0.3;
                }
            }

            PLAYER_LASER => {
                let delayTimerIdx = (*bullet).delayTimerIdx as usize;
                if (*player).shotTimer[delayTimerIdx] == 70 {
                    (*bullet).vm.pendingInterrupt = 1;
                } else if (*player).shotTimer[delayTimerIdx] == 1 {
                    (*bullet).vm.pendingInterrupt = 1;
                }

                (*bullet).position =
                    (*player).optionPosition[OPTION_SPAWN_INDEX((*bullet).spawnPositionIdx)];

                (*bullet).position.x += (*bullet).offset.x;
                (*bullet).position.y /= 2.0;
                (*bullet).position.z = 0.44;

                (*bullet).vm.scaleY = (*bullet).position.y * 2.0 / 14.0;

                (*bullet).size.y = (*bullet).position.y * 2.0;
            }

            _ => {}
        }

        (*bullet).position.x += (*bullet).velocity.x * g_Supervisor.gameSpeed;
        (*bullet).vm.pos.x = (*bullet).position.x;
        (*bullet).position.y += (*bullet).velocity.y * g_Supervisor.gameSpeed;
        (*bullet).vm.pos.y = (*bullet).position.y;
        (*bullet).vm.pos.z = (*bullet).position.z;

        if (*bullet).bulletType != PLAYER_LASER
            && g_GameManager.IsInBounds(
                (*bullet).position.x,
                (*bullet).position.y,
                (*(*bullet).vm.sprite).width,
                (*(*bullet).vm.sprite).height,
            ) == 0
        {
            (*bullet).bulletState = PLAYER_BULLET_STATE_INACTIVE;
        }

        if (*g_AnmManager).RunAnm(&mut (*bullet).vm) != SCRIPT_RUNNING {
            (*bullet).bulletState = PLAYER_BULLET_STATE_INACTIVE;
        }
        (*bullet).lifetime.Tick();
    }
}

unsafe fn DrawBullets(player: *mut Player) {
    let bullets = (*player).bullets.as_mut_ptr();
    for i in 0..MAX_PLAYER_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).bulletState != PLAYER_BULLET_STATE_FIRED {
            continue;
        }
        if (*bullet).vm.autoRotate != AnmAutoRotate_Off {
            (*bullet).vm.rotation.z =
                RADIANS(90.0) - ReduceAngleAdd((*bullet).angle, RADIANS(180.0));
        }
        (*g_AnmManager).Draw3D(&mut (*bullet).vm);
    }
}

unsafe fn DrawBulletExplosions(player: *mut Player) {
    let bullets = (*player).bullets.as_mut_ptr();
    for i in 0..MAX_PLAYER_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).bulletState != PLAYER_BULLET_STATE_COLLIDED {
            continue;
        }
        if (*bullet).vm.autoRotate != AnmAutoRotate_Off {
            (*bullet).vm.rotation.z =
                RADIANS(90.0) - ReduceAngleAdd((*bullet).angle, RADIANS(180.0));
        }
        (*bullet).vm.pos.z = 0.4;
        (*g_AnmManager).Draw3D(&mut (*bullet).vm);
    }
}

unsafe fn UpdateFireBulletsTimer(player: *mut Player) -> ZunResult {
    if (*player).fireBulletTimer.current < 0 {
        return ZUN_SUCCESS;
    }

    if (*player).fireBulletTimer.HasTicked()
        && (g_Player.bomb.isActive == 0
            || (g_GameManager.character as i32) != MARISA
            || (g_GameManager.shotType as i32) != SHOT_TYPE_B)
    {
        SpawnBullets(player, (*player).fireBulletTimer.current);
    }

    (*player).fireBulletTimer.Tick();

    if (*player).fireBulletTimer.current >= SHOT_TIMER_MAX
        || (*player).playerState == PLAYER_STATE_DEAD
        || (*player).playerState == PLAYER_STATE_SPAWNING
    {
        (*player).fireBulletTimer.SetCurrent(-1);
    }
    ZUN_SUCCESS
}

unsafe fn StartFireBulletTimer(player: *mut Player) {
    if (*player).fireBulletTimer.current < 0 {
        (*player).fireBulletTimer.SetCurrent(0);
    }
}

// ---------------------------------------------------------------------------
// Player methods
// ---------------------------------------------------------------------------

impl Player {
    pub unsafe fn CalcDamageToEnemy(
        &mut self,
        enemyPosition: *mut D3DXVECTOR3,
        enemySize: *mut D3DXVECTOR3,
        hitByBomb: *mut BOOL,
    ) -> i32 {
        let mut bulletTopLeft = D3DXVECTOR3::zero();
        let mut damage: i32 = 0;
        let mut enemyTopLeft = D3DXVECTOR3::zero();
        let mut bulletBottomRight = D3DXVECTOR3::zero();
        let mut enemyBottomRight = D3DXVECTOR3::zero();

        SetVecCorners(&mut enemyTopLeft, &mut enemyBottomRight, &*enemyPosition, &*enemySize);
        let bullets = self.bullets.as_mut_ptr();
        if !hitByBomb.is_null() {
            *hitByBomb = FALSE;
        }
        for i in 0..MAX_PLAYER_BULLETS {
            let bullet = bullets.add(i);
            if (*bullet).bulletState == PLAYER_BULLET_STATE_INACTIVE
                || ((*bullet).bulletState != PLAYER_BULLET_STATE_FIRED
                    && (*bullet).bulletType != PLAYER_BULLET_ACCELERATE)
            {
                continue;
            }

            SetVecCorners(
                &mut bulletTopLeft,
                &mut bulletBottomRight,
                &(*bullet).position,
                &(*bullet).size,
            );

            // Bullet is hitting the enemy
            if bulletTopLeft.y > enemyBottomRight.y
                || bulletTopLeft.x > enemyBottomRight.x
                || bulletBottomRight.y < enemyTopLeft.y
                || bulletBottomRight.x < enemyTopLeft.x
            {
                continue;
            }

            if self.bomb.isActive == 0 {
                damage += (*bullet).damage as i32;
            } else {
                // Bullets do less damage during bombs
                damage += if (*bullet).damage as i32 / 3 != 0 {
                    (*bullet).damage as i32 / 3
                } else {
                    1
                };
            }

            if (*bullet).bulletType == PLAYER_BULLET_ACCELERATE {
                (*bullet).damage = ((*bullet).damage as i32 / 4) as i16;
                if (*bullet).damage == 0 {
                    (*bullet).damage = 1;
                }
                let scriptId = (*bullet).vm.scriptId as i32;
                if scriptId == ANM_SCRIPT_MARISA_MISSILE_TINY {
                    (*bullet).size.x = 32.0;
                    (*bullet).size.y = 32.0;
                } else if scriptId == ANM_SCRIPT_MARISA_MISSILE_SMALL {
                    (*bullet).size.x = 42.0;
                    (*bullet).size.y = 42.0;
                } else if scriptId == ANM_SCRIPT_MARISA_MISSILE_MEDIUM {
                    (*bullet).size.x = 48.0;
                    (*bullet).size.y = 48.0;
                } else if scriptId == ANM_SCRIPT_MARISA_MISSILE_LARGE {
                    (*bullet).size.x = 48.0;
                    (*bullet).size.y = 48.0;
                }
                if MULTIPLE_OF((*bullet).lifetime.current, 6) {
                    g_EffectManager.SpawnParticles(
                        PARTICLE_SPARK_RED,
                        &mut (*bullet).position,
                        1,
                        COLOR_WHITE,
                    );
                }
            }

            if (*bullet).bulletType != PLAYER_LASER {
                if (*bullet).bulletState == PLAYER_BULLET_STATE_FIRED {
                    // Hit effects for each bullet are just a
                    // constant offset from the script of the bullet.
                    (*g_AnmManager).SetScript(
                        &mut (*bullet).vm,
                        (*bullet).vm.scriptId as i32 + ANM_SCRIPT_PLAYER_BULLET_HIT_OFFSET,
                    );
                    g_EffectManager.SpawnParticles(
                        PARTICLE_SPARK_RED,
                        &mut (*bullet).position,
                        1,
                        COLOR_WHITE,
                    );
                    (*bullet).position.z = 0.1;
                }
                (*bullet).bulletState = PLAYER_BULLET_STATE_COLLIDED;
                (*bullet).velocity.x /= 8.0;
                (*bullet).velocity.y /= 8.0;
            } else {
                self.particleTimer = self.particleTimer.wrapping_add(1);
                if MULTIPLE_OF(self.particleTimer as i32, 8) {
                    bulletTopLeft = *enemyPosition;
                    bulletTopLeft.x = (*bullet).position.x;

                    g_EffectManager.SpawnParticles(
                        PARTICLE_SPARK_RED,
                        &mut bulletTopLeft,
                        1,
                        COLOR_WHITE,
                    );
                }
            }
        }
        for i in 0..MAX_DAMAGE_REGION_COUNT {
            if self.damageRegionSize[i].x <= 0.0 {
                continue;
            }

            bulletTopLeft = self.damageRegionPosition[i] - self.damageRegionSize[i] / 2.0;
            bulletBottomRight = self.damageRegionPosition[i] + self.damageRegionSize[i] / 2.0;
            if bulletTopLeft.x > enemyBottomRight.x
                || bulletBottomRight.x < enemyTopLeft.x
                || bulletTopLeft.y > enemyBottomRight.y
                || bulletBottomRight.y < enemyTopLeft.y
            {
                continue;
            }
            damage += self.damageRegionDamage[i];
            self.damageRegionDamageDealt[i] += self.damageRegionDamage[i];
            self.particleTimer = self.particleTimer.wrapping_add(1);
            if MULTIPLE_OF(self.particleTimer as i32, 4) {
                g_EffectManager.SpawnParticles(
                    PARTICLE_BOMB_FLASH,
                    &mut *enemyPosition,
                    1,
                    COLOR_WHITE,
                );
            }
            if self.bomb.isActive != 0 && !hitByBomb.is_null() {
                *hitByBomb = TRUE;
            }
        }
        damage
    }

    pub unsafe fn CheckCollision(
        &mut self,
        position: *mut D3DXVECTOR3,
        size: *mut D3DXVECTOR3,
    ) -> i32 {
        let mut bulletTopLeft = D3DXVECTOR3::zero();
        let mut bulletBottomRight = D3DXVECTOR3::zero();
        let mut cancelRegionTopLeft = D3DXVECTOR3::zero();
        let mut cancelRegionBottomRight = D3DXVECTOR3::zero();

        bulletTopLeft.x = (*position).x - (*size).x / 2.0;
        bulletTopLeft.y = (*position).y - (*size).y / 2.0;
        bulletBottomRight.x = (*position).x + (*size).x / 2.0;
        bulletBottomRight.y = (*position).y + (*size).y / 2.0;

        for i in 0..MAX_CANCEL_REGION_COUNT {
            let curCancelRegion = &self.cancelRegions[i];
            if curCancelRegion.size.x == 0.0 {
                continue;
            }
            cancelRegionTopLeft.x = curCancelRegion.pos.x - curCancelRegion.size.x / 2.0;
            cancelRegionTopLeft.y = curCancelRegion.pos.y - curCancelRegion.size.y / 2.0;
            cancelRegionBottomRight.x = curCancelRegion.pos.x + curCancelRegion.size.x / 2.0;
            cancelRegionBottomRight.y = curCancelRegion.pos.y + curCancelRegion.size.y / 2.0;
            if !(cancelRegionTopLeft.x > bulletBottomRight.x
                || cancelRegionBottomRight.x < bulletTopLeft.x
                || cancelRegionTopLeft.y > bulletBottomRight.y
                || cancelRegionBottomRight.y < bulletTopLeft.y)
            {
                return COLLISION_GRAZE;
            }
        }
        if self.hitboxTopLeft.x > bulletBottomRight.x
            || self.hitboxTopLeft.y > bulletBottomRight.y
            || self.hitboxBottomRight.x < bulletTopLeft.x
            || self.hitboxBottomRight.y < bulletTopLeft.y
        {
            return COLLISION_NONE;
        } else if self.playerState != PLAYER_STATE_ALIVE {
            return COLLISION_HIT;
        } else {
            self.Die();
            return COLLISION_HIT;
        }
    }

    pub unsafe fn CheckGraze(
        &mut self,
        position: *mut D3DXVECTOR3,
        size: *mut D3DXVECTOR3,
    ) -> i32 {
        let mut bulletTopLeft = D3DXVECTOR3::zero();
        let mut bulletBottomRight = D3DXVECTOR3::zero();
        let mut cancelRegionTopLeft = D3DXVECTOR3::zero();
        let mut cancelRegionBottomRight = D3DXVECTOR3::zero();

        bulletTopLeft.x = (*position).x - (*size).x / 2.0 - 20.0;
        bulletTopLeft.y = (*position).y - (*size).y / 2.0 - 20.0;
        bulletBottomRight.x = (*position).x + (*size).x / 2.0 + 20.0;
        bulletBottomRight.y = (*position).y + (*size).y / 2.0 + 20.0;

        for i in 0..MAX_CANCEL_REGION_COUNT {
            let curCancelRegion = &self.cancelRegions[i];
            if curCancelRegion.size.x == 0.0 {
                continue;
            }

            cancelRegionTopLeft.x = curCancelRegion.pos.x - curCancelRegion.size.x / 2.0;
            cancelRegionTopLeft.y = curCancelRegion.pos.y - curCancelRegion.size.y / 2.0;
            cancelRegionBottomRight.x = curCancelRegion.size.x / 2.0 + curCancelRegion.pos.x;
            cancelRegionBottomRight.y = curCancelRegion.size.y / 2.0 + curCancelRegion.pos.y;

            // Bomb clips bullet's hitbox, destroys bullet upon return
            if !(cancelRegionTopLeft.x > bulletBottomRight.x
                || cancelRegionBottomRight.x < bulletTopLeft.x
                || cancelRegionTopLeft.y > bulletBottomRight.y
                || cancelRegionBottomRight.y < bulletTopLeft.y)
            {
                return CANCELED_BY_BOMB;
            }
        }

        if self.playerState == PLAYER_STATE_DEAD || self.playerState == PLAYER_STATE_SPAWNING {
            return GRAZE_FALSE;
        }
        if self.hitboxTopLeft.x > bulletBottomRight.x
            || self.hitboxBottomRight.x < bulletTopLeft.x
            || self.hitboxTopLeft.y > bulletBottomRight.y
            || self.hitboxBottomRight.y < bulletTopLeft.y
        {
            return GRAZE_FALSE;
        }

        // Bullet clips player's graze hitbox, add score and check for death upon return
        self.ScoreGraze(position);
        GRAZE_TRUE
    }

    pub unsafe fn CalcItemBoxCollision(
        &mut self,
        itemPosition: *mut D3DXVECTOR3,
        itemSize: *mut D3DXVECTOR3,
    ) -> BOOL {
        if self.playerState != PLAYER_STATE_ALIVE
            && self.playerState != PLAYER_STATE_INVULNERABLE
        {
            return FALSE;
        }

        let itemTopLeft = *itemPosition - *itemSize / 2.0;
        let itemBottomRight = *itemPosition + *itemSize / 2.0;

        if self.grabItemTopLeft.x > itemBottomRight.x
            || self.grabItemBottomRight.x < itemTopLeft.x
            || self.grabItemTopLeft.y > itemBottomRight.y
            || self.grabItemBottomRight.y < itemTopLeft.y
        {
            FALSE
        } else {
            TRUE
        }
    }

    pub unsafe fn CalcLaserHitbox(
        &mut self,
        laserCenter: *mut D3DXVECTOR3,
        laserSize: *mut D3DXVECTOR3,
        laserPosition: *mut D3DXVECTOR3,
        angle: f32,
        canGraze: BOOL,
    ) -> i32 {
        let mut laserTopLeft = self.position - *laserPosition;
        let mut laserBottomRight = D3DXVECTOR3::zero();
        RotatePoint(&mut laserBottomRight, &laserTopLeft, angle);
        laserBottomRight.z = 0.0;
        laserTopLeft = laserBottomRight + *laserPosition;
        let playerRelativeTopLeft = laserTopLeft - self.hitboxSize;
        let playerRelativeBottomRight = laserTopLeft + self.hitboxSize;

        laserTopLeft = *laserCenter - *laserSize / 2.0;
        laserBottomRight = *laserCenter + *laserSize / 2.0;

        let laserHit = !(playerRelativeTopLeft.x > laserBottomRight.x
            || playerRelativeBottomRight.x < laserTopLeft.x
            || playerRelativeTopLeft.y > laserBottomRight.y
            || playerRelativeBottomRight.y < laserTopLeft.y);
        if laserHit {
            // LASER_COLLISION:
            if self.playerState != PLAYER_STATE_ALIVE {
                return COLLISION_NONE;
            }

            self.Die();
            return COLLISION_HIT;
        }
        if canGraze == 0 {
            return COLLISION_NONE;
        }

        laserTopLeft.x -= 48.0;
        laserTopLeft.y -= 48.0;
        laserBottomRight.x += 48.0;
        laserBottomRight.y += 48.0;

        if playerRelativeTopLeft.x > laserBottomRight.x
            || playerRelativeBottomRight.x < laserTopLeft.x
            || playerRelativeTopLeft.y > laserBottomRight.y
            || playerRelativeBottomRight.y < laserTopLeft.y
        {
            return COLLISION_NONE;
        }
        if self.playerState == PLAYER_STATE_DEAD || self.playerState == PLAYER_STATE_SPAWNING {
            return COLLISION_NONE;
        }

        let mut grazePos = self.position;
        self.ScoreGraze(&mut grazePos);
        COLLISION_GRAZE
    }

    pub unsafe fn ScoreGraze(&mut self, grazedPosition: *mut D3DXVECTOR3) {
        // Until 1.02b graze also counts while a bomb is active.
        // BUILT_SINCE(102b): 1.02h takes this path.
        if g_Player.bomb.isActive == 0 {
            if g_GameManager.grazeInStage < 9999 {
                g_GameManager.grazeInStage += 1;
            }
            if g_GameManager.grazeInTotal < 999999 {
                g_GameManager.grazeInTotal += 1;
            }
        }

        let mut particlePosition = (self.position + *grazedPosition) / 2.0;
        g_EffectManager.SpawnParticles(
            PARTICLE_SPARK_SMALL,
            &mut particlePosition,
            1,
            COLOR_WHITE,
        );
        g_GameManager.AddScore(500);
        g_GameManager.IncreaseSubrank(6);
        g_Gui.redrawFrames.grazeCounter = 2;
        g_SoundPlayer.PlaySoundId(SOUND_GRAZE);
    }

    pub unsafe fn Die(&mut self) {
        g_EnemyManager.spellcard.isCapturing = FALSE;
        g_EffectManager.SpawnParticles(PARTICLE_FLASH, &mut self.position, 1, COLOR_NEONBLUE);
        g_EffectManager.SpawnParticles(PARTICLE_SPARK_GREEN, &mut self.position, 16, COLOR_WHITE);
        self.playerState = PLAYER_STATE_DEAD;
        self.stateTimer.SetCurrent(0);
        g_SoundPlayer.PlaySoundId(SOUND_PICHUN);
        g_GameManager.deaths += 1;
        for i in 0..PLAYER_SHOT_TIMER_COUNT {
            self.shotTimer[i].SetCurrent(2);
        }
    }

    pub unsafe fn AngleFromPlayer(&mut self, pos: *mut D3DXVECTOR3) -> f32 {
        // NOTE: This is *not* a Float2
        let relX = (*pos).x - self.position.x;
        let relY = (*pos).y - self.position.y;
        if relY == 0.0 && relX == 0.0 {
            return RADIANS(90.0);
        }
        relY.atan2(relX)
    }

    pub unsafe fn AngleToPlayer(&mut self, pos: *mut D3DXVECTOR3) -> f32 {
        // NOTE: This is *not* a Float2
        let relX = self.position.x - (*pos).x;
        let relY = self.position.y - (*pos).y;
        if relY == 0.0 && relX == 0.0 {
            // Shoot down. An angle of 0 means to the right, and the angle goes
            // clockwise.
            return RADIANS(90.0);
        }
        relY.atan2(relX)
    }

    pub unsafe fn HandlePlayerInputs(&mut self) -> ZunResult {
        let mut optionOffsetX: f32 = 0.0;
        let mut optionOffsetY: f32 = 0.0;

        let mut speedX: f32 = 0.0;
        let mut speedY: f32 = 0.0;

        self.playerDirection = MOVEMENT_NONE;
        if IS_PRESSED(TH_BUTTON_UP) {
            self.playerDirection = MOVEMENT_UP;
            if IS_PRESSED(TH_BUTTON_LEFT) {
                self.playerDirection = MOVEMENT_UP_LEFT;
            }
            if IS_PRESSED(TH_BUTTON_RIGHT) {
                self.playerDirection = MOVEMENT_UP_RIGHT;
            }
        } else if IS_PRESSED(TH_BUTTON_DOWN) {
            self.playerDirection = MOVEMENT_DOWN;
            if IS_PRESSED(TH_BUTTON_LEFT) {
                self.playerDirection = MOVEMENT_DOWN_LEFT;
            }
            if IS_PRESSED(TH_BUTTON_RIGHT) {
                self.playerDirection = MOVEMENT_DOWN_RIGHT;
            }
        } else {
            if IS_PRESSED(TH_BUTTON_LEFT) {
                self.playerDirection = MOVEMENT_LEFT;
            }
            if IS_PRESSED(TH_BUTTON_RIGHT) {
                self.playerDirection = MOVEMENT_RIGHT;
            }
        }
        if IS_PRESSED(TH_BUTTON_FOCUS) {
            self.isFocused = 1;
        } else {
            self.isFocused = 0;
        }

        match self.playerDirection {
            MOVEMENT_RIGHT => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedX = self.characterData.linearMovementSpeedFocus;
                } else {
                    speedX = self.characterData.linearMovementSpeed;
                }
            }
            MOVEMENT_LEFT => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedX = -self.characterData.linearMovementSpeedFocus;
                } else {
                    speedX = -self.characterData.linearMovementSpeed;
                }
            }
            MOVEMENT_UP => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedY = -self.characterData.linearMovementSpeedFocus;
                } else {
                    speedY = -self.characterData.linearMovementSpeed;
                }
            }
            MOVEMENT_DOWN => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedY = self.characterData.linearMovementSpeedFocus;
                } else {
                    speedY = self.characterData.linearMovementSpeed;
                }
            }
            MOVEMENT_UP_LEFT => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedX = -self.characterData.diagonalMovementSpeedFocus;
                } else {
                    speedX = -self.characterData.diagonalMovementSpeed;
                }
                speedY = speedX;
            }
            MOVEMENT_DOWN_LEFT => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedX = -self.characterData.diagonalMovementSpeedFocus;
                } else {
                    speedX = -self.characterData.diagonalMovementSpeed;
                }
                speedY = -speedX;
            }
            MOVEMENT_UP_RIGHT => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedX = self.characterData.diagonalMovementSpeedFocus;
                } else {
                    speedX = self.characterData.diagonalMovementSpeed;
                }
                speedY = -speedX;
            }
            MOVEMENT_DOWN_RIGHT => {
                if IS_PRESSED(TH_BUTTON_FOCUS) {
                    speedX = self.characterData.diagonalMovementSpeedFocus;
                } else {
                    speedX = self.characterData.diagonalMovementSpeed;
                }
                speedY = speedX;
            }
            _ => {}
        }

        if speedX < 0.0 && self.previousSpeed.x >= 0.0 {
            (*g_AnmManager).SetScript(&mut self.vm, ANM_SCRIPT_PLAYER_MOVING_LEFT);
        } else if speedX == 0.0 && self.previousSpeed.x < 0.0 {
            (*g_AnmManager).SetScript(&mut self.vm, ANM_SCRIPT_PLAYER_STOPPING_LEFT);
        }

        if speedX > 0.0 && self.previousSpeed.x <= 0.0 {
            (*g_AnmManager).SetScript(&mut self.vm, ANM_SCRIPT_PLAYER_MOVING_RIGHT);
        } else if speedX == 0.0 && self.previousSpeed.x > 0.0 {
            (*g_AnmManager).SetScript(&mut self.vm, ANM_SCRIPT_PLAYER_STOPPING_RIGHT);
        }

        self.previousSpeed.x = speedX;
        self.previousSpeed.y = speedY;

        self.position.x += speedX * self.speedMultiplierDuringBomb.x * g_Supervisor.gameSpeed;
        self.position.y += speedY * self.speedMultiplierDuringBomb.y * g_Supervisor.gameSpeed;

        if self.position.x < g_GameManager.playerMovementAreaTopLeftPos.x {
            self.position.x = g_GameManager.playerMovementAreaTopLeftPos.x;
        } else if self.position.x
            > g_GameManager.playerMovementAreaTopLeftPos.x
                + g_GameManager.playerMovementAreaSize.x
        {
            self.position.x =
                g_GameManager.playerMovementAreaTopLeftPos.x + g_GameManager.playerMovementAreaSize.x;
        }

        if self.position.y < g_GameManager.playerMovementAreaTopLeftPos.y {
            self.position.y = g_GameManager.playerMovementAreaTopLeftPos.y;
        } else if self.position.y
            > g_GameManager.playerMovementAreaTopLeftPos.y
                + g_GameManager.playerMovementAreaSize.y
        {
            self.position.y =
                g_GameManager.playerMovementAreaTopLeftPos.y + g_GameManager.playerMovementAreaSize.y;
        }

        self.hitboxTopLeft = self.position - self.hitboxSize;

        self.hitboxBottomRight = self.position + self.hitboxSize;

        self.grabItemTopLeft = self.position - self.grabItemSize;

        self.grabItemBottomRight = self.position + self.grabItemSize;

        self.optionPosition[0] = self.position;
        self.optionPosition[1] = self.position;

        optionOffsetX = 0.0;
        optionOffsetY = 0.0;

        if (g_GameManager.currentPower as i32) < LEVEL_1 {
            self.optionState = OPTION_HIDDEN;
        } else if self.optionState == OPTION_HIDDEN {
            self.optionState = OPTION_UNFOCUSED;
        }

        // C++ switch with fallthrough/goto; ported as a small state machine.
        let mut optionState = self.optionState;
        let mut intermediateFloat: f32 = 0.0;
        loop {
            match optionState {
                OPTION_HIDDEN => {
                    self.focusTimer.SetCurrent(0);
                }

                OPTION_UNFOCUSED => {
                    optionOffsetX = 24.0;
                    self.focusTimer.SetCurrent(0);
                    if self.isFocused != 0 {
                        optionState = OPTION_FOCUSING;
                        continue; // fallthrough
                    }
                }

                OPTION_FOCUSING => {
                    self.focusTimer.Tick();

                    intermediateFloat = self.focusTimer.AsF32() / FOCUS_DELAY as f32;
                    optionOffsetY = (1.0 - intermediateFloat) * 32.0 + -32.0;
                    intermediateFloat *= intermediateFloat;
                    optionOffsetX = -16.0 * intermediateFloat + 24.0;

                    if self.focusTimer >= FOCUS_DELAY {
                        optionState = OPTION_FOCUSED;
                    }
                    if self.isFocused == 0 {
                        optionState = OPTION_UNFOCUSING;
                        self.focusTimer
                            .SetCurrent(FOCUS_DELAY - self.focusTimer.current);

                        continue; // goto CASE_OPTION_UNFOCUSING
                    }
                }

                OPTION_FOCUSED => {
                    optionOffsetX = 8.0;
                    optionOffsetY = -32.0;
                    self.focusTimer.SetCurrent(0);
                    if self.isFocused == 0 {
                        optionState = OPTION_UNFOCUSING;
                        continue; // fallthrough
                    }
                }

                OPTION_UNFOCUSING => {
                    self.focusTimer.Tick();

                    intermediateFloat = self.focusTimer.AsF32() / FOCUS_DELAY as f32;
                    optionOffsetY = (32.0 * intermediateFloat) + -32.0;
                    intermediateFloat *= intermediateFloat;
                    intermediateFloat = 1.0 - intermediateFloat;
                    optionOffsetX = -16.0 * intermediateFloat + 24.0;
                    if self.focusTimer >= FOCUS_DELAY {
                        optionState = OPTION_UNFOCUSED;
                    }
                    if self.isFocused != 0 {
                        optionState = OPTION_FOCUSING;
                        self.focusTimer
                            .SetCurrent(FOCUS_DELAY - self.focusTimer.current);

                        continue; // goto CASE_OPTION_FOCUSING
                    }
                }

                _ => {}
            }
            break;
        }
        self.optionState = optionState;

        self.optionPosition[0].x -= optionOffsetX;
        self.optionPosition[1].x += optionOffsetX;
        self.optionPosition[0].y += optionOffsetY;
        self.optionPosition[1].y += optionOffsetY;

        if IS_PRESSED(TH_BUTTON_SHOOT) && g_Gui.IsMsgActive() == 0 {
            StartFireBulletTimer(self);
        }
        self.previousFrameInput = g_CurFrameInput as i16;
        ZUN_SUCCESS
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

unsafe extern "C" fn Player_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let player = arg as *mut Player;

    if g_GameManager.isTimeStopped != 0 {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    for i in 0..MAX_DAMAGE_REGION_COUNT {
        (*player).damageRegionSize[i].x = 0.0;
    }
    for i in 0..MAX_CANCEL_REGION_COUNT {
        (*player).cancelRegions[i].size.x = 0.0;
    }
    if (*player).bomb.isActive != 0 {
        if let Some(calc) = (*player).bomb.calc {
            calc(player);
        }
    } else if g_Gui.IsMsgActive() == 0
        && (*player).respawnTimer != 0
        && g_GameManager.bombsRemaining > 0
        && WAS_PRESSED(TH_BUTTON_BOMB)
        && (*player).bomb.calc.is_some()
    {
        g_GameManager.bombsUsed += 1;
        g_GameManager.bombsRemaining -= 1;
        g_Gui.redrawFrames.bombIcons = 2;
        (*player).bomb.isActive = TRUE;
        (*player).bomb.timer.SetCurrent(0);
        (*player).bomb.duration = 999;
        if let Some(calc) = (*player).bomb.calc {
            calc(player);
        }
        g_EnemyManager.spellcard.isCapturing = FALSE;
        g_GameManager.DecreaseSubrank(200);
        g_EnemyManager.spellcard.usedBombTick = g_EnemyManager.spellcard.ticksActive;
    }

    let was_dead = (*player).playerState == PLAYER_STATE_DEAD;
    let mut goto_spawning = false;

    if (*player).playerState == PLAYER_STATE_DEAD {
        if (*player).respawnTimer != 0 {
            (*player).respawnTimer -= 1;
            if (*player).respawnTimer == 0 {
                g_GameManager.fullPowerScoreIdx = 0;
                if g_GameManager.livesRemaining > 0 {
                    g_ItemManager.SpawnItem(
                        &mut (*player).position,
                        ITEM_POWER_BIG,
                        ITEM_STATE_SPAWNED_BY_PLAYER_DEATH,
                    );
                    for _ in 0..5 {
                        g_ItemManager.SpawnItem(
                            &mut (*player).position,
                            ITEM_POWER_SMALL,
                            ITEM_STATE_SPAWNED_BY_PLAYER_DEATH,
                        );
                    }
                    if (g_GameManager.currentPower as i32) <= POWER_PER_LEVEL {
                        g_GameManager.currentPower = 0;
                    } else {
                        g_GameManager.currentPower -= POWER_PER_LEVEL as u16;
                    }
                    g_Gui.redrawFrames.powerGauge = 2;
                } else {
                    for _ in 0..5 {
                        g_ItemManager.SpawnItem(
                            &mut (*player).position,
                            ITEM_FULL_POWER,
                            ITEM_STATE_SPAWNED_BY_PLAYER_DEATH,
                        );
                    }
                    g_GameManager.currentPower = 0;
                    g_Gui.redrawFrames.powerGauge = 2;
                    // Disable earning lives from score if a continue is used
                    g_GameManager.livesEarned = -1;
                }
                g_GameManager.DecreaseSubrank(1600);
            }
        } else {
            let scaleFactor = (*player).stateTimer.AsF32() / 30.0;
            (*player).vm.scaleY = 3.0 * scaleFactor + 1.0;
            (*player).vm.scaleX = 1.0 - 1.0 * scaleFactor;
            (*player).vm.color = COLOR_SET_ALPHA(
                COLOR_WHITE,
                RAMP_DOWN(255.0, (*player).stateTimer.AsF32(), 30.0) as u32,
            );
            (*player).vm.flags.blendMode = AnmBlendMode_Additive as u32;
            (*player).previousSpeed.x = 0.0;
            (*player).previousSpeed.y = 0.0;
            if (*player).stateTimer.current >= 30 {
                (*player).playerState = PLAYER_STATE_SPAWNING;
                (*player).position.x = g_GameManager.gameRegionSize.x / 2.0;
                (*player).position.y = g_GameManager.gameRegionSize.y - 64.0;
                (*player).position.z = 0.2;
                (*player).stateTimer.SetCurrent(0);
                (*player).vm.scaleY = 3.0;
                (*player).vm.scaleX = 3.0;
                (*g_AnmManager).SetScript(&mut (*player).vm, ANM_SCRIPT_PLAYER_IDLE);
                if g_GameManager.livesRemaining <= 0 {
                    g_GameManager.isInRetryMenu = 1;
                } else {
                    g_GameManager.livesRemaining -= 1;
                    g_Gui.redrawFrames.lifeIcons = 2;
                    if g_GameManager.difficulty < EXTRA as i32
                        && g_GameManager.isInPracticeMode == 0
                    {
                        // BUILT_SINCE(102g): 1.02h uses defaultConfig.
                        g_GameManager.bombsRemaining = g_Supervisor.defaultConfig.bombCount as _;
                    } else {
                        g_GameManager.bombsRemaining = DEFAULT_BOMB_COUNT as _;
                    }
                    g_Gui.redrawFrames.bombIcons = 2;
                    goto_spawning = true;
                }
            }
        }
    }
    if goto_spawning || (!was_dead && (*player).playerState == PLAYER_STATE_SPAWNING) {
        // spawning:
        (*player).bulletGracePeriod = 90;
        let scaleFactor = 1.0 - (*player).stateTimer.AsF32() / 30.0;
        (*player).vm.scaleY = 2.0 * scaleFactor + 1.0;
        (*player).vm.scaleX = 1.0 - 1.0 * scaleFactor;
        (*player).vm.flags.blendMode = AnmBlendMode_Additive as u32;
        (*player).speedMultiplierDuringBomb.x = 1.0;
        (*player).speedMultiplierDuringBomb.y = 1.0;
        (*player).vm.color = COLOR_SET_ALPHA(
            COLOR_WHITE,
            RAMP_UP(255.0, (*player).stateTimer.current as f32, 30.0) as u32,
        );
        (*player).respawnTimer = 0;
        if (*player).stateTimer.current >= 30 {
            (*player).playerState = PLAYER_STATE_INVULNERABLE;
            (*player).vm.scaleY = 1.0;
            (*player).vm.scaleX = 1.0;
            (*player).vm.color = COLOR_WHITE;
            (*player).vm.flags.blendMode = AnmBlendMode_Normal as u32;
            (*player).stateTimer.SetCurrent(240);
            (*player).respawnTimer = 6;
        }
    }
    if (*player).bulletGracePeriod != 0 {
        (*player).bulletGracePeriod -= 1;
        g_BulletManager.DespawnBullets(BULLET_CLEAR as BOOL);
    }
    if (*player).playerState == PLAYER_STATE_INVULNERABLE {
        (*player).stateTimer.Decrement(1);
        if (*player).stateTimer.current <= 0 {
            (*player).playerState = PLAYER_STATE_ALIVE;
            (*player).stateTimer.SetCurrent(0);
            (*player).vm.flags.colorOp = AnmColorOp_Modulate as u32;
            (*player).vm.color = COLOR_WHITE;
        } else if (*player).stateTimer.current % 8 < 2 {
            (*player).vm.flags.colorOp = AnmColorOp_Add as u32;
            (*player).vm.color = 0xff404040;
        } else {
            (*player).vm.flags.colorOp = AnmColorOp_Modulate as u32;
            (*player).vm.color = COLOR_WHITE;
        }
    } else {
        (*player).stateTimer.Tick();
    }
    if (*player).playerState != PLAYER_STATE_DEAD && (*player).playerState != PLAYER_STATE_SPAWNING {
        (*player).HandlePlayerInputs();
    }
    (*g_AnmManager).RunAnm(&mut (*player).vm);
    UpdatePlayerBullets(player);
    if (*player).optionState != OPTION_HIDDEN {
        (*g_AnmManager).RunAnm(&mut (*player).optionVms[0]);
        (*g_AnmManager).RunAnm(&mut (*player).optionVms[1]);
    }
    (*player).homingPosition = D3DXVECTOR3::new(FLOAT_NOT_SET_VAL, FLOAT_NOT_SET_VAL, 0.0);
    UpdateFireBulletsTimer(player);
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn Player_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let player = arg as *mut Player;
    DrawBullets(player);
    if (*player).bomb.isActive != 0 {
        if let Some(draw) = (*player).bomb.draw {
            draw(player);
        }
    }
    (*player).vm.pos.x = g_GameManager.gameRegionPosition.x + (*player).position.x;
    (*player).vm.pos.y = g_GameManager.gameRegionPosition.y + (*player).position.y;
    (*player).vm.pos.z = 0.49;
    if g_GameManager.isInRetryMenu == 0 {
        (*g_AnmManager).Draw2D(&mut (*player).vm);
        if (*player).optionState != OPTION_HIDDEN
            && ((*player).playerState == PLAYER_STATE_ALIVE
                || (*player).playerState == PLAYER_STATE_INVULNERABLE)
        {
            (*player).optionVms[0].pos = (*player).optionPosition[0];
            (*player).optionVms[1].pos = (*player).optionPosition[1];
            (*player).optionVms[0].pos.x += g_GameManager.gameRegionPosition.x;
            (*player).optionVms[0].pos.y += g_GameManager.gameRegionPosition.y;
            (*player).optionVms[1].pos.x += g_GameManager.gameRegionPosition.x;
            (*player).optionVms[1].pos.y += g_GameManager.gameRegionPosition.y;
            (*player).optionVms[0].pos.z = 0.491;
            (*player).optionVms[1].pos.z = 0.491;
            (*g_AnmManager).Draw2DRotated(&mut (*player).optionVms[0]);
            (*g_AnmManager).Draw2DRotated(&mut (*player).optionVms[1]);
        }
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn Player_OnDrawEffects(arg: *mut c_void) -> ChainCallbackResult {
    let player = arg as *mut Player;
    DrawBulletExplosions(player);
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn Player_AddedCallback(arg: *mut c_void) -> i32 {
    let player = arg as *mut Player;

    match g_GameManager.character as i32 {
        REIMU => {
            if g_Supervisor.IsNotLoadingNextStage() != 0
                && (*g_AnmManager).LoadAnm(
                    ANM_FILE_PLAYER,
                    "data/player00.anm",
                    ANM_OFFSET_PLAYER,
                ) != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
            (*g_AnmManager).SetScript(&mut (*player).vm, ANM_SCRIPT_PLAYER_IDLE);
        }
        MARISA => {
            if g_Supervisor.IsNotLoadingNextStage() != 0
                && (*g_AnmManager).LoadAnm(
                    ANM_FILE_PLAYER,
                    "data/player01.anm",
                    ANM_OFFSET_PLAYER,
                ) != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
            (*g_AnmManager).SetScript(&mut (*player).vm, ANM_SCRIPT_PLAYER_IDLE);
        }
        _ => {}
    }
    (*player).position.x = g_GameManager.gameRegionSize.x / 2.0;
    (*player).position.y = g_GameManager.gameRegionSize.y - 64.0;
    (*player).position.z = 0.49;
    (*player).optionPosition[0].z = 0.49;
    (*player).optionPosition[1].z = 0.49;
    for i in 0..MAX_DAMAGE_REGION_COUNT {
        (*player).damageRegionSize[i].x = 0.0;
    }
    (*player).hitboxSize.x = 1.25;
    (*player).hitboxSize.y = 1.25;
    (*player).hitboxSize.z = 5.0;
    (*player).grabItemSize.x = 12.0;
    (*player).grabItemSize.y = 12.0;
    (*player).grabItemSize.z = 5.0;
    (*player).playerDirection = MOVEMENT_NONE;
    let shotTypeIdx =
        (g_GameManager.character as usize) * 2 + g_GameManager.shotType as usize;
    (*player).characterData = g_CharData[shotTypeIdx];
    (*player).characterData.diagonalMovementSpeed =
        (*player).characterData.linearMovementSpeed / (2.0f32).sqrt();
    (*player).characterData.diagonalMovementSpeedFocus =
        (*player).characterData.linearMovementSpeedFocus / (2.0f32).sqrt();
    (*player).fireBulletCallback = (*player).characterData.fireBulletCallback;
    (*player).fireBulletFocusCallback = (*player).characterData.fireBulletFocusCallback;
    (*player).playerState = PLAYER_STATE_SPAWNING;
    (*player).stateTimer.SetCurrent(120);
    (*player).optionState = OPTION_HIDDEN;
    (*g_AnmManager).SetScript(&mut (*player).optionVms[0], ANM_SCRIPT_PLAYER_OPTION_LEFT);
    (*g_AnmManager).SetScript(&mut (*player).optionVms[1], ANM_SCRIPT_PLAYER_OPTION_RIGHT);
    {
        let bullets = (*player).bullets.as_mut_ptr();
        for i in 0..MAX_PLAYER_BULLETS {
            let curBullet = bullets.add(i);
            (*curBullet).bulletState = PLAYER_BULLET_STATE_INACTIVE;
        }
    }
    (*player).fireBulletTimer.SetCurrent(-1);
    (*player).bomb.calc = g_BombData[shotTypeIdx].calc;
    (*player).bomb.draw = g_BombData[shotTypeIdx].draw;
    (*player).bomb.isActive = FALSE;
    for i in 0..PLAYER_SHOT_TIMER_COUNT {
        (*player).shotTimer[i].SetCurrent(0);
    }
    (*player).speedMultiplierDuringBomb.x = 1.0;
    (*player).speedMultiplierDuringBomb.y = 1.0;
    (*player).respawnTimer = 8;
    ZUN_SUCCESS
}

unsafe extern "C" fn Player_DeletedCallback(arg: *mut c_void) -> i32 {
    if g_Supervisor.IsNotLoadingNextStage() != 0 {
        (*g_AnmManager).UnloadAnm(ANM_FILE_PLAYER);
    }
    ZUN_SUCCESS
}

// ---------------------------------------------------------------------------
// Chain registration
// ---------------------------------------------------------------------------

pub unsafe fn Player_RegisterChain(unk: u8) -> ZunResult {
    let player = core::ptr::addr_of_mut!(g_Player);
    core::ptr::write_bytes(player as *mut u8, 0, core::mem::size_of::<Player>());

    (*player).stateTimer.SetCurrent(0);
    (*player).unk_9e1 = unk;
    let calcChain = g_FuncChain.CreateElem(Some(Player_OnUpdate));
    let drawChain = g_FuncChain.CreateElem(Some(Player_OnDraw));
    let drawEffectsChain = g_FuncChain.CreateElem(Some(Player_OnDrawEffects));
    (*player).calcChain = calcChain;
    (*player).drawChain = drawChain;
    (*player).drawEffectsChain = drawEffectsChain;
    (*calcChain).arg = player as *mut c_void;
    (*drawChain).arg = player as *mut c_void;
    (*drawEffectsChain).arg = player as *mut c_void;
    (*calcChain).addedCallback = Some(Player_AddedCallback);
    (*calcChain).deletedCallback = Some(Player_DeletedCallback);
    if g_FuncChain.AddToCalcChain(calcChain, TH_CHAIN_PRIO_CALC_PLAYER) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    g_FuncChain.AddToDrawChain(drawChain, TH_CHAIN_PRIO_DRAW_LOW_PRIO_PLAYER);
    g_FuncChain.AddToDrawChain(drawEffectsChain, TH_CHAIN_PRIO_DRAW_HIGH_PRIO_PLAYER);
    ZUN_SUCCESS
}

pub unsafe fn Player_CutChain() {
    g_FuncChain.Cut(g_Player.calcChain);
    g_Player.calcChain = core::ptr::null_mut();
    g_FuncChain.Cut(g_Player.drawChain);
    g_Player.drawChain = core::ptr::null_mut();
    g_FuncChain.Cut(g_Player.drawEffectsChain);
    g_Player.drawEffectsChain = core::ptr::null_mut();
}
