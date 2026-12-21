//! Port of `BulletManager.hpp` + `BulletManager.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ffi::{c_char, c_void};

use crate::AnmIdx::*;
use crate::AnmManager::{
    g_AnmManager, AnmAutoRotate_Off, AnmBlendMode_Additive, AnmColorOp_Add, AnmVm, SCRIPT_RUNNING,
};
use crate::AsciiManager::g_AsciiManager;
use crate::Chain::*;
use crate::Enemy::EnemyShooter;
use crate::GameManager::g_GameManager;
use crate::Global::{g_Rng, ReduceAngle, ReduceAngleAdd};
use crate::Gui::g_Gui;
use crate::ItemManager::{g_ItemManager, ITEM_STAR, ITEM_STATE_MAGNETED};
use crate::Player::{
    g_Player, CANCELED_BY_BOMB, COLLISION_GRAZE, COLLISION_NONE, GRAZE_TRUE,
};
use crate::SoundPlayer::g_SoundPlayer;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{self, *};

// ---------------------------------------------------------------------------
// BulletManager.hpp
// ---------------------------------------------------------------------------

// BulletAimMode (EnemyShooter::aimMode is u16)
pub const BULLET_FAN_AIMED: u16 = 0;
pub const BULLET_FAN: u16 = 1;
pub const BULLET_CIRCLE_AIMED: u16 = 2;
pub const BULLET_CIRCLE: u16 = 3;
pub const BULLET_OFFSET_CIRCLE_AIMED: u16 = 4;
pub const BULLET_OFFSET_CIRCLE: u16 = 5;
pub const BULLET_RANDOM_ANGLE: u16 = 6;
pub const BULLET_RANDOM_SPEED: u16 = 7;
pub const BULLET_RANDOM: u16 = 8;

// LaserAimMode
pub const LASER_AIMED: u16 = 0;
pub const LASER_UNAIMED: u16 = 1;

// Bullet sizes (compared against AnmLoadedSprite::height: f32)
pub const BULLET_SIZE_TINY: f32 = 8.0;
pub const BULLET_SIZE_SMALL: f32 = 16.0;
pub const BULLET_SIZE_MEDIUM: f32 = 30.0;
pub const BULLET_SIZE_LARGE: f32 = 32.0;
pub const BULLET_SIZE_HUGE: f32 = 64.0;

// BulletType (EnemyShooter::sprite is i16)
pub const BULLET_PELLET: i16 = 0;
pub const BULLET_RING_BALL: i16 = 1;
pub const BULLET_RICE: i16 = 2;
pub const BULLET_BALL: i16 = 3;
pub const BULLET_KUNAI: i16 = 4;
pub const BULLET_SHARD: i16 = 5;
pub const BULLET_BIG_BALL: i16 = 6;
pub const BULLET_FIREBALL: i16 = 7;
pub const BULLET_DAGGER: i16 = 8;
pub const BULLET_BUBBLE: i16 = 9;
pub const BulletType_VALUE_COUNT: usize = 10;

// LaserSprite
pub const LASER_LINE: i16 = 0;
pub const LASER_BEAM: i16 = 1;

// BulletColor16
pub const BULLET_GRAY: i16 = 0;
pub const BULLET_DARK_RED: i16 = 1;
pub const BULLET_RED: i16 = 2;
pub const BULLET_DARK_PURPLE: i16 = 3;
pub const BULLET_PURPLE: i16 = 4;
pub const BULLET_DARK_BLUE: i16 = 5;
pub const BULLET_BLUE: i16 = 6;
pub const BULLET_DARK_CYAN: i16 = 7;
pub const BULLET_CYAN: i16 = 8;
pub const BULLET_DARK_GREEN: i16 = 9;
pub const BULLET_GREEN: i16 = 10;
pub const BULLET_LIME: i16 = 11;
pub const BULLET_DARK_YELLOW: i16 = 12;
pub const BULLET_YELLOW: i16 = 13;
pub const BULLET_ORANGE: i16 = 14;
pub const BULLET_WHITE: i16 = 15;

// BulletColor8
pub const BULLET_GRAY8: i16 = 0;
pub const BULLET_RED8: i16 = 1;
pub const BULLET_PURPLE8: i16 = 2;
pub const BULLET_BLUE8: i16 = 3;
pub const BULLET_CYAN8: i16 = 4;
pub const BULLET_GREEN8: i16 = 5;
pub const BULLET_YELLOW8: i16 = 6;
pub const BULLET_WHITE8: i16 = 7;

// BulletColor4
pub const BULLET_RED4: i16 = 0;
pub const BULLET_BLUE4: i16 = 1;
pub const BULLET_GREEN4: i16 = 2;
pub const BULLET_YELLOW4: i16 = 3;

// BulletState (Bullet::state is u16)
pub const BULLET_STATE_INACTIVE: u16 = 0;
pub const BULLET_STATE_FIRED: u16 = 1;
pub const BULLET_STATE_SPAWNING_FAST: u16 = 2;
pub const BULLET_STATE_SPAWNING_NORMAL: u16 = 3;
pub const BULLET_STATE_SPAWNING_SLOW: u16 = 4;
pub const BULLET_STATE_DESPAWNING: u16 = 5;

// LaserState (Laser::state is u8; enum constants are i32 like the C++ enum)
pub const LASER_STATE_START_DELAY: i32 = 0;
pub const LASER_STATE_ACTIVE: i32 = 1;
pub const LASER_STATE_DESPAWNING: i32 = 2;

// BulletEffectType (EnemyShooter::flags is u32, Bullet::exFlags is u16)
pub const EX_SPEEDUP: u32 = 0x1;
pub const EX_SPAWN_EFFECT_SHORT: u32 = 0x2;
pub const EX_SPAWN_EFFECT: u32 = 0x4;
pub const EX_SPAWN_EFFECT_LONG: u32 = 0x8;
pub const EX_ACCELERATION: u32 = 0x10;
pub const EX_VELOCITY: u32 = 0x20;
pub const EX_ANGLE_ADD: u32 = 0x40;
pub const EX_ANGLE_PLAYER: u32 = 0x80;
pub const EX_ANGLE_SET: u32 = 0x100;
pub const EX_SPAWN_SOUND: u32 = 0x200;
pub const EX_BOUNCE_TBLR: u32 = 0x400;
pub const EX_BOUNCE_TLR: u32 = 0x800;
pub const EX_ANGLE: u32 = EX_ANGLE_ADD | EX_ANGLE_PLAYER | EX_ANGLE_SET;
pub const EX_BOUNCE: u32 = EX_BOUNCE_TBLR | EX_BOUNCE_TLR;

// LaserFlags
pub const LASER_FLAG_FADE_IN_OUT: u32 = 0x1;
pub const LASER_FLAG_UNUSED: u32 = 0x2;

pub const MAX_ENEMY_BULLET_TYPES: usize = 16;
pub const MAX_ENEMY_BULLETS: usize = 640;
pub const MAX_ENEMY_LASERS: usize = 64;

// CancelType
pub const BULLET_CLEAR: i32 = 0;
pub const BULLET_CANCEL: i32 = 1;

const FLOAT_NOT_SET_VAL: f32 = -999.0;

#[inline]
pub unsafe fn LASER_LENGTH(laser: *const Laser) -> f32 {
    (*laser).endOffset - (*laser).startOffset
}

#[inline]
unsafe fn set_timer_zero(timer: *mut ZunTimer) {
    // ZunTimer::operator=(0): SetCurrent(0), previous = -999.
    (*timer).current = 0;
    (*timer).subFrame = 0.0;
    (*timer).previous = -999;
}

