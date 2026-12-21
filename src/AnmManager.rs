//! Port of `AnmManager.hpp` + `AnmVm.hpp` + `AnmIdx.hpp` + `AnmManager.cpp`.
//!
//! Contains the vertex formats, `AnmVm`/`AnmManager` state, the ANM script
//! interpreter (`RunAnm`) and all sprite/surface drawing helpers. `AnmIdx.hpp`
//! constants live in `src/AnmIdx.rs`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::dx::{self, *};
use crate::AnmIdx::*;
use crate::Global::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::host;
use crate::i18n::*;
use crate::Supervisor::g_Supervisor;

// ---------------------------------------------------------------------------
// Constants / limits
// ---------------------------------------------------------------------------

pub const MAX_TEXTURE_FILES: usize = 256;
pub const MAX_SURFACES: usize = 32;
pub const MAX_ANM_SCRIPTS: usize = 2048;
pub const MAX_ANM_SPRITES: usize = 2048;
pub const MAX_ANM_FILES: usize = 128;

pub const NO_TEXTURE: i32 = -1;
#[inline]
pub fn IS_VALID_TEXTURE_ID(textureId: i32) -> bool {
    textureId >= 0
}

pub const SCRIPT_STOPPED: i32 = 1;
pub const SCRIPT_RUNNING: i32 = 0;

pub const DEFAULT_ANM_FONT_SIZE: i32 = 15;

pub const NO_SPRITE: i16 = -1;
#[inline]
pub fn IS_VALID_SPRITE_ID(spriteId: i32) -> bool {
    spriteId >= 0
}
pub const NO_SCRIPT: i16 = -1;
#[inline]
pub fn IS_VALID_SCRIPT_ID(scriptId: i32) -> bool {
    scriptId >= 0
}

pub const RENDER_VERTICES_DEFAULT: i32 = 0;
pub const RENDER_VERTICES_ROUND_INPUTS: i32 = 1;

// ---------------------------------------------------------------------------
// AnmManager.hpp structs
// ---------------------------------------------------------------------------

/// `D3DFVF_DIFFUSE | D3DFVF_XYZRHW` vertex.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct VertexDiffuseXyzrwh {
    pub position: D3DXVECTOR3,
    pub position_w: f32,
    pub diffuse: D3DCOLOR,
}

/// `D3DFVF_TEX1 | D3DFVF_XYZRHW` vertex.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct VertexTex1Xyzrwh {
    pub position: D3DXVECTOR3,
    pub position_w: f32,
    pub texture_u: f32,
    pub texture_v: f32,
}

/// `D3DFVF_TEX1 | D3DFVF_DIFFUSE | D3DFVF_XYZRHW` vertex.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct VertexTex1DiffuseXyzrwh {
    pub position: D3DXVECTOR3,
    pub position_w: f32,
    pub diffuse: D3DCOLOR,
    pub texture_u: f32,
    pub texture_v: f32,
}

/// `D3DFVF_TEX1 | D3DFVF_DIFFUSE | D3DFVF_XYZ` vertex.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct VertexTex1DiffuseXyz {
    pub position: D3DXVECTOR3,
    pub diffuse: D3DCOLOR,
    pub texture_u: f32,
    pub texture_v: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct RenderVertexInfo {
    pub position: D3DXVECTOR3,
    pub texture_u: f32,
    pub texture_v: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct AnmRawSprite {
    pub id: u32,
    pub position: Float2,
    pub size: Float2,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct AnmRawScript {
    pub id: u32,
    pub firstInstructionOffset: u32,
}

pub const TEX_FMT_UNKNOWN: i32 = 0;
pub const TEX_FMT_A8R8G8B8: i32 = 1;
pub const TEX_FMT_A1R5G5B5: i32 = 2;
pub const TEX_FMT_R5G6B5: i32 = 3;
pub const TEX_FMT_R8G8B8: i32 = 4;
pub const TEX_FMT_A4R4G4B4: i32 = 5;

/// Header of an ANM entry as stored in the archive (0x40 bytes on disk; the
/// variable-length `spriteOffsets[]` array follows it).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct AnmRawEntry {
    pub numSprites: i32,
    pub numScripts: i32,
    pub textureId: u32,
    pub width: i32,
    pub height: i32,
    pub format: u32,
    pub colorKey: u32,
    pub texturePathOffset: u32,
    pub idOffset: u32,
    pub alphaTexturePathOffset: u32,
    pub version: u32,
    pub unreferenced_0: u32,
    pub textureOffset: u32,
    pub hasData: u32,
    pub nextOffset: u32,
    pub unreferenced_1: u32,
}

/// `entry->spriteOffsets` — the `u32` array right after the header.
#[inline]
pub unsafe fn AnmRawEntry_spriteOffsets(entry: *const AnmRawEntry) -> *const u32 {
    (entry as *const u8).add(0x40) as *const u32
}

// ---------------------------------------------------------------------------
// AnmVm.hpp structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AnmLoadedSprite {
    pub textureId: i32,
    pub bounds: FloatRect,
    pub textureHeight: f32,
    pub textureWidth: f32,
    pub uv: FloatRect,
    pub height: f32,
    pub width: f32,
    pub uniqueId: i32,
}
impl Default for AnmLoadedSprite {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

// AnmOpcode (the values are defined in `AnmOpcode` below)
pub const ANM_OPCODE_ANM_DELETE: u8 = 0;
pub const ANM_OPCODE_SET_SPRITE: u8 = 1;
pub const ANM_OPCODE_SCALE: u8 = 2;
pub const ANM_OPCODE_ALPHA: u8 = 3;
pub const ANM_OPCODE_COLOR: u8 = 4;
pub const ANM_OPCODE_JUMP: u8 = 5;
pub const ANM_OPCODE_NOP: u8 = 6;
pub const ANM_OPCODE_SCALE_FLIP_X: u8 = 7;
pub const ANM_OPCODE_SCALE_FLIP_Y: u8 = 8;
pub const ANM_OPCODE_ROTATION: u8 = 9;
pub const ANM_OPCODE_ROTATION_SPEED: u8 = 10;
pub const ANM_OPCODE_SCALE_SPEED: u8 = 11;
pub const ANM_OPCODE_ALPHA_INTERP_LINEAR: u8 = 12;
pub const ANM_OPCODE_BLEND_MODE_ADDITIVE: u8 = 13;
pub const ANM_OPCODE_BLEND_MODE_NORMAL: u8 = 14;
pub const ANM_OPCODE_ANM_STATIC: u8 = 15;
pub const ANM_OPCODE_SPRITE_SET_RAND: u8 = 16;
pub const ANM_OPCODE_MOVE_POSITION: u8 = 17;
pub const ANM_OPCODE_MOVE_POSITION_INTERP_LINEAR: u8 = 18;
pub const ANM_OPCODE_MOVE_POSITION_INTERP_DECELERATE_SLOW: u8 = 19;
pub const ANM_OPCODE_MOVE_POSITION_INTERP_DECELERATE_FAST: u8 = 20;
pub const ANM_OPCODE_ANM_HALT: u8 = 21;
pub const ANM_OPCODE_INTERRUPT_LABEL: u8 = 22;
pub const ANM_OPCODE_ANCHOR_TOP_LEFT: u8 = 23;
pub const ANM_OPCODE_ANM_HALT_INVISIBLE: u8 = 24;
pub const ANM_OPCODE_POSITION_MODE: u8 = 25;
pub const ANM_OPCODE_SET_AUTO_ROTATE: u8 = 26;
pub const ANM_OPCODE_SCROLL_SET_X: u8 = 27;
pub const ANM_OPCODE_SCROLL_SET_Y: u8 = 28;
pub const ANM_OPCODE_ANM_FLAG_VISIBLE: u8 = 29;
pub const ANM_OPCODE_SCALE_INTERP_LINEAR: u8 = 30;
pub const ANM_OPCODE_FLAG_DISABLE_Z_WRITE: u8 = 31;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct AnmRawInstr {
    pub time: i16,
    pub opcode: u8,
    pub argsSize: u8,
}

/// Pointer to the argument bytes of an instruction (`curInstr->args`).
#[inline]
pub unsafe fn AnmRawInstr_args(curInstr: *const AnmRawInstr) -> *const u8 {
    (curInstr as *const u8).add(4)
}

/// `FLOAT_ARG_IMM(i)` — the i-th `f32` argument.
#[inline]
pub unsafe fn instr_f32(curInstr: *const AnmRawInstr, i: usize) -> f32 {
    core::ptr::read_unaligned((AnmRawInstr_args(curInstr) as *const f32).add(i))
}
/// `INT_ARG_IMM(i)` — the i-th `i32` argument.
#[inline]
pub unsafe fn instr_i32(curInstr: *const AnmRawInstr, i: usize) -> i32 {
    core::ptr::read_unaligned((AnmRawInstr_args(curInstr) as *const i32).add(i))
}
/// `OFFSET_PTR(AnmRawInstr*, curInstr + 1, curInstr->argsSize)`.
#[inline]
pub unsafe fn instr_next(curInstr: *const AnmRawInstr) -> *mut AnmRawInstr {
    (curInstr as *mut u8).add(4 + (*curInstr).argsSize as usize) as *mut AnmRawInstr
}

pub const AnmVmFlags_Visible: u16 = 1 << 0;
pub const AnmVmFlags_VisibleOverride: u16 = 1 << 1;
pub const AnmVmFlags_BlendMode: u16 = 1 << 2;
pub const AnmVmFlags_ColorOp: u16 = 1 << 3;
pub const AnmVmFlags_4: u16 = 1 << 4;
pub const AnmVmFlags_UsePosOffset: u16 = 1 << 5;
pub const AnmVmFlags_FlipX: u16 = 1 << 6;
pub const AnmVmFlags_FlipY: u16 = 1 << 7;
pub const AnmVmFlags_AnchorLeft: u16 = 1 << 8;
pub const AnmVmFlags_AnchorTop: u16 = 1 << 9;
pub const AnmVmFlags_ZWriteDisable: u16 = 1 << 12;
pub const AnmVmFlags_IsStopped: u16 = 1 << 13;

/// `union AnmVmFlags` flattened to named `u32` fields (the C++ bitfield union
/// is never reinterpreted as a whole outside `AnmVmBase::Initialize`).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct AnmVmFlags {
    pub isVisible: u32,
    pub isVisibleOverride: u32,
    pub blendMode: u32,
    pub colorOp: u32,
    pub four: u32,
    pub positionMode: u32,
    pub flip: u32,
    pub anchor: u32,
    pub moveInterpMode: u32,
    pub zWriteDisable: u32,
    pub isStopped: u32,
}

impl AnmVmFlags {
    /// Expands the packed `flags` bitfield into the named fields.
    pub fn from_bits(bits: u16) -> AnmVmFlags {
        let b = bits as u32;
        AnmVmFlags {
            isVisible: b & 1,
            isVisibleOverride: (b >> 1) & 1,
            blendMode: (b >> 2) & 1,
            colorOp: (b >> 3) & 1,
            four: (b >> 4) & 1,
            positionMode: (b >> 5) & 1,
            flip: (b >> 6) & 3,
            anchor: (b >> 8) & 3,
            moveInterpMode: (b >> 10) & 3,
            zWriteDisable: (b >> 12) & 1,
            isStopped: (b >> 13) & 1,
        }
    }
    /// Packs the named fields back into the 16-bit `flags` word.
    pub fn bits(&self) -> u16 {
        ((self.isVisible & 1)
            | ((self.isVisibleOverride & 1) << 1)
            | ((self.blendMode & 1) << 2)
            | ((self.colorOp & 1) << 3)
            | ((self.four & 1) << 4)
            | ((self.positionMode & 1) << 5)
            | ((self.flip & 3) << 6)
            | ((self.anchor & 3) << 8)
            | ((self.moveInterpMode & 3) << 10)
            | ((self.zWriteDisable & 1) << 12)
            | ((self.isStopped & 1) << 13)) as u16
    }
}

