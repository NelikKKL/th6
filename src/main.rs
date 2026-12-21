//! Port of `main.cpp` (`WinMain`, `GameWindow`, Direct3D initialization).
//!
//! The Win32 message loop is replaced by three entry points called from
//! `web/js/main.js` through the `wasm_api` module:
//!
//! * [`GameMain_Init`] — everything `WinMain` does before the loop;
//! * [`GameMain_Frame`] — one iteration of `GameWindow::Render` (+ present);
//! * [`GameMain_Shutdown`] — everything `WinMain` does after the loop.
//!
//! `GameWindow_Present` stays public because the original also calls it from
//! the render loop and it is useful for forced redraws.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_mut, unused_assignments)]

use core::ffi::c_void;

use crate::AnmManager::{g_AnmManager, AnmManager};
use crate::Chain::*;
use crate::Global::*;
use crate::ScreenEffect::ScreenEffect_SetViewport;
use crate::SoundPlayer::g_SoundPlayer;
use crate::Stage::g_Stage;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::{self, *};
use crate::host;
use crate::i18n::*;

// D3D8 enum values used below (only the ones dx.rs does not expose).
const D3DSWAPEFFECT_DISCARD: u32 = 1;
const D3DSWAPEFFECT_FLIP: u32 = 2;
const D3DSWAPEFFECT_COPY: u32 = 3;
const D3DSWAPEFFECT_COPY_VSYNC: u32 = 4;
const D3DPRESENTFLAG_LOCKABLE_BACKBUFFER: u32 = 0x0000_0001;
const D3DDEVTYPE_HAL: u32 = 1;
const D3DDEVTYPE_REF: u32 = 2;
const D3DCREATE_SOFTWARE_VERTEXPROCESSING: u32 = 0x20;
const D3DCREATE_HARDWARE_VERTEXPROCESSING: u32 = 0x40;

const FRAME_TIME: f64 = 1000.0 / 60.0;

pub const RENDER_RESULT_KEEP_RUNNING: i32 = 0;
pub const RENDER_RESULT_EXIT_SUCCESS: i32 = 1;
pub const RENDER_RESULT_EXIT_ERROR: i32 = 2;

/// `GameWindow`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct GameWindow {
    pub window: *mut c_void,
    pub isAppClosing: BOOL,
    pub isAppActive: BOOL,
    pub showCursor: BOOL,
    pub curFrameTicks: u8,
    pub screenSaveActive: BOOL,
    pub lowPowerActive: BOOL,
    pub powerOffActive: BOOL,
}

impl GameWindow {
    pub const fn new() -> GameWindow {
        GameWindow {
            window: core::ptr::null_mut(),
            isAppClosing: FALSE,
            isAppActive: TRUE,
            showCursor: FALSE,
            curFrameTicks: 0,
            screenSaveActive: FALSE,
            lowPowerActive: FALSE,
            powerOffActive: FALSE,
        }
    }
}

impl Default for GameWindow {
    fn default() -> Self {
        Self::new()
    }
}

pub static mut g_GameWindow: GameWindow = GameWindow::new();

// ---------------------------------------------------------------------------
// Entry points replacing WinMain
// ---------------------------------------------------------------------------

/// `CheckForRunningGameInstance`: browsers already guarantee a single WASM
/// instance per page, so this succeeds.
pub unsafe fn CheckForRunningGameInstance() -> ZunResult {
    ZUN_SUCCESS
}

/// Everything `WinMain` does before entering the message loop.
pub unsafe fn GameMain_Init() -> i32 {
    if CheckForRunningGameInstance() != ZUN_SUCCESS {
        g_GameErrorContext.Flush();
        return 1;
    }

    if g_Supervisor.LoadConfig(TH_CONFIG_FILE) != ZUN_SUCCESS {
        g_GameErrorContext.Flush();
        return -1;
    }

    // A browser tab is always "windowed"; this selects the windowed code path
    // in `GameWindow_Frame` (vsync-style 60 Hz pacing) instead of the exclusive
    // fullscreen mode-switch logic.
    g_Supervisor.cfg.windowed = 1;

    if GameWindow_InitD3dInterface() != 0 {
        g_GameErrorContext.Flush();
        return 1;
    }

    g_GameWindow = GameWindow::new();
    GameWindow_CreateGameWindow(core::ptr::null_mut());

    if GameWindow_InitD3dRendering() != 0 {
        g_GameErrorContext.Flush();
        return 1;
    }

    g_SoundPlayer.InitializeDSound(g_GameWindow.window);
    crate::Global::Controller::GetJoystickCaps();
    crate::Global::Controller::ResetKeyboard();

    g_AnmManager = Box::into_raw(Box::new(AnmManager::new()));

    if Supervisor_RegisterChain() != ZUN_SUCCESS {
        g_GameErrorContext.Flush();
        return 1;
    }

    g_GameWindow.curFrameTicks = 0;
    g_GameWindow.isAppClosing = FALSE;
    g_GameWindow.isAppActive = TRUE;

    0
}