#[inline]
unsafe fn timer_as_f32(timer: *const ZunTimer) -> f32 {
    (*timer).current as f32 + (*timer).subFrame
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BulletBase {
    pub vm: AnmVm,
    pub spawnEffectFast: AnmVm,
    pub spawnEffectNormal: AnmVm,
    pub spawnEffectSlow: AnmVm,
    pub despawnEffect: AnmVm,

    pub grazeSize: D3DXVECTOR3,
    pub unk_55c: u8,
    pub height: u8,
}

impl Default for BulletBase {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Bullet {
    // BulletBase
    pub vm: AnmVm,
    pub spawnEffectFast: AnmVm,
    pub spawnEffectNormal: AnmVm,
    pub spawnEffectSlow: AnmVm,
    pub despawnEffect: AnmVm,
    pub grazeSize: D3DXVECTOR3,
    pub unk_55c: u8,
    pub height: u8,

    pub pos: D3DXVECTOR3,
    pub velocity: D3DXVECTOR3,
    pub exAcceleration: D3DXVECTOR3,
    pub speed: f32,
    pub exVelocity: f32,
    pub exSpeed: f32,
    pub angle: f32,
    pub exAngularVelocity: f32,
    pub exAngle: f32,
    pub timer: ZunTimer,
    pub exDuration: i32,
    pub exInterval: i32,
    pub exCount: i32,
    pub exCountMax: i32,
    pub exFlags: u16,
    pub color: i16,
    pub state: u16,
    pub outOfBoundsTime: u16,
    pub unk_5c2: u8,
    pub isGrazed: u8,
}

impl Default for Bullet {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Laser {
    pub vm: AnmVm,
    pub baseGlowVm: AnmVm,
    pub pos: D3DXVECTOR3,
    pub angle: f32,
    pub startOffset: f32,
    pub endOffset: f32,
    pub maxLength: f32,
    pub maxWidth: f32,
    pub speed: f32,
    pub startTime: i32,
    pub hitboxStartTime: i32,
    pub duration: i32,
    pub despawnDuration: i32,
    pub hitboxEndDelay: i32,
    pub inUse: BOOL,
    pub timer: ZunTimer,
    pub flags: u16,
    pub color: i16,
    pub state: u8,
}

impl Default for Laser {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

// ---------------------------------------------------------------------------
// BulletManager.cpp globals
// ---------------------------------------------------------------------------

pub static mut g_EffectsColorWithTextureBlending: [D3DCOLOR; 28] = [
    0xff000000, 0xff303030, 0xff606060, 0xff500000, 0xff900000, 0xffff2020, 0xff400040, 0xff800080,
    0xffff30ff, 0xff000050, 0xff000090, 0xff2020ff, 0xff203060, 0xff304090, 0xff3080ff, 0xff005000,
    0xff009000, 0xff20ff20, 0xff206000, 0xff409010, 0xff80ff20, 0xff505000, 0xff909000, 0xffffff20,
    0xff603000, 0xff904010, 0xfff08020, 0xffffffff,
];

pub static mut g_EffectsColorWithoutTextureBlending: [D3DCOLOR; 28] = [
    0xfff0f0f0, 0xfff0f0f0, 0xffffffff, 0xffffe0e0, 0xffffe0e0, 0xffffe0e0, 0xffffe0ff, 0xffffe0ff,
    0xffffe0ff, 0xffe0e0ff, 0xffe0e0ff, 0xffe0e0ff, 0xffe0ffff, 0xffe0ffff, 0xffe0ffff, 0xffe0ffe0,
    0xffe0ffe0, 0xffe0ffe0, 0xffe0ffe0, 0xffe0ffe0, 0xffe0ffe0, 0xffffffe0, 0xffffffe0, 0xffffffe0,
    0xffffe0e0, 0xffffe0e0, 0xffffe0e0, 0xffffffff,
];

pub static mut g_EffectsColor: *mut D3DCOLOR =
    core::ptr::addr_of!(g_EffectsColorWithTextureBlending) as *const D3DCOLOR as *mut D3DCOLOR;

// SpawnEffectColors
pub const SPAWN_EFFECT_WHITE: i16 = 0;
pub const SPAWN_EFFECT_RED: i16 = 1;
pub const SPAWN_EFFECT_BLUE: i16 = 2;
pub const SPAWN_EFFECT_GREEN: i16 = 3;
pub const SPAWN_EFFECT_YELLOW: i16 = 4;

pub static g_BulletSpawnEffects16Colors: [i16; 16] = [
    SPAWN_EFFECT_WHITE,  // BULLET_GRAY
    SPAWN_EFFECT_RED,    // BULLET_DARK_RED
    SPAWN_EFFECT_RED,    // BULLET_RED
    SPAWN_EFFECT_RED,    // BULLET_DARK_PURPLE
    SPAWN_EFFECT_RED,    // BULLET_PURPLE
    SPAWN_EFFECT_BLUE,   // BULLET_DARK_BLUE
    SPAWN_EFFECT_BLUE,   // BULLET_BLUE
    SPAWN_EFFECT_BLUE,   // BULLET_DARK_CYAN
    SPAWN_EFFECT_BLUE,   // BULLET_CYAN
    SPAWN_EFFECT_GREEN,  // BULLET_DARK_GREEN
    SPAWN_EFFECT_GREEN,  // BULLET_GREEN
    SPAWN_EFFECT_GREEN,  // BULLET_LIME
    SPAWN_EFFECT_YELLOW, // BULLET_DARK_YELLOW
    SPAWN_EFFECT_YELLOW, // BULLET_YELLOW
    SPAWN_EFFECT_YELLOW, // BULLET_ORANGE
    SPAWN_EFFECT_WHITE,  // BULLET_WHITE
];

pub static g_BulletSpawnEffects8Colors: [i16; 8] = [
    SPAWN_EFFECT_WHITE,  // BULLET_GRAY8
    SPAWN_EFFECT_RED,    // BULLET_RED8
    SPAWN_EFFECT_RED,    // BULLET_PURPLE8
    SPAWN_EFFECT_BLUE,   // BULLET_BLUE8
    SPAWN_EFFECT_BLUE,   // BULLET_CYAN8
    SPAWN_EFFECT_GREEN,  // BULLET_GREEN8
    SPAWN_EFFECT_YELLOW, // BULLET_YELLOW8
    SPAWN_EFFECT_WHITE,  // BULLET_WHITE8
];

pub static mut g_BulletManagerCalcChainElem: ChainElem = ChainElem::zeroed();
pub static mut g_BulletManagerDrawChainElem: ChainElem = ChainElem::zeroed();

struct BulletSpriteInfo {
    bullet: i32,
    spawnEffectFast: i32,
    spawnEffectNormal: i32,
    spawnEffectSlow: i32,
    despawnEffect: i32,
}

// g_BulletAnmScripts (BULLET_SCRIPTS_* macros expanded)
static g_BulletAnmScripts: [BulletSpriteInfo; BulletType_VALUE_COUNT] = [
    // BULLET_PELLET (tiny)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_PELLET,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_TINY_FAST,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_TINY,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_TINY_SLOW,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_TINY,
    },
    // BULLET_RING_BALL (small)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_RING_BALL,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_SMALL_FAST,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_SMALL,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_SMALL_SLOW,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_SMALL,
    },
    // BULLET_RICE (small)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_RICE,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_SMALL_FAST,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_SMALL,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_SMALL_SLOW,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_SMALL,
    },
    // BULLET_BALL (small)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_BALL,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_SMALL_FAST,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_SMALL,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_SMALL_SLOW,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_SMALL,
    },
    // BULLET_KUNAI (small)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_KUNAI,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_SMALL_FAST,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_SMALL,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_SMALL_SLOW,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_SMALL,
    },
    // BULLET_SHARD (small)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_SHARD,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_SMALL_FAST,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_SMALL,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_SMALL_SLOW,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_SMALL,
    },
    // BULLET_BIG_BALL (large)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_BIG_BALL,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_LARGE,
    },
    // BULLET_FIREBALL (medium -> large effects)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_FIREBALL,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_LARGE,
    },
    // BULLET_DAGGER (large)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_DAGGER,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_LARGE,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_LARGE,
    },
    // BULLET_BUBBLE (huge)
    BulletSpriteInfo {
        bullet: ANM_SCRIPT_BULLET_BUBBLE,
        spawnEffectFast: ANM_SCRIPT_BULLET_SPAWN_HUGE,
        spawnEffectNormal: ANM_SCRIPT_BULLET_SPAWN_HUGE,
        spawnEffectSlow: ANM_SCRIPT_BULLET_SPAWN_HUGE,
        despawnEffect: ANM_SCRIPT_BULLET_DESPAWN_HUGE,
    },
];

pub struct BulletManager {
    pub bulletTemplates: [BulletBase; MAX_ENEMY_BULLET_TYPES],
    pub bullets: [Bullet; MAX_ENEMY_BULLETS],
    pub lasers: [Laser; MAX_ENEMY_LASERS],
    pub nextBulletIndex: i32,
    pub bulletCount: i32,
    pub time: ZunTimer,
    pub bulletAnmPath: *const c_char,
}

impl BulletManager {
    pub fn new() -> BulletManager {
        let mut mgr: BulletManager = unsafe { core::mem::zeroed() };
        mgr.Reset();
        mgr
    }

    pub fn Reset(&mut self) {
        // ZERO_MEMORY(this)
        unsafe {
            core::ptr::write_bytes(self as *mut BulletManager, 0, 1);
        }
    }
}

pub static mut g_BulletManager: BulletManager = unsafe { core::mem::zeroed() };

// ---------------------------------------------------------------------------
// BulletManager.cpp methods
// ---------------------------------------------------------------------------

