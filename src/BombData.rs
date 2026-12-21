//! Port of `BombData.hpp` + `BombData.cpp`.
//!
//! Bomb calc/draw callbacks for Reimu A/B and Marisa A/B.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use crate::AnmIdx::*;
use crate::AnmManager::*;
use crate::EffectManager::*;
use crate::GameManager::g_GameManager;
use crate::Global::*;
use crate::Gui::g_Gui;
use crate::ItemManager::*;
use crate::Player::*;
use crate::ScreenEffect::*;
use crate::SoundPlayer::*;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::*;
use crate::decomp::*;
use crate::dx::*;
use crate::i18n::*;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct BombData {
    pub calc: BombCallback,
    pub draw: BombCallback,
}

unsafe extern "C" fn DarkenViewport(player: *mut Player) {
    let mut viewport = FloatRect {
        left: GAME_REGION_POS_X,
        top: GAME_REGION_POS_Y,
        right: GAME_REGION_POS_RIGHT,
        bottom: GAME_REGION_POS_BOTTOM,
    };
    let darkeningTimeLeft: f32;
    let darknessLevel: i32;

    if (*player).bomb.timer < 60 {
        darkeningTimeLeft = RAMP_UP(176.0, (*player).bomb.timer.AsF32(), 60.0);
        darknessLevel = if darkeningTimeLeft >= 176.0 {
            176
        } else {
            darkeningTimeLeft as i32
        };
    } else if (*player).bomb.timer >= (*player).bomb.duration + -60 {
        darkeningTimeLeft = RAMP_UP(
            176.0,
            (*player).bomb.duration as f32 - (*player).bomb.timer.AsF32(),
            60.0,
        );
        darknessLevel = if darkeningTimeLeft < 0.0 {
            0
        } else {
            darkeningTimeLeft as i32
        };
    } else {
        darknessLevel = 176;
    }

    ScreenEffect_DrawRect(
        &mut viewport,
        COLOR_SET_ALPHA(COLOR_BLACK, darknessLevel as u32),
    );
}