/// Everything `WinMain` does after the loop.
pub unsafe fn GameMain_Shutdown() {
    g_FuncChain.Release();
    g_SoundPlayer.StopBGM();

    if !g_AnmManager.is_null() {
        drop(Box::from_raw(g_AnmManager));
        g_AnmManager = core::ptr::null_mut();
    }

    let cfgBytes = g_Supervisor.cfg.to_bytes();
    FileSystem::WriteDataToFile(
        TH_CONFIG_FILE,
        cfgBytes.as_ptr() as *const c_void,
        cfgBytes.len(),
    );

    g_GameErrorContext.Flush();
}

// ---------------------------------------------------------------------------
// GameWindow
// ---------------------------------------------------------------------------

/// `GameWindow_Present`.
pub unsafe fn GameWindow_Present() {
    if FAILED(dx::dev().Present(
        core::ptr::null(),
        core::ptr::null(),
        core::ptr::null(),
        core::ptr::null(),
    )) {
        if !g_AnmManager.is_null() {
            (*g_AnmManager).ReleaseCurrentSurfaces();
        }
        dx::dev().Reset(&g_Supervisor.presentParameters);
        GameWindow_InitD3dDevice();
        g_Supervisor.forceRedrawFrames = 2;
    }
    if !g_AnmManager.is_null() {
        (*g_AnmManager).BackBufferEffects();
    }
    if g_Supervisor.forceRedrawFrames != 0 {
        g_Supervisor.forceRedrawFrames -= 1;
    }
}

static mut g_TickCountToEffectiveFramerate: i32 = 0;
static mut g_LastFrameTime: f64 = -1.0;

/// `GameWindow::Render` + present, called once per browser animation frame.
/// Returns `RENDER_RESULT_KEEP_RUNNING` (0), `RENDER_RESULT_EXIT_SUCCESS` (1)
/// or `RENDER_RESULT_EXIT_ERROR` (2).
pub unsafe fn GameMain_Frame() -> i32 {
    if g_GameWindow.isAppClosing != 0 {
        return RENDER_RESULT_EXIT_SUCCESS;
    }
    if g_GameWindow.isAppActive == 0 {
        return RENDER_RESULT_KEEP_RUNNING;
    }
    if g_LastFrameTime < 0.0 {
        g_LastFrameTime = host::time_ms() as f64;
    }

    'frames: loop {
        if g_GameWindow.curFrameTicks == 0 {
            // skip_frame:
            if g_Supervisor.cfg.frameskipConfig <= g_GameWindow.curFrameTicks {
                if g_Supervisor.ShouldForceBackbufferClear() != 0 {
                    let viewport = D3DVIEWPORT8 {
                        X: 0,
                        Y: 0,
                        Width: GAME_WINDOW_WIDTH as u32,
                        Height: GAME_WINDOW_HEIGHT as u32,
                        MinZ: 0.0,
                        MaxZ: 1.0,
                    };
                    dx::dev().SetViewport(&viewport);
                    dx::dev().Clear(
                        0,
                        core::ptr::null(),
                        D3DCLEAR_TARGET | D3DCLEAR_ZBUFFER,
                        g_Stage.sky.fogColor,
                        1.0,
                        0,
                    );
                    dx::dev().SetViewport(&g_Supervisor.viewport);
                }
                dx::dev().BeginScene();
                g_FuncChain.RunDrawChain();
                dx::dev().EndScene();
                dx::dev().SetTexture(0, 0);
            }

            g_Supervisor.viewport.X = 0;
            g_Supervisor.viewport.Y = 0;
            g_Supervisor.viewport.Width = GAME_WINDOW_WIDTH as u32;
            g_Supervisor.viewport.Height = GAME_WINDOW_HEIGHT as u32;
            dx::dev().SetViewport(&g_Supervisor.viewport);

            let res = g_FuncChain.RunCalcChain();
            g_SoundPlayer.PlaySounds();
            // `RunCalcChain` returns 0 on EXIT_GAME_SUCCESS, -1 on
            // EXIT_GAME_ERROR and otherwise the number of executed jobs.
            if res == 0 {
                return RENDER_RESULT_EXIT_SUCCESS;
            }
            if res == -1 {
                return RENDER_RESULT_EXIT_ERROR;
            }
            g_GameWindow.curFrameTicks += 1;
        }

        if g_Supervisor.IsWindowed() != 0 {
            if g_GameWindow.curFrameTicks != 0 {
                g_Supervisor.framerateMultiplier = 1.0;
                let curtime = host::time_ms() as f64;
                if curtime < g_LastFrameTime {
                    g_LastFrameTime = curtime;
                }
                let mut delta = (curtime - g_LastFrameTime).abs();
                if delta >= FRAME_TIME {
                    while delta >= FRAME_TIME {
                        g_LastFrameTime += FRAME_TIME;
                        delta -= FRAME_TIME;
                    }
                    if g_Supervisor.cfg.frameskipConfig < g_GameWindow.curFrameTicks {
                        // end_frame_skip:
                        GameWindow_Present();
                        end_frame();
                        return RENDER_RESULT_KEEP_RUNNING;
                    }
                    continue 'frames; // skip_frame
                }
            }
        }

        if g_Supervisor.IsWindowed() == 0 {
            if g_Supervisor.cfg.frameskipConfig >= g_GameWindow.curFrameTicks {
                GameWindow_Present();
                continue 'frames;
            }
            GameWindow_Present();
            end_frame();
            return RENDER_RESULT_KEEP_RUNNING;
        }

        return RENDER_RESULT_KEEP_RUNNING;
    }
}