pub const AnmBlendMode_NotSet: i32 = -1;
pub const AnmBlendMode_Normal: i32 = 0;
pub const AnmBlendMode_Additive: i32 = 1;

pub const AnmColorOp_NotSet: i32 = -1;
pub const AnmColorOp_Modulate: i32 = 0;
pub const AnmColorOp_Add: i32 = 1;

pub const AnmPositionMode_UsePosition: i32 = 0;
pub const AnmPositionMode_UseOffset: i32 = 1;

pub const AnmZWriteState_NotSet: i32 = -1;
pub const AnmZWriteState_On: i32 = 0;
pub const AnmZWriteState_Off: i32 = 1;

pub const AnmVmMirror_None: u32 = 0;
pub const AnmVmMirror_X: u32 = 1;
pub const AnmVmMirror_Y: u32 = 2;

pub const AnmVmAnchor_Center: u32 = 0;
pub const AnmVmAnchor_Left: u32 = 1;
pub const AnmVmAnchor_Top: u32 = 2;
pub const AnmVmAnchor_TopLeft: u32 = 3;

pub const AnmVmInterp_Linear: u32 = 0;
pub const AnmVmInterp_DecelerateSlow: u32 = 1;
pub const AnmVmInterp_DecelerateFast: u32 = 2;

pub const AnmVertexShader_NotSet: i32 = -1;
pub const AnmVertexShader_0: i32 = 0;
pub const AnmVertexShader_1: i32 = 1;
pub const AnmVertexShader_SpriteVertex: i32 = 2;
pub const AnmVertexShader_RenderVertexInfo: i32 = 3;

pub const AnmAutoRotate_Off: i16 = 0;
pub const AnmAutoRotate_On: i16 = 1;
pub const AnmAutoRotate_Billboard: i16 = 2;

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct AnmVmBase {
    pub rotation: Float3,
    pub angleVel: Float3,
    pub scaleY: f32,
    pub scaleX: f32,
    pub scaleInterpFinalY: f32,
    pub scaleInterpFinalX: f32,
    pub uvScroll: Float2,
    pub scriptTime: ZunTimer,
    pub matrix: D3DXMATRIX,
    pub color: D3DCOLOR,
    pub flags: AnmVmFlags,
    pub colorInterpDuration: i16,
    pub scaleInterpDuration: i16,
    pub autoRotate: i16,
    pub pendingInterrupt: i16,
    pub posInterpDuration: i16,
}

