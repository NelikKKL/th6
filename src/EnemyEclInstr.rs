//! Port of `EnemyEclInstr.hpp` + `EnemyEclInstr.cpp`.
//!
//! These are the `EX_INS_CALL` / `EX_INS_REPEAT` scripted-effect callbacks.
//! They are registered in `g_EclExInsn` (EclManager.rs) and therefore use the
//! original `void (*)(Enemy *, EclRawInstr *)` signature.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ptr::addr_of_mut;

use crate::AnmIdx::{ANM_OFFSET_ENEMY, ANM_SCRIPT_ENEMY_END};
use crate::AnmManager::{g_AnmManager, IS_VALID_SCRIPT_ID, NO_SCRIPT};
use crate::BulletManager::{g_BulletManager, Bullet};
use crate::EclManager::{g_EclManager, read_arg_f32, read_arg_i32, EclRawInstr, EclRawInstr_args};
use crate::EffectManager::g_EffectManager;
use crate::Enemy::*;
use crate::GameManager::g_GameManager;
use crate::Global::{g_Rng, ReduceAngleAdd, RotatePoint};
use crate::Player::g_Player;
use crate::SoundPlayer::g_SoundPlayer;
use crate::Supervisor::{GAME_REGION_CENTER_X, GAME_REGION_CENTER_Y};
use crate::ZunColor::{COLOR_DEEPBLUE, COLOR_WHITE};
use crate::ZunMath::*;
use crate::decomp::*;
use crate::dx::{D3DXVec3Normalize, D3DXVECTOR3};

// ---------------------------------------------------------------------------
// Mirrored constants from BulletManager.hpp / EffectManager.hpp /
// SoundPlayer.hpp (kept local while those modules are being ported).
// ---------------------------------------------------------------------------

const MAX_ENEMY_BULLETS: usize = 640;

const BULLET_STATE_INACTIVE: u16 = 0;
const BULLET_STATE_DESPAWNING: u16 = 5;
const BULLET_SIZE_MEDIUM: f32 = 30.0;

const BULLET_GRAY: i32 = 0;
const BULLET_DARK_RED: i32 = 1;
const BULLET_RED: i32 = 2;
const BULLET_CYAN: i32 = 8;
const BULLET_WHITE: i32 = 15;

const BULLET_GRAY8: i32 = 0;
const BULLET_RED8: i32 = 1;
const BULLET_PURPLE8: i32 = 2;
const BULLET_BLUE8: i32 = 3;
const BULLET_CYAN8: i32 = 4;
const BULLET_GREEN8: i32 = 5;
const BULLET_YELLOW8: i32 = 6;
const BULLET_WHITE8: i32 = 7;

const BULLET_PELLET: i32 = 0;
const BULLET_RING_BALL: i32 = 1;
const BULLET_RICE: i32 = 2;
const BULLET_BALL: i32 = 3;
const BULLET_KUNAI: i32 = 4;
const BULLET_SHARD: i32 = 5;
const BULLET_BIG_BALL: i32 = 6;
const BULLET_FIREBALL: i32 = 7;
const BULLET_DAGGER: i32 = 8;
const BULLET_BUBBLE: i32 = 9;

const BULLET_FAN_AIMED: u16 = 0;
const BULLET_FAN: u16 = 1;
const BULLET_CIRCLE_AIMED: u16 = 2;
const BULLET_CIRCLE: u16 = 3;
const BULLET_OFFSET_CIRCLE_AIMED: u16 = 4;
const BULLET_OFFSET_CIRCLE: u16 = 5;
const BULLET_RANDOM_ANGLE: u16 = 6;
const BULLET_RANDOM_SPEED: u16 = 7;
const BULLET_RANDOM: u16 = 8;

const LASER_AIMED: u16 = 0;
const LASER_UNAIMED: u16 = 1;
const LASER_BEAM: i16 = 1;
const LASER_FLAG_UNUSED: u32 = 2;

const EX_ACCELERATION: u16 = 0x10;
const EX_SPAWN_EFFECT_LONG: u32 = 0x8;

const PARTICLE_FLASH: i32 = 12;
const PARTICLE_DIM_SPARK: i32 = 19;

const SOUND_BULLET: i32 = 7;
const SOUND_BULLET_4: i32 = 22;

const NORMAL: i32 = 1;

const RAGE_TIME_THRESHOLD: i32 = 7200;

enum PatchouliSpells {
    FireEarthSignLavaCromlech = 0,
    WoodFireSignForestBlaze = 1,
    WaterWoodSignWaterElf = 2,
    MetalWaterSignMercuryPoison = 3,
    EarthMetalSignEmeraldMegalith = 4,
}