/// Tail of `GameWindow::Render` (`end_frame_skip`): frame-regulator update and
/// frame counter reset.
unsafe fn end_frame() {
    if g_Supervisor.framerateMultiplier == 0.0 {
        if g_TickCountToEffectiveFramerate >= 2 {
            let curtime = host::time_ms();
            if curtime < g_Supervisor.lastFrameTime as u32 {
                g_Supervisor.lastFrameTime = curtime as i32;
            }
            let mut delta =
                (curtime as i32 - g_Supervisor.lastFrameTime) as f64 * 60.0 / 2.0 / 1000.0;
            delta /= (g_Supervisor.cfg.frameskipConfig + 1) as f64;
            let gameSpeed = if delta >= 0.865 {
                1.0
            } else if delta >= 0.6 {
                0.8
            } else {
                0.5
            };
            g_Supervisor.gameSpeed = gameSpeed as f32;
            g_Supervisor.lastFrameTime = curtime as i32;
            g_TickCountToEffectiveFramerate = 0;
        }
    } else {
        g_Supervisor.gameSpeed = g_Supervisor.framerateMultiplier;
    }
    g_GameWindow.curFrameTicks = 0;
    g_TickCountToEffectiveFramerate += 1;
}

// ---------------------------------------------------------------------------
// Direct3D / window setup
// ---------------------------------------------------------------------------

/// `GameWindow_InitD3dInterface`.
unsafe fn GameWindow_InitD3dInterface() -> i32 {
    g_Supervisor.d3dIface = Direct3DCreate8(D3D_SDK_VERSION);
    if g_Supervisor.d3dIface.is_null() {
        g_GameErrorContext.Fatal(TH_ERR_D3D_COULD_NOT_CREATE_OBJ);
        return 1;
    }
    0
}

/// `GameWindow_CreateGameWindow`: the browser provides the canvas, so only the
/// state that the rest of the game observes is initialized.
unsafe fn GameWindow_CreateGameWindow(_hInstance: *mut c_void) {
    g_GameWindow.isAppActive = TRUE;
    g_GameWindow.showCursor = FALSE;
    g_GameWindow.window = core::ptr::null_mut();
    g_Supervisor.hwndGameWindow = g_GameWindow.window;
}