pub unsafe extern "C" fn BombReimuACalc(player: *mut Player) {
    if (*player).bomb.timer >= (*player).bomb.duration {
        g_Gui.EndPlayerSpellcard();
        (*player).bomb.isActive = FALSE;
        return;
    }
    if (*player).bomb.timer.HasTicked() && (*player).bomb.timer == 0 {
        g_Gui.ShowBombNamePortrait(
            ANM_SCRIPT_FACE_BOMB_PORTRAIT as u32,
            TH_REIMU_A_BOMB_NAME,
        );
        (*player).bomb.duration = 300;
        (*player).stateTimer.SetCurrent(360);

        for i in 0..REIMU_A_BOMB_PROJECTILES {
            (*player).bomb.projectileState[i] = 0;
        }
        g_ItemManager.MagnetAllItems();
        g_EffectManager.SpawnParticles(PARTICLE_FLASH, &mut (*player).position, 1, COLOR_NEONBLUE);

        (*player).cancelRegions[8].pos.x = (*player).position.x;
        (*player).cancelRegions[8].pos.y = (*player).position.y;

        (*player).cancelRegions[8].size.x = 256.0;
        (*player).cancelRegions[8].size.y = 256.0;
    }
    if (*player).bomb.timer >= 60 && (*player).bomb.timer < 180 {
        if MULTIPLE_OF((*player).bomb.timer.current, 16) {
            let i = ((*player).bomb.timer.current - 60) / 16;
            if i != 0 {
                let idx = i as usize;
                (*player).bomb.projectileState[idx] = 1;
                (*player).bomb.projectileCustom[idx] = 4.0;
                (*player).bomb.projectilePosition[idx] = (*player).position;

                let angleX = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;

                (*player).bomb.projectileVelocity[idx].x =
                    angleX.cos() * (*player).bomb.projectileCustom[idx];
                (*player).bomb.projectileVelocity[idx].y =
                    angleX.sin() * (*player).bomb.projectileCustom[idx];
                (*player).damageRegionDamageDealt[idx] = 0;

                let vmBase = (*player)
                    .bomb
                    .vms
                    .as_mut_ptr()
                    .add(idx * VMS_PER_BOMB_PROJECTILE);
                for j in 0..VMS_PER_BOMB_PROJECTILE {
                    let vm = vmBase.add(j);
                    (*g_AnmManager).SetNewScript(vm, ANM_SCRIPT_FANTASY_SEAL_START + j as i32);
                }
                g_SoundPlayer.PlaySoundId(SOUND_FANTASY_SEAL_START);
            }
        }
    }
    (*player).playerState = PLAYER_STATE_INVULNERABLE;
    for i in 0..REIMU_A_BOMB_PROJECTILES {
        if (*player).bomb.projectileState[i] == 0 {
            continue;
        }
        if (*player).bomb.projectileState[i] == 1 {
            if (*player).bomb.timer.HasTicked() {
                let bombPivot = if TRACKED_POSITION_SET((*player).homingPosition.x) {
                    (*player).homingPosition
                } else {
                    (*player).position
                };
                let mut angleX = bombPivot.x - (*player).bomb.projectilePosition[i].x;
                let mut angleY = bombPivot.y - (*player).bomb.projectilePosition[i].y;

                let mut vecLength = (ZUN_SQUARE(angleX) + ZUN_SQUARE(angleY)).sqrt()
                    / ((*player).bomb.projectileCustom[i] / 8.0);
                if vecLength < 1.0 {
                    vecLength = 1.0;
                }
                angleX = angleX / vecLength + (*player).bomb.projectileVelocity[i].x;
                angleY = angleY / vecLength + (*player).bomb.projectileVelocity[i].y;
                vecLength = (ZUN_SQUARE(angleX) + ZUN_SQUARE(angleY)).sqrt();

                (*player).bomb.projectileCustom[i] = ZUN_MIN(vecLength, 10.0);

                if (*player).bomb.projectileCustom[i] < 1.0 {
                    (*player).bomb.projectileCustom[i] = 1.0;
                }

                (*player).bomb.projectileVelocity[i].x =
                    (angleX * (*player).bomb.projectileCustom[i]) / vecLength;
                (*player).bomb.projectileVelocity[i].y =
                    (angleY * (*player).bomb.projectileCustom[i]) / vecLength;

                (*player).damageRegionSize[i].x = 48.0;
                (*player).damageRegionSize[i].y = 48.0;

                (*player).damageRegionPosition[i] = (*player).bomb.projectilePosition[i];
                (*player).damageRegionDamage[i] = 8;

                (*player).cancelRegions[i].pos.x = (*player).bomb.projectilePosition[i].x;
                (*player).cancelRegions[i].pos.y = (*player).bomb.projectilePosition[i].y;

                (*player).cancelRegions[i].size.x = 48.0;
                (*player).cancelRegions[i].size.y = 48.0;

                if (*player).damageRegionDamageDealt[i] >= 100
                    || (*player).bomb.timer >= (*player).bomb.duration - 30
                {
                    g_EffectManager.SpawnParticles(
                        PARTICLE_SPARK_GREEN,
                        &mut (*player).bomb.projectilePosition[i],
                        8,
                        COLOR_WHITE,
                    );
                    g_EffectManager.SpawnParticles(
                        PARTICLE_FLASH,
                        &mut (*player).bomb.projectilePosition[i],
                        1,
                        COLOR_NEONBLUE,
                    );
                    (*player).bomb.projectileState[i] = 2;

                    (*player).bomb.vms[i * VMS_PER_BOMB_PROJECTILE + 0].pendingInterrupt = 1;
                    (*player).bomb.vms[i * VMS_PER_BOMB_PROJECTILE + 1].pendingInterrupt = 1;
                    (*player).bomb.vms[i * VMS_PER_BOMB_PROJECTILE + 2].pendingInterrupt = 1;
                    (*player).bomb.vms[i * VMS_PER_BOMB_PROJECTILE + 3].pendingInterrupt = 1;

                    (*player).damageRegionSize[i].x = 256.0;
                    (*player).damageRegionSize[i].y = 256.0;

                    (*player).damageRegionDamage[i] = 200;

                    (*player).cancelRegions[i].size.x = 256.0;
                    (*player).cancelRegions[i].size.y = 256.0;

                    // ZUN moment in original: player->bomb.projectileVelocity[i] / 8.0f;

                    g_SoundPlayer.PlaySoundId(SOUND_FANTASY_SEAL_ATTACK);
                    ScreenEffect_RegisterChain(SCREEN_EFFECT_SHAKE, 16, 8, 0, 0);
                }
            }
        } else if (*player).bomb.projectileState[i] != 0 && (*player).bomb.timer.HasTicked() {
            (*player).bomb.projectileState[i] += 1;
            if (*player).bomb.projectileState[i] >= 30 {
                (*player).bomb.projectileState[i] = 0;
            }
        }
        (*player).bomb.projectilePosition[i].x +=
            g_Supervisor.gameSpeed * (*player).bomb.projectileVelocity[i].x;
        (*player).bomb.projectilePosition[i].y +=
            g_Supervisor.gameSpeed * (*player).bomb.projectileVelocity[i].y;

        for j in 0..VMS_PER_BOMB_PROJECTILE {
            (*g_AnmManager).RunAnm(
                &mut (*player).bomb.vms[i * VMS_PER_BOMB_PROJECTILE + j],
            );
        }
    }
    (*player).bomb.timer.Tick();
}