const FIRE_EARTH_SIGN_LAVA_CROMLECH: i32 = PatchouliSpells::FireEarthSignLavaCromlech as i32;
const WOOD_FIRE_SIGN_FOREST_BLAZE: i32 = PatchouliSpells::WoodFireSignForestBlaze as i32;
const WATER_WOOD_SIGN_WATER_ELF: i32 = PatchouliSpells::WaterWoodSignWaterElf as i32;
const METAL_WATER_SIGN_MERCURY_POISON: i32 = PatchouliSpells::MetalWaterSignMercuryPoison as i32;
const EARTH_METAL_SIGN_EMERALD_MEGALITH: i32 = PatchouliSpells::EarthMetalSignEmeraldMegalith as i32;

// clang-format off
static g_PatchouliShottypeVars: [[[i32; 3]; 2]; 2] = [
    [ // Reimu
        [ // A
            FIRE_EARTH_SIGN_LAVA_CROMLECH,
            METAL_WATER_SIGN_MERCURY_POISON,
            WOOD_FIRE_SIGN_FOREST_BLAZE,
        ],
        [ // B
            WATER_WOOD_SIGN_WATER_ELF,
            METAL_WATER_SIGN_MERCURY_POISON,
            EARTH_METAL_SIGN_EMERALD_MEGALITH,
        ],
    ],
    [ // Marisa
        [ // A
            WOOD_FIRE_SIGN_FOREST_BLAZE,
            EARTH_METAL_SIGN_EMERALD_MEGALITH,
            FIRE_EARTH_SIGN_LAVA_CROMLECH,
        ],
        [ // B
            EARTH_METAL_SIGN_EMERALD_MEGALITH,
            WATER_WOOD_SIGN_WATER_ELF,
            METAL_WATER_SIGN_MERCURY_POISON,
        ],
    ],
];
// clang-format on

#[inline]
fn MULTIPLE_OF(val: i32, mult: i32) -> bool {
    (val % mult) == 0
}

unsafe fn bullets_ptr() -> *mut Bullet {
    addr_of_mut!(g_BulletManager.bullets) as *mut Bullet
}

// ---------------------------------------------------------------------------
// Instructions
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn ExInsCirnoRainbowBallJank(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    let bullets = bullets_ptr();
    let variant = read_arg_i32(args, 1);

    g_EffectManager.SpawnParticles(PARTICLE_FLASH, &mut (*enemy).position, 1, COLOR_WHITE);
    for i in 0..MAX_ENEMY_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).state == BULLET_STATE_INACTIVE || (*bullet).state == BULLET_STATE_DESPAWNING {
            continue;
        }

        (*bullet).color = BULLET_WHITE as i16;
        (*g_AnmManager).SetSprite(
            &mut (*bullet).vm,
            (*bullet).vm.baseSpriteId as i32 + (*bullet).color as i32,
        );

        match variant {
            0 => {
                // Freeze bullets
                (*bullet).speed = 0.0;
                (*bullet).velocity = D3DXVECTOR3::zero();
            }
            1 => {
                // Random motion
                (*bullet).exFlags |= EX_ACCELERATION;
                (*bullet).exDuration = 220;
                (*bullet).timer.SetCurrent(0);
                sincosmul(
                    &mut (*bullet).exAcceleration,
                    g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI,
                    0.01,
                );
            }
            _ => {}
        }
    }
}

pub unsafe extern "C" fn ExInsShootAtRandomArea(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    let mut bulletSpeed = read_arg_i32(args, 1) as f32;
    (*enemy).bulletProps.position = (*enemy).position + (*enemy).shootOffset;
    (*enemy).bulletProps.position.x =
        (g_Rng.GetRandomF32InRange(bulletSpeed) + (*enemy).position.x) - bulletSpeed / 2.0;
    bulletSpeed *= 0.75;
    (*enemy).bulletProps.position.y =
        (g_Rng.GetRandomF32InRange(bulletSpeed) + (*enemy).position.y) - bulletSpeed / 2.0;
    g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
}

