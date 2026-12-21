//! Port of `EffectManager.hpp` + `EffectManager.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ffi::c_void;

use crate::AnmIdx::*;
use crate::AnmManager::{g_AnmManager, SCRIPT_RUNNING};
use crate::Chain::*;
use crate::Effect::*;
use crate::GameManager::{
    g_GameManager, DummyStage, ExtraStage, Stage1, Stage2, Stage3, Stage4, Stage5, Stage6,
};
use crate::Global::g_Rng;
use crate::Supervisor::g_Supervisor;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::*;

pub const MAX_EFFECT_COUNT: usize = 512;

// ParticleEffects (EffectManager.hpp)
pub const PARTICLE_POP: i32 = 0;
pub const PARTICLE_SWIRL: i32 = 1;
pub const PARTICLE_POP_LARGE: i32 = 2;
pub const PARTICLE_BOMB_FLASH: i32 = 3;
pub const PARTICLE_SPARK: i32 = 4;
pub const PARTICLE_SPARK_RED: i32 = 5;
pub const PARTICLE_SPARK_GREEN: i32 = 6;
pub const PARTICLE_SPARK_BLUE: i32 = 7;
pub const PARTICLE_SPARK_SMALL: i32 = 8;
pub const PARTICLE_SPARK_RED_SMALL: i32 = 9;
pub const PARTICLE_SPARK_GREEN_SMALL: i32 = 10;
pub const PARTICLE_SPARK_BLUE_SMALL: i32 = 11;
pub const PARTICLE_FLASH: i32 = 12;
pub const PARTICLE_SPELL_ORBIT: i32 = 13;
pub const PARTICLE_SPELL_ORBIT_DUPE: i32 = 14;
pub const PARTICLE_SPELL_ORBIT_DUPE2: i32 = 15;
pub const PARTICLE_SPELL_BACKGROUND: i32 = 16;
pub const PARTICLE_GLOW: i32 = 17;
pub const PARTICLE_DIM_GLOW: i32 = 18;
pub const PARTICLE_DIM_SPARK: i32 = 19;

// SparkEffects (stored in Enemy::deathSparkParticle: u8)
pub const SPARK_TYPE_WHITE: u8 = 0;
pub const SPARK_TYPE_RED: u8 = 1;
pub const SPARK_TYPE_GREEN: u8 = 2;
pub const SPARK_TYPE_BLUE: u8 = 3;
pub const SPARK_TYPE_WHITE_SMALL: u8 = 4;
pub const SPARK_TYPE_RED_SMALL: u8 = 5;
pub const SPARK_TYPE_GREEN_SMALL: u8 = 6;
pub const SPARK_TYPE_BLUE_SMALL: u8 = 7;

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

// ---------------------------------------------------------------------------
// Effect update callbacks
// ---------------------------------------------------------------------------

pub unsafe fn Effect_RandomSpray(effect: *mut Effect) -> i32 {
    if (*effect).timer.current == 0 && (*effect).timer.current != (*effect).timer.previous {
        (*effect).velocity.x = (g_Rng.GetRandomF32InRange(256.0) - 128.0) / 12.0;
        (*effect).velocity.y = (g_Rng.GetRandomF32InRange(256.0) - 128.0) / 12.0;
        (*effect).velocity.z = 0.0;

        (*effect).acceleration = -(*effect).velocity / 19.0;
    }

    (*effect).position += (*effect).velocity * g_Supervisor.gameSpeed;
    (*effect).velocity += (*effect).acceleration * g_Supervisor.gameSpeed;

    EFFECT_CALLBACK_RESULT_DONE
}

pub unsafe fn Effect_RandomSprayLarge(effect: *mut Effect) -> i32 {
    if (*effect).timer.current == 0 && (*effect).timer.current != (*effect).timer.previous {
        (*effect).velocity.x = (g_Rng.GetRandomF32InRange(256.0) - 128.0) * 4.0 / 33.0;
        (*effect).velocity.y = (g_Rng.GetRandomF32InRange(256.0) - 128.0) * 4.0 / 33.0;
        (*effect).velocity.z = 0.0;

        (*effect).acceleration = -(*effect).velocity / 20.0;
    }

    (*effect).position += (*effect).velocity * g_Supervisor.gameSpeed;
    (*effect).velocity += (*effect).acceleration * g_Supervisor.gameSpeed;

    EFFECT_CALLBACK_RESULT_DONE
}

