//! Port of `Enemy.hpp` (+ the `Enemy` methods that `EnemyManager.cpp` defines).
//!
//! The struct layout and field names follow the C++ declarations; the
//! bitfields of `EnemyFlags` are flattened to one `bool`/`u8` field per bit.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ffi::c_void;

use crate::AnmManager::{AnmVm, IS_VALID_SCRIPT_ID, NO_SCRIPT};
use crate::EclManager::{EclRawInstr, IS_VALID_SUB_ID, NO_SUB};
use crate::Effect::Effect;
use crate::BulletManager::{g_BulletManager, Laser};
use crate::EnemyManager::{g_EnemyManager, MAX_ENEMY_COUNT};
use crate::Global::{g_Rng, ReduceAngle, ReduceAngleAdd};
use crate::Supervisor::g_Supervisor;
use crate::ZunMath::{FloatRect, ZUN_PI};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{D3DCOLOR, D3DXVECTOR3};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

pub const ENEMY_ANM_SLOTS: usize = 8;
pub const ENEMY_INTERRUPT_SLOTS: usize = 8;
pub const MAX_ENEMY_SPELL_EFFECTS: usize = 12;
pub const MAX_ECL_STACK_DEPTH: i32 = 7;
pub const MAX_LASERS_PER_ENEMY: usize = 32;

// `CancelType` from BulletManager.hpp (mirrored here to keep this file
// independent from the BulletManager port while it is in progress).
const BULLET_CLEAR: i32 = 0;

// ---------------------------------------------------------------------------
// EnemyShooter / EclContext
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct EnemyShooter {
    pub sprite: i16,
    pub color: i16,
    pub position: D3DXVECTOR3,
    pub angle1: f32,
    pub angle2: f32,
    pub speed1: f32,
    pub speed2: f32,
    // `union { f32 exFloats[4]; struct { startOffset... } }`
    pub exFloats: [f32; 4],
    pub startOffset: f32,
    pub endOffset: f32,
    pub maxLength: f32,
    pub maxWidth: f32,
    // `union { i32 exInts[4]; struct { startTime... } }`
    pub exInts: [i32; 4],
    pub startTime: i32,
    pub duration: i32,
    pub despawnDuration: i32,
    pub hitboxStartTime: i32,
    pub hitboxEndDelay: i32,
    pub count1: i16,
    pub count2: i16,
    pub aimMode: u16,
    pub unk_4a: u16,
    pub flags: u32,
    pub shootSfx: i32,
}

/// `typedef void (*ExInsn)(Enemy *, EclRawInstr *);`
pub type ExInsn = unsafe extern "C" fn(*mut Enemy, *mut EclRawInstr);

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct EclContext {
    pub currentInstr: *mut EclRawInstr,
    pub time: ZunTimer,
    pub funcSetFunc: Option<ExInsn>,
    pub int0: i32,
    pub int1: i32,
    pub int2: i32,
    pub int3: i32,
    pub float0: f32,
    pub float1: f32,
    pub float2: f32,
    pub float3: f32,
    pub counter0: i32,
    pub counter1: i32,
    pub counter2: i32,
    pub counter3: i32,
    pub compareRegister: i32,
    pub subId: u16,
}

impl Default for EclContext {
    fn default() -> EclContext {
        unsafe { core::mem::zeroed() }
    }
}

// ---------------------------------------------------------------------------
// Enums (values from Enemy.hpp)
// ---------------------------------------------------------------------------

pub const EnemyMove_AxisSpeed: u8 = 0;
pub const EnemyMove_Velocity: u8 = 1;
pub const EnemyMove_Interp: u8 = 2;

pub const EnemyInterp_Linear: u8 = 0;
pub const EnemyInterp_Decelerate: u8 = 1;
pub const EnemyInterp_DecelerateFast: u8 = 2;
pub const EnemyInterp_Accelerate: u8 = 3;
pub const EnemyInterp_AccelerateFast: u8 = 4;