pub unsafe extern "C" fn ExInsShootStarPattern(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    let _ = args;
    const ENEMY_POS: usize = 0;
    const PLAYER_POS: usize = 1;

    if (*enemy).currentContext.int2 >= (*enemy).currentContext.int3 {
        (*enemy).currentContext.funcSetFunc = None;
        return;
    }

    if (*enemy).currentContext.int2 == 0 {
        g_EclManager.extra.coords[ENEMY_POS] = (*enemy).position;
        g_EclManager.extra.coords[PLAYER_POS] = g_Player.position;
        g_EclManager.extra.starAngleTable[0] = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;
        g_EclManager.extra.starAngleTable[1] =
            ReduceAngleAdd(g_EclManager.extra.starAngleTable[0], 4.0 * ZUN_PI / 5.0);
    }
    if MULTIPLE_OF((*enemy).currentContext.int2, 30) {
        g_EclManager.extra.starAngleTable[0] = g_EclManager.extra.starAngleTable[1];
        g_EclManager.extra.starAngleTable[1] =
            ReduceAngleAdd(g_EclManager.extra.starAngleTable[0], 4.0 * ZUN_PI / 5.0);
        g_EclManager.extra.starAngleTable[2] =
            ReduceAngleAdd(g_EclManager.extra.starAngleTable[1], 4.0 * ZUN_PI / 5.0);
        g_EclManager.extra.starAngleTable[3] =
            ReduceAngleAdd(g_EclManager.extra.starAngleTable[2], 4.0 * ZUN_PI / 5.0);
        g_EclManager.extra.starAngleTable[4] =
            ReduceAngleAdd(g_EclManager.extra.starAngleTable[3], 4.0 * ZUN_PI / 5.0);
        g_EclManager.extra.starAngleTable[5] =
            ReduceAngleAdd(g_EclManager.extra.starAngleTable[4], 4.0 * ZUN_PI / 5.0);
    }
    if MULTIPLE_OF((*enemy).currentContext.int2, 6) {
        let mut patternPosition =
            (*enemy).currentContext.int2 as f32 / (*enemy).currentContext.int3 as f32;
        let mut lerpRatio = patternPosition * 0.1;

        let mut basePosition = (g_EclManager.extra.coords[PLAYER_POS]
            - g_EclManager.extra.coords[ENEMY_POS])
            * lerpRatio
            + g_EclManager.extra.coords[ENEMY_POS];
        basePosition.z = 0.0;

        patternPosition += 0.5;
        (*enemy).bulletProps.angle1 = (ZUN_PI / 3.0) * patternPosition;

        for i in 0..5 {
            lerpRatio = ((*enemy).currentContext.int2 % 30) as f32 / 30.0;
            let mut starPatternOffset = D3DXVECTOR3::zero();
            let mut starPatternOffsetMax = D3DXVECTOR3::zero();
            sincosmul(
                &mut starPatternOffset,
                g_EclManager.extra.starAngleTable[i],
                (*enemy).currentContext.float3,
            );
            sincosmul(
                &mut starPatternOffsetMax,
                g_EclManager.extra.starAngleTable[i + 1],
                (*enemy).currentContext.float3,
            );
            starPatternOffset = (starPatternOffsetMax - starPatternOffset) * lerpRatio
                + starPatternOffset;
            starPatternOffset.z = 0.0;
            (*enemy).bulletProps.position = basePosition + starPatternOffset;
            let propsSpeedBackup = (*enemy).bulletProps.speed1;
            (*enemy).bulletProps.speed1 =
                g_Rng.GetRandomF32InRange((*enemy).bulletProps.speed2)
                    + (*enemy).bulletProps.speed1;
            g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
            (*enemy).bulletProps.speed1 = propsSpeedBackup;
            (*enemy).bulletProps.angle1 -= (ZUN_PI / 6.0) * patternPosition;
        }
        g_SoundPlayer.PlaySoundId(SOUND_BULLET_4);
    }
    (*enemy).currentContext.int2 += 1;
}

pub unsafe extern "C" fn ExInsPatchouliShottypeSetVars(
    enemy: *mut Enemy,
    _curInstr: *mut EclRawInstr,
) {
    (*enemy).currentContext.int1 = g_PatchouliShottypeVars[g_GameManager.character as usize]
        [g_GameManager.shotType as usize][0];
    (*enemy).currentContext.int2 = g_PatchouliShottypeVars[g_GameManager.character as usize]
        [g_GameManager.shotType as usize][1];
    (*enemy).currentContext.int3 = g_PatchouliShottypeVars[g_GameManager.character as usize]
        [g_GameManager.shotType as usize][2];
}