/// `GameWindow_InitD3dRendering`.
unsafe fn GameWindow_InitD3dRendering() -> i32 {
    let mut present_params: D3DPRESENT_PARAMETERS = core::mem::zeroed();
    let mut display_mode: D3DDISPLAYMODE = core::mem::zeroed();
    dx::d3d().GetAdapterDisplayMode(D3DADAPTER_DEFAULT, &mut display_mode);

    present_params.BackBufferFormat = D3DFMT_X8R8G8B8;
    present_params.SwapEffect = D3DSWAPEFFECT_COPY;
    present_params.Windowed = TRUE;
    present_params.BackBufferWidth = GAME_WINDOW_WIDTH as u32;
    present_params.BackBufferHeight = GAME_WINDOW_HEIGHT as u32;
    present_params.EnableAutoDepthStencil = TRUE;
    present_params.AutoDepthStencilFormat = D3DFMT_D16;
    present_params.Flags = D3DPRESENTFLAG_LOCKABLE_BACKBUFFER;

    g_Supervisor.lockableBackbuffer = 1;
    g_Supervisor.presentParameters = present_params;

    let mut device: LPDIRECT3DDEVICE8 = core::ptr::null_mut();
    let hr = dx::d3d().CreateDevice(
        D3DADAPTER_DEFAULT,
        D3DDEVTYPE_HAL,
        g_GameWindow.window,
        D3DCREATE_HARDWARE_VERTEXPROCESSING,
        &present_params,
        &mut device,
    );
    if SUCCEEDED(hr) {
        g_Supervisor.d3dDevice = device;
        g_GameErrorContext.Log(TH_USING_TL_HAL_MODE);
        g_Supervisor.hasD3dHardwareVertexProcessing = 1;
    } else {
        let hr2 = dx::d3d().CreateDevice(
            D3DADAPTER_DEFAULT,
            D3DDEVTYPE_REF,
            g_GameWindow.window,
            D3DCREATE_SOFTWARE_VERTEXPROCESSING,
            &present_params,
            &mut device,
        );
        if FAILED(hr2) {
            g_GameErrorContext.Fatal(TH_ERR_D3D_INIT_FAILED);
            return 1;
        }
        g_Supervisor.d3dDevice = device;
        g_GameErrorContext.Log(TH_USING_REF_MODE);
        g_Supervisor.hasD3dHardwareVertexProcessing = 0;
    }

    let half_width = GAME_WINDOW_WIDTH as f32 / 2.0;
    let half_height = GAME_WINDOW_HEIGHT as f32 / 2.0;
    let aspect_ratio = GAME_WINDOW_WIDTH as f32 / GAME_WINDOW_HEIGHT as f32;
    let field_of_view_y = crate::ZunMath::ZUN_PI / 6.0;
    let camera_distance = half_height / (field_of_view_y / 2.0).tan();

    D3DXMatrixLookAtLH(
        &mut g_Supervisor.viewMatrix,
        &D3DXVECTOR3::new(half_width, -half_height, -camera_distance),
        &D3DXVECTOR3::new(half_width, -half_height, 0.0),
        &D3DXVECTOR3::new(0.0, 1.0, 0.0),
    );
    D3DXMatrixPerspectiveFovLH(
        &mut g_Supervisor.projectionMatrix,
        field_of_view_y,
        aspect_ratio,
        100.0,
        10000.0,
    );
    dx::dev().SetTransform(D3DTS_VIEW, &g_Supervisor.viewMatrix);
    dx::dev().SetTransform(D3DTS_PROJECTION, &g_Supervisor.projectionMatrix);
    dx::dev().GetViewport(&mut g_Supervisor.viewport);

    // The web device emulation has no `GetDeviceCaps`; advertise exactly the
    // caps the original checks for.
    g_Supervisor.d3dCaps = core::mem::zeroed();
    g_Supervisor.d3dCaps.TextureOpCaps = D3DTEXOPCAPS_ADD;
    g_Supervisor.d3dCaps.PresentationIntervals = D3DPRESENT_INTERVAL_IMMEDIATE;
    g_Supervisor.d3dCaps.MaxTextureWidth = 2048;
    g_Supervisor.d3dCaps.MaxTextureHeight = 2048;

    if g_Supervisor.IsHardwareBlendingDisabled() == 0
        && (g_Supervisor.d3dCaps.TextureOpCaps & D3DTEXOPCAPS_ADD) == 0
    {
        g_GameErrorContext.Log(TH_ERR_NO_SUPPORT_FOR_D3DTEXOPCAPS_ADD);
        g_Supervisor.cfg.opts.useSwTextureBlending = 1;
    }
    if g_Supervisor.ShouldRunAt60Fps() != 0
        && (g_Supervisor.d3dCaps.PresentationIntervals & D3DPRESENT_INTERVAL_IMMEDIATE) == 0
    {
        g_GameErrorContext.Log(TH_ERR_CANT_FORCE_60FPS_NO_ASYNC_FLIP);
        g_Supervisor.cfg.opts.force60Fps = 0;
    }
    if g_Supervisor.Is16bitColorMode() == 0 {
        g_Supervisor.colorMode16Bits = 0;
    }

    GameWindow_InitD3dDevice();
    ScreenEffect_SetViewport(COLOR_NONE);
    g_GameWindow.isAppClosing = FALSE;
    g_Supervisor.lastFrameTime = 0;
    g_Supervisor.framerateMultiplier = 0.0;
    0
}