impl BulletManager {
    pub unsafe fn SpawnSingleBullet(
        &mut self,
        bulletProps: *mut EnemyShooter,
        bulletIdx1: i32,
        bulletIdx2: i32,
        angle: f32,
    ) -> u32 {
        let mut i: i32 = 0;
        let base_bullets = self.bullets.as_mut_ptr();
        let mut bullet_idx = self.nextBulletIndex as usize;
        let mut found = false;
        while i < MAX_ENEMY_BULLETS as i32 {
            self.nextBulletIndex += 1;
            if self.nextBulletIndex >= MAX_ENEMY_BULLETS as i32 {
                self.nextBulletIndex = 0;
            }
            if self.bullets[bullet_idx].state != BULLET_STATE_INACTIVE {
                bullet_idx = if self.nextBulletIndex == 0 {
                    0
                } else {
                    bullet_idx + 1
                };
                i += 1;
                continue;
            }
            found = true;
            break;
        }
        if !found {
            return 1;
        }
        let bullet: *mut Bullet = base_bullets.add(bullet_idx);

        let mut bulletAngle: f32 = 0.0;
        let mut bulletSpeed: f32 = (*bulletProps).speed1
            - ((*bulletProps).speed1 - (*bulletProps).speed2) * (bulletIdx2 as f32)
                / ((*bulletProps).count2 as f32);
        match (*bulletProps).aimMode {
            BULLET_FAN_AIMED | BULLET_FAN => {
                if ((*bulletProps).count1 & 1) != 0 {
                    bulletAngle += (((bulletIdx1 + 1) / 2) as f32) * (*bulletProps).angle2;
                } else {
                    bulletAngle +=
                        ((bulletIdx1 / 2) as f32) * (*bulletProps).angle2 + (*bulletProps).angle2 * 0.5;
                }

                if (bulletIdx1 & 1) != 0 {
                    bulletAngle *= -1.0;
                }

                if (*bulletProps).aimMode == BULLET_FAN_AIMED {
                    bulletAngle += angle;
                }

                bulletAngle += (*bulletProps).angle1;
            }
            BULLET_CIRCLE_AIMED | BULLET_CIRCLE => {
                if (*bulletProps).aimMode == BULLET_CIRCLE_AIMED {
                    bulletAngle += angle;
                }
                bulletAngle +=
                    (bulletIdx1 as f32) * ZUN_2PI / ((*bulletProps).count1 as f32);
                bulletAngle +=
                    (bulletIdx2 as f32) * (*bulletProps).angle2 + (*bulletProps).angle1;
            }
            BULLET_OFFSET_CIRCLE_AIMED | BULLET_OFFSET_CIRCLE => {
                if (*bulletProps).aimMode == BULLET_OFFSET_CIRCLE_AIMED {
                    bulletAngle += angle;
                }
                bulletAngle += ZUN_PI / ((*bulletProps).count1 as f32);
                bulletAngle +=
                    (bulletIdx1 as f32) * ZUN_2PI / ((*bulletProps).count1 as f32);
                bulletAngle += (*bulletProps).angle1;
            }
            BULLET_RANDOM_ANGLE => {
                bulletAngle = g_Rng.GetRandomF32InRange((*bulletProps).angle1 - (*bulletProps).angle2)
                    + (*bulletProps).angle2;
            }
            BULLET_RANDOM_SPEED => {
                bulletSpeed = g_Rng
                    .GetRandomF32InRange((*bulletProps).speed1 - (*bulletProps).speed2)
                    + (*bulletProps).speed2;
                bulletAngle +=
                    (bulletIdx1 as f32) * ZUN_2PI / ((*bulletProps).count1 as f32);
                bulletAngle +=
                    (bulletIdx2 as f32) * (*bulletProps).angle2 + (*bulletProps).angle1;
            }
            BULLET_RANDOM => {
                bulletAngle = g_Rng.GetRandomF32InRange((*bulletProps).angle1 - (*bulletProps).angle2)
                    + (*bulletProps).angle2;
                bulletSpeed = g_Rng
                    .GetRandomF32InRange((*bulletProps).speed1 - (*bulletProps).speed2)
                    + (*bulletProps).speed2;
            }
            _ => {}
        }

        (*bullet).state = BULLET_STATE_FIRED;
        (*bullet).unk_5c2 = 1;
        (*bullet).speed = bulletSpeed;
        (*bullet).angle = ReduceAngle(bulletAngle);
        (*bullet).pos = (*bulletProps).position;
        (*bullet).pos.z = 0.1;
        sincosmul(&mut (*bullet).velocity, (*bullet).angle, bulletSpeed);
        (*bullet).exFlags = (*bulletProps).flags as u16;
        (*bullet).color = (*bulletProps).color;
        let templates = self.bulletTemplates.as_ptr();
        let spriteIdx = (*bulletProps).sprite as usize;
        let template = &*templates.add(spriteIdx);
        (*bullet).vm = template.vm;
        (*bullet).despawnEffect = template.despawnEffect;
        (*bullet).grazeSize = template.grazeSize;
        (*bullet).unk_55c = template.unk_55c;
        (*bullet).height = template.height;

        let colorIdx = (*bulletProps).color as usize;
        if ((*bullet).exFlags as u32 & EX_SPAWN_EFFECT_SHORT) != 0 {
            (*bullet).spawnEffectFast = template.spawnEffectFast;
            let vmHeight = (*(*bullet).vm.sprite).height;
            if vmHeight <= BULLET_SIZE_SMALL {
                let sprite = (*bullet).spawnEffectFast.spriteId as i32
                    + g_BulletSpawnEffects16Colors[colorIdx] as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectFast, sprite);
            } else if vmHeight <= BULLET_SIZE_LARGE {
                if (*bullet).vm.scriptId as i32 != ANM_SCRIPT_BULLET_FIREBALL {
                    let sprite = (*bullet).spawnEffectFast.spriteId as i32
                        + g_BulletSpawnEffects8Colors[colorIdx] as i32;
                    (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectFast, sprite);
                } else {
                    let sprite = (*bullet).spawnEffectFast.spriteId as i32
                        + SPAWN_EFFECT_RED as i32;
                    (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectFast, sprite);
                }
            } else {
                let sprite = (*bullet).spawnEffectFast.spriteId as i32
                    + (*bulletProps).color as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectFast, sprite);
            }
            (*bullet).state = BULLET_STATE_SPAWNING_FAST;
        } else if ((*bullet).exFlags as u32 & EX_SPAWN_EFFECT) != 0 {
            (*bullet).spawnEffectNormal = template.spawnEffectNormal;
            let vmHeight = (*(*bullet).vm.sprite).height;
            if vmHeight <= BULLET_SIZE_SMALL {
                let sprite = (*bullet).spawnEffectNormal.spriteId as i32
                    + g_BulletSpawnEffects16Colors[colorIdx] as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectNormal, sprite);
            } else if vmHeight <= BULLET_SIZE_LARGE {
                if (*bullet).vm.scriptId as i32 != ANM_SCRIPT_BULLET_FIREBALL {
                    let sprite = (*bullet).spawnEffectNormal.spriteId as i32
                        + g_BulletSpawnEffects8Colors[colorIdx] as i32;
                    (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectNormal, sprite);
                } else {
                    let sprite = (*bullet).spawnEffectNormal.spriteId as i32
                        + SPAWN_EFFECT_RED as i32;
                    (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectNormal, sprite);
                }
            } else {
                let sprite = (*bullet).spawnEffectNormal.spriteId as i32
                    + (*bulletProps).color as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectNormal, sprite);
            }
            (*bullet).state = BULLET_STATE_SPAWNING_NORMAL;
        } else if ((*bullet).exFlags as u32 & EX_SPAWN_EFFECT_LONG) != 0 {
            (*bullet).spawnEffectSlow = template.spawnEffectSlow;
            let vmHeight = (*(*bullet).vm.sprite).height;
            if vmHeight <= BULLET_SIZE_SMALL {
                let sprite = (*bullet).spawnEffectSlow.spriteId as i32
                    + g_BulletSpawnEffects16Colors[colorIdx] as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectSlow, sprite);
            } else if vmHeight <= BULLET_SIZE_LARGE {
                if (*bullet).vm.scriptId as i32 != ANM_SCRIPT_BULLET_FIREBALL {
                    let sprite = (*bullet).spawnEffectSlow.spriteId as i32
                        + g_BulletSpawnEffects8Colors[colorIdx] as i32;
                    (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectSlow, sprite);
                } else {
                    let sprite = (*bullet).spawnEffectSlow.spriteId as i32
                        + SPAWN_EFFECT_RED as i32;
                    (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectSlow, sprite);
                }
            } else {
                let sprite = (*bullet).spawnEffectSlow.spriteId as i32
                    + (*bulletProps).color as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).spawnEffectSlow, sprite);
            }

            (*bullet).state = BULLET_STATE_SPAWNING_SLOW;
        }
        let vmSprite = (*bullet).vm.spriteId as i32 + (*bulletProps).color as i32;
        (*g_AnmManager).SetSprite(&mut (*bullet).vm, vmSprite);

        let vmHeight = (*(*bullet).vm.sprite).height;
        if vmHeight <= BULLET_SIZE_SMALL {
            let sprite = (*bullet).despawnEffect.spriteId as i32
                + g_BulletSpawnEffects16Colors[colorIdx] as i32;
            (*g_AnmManager).SetSprite(&mut (*bullet).despawnEffect, sprite);
        } else if vmHeight <= BULLET_SIZE_LARGE {
            if (*bullet).vm.scriptId as i32 != ANM_SCRIPT_BULLET_FIREBALL {
                let sprite = (*bullet).despawnEffect.spriteId as i32
                    + g_BulletSpawnEffects8Colors[colorIdx] as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).despawnEffect, sprite);
            } else {
                let sprite =
                    (*bullet).despawnEffect.spriteId as i32 + SPAWN_EFFECT_RED as i32;
                (*g_AnmManager).SetSprite(&mut (*bullet).despawnEffect, sprite);
            }
        } else {
            let sprite =
                (*bullet).despawnEffect.spriteId as i32 + (*bulletProps).color as i32;
            (*g_AnmManager).SetSprite(&mut (*bullet).despawnEffect, sprite);
        }

        if ((*bullet).exFlags as u32 & EX_ACCELERATION) != 0 {
            if (*bulletProps).exFloats[1] <= FLOAT_NOT_SET_VAL {
                sincosmul(
                    &mut (*bullet).exAcceleration,
                    bulletAngle,
                    (*bulletProps).exFloats[0],
                );
            } else {
                sincosmul(
                    &mut (*bullet).exAcceleration,
                    (*bulletProps).exFloats[1],
                    (*bulletProps).exFloats[0],
                );
            }

            if (*bulletProps).exInts[0] > 0 {
                (*bullet).exDuration = (*bulletProps).exInts[0];
            } else {
                (*bullet).exDuration = 99999;
            }

            (*bullet).exAcceleration.z = 0.0;
        } else if ((*bullet).exFlags as u32 & EX_VELOCITY) != 0 {
            (*bullet).exVelocity = (*bulletProps).exFloats[0];
            (*bullet).exAngularVelocity = (*bulletProps).exFloats[1];
            (*bullet).exDuration = (*bulletProps).exInts[0];
        }

        if ((*bullet).exFlags as u32 & EX_ANGLE) != 0 {
            (*bullet).exAngle = (*bulletProps).exFloats[0];

            if (*bulletProps).exFloats[1] >= 0.0 {
                (*bullet).exSpeed = (*bulletProps).exFloats[1];
            } else {
                (*bullet).exSpeed = bulletSpeed;
            }

            (*bullet).exInterval = (*bulletProps).exInts[0];
            (*bullet).exCountMax = (*bulletProps).exInts[1];
            (*bullet).exCount = 0;
        }

        if ((*bullet).exFlags as u32 & EX_BOUNCE) != 0 {
            if (*bulletProps).exFloats[0] >= 0.0 {
                (*bullet).exSpeed = (*bulletProps).exFloats[0];
            } else {
                (*bullet).exSpeed = bulletSpeed;
            }

            (*bullet).exCountMax = (*bulletProps).exInts[0];
            (*bullet).exCount = 0;
        }
        0
    }

    pub unsafe fn DespawnBullets(&mut self, spawnCancelItems: BOOL) {
        let bullet_base = self.bullets.as_mut_ptr();
        for i in 0..MAX_ENEMY_BULLETS {
            let bullet = bullet_base.add(i);
            if (*bullet).state == BULLET_STATE_INACTIVE
                || (*bullet).state == BULLET_STATE_DESPAWNING
            {
                continue;
            }

            if spawnCancelItems != 0 {
                g_ItemManager.SpawnItem(
                    &mut (*bullet).pos,
                    ITEM_STAR,
                    ITEM_STATE_MAGNETED,
                );
                core::ptr::write_bytes(bullet, 0, 1);
            } else {
                (*bullet).state = BULLET_STATE_DESPAWNING;
            }
        }

        let laser_base = self.lasers.as_mut_ptr();
        for i in 0..MAX_ENEMY_LASERS {
            let laser = laser_base.add(i);
            if (*laser).inUse == 0 {
                continue;
            }

            if ((*laser).state as i32) < LASER_STATE_DESPAWNING {
                (*laser).state = LASER_STATE_DESPAWNING as u8;
                set_timer_zero(&mut (*laser).timer);

                if spawnCancelItems != 0 {
                    let mut offset = (*laser).startOffset;
                    let (sine, cosine) = sincos((*laser).angle);

                    while (*laser).endOffset > offset {
                        let mut itemPos = D3DXVECTOR3::new(
                            cosine * offset + (*laser).pos.x,
                            sine * offset + (*laser).pos.y,
                            0.0,
                        );
                        g_ItemManager.SpawnItem(
                            &mut itemPos,
                            ITEM_STAR,
                            ITEM_STATE_MAGNETED,
                        );
                        offset += 32.0;
                    }
                }
            }

            (*laser).hitboxEndDelay = 0;
        }
    }

    pub unsafe fn CancelAllBullets(&mut self) {
        self.DespawnBullets(BULLET_CANCEL);
    }

    pub unsafe fn DespawnBulletsForScore(
        &mut self,
        maxBonusScore: i32,
        spawnCancelItems: BOOL,
    ) -> i32 {
        let mut totalBonusScore: i32 = 0;
        let mut bulletScore: i32 = 2000;
        let mut awardedBullets: i32 = 0;

        let bullet_base = self.bullets.as_mut_ptr();
        for i in 0..MAX_ENEMY_BULLETS {
            let bullet = bullet_base.add(i);
            if (*bullet).state == BULLET_STATE_INACTIVE {
                continue;
            }

            if spawnCancelItems != 0 {
                g_ItemManager.SpawnItem(
                    &mut (*bullet).pos,
                    ITEM_STAR,
                    ITEM_STATE_MAGNETED,
                );
            }

            g_AsciiManager.CreateScorePopup(
                &mut (*bullet).pos,
                bulletScore,
                if bulletScore >= maxBonusScore {
                    COLOR_YELLOW
                } else {
                    COLOR_WHITE
                },
            );

            totalBonusScore += bulletScore;
            awardedBullets += 1;
            bulletScore += 10;

            if bulletScore > maxBonusScore {
                bulletScore = maxBonusScore;
            }

            (*bullet).state = BULLET_STATE_DESPAWNING;
        }

        let laser_base = self.lasers.as_mut_ptr();
        for i in 0..MAX_ENEMY_LASERS {
            let laser = laser_base.add(i);
            if (*laser).inUse == 0 {
                continue;
            }

            if ((*laser).state as i32) < LASER_STATE_DESPAWNING {
                (*laser).state = LASER_STATE_DESPAWNING as u8;
                set_timer_zero(&mut (*laser).timer);

                if spawnCancelItems != 0 {
                    // BUILT_SINCE(101): the laser's item spawns at the laser's position.
                    g_ItemManager.SpawnItem(
                        &mut (*laser).pos,
                        ITEM_STAR,
                        ITEM_STATE_MAGNETED,
                    );
                    let mut offset = (*laser).startOffset;
                    let (sine, cosine) = sincos((*laser).angle);

                    while (*laser).endOffset > offset {
                        let mut itemPos = D3DXVECTOR3::new(
                            cosine * offset + (*laser).pos.x,
                            sine * offset + (*laser).pos.y,
                            0.0,
                        );
                        g_ItemManager.SpawnItem(
                            &mut itemPos,
                            ITEM_STAR,
                            ITEM_STATE_MAGNETED,
                        );
                        offset += 32.0;
                    }
                }
            }

            (*laser).hitboxEndDelay = 0;
        }

        g_GameManager.AddScore(totalBonusScore);

        if totalBonusScore != 0 {
            g_Gui.ShowBonusScore(totalBonusScore as u32);
        }

        totalBonusScore
    }

    pub unsafe fn SpawnBulletPattern(&mut self, bulletProps: *mut EnemyShooter) -> ZunResult {
        let angle = g_Player.AngleToPlayer(&mut (*bulletProps).position);
        'out: for idx1 in 0..(*bulletProps).count2 as i32 {
            for idx2 in 0..(*bulletProps).count1 as i32 {
                if self.SpawnSingleBullet(bulletProps, idx2, idx1, angle) != 0 {
                    break 'out;
                }
            }
        }

        if ((*bulletProps).flags & EX_SPAWN_SOUND) != 0 {
            g_SoundPlayer.PlaySoundId((*bulletProps).shootSfx);
        }
        ZUN_SUCCESS
    }

    pub unsafe fn SpawnLaserPattern(&mut self, bulletProps: *mut EnemyShooter) -> *mut Laser {
        let base = self.lasers.as_mut_ptr();
        let mut laser = base;
        let mut i: i32 = 0;
        while i < MAX_ENEMY_LASERS as i32 {
            if (*laser).inUse != 0 {
                laser = laser.add(1);
                i += 1;
                continue;
            }

            (*g_AnmManager).SetScript(
                &mut (*laser).vm,
                (*bulletProps).sprite as i32 + ANM_SCRIPT_BULLET_LINE_LASER,
            );
            let sprite = (*laser).vm.spriteId as i32 + (*bulletProps).color as i32;
            (*g_AnmManager).SetSprite(&mut (*laser).vm, sprite);

            let glowSprite = g_BulletSpawnEffects16Colors[(*bulletProps).color as usize] as i32
                + ANM_SPRITE_BULLET_SPAWN_BIG_BALL;
            (*g_AnmManager).SetNewSprite(&mut (*laser).baseGlowVm, glowSprite);

            (*laser).baseGlowVm.flags.blendMode = AnmBlendMode_Additive as u32;
            (*laser).pos = (*bulletProps).position;
            (*laser).color = (*bulletProps).color;
            (*laser).inUse = TRUE;
            (*laser).angle = (*bulletProps).angle1;

            if (*bulletProps).aimMode == LASER_AIMED {
                (*laser).angle += g_Player.AngleToPlayer(&mut (*bulletProps).position);
            }

            (*laser).flags = (*bulletProps).flags as u16;
            set_timer_zero(&mut (*laser).timer);
            (*laser).startOffset = (*bulletProps).startOffset;
            (*laser).endOffset = (*bulletProps).endOffset;
            (*laser).maxLength = (*bulletProps).maxLength;
            (*laser).maxWidth = (*bulletProps).maxWidth;
            (*laser).speed = (*bulletProps).speed1;
            (*laser).startTime = (*bulletProps).startTime;
            (*laser).duration = (*bulletProps).duration;
            (*laser).despawnDuration = (*bulletProps).despawnDuration;
            (*laser).hitboxStartTime = (*bulletProps).hitboxStartTime;
            (*laser).hitboxEndDelay = (*bulletProps).hitboxEndDelay;

            if (*laser).startTime == 0 {
                (*laser).state = LASER_STATE_ACTIVE as u8;
            } else {
                (*laser).state = LASER_STATE_START_DELAY as u8;
            }
            break;
        }
        laser
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

const LASER_GRAZE_RATE: i32 = 12;

pub unsafe extern "C" fn BulletManager_OnUpdate(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut BulletManager;

    if g_GameManager.isTimeStopped != 0 {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }

    g_ItemManager.OnUpdate();

    (*mgr).bulletCount = 0;

    let bullet_base = (*mgr).bullets.as_mut_ptr();
    for bi in 0..MAX_ENEMY_BULLETS {
        let curBullet = bullet_base.add(bi);
        if (*curBullet).state == BULLET_STATE_INACTIVE {
            continue;
        }

        (*mgr).bulletCount += 1;
        match (*curBullet).state {
            BULLET_STATE_SPAWNING_FAST => {
                (*curBullet).pos +=
                    (*curBullet).velocity / 2.0 * g_Supervisor.gameSpeed;
                if (*g_AnmManager).RunAnm(&mut (*curBullet).spawnEffectFast)
                    == SCRIPT_RUNNING
                {
                    (*curBullet).timer.Tick();
                    continue;
                }
                (*curBullet).state = BULLET_STATE_FIRED;
                set_timer_zero(&mut (*curBullet).timer);
                // fallthrough to FIRED
            }
            BULLET_STATE_SPAWNING_NORMAL => {
                (*curBullet).pos +=
                    (*curBullet).velocity / 2.5 * g_Supervisor.gameSpeed;
                if (*g_AnmManager).RunAnm(&mut (*curBullet).spawnEffectNormal)
                    == SCRIPT_RUNNING
                {
                    (*curBullet).timer.Tick();
                    continue;
                }
                (*curBullet).state = BULLET_STATE_FIRED;
                set_timer_zero(&mut (*curBullet).timer);
                // fallthrough to FIRED
            }
            BULLET_STATE_SPAWNING_SLOW => {
                (*curBullet).pos +=
                    (*curBullet).velocity / 3.0 * g_Supervisor.gameSpeed;
                if (*g_AnmManager).RunAnm(&mut (*curBullet).spawnEffectSlow)
                    == SCRIPT_RUNNING
                {
                    (*curBullet).timer.Tick();
                    continue;
                }
                (*curBullet).state = BULLET_STATE_FIRED;
                set_timer_zero(&mut (*curBullet).timer);
                // fallthrough to FIRED
            }
            BULLET_STATE_FIRED => {
                // handled below
            }
            BULLET_STATE_DESPAWNING => {
                (*curBullet).pos +=
                    (*curBullet).velocity / 2.0 * g_Supervisor.gameSpeed;
                if (*g_AnmManager).RunAnm(&mut (*curBullet).despawnEffect)
                    != SCRIPT_RUNNING
                {
                    core::ptr::write_bytes(curBullet, 0, 1);
                    continue;
                }
                (*curBullet).timer.Tick();
                continue;
            }
            _ => {
                (*curBullet).timer.Tick();
                continue;
            }
        }

        // BULLET_STATE_FIRED
        let mut bulletSpeed: f32 = 0.0;
        if (*curBullet).exFlags != 0 {
            if ((*curBullet).exFlags as u32 & EX_SPEEDUP) != 0 {
                if (*curBullet).timer.current <= 16 {
                    bulletSpeed = RAMP_DOWN(5.0, (*curBullet).timer.current as f32, 16.0);
                    sincosmul(
                        &mut (*curBullet).velocity,
                        (*curBullet).angle,
                        bulletSpeed + (*curBullet).speed,
                    );
                } else {
                    (*curBullet).exFlags ^= EX_SPEEDUP as u16;
                }
            } else if ((*curBullet).exFlags as u32 & EX_ACCELERATION) != 0 {
                if (*curBullet).timer.current >= (*curBullet).exDuration {
                    (*curBullet).exFlags &= !(EX_ACCELERATION as u16);
                } else {
                    (*curBullet).velocity +=
                        (*curBullet).exAcceleration * g_Supervisor.gameSpeed;
                    (*curBullet).angle = (*curBullet)
                        .velocity
                        .y
                        .atan2((*curBullet).velocity.x);
                }
            } else if ((*curBullet).exFlags as u32 & EX_VELOCITY) != 0 {
                if (*curBullet).timer.current >= (*curBullet).exDuration {
                    (*curBullet).exFlags &= !(EX_VELOCITY as u16);
                } else {
                    (*curBullet).angle = ReduceAngleAdd(
                        (*curBullet).angle,
                        (*curBullet).exAngularVelocity * g_Supervisor.gameSpeed,
                    );
                    (*curBullet).speed +=
                        (*curBullet).exVelocity * g_Supervisor.gameSpeed;
                    sincosmul(
                        &mut (*curBullet).velocity,
                        (*curBullet).angle,
                        (*curBullet).speed,
                    );
                }
            }
            if ((*curBullet).exFlags as u32 & EX_ANGLE_ADD) != 0 {
                if (*curBullet).timer.current
                    >= (*curBullet).exInterval * ((*curBullet).exCount + 1)
                {
                    (*curBullet).exCount += 1;
                    if (*curBullet).exCount >= (*curBullet).exCountMax {
                        (*curBullet).exFlags &= !(EX_ANGLE_ADD as u16);
                    }

                    (*curBullet).angle = (*curBullet).angle + (*curBullet).exAngle;
                    (*curBullet).speed = (*curBullet).exSpeed;
                    bulletSpeed = (*curBullet).speed;
                } else {
                    bulletSpeed = RAMP_DOWN(
                        (*curBullet).speed,
                        (*curBullet).timer.current as f32
                            - ((*curBullet).exInterval * (*curBullet).exCount) as f32,
                        (*curBullet).exInterval as f32,
                    );
                }

                sincosmul(
                    &mut (*curBullet).velocity,
                    (*curBullet).angle,
                    bulletSpeed,
                );
            } else if ((*curBullet).exFlags as u32 & EX_ANGLE_SET) != 0 {
                if (*curBullet).timer.current
                    >= (*curBullet).exInterval * ((*curBullet).exCount + 1)
                {
                    (*curBullet).exCount += 1;
                    if (*curBullet).exCount >= (*curBullet).exCountMax {
                        (*curBullet).exFlags &= !(EX_ANGLE_SET as u16);
                    }

                    (*curBullet).angle = (*curBullet).exAngle;
                    (*curBullet).speed = (*curBullet).exSpeed;
                    bulletSpeed = (*curBullet).speed;
                } else {
                    bulletSpeed = RAMP_DOWN(
                        (*curBullet).speed,
                        (*curBullet).timer.current as f32
                            - ((*curBullet).exInterval * (*curBullet).exCount) as f32,
                        (*curBullet).exInterval as f32,
                    );
                }

                sincosmul(
                    &mut (*curBullet).velocity,
                    (*curBullet).angle,
                    bulletSpeed,
                );
            } else if ((*curBullet).exFlags as u32 & EX_ANGLE_PLAYER) != 0 {
                if (*curBullet).timer.current
                    >= (*curBullet).exInterval * ((*curBullet).exCount + 1)
                {
                    (*curBullet).exCount += 1;
                    if (*curBullet).exCount >= (*curBullet).exCountMax {
                        (*curBullet).exFlags &= !(EX_ANGLE_PLAYER as u16);
                    }

                    (*curBullet).angle = g_Player.AngleToPlayer(&mut (*curBullet).pos)
                        + (*curBullet).exAngle;
                    (*curBullet).speed = (*curBullet).exSpeed;
                    bulletSpeed = (*curBullet).speed;
                } else {
                    bulletSpeed = RAMP_DOWN(
                        (*curBullet).speed,
                        (*curBullet).timer.current as f32
                            - ((*curBullet).exInterval * (*curBullet).exCount) as f32,
                        (*curBullet).exInterval as f32,
                    );
                }
                sincosmul(
                    &mut (*curBullet).velocity,
                    (*curBullet).angle,
                    bulletSpeed,
                );
            } else if ((*curBullet).exFlags as u32 & EX_BOUNCE_TBLR) != 0 {
                let spriteW = (*(*curBullet).vm.sprite).width;
                let spriteH = (*(*curBullet).vm.sprite).height;
                if g_GameManager.IsInBounds(
                    (*curBullet).pos.x,
                    (*curBullet).pos.y,
                    spriteW,
                    spriteH,
                ) == 0
                {
                    if (*curBullet).pos.x < GAME_REGION_LEFT
                        || (*curBullet).pos.x >= GAME_REGION_RIGHT
                    {
                        (*curBullet).angle = -(*curBullet).angle - ZUN_PI;
                        (*curBullet).angle = ReduceAngle((*curBullet).angle);
                    }

                    if (*curBullet).pos.y < GAME_REGION_TOP
                        || (*curBullet).pos.y >= GAME_REGION_BOTTOM
                    {
                        (*curBullet).angle = -(*curBullet).angle;
                    }

                    (*curBullet).speed = (*curBullet).exSpeed;
                    bulletSpeed = (*curBullet).speed;
                    sincosmul(
                        &mut (*curBullet).velocity,
                        (*curBullet).angle,
                        bulletSpeed,
                    );

                    (*curBullet).exCount += 1;
                    if (*curBullet).exCount >= (*curBullet).exCountMax {
                        (*curBullet).exFlags &= !(EX_BOUNCE_TBLR as u16);
                    }
                }
            } else if ((*curBullet).exFlags as u32 & EX_BOUNCE_TLR) != 0 {
                let spriteW = (*(*curBullet).vm.sprite).width;
                let spriteH = (*(*curBullet).vm.sprite).height;
                if g_GameManager.IsInBounds(
                    (*curBullet).pos.x,
                    (*curBullet).pos.y,
                    spriteW,
                    spriteH,
                ) == 0
                {
                    if (*curBullet).pos.x < GAME_REGION_LEFT
                        || (*curBullet).pos.x >= GAME_REGION_RIGHT
                    {
                        (*curBullet).angle = -(*curBullet).angle - ZUN_PI;
                        (*curBullet).angle = ReduceAngle((*curBullet).angle);
                    }

                    if (*curBullet).pos.y < GAME_REGION_TOP {
                        (*curBullet).angle = -(*curBullet).angle;
                    }

                    (*curBullet).speed = (*curBullet).exSpeed;
                    bulletSpeed = (*curBullet).speed;
                    sincosmul(
                        &mut (*curBullet).velocity,
                        (*curBullet).angle,
                        bulletSpeed,
                    );

                    (*curBullet).exCount += 1;
                    if (*curBullet).exCount >= (*curBullet).exCountMax {
                        (*curBullet).exFlags &= !(EX_BOUNCE_TLR as u16);
                    }
                }
            }
        }

        (*curBullet).pos += (*curBullet).velocity * g_Supervisor.gameSpeed;
        {
            let spriteW = (*(*curBullet).vm.sprite).width;
            let spriteH = (*(*curBullet).vm.sprite).height;
            if g_GameManager.IsInBounds(
                (*curBullet).pos.x,
                (*curBullet).pos.y,
                spriteW,
                spriteH,
            ) == 0
            {
                // If any of these ex are set the bullet could *maybe* come back
                // inbounds, so give it a bit of leniency for being offscreen.
                if (((*curBullet).exFlags as u32
                    & (EX_ANGLE_ADD
                        | EX_ANGLE_SET
                        | EX_ANGLE_PLAYER
                        | EX_BOUNCE_TBLR
                        | EX_BOUNCE_TLR))
                    == 0)
                    && (*curBullet).outOfBoundsTime == 0
                {
                    core::ptr::write_bytes(curBullet, 0, 1);
                    continue;
                } else {
                    (*curBullet).outOfBoundsTime =
                        (*curBullet).outOfBoundsTime.wrapping_add(1);
                    if (*curBullet).outOfBoundsTime >= 256 {
                        core::ptr::write_bytes(curBullet, 0, 1);
                        continue;
                    }
                }
            } else {
                (*curBullet).outOfBoundsTime = 0;
            }
        }

        if (*curBullet).isGrazed == 0 {
            let checkResult =
                g_Player.CheckGraze(&mut (*curBullet).pos, &mut (*curBullet).grazeSize);

            if checkResult == GRAZE_TRUE {
                (*curBullet).isGrazed = 1;
                // goto bulletGrazed
                let checkResult2 = g_Player
                    .CheckCollision(&mut (*curBullet).pos, &mut (*curBullet).grazeSize);
                if checkResult2 != COLLISION_NONE {
                    (*curBullet).state = BULLET_STATE_DESPAWNING;
                    if checkResult2 == COLLISION_GRAZE {
                        g_ItemManager.SpawnItem(
                            &mut (*curBullet).pos,
                            ITEM_STAR,
                            ITEM_STATE_MAGNETED,
                        );
                    }
                }
            } else if checkResult == CANCELED_BY_BOMB {
                (*curBullet).state = BULLET_STATE_DESPAWNING;
                g_ItemManager.SpawnItem(
                    &mut (*curBullet).pos,
                    ITEM_STAR,
                    ITEM_STATE_MAGNETED,
                );
            }
        } else if (*curBullet).isGrazed == 1 {
            // bulletGrazed:
            let checkResult =
                g_Player.CheckCollision(&mut (*curBullet).pos, &mut (*curBullet).grazeSize);
            if checkResult != COLLISION_NONE {
                (*curBullet).state = BULLET_STATE_DESPAWNING;
                if checkResult == COLLISION_GRAZE {
                    g_ItemManager.SpawnItem(
                        &mut (*curBullet).pos,
                        ITEM_STAR,
                        ITEM_STATE_MAGNETED,
                    );
                }
            }
        }
        (*g_AnmManager).RunAnm(&mut (*curBullet).vm);
        (*curBullet).timer.Tick();
    }

    let laser_base = (*mgr).lasers.as_mut_ptr();

    let mut laserSize = D3DXVECTOR3::zero();
    let mut laserCenter = D3DXVECTOR3::zero();
    let mut size: f32 = 0.0;
    let mut laserAlpha: i32;

    for li in 0..MAX_ENEMY_LASERS {
        let curLaser = laser_base.add(li);
        if (*curLaser).inUse == 0 {
            continue;
        }

        (*curLaser).endOffset += (*curLaser).speed * g_Supervisor.gameSpeed;

        if (*curLaser).maxLength < LASER_LENGTH(curLaser) {
            (*curLaser).startOffset = (*curLaser).endOffset - (*curLaser).maxLength;
        }

        if (*curLaser).startOffset < 0.0 {
            (*curLaser).startOffset = 0.0;
        }

        laserSize.y = (*curLaser).maxWidth / 2.0;
        laserSize.x = LASER_LENGTH(curLaser);
        laserCenter.x =
            (*curLaser).pos.x + ((*curLaser).startOffset + LASER_LENGTH(curLaser) / 2.0);
        laserCenter.y = (*curLaser).pos.y;
        (*curLaser).vm.scaleX =
            (*curLaser).maxWidth / (*(*curLaser).vm.sprite).width;
        size = LASER_LENGTH(curLaser);
        (*curLaser).vm.scaleY = size / (*(*curLaser).vm.sprite).height;
        (*curLaser).vm.rotation.z = ZUN_HALF_PI - (*curLaser).angle;

        let mut skip_laser_post = false;
        'laser_step: {
            if (*curLaser).state as i32 == LASER_STATE_START_DELAY {
                if ((*curLaser).flags as u32 & LASER_FLAG_FADE_IN_OUT) != 0 {
                    laserAlpha = RAMP_UP(
                        255.0,
                        (*curLaser).timer.current as f32,
                        (*curLaser).startTime as f32,
                    ) as i32;

                    if laserAlpha > 255 {
                        laserAlpha = 255;
                    }

                    // BUG (kept): overwrites the entire color with black.
                    (*curLaser).vm.color =
                        ((laserAlpha as u32) << COLOR_ALPHA_SHIFT) as D3DCOLOR;
                } else {
                    let res = if (*curLaser).startTime > 30 {
                        30
                    } else {
                        (*curLaser).startTime
                    };
                    if (*curLaser).startTime - res < (*curLaser).timer.current {
                        size = RAMP_UP(
                            (*curLaser).maxWidth,
                            (*curLaser).timer.current as f32,
                            (*curLaser).startTime as f32,
                        );
                    } else {
                        size = 1.2;
                    }

                    (*curLaser).vm.scaleX = size / 16.0;
                    // Bug (kept): laserSize.x instead of laserSize.y.
                    laserSize.x = size / 2.0;
                }

                if (*curLaser).timer.current >= (*curLaser).hitboxStartTime {
                    let canGraze =
                        (((*curLaser).timer.current % LASER_GRAZE_RATE) == 0) as BOOL;
                    g_Player.CalcLaserHitbox(
                        &mut laserCenter,
                        &mut laserSize,
                        &mut (*curLaser).pos,
                        (*curLaser).angle,
                        canGraze,
                    );
                }

                if (*curLaser).timer.current < (*curLaser).startTime {
                    break 'laser_step;
                }

                set_timer_zero(&mut (*curLaser).timer);
                (*curLaser).state += 1;
                // fallthrough to ACTIVE
            }

            if (*curLaser).state as i32 == LASER_STATE_ACTIVE {
                let canGraze =
                    (((*curLaser).timer.current % LASER_GRAZE_RATE) == 0) as BOOL;
                g_Player.CalcLaserHitbox(
                    &mut laserCenter,
                    &mut laserSize,
                    &mut (*curLaser).pos,
                    (*curLaser).angle,
                    canGraze,
                );

                if (*curLaser).timer.current < (*curLaser).duration {
                    break 'laser_step;
                }

                set_timer_zero(&mut (*curLaser).timer);
                (*curLaser).state += 1;

                if (*curLaser).despawnDuration == 0 {
                    (*curLaser).inUse = FALSE;
                    skip_laser_post = true;
                    break 'laser_step;
                }
                // fallthrough to DESPAWNING
            }

            if (*curLaser).state as i32 == LASER_STATE_DESPAWNING {
                if ((*curLaser).flags as u32 & LASER_FLAG_FADE_IN_OUT) != 0 {
                    // BUG (kept): replays fading in rather than fading out.
                    laserAlpha = RAMP_UP(
                        255.0,
                        (*curLaser).timer.current as f32,
                        (*curLaser).startTime as f32,
                    ) as i32;

                    if laserAlpha > 255 {
                        laserAlpha = 255;
                    }

                    // BUG (kept): overwrites the entire color with black.
                    (*curLaser).vm.color =
                        ((laserAlpha as u32) << COLOR_ALPHA_SHIFT) as D3DCOLOR;
                } else if (*curLaser).despawnDuration > 0 {
                    size = RAMP_DOWN(
                        (*curLaser).maxWidth,
                        (*curLaser).timer.current as f32,
                        (*curLaser).despawnDuration as f32,
                    );
                    (*curLaser).vm.scaleX = size / 16.0;
                    // Bug (kept): laserSize.x instead of laserSize.y.
                    laserSize.x = size / 2.0;
                }

                if (*curLaser).timer.current < (*curLaser).hitboxEndDelay {
                    let canGraze =
                        (((*curLaser).timer.current % LASER_GRAZE_RATE) == 0) as BOOL;
                    g_Player.CalcLaserHitbox(
                        &mut laserCenter,
                        &mut laserSize,
                        &mut (*curLaser).pos,
                        (*curLaser).angle,
                        canGraze,
                    );
                }

                if (*curLaser).timer.current < (*curLaser).despawnDuration {
                    break 'laser_step;
                }

                (*curLaser).inUse = FALSE;
                skip_laser_post = true;
                break 'laser_step;
            }
        }
        if skip_laser_post {
            continue;
        }

        if (*curLaser).startOffset >= GAME_WINDOW_WIDTH as f32 {
            (*curLaser).inUse = FALSE;
        }

        (*curLaser).timer.Tick();
        (*g_AnmManager).RunAnm(&mut (*curLaser).vm);
    }

    (*mgr).time.Tick();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe fn DrawBullet(bullet: *mut Bullet) {
    let state = (*bullet).state;
    let anmVm: *mut AnmVm = if state == BULLET_STATE_SPAWNING_FAST {
        &mut (*bullet).spawnEffectFast
    } else if state == BULLET_STATE_SPAWNING_NORMAL {
        &mut (*bullet).spawnEffectNormal
    } else if state == BULLET_STATE_SPAWNING_SLOW {
        &mut (*bullet).spawnEffectSlow
    } else if state == BULLET_STATE_DESPAWNING {
        &mut (*bullet).despawnEffect
    } else {
        &mut (*bullet).vm
    };

    (*anmVm).pos.x = (*bullet).pos.x;
    (*anmVm).pos.y = (*bullet).pos.y;
    (*anmVm).pos.z = 0.0;
    (*anmVm).color = COLOR_COMBINE_ALPHA(COLOR_WHITE, (*anmVm).color);

    if (*anmVm).autoRotate != AnmAutoRotate_Off {
        (*anmVm).rotation.z = ZUN_HALF_PI - (*bullet).angle;
    }

    (*g_AnmManager).Draw3D(anmVm);
}

unsafe fn DrawBulletNoHwVertex(bullet: *mut Bullet) {
    let state = (*bullet).state;
    let anmVm: *mut AnmVm = if state == BULLET_STATE_SPAWNING_FAST {
        &mut (*bullet).spawnEffectFast
    } else if state == BULLET_STATE_SPAWNING_NORMAL {
        &mut (*bullet).spawnEffectNormal
    } else if state == BULLET_STATE_SPAWNING_SLOW {
        &mut (*bullet).spawnEffectSlow
    } else if state == BULLET_STATE_DESPAWNING {
        &mut (*bullet).despawnEffect
    } else {
        &mut (*bullet).vm
    };

    (*anmVm).pos.x = g_GameManager.gameRegionPosition.x + (*bullet).pos.x;
    (*anmVm).pos.y = g_GameManager.gameRegionPosition.y + (*bullet).pos.y;
    (*anmVm).pos.z = 0.0;
    (*anmVm).color = COLOR_COMBINE_ALPHA(COLOR_WHITE, (*anmVm).color);

    if (*anmVm).autoRotate != AnmAutoRotate_Off {
        (*anmVm).rotation.z = ZUN_HALF_PI - (*bullet).angle;
    }

    (*g_AnmManager).Draw2DRotated(anmVm);
}

pub unsafe extern "C" fn BulletManager_OnDraw(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut BulletManager;

    dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_ALWAYS);

    let laser_base = (*mgr).lasers.as_mut_ptr();
    for li in 0..MAX_ENEMY_LASERS {
        let curLaser = laser_base.add(li);
        if (*curLaser).inUse == 0 {
            continue;
        }
        let (sine, cosine) = sincos((*curLaser).angle);
        let laserCenterOffset = LASER_LENGTH(curLaser) / 2.0 + (*curLaser).startOffset;
        (*curLaser).vm.pos.x = cosine * laserCenterOffset + (*curLaser).pos.x;
        (*curLaser).vm.pos.y = sine * laserCenterOffset + (*curLaser).pos.y;
        (*curLaser).vm.pos.z = 0.0;
        (*curLaser).color = COLOR_COMBINE_ALPHA(
            COLOR_WHITE,
            (*curLaser).color as i32 as u32,
        ) as i16;
        (*g_AnmManager).Draw3DRotated(&mut (*curLaser).vm);

        if (*curLaser).startOffset < 16.0 || (*curLaser).speed == 0.0 {
            (*curLaser).baseGlowVm.pos.x = cosine * (*curLaser).startOffset + (*curLaser).pos.x;
            (*curLaser).baseGlowVm.pos.y = sine * (*curLaser).startOffset + (*curLaser).pos.y;
            (*curLaser).baseGlowVm.pos.z = 0.0;
            (*curLaser).baseGlowVm.color = (*curLaser).vm.color;
            (*curLaser).baseGlowVm.flags.colorOp = AnmColorOp_Add as u32;
            (*curLaser).baseGlowVm.color =
                COLOR_SET_ALPHA((*curLaser).baseGlowVm.color, 0xff);
            (*curLaser).baseGlowVm.scaleX = ((*curLaser).maxWidth / 10.0)
                * ((16.0 - (*curLaser).startOffset) / 16.0);
            (*curLaser).baseGlowVm.scaleY = (*curLaser).baseGlowVm.scaleX;

            if (*curLaser).baseGlowVm.scaleY < 0.0 {
                (*curLaser).baseGlowVm.scaleX = (*curLaser).maxWidth / 10.0;
                (*curLaser).baseGlowVm.scaleY = (*curLaser).baseGlowVm.scaleX;
            }

            (*g_AnmManager).Draw3DRotated(&mut (*curLaser).baseGlowVm);
        }
    }

    g_ItemManager.OnDraw();

    let draw_bullet: unsafe fn(*mut Bullet) =
        if g_Supervisor.hasD3dHardwareVertexProcessing != 0 {
            DrawBullet
        } else {
            DrawBulletNoHwVertex
        };

    let bullet_base = (*mgr).bullets.as_mut_ptr();
    // Pass 1: bullets larger than BULLET_SIZE_SMALL.
    for bi in 0..MAX_ENEMY_BULLETS {
        let curBullet = bullet_base.add(bi);
        if (*curBullet).state == BULLET_STATE_INACTIVE {
            continue;
        }
        if (*curBullet).height as f32 > BULLET_SIZE_SMALL {
            draw_bullet(curBullet);
        }
    }
    // Pass 2: small ring balls and balls.
    for bi in 0..MAX_ENEMY_BULLETS {
        let curBullet = bullet_base.add(bi);
        if (*curBullet).state == BULLET_STATE_INACTIVE {
            continue;
        }
        if (*curBullet).height as f32 == BULLET_SIZE_SMALL
            && ((*curBullet).vm.scriptId as i32 == ANM_SCRIPT_BULLET_RING_BALL
                || (*curBullet).vm.scriptId as i32 == ANM_SCRIPT_BULLET_BALL)
        {
            draw_bullet(curBullet);
        }
    }
    // Pass 3: other small bullets.
    for bi in 0..MAX_ENEMY_BULLETS {
        let curBullet = bullet_base.add(bi);
        if (*curBullet).state == BULLET_STATE_INACTIVE {
            continue;
        }
        if (*curBullet).height as f32 == BULLET_SIZE_SMALL
            && (*curBullet).vm.scriptId as i32 != ANM_SCRIPT_BULLET_RING_BALL
            && (*curBullet).vm.scriptId as i32 != ANM_SCRIPT_BULLET_BALL
        {
            draw_bullet(curBullet);
        }
    }
    // Pass 4: tiny bullets.
    for bi in 0..MAX_ENEMY_BULLETS {
        let curBullet = bullet_base.add(bi);
        if (*curBullet).state == BULLET_STATE_INACTIVE {
            continue;
        }
        if (*curBullet).height as f32 == BULLET_SIZE_TINY {
            draw_bullet(curBullet);
        }
    }

    dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_LESSEQUAL);

    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn BulletManager_AddedCallback(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut BulletManager;

    if g_Supervisor.IsNotLoadingNextStage() != 0 {
        if (*g_AnmManager).LoadAnm(ANM_FILE_BULLET3, "data/etama3.anm", ANM_OFFSET_BULLET3)
            != ZUN_SUCCESS
        {
            return ZUN_ERROR;
        }

        if (*g_AnmManager).LoadAnm(ANM_FILE_BULLET4, "data/etama4.anm", ANM_OFFSET_BULLET4)
            != ZUN_SUCCESS
        {
            return ZUN_ERROR;
        }
    }

    for i in 0..BulletType_VALUE_COUNT {
        let tpl = (*mgr).bulletTemplates.as_mut_ptr().add(i);
        let scripts = &g_BulletAnmScripts[i];
        (*g_AnmManager).SetScript(&mut (*tpl).vm, scripts.bullet);
        (*g_AnmManager).SetScript(&mut (*tpl).spawnEffectFast, scripts.spawnEffectFast);
        (*g_AnmManager).SetScript(&mut (*tpl).spawnEffectNormal, scripts.spawnEffectNormal);
        (*g_AnmManager).SetScript(&mut (*tpl).spawnEffectSlow, scripts.spawnEffectSlow);
        (*g_AnmManager).SetScript(&mut (*tpl).despawnEffect, scripts.despawnEffect);
        (*tpl).vm.baseSpriteId = (*tpl).vm.spriteId;
        (*tpl).height = (*(*tpl).vm.sprite).height as u8;

        if (*(*tpl).vm.sprite).height <= BULLET_SIZE_TINY {
            (*tpl).grazeSize.x = 4.0;
            (*tpl).grazeSize.y = 4.0;
        } else if (*(*tpl).vm.sprite).height <= BULLET_SIZE_SMALL {
            match scripts.bullet {
                ANM_SCRIPT_BULLET_RICE => {
                    (*tpl).grazeSize.x = 4.0;
                    (*tpl).grazeSize.y = 4.0;
                }
                ANM_SCRIPT_BULLET_KUNAI => {
                    (*tpl).grazeSize.x = 5.0;
                    (*tpl).grazeSize.y = 5.0;
                }
                ANM_SCRIPT_BULLET_SHARD => {
                    (*tpl).grazeSize.x = 4.0;
                    (*tpl).grazeSize.y = 4.0;
                }
                _ => {
                    (*tpl).grazeSize.x = 6.0;
                    (*tpl).grazeSize.y = 6.0;
                }
            }
        } else if (*(*tpl).vm.sprite).height <= BULLET_SIZE_LARGE {
            match scripts.bullet {
                ANM_SCRIPT_BULLET_FIREBALL => {
                    (*tpl).grazeSize.x = 11.0;
                    (*tpl).grazeSize.y = 11.0;
                }
                ANM_SCRIPT_BULLET_DAGGER => {
                    (*tpl).grazeSize.x = 9.0;
                    (*tpl).grazeSize.y = 9.0;
                }
                _ => {
                    // ANM_SCRIPT_BULLET_BIG_BALL
                    (*tpl).grazeSize.x = 16.0;
                    (*tpl).grazeSize.y = 16.0;
                }
            }
        } else {
            // BULLET_SIZE_HUGE
            (*tpl).grazeSize.x = 32.0;
            (*tpl).grazeSize.y = 32.0;
        }
    }

    g_ItemManager.Reset();
    ZUN_SUCCESS
}