pub unsafe extern "C" fn ExInsStage56Func4(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    if read_arg_i32(args, 1) < 2 {
        g_EffectManager.SpawnParticles(PARTICLE_FLASH, &mut (*enemy).position, 1, COLOR_WHITE);
        g_GameManager.isTimeStopped = read_arg_i32(args, 1) as i8;
    } else {
        let bullets = bullets_ptr();
        let mut bulletsLeft = if g_GameManager.difficulty <= NORMAL { 14 } else { 52 };
        for i in 0..MAX_ENEMY_BULLETS {
            let bullet = bullets.add(i);
            if (*bullet).state == BULLET_STATE_INACTIVE
                || (*bullet).state == BULLET_STATE_DESPAWNING
            {
                continue;
            }

            if !(*bullet).vm.sprite.is_null()
                && (*(*bullet).vm.sprite).height >= BULLET_SIZE_MEDIUM
                && (*bullet).color as i32 != BULLET_GREEN8
                && MULTIPLE_OF(g_Rng.GetRandomU16() as i32, 4)
            {
                (*bullet).color = BULLET_GREEN8 as i16;
                (*g_AnmManager).SetSprite(
                    &mut (*bullet).vm,
                    (*bullet).vm.baseSpriteId as i32 + (*bullet).color as i32,
                );

                let playerDistanceX = (*bullet).pos.x - g_Player.position.x;
                let playerDistanceY = (*bullet).pos.y - g_Player.position.y;

                if (ZUN_SQUARE(playerDistanceX) + ZUN_SQUARE(playerDistanceY)).sqrt() > 128.0 {
                    if g_GameManager.difficulty <= NORMAL {
                        (*bullet).angle =
                            g_Rng.GetRandomF32InRange(3.0 * ZUN_PI / 4.0) + (ZUN_PI / 4.0);
                    } else {
                        (*bullet).angle = g_Rng.GetRandomF32InRange(ZUN_2PI);
                    }
                } else {
                    (*bullet).angle = g_Player.AngleFromPlayer(&mut (*bullet).pos)
                        + ZUN_HALF_PI
                        + g_Rng.GetRandomF32InRange(ZUN_2PI);
                }

                sincosmul(&mut (*bullet).velocity, (*bullet).angle, (*bullet).speed);

                bulletsLeft -= 1;
                if bulletsLeft == 0 {
                    break;
                }
            }
        }
    }
    (*enemy).currentContext.int2 = 0;
}

pub unsafe extern "C" fn ExInsStage5Func5(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    let _ = args;
    if MULTIPLE_OF((*enemy).currentContext.int2, 9) {
        let mut bulletProps = EnemyShooter::default();
        let patternPosition = (*enemy).currentContext.int2 / 9;
        bulletProps.sprite = BULLET_DAGGER as i16;
        bulletProps.aimMode = BULLET_FAN_AIMED;
        if g_GameManager.difficulty <= NORMAL {
            bulletProps.count1 = 1;
        } else {
            bulletProps.count1 = 3;
        }
        bulletProps.count2 = 1;
        bulletProps.angle2 = ZUN_PI / 6.0;
        bulletProps.unk_4a = 0;
        bulletProps.flags = 0;

        let mut matrixOutSeed = 0.5 - patternPosition as f32 * 0.5 / 9.0;
        let mut matrixOut = g_Player.position - (*enemy).position;
        let mut matrixIn = D3DXVec3Normalize(&matrixOut);
        let matrixInSeed = if (patternPosition & 1) != 0 { -256.0 } else { 256.0 };
        matrixIn *= matrixInSeed;
        matrixOut *= matrixOutSeed;
        let bpPositionOffset = matrixOut + matrixIn;
        matrixIn = -matrixIn;

        matrixOutSeed = ZUN_PI / 4.0;
        let mut cosOut = matrixOutSeed.cos();
        let mut sinOut = matrixOutSeed.sin();
        matrixOut = matrixIn;
        matrixIn.x = matrixOut.x * cosOut + matrixOut.y * sinOut;
        matrixIn.y = -matrixOut.x * sinOut + matrixOut.y * cosOut;
        matrixOutSeed = -ZUN_PI / 18.0;
        cosOut = matrixOutSeed.cos();
        sinOut = matrixOutSeed.sin();
        bulletProps.angle1 = 0.0;
        let mut bulletAngle = -ZUN_PI / 4.0;

        for _ in 0..9 {
            matrixOut = matrixIn;
            matrixIn.x = matrixOut.x * cosOut + matrixOut.y * sinOut;
            matrixIn.y = -matrixOut.x * sinOut + matrixOut.y * cosOut;

            bulletProps.position = matrixIn + (*enemy).position + bpPositionOffset;
            bulletProps.speed1 = 2.0;
            if (patternPosition & 1) != 0 && g_GameManager.difficulty <= NORMAL {
                bulletProps.angle1 = bulletAngle;
            }
            bulletProps.color = BULLET_BLUE8 as i16;
            g_BulletManager.SpawnBulletPattern(&mut bulletProps);
            bulletAngle += ZUN_PI / 18.0;
        }
        g_SoundPlayer.PlaySoundId(SOUND_BULLET);
    }
    (*enemy).currentContext.int2 += 1;
}