/// `GameWindow_InitD3dDevice`.
unsafe fn GameWindow_InitD3dDevice() {
    if g_Supervisor.IsDepthTestDisabled() == 0 {
        dx::dev().SetRenderState(D3DRS_ZENABLE, TRUE as u32);
    } else {
        dx::dev().SetRenderState(D3DRS_ZENABLE, FALSE as u32);
    }
    dx::dev().SetRenderState(D3DRS_LIGHTING, FALSE as u32);
    dx::dev().SetRenderState(D3DRS_CULLMODE, D3DCULL_NONE);
    dx::dev().SetRenderState(D3DRS_ALPHABLENDENABLE, TRUE as u32);
    if g_Supervisor.IsShadingDisabled() == 0 {
        dx::dev().SetRenderState(D3DRS_SHADEMODE, D3DSHADE_GOURAUD);
    } else {
        dx::dev().SetRenderState(D3DRS_SHADEMODE, D3DSHADE_FLAT);
    }
    dx::dev().SetRenderState(D3DRS_SRCBLEND, D3DBLEND_SRCALPHA);
    dx::dev().SetRenderState(D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA);
    if g_Supervisor.IsDepthTestDisabled() == 0 {
        dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_LESSEQUAL);
    } else {
        dx::dev().SetRenderState(D3DRS_ZFUNC, D3DCMP_ALWAYS);
    }
    dx::dev().SetRenderState(D3DRS_ALPHATESTENABLE, TRUE as u32);
    dx::dev().SetRenderState(D3DRS_ALPHAREF, 4);
    dx::dev().SetRenderState(D3DRS_ALPHAFUNC, D3DCMP_GREATEREQUAL);
    if g_Supervisor.IsFogDisabled() == 0 {
        dx::dev().SetRenderState(D3DRS_FOGENABLE, TRUE as u32);
    } else {
        dx::dev().SetRenderState(D3DRS_FOGENABLE, FALSE as u32);
    }
    let fogDensity: f32 = 1.0;
    dx::dev().SetRenderState(D3DRS_FOGDENSITY, fogDensity.to_bits());
    dx::dev().SetRenderState(D3DRS_FOGTABLEMODE, D3DFOG_LINEAR);
    dx::dev().SetRenderState(D3DRS_FOGCOLOR, COLOR_MEDIUM_GREY);
    let mut fogVal: f32 = 1000.0;
    dx::dev().SetRenderState(D3DRS_FOGSTART, fogVal.to_bits());
    fogVal = 5000.0;
    dx::dev().SetRenderState(D3DRS_FOGEND, fogVal.to_bits());
    if g_Supervisor.IsColorCompositingDisabled() == 0 {
        dx::dev().SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_MODULATE);
    } else {
        dx::dev().SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_SELECTARG1);
    }
    dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_TEXTURE);
    if g_Supervisor.IsVertexBufferDisabled() == 0 {
        dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG2, D3DTA_TFACTOR);
    } else {
        dx::dev().SetTextureStageState(0, D3DTSS_ALPHAARG2, D3DTA_DIFFUSE);
    }
    if g_Supervisor.IsColorCompositingDisabled() == 0 {
        dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE);
    } else {
        dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_SELECTARG1);
    }
    dx::dev().SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_TEXTURE);
    if g_Supervisor.IsVertexBufferDisabled() == 0 {
        dx::dev().SetTextureStageState(0, D3DTSS_COLORARG2, D3DTA_TFACTOR);
    } else {
        dx::dev().SetTextureStageState(0, D3DTSS_COLORARG2, D3DTA_DIFFUSE);
    }
    dx::dev().SetTextureStageState(0, D3DTSS_MIPFILTER, D3DTEXF_NONE);
    dx::dev().SetTextureStageState(0, D3DTSS_MAGFILTER, D3DTEXF_LINEAR);
    dx::dev().SetTextureStageState(0, D3DTSS_MINFILTER, D3DTEXF_LINEAR);
    dx::dev().SetTextureStageState(0, D3DTSS_TEXTURETRANSFORMFLAGS, D3DTTFF_COUNT2);
    dx::dev().SetTextureStageState(0, D3DTSS_ADDRESSW, D3DTADDRESS_CLAMP);
    dx::dev().SetTextureStageState(0, D3DTSS_ADDRESSU, D3DTADDRESS_WRAP);
    dx::dev().SetTextureStageState(0, D3DTSS_ADDRESSV, D3DTADDRESS_WRAP);
    if !g_AnmManager.is_null() {
        (*g_AnmManager).ClearBlendMode();
        (*g_AnmManager).ClearColorOp();
        (*g_AnmManager).ClearVertexShader();
        (*g_AnmManager).ClearTexture();
    }
    g_Stage.skyNeedsSetup = 1;
}