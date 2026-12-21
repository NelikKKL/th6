//! Port of `Effect.hpp`.
//!
//! `EffectCallbackResult` is modelled as `i32` constants; the update callback
//! is an optional plain Rust function pointer (`NULL` in C++ -> `None`).

#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use crate::AnmManager::AnmVm;
use crate::ZunTimer::ZunTimer;
use crate::dx::{D3DCOLOR, D3DXQUATERNION, D3DXVECTOR3};

pub const EFFECT_CALLBACK_RESULT_STOP: i32 = 0;
pub const EFFECT_CALLBACK_RESULT_DONE: i32 = 1;

pub type EffectUpdateCallback = unsafe fn(*mut Effect) -> i32;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Effect {
    pub vm: AnmVm,
    pub position: D3DXVECTOR3,
    pub velocity: D3DXVECTOR3,
    pub acceleration: D3DXVECTOR3,
    pub offset: D3DXVECTOR3,
    pub direction: D3DXVECTOR3,
    pub quaternion: D3DXQUATERNION,
    pub radius: f32,
    pub angle: f32,
    pub timer: ZunTimer,
    pub updateCallback: Option<EffectUpdateCallback>,
    pub inUseFlag: i8,
    pub effectId: i8,
    pub isFadingOut: i8,
    pub fadeOutTimer: i8,
}

impl Default for Effect {
    fn default() -> Self {
        // C++ zero-initializes EffectManager.effects (ZERO_MEMORY), not via ctor.
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EffectInfo {
    pub anmScript: i32,
    pub updateCallback: Option<EffectUpdateCallback>,
}

impl Default for EffectInfo {
    fn default() -> Self {
        EffectInfo {
            anmScript: 0,
            updateCallback: None,
        }
    }
}

/// `unused_field(D3DCOLOR)` placeholder in EffectManager if ever needed.
pub type EffectD3DColor = D3DCOLOR;