pub unsafe extern "C" fn BombReimuADraw(player: *mut Player) {
    DarkenViewport(player);
    let mut vm = (*player).bomb.vms.as_mut_ptr();
    for i in 0..REIMU_A_BOMB_PROJECTILES {
        if (*player).bomb.projectileState[i] == 0 {
            vm = vm.add(VMS_PER_BOMB_PROJECTILE);
            continue;
        }

        for _ in 0..VMS_PER_BOMB_PROJECTILE {
            (*vm).pos = (*player).bomb.projectilePosition[i] + (*vm).offset;
            (*vm).pos.x += g_GameManager.gameRegionPosition.x;
            (*vm).pos.y += g_GameManager.gameRegionPosition.y;
            (*vm).pos.z = 0.0;
            (*g_AnmManager).Draw2D(vm);
            vm = vm.add(1);
        }
    }
}

pub unsafe extern "C" fn BombReimuBCalc(player: *mut Player) {
    if (*player).bomb.timer >= (*player).bomb.duration {
        g_Gui.EndPlayerSpellcard();
        (*player).bomb.isActive = FALSE;
        return;
    }

    if (*player).bomb.timer.HasTicked() && (*player).bomb.timer == 0 {
        g_ItemManager.MagnetAllItems();
        g_Gui.ShowBombNamePortrait(
            ANM_SCRIPT_FACE_ENEMY_SPELLCARD_PORTRAIT as u32,
            TH_REIMU_B_BOMB_NAME,
        );
        (*player).bomb.duration = 140;
        (*player).stateTimer.SetCurrent(200);

        for i in 0..REIMU_B_BOMB_PROJECTILES {
            (*g_AnmManager).SetNewScript(
                &mut (*player).bomb.vms[i],
                ANM_SCRIPT_EVIL_SEALING_CIRCLE_START + i as i32,
            );
        }

        g_SoundPlayer.PlaySoundId(SOUND_CHARGE_2);
        (*player).bomb.projectilePosition[0].x = (*player).position.x;
        (*player).bomb.projectilePosition[0].y = GAME_REGION_CENTER_Y;
        (*player).bomb.projectilePosition[0].z = 0.42;
        (*player).bomb.projectilePosition[1].x = GAME_REGION_CENTER_X;
        (*player).bomb.projectilePosition[1].y = (*player).position.y;
        (*player).bomb.projectilePosition[1].z = 0.415;
        (*player).bomb.projectilePosition[2].x = (*player).position.x;
        (*player).bomb.projectilePosition[2].y = GAME_REGION_CENTER_Y;
        (*player).bomb.projectilePosition[2].z = 0.41;
        (*player).bomb.projectilePosition[3].x = GAME_REGION_CENTER_X;
        (*player).bomb.projectilePosition[3].y = (*player).position.y;
        (*player).bomb.projectilePosition[3].z = 0.405;
        ScreenEffect_RegisterChain(SCREEN_EFFECT_SHAKE, 60, 2, 6, 0);
    } else {
        if (*player).bomb.timer == 60 {
            ScreenEffect_RegisterChain(SCREEN_EFFECT_SHAKE, 80, 20, 0, 0);
        }

        (*player).cancelRegions[0].size.x = 62.0;
        (*player).cancelRegions[0].size.y = GAME_REGION_HEIGHT;
        (*player).cancelRegions[1].size.x = GAME_REGION_WIDTH;
        (*player).cancelRegions[1].size.y = 62.0;
        (*player).cancelRegions[2].size.x = 62.0;
        (*player).cancelRegions[2].size.y = GAME_REGION_HEIGHT;
        (*player).cancelRegions[3].size.x = GAME_REGION_WIDTH;
        (*player).cancelRegions[3].size.y = 62.0;

        for i in 0..REIMU_B_BOMB_PROJECTILES {
            (*g_AnmManager).RunAnm(&mut (*player).bomb.vms[i]);
            if (*player).bomb.timer.HasTicked()
                && !MULTIPLE_OF((*player).bomb.timer.current, 2)
            {
                (*player).cancelRegions[i].pos.x = (*player).bomb.projectilePosition[i].x
                    + (*player).bomb.vms[i].offset.x;
                (*player).cancelRegions[i].pos.y = (*player).bomb.projectilePosition[i].y
                    + (*player).bomb.vms[i].offset.y;
                (*player).damageRegionSize[i].x = (*player).cancelRegions[i].size.x;
                (*player).damageRegionSize[i].y = (*player).cancelRegions[i].size.y;
                (*player).damageRegionPosition[i] =
                    (*player).bomb.projectilePosition[i] + (*player).bomb.vms[i].offset;
                (*player).damageRegionDamage[i] = 8;
            }
        }
    }

    (*player).playerState = PLAYER_STATE_INVULNERABLE;
    (*player).bomb.timer.Tick();
}

