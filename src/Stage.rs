//! Port of `Stage.hpp` + `Stage.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments, unused_mut)]

use core::ffi::c_void;
use crate::AnmIdx::*;
use crate::AnmManager::{g_AnmManager, AnmAutoRotate_Billboard, AnmVm};
use crate::Chain::*;
use crate::GameManager::{g_GameManager, STAGE_COUNT};
use crate::Global::{g_GameErrorContext, FileSystem, ZUN_ALLOC, ZUN_FREE};
use crate::ScreenEffect::ScreenEffect_DrawRect;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{self, *};
use crate::i18n::TH_ERR_STAGE_DATA_CORRUPTED;

// ---------------------------------------------------------------------------
// Stage.hpp
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone)]
pub struct StdRawHeader {
    pub numObjects: i16,
    pub numQuads: i16,
    pub instancesOffset: i32,
    pub scriptOffset: i32,
    pub unreferenced_0c: [u8; 4],
    pub stageName: [u8; 128],
    pub songNames: [[u8; 128]; 4],
    pub songPaths: [[u8; 128]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct StdRawQuadBasic {
    pub r#type: i16,
    pub byteSize: i16,
    pub anmScript: i16,
    pub vmIdx: i16,
    pub position: D3DXVECTOR3,
    pub size: Float2,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct StdRawObject {
    pub id: i16,
    pub layer: i8,
    pub flags: i8,
    pub position: D3DXVECTOR3,
    pub size: D3DXVECTOR3,
    // Records end at a negative type and are stepped by byteSize.
    pub quads: [StdRawQuadBasic; 0],
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct StdRawInstance {
    pub id: i16,
    pub position: D3DXVECTOR3,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct StdRawInstr {
    pub time: i32,
    pub opcode: i16,
    pub size: i16,
    pub args: [i32; 3], // Args are fixed at 3
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct StageSky {
    pub nearPlane: f32,
    pub farPlane: f32,
    pub fogColor: D3DCOLOR,
}

pub const SPELL_STATE_NOT_ACTIVE: i32 = 0;
pub const SPELL_STATE_FADING_IN: i32 = 1;
pub const SPELL_STATE_ACTIVE: i32 = 2;

pub const SPELL_BACKGROUND_FADE_IN_DURATION: i32 = 60;

pub struct StageFiles {
    pub anmFile: &'static str,
    pub stdFile: &'static str,
}

pub const STD_OPCODE_CAMERA_POSITION_KEY: i32 = 0;
pub const STD_OPCODE_FOG: i32 = 1;
pub const STD_OPCODE_CAMERA_FACING: i32 = 2;
pub const STD_OPCODE_CAMERA_FACING_INTERP_LINEAR: i32 = 3;
pub const STD_OPCODE_FOG_INTERP: i32 = 4;
pub const STD_OPCODE_STD_PAUSE: i32 = 5;

pub const STD_OBJECT_RUN_ANMS: i8 = 0x1;

pub struct Stage {
    pub quadVms: *mut AnmVm,
    pub stdFile: *mut StdRawHeader,
    pub quadCount: i32,
    pub objectCount: i32,
    pub objects: *mut *mut StdRawObject,
    pub instances: *mut StdRawInstance,
    pub script: *mut StdRawInstr,
    pub scriptTime: ZunTimer,
    pub instructionIndex: i32,
    pub tickCount: ZunTimer, // Not really used, changes to i32 when used later in PCB
    pub stage: u32,
    pub position: D3DXVECTOR3,
    pub sky: StageSky,
    pub skyInterpInitial: StageSky,
    pub skyInterpFinal: StageSky,
    pub skyInterpDuration: i32,
    pub skyInterpTime: ZunTimer,
    pub skyNeedsSetup: i8,
    pub spellcardState: i32,
    pub spellcardTicks: i32,
    pub spellcardBackground: AnmVm,
    // unused_field(AnmVm)
    pub unpauseFlag: u8,
    pub facingInterpInitial: D3DXVECTOR3,
    pub facingInterpFinal: D3DXVECTOR3,
    pub facingInterpDuration: i32,
    pub facingInterpTime: ZunTimer,
    pub positionInterpFinal: D3DXVECTOR3,
    pub positionInterpEndTime: i32,
    pub positionInterpInitial: D3DXVECTOR3,
    pub positionInterpStartTime: i32,
}

impl Stage {
    pub const fn zeroed() -> Stage {
        unsafe { core::mem::zeroed() }
    }
}

pub static mut g_Stage: Stage = Stage::zeroed();
pub static mut g_StageCalcChain: ChainElem = ChainElem::zeroed();
pub static mut g_StageDrawHighPrioChain: ChainElem = ChainElem::zeroed();
pub static mut g_StageOnDrawLowPrioChain: ChainElem = ChainElem::zeroed();

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// `GET_INT_ARG(num)`.
#[inline]
unsafe fn GET_INT_ARG(curInstr: *const StdRawInstr, num: usize) -> i32 {
    (*curInstr).args[num]
}

/// `GET_FLOAT_ARG(num)` — reinterprets the argument slot as an f32.
#[inline]
unsafe fn GET_FLOAT_ARG(curInstr: *const StdRawInstr, num: usize) -> f32 {
    f32::from_bits((*curInstr).args[num] as u32)
}

/// `GET_FLOAT3_ARG()` — three f32 arguments at slots 0..3.
#[inline]
unsafe fn GET_FLOAT3_ARG(curInstr: *const StdRawInstr) -> D3DXVECTOR3 {
    D3DXVECTOR3::new(
        f32::from_bits((*curInstr).args[0] as u32),
        f32::from_bits((*curInstr).args[1] as u32),
        f32::from_bits((*curInstr).args[2] as u32),
    )
}

#[inline]
fn timer_as_f32(timer: &ZunTimer) -> f32 {
    timer.current as f32 + timer.subFrame
}

#[inline]
unsafe fn StdRawObject_quads(obj: *mut StdRawObject) -> *mut StdRawQuadBasic {
    (obj as *mut u8).add(core::mem::size_of::<StdRawObject>()) as *mut StdRawQuadBasic
}

#[inline]
unsafe fn StdRawQuadBasic_next(curQuad: *mut StdRawQuadBasic) -> *mut StdRawQuadBasic {
    (curQuad as *mut u8).wrapping_offset((*curQuad).byteSize as isize) as *mut StdRawQuadBasic
}

#[inline]
unsafe fn project_corner(
    quadPos: &mut D3DXVECTOR3,
    projectSrc: &D3DXVECTOR3,
    world: &D3DXMATRIX,
) {
    D3DXVec3Project(
        quadPos,
        projectSrc,
        &g_Supervisor.viewport,
        &g_Supervisor.projectionMatrix,
        &g_Supervisor.viewMatrix,
        world,
    );
}

#[inline]
unsafe fn corner_in_viewport_y(quadPos: &D3DXVECTOR3) -> bool {
    let y = quadPos.y;
    let vpY = g_Supervisor.viewport.Y as f32;
    let vpYEnd = (g_Supervisor.viewport.Y + g_Supervisor.viewport.Height) as f32;
    y >= vpY && y <= vpYEnd
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn Stage_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let stage = arg as *mut Stage;

    if (*stage).stdFile.is_null() {
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    if g_GameManager.isTimeStopped != 0 {
        // When Sakuya uses her time stop ability, we want to darken her
        // spellcard background a bit, to give a visual indication of what's
        // going on.
        set_alpha(&mut (*stage).spellcardBackground.color, 0x60);
        set_red(&mut (*stage).spellcardBackground.color, 0x80);
        set_green(&mut (*stage).spellcardBackground.color, 0x30);
        set_blue(&mut (*stage).spellcardBackground.color, 0x30);
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
    loop {
        let mut curInstr = (*stage).script.add((*stage).instructionIndex as usize);
        match (*curInstr).opcode as i32 {
            STD_OPCODE_CAMERA_POSITION_KEY => {
                if (*curInstr).time == -1 {
                    let pos = GET_FLOAT3_ARG(curInstr);
                    (*stage).positionInterpInitial = pos;
                    (*stage).position.x = pos.x;
                    (*stage).position.y = pos.y;
                    (*stage).position.z = pos.z;
                } else if (*stage).scriptTime >= (*curInstr).time {
                    let pos = GET_FLOAT3_ARG(curInstr);
                    (*stage).position.x = pos.x;
                    (*stage).position.y = pos.y;
                    (*stage).position.z = pos.z;
                    (*stage).positionInterpInitial = pos;
                    (*stage).positionInterpStartTime = (*curInstr).time;
                    (*stage).instructionIndex += 1;
                    curInstr = curInstr.add(1);
                    while (*curInstr).opcode != 0 {
                        curInstr = curInstr.add(1);
                    }
                    (*stage).positionInterpEndTime = (*curInstr).time;
                    (*stage).positionInterpFinal = GET_FLOAT3_ARG(curInstr);
                }
            }
            STD_OPCODE_FOG => {
                if (*stage).scriptTime >= (*curInstr).time {
                    (*stage).sky.fogColor = GET_INT_ARG(curInstr, 0) as u32;
                    (*stage).sky.nearPlane = GET_FLOAT_ARG(curInstr, 1);
                    (*stage).sky.farPlane = GET_FLOAT_ARG(curInstr, 2);
                    if (*stage).skyInterpDuration == 0 {
                        let dev = dx::dev();
                        dev.SetRenderState(D3DRS_FOGCOLOR, (*stage).sky.fogColor);
                        dev.SetRenderState(D3DRS_FOGSTART, (*stage).sky.nearPlane.to_bits());
                        dev.SetRenderState(D3DRS_FOGEND, (*stage).sky.farPlane.to_bits());
                    }
                    (*stage).instructionIndex += 1;
                    (*stage).skyInterpFinal = (*stage).sky;
                    continue;
                }
            }
            STD_OPCODE_FOG_INTERP => {
                if (*stage).scriptTime >= (*curInstr).time {
                    (*stage).skyInterpInitial = (*stage).sky;
                    (*stage).skyInterpDuration = GET_INT_ARG(curInstr, 0);
                    (*stage).skyInterpTime.SetCurrent(0);
                    (*stage).instructionIndex += 1;
                    continue;
                }
            }
            STD_OPCODE_CAMERA_FACING => {
                if (*stage).scriptTime >= (*curInstr).time {
                    (*stage).facingInterpInitial = (*stage).facingInterpFinal;
                    (*stage).facingInterpFinal = GET_FLOAT3_ARG(curInstr);
                    (*stage).instructionIndex += 1;
                    continue;
                }
            }
            STD_OPCODE_CAMERA_FACING_INTERP_LINEAR => {
                if (*stage).scriptTime >= (*curInstr).time {
                    (*stage).facingInterpDuration = GET_INT_ARG(curInstr, 0);
                    (*stage).facingInterpTime.SetCurrent(0);
                    (*stage).instructionIndex += 1;
                    continue;
                }
            }
            STD_OPCODE_STD_PAUSE => {
                if (*stage).unpauseFlag != 0 {
                    (*stage).instructionIndex += 1;
                    (*stage).unpauseFlag = 0;
                    continue;
                }
            }
            _ => {}
        }
        if (*curInstr).time != -1 {
            let posInterpRatio = (timer_as_f32(&(*stage).scriptTime)
                - (*stage).positionInterpStartTime as f32)
                / ((*stage).positionInterpEndTime - (*stage).positionInterpStartTime) as f32;
            let pos = (*stage).positionInterpFinal;
            let initial = (*stage).positionInterpInitial;
            (*stage).position.x = ZUN_LERP(initial.x, pos.x, posInterpRatio);
            (*stage).position.y = ZUN_LERP(initial.y, pos.y, posInterpRatio);
            (*stage).position.z = ZUN_LERP(initial.z, pos.z, posInterpRatio);
        }
        if (*stage).facingInterpDuration != 0 {
            if (*stage).facingInterpTime < (*stage).facingInterpDuration {
                (*stage).facingInterpTime.Tick();
            } else {
                (*stage).facingInterpTime.SetCurrent((*stage).facingInterpDuration);
            }
            let pos = (*stage).facingInterpFinal - (*stage).facingInterpInitial;
            let facingInterpRatio = timer_as_f32(&(*stage).facingInterpTime)
                / (*stage).facingInterpDuration as f32;
            let initial = (*stage).facingInterpInitial;
            g_GameManager.stageCameraFacingDir.x = pos.x * facingInterpRatio + initial.x;
            g_GameManager.stageCameraFacingDir.y = pos.y * facingInterpRatio + initial.y;
            g_GameManager.stageCameraFacingDir.z = pos.z * facingInterpRatio + initial.z;
        }
        if (*stage).skyInterpDuration != 0 {
            (*stage).skyInterpTime.Tick();
            let mut skyInterpRatio = timer_as_f32(&(*stage).skyInterpTime)
                / (*stage).skyInterpDuration as f32;
            if skyInterpRatio >= 1.0 {
                skyInterpRatio = 1.0;
            }
            for i in 0..4 {
                let initial =
                    COLOR_CHANNEL((*stage).skyInterpInitial.fogColor, i) as f32;
                let finalc =
                    COLOR_CHANNEL((*stage).skyInterpFinal.fogColor, i) as f32;
                let val = ZUN_LERP(initial, finalc, skyInterpRatio) as u8;
                set_color_channel(&mut (*stage).sky.fogColor, i, val);
            }
            (*stage).sky.nearPlane = ZUN_LERP(
                (*stage).skyInterpInitial.nearPlane,
                (*stage).skyInterpFinal.nearPlane,
                skyInterpRatio,
            );
            (*stage).sky.farPlane = ZUN_LERP(
                (*stage).skyInterpInitial.farPlane,
                (*stage).skyInterpFinal.farPlane,
                skyInterpRatio,
            );
            let dev = dx::dev();
            dev.SetRenderState(D3DRS_FOGCOLOR, (*stage).sky.fogColor);
            dev.SetRenderState(D3DRS_FOGSTART, (*stage).sky.nearPlane.to_bits());
            dev.SetRenderState(D3DRS_FOGEND, (*stage).sky.farPlane.to_bits());
            if (*stage).skyInterpTime >= (*stage).skyInterpDuration {
                (*stage).skyInterpDuration = 0;
            }
        }
        if (*curInstr).opcode as i32 != STD_OPCODE_STD_PAUSE {
            (*stage).scriptTime.Tick();
        }
        (*stage).UpdateObjects();
        if (*stage).spellcardState >= SPELL_STATE_FADING_IN {
            if (*stage).spellcardTicks == SPELL_BACKGROUND_FADE_IN_DURATION {
                (*stage).spellcardState += 1; // SPELL_STATE_ACTIVE
            }
            (*stage).spellcardTicks += 1;
            let anm = &mut *g_AnmManager;
            anm.RunAnm(&mut (*stage).spellcardBackground as *mut AnmVm);
        }
        return CHAIN_CALLBACK_RESULT_CONTINUE;
    }
}

pub unsafe extern "C" fn Stage_OnDrawHighPrio(arg: *mut c_void) -> ChainCallbackResult {
    let stage = arg as *mut Stage;
    if (*stage).skyNeedsSetup != 0 {
        (*stage).skyNeedsSetup = 0;
        dx::dev().SetRenderState(D3DRS_FOGCOLOR, (*stage).sky.fogColor);
    }
    dx::dev().SetRenderState(D3DRS_FOGSTART, (*stage).sky.nearPlane.to_bits());
    dx::dev().SetRenderState(D3DRS_FOGEND, (*stage).sky.farPlane.to_bits());

    // Stop rendering the background once a spell background
    // has finished fading in since it wouldn't be visible anyway
    if (*stage).spellcardState <= SPELL_STATE_FADING_IN {
        if crate::Gui::g_Gui.IsStageFinished() == 0 {
            (*stage).RenderObjects(0);
            (*stage).RenderObjects(1);
        }
    }
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Stage_OnDrawLowPrio(arg: *mut c_void) -> ChainCallbackResult {
    let stage = arg as *mut Stage;
    // Stop rendering the background once a spell background
    // has finished fading in since it wouldn't be visible anyway
    if (*stage).spellcardState <= SPELL_STATE_FADING_IN {
        if crate::Gui::g_Gui.IsStageFinished() == 0 {
            (*stage).RenderObjects(2);
            (*stage).RenderObjects(3);

            if (*stage).spellcardState == SPELL_STATE_FADING_IN {
                let mut gameRegion = FloatRect {
                    left: GAME_REGION_POS_X,
                    top: GAME_REGION_POS_Y,
                    right: GAME_REGION_POS_RIGHT,
                    bottom: GAME_REGION_POS_BOTTOM,
                };
                let spellBackgroundAlpha = RAMP_UP(
                    255.0,
                    (*stage).spellcardTicks as f32,
                    SPELL_BACKGROUND_FADE_IN_DURATION as f32,
                ) as i32;
                ScreenEffect_DrawRect(
                    &mut gameRegion as *mut FloatRect,
                    COLOR_SET_ALPHA(COLOR_BLACK, spellBackgroundAlpha as u32),
                );
            }
        }
    }
    if (*stage).spellcardState >= SPELL_STATE_FADING_IN {
        // Why does this need to check the frameskip like
        // this, won't that just restart the script?
        if (*stage).spellcardTicks <= g_Supervisor.cfg.frameskipConfig as i32 {
            let anm = &mut *g_AnmManager;
            anm.SetScript(
                &mut (*stage).spellcardBackground as *mut AnmVm,
                ANM_SCRIPT_EFFECTS_SPELLCARD_BACKGROUND,
            );
        }
        let anm = &mut *g_AnmManager;
        anm.Draw2DRotated(&mut (*stage).spellcardBackground as *mut AnmVm);
    }
    g_Supervisor.viewport.MinZ = 0.0;
    g_Supervisor.viewport.MaxZ = 0.5;
    crate::GameManager::SetupCameraStageBackground(0.0);
    dx::dev().SetViewport(&g_Supervisor.viewport);

    let mut plane: f32 = 1000.0;
    dx::dev().SetRenderState(D3DRS_FOGSTART, plane.to_bits());
    plane = 2000.0;
    dx::dev().SetRenderState(D3DRS_FOGEND, plane.to_bits());
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Stage_AddedCallback(arg: *mut c_void) -> ZunResult {
    let stage = arg as *mut Stage;
    static g_StageFiles: [StageFiles; STAGE_COUNT as usize + 1] = [
        StageFiles { anmFile: "dummy", stdFile: "dummy" },
        StageFiles { anmFile: "data/stg1bg.anm", stdFile: "data/stage1.std" },
        StageFiles { anmFile: "data/stg2bg.anm", stdFile: "data/stage2.std" },
        StageFiles { anmFile: "data/stg3bg.anm", stdFile: "data/stage3.std" },
        StageFiles { anmFile: "data/stg4bg.anm", stdFile: "data/stage4.std" },
        StageFiles { anmFile: "data/stg5bg.anm", stdFile: "data/stage5.std" },
        StageFiles { anmFile: "data/stg6bg.anm", stdFile: "data/stage6.std" },
        StageFiles { anmFile: "data/stg7bg.anm", stdFile: "data/stage7.std" },
    ];

    (*stage).scriptTime.SetCurrent(0);

    (*stage).instructionIndex = 0;
    (*stage).position.x = 0.0;
    (*stage).position.y = 0.0;
    (*stage).position.z = 0.0;
    (*stage).spellcardState = SPELL_STATE_NOT_ACTIVE;
    (*stage).skyInterpDuration = 0;

    let files = &g_StageFiles[g_GameManager.currentStage as usize];
    if (*stage).LoadStageData(files.anmFile, files.stdFile) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    (*stage).sky.fogColor = COLOR_BLACK;
    (*stage).sky.nearPlane = 200.0;
    (*stage).sky.farPlane = 500.0;
    (*stage).facingInterpFinal = D3DXVECTOR3::new(0.0, 0.0, 1.0);
    (*stage).facingInterpInitial = D3DXVECTOR3::new(0.0, 0.0, 1.0);

    (*stage).facingInterpDuration = 1;
    (*stage).facingInterpTime.SetCurrent(0);
    (*stage).unpauseFlag = 0;

    let dev = dx::dev();
    dev.SetRenderState(D3DRS_FOGCOLOR, (*stage).sky.fogColor);
    dev.SetRenderState(D3DRS_FOGSTART, (*stage).sky.nearPlane.to_bits());
    dev.SetRenderState(D3DRS_FOGEND, (*stage).sky.farPlane.to_bits());
    ZUN_SUCCESS
}

pub unsafe fn Stage_RegisterChain(stage: u32) -> ZunResult {
    let stg = core::ptr::addr_of_mut!(g_Stage);
    core::ptr::write_bytes(stg as *mut u8, 0, core::mem::size_of::<Stage>());

    (*stg).stdFile = core::ptr::null_mut();

    (*stg).tickCount.SetCurrent(0);

    (*stg).stage = stage;
    let calc = core::ptr::addr_of_mut!(g_StageCalcChain);
    (*calc).SetCallback(Some(Stage_OnUpdate));
    (*calc).addedCallback = Some(Stage_AddedCallback);
    (*calc).deletedCallback = Some(Stage_DeletedCallback);
    (*calc).arg = stg as *mut c_void;

    if g_FuncChain.AddToCalcChain(calc, TH_CHAIN_PRIO_CALC_STAGE) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }
    let high = core::ptr::addr_of_mut!(g_StageDrawHighPrioChain);
    (*high).SetCallback(Some(Stage_OnDrawHighPrio));
    (*high).arg = stg as *mut c_void;
    g_FuncChain.AddToDrawChain(high, TH_CHAIN_PRIO_DRAW_HIGH_PRIO_STAGE);
    let low = core::ptr::addr_of_mut!(g_StageOnDrawLowPrioChain);
    (*low).SetCallback(Some(Stage_OnDrawLowPrio));
    (*low).arg = stg as *mut c_void;
    g_FuncChain.AddToDrawChain(low, TH_CHAIN_PRIO_DRAW_LOW_PRIO_STAGE);

    ZUN_SUCCESS
}

pub unsafe extern "C" fn Stage_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let s = arg as *mut Stage;
    (*g_AnmManager).UnloadAnm(ANM_FILE_STAGEBG);
    if !(*s).quadVms.is_null() {
        ZUN_FREE((*s).quadVms as *mut u8);
        (*s).quadVms = core::ptr::null_mut();
    }
    if !(*s).stdFile.is_null() {
        ZUN_FREE((*s).stdFile as *mut u8);
        (*s).stdFile = core::ptr::null_mut();
    }
    ZUN_SUCCESS
}

pub unsafe fn Stage_CutChain() {
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_StageCalcChain));
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_StageDrawHighPrioChain));
    g_FuncChain.Cut(core::ptr::addr_of_mut!(g_StageOnDrawLowPrioChain));
}

// ---------------------------------------------------------------------------
// Stage methods
// ---------------------------------------------------------------------------

impl Stage {
    pub unsafe fn LoadStageData(&mut self, anmpath: &str, stdpath: &str) -> ZunResult {
        if (*g_AnmManager).LoadAnm(ANM_FILE_STAGEBG, anmpath, ANM_OFFSET_STAGEBG) != ZUN_SUCCESS {
            return ZUN_ERROR;
        }
        self.stdFile = FileSystem::OpenPath(stdpath, FALSE) as *mut StdRawHeader;
        if self.stdFile.is_null() {
            g_GameErrorContext.Log(TH_ERR_STAGE_DATA_CORRUPTED);
            return ZUN_ERROR;
        }
        self.objectCount = (*self.stdFile).numObjects as i32;
        self.quadCount = (*self.stdFile).numQuads as i32;
        self.instances = (self.stdFile as *mut u8)
            .wrapping_offset((*self.stdFile).instancesOffset as isize)
            as *mut StdRawInstance;
        self.script = (self.stdFile as *mut u8)
            .wrapping_offset((*self.stdFile).scriptOffset as isize)
            as *mut StdRawInstr;
        self.objects = self.stdFile.add(1) as *mut *mut StdRawObject;
        for i in 0..self.objectCount {
            let p = *self.objects.add(i as usize);
            *self.objects.add(i as usize) = (self.stdFile as *mut u8)
                .wrapping_offset(p as isize)
                as *mut StdRawObject;
        }
        let vmBytes = core::mem::size_of::<AnmVm>() * self.quadCount as usize;
        let quadVms = ZUN_ALLOC(vmBytes) as *mut AnmVm;
        if !quadVms.is_null() && vmBytes != 0 {
            core::ptr::write_bytes(quadVms as *mut u8, 0, vmBytes);
        }
        self.quadVms = quadVms;
        let mut vmIdx: i32 = 0;
        for i in 0..self.objectCount {
            let curObj = *self.objects.add(i as usize);
            (*curObj).flags = STD_OBJECT_RUN_ANMS;
            let mut curQuad = StdRawObject_quads(curObj);
            while (*curQuad).r#type >= 0 {
                (*g_AnmManager).SetNewScript(
                    self.quadVms.add(vmIdx as usize),
                    (*curQuad).anmScript as i32 + ANM_OFFSET_STAGEBG,
                );
                (*curQuad).vmIdx = vmIdx as i16;
                vmIdx += 1;
                curQuad = StdRawQuadBasic_next(curQuad);
            }
        }
        ZUN_SUCCESS
    }

    pub unsafe fn UpdateObjects(&mut self) -> ZunResult {
        for i in 0..self.objectCount {
            let obj = *self.objects.add(i as usize);
            if ((*obj).flags & STD_OBJECT_RUN_ANMS) != 0 {
                let mut vmsRunning = 0;
                let mut curQuad = StdRawObject_quads(obj);
                while (*curQuad).r#type >= 0 {
                    let vm = self.quadVms.add((*curQuad).vmIdx as usize);
                    match (*curQuad).r#type {
                        0 => {
                            (*g_AnmManager).RunAnm(vm);
                        }
                        1 => {
                            // I assume this casts it, but this is all dead code
                            // as the engine doesn't contain any other reference
                            // to type 1 quads.
                            let _objQuadType1 = curQuad;
                            (*g_AnmManager).RunAnm(vm);
                        }
                        _ => {}
                    }
                    if !(*vm).currentInstruction.is_null() {
                        vmsRunning += 1;
                    }
                    curQuad = StdRawQuadBasic_next(curQuad);
                }
                if vmsRunning == 0 {
                    (*obj).flags &= !STD_OBJECT_RUN_ANMS;
                }
            }
        }
        ZUN_SUCCESS
    }

    pub unsafe fn RenderObjects(&mut self, layer: i32) -> ZunResult {
        let mut instance = self.instances;
        let mut instancesDrawn = 0;
        let mut didDraw = false;
        let projectSrc = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        let mut worldMatrix = D3DXMATRIX::zero();
        D3DXMatrixIdentity(&mut worldMatrix);
        while (*instance).id >= 0 {
            let obj = *self.objects.add((*instance).id as usize);
            if (*obj).layer == layer as i8 {
                let mut curQuad = StdRawObject_quads(obj);
                let mut unk8 = 0;
                let mut quadPos = D3DXVECTOR3::zero();
                let mut quadScaledPos = D3DXVECTOR3::zero();
                let mut visible = false;

                //  Say hello to helper cube:
                // ... (C, G, E, A, D, H, F, B corner projection order)

                // It first starts by checking point C
                worldMatrix.m[3][0] =
                    (*obj).position.x + (*instance).position.x - self.position.x;
                worldMatrix.m[3][1] =
                    -((*obj).position.y + (*instance).position.y - self.position.y);
                worldMatrix.m[3][2] = (*obj).position.z + (*instance).position.z
                    - self.position.z
                    + (*obj).size.z;
                project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                if corner_in_viewport_y(&quadPos) {
                    visible = true;
                }

                // Then G:
                if !visible {
                    worldMatrix.m[3][1] = worldMatrix.m[3][1] - (*obj).size.y;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }
                // Then E
                if !visible {
                    worldMatrix.m[3][2] = worldMatrix.m[3][2] - (*obj).size.z;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }
                // Then A
                if !visible {
                    worldMatrix.m[3][1] = worldMatrix.m[3][1] + (*obj).size.y;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }
                // Then D
                if !visible {
                    worldMatrix.m[3][0] = (*obj).position.x + (*instance).position.x
                        - self.position.x
                        + (*obj).size.x;
                    worldMatrix.m[3][1] =
                        -((*obj).position.y + (*instance).position.y - self.position.y);
                    worldMatrix.m[3][2] = (*obj).position.z + (*instance).position.z
                        - self.position.z
                        + (*obj).size.z;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }
                // Then H
                if !visible {
                    worldMatrix.m[3][1] = worldMatrix.m[3][1] - (*obj).size.y;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }
                // Then F
                if !visible {
                    worldMatrix.m[3][2] = worldMatrix.m[3][2] - (*obj).size.z;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }
                // And finally B
                if !visible {
                    worldMatrix.m[3][1] = worldMatrix.m[3][1] + (*obj).size.y;
                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                    if corner_in_viewport_y(&quadPos) {
                        visible = true;
                    }
                }

                if visible {
                    // render:
                    didDraw = true;
                    while (*curQuad).r#type >= 0 {
                        let curQuadVm = self.quadVms.add((*curQuad).vmIdx as usize);
                        match (*curQuad).r#type {
                            0 => {
                                (*curQuadVm).pos.x = (*curQuad).position.x
                                    + (*instance).position.x
                                    - self.position.x;
                                (*curQuadVm).pos.y = (*curQuad).position.y
                                    + (*instance).position.y
                                    - self.position.y;
                                (*curQuadVm).pos.z = (*curQuad).position.z
                                    + (*instance).position.z
                                    - self.position.z;
                                if (*curQuad).size.x != 0.0 {
                                    (*curQuadVm).scaleX =
                                        (*curQuad).size.x / (*(*curQuadVm).sprite).width;
                                }
                                if (*curQuad).size.y != 0.0 {
                                    (*curQuadVm).scaleY =
                                        (*curQuad).size.y / (*(*curQuadVm).sprite).height;
                                }
                                if (*curQuadVm).autoRotate == AnmAutoRotate_Billboard {
                                    let quadWidth = if (*curQuad).size.x != 0.0 {
                                        (*curQuad).size.x
                                    } else {
                                        (*(*curQuadVm).sprite).width
                                    };
                                    worldMatrix.m[3][0] = (*curQuadVm).pos.x;
                                    worldMatrix.m[3][1] = -(*curQuadVm).pos.y;
                                    worldMatrix.m[3][2] = (*curQuadVm).pos.z;
                                    project_corner(&mut quadPos, &projectSrc, &worldMatrix);
                                    worldMatrix.m[3][0] =
                                        quadWidth * (*curQuadVm).scaleX + worldMatrix.m[3][0];
                                    project_corner(
                                        &mut quadScaledPos,
                                        &projectSrc,
                                        &worldMatrix,
                                    );
                                    let scale = (quadScaledPos.x - quadPos.x) / quadWidth;
                                    (*curQuadVm).scaleY = scale;
                                    (*curQuadVm).scaleX = scale;
                                    (*curQuadVm).pos = quadPos;
                                    (*g_AnmManager).Draw2DSmooth(curQuadVm);
                                } else {
                                    (*g_AnmManager).Draw3DRotated(curQuadVm);
                                }
                            }
                            _ => {}
                        }
                        curQuad = StdRawQuadBasic_next(curQuad);
                    }
                    instancesDrawn += 1;
                }
            }
            // skip:
            instance = instance.add(1);
        }
        ZUN_SUCCESS
    }
}