pub unsafe fn Effect_Move(effect: *mut Effect) -> i32 {
    (*effect).position += (*effect).velocity * g_Supervisor.gameSpeed;
    (*effect).velocity += (*effect).acceleration * g_Supervisor.gameSpeed;

    EFFECT_CALLBACK_RESULT_DONE
}

pub unsafe fn Effect_SpellOrbit(effect: *mut Effect) -> i32 {
    let mut orbitAxis = D3DXVec3Normalize(&(*effect).direction);
    let mut rotationMatrix = D3DXMATRIX::zero();

    let sine = (*effect).angle.sin();
    let cosine = (*effect).angle.cos();

    (*effect).quaternion.x = orbitAxis.x * sine;
    (*effect).quaternion.y = orbitAxis.y * sine;
    (*effect).quaternion.z = orbitAxis.z * sine;
    (*effect).quaternion.w = cosine;
    D3DXMatrixRotationQuaternion(&mut rotationMatrix, &(*effect).quaternion);

    // Equivalent to D3DXVec3Cross(&orbit, &orbitAxis, &D3DXVECTOR3(0.0f, 0.0f, 1.0f)).
    let mut orbit = D3DXVECTOR3::new(
        orbitAxis.y * 1.0 - orbitAxis.z * 0.0,
        orbitAxis.z * 0.0 - orbitAxis.x * 1.0,
        orbitAxis.x * 0.0 - orbitAxis.y * 0.0,
    );

    if orbit.x * orbit.x + orbit.y * orbit.y + orbit.z * orbit.z < 0.00001 {
        // BUG (kept): this sets orbitAxis instead of orbit.
        orbitAxis = D3DXVECTOR3::new(1.0, 0.0, 0.0);
    } else {
        orbit = D3DXVec3Normalize(&orbit);
    }

    orbit = orbit * (*effect).radius;
    let orbitIn = orbit;
    D3DXVec3TransformCoord(&mut orbit, &orbitIn, &rotationMatrix);
    orbit.z *= 6.0;

    (*effect).position = orbit + (*effect).offset;

    if (*effect).isFadingOut != 0 {
        (*effect).fadeOutTimer = (*effect).fadeOutTimer.wrapping_add(1);
        if (*effect).fadeOutTimer >= 16 {
            return EFFECT_CALLBACK_RESULT_STOP;
        }

        let fade = 1.0 - ((*effect).fadeOutTimer as f32) / 16.0;
        (*effect).vm.color = COLOR_SET_ALPHA2((*effect).vm.color, (fade * 255.0) as u32);
        (*effect).vm.scaleX = 2.0 - fade;
        (*effect).vm.scaleY = 2.0 - fade;
    }

    EFFECT_CALLBACK_RESULT_DONE
}

pub unsafe fn Effect_RandomAttract(effect: *mut Effect) -> i32 {
    let mut temp: f32;

    if (*effect).timer.current == 0 && (*effect).timer.current != (*effect).timer.previous {
        (*effect).offset = (*effect).position;

        temp = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;
        (*effect).direction.x = temp.cos();
        (*effect).direction.y = temp.sin();
        (*effect).direction.z = 0.0;
    }

    temp = RAMP_DOWN(256.0, timer_as_f32(&(*effect).timer), 60.0);

    (*effect).position = (*effect).direction * temp + (*effect).offset;

    EFFECT_CALLBACK_RESULT_DONE
}