pub unsafe extern "C" fn BombReimuBDraw(player: *mut Player) {
    DarkenViewport(player);
    let mut vm = (*player).bomb.vms.as_mut_ptr();
    for i in 0..REIMU_B_BOMB_PROJECTILES {
        (*vm).pos = (*player).bomb.projectilePosition[i] + (*vm).offset;
        (*vm).pos.x += g_GameManager.gameRegionPosition.x;
        (*vm).pos.y += g_GameManager.gameRegionPosition.y;
        (*vm).pos.z = 0.0;
        (*g_AnmManager).Draw2DRotated(vm);
        vm = vm.add(1);
    }
}

pub unsafe extern "C" fn BombMarisaACalc(player: *mut Player) {
    if (*player).bomb.timer >= (*player).bomb.duration {
        g_Gui.EndPlayerSpellcard();
        (*player).bomb.isActive = FALSE;
        return;
    }

    if (*player).bomb.timer.HasTicked() && (*player).bomb.timer == 0 {
        g_ItemManager.MagnetAllItems();
        g_Gui.ShowBombNamePortrait(
            ANM_SCRIPT_FACE_ENEMY_SPELLCARD_PORTRAIT as u32,
            TH_MARISA_A_BOMB_NAME,
        );
        (*player).bomb.duration = 250;
        (*player).stateTimer.SetCurrent(300);

        for i in 0..MARISA_A_BOMB_PROJECTILES {
            // Modulo 3 for the 3 colors of stars.
            // Since there are only 8 VMs the color distribution isn't evenly split.
            // Blue: 3
            // Green: 3
            // Red: 2
            (*g_AnmManager).SetNewScript(
                &mut (*player).bomb.vms[i],
                ANM_SCRIPT_STARDUST_REVERIE_START + (i % 3) as i32,
            );
            (*player).bomb.projectilePosition[i] = (*player).position;

            let starAngle = i as f32 * ZUN_2PI / 8.0;
            (*player).bomb.projectileVelocity[i].x = starAngle.cos() * 2.0;
            (*player).bomb.projectileVelocity[i].y = starAngle.sin() * 2.0;
            (*player).bomb.projectileVelocity[i].z = 0.0;
        }
        g_SoundPlayer.PlaySoundId(SOUND_CHARGE_2);
        ScreenEffect_RegisterChain(SCREEN_EFFECT_SHAKE, 120, 4, 1, 0);
    } else {
        for i in 0..MARISA_A_BOMB_PROJECTILES {
            (*player).bomb.projectilePosition[i] +=
                (*player).bomb.projectileVelocity[i] * g_Supervisor.gameSpeed;

            if (*player).bomb.timer.HasTicked()
                && !MULTIPLE_OF((*player).bomb.timer.current, 3)
            {
                (*player).cancelRegions[i].pos.x = (*player).bomb.projectilePosition[i].x;
                (*player).cancelRegions[i].pos.y = (*player).bomb.projectilePosition[i].y;
                (*player).cancelRegions[i].size.x = 128.0;
                (*player).cancelRegions[i].size.y = 128.0;
                (*player).damageRegionSize[i].x = 128.0;
                (*player).damageRegionSize[i].y = 128.0;
                (*player).damageRegionPosition[i] = (*player).bomb.projectilePosition[i];
                (*player).damageRegionDamage[i] = 8;
            }
            (*g_AnmManager).RunAnm(&mut (*player).bomb.vms[i]);
        }
    }
    (*player).playerState = PLAYER_STATE_INVULNERABLE;
    (*player).bomb.timer.Tick();
}