pub unsafe extern "C" fn BulletManager_DeletedCallback(_arg: *mut c_void) -> i32 {
    if g_Supervisor.IsNotLoadingNextStage() != 0 {
        (*g_AnmManager).UnloadAnm(ANM_FILE_BULLET3);
        (*g_AnmManager).UnloadAnm(ANM_FILE_BULLET4);
    }

    ZUN_SUCCESS
}

pub unsafe fn BulletManager_RegisterChain(bulletAnmPath: &str) -> ZunResult {
    let mgr: *mut BulletManager = core::ptr::addr_of_mut!(g_BulletManager);

    if g_Supervisor.IsHardwareBlendingDisabled() == 0 {
        g_EffectsColor =
            core::ptr::addr_of!(g_EffectsColorWithTextureBlending) as *const D3DCOLOR
                as *mut D3DCOLOR;
    } else {
        g_EffectsColor =
            core::ptr::addr_of!(g_EffectsColorWithoutTextureBlending) as *const D3DCOLOR
                as *mut D3DCOLOR;
    }

    (*mgr).Reset();
    (*mgr).bulletAnmPath = bulletAnmPath.as_ptr() as *const c_char;
    g_BulletManagerCalcChainElem.SetCallback(Some(BulletManager_OnUpdate));
    g_BulletManagerCalcChainElem.addedCallback = Some(BulletManager_AddedCallback);
    g_BulletManagerCalcChainElem.deletedCallback = Some(BulletManager_DeletedCallback);
    g_BulletManagerCalcChainElem.arg = mgr as *mut c_void;

    if g_FuncChain.AddToCalcChain(
        core::ptr::addr_of_mut!(g_BulletManagerCalcChainElem),
        TH_CHAIN_PRIO_CALC_BULLETMANAGER,
    ) != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    g_BulletManagerDrawChainElem.SetCallback(Some(BulletManager_OnDraw));
    g_BulletManagerDrawChainElem.arg = mgr as *mut c_void;
    g_FuncChain.AddToDrawChain(
        core::ptr::addr_of_mut!(g_BulletManagerDrawChainElem),
        TH_CHAIN_PRIO_DRAW_BULLETMANAGER,
    );
    ZUN_SUCCESS
}

pub unsafe fn BulletManager_CutChain() {
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_BulletManagerCalcChainElem));
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_BulletManagerDrawChainElem));
}