pub unsafe extern "C" fn ExInsBatWingEffect(enemy: *mut Enemy, _curInstr: *mut EclRawInstr) {
    if (*enemy).flags.isInvisible {
        ResetSpellEffects(enemy);
        return;
    }

    (*enemy).batWingEffectAngle += RADIANS(1.0);
    if (*enemy).batWingEffectAngle >= RADIANS(45.0) {
        (*enemy).batWingEffectAngle -= RADIANS(90.0);
    }

    // Run every 8 frames for first 30 frames, then every 4 for next 30, then
    // every 2 for next 60, then every frame.
    let timer = (*enemy).batWingEffectTimer;
    if timer.HasTicked()
        && (timer > 120
            || (timer > 60 && MULTIPLE_OF(timer.current, 2))
            || (timer > 30 && MULTIPLE_OF(timer.current, 4))
            || MULTIPLE_OF(timer.current, 8))
    {
        let mut baseAngleModifier = timer.current % 16;
        baseAngleModifier = g_Rng.GetRandomU16InRange((baseAngleModifier / 2) as u16) as i32
            + baseAngleModifier / 2;
        let mut distanceModifier = (baseAngleModifier as f32 * 160.0) / 16.0 + 32.0;
        let finalAngle = (*enemy).batWingEffectAngle
            - (baseAngleModifier as f32 * RADIANS(180.0)) / 40.0;
        if distanceModifier < RADIANS(-45.0) {
            distanceModifier += RADIANS(90.0);
        }

        let mut particlePos = (*enemy).position;
        particlePos.x += finalAngle.cos() * distanceModifier;
        particlePos.y += finalAngle.sin() * distanceModifier;
        let effect = g_EffectManager.SpawnParticles(
            PARTICLE_DIM_SPARK,
            &mut particlePos,
            1,
            COLOR_DEEPBLUE,
        );
        (*effect).velocity.x = (g_Rng.GetRandomF32InRange(40.0) - 20.0) / 60.0;
        (*effect).velocity.y = 8.0 * baseAngleModifier as f32 / 60.0 - (4.0 / 15.0);
        (*effect).velocity.z = 0.0;
        (*effect).acceleration = -(*effect).velocity / 120.0;

        particlePos = (*enemy).position;
        particlePos.x -= finalAngle.cos() * distanceModifier;
        particlePos.y += finalAngle.sin() * distanceModifier;
        let effect = g_EffectManager.SpawnParticles(
            PARTICLE_DIM_SPARK,
            &mut particlePos,
            1,
            COLOR_DEEPBLUE,
        );
        (*effect).velocity.x = (g_Rng.GetRandomF32InRange(40.0) - 20.0) / 60.0;
        (*effect).velocity.y = 8.0 * baseAngleModifier as f32 / 60.0 - (4.0 / 15.0);
        (*effect).velocity.z = 0.0;
        (*effect).acceleration = -(*effect).velocity / 120.0;
    }

    (*enemy).batWingEffectTimer.Tick();
}

