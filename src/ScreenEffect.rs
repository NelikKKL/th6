//! Port of `ScreenEffect.hpp` + `ScreenEffect.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::AnmManager::{g_AnmManager, VertexDiffuseXyzrwh};
use crate::Chain::*;
use crate::Global::g_Rng;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{self, *};

// ---------------------------------------------------------------------------
// ScreenEffect.hpp
// ---------------------------------------------------------------------------

pub const SCREEN_EFFECT_FADE_IN: i32 = 0;
pub const SCREEN_EFFECT_SHAKE: i32 = 1;
pub const SCREEN_EFFECT_FADE_OUT: i32 = 2;

#[repr(C)]
pub struct ScreenEffect {
    pub r#type: i32,
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    // unreferenced_fields(0x4)
    pub fadeAlpha: i32,
    pub duration: i32,
    pub genericParam: i32,   // effectParam1
    pub shakinessParam: i32, // effectParam2
    pub unusedParam: i32,
    pub timer: ZunTimer,
}

impl ScreenEffect {
    pub const fn new() -> ScreenEffect {
        ScreenEffect {
            r#type: 0,
            calcChain: core::ptr::null_mut(),
            drawChain: core::ptr::null_mut(),
            fadeAlpha: 0,
            duration: 0,
            genericParam: 0,
            shakinessParam: 0,
            unusedParam: 0,
            timer: ZunTimer::new(),
        }
    }
}

/// `(f32)effect->timer` — ZunTimer's `operator f32()` is `current + subFrame`.
#[inline]
fn timer_as_f32(timer: &ZunTimer) -> f32 {
    timer.current as f32 + timer.subFrame
}

/// `effect->timer = value` (`ZunTimer::SetCurrent`, which is not exposed by
/// `ZunTimer.rs`; keep the exact field effects).
#[inline]
unsafe fn timer_set(timer: &mut ZunTimer, value: i32) {
    timer.SetCurrent(value);
}

pub static mut g_ScreenEffect: ScreenEffect = ScreenEffect::new(); // UNUSED FOREVER

pub unsafe fn ScreenEffect_Clear(color: D3DCOLOR) {
    let dev = dx::dev();
    dev.Clear(
        0,
        core::ptr::null(),
        D3DCLEAR_TARGET | D3DCLEAR_ZBUFFER,
        color,
        1.0,
        0,
    );
    if FAILED(dev.Present(
        core::ptr::null(),
        core::ptr::null(),
        core::ptr::null(),
        core::ptr::null(),
    )) {
        dev.Reset(&g_Supervisor.presentParameters);
    }
    dev.Clear(
        0,
        core::ptr::null(),
        D3DCLEAR_TARGET | D3DCLEAR_ZBUFFER,
        color,
        1.0,
        0,
    );
    if FAILED(dev.Present(
        core::ptr::null(),
        core::ptr::null(),
        core::ptr::null(),
        core::ptr::null(),
    )) {
        dev.Reset(&g_Supervisor.presentParameters);
    }
}

/// Why is this not in GameWindow.cpp? Don't ask me...
pub unsafe fn ScreenEffect_SetViewport(color: D3DCOLOR) {
    g_Supervisor.viewport.X = 0;
    g_Supervisor.viewport.Y = 0;
    g_Supervisor.viewport.Width = GAME_WINDOW_WIDTH as u32;
    g_Supervisor.viewport.Height = GAME_WINDOW_HEIGHT as u32;
    g_Supervisor.viewport.MinZ = 0.0;
    g_Supervisor.viewport.MaxZ = 1.0;
    dx::dev().SetViewport(&g_Supervisor.viewport);
    ScreenEffect_Clear(color);
}