pub const EnemyDeath_DespawnNoCallback: u8 = 0;
pub const EnemyDeath_DisableInteraction: u8 = 1;
pub const EnemyDeath_DropItemsOnly: u8 = 2;
pub const EnemyDeath_SetHpTo1: u8 = 3;

pub const ECL_VALUE_TYPE_INT: i32 = 0;
pub const ECL_VALUE_TYPE_FLOAT: i32 = 1;
pub const ECL_VALUE_TYPE_READONLY: i32 = 2;
pub const ECL_VALUE_TYPE_UNDEFINED: i32 = 3;

pub const EnemyPose_Default: u8 = 0xFF;
pub const EnemyPose_Neutral: u8 = 0;
pub const EnemyPose_Left: u8 = 1;
pub const EnemyPose_Right: u8 = 2;

// ---------------------------------------------------------------------------
// EnemyFlags (bitfields in the original)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct EnemyFlags {
    // First byte
    pub movementMode: u8, // EnemyMoveMode
    pub moveInterpMode: u8, // EnemyInterpMode
    pub shootingDisabled: bool,
    pub mirrored: bool,
    pub isSlotOccupied: bool,

    // Second byte
    pub isInteractable: bool,
    pub hasContactHitbox: bool,
    pub hasBeenInBounds: bool,
    pub isBoss: bool,
    pub isDamageable: bool,
    pub deathMode: u8, // EnemyDeathMode

    // Third byte
    pub hasMovementBounds: bool,
    pub rotateAnm: bool,
    pub disableCallStack: bool,
    pub isInvisible: bool,
    pub isTimeoutSpell: bool,
}

// ---------------------------------------------------------------------------
// Enemy
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Enemy {
    pub primaryVm: AnmVm,
    pub vms: [AnmVm; ENEMY_ANM_SLOTS],
    pub currentContext: EclContext,
    pub savedContextStack: [EclContext; MAX_ECL_STACK_DEPTH as usize + 1], // +1 dummy slot for overflow
    pub stackDepth: i32,
    pub pad_stack: [u8; 4], // unreferenced_fields(0x4)
    pub deathCallbackSub: i32,
    pub interrupts: [i32; ENEMY_INTERRUPT_SLOTS],
    pub pendingInterrupt: i32,
    pub position: D3DXVECTOR3,
    pub hitboxSize: D3DXVECTOR3,
    pub axisSpeed: D3DXVECTOR3,
    pub angle: f32,
    pub angularVelocity: f32,
    pub speed: f32,
    pub acceleration: f32,
    pub shootOffset: D3DXVECTOR3,
    pub moveInterpOffset: D3DXVECTOR3,
    pub moveInterpInitialPos: D3DXVECTOR3,
    pub moveInterpTime: ZunTimer,
    pub moveInterpDuration: i32,
    pub bulletRankSpeedLow: f32,
    pub bulletRankSpeedHigh: f32,
    pub bulletRankAmount1Low: i16,
    pub bulletRankAmount1High: i16,
    pub bulletRankAmount2Low: i16,
    pub bulletRankAmount2High: i16,
    pub life: i32,
    pub maxLife: i32,
    pub score: i32,
    pub phaseTimer: ZunTimer,
    pub color: D3DCOLOR,
    pub bulletProps: EnemyShooter,
    pub shootInterval: i32,
    pub shootIntervalTimer: ZunTimer,
    pub laserProps: EnemyShooter,
    pub lasers: [*mut Laser; MAX_LASERS_PER_ENEMY],
    pub laserStore: i32,
    pub deathParticle: u8,
    pub deathSparkParticle: u8,
    pub unkParticle: u8,
    pub itemDrop: i8,
    pub bossId: u8,
    pub hitEffectDelay: u8,
    pub transformTimer: ZunTimer,
    pub flags: EnemyFlags,
    pub anmPoseCurrent: u8,
    pub anmPoseDefault: i16,
    pub anmPoseNeutralFromLeft: i16,
    pub anmPoseNeutralFromRight: i16,
    pub anmPoseLeft: i16,
    pub anmPoseRight: i16,
    pub moveLimit: FloatRect,
    pub spellEffects: [*mut Effect; MAX_ENEMY_SPELL_EFFECTS],
    pub spellEffectCount: i32,
    pub spellEffectRadius: f32,
    pub lifeCallbackThreshold: i32,
    pub lifeCallbackSub: i32,
    pub timerCallbackThreshold: i32,
    pub timerCallbackSub: i32,
    pub batWingEffectAngle: f32,
    pub batWingEffectTimer: ZunTimer,
}