pub unsafe extern "C" fn ExInsStage6Func7(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    let mut positionVectors = [D3DXVECTOR3::zero(); 8];

    let attackType = read_arg_i32(args, 1);
    let randomAngleModifier = g_Rng.GetRandomF32InRange(ZUN_2PI);

    for outerLoopCount in 0..2 {
        let mut laserAngle;
        let angleDiff;
        if outerLoopCount == 0 {
            laserAngle = -ZUN_PI + randomAngleModifier;
            angleDiff = ZUN_PI / 4.0;
        } else {
            laserAngle = (7.0 * -ZUN_PI / 8.0) + randomAngleModifier;
            angleDiff = -ZUN_PI / 4.0;
        }

        let mut lengthMultiplier = 32.0;
        for i in 0..8 {
            positionVectors[i] = (*enemy).position;
            positionVectors[i].x += laserAngle.cos() * lengthMultiplier;
            positionVectors[i].y += laserAngle.sin() * lengthMultiplier;
            laserAngle += ZUN_PI / 4.0;
        }

        if outerLoopCount == 0 {
            laserAngle = -ZUN_PI + randomAngleModifier;
        } else {
            laserAngle = (7.0 * -ZUN_PI / 8.0) + randomAngleModifier;
        }

        for innerLoopCount in 0..3 {
            lengthMultiplier = if innerLoopCount < 2 { 112.0 } else { 480.0 };
            for i in 0..8 {
                let mut laserProps = EnemyShooter::default();
                laserProps.position = positionVectors[i];
                laserProps.sprite = LASER_BEAM;
                if attackType == 0 {
                    if g_GameManager.difficulty <= NORMAL {
                        laserProps.color = BULLET_RED as i16;
                    } else {
                        laserProps.color = BULLET_CYAN as i16;
                    }
                    laserProps.angle1 = laserAngle;
                    laserProps.speed1 = 0.0;
                    laserProps.startOffset = 0.0;
                    if g_GameManager.difficulty <= NORMAL {
                        laserProps.endOffset = lengthMultiplier;
                        laserProps.maxLength = lengthMultiplier;
                    } else {
                        laserProps.endOffset = 440.0;
                        laserProps.maxLength = 440.0;
                    }
                    if g_GameManager.difficulty <= NORMAL {
                        laserProps.maxWidth = 28.0;
                    } else {
                        laserProps.maxWidth = 20.0;
                    }
                    laserProps.startTime = innerLoopCount * 16 + 60;
                    laserProps.duration = 90 - innerLoopCount * 16;
                    laserProps.despawnDuration = 16;
                    laserProps.hitboxStartTime = 50;
                    laserProps.hitboxEndDelay = 16;
                    laserProps.flags = LASER_FLAG_UNUSED;
                    laserProps.aimMode = LASER_UNAIMED;
                    g_BulletManager.SpawnLaserPattern(&mut laserProps);
                } else {
                    (*enemy).bulletProps.position = laserProps.position;
                    g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
                }
                positionVectors[i].x += laserAngle.cos() * lengthMultiplier;
                positionVectors[i].y += laserAngle.sin() * lengthMultiplier;
                laserAngle += ZUN_PI / 4.0;
            }
            laserAngle += angleDiff - ZUN_2PI;
        }
    }
}

pub unsafe extern "C" fn ExInsStage6Func8(enemy: *mut Enemy, _curInstr: *mut EclRawInstr) {
    let bullets = bullets_ptr();
    let mut changedBullets = 0;

    for i in 0..MAX_ENEMY_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).state == BULLET_STATE_INACTIVE || (*bullet).state == BULLET_STATE_DESPAWNING {
            continue;
        }

        if !(*bullet).vm.sprite.is_null()
            && (*(*bullet).vm.sprite).height >= BULLET_SIZE_MEDIUM
        {
            let mut bulletProps = EnemyShooter::default();
            bulletProps.position = (*bullet).pos;
            bulletProps.sprite = BULLET_BALL as i16;
            bulletProps.color = BULLET_DARK_RED as i16;
            bulletProps.angle1 = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;
            bulletProps.speed1 = 0.0;
            bulletProps.count1 = 1;
            bulletProps.count2 = 1;
            bulletProps.flags = EX_SPAWN_EFFECT_LONG;
            bulletProps.aimMode = BULLET_FAN;
            g_BulletManager.SpawnBulletPattern(&mut bulletProps);
            changedBullets += 1;
        }
    }

    (*enemy).currentContext.int3 = changedBullets;
}

pub unsafe extern "C" fn ExInsStage6Func9(enemy: *mut Enemy, _curInstr: *mut EclRawInstr) {
    let bullets = bullets_ptr();
    let randomAngleModifier = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;
    g_EffectManager.SpawnParticles(PARTICLE_FLASH, &mut (*enemy).position, 1, COLOR_WHITE);

    for i in 0..MAX_ENEMY_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).state == BULLET_STATE_INACTIVE || (*bullet).state == BULLET_STATE_DESPAWNING {
            continue;
        }

        if !(*bullet).vm.sprite.is_null()
            && (*(*bullet).vm.sprite).height < BULLET_SIZE_MEDIUM
            && (*bullet).speed == 0.0
        {
            (*bullet).exFlags |= EX_ACCELERATION;
            (*bullet).color = BULLET_RED as i16;
            (*g_AnmManager).SetSprite(
                &mut (*bullet).vm,
                (*bullet).vm.baseSpriteId as i32 + (*bullet).color as i32,
            );
            (*bullet).speed = 0.01;
            (*bullet).timer.SetCurrent(0);
            (*bullet).exDuration = 120;
            let mut distance = ZUN_SQUARE((*enemy).position.x - (*bullet).pos.x)
                + ZUN_SQUARE((*enemy).position.y - (*bullet).pos.y);
            if distance > 0.1 {
                distance = distance.sqrt();
            } else {
                distance = 0.0;
            }

            sincosmul(
                &mut (*bullet).exAcceleration,
                distance * ZUN_PI / 256.0 + randomAngleModifier,
                0.01,
            );
        }
    }
}