pub unsafe extern "C" fn BombMarisaADraw(player: *mut Player) {
    DarkenViewport(player);
    let mut vm = (*player).bomb.vms.as_mut_ptr();
    for i in 0..MARISA_A_BOMB_PROJECTILES {
        (*vm).pos = (*player).bomb.projectilePosition[i];
        (*vm).pos.x += g_GameManager.gameRegionPosition.x;
        (*vm).pos.y += g_GameManager.gameRegionPosition.y;
        (*vm).pos.z = 0.0;
        (*vm).scaleX = 3.2;
        (*vm).scaleY = 3.2;
        (*g_AnmManager).Draw2DRotated(vm);

        (*vm).pos -= (*player).bomb.projectileVelocity[i] * 6.0;
        (*vm).pos.x += -32.0;
        (*vm).pos.y += -32.0;
        (*vm).pos.z = 0.0;
        (*vm).scaleX = 2.2;
        (*vm).scaleY = 2.2;
        (*g_AnmManager).Draw2DRotated(vm);

        (*vm).pos -= (*player).bomb.projectileVelocity[i] * 2.0;
        (*vm).pos.x += 64.0;
        (*vm).pos.y += 64.0;
        (*vm).pos.z = 0.0;

        (*vm).pos -= (*player).bomb.projectileVelocity[i] * 2.0;
        (*vm).pos.x += -32.0;
        (*vm).pos.y += -32.0;
        (*vm).pos.z = 0.0;
        (*vm).scaleX = 1.0;
        (*vm).scaleY = 1.0;
        (*g_AnmManager).Draw2DRotated(vm);
        vm = vm.add(1);
    }
}