impl Default for Enemy {
    fn default() -> Enemy {
        unsafe { core::mem::zeroed() }
    }
}

/// Adds the inline `ZunTimer` members that the Rust `ZunTimer` type does not
/// expose as inherent methods (`SetCurrent`, `HasTicked`). Kept here so the
/// ported call sites can keep the original method names.
pub trait ZunTimerExt {
    fn SetCurrent(&mut self, value: i32);
    fn HasTicked(&self) -> bool;
}

impl ZunTimerExt for ZunTimer {
    fn SetCurrent(&mut self, value: i32) {
        self.current = value;
        self.subFrame = 0.0;
        self.previous = -999;
    }

    fn HasTicked(&self) -> bool {
        self.current != self.previous
    }
}

impl Enemy {
    /// `Enemy::Move()` (inline in `Enemy.hpp`).
    pub unsafe fn Move(&mut self) {
        if !self.flags.mirrored {
            self.position.x += g_Supervisor.gameSpeed * self.axisSpeed.x;
        } else {
            self.position.x -= g_Supervisor.gameSpeed * self.axisSpeed.x;
        }
        self.position.y += g_Supervisor.gameSpeed * self.axisSpeed.y;
        self.position.z += g_Supervisor.gameSpeed * self.axisSpeed.z;
    }

    /// `Enemy::LifePercent()`.
    pub fn LifePercent(&self) -> f32 {
        self.life as f32 / self.maxLife as f32
    }

    /// `Enemy::ResetRank()`.
    pub fn ResetRank(&mut self) {
        self.bulletRankSpeedLow = -0.5;
        self.bulletRankSpeedHigh = 0.5;
        self.bulletRankAmount1Low = 0;
        self.bulletRankAmount1High = 0;
        self.bulletRankAmount2Low = 0;
        self.bulletRankAmount2High = 0;
    }

    /// `Enemy::ClampPos()` (EnemyManager.cpp).
    pub unsafe fn ClampPos(&mut self) {
        if self.flags.hasMovementBounds {
            if self.position.x < self.moveLimit.left {
                self.position.x = self.moveLimit.left;
            } else if self.position.x > self.moveLimit.right {
                self.position.x = self.moveLimit.right;
            }

            if self.position.y < self.moveLimit.top {
                self.position.y = self.moveLimit.top;
            } else if self.position.y > self.moveLimit.bottom {
                self.position.y = self.moveLimit.bottom;
            }
        }
    }

    /// `Enemy::HandleLifeCallback()` (EnemyManager.cpp).
    pub unsafe fn HandleLifeCallback(&mut self) -> BOOL {
        if self.life < self.lifeCallbackThreshold {
            self.life = self.lifeCallbackThreshold;
            crate::EclManager::g_EclManager.SetContextSub(
                &mut self.currentContext,
                self.lifeCallbackSub as i16,
            );
            self.lifeCallbackThreshold = -1;
            // BUG (kept): life callbacks run before timer callbacks within the
            // same tick, so the timer callback sub is overwritten here.
            self.timerCallbackSub = self.deathCallbackSub;
            self.ResetRank();
            self.stackDepth = 0;

            let mut curEnemy = core::ptr::addr_of_mut!(g_EnemyManager.enemies) as *mut Enemy;
            for _ in 0..MAX_ENEMY_COUNT {
                if !(*curEnemy).flags.isSlotOccupied {
                    curEnemy = curEnemy.add(1);
                    continue;
                }
                if (*curEnemy).flags.isBoss {
                    curEnemy = curEnemy.add(1);
                    continue;
                }
                (*curEnemy).life = 0;

                if !(*curEnemy).flags.isInteractable && IS_VALID_SUB_ID((*curEnemy).deathCallbackSub) {
                    crate::EclManager::g_EclManager.SetContextSub(
                        &mut (*curEnemy).currentContext,
                        (*curEnemy).deathCallbackSub as i16,
                    );
                    (*curEnemy).deathCallbackSub = NO_SUB;
                }
                curEnemy = curEnemy.add(1);
            }
            return TRUE;
        }

        FALSE
    }