pub unsafe extern "C" fn ExInsStage6Func11(enemy: *mut Enemy, _curInstr: *mut EclRawInstr) {
    let bullets = bullets_ptr();
    let _unusedRandomAngle = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;
    g_EffectManager.SpawnParticles(PARTICLE_FLASH, &mut (*enemy).position, 1, COLOR_WHITE);

    for i in 0..MAX_ENEMY_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).state == BULLET_STATE_INACTIVE || (*bullet).state == BULLET_STATE_DESPAWNING {
            continue;
        }

        if !(*bullet).vm.sprite.is_null()
            && (*(*bullet).vm.sprite).height < BULLET_SIZE_MEDIUM
            && (*bullet).speed == 0.0
        {
            (*bullet).exFlags |= EX_ACCELERATION;
            (*bullet).color = BULLET_RED as i16;
            (*g_AnmManager).SetSprite(
                &mut (*bullet).vm,
                (*bullet).vm.baseSpriteId as i32 + (*bullet).color as i32,
            );
            (*bullet).speed = 0.01;
            (*bullet).timer.SetCurrent(0);
            (*bullet).exDuration = 120;

            sincosmul(
                &mut (*bullet).exAcceleration,
                g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI,
                0.01,
            );
        }
    }
}

pub unsafe extern "C" fn ExInsBatTransformation(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    if (*enemy).life <= 0 {
        return;
    }

    ExInsBatWingEffect(enemy, curInstr);
    if g_Player.bomb.isActive != 0 {
        if IS_VALID_SCRIPT_ID((*enemy).anmPoseLeft as i32) {
            (*g_AnmManager).SetScript(&mut (*enemy).primaryVm, ANM_SCRIPT_ENEMY_END);
            (*enemy).anmPoseLeft = NO_SCRIPT;
        }

        (*enemy).flags.isInteractable = false;
        (*enemy).transformTimer.SetCurrent(60);
    } else if (*enemy).transformTimer > 0 {
        (*enemy).transformTimer.Decrement(1);
        if (*enemy).transformTimer == 0 {
            if !IS_VALID_SCRIPT_ID((*enemy).anmPoseLeft as i32) {
                (*g_AnmManager).SetScript(
                    &mut (*enemy).primaryVm,
                    ANM_OFFSET_ENEMY + 160,
                );
                (*enemy).anmPoseLeft = 161;
            }

            (*enemy).flags.isInteractable = true;
        }
    }
}

pub unsafe extern "C" fn ExInsStage4Func12(enemy: *mut Enemy, _curInstr: *mut EclRawInstr) {
    for i in 0..8 {
        let laser = (*enemy).lasers[i];
        if !laser.is_null() && (*laser).inUse != 0 {
            let mut pos = D3DXVECTOR3::new(64.0, 0.0, 0.0);
            let point = pos;
            RotatePoint(&mut pos, &point, (*laser).angle);
            pos += (*enemy).position;
            (*enemy).bulletProps.position = pos;
            g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
        }
    }
}

pub unsafe extern "C" fn ExInsStageXFunc13(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let args = EclRawInstr_args(curInstr);
    let mut bulletProps = (*enemy).bulletProps;
    let numPatterns = read_arg_i32(args, 1);
    let mut basePatternAngle = (*enemy).currentContext.float2;
    if MULTIPLE_OF((*enemy).currentContext.int3, 6) {
        for _ in 0..numPatterns {
            sincosmul(
                &mut bulletProps.position,
                basePatternAngle,
                (*enemy).currentContext.float3,
            );
            bulletProps.position.x += GAME_REGION_CENTER_X;
            bulletProps.position.y += GAME_REGION_CENTER_Y;
            bulletProps.angle1 = basePatternAngle + (*enemy).currentContext.float1;
            g_BulletManager.SpawnBulletPattern(&mut bulletProps);
            basePatternAngle += ZUN_2PI / numPatterns as f32;
        }
    }
    (*enemy).currentContext.int3 += 1;
}