impl Default for AnmVmBase {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

impl AnmVmBase {
    /// `AnmVmBase::Initialize` (AnmVm.hpp).
    pub fn Initialize(&mut self) {
        self.uvScroll.x = 0.0;
        self.uvScroll.y = 0.0;
        self.scaleInterpFinalY = 0.0;
        self.scaleInterpFinalX = 0.0;
        self.angleVel.x = 0.0;
        self.angleVel.y = 0.0;
        self.angleVel.z = 0.0;
        self.rotation.x = 0.0;
        self.rotation.y = 0.0;
        self.rotation.z = 0.0;
        self.scaleY = 1.0;
        self.scaleX = 1.0;
        self.scaleInterpDuration = 0;
        self.colorInterpDuration = 0;
        self.color = COLOR_WHITE;
        D3DXMatrixIdentity(&mut self.matrix);
        self.flags = AnmVmFlags::from_bits(AnmVmFlags_Visible | AnmVmFlags_VisibleOverride);
        self.autoRotate = AnmAutoRotate_Off;
        self.pendingInterrupt = 0;
        self.posInterpDuration = 0;
        self.scriptTime.Initialize();
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct AnmVm {
    // AnmVmBase
    pub rotation: Float3,
    pub angleVel: Float3,
    pub scaleY: f32,
    pub scaleX: f32,
    pub scaleInterpFinalY: f32,
    pub scaleInterpFinalX: f32,
    pub uvScroll: Float2,
    pub scriptTime: ZunTimer,
    pub matrix: D3DXMATRIX,
    pub color: D3DCOLOR,
    pub flags: AnmVmFlags,
    pub colorInterpDuration: i16,
    pub scaleInterpDuration: i16,
    pub autoRotate: i16,
    pub pendingInterrupt: i16,
    pub posInterpDuration: i16,
    // AnmVm
    pub pos: D3DXVECTOR3,
    pub scaleInterpInitialY: f32,
    pub scaleInterpInitialX: f32,
    pub scaleInterpTime: ZunTimer,
    pub spriteId: i16,
    pub baseSpriteId: i16,
    pub scriptId: i16,
    pub script: *mut AnmRawInstr,
    pub currentInstruction: *mut AnmRawInstr,
    pub sprite: *mut AnmLoadedSprite,
    pub colorInterpInitial: D3DCOLOR,
    pub colorInterpFinal: D3DCOLOR,
    pub posInterpInitial: D3DXVECTOR3,
    pub posInterpFinal: D3DXVECTOR3,
    pub offset: D3DXVECTOR3,
    pub posInterpTime: ZunTimer,
    pub timeOfLastSpriteSet: i32,
    pub colorInterpTime: ZunTimer,
    pub fontWidth: u8,
    pub fontHeight: u8,
}

impl AnmVm {
    /// `AnmVm::AnmVm()`: only sets `spriteId = NO_SPRITE`. The rest is expected
    /// to be zero-initialized (C++ `ZERO_MEMORY`/static storage) before
    /// `Initialize()`.
    pub fn new() -> AnmVm {
        let mut vm: AnmVm = unsafe { core::mem::zeroed() };
        vm.spriteId = NO_SPRITE;
        vm
    }

    pub fn IsVisible(&self) -> BOOL {
        self.flags.isVisible as BOOL
    }
    pub fn SetInvisible(&mut self) {
        self.flags.isVisible = 0;
    }
    pub fn IsStopped(&self) -> BOOL {
        self.flags.isStopped as BOOL
    }
    /// `AnmVmBase::Initialize` via the base.
    pub fn Initialize(&mut self) {
        self.uvScroll.x = 0.0;
        self.uvScroll.y = 0.0;
        self.scaleInterpFinalY = 0.0;
        self.scaleInterpFinalX = 0.0;
        self.angleVel.x = 0.0;
        self.angleVel.y = 0.0;
        self.angleVel.z = 0.0;
        self.rotation.x = 0.0;
        self.rotation.y = 0.0;
        self.rotation.z = 0.0;
        self.scaleY = 1.0;
        self.scaleX = 1.0;
        self.scaleInterpDuration = 0;
        self.colorInterpDuration = 0;
        self.color = COLOR_WHITE;
        D3DXMatrixIdentity(&mut self.matrix);
        self.flags = AnmVmFlags::from_bits(AnmVmFlags_Visible | AnmVmFlags_VisibleOverride);
        self.autoRotate = AnmAutoRotate_Off;
        self.pendingInterrupt = 0;
        self.posInterpDuration = 0;
        self.scriptTime.Initialize();
    }
}

impl Default for AnmVm {
    fn default() -> Self {
        AnmVm::new()
    }
}

impl core::ops::Deref for AnmVm {
    type Target = AnmVmBase;
    fn deref(&self) -> &AnmVmBase {
        unsafe { &*(self as *const AnmVm as *const AnmVmBase) }
    }
}
impl core::ops::DerefMut for AnmVm {
    fn deref_mut(&mut self) -> &mut AnmVmBase {
        unsafe { &mut *(self as *mut AnmVm as *mut AnmVmBase) }
    }
}

// ---------------------------------------------------------------------------
// AnmManager struct
// ---------------------------------------------------------------------------

pub struct AnmManager {
    pub sprites: [AnmLoadedSprite; MAX_ANM_SPRITES],
    pub textures: [LPDIRECT3DTEXTURE8; MAX_TEXTURE_FILES + 8],
    pub textureFiles: [*mut c_void; MAX_TEXTURE_FILES],
    pub spriteCount: i32,
    pub scripts: [*mut AnmRawInstr; MAX_ANM_SCRIPTS],
    pub idOffsetsByScript: [i32; MAX_ANM_SCRIPTS],
    pub anmFiles: [*mut AnmRawEntry; MAX_ANM_FILES],
    pub idOffsetsByFile: [u32; MAX_ANM_FILES],
    pub currentSurfaces: [LPDIRECT3DSURFACE8; MAX_SURFACES],
    pub surfaces: [LPDIRECT3DSURFACE8; MAX_SURFACES],
    pub surfaceInfo: [D3DXIMAGE_INFO; MAX_SURFACES],
    pub currentTextureFactor: D3DCOLOR,
    pub currentTexture: LPDIRECT3DTEXTURE8,
    pub currentBlendMode: u8,
    pub currentColorOp: u8,
    pub currentVertexShader: u8,
    pub currentZWriteDisable: u8,
    pub currentSprite: *mut AnmLoadedSprite,
    pub vertexBuffer: LPDIRECT3DVERTEXBUFFER8,
    pub vertexBufferContents: [RenderVertexInfo; 4],
    pub backBufferCopyTextureId: i32,
    pub backBufferCopyX: i32,
    pub backBufferCopyY: i32,
    pub backBufferCopyWidth: i32,
    pub backBufferCopyHeight: i32,
}

pub static mut g_AnmManager: *mut AnmManager = core::ptr::null_mut();

/// C++ global vertex buffers (AnmManager.cpp lines 9-11) used by DrawSprite.
pub static mut g_QuadsToDrawNoVertexBuf: [VertexTex1DiffuseXyzrwh; 4] = [VertexTex1DiffuseXyzrwh {
    position: D3DXVECTOR3::zero(),
    position_w: 1.0,
    diffuse: 0,
    texture_u: 0.0,
    texture_v: 0.0,
}; 4];
pub static mut g_PrimitivesToDrawUnknown: [VertexTex1DiffuseXyz; 4] = [VertexTex1DiffuseXyz {
    position: D3DXVECTOR3::zero(),
    diffuse: 0,
    texture_u: 0.0,
    texture_v: 0.0,
}; 4];

// ---------------------------------------------------------------------------
// Inline methods from AnmManager.hpp
// ---------------------------------------------------------------------------

impl AnmManager {
    pub fn ReleaseCurrentSurfaces(&mut self) {
        for i in 0..MAX_SURFACES {
            if self.currentSurfaces[i] != 0 {
                dx::release_resource(self.currentSurfaces[i]);
                self.currentSurfaces[i] = 0;
            }
        }
    }

    pub unsafe fn BackBufferEffects(&mut self) {
        if IS_VALID_TEXTURE_ID(self.backBufferCopyTextureId) {
            self.CopyBackBufferToTexture(
                self.backBufferCopyTextureId,
                self.backBufferCopyX,
                self.backBufferCopyY,
                self.backBufferCopyWidth,
                self.backBufferCopyHeight,
            );
            self.backBufferCopyTextureId = NO_TEXTURE;
        }
    }

    pub unsafe fn SetNewSprite(&mut self, vm: *mut AnmVm, spriteId: i32) {
        (*vm).Initialize();
        self.SetSprite(vm, spriteId);
    }

    pub unsafe fn SetScript(&mut self, vm: *mut AnmVm, scriptId: i32) {
        (*vm).scriptId = scriptId as i16;
        self.SetAndExecuteScript(vm, self.scripts[scriptId as usize]);
    }

    pub fn ClearScriptRange(&mut self, base: i32, range: i32) {
        for i in 0..range {
            self.scripts[(i + base) as usize] = core::ptr::null_mut();
        }
    }

    pub unsafe fn ShouldDraw(&self, vm: *mut AnmVm) -> BOOL {
        if (*vm).sprite.is_null() {
            return FALSE;
        }
        if !IS_VALID_TEXTURE_ID((*(*vm).sprite).textureId) {
            return FALSE;
        }
        if self.textures[(*(*vm).sprite).textureId as usize] == 0 {
            return FALSE;
        }
        TRUE
    }

    pub fn ClearBlendMode(&mut self) {
        self.currentBlendMode = AnmBlendMode_NotSet as u8;
    }
    pub fn ClearColorOp(&mut self) {
        self.currentColorOp = AnmColorOp_NotSet as u8;
    }
    pub fn ClearVertexShader(&mut self) {
        self.currentVertexShader = AnmVertexShader_NotSet as u8;
    }
    pub fn ClearTexture(&mut self) {
        self.currentTexture = 0;
    }
    pub fn ClearZWrite(&mut self) {
        self.currentZWriteDisable = AnmZWriteState_NotSet as u8;
    }
    pub fn ClearSprite(&mut self) {
        self.currentSprite = core::ptr::null_mut();
    }

    pub unsafe fn SetNewScript(&mut self, vm: *mut AnmVm, scriptId: i32) {
        (*vm).scriptId = scriptId as i16;
        (*vm).pos = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        (*vm).offset = D3DXVECTOR3::new(0.0, 0.0, 0.0);
        (*vm).fontWidth = DEFAULT_ANM_FONT_SIZE as u8;
        (*vm).fontHeight = DEFAULT_ANM_FONT_SIZE as u8;
        self.SetAndExecuteScript(vm, self.scripts[scriptId as usize]);
    }

    pub fn RequestBackBufferCopy(&mut self, textureId: i32, x: i32, y: i32, width: i32, height: i32) {
        self.backBufferCopyTextureId = textureId;
        self.backBufferCopyX = x;
        self.backBufferCopyY = y;
        self.backBufferCopyWidth = width;
        self.backBufferCopyHeight = height;
    }

    pub fn GetSprite(&mut self, index: i32) -> *mut AnmLoadedSprite {
        &mut self.sprites[index as usize] as *mut AnmLoadedSprite
    }

    pub fn ReleaseVertexBuffer(&mut self) {
        if self.vertexBuffer != 0 {
            dx::release_resource(self.vertexBuffer);
            self.vertexBuffer = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// AnmManager.cpp
// ---------------------------------------------------------------------------

/// `g_PrimitivesToDrawVertexBuf` (4 vertices, `D3DFVF_TEX1 | D3DFVF_XYZRHW`).
pub static mut g_PrimitivesToDrawVertexBuf: [VertexTex1Xyzrwh; 4] = [VertexTex1Xyzrwh {
    position: D3DXVECTOR3::zero(),
    position_w: 1.0,
    texture_u: 0.0,
    texture_v: 0.0,
}; 4];

/// `g_TextureFormatD3D8Mapping`.
pub const g_TextureFormatD3D8Mapping: [D3DFORMAT; 6] = [
    D3DFMT_UNKNOWN,
    D3DFMT_A8R8G8B8,
    D3DFMT_A1R5G5B5,
    D3DFMT_R5G6B5,
    D3DFMT_R8G8B8,
    D3DFMT_A4R4G4B4,
];

/// Pointer arithmetic helper: `OFFSET_PTR(T*, base, byteOffset)`.
#[inline]
unsafe fn offset_ptr<T>(base: *const u8, byteOffset: u32) -> *mut T {
    base.add(byteOffset as usize) as *mut T
}

impl AnmManager {
    /// `AnmManager::AnmManager`.
    pub fn new() -> AnmManager {
        let mut m: AnmManager = unsafe { core::mem::zeroed() };

        unsafe {
            g_PrimitivesToDrawVertexBuf[0].position_w = 1.0;
            g_PrimitivesToDrawVertexBuf[1].position_w = 1.0;
            g_PrimitivesToDrawVertexBuf[2].position_w = 1.0;
            g_PrimitivesToDrawVertexBuf[3].position_w = 1.0;
            g_PrimitivesToDrawVertexBuf[0].texture_u = 0.0;
            g_PrimitivesToDrawVertexBuf[0].texture_v = 0.0;
            g_PrimitivesToDrawVertexBuf[1].texture_u = 1.0;
            g_PrimitivesToDrawVertexBuf[1].texture_v = 0.0;
            g_PrimitivesToDrawVertexBuf[2].texture_u = 0.0;
            g_PrimitivesToDrawVertexBuf[2].texture_v = 1.0;
            g_PrimitivesToDrawVertexBuf[3].texture_u = 1.0;
            g_PrimitivesToDrawVertexBuf[3].texture_v = 1.0;

            g_QuadsToDrawNoVertexBuf[0].position_w = 1.0;
            g_QuadsToDrawNoVertexBuf[1].position_w = 1.0;
            g_QuadsToDrawNoVertexBuf[2].position_w = 1.0;
            g_QuadsToDrawNoVertexBuf[3].position_w = 1.0;
            g_QuadsToDrawNoVertexBuf[0].texture_u = 0.0;
            g_QuadsToDrawNoVertexBuf[0].texture_v = 0.0;
            g_QuadsToDrawNoVertexBuf[1].texture_u = 1.0;
            g_QuadsToDrawNoVertexBuf[1].texture_v = 0.0;
            g_QuadsToDrawNoVertexBuf[2].texture_u = 0.0;
            g_QuadsToDrawNoVertexBuf[2].texture_v = 1.0;
            g_QuadsToDrawNoVertexBuf[3].texture_u = 1.0;
            g_QuadsToDrawNoVertexBuf[3].texture_v = 1.0;
        }

        for i in 0..MAX_ANM_SPRITES {
            m.sprites[i].textureId = NO_TEXTURE;
        }

        m.vertexBuffer = 0;
        m.currentTexture = 0;
        m.currentBlendMode = AnmBlendMode_Normal as u8;
        m.currentColorOp = AnmColorOp_Modulate as u8;
        m.currentTextureFactor = 1; // NOTE: set like a mode parameter despite being a color
        m.currentVertexShader = AnmVertexShader_0 as u8;
        m.currentZWriteDisable = 0;
        m.backBufferCopyTextureId = NO_TEXTURE;
        m
    }

    /// `AnmManager::SetupVertexBuffer`.
    pub unsafe fn SetupVertexBuffer(&mut self) -> ZunResult {
        self.vertexBufferContents[0].position.x = -128.0;
        self.vertexBufferContents[2].position.x = -128.0;
        self.vertexBufferContents[1].position.x = 128.0;
        self.vertexBufferContents[3].position.x = 128.0;

        self.vertexBufferContents[0].position.y = -128.0;
        self.vertexBufferContents[1].position.y = -128.0;
        self.vertexBufferContents[2].position.y = 128.0;
        self.vertexBufferContents[3].position.y = 128.0;

        self.vertexBufferContents[2].position.z = 0.0;
        self.vertexBufferContents[3].position.z = 0.0;
        self.vertexBufferContents[0].position.z = 0.0;
        self.vertexBufferContents[1].position.z = 0.0;

        self.vertexBufferContents[0].texture_u = 0.0;
        self.vertexBufferContents[2].texture_u = 0.0;
        self.vertexBufferContents[1].texture_u = 1.0;
        self.vertexBufferContents[3].texture_u = 1.0;
        self.vertexBufferContents[0].texture_v = 0.0;
        self.vertexBufferContents[1].texture_v = 0.0;
        self.vertexBufferContents[2].texture_v = 1.0;
        self.vertexBufferContents[3].texture_v = 1.0;

        for i in 0..4 {
            g_PrimitivesToDrawUnknown[i].position = self.vertexBufferContents[i].position;
            g_PrimitivesToDrawUnknown[i].texture_u = self.vertexBufferContents[i].texture_u;
            g_PrimitivesToDrawUnknown[i].texture_v = self.vertexBufferContents[i].texture_v;
        }

        if g_Supervisor.IsVertexBufferDisabled() == 0 {
            let size = core::mem::size_of::<[RenderVertexInfo; 4]>() as u32;
            let mut vb: LPDIRECT3DVERTEXBUFFER8 = 0;
            dx::dev().CreateVertexBuffer(
                size,
                0,
                D3DFVF_TEX1 | D3DFVF_XYZ,
                D3DPOOL_MANAGED,
                &mut vb,
            );
            self.vertexBuffer = vb;
            if vb != 0 {
                dx::vertex_buffer_upload(
                    vb,
                    self.vertexBufferContents.as_ptr() as *const u8,
                    size as usize,
                );
                dx::dev().SetStreamSource(0, vb, core::mem::size_of::<RenderVertexInfo>() as u32);
            }
        }
        ZUN_SUCCESS
    }

    /// `AnmManager::~AnmManager` (empty in the original).
    pub fn destroy(&mut self) {}

    /// `AnmManager::LoadTexture`.
    pub unsafe fn LoadTexture(
        &mut self,
        textureId: i32,
        textureName: &str,
        mut textureFormat: i32,
        colorKey: D3DCOLOR,
    ) -> ZunResult {
        self.UnloadTexture(textureId);
        let data = FileSystem::OpenPath(textureName, FALSE);
        self.textureFiles[textureId as usize] = data as *mut c_void;

        if data.is_null() {
            return ZUN_ERROR;
        }

        if g_Supervisor.Is16bitColorMode() != 0 {
            let fmt = g_TextureFormatD3D8Mapping[textureFormat as usize];
            if fmt == D3DFMT_A8R8G8B8 || fmt == D3DFMT_UNKNOWN {
                textureFormat = TEX_FMT_A4R4G4B4;
            } else if fmt == D3DFMT_R8G8B8 {
                textureFormat = TEX_FMT_R5G6B5;
            }
        }

        let tex = dx::create_texture_from_memory(
            data,
            g_ReadFileSize as usize,
            g_TextureFormatD3D8Mapping[textureFormat as usize],
            colorKey,
        );
        self.textures[textureId as usize] = tex;
        if tex == 0 {
            return ZUN_ERROR;
        }

        ZUN_SUCCESS
    }

    /// `AnmManager::LoadTextureAlphaChannel`. The per-pixel channel copy of the
    /// original is delegated to the host (WebGL texture update).
    pub unsafe fn LoadTextureAlphaChannel(
        &mut self,
        textureId: i32,
        textureName: &str,
        _textureFormat: i32,
        colorKey: D3DCOLOR,
    ) -> ZunResult {
        let data = FileSystem::OpenPath(textureName, FALSE);
        if data.is_null() {
            return ZUN_ERROR;
        }

        let tex = self.textures[textureId as usize];
        let mut surfaceDesc: D3DSURFACE_DESC = core::mem::zeroed();
        if tex == 0 || dx::TextureGetLevelDesc(tex, 0, &mut surfaceDesc) != D3D_OK {
            ZUN_FREE(data);
            return ZUN_ERROR;
        }

        if surfaceDesc.Format != D3DFMT_A8R8G8B8
            && surfaceDesc.Format != D3DFMT_A4R4G4B4
            && surfaceDesc.Format != D3DFMT_A1R5G5B5
        {
            g_GameErrorContext.Fatal(TH_ERR_ANMMANAGER_UNK_TEX_FORMAT);
            ZUN_FREE(data);
            return ZUN_ERROR;
        }

        let r = host::host_gfx_texture_set_alpha_from_image(
            tex,
            data,
            g_ReadFileSize as usize,
            colorKey,
        );
        ZUN_FREE(data);
        if r >= 0 {
            ZUN_SUCCESS
        } else {
            ZUN_ERROR
        }
    }

    /// `AnmManager::CreateEmptyTexture`.
    pub unsafe fn CreateEmptyTexture(
        &mut self,
        textureId: i32,
        width: u32,
        height: u32,
        textureFormat: i32,
    ) -> ZunResult {
        let mut tex: LPDIRECT3DTEXTURE8 = 0;
        dx::D3DXCreateTexture(
            dx::device(),
            width,
            height,
            1,
            0,
            g_TextureFormatD3D8Mapping[textureFormat as usize],
            D3DPOOL_MANAGED,
            &mut tex,
        );
        self.textures[textureId as usize] = tex;
        ZUN_SUCCESS
    }

    /// `AnmManager::UnloadTexture`.
    pub unsafe fn UnloadTexture(&mut self, textureId: i32) {
        let id = textureId as usize;
        if self.textures[id] != 0 {
            dx::release_resource(self.textures[id]);
            self.textures[id] = 0;
        }
        ZUN_FREE(self.textureFiles[id] as *mut u8);
        self.textureFiles[id] = core::ptr::null_mut();
    }

    /// `AnmManager::LoadAnm`.
    pub unsafe fn LoadAnm(&mut self, anmSlot: i32, path: &str, idOffset: i32) -> ZunResult {
        self.UnloadAnm(anmSlot);
        let data = FileSystem::OpenPath(path, FALSE);
        self.anmFiles[anmSlot as usize] = data as *mut AnmRawEntry;

        let anmEntry = self.anmFiles[anmSlot as usize];
        if anmEntry.is_null() {
            g_GameErrorContext.Fatal(&crate::th_fmt!(TH_ERR_ANMMANAGER_SPRITE_CORRUPTED, path));
            return ZUN_ERROR;
        }

        (*anmEntry).textureId = anmSlot as u32;

        let mut texturePath = offset_ptr::<u8>(anmEntry as *const u8, (*anmEntry).texturePathOffset);
        if *texturePath == b'@' {
            self.CreateEmptyTexture(
                (*anmEntry).textureId as i32,
                (*anmEntry).width as u32,
                (*anmEntry).height as u32,
                (*anmEntry).format as i32,
            );
        } else {
            let name = core::ffi::CStr::from_ptr(texturePath as *const core::ffi::c_char)
                .to_string_lossy()
                .into_owned();
            if self.LoadTexture(
                (*anmEntry).textureId as i32,
                &name,
                (*anmEntry).format as i32,
                (*anmEntry).colorKey,
            ) != ZUN_SUCCESS
            {
                g_GameErrorContext.Fatal(&crate::th_fmt!(TH_ERR_ANMMANAGER_TEXTURE_CORRUPTED, name));
                return ZUN_ERROR;
            }
        }

        if (*anmEntry).alphaTexturePathOffset != 0 {
            texturePath = offset_ptr::<u8>(anmEntry as *const u8, (*anmEntry).alphaTexturePathOffset);
            let name = core::ffi::CStr::from_ptr(texturePath as *const core::ffi::c_char)
                .to_string_lossy()
                .into_owned();
            if self.LoadTextureAlphaChannel(
                (*anmEntry).textureId as i32,
                &name,
                (*anmEntry).format as i32,
                (*anmEntry).colorKey,
            ) != ZUN_SUCCESS
            {
                g_GameErrorContext.Fatal(&crate::th_fmt!(TH_ERR_ANMMANAGER_TEXTURE_CORRUPTED, name));
                return ZUN_ERROR;
            }
        }

        (*anmEntry).idOffset = idOffset as u32;

        let mut curOffset = AnmRawEntry_spriteOffsets(anmEntry);

        for _i in 0..(*anmEntry).numSprites {
            let rawSprite = offset_ptr::<AnmRawSprite>(anmEntry as *const u8, *curOffset);
            let mut loadedSprite: AnmLoadedSprite = core::mem::zeroed();
            loadedSprite.textureId = (*anmEntry).textureId as i32;
            loadedSprite.bounds.left = (*rawSprite).position.x;
            loadedSprite.bounds.top = (*rawSprite).position.y;
            loadedSprite.bounds.right = (*rawSprite).position.x + (*rawSprite).size.x;
            loadedSprite.bounds.bottom = (*rawSprite).position.y + (*rawSprite).size.y;
            loadedSprite.textureWidth = (*anmEntry).width as f32;
            loadedSprite.textureHeight = (*anmEntry).height as f32;
            self.LoadSprite((*rawSprite).id.wrapping_add(idOffset as u32), &loadedSprite);
            curOffset = curOffset.add(1);
        }

        for _i in 0..(*anmEntry).numScripts {
            let scriptId = (*curOffset).wrapping_add(idOffset as u32);
            let instr = offset_ptr::<AnmRawInstr>(anmEntry as *const u8, *curOffset.add(1));
            self.scripts[scriptId as usize] = instr;
            self.idOffsetsByScript[scriptId as usize] = idOffset;
            curOffset = curOffset.add(2);
        }

        self.idOffsetsByFile[anmSlot as usize] = idOffset as u32;

        ZUN_SUCCESS
    }

    /// `AnmManager::UnloadAnm`.
    pub unsafe fn UnloadAnm(&mut self, anmSlot: i32) {
        let slot = anmSlot as usize;
        if self.anmFiles[slot].is_null() {
            return;
        }
        let anmEntry = self.anmFiles[slot];
        let idOffset = self.idOffsetsByFile[slot];
        let mut curOffset = AnmRawEntry_spriteOffsets(anmEntry);

        for _i in 0..(*anmEntry).numSprites {
            let spriteId = *(offset_ptr::<i32>(anmEntry as *const u8, *curOffset));
            let idx = spriteId.wrapping_add(idOffset as i32) as usize;
            self.sprites[idx] = core::mem::zeroed();
            self.sprites[idx].textureId = NO_TEXTURE;
            curOffset = curOffset.add(1);
        }

        for _i in 0..(*anmEntry).numScripts {
            let scriptId = (*curOffset).wrapping_add(idOffset) as usize;
            self.scripts[scriptId] = core::ptr::null_mut();
            self.idOffsetsByScript[scriptId] = 0;
            curOffset = curOffset.add(2);
        }
        self.idOffsetsByFile[slot] = 0;
        self.UnloadTexture((*anmEntry).textureId as i32);
        ZUN_FREE(anmEntry as *mut u8);
        self.anmFiles[slot] = core::ptr::null_mut();
        self.currentBlendMode = AnmBlendMode_NotSet as u8;
        self.currentColorOp = AnmColorOp_NotSet as u8;
        self.currentVertexShader = AnmVertexShader_NotSet as u8;
        self.currentTexture = 0;
    }

    /// `AnmManager::LoadSprite`.
    pub unsafe fn LoadSprite(&mut self, spriteId: u32, sprite: *const AnmLoadedSprite) {
        let id = spriteId as usize;
        self.sprites[id] = *sprite;
        self.sprites[id].uniqueId = self.spriteCount;
        self.spriteCount += 1;

        self.sprites[id].uv.left = self.sprites[id].bounds.left / self.sprites[id].textureWidth;
        self.sprites[id].uv.right = self.sprites[id].bounds.right / self.sprites[id].textureWidth;
        self.sprites[id].uv.top = self.sprites[id].bounds.top / self.sprites[id].textureHeight;
        self.sprites[id].uv.bottom = self.sprites[id].bounds.bottom / self.sprites[id].textureHeight;

        self.sprites[id].width = self.sprites[id].bounds.right - self.sprites[id].bounds.left;
        self.sprites[id].height = self.sprites[id].bounds.bottom - self.sprites[id].bounds.top;
    }

    /// `AnmManager::SetSprite`.
    pub unsafe fn SetSprite(&mut self, vm: *mut AnmVm, spriteId: i32) -> ZunResult {
        if !IS_VALID_TEXTURE_ID(self.sprites[spriteId as usize].textureId) {
            return ZUN_ERROR;
        }

        (*vm).spriteId = spriteId as i16;
        (*vm).sprite = &mut self.sprites[spriteId as usize] as *mut AnmLoadedSprite;
        D3DXMatrixIdentity(&mut (*vm).matrix);
        (*vm).matrix.m[0][0] = (*(*vm).sprite).width / (*(*vm).sprite).textureWidth;
        (*vm).matrix.m[1][1] = (*(*vm).sprite).height / (*(*vm).sprite).textureHeight;

        ZUN_SUCCESS
    }

    /// `AnmManager::SetAndExecuteScript`.
    pub unsafe fn SetAndExecuteScript(&mut self, vm: *mut AnmVm, script: *mut AnmRawInstr) {
        (*vm).flags.flip = AnmVmMirror_None;
        (*vm).Initialize();
        (*vm).script = script;
        (*vm).currentInstruction = (*vm).script;

        (*vm).scriptTime.SetCurrent(0);

        (*vm).flags.isVisible = 0;
        if !script.is_null() {
            self.RunAnm(vm);
        }
    }

    /// `AnmManager::SetRenderStateForVm`.
    pub unsafe fn SetRenderStateForVm(&mut self, vm: *mut AnmVm) {
        if self.currentBlendMode as u32 != (*vm).flags.blendMode {
            self.currentBlendMode = (*vm).flags.blendMode as u8;
            if self.currentBlendMode as i32 == AnmBlendMode_Normal {
                dx::dev().SetRenderState(D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA);
            } else {
                dx::dev().SetRenderState(D3DRS_DESTBLEND, D3DBLEND_ONE);
            }
        }
        if g_Supervisor.IsHardwareBlendingDisabled() == 0
            && g_Supervisor.IsColorCompositingDisabled() == 0
            && self.currentColorOp as u32 != (*vm).flags.colorOp
        {
            self.currentColorOp = (*vm).flags.colorOp as u8;
            if self.currentColorOp as i32 == AnmColorOp_Modulate {
                dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE);
            } else {
                dx::dev().SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_ADD);
            }
        }
        if g_Supervisor.IsVertexBufferDisabled() == 0 {
            if self.currentTextureFactor != (*vm).color {
                self.currentTextureFactor = (*vm).color;
                dx::dev().SetRenderState(D3DRS_TEXTUREFACTOR, self.currentTextureFactor);
            }
        } else {
            g_QuadsToDrawNoVertexBuf[0].diffuse = (*vm).color;
            g_QuadsToDrawNoVertexBuf[1].diffuse = (*vm).color;
            g_QuadsToDrawNoVertexBuf[2].diffuse = (*vm).color;
            g_QuadsToDrawNoVertexBuf[3].diffuse = (*vm).color;
            g_PrimitivesToDrawUnknown[0].diffuse = (*vm).color;
            g_PrimitivesToDrawUnknown[1].diffuse = (*vm).color;
            g_PrimitivesToDrawUnknown[2].diffuse = (*vm).color;
            g_PrimitivesToDrawUnknown[3].diffuse = (*vm).color;
        }
        if g_Supervisor.IsDepthTestDisabled() == 0
            && self.currentZWriteDisable as u32 != (*vm).flags.zWriteDisable
        {
            self.currentZWriteDisable = (*vm).flags.zWriteDisable as u8;
            if self.currentZWriteDisable == 0 {
                dx::dev().SetRenderState(D3DRS_ZWRITEENABLE, TRUE as u32);
            } else {
                dx::dev().SetRenderState(D3DRS_ZWRITEENABLE, FALSE as u32);
            }
        }
    }

    /// `AnmManager::DrawSprite`.
    pub unsafe fn DrawSprite(&mut self, vm: *mut AnmVm, roundVertices: BOOL) -> ZunResult {
        const ZERO_POINT_FIVE: f32 = 0.5;
        if roundVertices != 0 {
            // x87 `frndint; fsub 0.5` from the inline assembly: top vertices
            // (0/1) share one Y, bottom vertices (2/3) share the other.
            let x0 = g_PrimitivesToDrawVertexBuf[0].position.x.round() - ZERO_POINT_FIVE;
            let x1 = g_PrimitivesToDrawVertexBuf[1].position.x.round() - ZERO_POINT_FIVE;
            let y0 = g_PrimitivesToDrawVertexBuf[0].position.y.round() - ZERO_POINT_FIVE;
            let y2 = g_PrimitivesToDrawVertexBuf[2].position.y.round() - ZERO_POINT_FIVE;
            g_PrimitivesToDrawVertexBuf[0].position.x = x0;
            g_PrimitivesToDrawVertexBuf[2].position.x = x0;
            g_PrimitivesToDrawVertexBuf[1].position.x = x1;
            g_PrimitivesToDrawVertexBuf[3].position.x = x1;
            g_PrimitivesToDrawVertexBuf[0].position.y = y0;
            g_PrimitivesToDrawVertexBuf[1].position.y = y0;
            g_PrimitivesToDrawVertexBuf[2].position.y = y2;
            g_PrimitivesToDrawVertexBuf[3].position.y = y2;
        }
        g_PrimitivesToDrawVertexBuf[0].position.z = (*vm).pos.z;
        g_PrimitivesToDrawVertexBuf[1].position.z = (*vm).pos.z;
        g_PrimitivesToDrawVertexBuf[2].position.z = (*vm).pos.z;
        g_PrimitivesToDrawVertexBuf[3].position.z = (*vm).pos.z;
        if self.currentSprite != (*vm).sprite {
            self.currentSprite = (*vm).sprite;
            let left = (*(*vm).sprite).uv.left + (*vm).uvScroll.x;
            let right = (*(*vm).sprite).uv.right + (*vm).uvScroll.x;
            let top = (*(*vm).sprite).uv.top + (*vm).uvScroll.y;
            let bottom = (*(*vm).sprite).uv.bottom + (*vm).uvScroll.y;
            g_PrimitivesToDrawVertexBuf[0].texture_u = left;
            g_PrimitivesToDrawVertexBuf[2].texture_u = left;
            g_PrimitivesToDrawVertexBuf[1].texture_u = right;
            g_PrimitivesToDrawVertexBuf[3].texture_u = right;
            g_PrimitivesToDrawVertexBuf[0].texture_v = top;
            g_PrimitivesToDrawVertexBuf[1].texture_v = top;
            g_PrimitivesToDrawVertexBuf[2].texture_v = bottom;
            g_PrimitivesToDrawVertexBuf[3].texture_v = bottom;
            if self.currentTexture != self.textures[(*(*vm).sprite).textureId as usize] {
                self.currentTexture = self.textures[(*(*vm).sprite).textureId as usize];
                dx::dev().SetTexture(0, self.currentTexture);
            }
        }
        if self.currentVertexShader as i32 != AnmVertexShader_SpriteVertex {
            if g_Supervisor.IsVertexBufferDisabled() == 0 {
                dx::dev().SetVertexShader(D3DFVF_TEX1 | D3DFVF_XYZRHW);
            } else {
                dx::dev().SetVertexShader(D3DFVF_TEX1 | D3DFVF_DIFFUSE | D3DFVF_XYZRHW);
            }
            self.currentVertexShader = AnmVertexShader_SpriteVertex as u8;
        }
        self.SetRenderStateForVm(vm);
        if g_Supervisor.IsVertexBufferDisabled() == 0 {
            dx::dev().DrawPrimitiveUP(
                D3DPT_TRIANGLESTRIP,
                2,
                g_PrimitivesToDrawVertexBuf.as_ptr() as *const c_void,
                core::mem::size_of::<VertexTex1Xyzrwh>() as u32,
            );
        } else {
            for i in 0..4 {
                g_QuadsToDrawNoVertexBuf[i].position.x = g_PrimitivesToDrawVertexBuf[i].position.x;
                g_QuadsToDrawNoVertexBuf[i].position.y = g_PrimitivesToDrawVertexBuf[i].position.y;
                g_QuadsToDrawNoVertexBuf[i].position.z = g_PrimitivesToDrawVertexBuf[i].position.z;
            }
            let left = (*(*vm).sprite).uv.left + (*vm).uvScroll.x;
            let right = (*(*vm).sprite).uv.right + (*vm).uvScroll.x;
            let top = (*(*vm).sprite).uv.top + (*vm).uvScroll.y;
            let bottom = (*(*vm).sprite).uv.bottom + (*vm).uvScroll.y;
            g_QuadsToDrawNoVertexBuf[0].texture_u = left;
            g_QuadsToDrawNoVertexBuf[2].texture_u = left;
            g_QuadsToDrawNoVertexBuf[1].texture_u = right;
            g_QuadsToDrawNoVertexBuf[3].texture_u = right;
            g_QuadsToDrawNoVertexBuf[0].texture_v = top;
            g_QuadsToDrawNoVertexBuf[1].texture_v = top;
            g_QuadsToDrawNoVertexBuf[2].texture_v = bottom;
            g_QuadsToDrawNoVertexBuf[3].texture_v = bottom;
            dx::dev().DrawPrimitiveUP(
                D3DPT_TRIANGLESTRIP,
                2,
                g_QuadsToDrawNoVertexBuf.as_ptr() as *const c_void,
                core::mem::size_of::<VertexTex1DiffuseXyzrwh>() as u32,
            );
        }
        ZUN_SUCCESS
    }

    /// `AnmManager::Draw2D`.
    pub unsafe fn Draw2D(&mut self, vm: *mut AnmVm) -> ZunResult {
        if (*vm).IsVisible() == 0 {
            return ZUN_ERROR;
        }
        if (*vm).flags.isVisibleOverride == 0 {
            return ZUN_ERROR;
        }
        if (*vm).color == COLOR_NONE {
            return ZUN_ERROR;
        }
        let halfWidth = (*(*vm).sprite).width * (*vm).scaleX / 2.0;
        let halfHeight = (*(*vm).sprite).height * (*vm).scaleY / 2.0;
        if (*vm).flags.anchor & AnmVmAnchor_Left == 0 {
            g_PrimitivesToDrawVertexBuf[0].position.x = (*vm).pos.x - halfWidth;
            g_PrimitivesToDrawVertexBuf[2].position.x = (*vm).pos.x - halfWidth;
            g_PrimitivesToDrawVertexBuf[1].position.x = (*vm).pos.x + halfWidth;
            g_PrimitivesToDrawVertexBuf[3].position.x = (*vm).pos.x + halfWidth;
        } else {
            g_PrimitivesToDrawVertexBuf[0].position.x = (*vm).pos.x;
            g_PrimitivesToDrawVertexBuf[2].position.x = (*vm).pos.x;
            g_PrimitivesToDrawVertexBuf[1].position.x = (*vm).pos.x + halfWidth + halfWidth;
            g_PrimitivesToDrawVertexBuf[3].position.x = (*vm).pos.x + halfWidth + halfWidth;
        }
        if (*vm).flags.anchor & AnmVmAnchor_Top == 0 {
            g_PrimitivesToDrawVertexBuf[0].position.y = (*vm).pos.y - halfHeight;
            g_PrimitivesToDrawVertexBuf[1].position.y = (*vm).pos.y - halfHeight;
            g_PrimitivesToDrawVertexBuf[2].position.y = (*vm).pos.y + halfHeight;
            g_PrimitivesToDrawVertexBuf[3].position.y = (*vm).pos.y + halfHeight;
        } else {
            g_PrimitivesToDrawVertexBuf[0].position.y = (*vm).pos.y;
            g_PrimitivesToDrawVertexBuf[1].position.y = (*vm).pos.y;
            g_PrimitivesToDrawVertexBuf[2].position.y = (*vm).pos.y + halfHeight + halfHeight;
            g_PrimitivesToDrawVertexBuf[3].position.y = (*vm).pos.y + halfHeight + halfHeight;
        }
        self.DrawSprite(vm, RENDER_VERTICES_ROUND_INPUTS)
    }

    /// `AnmManager::TranslateRotation`.
    pub fn TranslateRotation(
        &mut self,
        coord: *mut D3DXVECTOR3,
        x: f32,
        y: f32,
        sine: f32,
        cosine: f32,
        xOffset: f32,
        yOffset: f32,
    ) {
        unsafe {
            (*coord).x = x * cosine + y * sine + xOffset;
            (*coord).y = -x * sine + y * cosine + yOffset;
        }
    }

    /// `AnmManager::Draw2DRotated`.
    pub unsafe fn Draw2DRotated(&mut self, vm: *mut AnmVm) -> ZunResult {
        if (*vm).rotation.z == 0.0 {
            return self.Draw2D(vm);
        }
        if (*vm).IsVisible() == 0 {
            return ZUN_ERROR;
        }
        if (*vm).flags.isVisibleOverride == 0 {
            return ZUN_ERROR;
        }
        if (*vm).color == COLOR_NONE {
            return ZUN_ERROR;
        }
        let rotation = (*vm).rotation.z;
        let (yOffset, xOffset) = crate::ZunMath::sincos(rotation);
        let x = crate::ZunMath::rintf((*vm).pos.x);
        let y = crate::ZunMath::rintf((*vm).pos.y);
        let halfWidth = crate::ZunMath::rintf((*(*vm).sprite).width * (*vm).scaleX / 2.0);
        let halfHeight = crate::ZunMath::rintf((*(*vm).sprite).height * (*vm).scaleY / 2.0);
        self.TranslateRotation(&mut g_PrimitivesToDrawVertexBuf[0].position, -halfWidth - 0.5, -halfHeight - 0.5, yOffset, xOffset, x, y);
        self.TranslateRotation(&mut g_PrimitivesToDrawVertexBuf[1].position, halfWidth - 0.5, -halfHeight - 0.5, yOffset, xOffset, x, y);
        self.TranslateRotation(&mut g_PrimitivesToDrawVertexBuf[2].position, -halfWidth - 0.5, halfHeight - 0.5, yOffset, xOffset, x, y);
        self.TranslateRotation(&mut g_PrimitivesToDrawVertexBuf[3].position, halfWidth - 0.5, halfHeight - 0.5, yOffset, xOffset, x, y);
        g_PrimitivesToDrawVertexBuf[0].position.z = (*vm).pos.z;
        g_PrimitivesToDrawVertexBuf[1].position.z = (*vm).pos.z;
        g_PrimitivesToDrawVertexBuf[2].position.z = (*vm).pos.z;
        g_PrimitivesToDrawVertexBuf[3].position.z = (*vm).pos.z;
        if (*vm).flags.anchor & AnmVmAnchor_Left != 0 {
            for i in 0..4 {
                g_PrimitivesToDrawVertexBuf[i].position.x += halfWidth;
            }
        }
        if (*vm).flags.anchor & AnmVmAnchor_Top != 0 {
            for i in 0..4 {
                g_PrimitivesToDrawVertexBuf[i].position.y += halfHeight;
            }
        }
        self.DrawSprite(vm, RENDER_VERTICES_DEFAULT)
    }

    /// `AnmManager::Draw2DSmooth`.
    pub unsafe fn Draw2DSmooth(&mut self, vm: *mut AnmVm) -> ZunResult {
        if (*vm).IsVisible() == 0 {
            return ZUN_ERROR;
        }
        if (*vm).flags.isVisibleOverride == 0 {
            return ZUN_ERROR;
        }
        if (*vm).color == COLOR_NONE {
            return ZUN_ERROR;
        }
        let halfWidth = (*(*vm).sprite).width * (*vm).scaleX / 2.0;
        let halfHeight = (*(*vm).sprite).height * (*vm).scaleY / 2.0;
        if (*vm).flags.anchor & AnmVmAnchor_Left == 0 {
            g_PrimitivesToDrawVertexBuf[0].position.x = (*vm).pos.x - halfWidth;
            g_PrimitivesToDrawVertexBuf[2].position.x = (*vm).pos.x - halfWidth;
            g_PrimitivesToDrawVertexBuf[1].position.x = (*vm).pos.x + halfWidth;
            g_PrimitivesToDrawVertexBuf[3].position.x = (*vm).pos.x + halfWidth;
        } else {
            g_PrimitivesToDrawVertexBuf[0].position.x = (*vm).pos.x;
            g_PrimitivesToDrawVertexBuf[2].position.x = (*vm).pos.x;
            g_PrimitivesToDrawVertexBuf[1].position.x = (*vm).pos.x + halfWidth + halfWidth;
            g_PrimitivesToDrawVertexBuf[3].position.x = (*vm).pos.x + halfWidth + halfWidth;
        }
        if (*vm).flags.anchor & AnmVmAnchor_Top == 0 {
            g_PrimitivesToDrawVertexBuf[0].position.y = (*vm).pos.y - halfHeight;
            g_PrimitivesToDrawVertexBuf[1].position.y = (*vm).pos.y - halfHeight;
            g_PrimitivesToDrawVertexBuf[2].position.y = (*vm).pos.y + halfHeight;
            g_PrimitivesToDrawVertexBuf[3].position.y = (*vm).pos.y + halfHeight;
        } else {
            g_PrimitivesToDrawVertexBuf[0].position.y = (*vm).pos.y;
            g_PrimitivesToDrawVertexBuf[1].position.y = (*vm).pos.y;
            g_PrimitivesToDrawVertexBuf[2].position.y = (*vm).pos.y + halfHeight + halfHeight;
            g_PrimitivesToDrawVertexBuf[3].position.y = (*vm).pos.y + halfHeight + halfHeight;
        }
        self.DrawSprite(vm, RENDER_VERTICES_DEFAULT)
    }

    /// `AnmManager::Draw3DRotated`.
    pub unsafe fn Draw3DRotated(&mut self, vm: *mut AnmVm) -> ZunResult {
        let mut worldTransformMatrix = (*vm).matrix;
        let mut rotationMatrix: D3DXMATRIX = core::mem::zeroed();
        let mut textureMatrix: D3DXMATRIX;

        if (*vm).IsVisible() == 0 {
            return ZUN_ERROR;
        }
        if (*vm).flags.isVisibleOverride == 0 {
            return ZUN_ERROR;
        }
        if (*vm).color == COLOR_NONE {
            return ZUN_ERROR;
        }

        worldTransformMatrix.m[0][0] *= (*vm).scaleX;
        worldTransformMatrix.m[1][1] *= -(*vm).scaleY;

        if (*vm).rotation.x != 0.0 {
            D3DXMatrixRotationX(&mut rotationMatrix, (*vm).rotation.x);
            let tmp = worldTransformMatrix;
            D3DXMatrixMultiply(&mut worldTransformMatrix, &tmp, &rotationMatrix);
        }
        if (*vm).rotation.y != 0.0 {
            D3DXMatrixRotationY(&mut rotationMatrix, (*vm).rotation.y);
            let tmp = worldTransformMatrix;
            D3DXMatrixMultiply(&mut worldTransformMatrix, &tmp, &rotationMatrix);
        }
        if (*vm).rotation.z != 0.0 {
            D3DXMatrixRotationZ(&mut rotationMatrix, (*vm).rotation.z);
            let tmp = worldTransformMatrix;
            D3DXMatrixMultiply(&mut worldTransformMatrix, &tmp, &rotationMatrix);
        }

        if (*vm).flags.anchor & AnmVmAnchor_Left == 0 {
            worldTransformMatrix.m[3][0] = (*vm).pos.x;
        } else {
            worldTransformMatrix.m[3][0] =
                ((*(*vm).sprite).width * (*vm).scaleX / 2.0).abs() + (*vm).pos.x;
        }
        if (*vm).flags.anchor & AnmVmAnchor_Top == 0 {
            worldTransformMatrix.m[3][1] = -(*vm).pos.y;
        } else {
            worldTransformMatrix.m[3][1] =
                -(*vm).pos.y - ((*(*vm).sprite).height * (*vm).scaleY / 2.0).abs();
        }
        worldTransformMatrix.m[3][2] = (*vm).pos.z;

        dx::dev().SetTransform(D3DTS_WORLD, &worldTransformMatrix);

        if self.currentSprite != (*vm).sprite {
            self.currentSprite = (*vm).sprite;
            textureMatrix = (*vm).matrix;
            textureMatrix.m[2][0] = (*(*vm).sprite).uv.left + (*vm).uvScroll.x;
            textureMatrix.m[2][1] = (*(*vm).sprite).uv.top + (*vm).uvScroll.y;
            dx::dev().SetTransform(D3DTS_TEXTURE0, &textureMatrix);
            if self.currentTexture != self.textures[(*(*vm).sprite).textureId as usize] {
                self.currentTexture = self.textures[(*(*vm).sprite).textureId as usize];
                dx::dev().SetTexture(0, self.currentTexture);
            }
        }

        if self.currentVertexShader as i32 != AnmVertexShader_RenderVertexInfo {
            if g_Supervisor.IsVertexBufferDisabled() == 0 {
                dx::dev().SetVertexShader(D3DFVF_TEX1 | D3DFVF_XYZ);
                dx::dev().SetStreamSource(
                    0,
                    self.vertexBuffer,
                    core::mem::size_of::<RenderVertexInfo>() as u32,
                );
            } else {
                dx::dev().SetVertexShader(D3DFVF_TEX1 | D3DFVF_DIFFUSE | D3DFVF_XYZ);
            }
            self.currentVertexShader = AnmVertexShader_RenderVertexInfo as u8;
        }

        self.SetRenderStateForVm(vm);

        if g_Supervisor.IsVertexBufferDisabled() == 0 {
            dx::dev().DrawPrimitive(D3DPT_TRIANGLESTRIP, 0, 2);
        } else {
            dx::dev().DrawPrimitiveUP(
                D3DPT_TRIANGLESTRIP,
                2,
                g_PrimitivesToDrawUnknown.as_ptr() as *const c_void,
                core::mem::size_of::<VertexTex1DiffuseXyz>() as u32,
            );
        }
        ZUN_SUCCESS
    }

    /// `AnmManager::Draw3D`.
    pub unsafe fn Draw3D(&mut self, vm: *mut AnmVm) -> ZunResult {
        if (*vm).IsVisible() == 0 {
            return ZUN_ERROR;
        }
        if (*vm).flags.isVisibleOverride == 0 {
            return ZUN_ERROR;
        }
        if (*vm).rotation.x != 0.0 || (*vm).rotation.y != 0.0 || (*vm).rotation.z != 0.0 {
            return self.Draw3DRotated(vm);
        }
        if (*vm).color == COLOR_NONE {
            return ZUN_ERROR;
        }

        let mut worldTransformMatrix = (*vm).matrix;
        let mut textureMatrix: D3DXMATRIX;
        worldTransformMatrix.m[3][0] = crate::ZunMath::rintf((*vm).pos.x) - 0.5;
        worldTransformMatrix.m[3][1] = -crate::ZunMath::rintf((*vm).pos.y) + 0.5;
        if (*vm).flags.anchor & AnmVmAnchor_Left != 0 {
            worldTransformMatrix.m[3][0] += (*(*vm).sprite).width * (*vm).scaleX / 2.0;
        }
        if (*vm).flags.anchor & AnmVmAnchor_Top != 0 {
            worldTransformMatrix.m[3][1] -= (*(*vm).sprite).height * (*vm).scaleY / 2.0;
        }
        worldTransformMatrix.m[3][2] = (*vm).pos.z;
        worldTransformMatrix.m[0][0] *= (*vm).scaleX;
        worldTransformMatrix.m[1][1] *= -(*vm).scaleY;
        dx::dev().SetTransform(D3DTS_WORLD, &worldTransformMatrix);

        if self.currentSprite != (*vm).sprite {
            self.currentSprite = (*vm).sprite;
            textureMatrix = (*vm).matrix;
            textureMatrix.m[2][0] = (*(*vm).sprite).uv.left + (*vm).uvScroll.x;
            textureMatrix.m[2][1] = (*(*vm).sprite).uv.top + (*vm).uvScroll.y;
            dx::dev().SetTransform(D3DTS_TEXTURE0, &textureMatrix);
            if self.currentTexture != self.textures[(*(*vm).sprite).textureId as usize] {
                self.currentTexture = self.textures[(*(*vm).sprite).textureId as usize];
                dx::dev().SetTexture(0, self.currentTexture);
            }
            if self.currentVertexShader as i32 != AnmVertexShader_RenderVertexInfo {
                if g_Supervisor.IsVertexBufferDisabled() == 0 {
                    dx::dev().SetVertexShader(D3DFVF_TEX1 | D3DFVF_XYZ);
                    dx::dev().SetStreamSource(
                        0,
                        self.vertexBuffer,
                        core::mem::size_of::<RenderVertexInfo>() as u32,
                    );
                } else {
                    dx::dev().SetVertexShader(D3DFVF_TEX1 | D3DFVF_DIFFUSE | D3DFVF_XYZ);
                }
                self.currentVertexShader = AnmVertexShader_RenderVertexInfo as u8;
            }
        }
        self.SetRenderStateForVm(vm);
        if g_Supervisor.IsVertexBufferDisabled() == 0 {
            dx::dev().DrawPrimitive(D3DPT_TRIANGLESTRIP, 0, 2);
        } else {
            dx::dev().DrawPrimitiveUP(
                D3DPT_TRIANGLESTRIP,
                2,
                g_PrimitivesToDrawUnknown.as_ptr() as *const c_void,
                core::mem::size_of::<VertexTex1DiffuseXyz>() as u32,
            );
        }
        ZUN_SUCCESS
    }

    /// Interrupt handling shared by `RunAnm` (`run_interrupt:` label).
    /// `None` means "the original jumped to `break_parser`".
    unsafe fn run_interrupt(&mut self, vm: *mut AnmVm) -> Option<*mut AnmRawInstr> {
        let mut curInstr: *mut AnmRawInstr = (*vm).script;
        let mut nextInstr: *mut AnmRawInstr = core::ptr::null_mut();
        while ((*curInstr).opcode != ANM_OPCODE_INTERRUPT_LABEL
            || (*vm).pendingInterrupt as i32 != instr_i32(curInstr, 0))
            && (*curInstr).opcode != ANM_OPCODE_ANM_DELETE
            && (*curInstr).opcode != ANM_OPCODE_ANM_STATIC
        {
            if (*curInstr).opcode == ANM_OPCODE_INTERRUPT_LABEL && instr_i32(curInstr, 0) == -1 {
                nextInstr = curInstr;
            }
            curInstr = instr_next(curInstr);
        }

        (*vm).pendingInterrupt = 0;
        (*vm).flags.isStopped = 0;
        if (*curInstr).opcode != ANM_OPCODE_INTERRUPT_LABEL {
            if nextInstr.is_null() {
                (*vm).scriptTime.Decrement(1);
                return None;
            }
            curInstr = nextInstr;
        }

        curInstr = instr_next(curInstr);
        (*vm).currentInstruction = curInstr;
        (*vm).scriptTime.SetCurrent((*curInstr).time as i32);
        (*vm).flags.isVisible = 1;
        Some(curInstr)
    }

    /// `AnmManager::RunAnm`.
    pub unsafe fn RunAnm(&mut self, vm: *mut AnmVm) -> i32 {
        if (*vm).currentInstruction.is_null() {
            return SCRIPT_STOPPED;
        }

        let mut curInstr: *mut AnmRawInstr;

        'run: {
            if (*vm).pendingInterrupt != 0 {
                match self.run_interrupt(vm) {
                    Some(c) => curInstr = c,
                    None => break 'run,
                }
            } else {
                curInstr = (*vm).currentInstruction;
            }

            'parse: while ((*curInstr).time as i32) <= (*vm).scriptTime.current {
                match (*curInstr).opcode {
                    ANM_OPCODE_ANM_DELETE => {
                        (*vm).flags.isVisible = 0;
                        (*vm).currentInstruction = core::ptr::null_mut();
                        return SCRIPT_STOPPED;
                    }
                    ANM_OPCODE_ANM_STATIC => {
                        (*vm).currentInstruction = core::ptr::null_mut();
                        return SCRIPT_STOPPED;
                    }

                    ANM_OPCODE_SET_SPRITE => {
                        (*vm).flags.isVisible = 1;
                        self.SetSprite(
                            vm,
                            instr_i32(curInstr, 0)
                                + self.idOffsetsByScript[(*vm).scriptId as usize],
                        );
                        (*vm).timeOfLastSpriteSet = (*vm).scriptTime.current;
                    }
                    ANM_OPCODE_SPRITE_SET_RAND => {
                        (*vm).flags.isVisible = 1;
                        let args = AnmRawInstr_args(curInstr) as *const u32;
                        let base = core::ptr::read_unaligned(args);
                        let range = core::ptr::read_unaligned(args.add(1));
                        self.SetSprite(
                            vm,
                            (base.wrapping_add(g_Rng.GetRandomU16InRange(range as u16) as u32)
                                .wrapping_add(self.idOffsetsByScript[(*vm).scriptId as usize] as u32))
                                as i32,
                        );
                        (*vm).timeOfLastSpriteSet = (*vm).scriptTime.current;
                    }
                    ANM_OPCODE_SCALE => {
                        (*vm).scaleX = instr_f32(curInstr, 0);
                        (*vm).scaleY = instr_f32(curInstr, 1);
                    }
                    ANM_OPCODE_ALPHA => {
                        set_alpha(&mut (*vm).color, (instr_i32(curInstr, 0) & 0xff) as u8);
                    }
                    ANM_OPCODE_COLOR => {
                        (*vm).color = COLOR_COMBINE_ALPHA(instr_i32(curInstr, 0) as u32, (*vm).color);
                    }
                    ANM_OPCODE_JUMP => {
                        (*vm).currentInstruction = ((*vm).script as *mut u8)
                            .add(instr_i32(curInstr, 0) as usize)
                            as *mut AnmRawInstr;
                        (*vm).scriptTime.SetCurrent((*(*vm).currentInstruction).time as i32);
                        continue 'parse;
                    }
                    ANM_OPCODE_SCALE_FLIP_X => {
                        (*vm).flags.flip ^= AnmVmMirror_X;
                        (*vm).scaleX *= -1.0;
                    }
                    ANM_OPCODE_POSITION_MODE => {
                        (*vm).flags.positionMode = instr_i32(curInstr, 0) as u32;
                    }
                    ANM_OPCODE_SCALE_FLIP_Y => {
                        (*vm).flags.flip ^= AnmVmMirror_Y;
                        (*vm).scaleY *= -1.0;
                    }
                    ANM_OPCODE_ROTATION => {
                        (*vm).rotation.x = instr_f32(curInstr, 0);
                        (*vm).rotation.y = instr_f32(curInstr, 1);
                        (*vm).rotation.z = instr_f32(curInstr, 2);
                    }
                    ANM_OPCODE_ROTATION_SPEED => {
                        (*vm).angleVel.x = instr_f32(curInstr, 0);
                        (*vm).angleVel.y = instr_f32(curInstr, 1);
                        (*vm).angleVel.z = instr_f32(curInstr, 2);
                    }
                    ANM_OPCODE_SCALE_SPEED => {
                        (*vm).scaleInterpFinalX = instr_f32(curInstr, 0);
                        (*vm).scaleInterpFinalY = instr_f32(curInstr, 1);
                        (*vm).scaleInterpDuration = 0;
                    }
                    ANM_OPCODE_SCALE_INTERP_LINEAR => {
                        (*vm).scaleInterpFinalX = instr_f32(curInstr, 0);
                        (*vm).scaleInterpFinalY = instr_f32(curInstr, 1);
                        (*vm).scaleInterpDuration = core::ptr::read_unaligned(
                            AnmRawInstr_args(curInstr).add(8) as *const u16,
                        ) as i16;
                        (*vm).scaleInterpTime.SetCurrent(0);
                        (*vm).scaleInterpInitialX = (*vm).scaleX;
                        (*vm).scaleInterpInitialY = (*vm).scaleY;
                    }
                    ANM_OPCODE_ALPHA_INTERP_LINEAR => {
                        let alphaInterpVals = AnmRawInstr_args(curInstr) as *const u32;
                        let alpha = core::ptr::read_unaligned(alphaInterpVals);
                        let duration = core::ptr::read_unaligned(alphaInterpVals.add(1));
                        (*vm).colorInterpInitial = (*vm).color;
                        (*vm).colorInterpFinal = COLOR_SET_ALPHA2((*vm).color, alpha & 0xff);
                        (*vm).colorInterpDuration = duration as i16;
                        (*vm).colorInterpTime.SetCurrent(0);
                    }
                    ANM_OPCODE_BLEND_MODE_ADDITIVE => {
                        (*vm).flags.blendMode = AnmBlendMode_Additive as u32;
                    }
                    ANM_OPCODE_BLEND_MODE_NORMAL => {
                        (*vm).flags.blendMode = AnmBlendMode_Normal as u32;
                    }
                    ANM_OPCODE_MOVE_POSITION => {
                        let p = D3DXVECTOR3::new(
                            instr_f32(curInstr, 0),
                            instr_f32(curInstr, 1),
                            instr_f32(curInstr, 2),
                        );
                        if (*vm).flags.positionMode == AnmPositionMode_UsePosition as u32 {
                            (*vm).pos = p;
                        } else {
                            (*vm).offset = p;
                        }
                    }
                    ANM_OPCODE_MOVE_POSITION_INTERP_DECELERATE_FAST
                    | ANM_OPCODE_MOVE_POSITION_INTERP_DECELERATE_SLOW
                    | ANM_OPCODE_MOVE_POSITION_INTERP_LINEAR => {
                        (*vm).flags.moveInterpMode = match (*curInstr).opcode {
                            ANM_OPCODE_MOVE_POSITION_INTERP_DECELERATE_FAST => {
                                AnmVmInterp_DecelerateFast
                            }
                            ANM_OPCODE_MOVE_POSITION_INTERP_DECELERATE_SLOW => {
                                AnmVmInterp_DecelerateSlow
                            }
                            _ => AnmVmInterp_Linear,
                        };
                        if (*vm).flags.positionMode == AnmPositionMode_UsePosition as u32 {
                            (*vm).posInterpInitial = (*vm).pos;
                        } else {
                            (*vm).posInterpInitial = (*vm).offset;
                        }
                        (*vm).posInterpFinal = D3DXVECTOR3::new(
                            instr_f32(curInstr, 0),
                            instr_f32(curInstr, 1),
                            instr_f32(curInstr, 2),
                        );
                        (*vm).posInterpDuration = instr_i32(curInstr, 3) as i16;
                        (*vm).posInterpTime.SetCurrent(0);
                    }
                    ANM_OPCODE_ANM_HALT_INVISIBLE | ANM_OPCODE_ANM_HALT => {
                        if (*curInstr).opcode == ANM_OPCODE_ANM_HALT_INVISIBLE {
                            (*vm).flags.isVisible = 0;
                        }
                        if (*vm).pendingInterrupt == 0 {
                            (*vm).flags.isStopped = 1;
                            (*vm).scriptTime.Decrement(1);
                            break 'run;
                        }
                        match self.run_interrupt(vm) {
                            Some(c) => {
                                curInstr = c;
                                continue 'parse;
                            }
                            None => break 'run,
                        }
                    }
                    ANM_OPCODE_ANM_FLAG_VISIBLE => {
                        (*vm).flags.isVisible = instr_i32(curInstr, 0) as u32;
                    }
                    ANM_OPCODE_ANCHOR_TOP_LEFT => {
                        (*vm).flags.anchor = AnmVmAnchor_TopLeft;
                    }
                    ANM_OPCODE_SET_AUTO_ROTATE => {
                        (*vm).autoRotate = instr_i32(curInstr, 0) as i16;
                    }
                    ANM_OPCODE_SCROLL_SET_X => {
                        (*vm).uvScroll.x += instr_f32(curInstr, 0);
                        if (*vm).uvScroll.x >= 1.0 {
                            (*vm).uvScroll.x -= 1.0;
                        } else if (*vm).uvScroll.x < 0.0 {
                            (*vm).uvScroll.x += 1.0;
                        }
                    }
                    ANM_OPCODE_SCROLL_SET_Y => {
                        (*vm).uvScroll.y += instr_f32(curInstr, 0);
                        if (*vm).uvScroll.y >= 1.0 {
                            (*vm).uvScroll.y -= 1.0;
                        } else if (*vm).uvScroll.y < 0.0 {
                            (*vm).uvScroll.y += 1.0;
                        }
                    }
                    ANM_OPCODE_FLAG_DISABLE_Z_WRITE => {
                        (*vm).flags.zWriteDisable = instr_i32(curInstr, 0) as u32;
                    }
                    ANM_OPCODE_NOP | ANM_OPCODE_INTERRUPT_LABEL => {}
                    _ => {}
                }
                (*vm).currentInstruction = instr_next(curInstr);
                curInstr = (*vm).currentInstruction;
            }
        } // 'run

        // break_parser:
        if (*vm).angleVel.x != 0.0 {
            (*vm).rotation.x = ReduceAngleAdd(
                (*vm).rotation.x,
                g_Supervisor.gameSpeed * (*vm).angleVel.x,
            );
        }
        if (*vm).angleVel.y != 0.0 {
            (*vm).rotation.y = ReduceAngleAdd(
                (*vm).rotation.y,
                g_Supervisor.gameSpeed * (*vm).angleVel.y,
            );
        }
        if (*vm).angleVel.z != 0.0 {
            (*vm).rotation.z = ReduceAngleAdd(
                (*vm).rotation.z,
                g_Supervisor.gameSpeed * (*vm).angleVel.z,
            );
        }
        if (*vm).scaleInterpDuration > 0 {
            (*vm).scaleInterpTime.Tick();
            if (*vm).scaleInterpTime.current >= (*vm).scaleInterpDuration as i32 {
                (*vm).scaleY = (*vm).scaleInterpFinalY;
                (*vm).scaleX = (*vm).scaleInterpFinalX;
                (*vm).scaleInterpDuration = 0;
                (*vm).scaleInterpFinalY = 0.0;
                (*vm).scaleInterpFinalX = 0.0;
            } else {
                let ratio =
                    (*vm).scaleInterpTime.current as f32 / (*vm).scaleInterpDuration as f32;
                (*vm).scaleX = ZUN_LERP((*vm).scaleInterpInitialX, (*vm).scaleInterpFinalX, ratio);
                (*vm).scaleY = ZUN_LERP((*vm).scaleInterpInitialY, (*vm).scaleInterpFinalY, ratio);
            }
            if (*vm).flags.flip & AnmVmMirror_X != 0 {
                (*vm).scaleX *= -1.0;
            }
            if (*vm).flags.flip & AnmVmMirror_Y != 0 {
                (*vm).scaleY *= -1.0;
            }
        } else {
            (*vm).scaleY = g_Supervisor.gameSpeed * (*vm).scaleInterpFinalY + (*vm).scaleY;
            (*vm).scaleX = g_Supervisor.gameSpeed * (*vm).scaleInterpFinalX + (*vm).scaleX;
        }

        if (*vm).colorInterpDuration > 0 {
            (*vm).colorInterpTime.Tick();
            let mut colors: [D3DCOLOR; 2] = [(*vm).colorInterpInitial, (*vm).colorInterpFinal];
            let mut interpRatio =
                (*vm).colorInterpTime.current as f32 / (*vm).colorInterpDuration as f32;
            if interpRatio >= 1.0 {
                interpRatio = 1.0;
            }
            for i in 0..4usize {
                let mut colorInterp = ZUN_LERP(
                    COLOR_CHANNEL(colors[0], i) as f32,
                    COLOR_CHANNEL(colors[1], i) as f32,
                    interpRatio,
                ) as i32;
                if colorInterp < 0 {
                    colorInterp = 0;
                }
                set_color_channel(
                    &mut colors[0],
                    i,
                    if colorInterp >= 256 { 255 } else { colorInterp as u8 },
                );
            }
            (*vm).color = colors[0];
            if (*vm).colorInterpTime.current >= (*vm).colorInterpDuration as i32 {
                (*vm).colorInterpDuration = 0;
            }
        }

        if (*vm).posInterpDuration != 0 {
            let mut interpVal =
                (*vm).posInterpTime.current as f32 / (*vm).posInterpDuration as f32;
            if interpVal >= 1.0 {
                interpVal = 1.0;
            }
            match (*vm).flags.moveInterpMode {
                x if x == AnmVmInterp_DecelerateSlow => {
                    interpVal = 1.0 - interpVal;
                    interpVal *= interpVal;
                    interpVal = 1.0 - interpVal;
                }
                x if x == AnmVmInterp_DecelerateFast => {
                    interpVal = 1.0 - interpVal;
                    interpVal = interpVal * interpVal * interpVal * interpVal;
                    interpVal = 1.0 - interpVal;
                }
                _ => {}
            }
            if (*vm).flags.positionMode == AnmPositionMode_UsePosition as u32 {
                (*vm).pos.x = interpVal * (*vm).posInterpFinal.x
                    + (1.0 - interpVal) * (*vm).posInterpInitial.x;
                (*vm).pos.y = interpVal * (*vm).posInterpFinal.y
                    + (1.0 - interpVal) * (*vm).posInterpInitial.y;
                (*vm).pos.z = interpVal * (*vm).posInterpFinal.z
                    + (1.0 - interpVal) * (*vm).posInterpInitial.z;
            } else {
                (*vm).offset.x = interpVal * (*vm).posInterpFinal.x
                    + (1.0 - interpVal) * (*vm).posInterpInitial.x;
                (*vm).offset.y = interpVal * (*vm).posInterpFinal.y
                    + (1.0 - interpVal) * (*vm).posInterpInitial.y;
                (*vm).offset.z = interpVal * (*vm).posInterpFinal.z
                    + (1.0 - interpVal) * (*vm).posInterpInitial.z;
            }

            if (*vm).posInterpTime.current >= (*vm).posInterpDuration as i32 {
                (*vm).posInterpDuration = 0;
            }
            (*vm).posInterpTime.Tick();
        }

        (*vm).scriptTime.Tick();
        SCRIPT_RUNNING
    }

    /// `AnmManager::DrawTextToTexture`.
    pub unsafe fn DrawTextToTexture(
        &mut self,
        textureId: u32,
        xPos: i32,
        yPos: i32,
        spriteWidth: i32,
        spriteHeight: i32,
        mut fontWidth: i32,
        mut fontHeight: i32,
        textColor: D3DCOLOR,
        shadowColor: D3DCOLOR,
        strToPrint: &str,
    ) {
        if fontWidth <= 0 {
            fontWidth = DEFAULT_ANM_FONT_SIZE;
        }
        if fontHeight <= 0 {
            fontHeight = DEFAULT_ANM_FONT_SIZE;
        }
        crate::TextHelper::TextHelper_RenderTextToTexture(
            xPos,
            yPos,
            spriteWidth,
            spriteHeight,
            fontWidth,
            fontHeight,
            textColor,
            shadowColor,
            strToPrint,
            self.textures[textureId as usize],
        );
    }

    /// `AnmManager::DrawTextToTextureLeft` (variadic in C++; formatted by caller).
    pub unsafe fn DrawTextToTextureLeft(
        &mut self,
        vm: *mut AnmVm,
        textColor: D3DCOLOR,
        shadowColor: D3DCOLOR,
        text: &str,
    ) {
        let fontWidth = (*vm).fontWidth as i32;
        self.DrawTextToTexture(
            (*(*vm).sprite).textureId as u32,
            (*(*vm).sprite).bounds.left as i32,
            (*(*vm).sprite).bounds.top as i32,
            (*(*vm).sprite).textureWidth as i32,
            (*(*vm).sprite).textureHeight as i32,
            fontWidth,
            (*vm).fontHeight as i32,
            textColor,
            shadowColor,
            text,
        );
        (*vm).flags.isVisible = 1;
    }

    /// `AnmManager::DrawTextToTextureRight` (variadic in C++; formatted by caller).
    pub unsafe fn DrawTextToTextureRight(
        &mut self,
        vm: *mut AnmVm,
        textColor: D3DCOLOR,
        shadowColor: D3DCOLOR,
        text: &str,
    ) {
        let fontWidth = if (*vm).fontWidth <= 0 {
            DEFAULT_ANM_FONT_SIZE
        } else {
            (*vm).fontWidth as i32
        };
        self.DrawTextToTexture(
            (*(*vm).sprite).textureId as u32,
            (*(*vm).sprite).bounds.left as i32,
            (*(*vm).sprite).bounds.top as i32,
            (*(*vm).sprite).textureWidth as i32,
            (*(*vm).sprite).textureHeight as i32,
            fontWidth,
            (*vm).fontHeight as i32,
            textColor,
            shadowColor,
            " ",
        );
        let textSize = crate::sjis::text_units(text) as f32 * (fontWidth + 1) as f32;
        let secondPartStartX = (*(*vm).sprite).bounds.left
            + (*(*vm).sprite).textureWidth
            - textSize / 2.0;
        self.DrawTextToTexture(
            (*(*vm).sprite).textureId as u32,
            secondPartStartX as i32,
            (*(*vm).sprite).bounds.top as i32,
            (*(*vm).sprite).textureWidth as i32,
            (*(*vm).sprite).textureHeight as i32,
            fontWidth,
            (*vm).fontHeight as i32,
            textColor,
            shadowColor,
            text,
        );
        (*vm).flags.isVisible = 1;
    }

    /// `AnmManager::DrawTextToTextureCenter` (variadic in C++; formatted by caller).
    pub unsafe fn DrawTextToTextureCenter(
        &mut self,
        vm: *mut AnmVm,
        textColor: D3DCOLOR,
        shadowColor: D3DCOLOR,
        text: &str,
    ) {
        let fontWidth = if (*vm).fontWidth <= 0 {
            DEFAULT_ANM_FONT_SIZE
        } else {
            (*vm).fontWidth as i32
        };
        self.DrawTextToTexture(
            (*(*vm).sprite).textureId as u32,
            (*(*vm).sprite).bounds.left as i32,
            (*(*vm).sprite).bounds.top as i32,
            (*(*vm).sprite).textureWidth as i32,
            (*(*vm).sprite).textureHeight as i32,
            fontWidth,
            (*vm).fontHeight as i32,
            textColor,
            shadowColor,
            " ",
        );
        let textSize = crate::sjis::text_units(text) as f32 * (fontWidth + 1) as f32;
        let secondPartStartX = (*(*vm).sprite).bounds.left + (*(*vm).sprite).textureWidth / 2.0
            - textSize / 4.0;
        self.DrawTextToTexture(
            (*(*vm).sprite).textureId as u32,
            secondPartStartX as i32,
            (*(*vm).sprite).bounds.top as i32,
            (*(*vm).sprite).textureWidth as i32,
            (*(*vm).sprite).textureHeight as i32,
            fontWidth,
            (*vm).fontHeight as i32,
            textColor,
            shadowColor,
            text,
        );
        (*vm).flags.isVisible = 1;
    }

    /// `AnmManager::LoadSurface`.
    pub unsafe fn LoadSurface(&mut self, surfaceIdx: i32, path: &str) -> ZunResult {
        if self.currentSurfaces[surfaceIdx as usize] != 0 {
            self.UnloadSurface(surfaceIdx);
        }
        let data = FileSystem::OpenPath(path, FALSE);
        if data.is_null() {
            g_GameErrorContext.Fatal(&crate::th_fmt!(TH_ERR_CANNOT_BE_LOADED, path));
            return ZUN_ERROR;
        }

        let format = g_Supervisor.presentParameters.BackBufferFormat;
        let mut surface: LPDIRECT3DSURFACE8 = 0;
        if dx::dev().CreateImageSurface(640, 1024, format, &mut surface) != D3D_OK {
            ZUN_FREE(data);
            return ZUN_ERROR;
        }

        let info = &mut self.surfaceInfo[surfaceIdx as usize];
        if dx::surface_load_image(surface, data, g_ReadFileSize as usize, info) != D3D_OK {
            dx::release_resource(surface);
            ZUN_FREE(data);
            return ZUN_ERROR;
        }
        if dx::dev()
            .CreateRenderTarget(
                info.Width,
                info.Height,
                format,
                D3DMULTISAMPLE_NONE,
                TRUE,
                &mut self.currentSurfaces[surfaceIdx as usize],
            )
            != D3D_OK
            && dx::dev()
                .CreateImageSurface(
                    info.Width,
                    info.Height,
                    format,
                    &mut self.currentSurfaces[surfaceIdx as usize],
                )
                != D3D_OK
        {
            dx::release_resource(surface);
            ZUN_FREE(data);
            return ZUN_ERROR;
        }
        if dx::dev()
            .CreateImageSurface(
                info.Width,
                info.Height,
                format,
                &mut self.surfaces[surfaceIdx as usize],
            )
            != D3D_OK
        {
            dx::release_resource(surface);
            ZUN_FREE(data);
            return ZUN_ERROR;
        }

        if dx::surface_blit(
            self.currentSurfaces[surfaceIdx as usize],
            0,
            0,
            surface,
            0,
            0,
            info.Width as i32,
            info.Height as i32,
        ) != D3D_OK
        {
            dx::release_resource(surface);
            ZUN_FREE(data);
            return ZUN_ERROR;
        }
        if dx::surface_blit(
            self.surfaces[surfaceIdx as usize],
            0,
            0,
            surface,
            0,
            0,
            info.Width as i32,
            info.Height as i32,
        ) != D3D_OK
        {
            dx::release_resource(surface);
            ZUN_FREE(data);
            return ZUN_ERROR;
        }

        dx::release_resource(surface);
        ZUN_FREE(data);
        ZUN_SUCCESS
    }

    /// `AnmManager::UnloadSurface`.
    pub unsafe fn UnloadSurface(&mut self, surfaceIdx: i32) {
        let idx = surfaceIdx as usize;
        if self.currentSurfaces[idx] != 0 {
            dx::release_resource(self.currentSurfaces[idx]);
            self.currentSurfaces[idx] = 0;
        }
        if self.surfaces[idx] != 0 {
            dx::release_resource(self.surfaces[idx]);
            self.surfaces[idx] = 0;
        }
    }

    /// `AnmManager::CopySurfaceToBackBuffer` (5-argument overload).
    pub unsafe fn CopySurfaceToBackBuffer(
        &mut self,
        surfaceIdx: i32,
        srcX: i32,
        srcY: i32,
        dstX: i32,
        dstY: i32,
    ) {
        let idx = surfaceIdx as usize;
        if self.surfaces[idx] == 0 {
            return;
        }
        self.ensureCurrentSurface(idx);
        if self.currentSurfaces[idx] == 0 {
            return;
        }
        let info = self.surfaceInfo[idx];
        dx::surface_blit(
            0,
            dstX,
            dstY,
            self.currentSurfaces[idx],
            srcX,
            srcY,
            info.Width as i32 - srcX,
            info.Height as i32 - srcY,
        );
    }

    /// `AnmManager::CopySurfaceToBackBuffer` (7-argument overload; Rust has no
    /// overloading, so the rectangle variant gets a distinct name).
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn CopySurfaceToBackBufferRect(
        &mut self,
        surfaceIdx: i32,
        dstX: i32,
        dstY: i32,
        srcX: i32,
        srcY: i32,
        width: i32,
        height: i32,
    ) {
        let idx = surfaceIdx as usize;
        if self.surfaces[idx] == 0 {
            return;
        }
        self.ensureCurrentSurface(idx);
        if self.currentSurfaces[idx] == 0 {
            return;
        }
        dx::surface_blit(0, dstX, dstY, self.currentSurfaces[idx], srcX, srcY, width, height);
    }

    /// Shared part of both `CopySurfaceToBackBuffer` overloads: lazily create
    /// the render-target copy of `surfaces[surfaceIdx]`.
    unsafe fn ensureCurrentSurface(&mut self, idx: usize) {
        if self.currentSurfaces[idx] != 0 {
            return;
        }
        let format = g_Supervisor.presentParameters.BackBufferFormat;
        let info = self.surfaceInfo[idx];
        if dx::dev()
            .CreateRenderTarget(
                info.Width,
                info.Height,
                format,
                D3DMULTISAMPLE_NONE,
                TRUE,
                &mut self.currentSurfaces[idx],
            )
            != D3D_OK
            && dx::dev()
                .CreateImageSurface(
                    info.Width,
                    info.Height,
                    format,
                    &mut self.currentSurfaces[idx],
                )
                != D3D_OK
        {
            return;
        }
        dx::surface_blit(
            self.currentSurfaces[idx],
            0,
            0,
            self.surfaces[idx],
            0,
            0,
            info.Width as i32,
            info.Height as i32,
        );
    }

    /// `AnmManager::CopyBackBufferToTexture`.
    pub unsafe fn CopyBackBufferToTexture(
        &mut self,
        textureId: i32,
        srcX: i32,
        srcY: i32,
        width: i32,
        height: i32,
    ) {
        if self.textures[textureId as usize] == 0 {
            return;
        }
        dx::backbuffer_to_texture(self.textures[textureId as usize], srcX, srcY, width, height);
    }
}

impl Default for AnmManager {
    fn default() -> Self {
        Self::new()
    }
}