pub unsafe extern "C" fn ScreenEffect_CalcFadeIn(arg: *mut c_void) -> ChainCallbackResult {
    let effect = arg as *mut ScreenEffect;

    if (*effect).duration != 0 {
        (*effect).fadeAlpha =
            RAMP_DOWN(255.0, timer_as_f32(&(*effect).timer), (*effect).duration as f32) as i32;
        if (*effect).fadeAlpha < 0 {
            (*effect).fadeAlpha = 0;
        }
    }

    if (*effect).timer >= (*effect).duration {
        return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
    }

    (*effect).timer.Tick();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe fn ScreenEffect_DrawRect(rect: *mut FloatRect, rectColor: D3DCOLOR) {
    let mut vertices = [VertexDiffuseXyzrwh::default(); 4];

    vertices[0].position = D3DXVECTOR3::new((*rect).left, (*rect).top, 0.0);
    vertices[1].position = D3DXVECTOR3::new((*rect).right, (*rect).top, 0.0);
    vertices[2].position = D3DXVECTOR3::new((*rect).left, (*rect).bottom, 0.0);
    vertices[3].position = D3DXVECTOR3::new((*rect).right, (*rect).bottom, 0.0);
    vertices[0].position_w = 1.0;
    vertices[1].position_w = 1.0;
    vertices[2].position_w = 1.0;
    vertices[3].position_w = 1.0;
    vertices[0].diffuse = rectColor;
    vertices[1].diffuse = rectColor;
    vertices[2].diffuse = rectColor;
    vertices[3].diffuse = rectColor;

    let dev = dx::dev();
    if g_Supervisor.IsColorCompositingDisabled() == 0 {
        dev.SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_SELECTARG1);
        dev.SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_SELECTARG1);
    }
    dev.SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_DIFFUSE);
    dev.SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_DIFFUSE);
    if g_Supervisor.IsDepthTestDisabled() == 0 {
        dev.SetRenderState(D3DRS_ZFUNC, D3DCMP_ALWAYS);
        dev.SetRenderState(D3DRS_ZWRITEENABLE, FALSE as u32);
    }

    dev.SetRenderState(D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA);
    dev.SetVertexShader(D3DFVF_DIFFUSE | D3DFVF_XYZRHW);
    dev.DrawPrimitiveUP(
        D3DPT_TRIANGLESTRIP,
        2,
        vertices.as_ptr() as *const c_void,
        core::mem::size_of::<VertexDiffuseXyzrwh>() as u32,
    );
    let anm = &mut *g_AnmManager;
    anm.ClearVertexShader();
    anm.ClearSprite();
    anm.ClearTexture();
    anm.ClearColorOp();
    anm.ClearBlendMode();
    anm.ClearZWrite();

    if g_Supervisor.IsColorCompositingDisabled() == 0 {
        dev.SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_MODULATE);
        dev.SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE);
    }
    dev.SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_TEXTURE);
    dev.SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_TEXTURE);
    dev.SetRenderState(D3DRS_ZFUNC, D3DCMP_LESSEQUAL);
}