pub unsafe extern "C" fn ExInsStageXFunc14(enemy: *mut Enemy, _curInstr: *mut EclRawInstr) {
    (*enemy).currentContext.int3 = 0;
    for i in 0..8 {
        let laser = (*enemy).lasers[i];
        if !laser.is_null() && (*laser).inUse != 0 {
            let mut offset = (*laser).startOffset;
            let (angleSin, angleCos) = sincos((*laser).angle);

            while (*laser).endOffset > offset {
                let bulletPosition = D3DXVECTOR3::new(
                    angleCos * offset + (*laser).pos.x,
                    angleSin * offset + (*laser).pos.y,
                    0.0,
                );
                (*enemy).bulletProps.position = bulletPosition;
                g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
                offset += 48.0;
            }

            (*enemy).currentContext.int3 += 1;
        }
    }
}

pub unsafe extern "C" fn ExInsStageXFunc15(enemy: *mut Enemy, curInstr: *mut EclRawInstr) {
    let mut totalIterations = 0;
    let bullets = bullets_ptr();

    for i in 0..MAX_ENEMY_BULLETS {
        let bullet = bullets.add(i);
        if (*bullet).state == BULLET_STATE_INACTIVE || (*bullet).state == BULLET_STATE_DESPAWNING {
            continue;
        }

        if !(*bullet).vm.sprite.is_null()
            && (*(*bullet).vm.sprite).height >= BULLET_SIZE_MEDIUM
        {
            totalIterations += 1;
            let enemyAngle = ((*bullet).pos.y - (*enemy).position.y)
                .atan2((*bullet).pos.x - (*enemy).position.x);

            for j in 0..MAX_ENEMY_BULLETS {
                let innerBullet = bullets.add(j);
                if (*innerBullet).state == BULLET_STATE_INACTIVE
                    || (*innerBullet).state == BULLET_STATE_DESPAWNING
                {
                    continue;
                }

                let distance = (ZUN_SQUARE((*innerBullet).pos.x - (*bullet).pos.x)
                    + ZUN_SQUARE((*innerBullet).pos.y - (*bullet).pos.y))
                .sqrt();

                if !(*innerBullet).vm.sprite.is_null()
                    && (*(*innerBullet).vm.sprite).height < BULLET_SIZE_MEDIUM
                    && (*innerBullet).speed == 0.0
                    && distance < 64.0
                {
                    (*innerBullet).exFlags |= EX_ACCELERATION;
                    (*innerBullet).speed = 0.01;
                    (*innerBullet).timer.SetCurrent(0);
                    (*innerBullet).exDuration = 120;
                    let bulletsAngle = ((*innerBullet).pos.y - (*enemy).position.y)
                        .atan2((*innerBullet).pos.x - (*enemy).position.x);
                    (*innerBullet).angle =
                        (bulletsAngle - enemyAngle) * 2.2 + enemyAngle;
                    sincosmul(
                        &mut (*innerBullet).exAcceleration,
                        (*innerBullet).angle,
                        0.01,
                    );
                    (*innerBullet).color += 1;
                    (*g_AnmManager).SetSprite(
                        &mut (*innerBullet).vm,
                        (*innerBullet).vm.baseSpriteId as i32 + (*innerBullet).color as i32,
                    );
                }
            }
        }
    }

    ExInsBatTransformation(enemy, curInstr);
    (*enemy).currentContext.int3 = totalIterations;
}

pub unsafe extern "C" fn ExInsFlandreFinalContextUpdate(
    enemy: *mut Enemy,
    curInstr: *mut EclRawInstr,
) {
    let args = EclRawInstr_args(curInstr);
    let mut remainingLife = (*enemy).life;
    if (*enemy).phaseTimer >= RAGE_TIME_THRESHOLD {
        remainingLife = 0;
    }

    if read_arg_i32(args, 1) == 0 {
        (*enemy).currentContext.float3 =
            RAMP_DOWN_RANGE(2.0, 1.0, remainingLife as f32, 6000.0);
        (*enemy).currentContext.counter1 = 40 + remainingLife * 240 / 6000;
    } else {
        let mut rangeModifier =
            RAMP_DOWN_RANGE(320.0, 160.0, remainingLife as f32, 6000.0);
        (*enemy).currentContext.float2 =
            g_Rng.GetRandomF32InRange(rangeModifier) + (192.0 - rangeModifier / 2.0);
        rangeModifier = RAMP_DOWN_RANGE(128.0, 64.0, remainingLife as f32, 6000.0);
        (*enemy).currentContext.float3 =
            g_Rng.GetRandomF32InRange(rangeModifier) + (96.0 - rangeModifier / 2.0);
    }
}