    /// `Enemy::HandleTimerCallback()` (EnemyManager.cpp).
    pub unsafe fn HandleTimerCallback(&mut self) -> BOOL {
        if self.flags.isBoss {
            crate::Gui::g_Gui
                .SetSpellcardSeconds((self.timerCallbackThreshold - self.phaseTimer.current) / 60);
        }

        if self.phaseTimer >= self.timerCallbackThreshold {
            if self.lifeCallbackThreshold > 0 {
                self.life = self.lifeCallbackThreshold;
                self.lifeCallbackThreshold = -1;
            }
            crate::EclManager::g_EclManager
                .SetContextSub(&mut self.currentContext, self.timerCallbackSub as i16);
            self.timerCallbackThreshold = -1;
            self.timerCallbackSub = self.deathCallbackSub;
            self.phaseTimer.SetCurrent(0);
            if !self.flags.isTimeoutSpell {
                crate::EnemyManager::g_EnemyManager.spellcard.isCapturing = FALSE;
                if crate::EnemyManager::g_EnemyManager.spellcard.ticksActive != 0 {
                    crate::EnemyManager::g_EnemyManager.spellcard.ticksActive += 1;
                }
                g_BulletManager.DespawnBullets(BULLET_CLEAR);
            }

            let mut curEnemy = core::ptr::addr_of_mut!(g_EnemyManager.enemies) as *mut Enemy;
            for _ in 0..MAX_ENEMY_COUNT {
                if !(*curEnemy).flags.isSlotOccupied {
                    curEnemy = curEnemy.add(1);
                    continue;
                }
                if (*curEnemy).flags.isBoss {
                    curEnemy = curEnemy.add(1);
                    continue;
                }
                (*curEnemy).life = 0;

                if !(*curEnemy).flags.isInteractable && IS_VALID_SUB_ID((*curEnemy).deathCallbackSub) {
                    crate::EclManager::g_EclManager.SetContextSub(
                        &mut (*curEnemy).currentContext,
                        (*curEnemy).deathCallbackSub as i16,
                    );
                    (*curEnemy).deathCallbackSub = NO_SUB;
                }
                curEnemy = curEnemy.add(1);
            }
            self.ResetRank();
            self.stackDepth = 0;
            return TRUE;
        }
        FALSE
    }

    /// `Enemy::Despawn()` (EnemyManager.cpp).
    pub unsafe fn Despawn(&mut self) {
        if self.flags.deathMode == EnemyDeath_DespawnNoCallback {
            self.flags.isSlotOccupied = false;
        } else {
            self.flags.isInteractable = false;
        }
        if self.flags.isBoss {
            crate::Gui::g_Gui.SetBossPresent(false);
        }
        if self.spellEffectCount != 0 {
            ResetSpellEffects(self);
        }
    }
}

/// `ResetSpellEffects(Enemy *)` (EnemyManager.cpp).
pub unsafe fn ResetSpellEffects(enemy: *mut Enemy) {
    for i in 0..(*enemy).spellEffectCount {
        let effect = (*enemy).spellEffects[i as usize];
        if effect.is_null() {
            continue;
        }
        (*effect).isFadingOut = 1;
        (*enemy).spellEffects[i as usize] = core::ptr::null_mut();
    }
    (*enemy).spellEffectCount = 0;
}

/// `MULTIPLE_OF(val, mult)` from Global.hpp, for the integer call sites.
#[inline]
pub fn MULTIPLE_OF(val: i32, mult: i32) -> bool {
    (val % mult) == 0
}