pub unsafe extern "C" fn ScreenEffect_CalcFadeOut(arg: *mut c_void) -> ChainCallbackResult {
    let effect = arg as *mut ScreenEffect;

    if (*effect).duration != 0 {
        (*effect).fadeAlpha =
            RAMP_UP(255.0, timer_as_f32(&(*effect).timer), (*effect).duration as f32) as i32;
        if (*effect).fadeAlpha < 0 {
            (*effect).fadeAlpha = 0;
        }
    }

    if (*effect).timer >= (*effect).duration {
        return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
    }

    (*effect).timer.Tick();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ScreenEffect_DrawFadeIn(arg: *mut c_void) -> ChainCallbackResult {
    let effect = arg as *mut ScreenEffect;
    let mut fadeRect = FloatRect {
        left: 0.0,
        top: 0.0,
        right: GAME_WINDOW_WIDTH as f32,
        bottom: GAME_WINDOW_HEIGHT as f32,
    };

    g_Supervisor.viewport.X = 0;
    g_Supervisor.viewport.Y = 0;
    g_Supervisor.viewport.Width = GAME_WINDOW_WIDTH as u32;
    g_Supervisor.viewport.Height = GAME_WINDOW_HEIGHT as u32;
    dx::dev().SetViewport(&g_Supervisor.viewport);
    ScreenEffect_DrawRect(
        &mut fadeRect as *mut FloatRect,
        COLOR_SET_UNMASKED((*effect).genericParam as u32, (*effect).fadeAlpha as u32),
    );
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ScreenEffect_DrawFadeOut(arg: *mut c_void) -> ChainCallbackResult {
    let effect = arg as *mut ScreenEffect;
    let mut fadeRect = FloatRect {
        left: GAME_REGION_POS_X,
        top: GAME_REGION_POS_Y,
        right: GAME_REGION_POS_RIGHT,
        bottom: GAME_REGION_POS_BOTTOM,
    };
    ScreenEffect_DrawRect(
        &mut fadeRect as *mut FloatRect,
        COLOR_SET_UNMASKED((*effect).genericParam as u32, (*effect).fadeAlpha as u32),
    );
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ScreenEffect_ShakeScreen(arg: *mut c_void) -> ChainCallbackResult {
    let effect = arg as *mut ScreenEffect;

    if crate::GameManager::g_GameManager.isTimeStopped != 0 {
        crate::GameManager::g_GameManager.gameRegionPosition.x = GAME_REGION_POS_X;
        crate::GameManager::g_GameManager.gameRegionPosition.y = GAME_REGION_POS_Y;
        crate::GameManager::g_GameManager.gameRegionSize.x = GAME_REGION_WIDTH;
        crate::GameManager::g_GameManager.gameRegionSize.y = GAME_REGION_HEIGHT;
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }

    (*effect).timer.Tick();
    if (*effect).timer >= (*effect).duration {
        crate::GameManager::g_GameManager.gameRegionPosition.x = GAME_REGION_POS_X;
        crate::GameManager::g_GameManager.gameRegionPosition.y = GAME_REGION_POS_Y;
        crate::GameManager::g_GameManager.gameRegionSize.x = GAME_REGION_WIDTH;
        crate::GameManager::g_GameManager.gameRegionSize.y = GAME_REGION_HEIGHT;
        return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
    }

    let screenOffset = (((timer_as_f32(&(*effect).timer)
        * ((*effect).shakinessParam - (*effect).genericParam) as f32)
        / (*effect).duration as f32)
        + (*effect).genericParam as f32);

    match g_Rng.GetRandomU32InRange(3) {
        0 => {
            crate::GameManager::g_GameManager.gameRegionPosition.x = GAME_REGION_POS_X;
            crate::GameManager::g_GameManager.gameRegionSize.x = GAME_REGION_WIDTH;
        }
        1 => {
            crate::GameManager::g_GameManager.gameRegionPosition.x = GAME_REGION_POS_X + screenOffset;
            crate::GameManager::g_GameManager.gameRegionSize.x = GAME_REGION_WIDTH - screenOffset;
        }
        2 => {
            crate::GameManager::g_GameManager.gameRegionPosition.x = GAME_REGION_POS_X;
            crate::GameManager::g_GameManager.gameRegionSize.x = GAME_REGION_WIDTH - screenOffset;
        }
        _ => {}
    }

    match g_Rng.GetRandomU32InRange(3) {
        0 => {
            crate::GameManager::g_GameManager.gameRegionPosition.y = GAME_REGION_POS_Y;
            crate::GameManager::g_GameManager.gameRegionSize.y = GAME_REGION_HEIGHT;
        }
        1 => {
            crate::GameManager::g_GameManager.gameRegionPosition.y = GAME_REGION_POS_Y + screenOffset;
            crate::GameManager::g_GameManager.gameRegionSize.y = GAME_REGION_HEIGHT - screenOffset;
        }
        2 => {
            crate::GameManager::g_GameManager.gameRegionPosition.y = GAME_REGION_POS_Y;
            crate::GameManager::g_GameManager.gameRegionSize.y = GAME_REGION_HEIGHT - screenOffset;
        }
        _ => {}
    }

    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn ScreenEffect_AddedCallback(arg: *mut c_void) -> ZunResult {
    let effect = arg as *mut ScreenEffect;
    timer_set(&mut (*effect).timer, 0);
    ZUN_SUCCESS
}

unsafe extern "C" fn ScreenEffect_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let effect = arg as *mut ScreenEffect;
    (*(*effect).calcChain).deletedCallback = None;
    g_FuncChain.Cut((*effect).drawChain);
    (*effect).drawChain = core::ptr::null_mut();
    drop(Box::from_raw(effect));

    ZUN_SUCCESS
}

pub unsafe fn ScreenEffect_RegisterChain(
    r#type: i32,
    duration: u32,
    effectParam1: u32,
    effectParam2: u32,
    unusedEffectParam: u32,
) -> *mut ScreenEffect {
    let mut calcChain: *mut ChainElem = core::ptr::null_mut();
    let mut drawChain: *mut ChainElem = core::ptr::null_mut();

    let effect = Box::into_raw(Box::new(ScreenEffect::new()));

    if effect.is_null() {
        return core::ptr::null_mut();
    }

    match r#type {
        SCREEN_EFFECT_FADE_IN => {
            calcChain = g_FuncChain.CreateElem(Some(ScreenEffect_CalcFadeIn));
            drawChain = g_FuncChain.CreateElem(Some(ScreenEffect_DrawFadeIn));
        }
        SCREEN_EFFECT_SHAKE => {
            calcChain = g_FuncChain.CreateElem(Some(ScreenEffect_ShakeScreen));
        }
        SCREEN_EFFECT_FADE_OUT => {
            calcChain = g_FuncChain.CreateElem(Some(ScreenEffect_CalcFadeOut));
            drawChain = g_FuncChain.CreateElem(Some(ScreenEffect_DrawFadeOut));
        }
        _ => {}
    }

    if calcChain.is_null() {
        // Unknown effect type: the original would dereference NULL; bail out
        // safely instead of touching it.
        drop(Box::from_raw(effect));
        return core::ptr::null_mut();
    }

    (*calcChain).addedCallback = Some(ScreenEffect_AddedCallback);
    (*calcChain).deletedCallback = Some(ScreenEffect_DeletedCallback);
    (*calcChain).arg = effect as *mut c_void;
    (*effect).r#type = r#type;
    (*effect).duration = duration as i32;
    (*effect).genericParam = effectParam1 as i32;
    (*effect).shakinessParam = effectParam2 as i32;
    (*effect).unusedParam = unusedEffectParam as i32;

    if g_FuncChain.AddToCalcChain(calcChain, TH_CHAIN_PRIO_CALC_SCREENEFFECT) != ZUN_SUCCESS {
        return core::ptr::null_mut();
    }

    if !drawChain.is_null() {
        (*drawChain).arg = effect as *mut c_void;
        g_FuncChain.AddToDrawChain(drawChain, TH_CHAIN_PRIO_DRAW_SCREENEFFECT);
    }

    (*effect).calcChain = calcChain;
    (*effect).drawChain = drawChain;
    effect
}