pub unsafe extern "C" fn BombMarisaBCalc(player: *mut Player) {
    if (*player).bomb.timer >= (*player).bomb.duration {
        g_Gui.EndPlayerSpellcard();
        (*player).bomb.isActive = FALSE;
        (*player).speedMultiplierDuringBomb.x = 1.0;
        (*player).speedMultiplierDuringBomb.y = 1.0;
        return;
    }

    if (*player).bomb.timer.HasTicked() && (*player).bomb.timer == 0 {
        g_ItemManager.MagnetAllItems();
        g_Gui.ShowBombNamePortrait(
            ANM_SCRIPT_FACE_BOMB_PORTRAIT as u32,
            TH_MARISA_B_BOMB_NAME,
        );
        (*player).bomb.duration = 300;
        (*player).stateTimer.SetCurrent(360);

        for i in 0..MARISA_B_BOMB_PROJECTILES {
            (*g_AnmManager).SetNewScript(
                &mut (*player).bomb.vms[i],
                ANM_SCRIPT_MASTER_SPARK_START + i as i32,
            );
            (*player).bomb.projectilePosition[i] = (*player).position;
        }

        g_SoundPlayer.PlaySoundId(SOUND_MASTER_SPARK);
        (*player).speedMultiplierDuringBomb.x = 0.3;
        (*player).speedMultiplierDuringBomb.y = 0.3;
    } else {
        if (*player).bomb.timer == 60 {
            ScreenEffect_RegisterChain(SCREEN_EFFECT_SHAKE, 60, 1, 7, 0);
        } else if (*player).bomb.timer == 120 {
            ScreenEffect_RegisterChain(SCREEN_EFFECT_SHAKE, 200, 24, 0, 0);
        }

        if (*player).bomb.timer.HasTicked()
            && !MULTIPLE_OF((*player).bomb.timer.current, 4)
        {
            (*player).cancelRegions[0].pos.x = GAME_REGION_CENTER_X;
            (*player).cancelRegions[0].pos.y = (*player).position.y / 2.0;
            (*player).cancelRegions[0].size.x = GAME_REGION_WIDTH;
            (*player).cancelRegions[0].size.y = (*player).position.y;
            (*player).damageRegionSize[0].x = GAME_REGION_WIDTH;
            (*player).damageRegionSize[0].y = (*player).position.y;
            (*player).damageRegionPosition[0].x = (*player).cancelRegions[0].pos.x;
            (*player).damageRegionPosition[0].y = (*player).cancelRegions[0].pos.y;
            (*player).damageRegionDamage[0] = 12;
        }

        (*g_AnmManager).RunAnm(&mut (*player).bomb.vms[0]);
        (*g_AnmManager).RunAnm(&mut (*player).bomb.vms[1]);
        (*g_AnmManager).RunAnm(&mut (*player).bomb.vms[2]);
        (*g_AnmManager).RunAnm(&mut (*player).bomb.vms[3]);
    }

    (*player).playerState = PLAYER_STATE_INVULNERABLE;
    (*player).bomb.timer.Tick();
}

pub unsafe extern "C" fn BombMarisaBDraw(player: *mut Player) {
    DarkenViewport(player);
    let mut vm = (*player).bomb.vms.as_mut_ptr();
    for i in 0..MARISA_B_BOMB_PROJECTILES {
        let angle = (((ZUN_PI / 5.0) * i as f32) / 3.0 - ZUN_PI) + (ZUN_2PI / 5.0);
        (*vm).pos = (*player).position;
        let spriteHeight = (*(*vm).sprite).height;
        (*vm).pos.x += (angle.cos() * spriteHeight * (*vm).scaleY) / 2.0;
        (*vm).pos.y += (angle.sin() * spriteHeight * (*vm).scaleY) / 2.0;
        let newAngle = ZUN_HALF_PI - angle;
        (*vm).rotation.z = ReduceAngleAdd(newAngle, ZUN_PI);
        (*vm).pos.x += g_GameManager.gameRegionPosition.x;
        (*vm).pos.y += g_GameManager.gameRegionPosition.y;
        (*vm).pos.z = 0.0;
        (*g_AnmManager).Draw2DRotated(vm);
        vm = vm.add(1);
    }
}