pub unsafe fn Effect_RandomAttractSlow(effect: *mut Effect) -> i32 {
    let mut temp: f32;

    if (*effect).timer.current == 0 && (*effect).timer.current != (*effect).timer.previous {
        (*effect).offset = (*effect).position;

        temp = g_Rng.GetRandomF32InRange(ZUN_2PI) - ZUN_PI;
        (*effect).direction.x = temp.cos();
        (*effect).direction.y = temp.sin();
        (*effect).direction.z = 0.0;
    }

    temp = RAMP_DOWN(256.0, timer_as_f32(&(*effect).timer), 240.0);

    (*effect).position = (*effect).direction * temp + (*effect).offset;

    EFFECT_CALLBACK_RESULT_DONE
}

pub static mut g_Effects: [EffectInfo; 20] = [
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_POP,
        updateCallback: None,
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SWIRL,
        updateCallback: None,
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_POP_LARGE,
        updateCallback: None,
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_FLASH_LARGE,
        updateCallback: Some(Effect_RandomSprayLarge as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPARK,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPARK_RED,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPARK_GREEN,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPARK_BLUE,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SMALL_SPARK,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SMALL_SPARK_RED,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SMALL_SPARK_GREEN,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SMALL_SPARK_BLUE,
        updateCallback: Some(Effect_RandomSpray as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_FLASH,
        updateCallback: None,
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPELL_ORBIT,
        updateCallback: Some(Effect_SpellOrbit as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPELL_ORBIT,
        updateCallback: Some(Effect_SpellOrbit as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_SPELL_ORBIT,
        updateCallback: Some(Effect_SpellOrbit as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_EFFECTS_SPELLCARD_BACKGROUND,
        updateCallback: None,
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_GLOW,
        updateCallback: Some(Effect_RandomAttract as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_DIM_GLOW,
        updateCallback: Some(Effect_RandomAttractSlow as EffectUpdateCallback),
    },
    EffectInfo {
        anmScript: ANM_SCRIPT_PARTICLE_DIM_SPARK,
        updateCallback: Some(Effect_Move as EffectUpdateCallback),
    },
];

// ---------------------------------------------------------------------------
// EffectManager
// ---------------------------------------------------------------------------

pub struct EffectManager {
    pub nextIndex: i32,
    pub activeEffects: i32,
    pub effects: [Effect; MAX_EFFECT_COUNT + 1],
}

impl EffectManager {
    pub fn new() -> EffectManager {
        let mut mgr: EffectManager = unsafe { core::mem::zeroed() };
        mgr.Reset();
        mgr
    }

    pub fn Reset(&mut self) {
        // ZERO_MEMORY(this)
        unsafe {
            core::ptr::write_bytes(self as *mut EffectManager, 0, 1);
        }
    }

    pub unsafe fn SpawnParticles(
        &mut self,
        effectId: i32,
        pos: *mut D3DXVECTOR3,
        mut count: i32,
        tint: D3DCOLOR,
    ) -> *mut Effect {
        let base = self.effects.as_mut_ptr();
        let mut effect: *mut Effect = base.add(self.nextIndex as usize);
        let mut i: i32 = 0;
        while i < MAX_EFFECT_COUNT as i32 {
            self.nextIndex += 1;
            if self.nextIndex >= MAX_EFFECT_COUNT as i32 {
                self.nextIndex = 0;
            }
            if (*effect).inUseFlag != 0 {
                if self.nextIndex == 0 {
                    effect = base;
                } else {
                    effect = effect.add(1);
                }
                i += 1;
                continue;
            }

            (*effect).inUseFlag = 1;
            (*effect).effectId = effectId as i8;
            (*effect).position = *pos;

            (*g_AnmManager).SetScript(&mut (*effect).vm, g_Effects[effectId as usize].anmScript);

            (*effect).vm.color = tint;
            (*effect).updateCallback = g_Effects[effectId as usize].updateCallback;
            set_timer_zero(&mut (*effect).timer);
            (*effect).isFadingOut = 0;
            (*effect).fadeOutTimer = 0;

            count -= 1;
            if count == 0 {
                break;
            }

            if self.nextIndex == 0 {
                effect = base;
            } else {
                effect = effect.add(1);
            }
            i += 1;
        }

        if i >= MAX_EFFECT_COUNT as i32 {
            base.add(MAX_EFFECT_COUNT)
        } else {
            effect
        }
    }
}

pub static mut g_EffectManager: EffectManager = unsafe { core::mem::zeroed() };
pub static mut g_EffectManagerExecChain: ChainElem = ChainElem::zeroed();
pub static mut g_EffectManagerDrawChain: ChainElem = ChainElem::zeroed();

pub unsafe extern "C" fn EffectManager_OnUpdate(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut EffectManager;
    let base = (*mgr).effects.as_mut_ptr();
    (*mgr).activeEffects = 0;
    for i in 0..MAX_EFFECT_COUNT {
        let effect = base.add(i);
        if (*effect).inUseFlag == 0 {
            continue;
        }

        (*mgr).activeEffects += 1;
        if let Some(callback) = (*effect).updateCallback {
            if callback(effect) != EFFECT_CALLBACK_RESULT_DONE {
                (*effect).inUseFlag = 0;
            }
        }

        if (*g_AnmManager).RunAnm(&mut (*effect).vm) != SCRIPT_RUNNING {
            (*effect).inUseFlag = 0;
        }

        (*effect).timer.Tick();
    }

    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn EffectManager_OnDraw(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut EffectManager;
    let base = (*mgr).effects.as_mut_ptr();
    for i in 0..MAX_EFFECT_COUNT {
        let effect = base.add(i);
        if (*effect).inUseFlag == 0 {
            continue;
        }

        (*effect).vm.pos = (*effect).position;
        (*g_AnmManager).Draw3DRotated(&mut (*effect).vm);
    }

    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn EffectManager_AddedCallback(arg: *mut c_void) -> i32 {
    let mgr = arg as *mut EffectManager;
    (*mgr).Reset();
    match g_GameManager.currentStage {
        DummyStage | Stage1 => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff01.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        Stage2 => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff02.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        Stage3 => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff03.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        Stage4 => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff04.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        Stage5 => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff05.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        Stage6 => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff05.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        ExtraStage => {
            if (*g_AnmManager).LoadAnm(ANM_FILE_EFFECTS, "data/eff04.anm", ANM_OFFSET_EFFECTS)
                != ZUN_SUCCESS
            {
                return ZUN_ERROR;
            }
        }
        _ => {}
    }
    ZUN_SUCCESS
}

pub unsafe extern "C" fn EffectManager_DeletedCallback(_arg: *mut c_void) -> i32 {
    (*g_AnmManager).UnloadAnm(ANM_FILE_EFFECTS);

    ZUN_SUCCESS
}

pub unsafe fn EffectManager_RegisterChain() -> ZunResult {
    let mgr: *mut EffectManager = core::ptr::addr_of_mut!(g_EffectManager);
    (*mgr).Reset();

    g_EffectManagerExecChain.SetCallback(Some(EffectManager_OnUpdate));
    g_EffectManagerExecChain.addedCallback = Some(EffectManager_AddedCallback);
    g_EffectManagerExecChain.deletedCallback = Some(EffectManager_DeletedCallback);
    g_EffectManagerExecChain.arg = mgr as *mut c_void;

    if g_FuncChain.AddToCalcChain(
        core::ptr::addr_of_mut!(g_EffectManagerExecChain),
        TH_CHAIN_PRIO_CALC_EFFECTMANAGER,
    ) != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    g_EffectManagerDrawChain.SetCallback(Some(EffectManager_OnDraw));
    g_EffectManagerDrawChain.arg = mgr as *mut c_void;
    g_FuncChain.AddToDrawChain(
        core::ptr::addr_of_mut!(g_EffectManagerDrawChain),
        TH_CHAIN_PRIO_DRAW_EFFECTMANAGER,
    );

    ZUN_SUCCESS
}

pub unsafe fn EffectManager_CutChain() {
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_EffectManagerExecChain));
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_EffectManagerDrawChain));
}
