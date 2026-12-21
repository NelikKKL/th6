//! Port of the Direct3D 8 / D3DX8 subset used by th06, targeting the web host.
//!
//! The real rendering happens in `web/js/gfx.js` (WebGL2). This file provides:
//!   * the D3D8 types and constants used by the game code (same names as the SDK),
//!   * `D3DXMATRIX` / `D3DXVECTOR3` / `D3DXQUATERNION` with the D3DX row-vector math,
//!   * a zero-sized `D3DDevice8` whose methods forward to the JS host,
//!   * a few Rust-friendly wrappers for the D3DX texture / surface helpers.
//!
//! Resource handles (textures, surfaces, vertex buffers) are `u32`; `0` means `NULL`.
//!
//! Conventions for ported code:
//!   * call device methods through `dx::dev()` (e.g. `dx::dev().SetRenderState(...)`),
//!   * use `dx::device()` where a raw `LPDIRECT3DDEVICE8` pointer is needed,
//!   * release resources with `dx::release_resource(id)` or the `SAFE_RELEASE_*` helpers.

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code)]

use crate::host;
use crate::decomp::{HRESULT, D3D_OK, D3DERR};

// ---------------------------------------------------------------------------
// Basic D3D8 typedefs
// ---------------------------------------------------------------------------

pub type D3DCOLOR = u32;
pub type D3DFORMAT = u32;
pub type D3DRENDERSTATETYPE = u32;
pub type D3DTEXTURESTAGESTATETYPE = u32;
pub type D3DTRANSFORMSTATETYPE = u32;
pub type D3DPRIMITIVETYPE = u32;
pub type D3DBLEND = u32;
pub type D3DCMPFUNC = u32;
pub type D3DCLEARFLAGS = u32;
pub type D3DFVF = u32;
pub type D3DPOOL = u32;
pub type D3DMULTISAMPLE_TYPE = u32;
pub type DWORD = u32;
pub type RECT = [i32; 4];
pub type POINT = [i32; 2];

pub type LPDIRECT3DTEXTURE8 = u32;
pub type LPDIRECT3DSURFACE8 = u32;
pub type LPDIRECT3DVERTEXBUFFER8 = u32;
pub type LPDIRECT3DDEVICE8 = *mut D3DDevice8;
pub type LPDIRECT3D8 = *mut D3D8;
pub type LPDIRECT3DSWAPCHAIN8 = *mut u32;

pub const D3D_SDK_VERSION: u32 = 220;
pub const D3DADAPTER_DEFAULT: u32 = 0;

// ---------------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------------

pub const D3DFMT_UNKNOWN: D3DFORMAT = 0;
pub const D3DFMT_R8G8B8: D3DFORMAT = 20;
pub const D3DFMT_A8R8G8B8: D3DFORMAT = 21;
pub const D3DFMT_X8R8G8B8: D3DFORMAT = 22;
pub const D3DFMT_R5G6B5: D3DFORMAT = 23;
pub const D3DFMT_X1R5G5B5: D3DFORMAT = 24;
pub const D3DFMT_A1R5G5B5: D3DFORMAT = 25;
pub const D3DFMT_A4R4G4B4: D3DFORMAT = 26;
pub const D3DFMT_A8: D3DFORMAT = 28;
pub const D3DFMT_A8P8: D3DFORMAT = 40;
pub const D3DFMT_P8: D3DFORMAT = 41;
pub const D3DFMT_L8: D3DFORMAT = 50;
pub const D3DFMT_A8L8: D3DFORMAT = 51;
pub const D3DFMT_V8U8: D3DFORMAT = 60;
pub const D3DFMT_D16: D3DFORMAT = 80;
pub const D3DFMT_D24S8: D3DFORMAT = 75;
pub const D3DFMT_D32: D3DFORMAT = 71;
pub const D3DFMT_D24X8: D3DFORMAT = 77;
pub const D3DFMT_D24X4S4: D3DFORMAT = 79;

// ---------------------------------------------------------------------------
// Flexible vertex format flags
// ---------------------------------------------------------------------------

pub const D3DFVF_XYZ: D3DFVF = 0x002;
pub const D3DFVF_XYZRHW: D3DFVF = 0x004;
pub const D3DFVF_NORMAL: D3DFVF = 0x010;
pub const D3DFVF_DIFFUSE: D3DFVF = 0x040;
pub const D3DFVF_SPECULAR: D3DFVF = 0x080;
pub const D3DFVF_TEX0: D3DFVF = 0x000;
pub const D3DFVF_TEX1: D3DFVF = 0x100;
pub const D3DFVF_TEXCOORDSIZE2: D3DFVF = 0x0000;

// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------

pub const D3DPT_POINTLIST: D3DPRIMITIVETYPE = 1;
pub const D3DPT_LINELIST: D3DPRIMITIVETYPE = 2;
pub const D3DPT_LINESTRIP: D3DPRIMITIVETYPE = 3;
pub const D3DPT_TRIANGLELIST: D3DPRIMITIVETYPE = 4;
pub const D3DPT_TRIANGLESTRIP: D3DPRIMITIVETYPE = 5;
pub const D3DPT_TRIANGLEFAN: D3DPRIMITIVETYPE = 6;

// ---------------------------------------------------------------------------
// Render states
// ---------------------------------------------------------------------------

pub const D3DRS_ZENABLE: D3DRENDERSTATETYPE = 7;
pub const D3DRS_FILLMODE: D3DRENDERSTATETYPE = 8;
pub const D3DRS_SHADEMODE: D3DRENDERSTATETYPE = 9;
pub const D3DRS_ZWRITEENABLE: D3DRENDERSTATETYPE = 14;
pub const D3DRS_ALPHATESTENABLE: D3DRENDERSTATETYPE = 15;
pub const D3DRS_SRCBLEND: D3DRENDERSTATETYPE = 19;
pub const D3DRS_DESTBLEND: D3DRENDERSTATETYPE = 20;
pub const D3DRS_CULLMODE: D3DRENDERSTATETYPE = 22;
pub const D3DRS_ZFUNC: D3DRENDERSTATETYPE = 23;
pub const D3DRS_ALPHAREF: D3DRENDERSTATETYPE = 24;
pub const D3DRS_ALPHAFUNC: D3DRENDERSTATETYPE = 25;
pub const D3DRS_DITHERENABLE: D3DRENDERSTATETYPE = 26;
pub const D3DRS_ALPHABLENDENABLE: D3DRENDERSTATETYPE = 27;
pub const D3DRS_FOGENABLE: D3DRENDERSTATETYPE = 28;
pub const D3DRS_SPECULARENABLE: D3DRENDERSTATETYPE = 29;
pub const D3DRS_FOGCOLOR: D3DRENDERSTATETYPE = 34;
pub const D3DRS_FOGTABLEMODE: D3DRENDERSTATETYPE = 35;
pub const D3DRS_FOGSTART: D3DRENDERSTATETYPE = 36;
pub const D3DRS_FOGEND: D3DRENDERSTATETYPE = 37;
pub const D3DRS_FOGDENSITY: D3DRENDERSTATETYPE = 38;
pub const D3DRS_TEXTUREFACTOR: D3DRENDERSTATETYPE = 60;
pub const D3DRS_CLIPPING: D3DRENDERSTATETYPE = 136;
pub const D3DRS_LIGHTING: D3DRENDERSTATETYPE = 137;
pub const D3DRS_FOGVERTEXMODE: D3DRENDERSTATETYPE = 140;

// ---------------------------------------------------------------------------
// Texture stage states
// ---------------------------------------------------------------------------

pub const D3DTSS_COLOROP: D3DTEXTURESTAGESTATETYPE = 1;
pub const D3DTSS_COLORARG1: D3DTEXTURESTAGESTATETYPE = 2;
pub const D3DTSS_COLORARG2: D3DTEXTURESTAGESTATETYPE = 3;
pub const D3DTSS_ALPHAOP: D3DTEXTURESTAGESTATETYPE = 4;
pub const D3DTSS_ALPHAARG1: D3DTEXTURESTAGESTATETYPE = 5;
pub const D3DTSS_ALPHAARG2: D3DTEXTURESTAGESTATETYPE = 6;
pub const D3DTSS_ADDRESSU: D3DTEXTURESTAGESTATETYPE = 13;
pub const D3DTSS_ADDRESSV: D3DTEXTURESTAGESTATETYPE = 14;
pub const D3DTSS_ADDRESSW: D3DTEXTURESTAGESTATETYPE = 15;
pub const D3DTSS_MAGFILTER: D3DTEXTURESTAGESTATETYPE = 17;
pub const D3DTSS_MINFILTER: D3DTEXTURESTAGESTATETYPE = 18;
pub const D3DTSS_MIPFILTER: D3DTEXTURESTAGESTATETYPE = 19;
pub const D3DTSS_TEXTURETRANSFORMFLAGS: D3DTEXTURESTAGESTATETYPE = 24;
pub const D3DTSS_COLORARG0: D3DTEXTURESTAGESTATETYPE = 25;
pub const D3DTSS_ALPHAARG0: D3DTEXTURESTAGESTATETYPE = 26;
pub const D3DTSS_RESULTARG: D3DTEXTURESTAGESTATETYPE = 27;

// Texture operations
pub const D3DTOP_DISABLE: DWORD = 1;
pub const D3DTOP_SELECTARG1: DWORD = 2;
pub const D3DTOP_SELECTARG2: DWORD = 3;
pub const D3DTOP_MODULATE: DWORD = 4;
pub const D3DTOP_MODULATE2X: DWORD = 5;
pub const D3DTOP_MODULATE4X: DWORD = 6;
pub const D3DTOP_ADD: DWORD = 7;
pub const D3DTOP_ADDSIGNED: DWORD = 8;
pub const D3DTOP_ADDSIGNED2X: DWORD = 9;
pub const D3DTOP_SUBTRACT: DWORD = 10;
pub const D3DTOP_ADDSMOOTH: DWORD = 11;
pub const D3DTOP_BLENDDIFFUSEALPHA: DWORD = 12;
pub const D3DTOP_BLENDTEXTUREALPHA: DWORD = 13;
pub const D3DTOP_BLENDFACTORALPHA: DWORD = 14;
pub const D3DTOP_BLENDTEXTUREALPHAPM: DWORD = 15;
pub const D3DTOP_BLENDCURRENTALPHA: DWORD = 16;
pub const D3DTOP_PREMODULATE: DWORD = 17;
pub const D3DTOP_MODULATEALPHA_ADDCOLOR: DWORD = 18;
pub const D3DTOP_MODULATECOLOR_ADDALPHA: DWORD = 19;
pub const D3DTOP_MODULATEINVALPHA_ADDCOLOR: DWORD = 20;
pub const D3DTOP_MODULATEINVCOLOR_ADDALPHA: DWORD = 21;
pub const D3DTOP_BUMPENVMAP: DWORD = 22;
pub const D3DTOP_BUMPENVMAPLUMINANCE: DWORD = 23;
pub const D3DTOP_DOTPRODUCT3: DWORD = 24;
pub const D3DTOP_MULTIPLYADD: DWORD = 25;
pub const D3DTOP_LERP: DWORD = 26;

// Texture arguments
pub const D3DTA_SELECTMASK: DWORD = 0x0000_000f;
pub const D3DTA_DIFFUSE: DWORD = 0x0000_0000;
pub const D3DTA_CURRENT: DWORD = 0x0000_0001;
pub const D3DTA_TEXTURE: DWORD = 0x0000_0002;
pub const D3DTA_TFACTOR: DWORD = 0x0000_0003;
pub const D3DTA_SPECULAR: DWORD = 0x0000_0004;
pub const D3DTA_TEMP: DWORD = 0x0000_0005;
pub const D3DTA_COMPLEMENT: DWORD = 0x0000_0010;
pub const D3DTA_ALPHAREPLICATE: DWORD = 0x0000_0020;

// Texture transform flags
pub const D3DTTFF_DISABLE: DWORD = 0;
pub const D3DTTFF_COUNT1: DWORD = 1;
pub const D3DTTFF_COUNT2: DWORD = 2;
pub const D3DTTFF_COUNT3: DWORD = 3;
pub const D3DTTFF_COUNT4: DWORD = 4;
pub const D3DTTFF_PROJECTED: DWORD = 256;

// Texture addressing modes
pub const D3DTADDRESS_WRAP: DWORD = 1;
pub const D3DTADDRESS_MIRROR: DWORD = 2;
pub const D3DTADDRESS_CLAMP: DWORD = 3;
pub const D3DTADDRESS_BORDER: DWORD = 4;
pub const D3DTADDRESS_MIRRORONCE: DWORD = 5;

// Texture filters
pub const D3DTEXF_NONE: DWORD = 0;
pub const D3DTEXF_POINT: DWORD = 1;
pub const D3DTEXF_LINEAR: DWORD = 2;
pub const D3DTEXF_ANISOTROPIC: DWORD = 3;
pub const D3DTEXF_FLATCUBIC: DWORD = 4;
pub const D3DTEXF_GAUSSIANCUBIC: DWORD = 5;

// ---------------------------------------------------------------------------
// Blend / compare / cull / shade / fog
// ---------------------------------------------------------------------------

pub const D3DBLEND_ZERO: D3DBLEND = 1;
pub const D3DBLEND_ONE: D3DBLEND = 2;
pub const D3DBLEND_SRCCOLOR: D3DBLEND = 3;
pub const D3DBLEND_INVSRCCOLOR: D3DBLEND = 4;
pub const D3DBLEND_SRCALPHA: D3DBLEND = 5;
pub const D3DBLEND_INVSRCALPHA: D3DBLEND = 6;
pub const D3DBLEND_DESTALPHA: D3DBLEND = 7;
pub const D3DBLEND_INVDESTALPHA: D3DBLEND = 8;
pub const D3DBLEND_DESTCOLOR: D3DBLEND = 9;
pub const D3DBLEND_INVDESTCOLOR: D3DBLEND = 10;
pub const D3DBLEND_SRCALPHASAT: D3DBLEND = 11;

pub const D3DCMP_NEVER: D3DCMPFUNC = 1;
pub const D3DCMP_LESS: D3DCMPFUNC = 2;
pub const D3DCMP_EQUAL: D3DCMPFUNC = 3;
pub const D3DCMP_LESSEQUAL: D3DCMPFUNC = 4;
pub const D3DCMP_GREATER: D3DCMPFUNC = 5;
pub const D3DCMP_NOTEQUAL: D3DCMPFUNC = 6;
pub const D3DCMP_GREATEREQUAL: D3DCMPFUNC = 7;
pub const D3DCMP_ALWAYS: D3DCMPFUNC = 8;

pub const D3DCULL_NONE: DWORD = 1;
pub const D3DCULL_CW: DWORD = 2;
pub const D3DCULL_CCW: DWORD = 3;

pub const D3DSHADE_FLAT: DWORD = 1;
pub const D3DSHADE_GOURAUD: DWORD = 2;
pub const D3DSHADE_PHONG: DWORD = 3;

pub const D3DFOG_NONE: DWORD = 0;
pub const D3DFOG_EXP: DWORD = 1;
pub const D3DFOG_EXP2: DWORD = 2;
pub const D3DFOG_LINEAR: DWORD = 3;

// ---------------------------------------------------------------------------
// Transforms
// ---------------------------------------------------------------------------

pub const D3DTS_VIEW: D3DTRANSFORMSTATETYPE = 2;
pub const D3DTS_PROJECTION: D3DTRANSFORMSTATETYPE = 3;
pub const D3DTS_TEXTURE0: D3DTRANSFORMSTATETYPE = 16;
pub const D3DTS_TEXTURE1: D3DTRANSFORMSTATETYPE = 17;
pub const D3DTS_WORLD: D3DTRANSFORMSTATETYPE = 256;

// ---------------------------------------------------------------------------
// Clear flags, pools and misc caps
// ---------------------------------------------------------------------------

pub const D3DCLEAR_TARGET: u32 = 0x0000_0001;
pub const D3DCLEAR_ZBUFFER: u32 = 0x0000_0002;
pub const D3DCLEAR_STENCIL: u32 = 0x0000_0004;

pub const D3DPOOL_DEFAULT: D3DPOOL = 0;
pub const D3DPOOL_MANAGED: D3DPOOL = 1;
pub const D3DPOOL_SYSTEMMEM: D3DPOOL = 2;
pub const D3DPOOL_SCRATCH: D3DPOOL = 3;

pub const D3DMULTISAMPLE_NONE: D3DMULTISAMPLE_TYPE = 0;

pub const D3DTEXOPCAPS_ADD: u32 = 0x0000_0040;
pub const D3DPRESENT_INTERVAL_IMMEDIATE: u32 = 0x8000_0000;
pub const D3DPRESENT_INTERVAL_ONE: u32 = 0x0000_0001;

pub const D3DERR_DEVICENOTRESET: HRESULT = -2005530519; // 0x88760869
pub const D3DERR_INVALIDCALL: HRESULT = -2005530516;

// ---------------------------------------------------------------------------
// Structures
// ---------------------------------------------------------------------------

/// `D3DXVECTOR3` with the common C++ operators so ported expressions stay readable.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct D3DXVECTOR3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl D3DXVECTOR3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    #[inline]
    pub const fn zero() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0 }
    }
}

impl core::ops::Add for D3DXVECTOR3 {
    type Output = D3DXVECTOR3;
    #[inline]
    fn add(self, o: D3DXVECTOR3) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl core::ops::AddAssign for D3DXVECTOR3 {
    #[inline]
    fn add_assign(&mut self, o: D3DXVECTOR3) {
        self.x += o.x;
        self.y += o.y;
        self.z += o.z;
    }
}
impl core::ops::Sub for D3DXVECTOR3 {
    type Output = D3DXVECTOR3;
    #[inline]
    fn sub(self, o: D3DXVECTOR3) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl core::ops::SubAssign for D3DXVECTOR3 {
    #[inline]
    fn sub_assign(&mut self, o: D3DXVECTOR3) {
        self.x -= o.x;
        self.y -= o.y;
        self.z -= o.z;
    }
}
impl core::ops::Mul<f32> for D3DXVECTOR3 {
    type Output = D3DXVECTOR3;
    #[inline]
    fn mul(self, s: f32) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(self.x * s, self.y * s, self.z * s)
    }
}
impl core::ops::Mul<D3DXVECTOR3> for f32 {
    type Output = D3DXVECTOR3;
    fn mul(self, rhs: D3DXVECTOR3) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(self * rhs.x, self * rhs.y, self * rhs.z)
    }
}

impl core::ops::Mul<D3DXVECTOR3> for D3DXVECTOR3 {
    type Output = D3DXVECTOR3;
    #[inline]
    fn mul(self, o: D3DXVECTOR3) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl core::ops::MulAssign<f32> for D3DXVECTOR3 {
    #[inline]
    fn mul_assign(&mut self, s: f32) {
        self.x *= s;
        self.y *= s;
        self.z *= s;
    }
}
impl core::ops::Div<f32> for D3DXVECTOR3 {
    type Output = D3DXVECTOR3;
    #[inline]
    fn div(self, s: f32) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(self.x / s, self.y / s, self.z / s)
    }
}
impl core::ops::Neg for D3DXVECTOR3 {
    type Output = D3DXVECTOR3;
    #[inline]
    fn neg(self) -> D3DXVECTOR3 {
        D3DXVECTOR3::new(-self.x, -self.y, -self.z)
    }
}

/// `D3DXQUATERNION` (used by EffectManager).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct D3DXQUATERNION {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl D3DXQUATERNION {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
}

/// `D3DXMATRIX`: row-major, row-vector convention (`v' = v * M`).
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct D3DXMATRIX {
    pub m: [[f32; 4]; 4],
}

impl Default for D3DXMATRIX {
    fn default() -> Self {
        Self::identity()
    }
}

impl D3DXMATRIX {
    #[inline]
    pub const fn zero() -> Self {
        Self { m: [[0.0; 4]; 4] }
    }
    #[inline]
    pub const fn identity() -> Self {
        Self {
            m: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct D3DVIEWPORT8 {
    pub X: u32,
    pub Y: u32,
    pub Width: u32,
    pub Height: u32,
    pub MinZ: f32,
    pub MaxZ: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct D3DLOCKED_RECT {
    pub Pitch: i32,
    pub pBits: *mut u8,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct D3DSURFACE_DESC {
    pub Format: D3DFORMAT,
    pub Type: u32,
    pub Usage: u32,
    pub Pool: u32,
    pub Size: u32,
    pub MultiSampleType: u32,
    pub Width: u32,
    pub Height: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct D3DXIMAGE_INFO {
    pub Width: u32,
    pub Height: u32,
    pub Depth: u32,
    pub MipLevels: u32,
    pub Format: D3DFORMAT,
    pub ResourceType: u32,
    pub ImageFileFormat: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct D3DDISPLAYMODE {
    pub Width: u32,
    pub Height: u32,
    pub RefreshRate: u32,
    pub Format: D3DFORMAT,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct D3DCAPS8 {
    pub DeviceType: u32,
    pub AdapterOrdinal: u32,
    pub Caps: u32,
    pub Caps2: u32,
    pub Caps3: u32,
    pub PresentationIntervals: u32,
    pub CursorCaps: u32,
    pub DevCaps: u32,
    pub PrimitiveMiscCaps: u32,
    pub RasterCaps: u32,
    pub ZCmpCaps: u32,
    pub SrcBlendCaps: u32,
    pub DestBlendCaps: u32,
    pub AlphaCmpCaps: u32,
    pub ShadeCaps: u32,
    pub TextureCaps: u32,
    pub TextureFilterCaps: u32,
    pub CubeTextureFilterCaps: u32,
    pub VolumeTextureFilterCaps: u32,
    pub TextureAddressCaps: u32,
    pub VolumeTextureAddressCaps: u32,
    pub LineCaps: u32,
    pub MaxTextureWidth: u32,
    pub MaxTextureHeight: u32,
    pub MaxVolumeExtent: u32,
    pub MaxTextureRepeat: u32,
    pub MaxTextureAspectRatio: u32,
    pub MaxAnisotropy: u32,
    pub MaxVertexW: f32,
    pub GuardBandLeft: f32,
    pub GuardBandTop: f32,
    pub GuardBandRight: f32,
    pub GuardBandBottom: f32,
    pub ExtentsAdjust: f32,
    pub StencilCaps: u32,
    pub FVFCaps: u32,
    pub TextureOpCaps: u32,
    pub MaxTextureBlendStages: u32,
    pub MaxSimultaneousTextures: u32,
    pub VertexProcessingCaps: u32,
    pub MaxActiveLights: u32,
    pub MaxUserClipPlanes: u32,
    pub MaxVertexBlendMatrices: u32,
    pub MaxVertexBlendMatrixIndex: u32,
    pub MaxPointSize: f32,
    pub MaxPrimitiveCount: u32,
    pub MaxVertexIndex: u32,
    pub MaxStreams: u32,
    pub MaxStreamStride: u32,
    pub VertexShaderVersion: u32,
    pub MaxVertexShaderConst: u32,
    pub PixelShaderVersion: u32,
    pub MaxPixelShaderValue: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct D3DPRESENT_PARAMETERS {
    pub BackBufferWidth: u32,
    pub BackBufferHeight: u32,
    pub BackBufferFormat: D3DFORMAT,
    pub BackBufferCount: u32,
    pub MultiSampleType: u32,
    pub MultiSampleQuality: u32,
    pub SwapEffect: u32,
    pub hDeviceWindow: *mut core::ffi::c_void,
    pub Windowed: i32,
    pub EnableAutoDepthStencil: i32,
    pub AutoDepthStencilFormat: D3DFORMAT,
    pub Flags: u32,
    pub FullScreen_RefreshRateInHz: u32,
    pub FullScreen_PresentationInterval: u32,
}

impl Default for D3DPRESENT_PARAMETERS {
    fn default() -> Self {
        // All-zero is the D3D default; keep raw pointers null.
        unsafe { core::mem::zeroed() }
    }
}

// ---------------------------------------------------------------------------
// D3DX math
// ---------------------------------------------------------------------------

#[inline]
pub fn D3DXToRadian(degrees: f32) -> f32 {
    degrees * (core::f32::consts::PI / 180.0)
}

pub fn D3DXMatrixIdentity(out: &mut D3DXMATRIX) {
    *out = D3DXMATRIX::identity();
}

pub fn D3DXMatrixMultiply(out: &mut D3DXMATRIX, a: &D3DXMATRIX, b: &D3DXMATRIX) {
    let mut r = D3DXMATRIX::zero();
    for i in 0..4 {
        for j in 0..4 {
            r.m[i][j] = a.m[i][0] * b.m[0][j]
                + a.m[i][1] * b.m[1][j]
                + a.m[i][2] * b.m[2][j]
                + a.m[i][3] * b.m[3][j];
        }
    }
    *out = r;
}

pub fn D3DXMatrixScaling(out: &mut D3DXMATRIX, sx: f32, sy: f32, sz: f32) {
    *out = D3DXMATRIX::zero();
    out.m[0][0] = sx;
    out.m[1][1] = sy;
    out.m[2][2] = sz;
    out.m[3][3] = 1.0;
}

pub fn D3DXMatrixTranslation(out: &mut D3DXMATRIX, x: f32, y: f32, z: f32) {
    *out = D3DXMATRIX::identity();
    out.m[3][0] = x;
    out.m[3][1] = y;
    out.m[3][2] = z;
}

pub fn D3DXMatrixRotationX(out: &mut D3DXMATRIX, angle: f32) {
    let (s, c) = (angle.sin(), angle.cos());
    *out = D3DXMATRIX::identity();
    out.m[1][1] = c;
    out.m[1][2] = s;
    out.m[2][1] = -s;
    out.m[2][2] = c;
}

pub fn D3DXMatrixRotationY(out: &mut D3DXMATRIX, angle: f32) {
    let (s, c) = (angle.sin(), angle.cos());
    *out = D3DXMATRIX::identity();
    out.m[0][0] = c;
    out.m[0][2] = -s;
    out.m[2][0] = s;
    out.m[2][2] = c;
}

pub fn D3DXMatrixRotationZ(out: &mut D3DXMATRIX, angle: f32) {
    let (s, c) = (angle.sin(), angle.cos());
    *out = D3DXMATRIX::identity();
    out.m[0][0] = c;
    out.m[0][1] = s;
    out.m[1][0] = -s;
    out.m[1][1] = c;
}

pub fn D3DXMatrixRotationQuaternion(out: &mut D3DXMATRIX, q: &D3DXQUATERNION) {
    let (x, y, z, w) = (q.x, q.y, q.z, q.w);
    *out = D3DXMATRIX::identity();
    out.m[0][0] = 1.0 - 2.0 * (y * y + z * z);
    out.m[0][1] = 2.0 * (x * y + z * w);
    out.m[0][2] = 2.0 * (x * z - y * w);
    out.m[1][0] = 2.0 * (x * y - z * w);
    out.m[1][1] = 1.0 - 2.0 * (x * x + z * z);
    out.m[1][2] = 2.0 * (y * z + x * w);
    out.m[2][0] = 2.0 * (x * z + y * w);
    out.m[2][1] = 2.0 * (y * z - x * w);
    out.m[2][2] = 1.0 - 2.0 * (x * x + y * y);
}

pub fn D3DXMatrixLookAtLH(
    out: &mut D3DXMATRIX,
    eye: &D3DXVECTOR3,
    at: &D3DXVECTOR3,
    up: &D3DXVECTOR3,
) {
    let zaxis = D3DXVec3Normalize(&(*at - *eye));
    let xaxis = D3DXVec3Normalize(&D3DXVec3Cross(&up, &zaxis));
    let yaxis = D3DXVec3Cross(&zaxis, &xaxis);
    *out = D3DXMATRIX::identity();
    out.m[0][0] = xaxis.x;
    out.m[0][1] = yaxis.x;
    out.m[0][2] = zaxis.x;
    out.m[1][0] = xaxis.y;
    out.m[1][1] = yaxis.y;
    out.m[1][2] = zaxis.y;
    out.m[2][0] = xaxis.z;
    out.m[2][1] = yaxis.z;
    out.m[2][2] = zaxis.z;
    out.m[3][0] = -D3DXVec3Dot(&xaxis, eye);
    out.m[3][1] = -D3DXVec3Dot(&yaxis, eye);
    out.m[3][2] = -D3DXVec3Dot(&zaxis, eye);
    out.m[3][3] = 1.0;
}

pub fn D3DXMatrixPerspectiveFovLH(
    out: &mut D3DXMATRIX,
    fovy: f32,
    aspect: f32,
    zn: f32,
    zf: f32,
) {
    let h = (fovy / 2.0).cos() / (fovy / 2.0).sin();
    let w = h / aspect;
    *out = D3DXMATRIX::zero();
    out.m[0][0] = w;
    out.m[1][1] = h;
    out.m[2][2] = zf / (zf - zn);
    out.m[2][3] = 1.0;
    out.m[3][2] = -zn * zf / (zf - zn);
}

pub fn D3DXVec3Dot(a: &D3DXVECTOR3, b: &D3DXVECTOR3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

pub fn D3DXVec3Cross(a: &D3DXVECTOR3, b: &D3DXVECTOR3) -> D3DXVECTOR3 {
    D3DXVECTOR3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

pub fn D3DXVec3Length(v: &D3DXVECTOR3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

pub fn D3DXVec3Normalize(v: &D3DXVECTOR3) -> D3DXVECTOR3 {
    let len = D3DXVec3Length(v);
    if len != 0.0 {
        D3DXVECTOR3::new(v.x / len, v.y / len, v.z / len)
    } else {
        *v
    }
}

pub fn D3DXVec3TransformCoord(out: &mut D3DXVECTOR3, v: &D3DXVECTOR3, m: &D3DXMATRIX) {
    let x = v.x * m.m[0][0] + v.y * m.m[1][0] + v.z * m.m[2][0] + m.m[3][0];
    let y = v.x * m.m[0][1] + v.y * m.m[1][1] + v.z * m.m[2][1] + m.m[3][1];
    let z = v.x * m.m[0][2] + v.y * m.m[1][2] + v.z * m.m[2][2] + m.m[3][2];
    let w = v.x * m.m[0][3] + v.y * m.m[1][3] + v.z * m.m[2][3] + m.m[3][3];
    if w != 0.0 {
        *out = D3DXVECTOR3::new(x / w, y / w, z / w);
    } else {
        *out = D3DXVECTOR3::new(x, y, z);
    }
}

pub fn D3DXVec3TransformNormal(out: &mut D3DXVECTOR3, v: &D3DXVECTOR3, m: &D3DXMATRIX) {
    let x = v.x * m.m[0][0] + v.y * m.m[1][0] + v.z * m.m[2][0];
    let y = v.x * m.m[0][1] + v.y * m.m[1][1] + v.z * m.m[2][1];
    let z = v.x * m.m[0][2] + v.y * m.m[1][2] + v.z * m.m[2][2];
    *out = D3DXVECTOR3::new(x, y, z);
}

/// `D3DXVec3Project`: projects a 3D point through world → view → projection and
/// maps the result to viewport pixel coordinates (D3D screen space, y down).
pub fn D3DXVec3Project(
    out: &mut D3DXVECTOR3,
    v: &D3DXVECTOR3,
    viewport: &D3DVIEWPORT8,
    projection: &D3DXMATRIX,
    view: &D3DXMATRIX,
    world: &D3DXMATRIX,
) {
    let mut wv = D3DXMATRIX::zero();
    let mut wvp = D3DXMATRIX::zero();
    D3DXMatrixMultiply(&mut wv, world, view);
    D3DXMatrixMultiply(&mut wvp, &wv, projection);
    let mut p = D3DXVECTOR3::zero();
    D3DXVec3TransformCoord(&mut p, v, &wvp);
    out.x = p.x * (viewport.Width as f32) * 0.5 + (viewport.Width as f32) * 0.5 + viewport.X as f32;
    out.y = -p.y * (viewport.Height as f32) * 0.5 + (viewport.Height as f32) * 0.5 + viewport.Y as f32;
    out.z = p.z * (viewport.MaxZ - viewport.MinZ) + viewport.MinZ;
}

/// `D3DXVec3Unproject` is not used by the game, but handy for completeness.
pub fn D3DXMatrixTranspose(out: &mut D3DXMATRIX, a: &D3DXMATRIX) {
    let mut r = D3DXMATRIX::zero();
    for i in 0..4 {
        for j in 0..4 {
            r.m[i][j] = a.m[j][i];
        }
    }
    *out = r;
}

/// `D3DXMatrixInverse(out, NULL, in)` (general 4x4 inverse). Returns `None` if singular.
pub fn D3DXMatrixInverse(out: &mut D3DXMATRIX, a: &D3DXMATRIX) -> Option<()> {
    let mut inv = [[0.0f32; 4]; 4];
    let mut det = 0.0f32;
    for i in 0..4 {
        let i0 = i;
        let i1 = (i + 1) & 3;
        let i2 = (i + 2) & 3;
        let i3 = (i + 3) & 3;
        let mut t = [[0.0f32; 4]; 4];
        let mut s = 1.0f32;
        for j in 0..4 {
            let j0 = j;
            let j1 = (j + 1) & 3;
            let j2 = (j + 2) & 3;
            let j3 = (j + 3) & 3;
            t[j][0] = a.m[i1][j1] * a.m[i2][j2] * a.m[i3][j3]
                - a.m[i1][j3] * a.m[i2][j2] * a.m[i3][j1]
                - a.m[i1][j1] * a.m[i2][j3] * a.m[i3][j2]
                + a.m[i1][j2] * a.m[i2][j3] * a.m[i3][j1]
                + a.m[i1][j3] * a.m[i2][j1] * a.m[i3][j2]
                - a.m[i1][j2] * a.m[i2][j1] * a.m[i3][j3];
            inv[j][i0] = s * t[j][0];
            s = -s;
        }
        det += a.m[i][i0] * t[i][0];
        let _ = (i0, i1, i2, i3);
    }
    if det == 0.0 {
        return None;
    }
    let inv_det = 1.0 / det;
    for i in 0..4 {
        for j in 0..4 {
            out.m[i][j] = inv[i][j] * inv_det;
        }
    }
    Some(())
}

// ---------------------------------------------------------------------------
// Host-backed D3D objects
// ---------------------------------------------------------------------------

/// Zero-sized handle to the single WebGL-backed device in `web/js/gfx.js`.
pub struct D3DDevice8 {
    _private: (),
}

/// Returns the process-wide device pointer (`LPDIRECT3DDEVICE8`).
#[inline]
pub fn device() -> LPDIRECT3DDEVICE8 {
    &D3D_DEVICE as *const D3DDevice8 as LPDIRECT3DDEVICE8
}

/// Convenience: `dx::dev().SetRenderState(...)` instead of `(*g_Supervisor.d3dDevice)->...`.
#[inline]
pub fn dev() -> &'static D3DDevice8 {
    &D3D_DEVICE
}

static D3D_DEVICE: D3DDevice8 = D3DDevice8 { _private: () };

impl D3DDevice8 {
    #[inline]
    pub fn SetRenderState(&self, state: D3DRENDERSTATETYPE, value: u32) {
        unsafe { host::host_gfx_set_render_state(state, value) }
    }

    #[inline]
    pub fn GetRenderState(&self, _state: D3DRENDERSTATETYPE) -> u32 {
        0
    }

    #[inline]
    pub fn SetTextureStageState(&self, stage: u32, kind: D3DTEXTURESTAGESTATETYPE, value: u32) {
        unsafe { host::host_gfx_set_texture_stage_state(stage, kind, value) }
    }

    #[inline]
    pub fn SetTexture(&self, stage: u32, tex: LPDIRECT3DTEXTURE8) {
        unsafe { host::host_gfx_set_texture(stage, tex) }
    }

    #[inline]
    pub fn SetTransform(&self, state: D3DTRANSFORMSTATETYPE, m: &D3DXMATRIX) {
        unsafe { host::host_gfx_set_transform(state, m.m.as_ptr() as *const f32) }
    }

    #[inline]
    pub fn SetViewport(&self, vp: &D3DVIEWPORT8) {
        unsafe {
            host::host_gfx_set_viewport(
                vp.X as i32,
                vp.Y as i32,
                vp.Width as i32,
                vp.Height as i32,
                vp.MinZ,
                vp.MaxZ,
            )
        }
    }

    #[inline]
    pub fn GetViewport(&self, vp: &mut D3DVIEWPORT8) {
        unsafe { host::host_gfx_get_viewport(vp as *mut D3DVIEWPORT8) }
    }

    #[inline]
    pub fn SetVertexShader(&self, fvf: D3DFVF) {
        unsafe { host::host_gfx_set_fvf(fvf) }
    }

    #[inline]
    pub fn SetStreamSource(&self, _stream: u32, vb: LPDIRECT3DVERTEXBUFFER8, stride: u32) {
        unsafe { host::host_gfx_set_stream_source(vb, stride) }
    }

    #[inline]
    pub fn DrawPrimitive(&self, pt: D3DPRIMITIVETYPE, start_vertex: u32, prim_count: u32) {
        unsafe { host::host_gfx_draw_primitive(pt, start_vertex, prim_count) }
    }

    #[inline]
    pub fn DrawPrimitiveUP(
        &self,
        pt: D3DPRIMITIVETYPE,
        prim_count: u32,
        data: *const core::ffi::c_void,
        stride: u32,
    ) {
        unsafe {
            host::host_gfx_draw_primitive_up(pt, prim_count, data as *const u8, stride)
        }
    }

    #[inline]
    pub fn Clear(
        &self,
        _count: u32,
        _rects: *const core::ffi::c_void,
        flags: u32,
        color: D3DCOLOR,
        z: f32,
        _stencil: u32,
    ) -> HRESULT {
        unsafe { host::host_gfx_clear(flags, color, z) };
        D3D_OK
    }

    #[inline]
    pub fn BeginScene(&self) -> HRESULT {
        unsafe { host::host_gfx_begin_scene() };
        D3D_OK
    }

    #[inline]
    pub fn EndScene(&self) -> HRESULT {
        unsafe { host::host_gfx_end_scene() };
        D3D_OK
    }

    /// `Present(NULL, NULL, NULL, NULL)` in the original; the arguments are ignored.
    #[inline]
    pub fn Present(
        &self,
        _a: *const core::ffi::c_void,
        _b: *const core::ffi::c_void,
        _c: *const core::ffi::c_void,
        _d: *const core::ffi::c_void,
    ) -> HRESULT {
        unsafe { host::host_gfx_present() };
        D3D_OK
    }

    #[inline]
    pub fn Reset(&self, _params: *const D3DPRESENT_PARAMETERS) -> HRESULT {
        unsafe { host::host_gfx_reset() }
    }

    #[inline]
    pub fn TestCooperativeLevel(&self) -> HRESULT {
        D3D_OK
    }

    #[inline]
    pub fn ResourceManagerDiscardBytes(&self, _bytes: u32) {}

    #[inline]
    pub fn CreateImageSurface(
        &self,
        width: u32,
        height: u32,
        format: D3DFORMAT,
        out: &mut LPDIRECT3DSURFACE8,
    ) -> HRESULT {
        *out = unsafe { host::host_gfx_create_surface(width, height, format, 0) };
        if *out != 0 { D3D_OK } else { D3DERR }
    }

    #[inline]
    pub fn CreateRenderTarget(
        &self,
        width: u32,
        height: u32,
        format: D3DFORMAT,
        _multisample: u32,
        _lockable: i32,
        out: &mut LPDIRECT3DSURFACE8,
    ) -> HRESULT {
        *out = unsafe { host::host_gfx_create_surface(width, height, format, 1) };
        if *out != 0 { D3D_OK } else { D3DERR }
    }

    #[inline]
    pub fn CreateVertexBuffer(
        &self,
        size: u32,
        _usage: u32,
        fvf: u32,
        _pool: u32,
        out: &mut LPDIRECT3DVERTEXBUFFER8,
    ) -> HRESULT {
        *out = unsafe { host::host_gfx_create_vertex_buffer(size, fvf) };
        if *out != 0 { D3D_OK } else { D3DERR }
    }

    #[inline]
    pub fn ReleaseResource(&self, res: u32) {
        if res != 0 {
            unsafe { host::host_gfx_resource_release(res) }
        }
    }
}

/// Minimal stand-in for `IDirect3D8`. Everything is emulated by the web host.
pub struct D3D8 {
    _private: (),
}

impl D3D8 {
    pub fn GetAdapterDisplayMode(&self, _adapter: u32, mode: &mut D3DDISPLAYMODE) -> HRESULT {
        mode.Width = 640;
        mode.Height = 480;
        mode.RefreshRate = 60;
        mode.Format = D3DFMT_X8R8G8B8;
        D3D_OK
    }

    pub fn CheckDeviceFormat(
        &self,
        _adapter: u32,
        _device_type: u32,
        _adapter_format: D3DFORMAT,
        _usage: u32,
        _r_type: u32,
        _check_format: D3DFORMAT,
    ) -> HRESULT {
        D3D_OK
    }

    pub fn CreateDevice(
        &self,
        _adapter: u32,
        _device_type: u32,
        _hwnd: *mut core::ffi::c_void,
        _behavior: u32,
        _params: *const D3DPRESENT_PARAMETERS,
        out_device: *mut LPDIRECT3DDEVICE8,
    ) -> HRESULT {
        unsafe {
            *out_device = device();
        }
        D3D_OK
    }
}

static D3D_IFACE: D3D8 = D3D8 { _private: () };

/// `Direct3DCreate8(D3D_SDK_VERSION)`. Always succeeds on the web host.
pub fn Direct3DCreate8(_sdk_version: u32) -> *mut D3D8 {
    &D3D_IFACE as *const D3D8 as *mut D3D8
}

/// Convenience accessor: `dx::d3d().GetAdapterDisplayMode(...)`.
#[inline]
pub fn d3d() -> &'static D3D8 {
    &D3D_IFACE
}

// ---------------------------------------------------------------------------
// Vertex buffer helpers (the only vertex buffer in the game is AnmManager's unit quad)
// ---------------------------------------------------------------------------

/// Copies `size` bytes from `src` into the vertex buffer (replacement for `vb->Lock`/`Unlock`).
pub unsafe fn vertex_buffer_upload(vb: LPDIRECT3DVERTEXBUFFER8, src: *const u8, size: usize) {
    host::host_gfx_vb_upload(vb, src, size);
}

// ---------------------------------------------------------------------------
// D3DX texture / surface wrappers
// ---------------------------------------------------------------------------

/// Replacement for `D3DXCreateTexture`: creates an empty RGBA texture owned by the host.
pub fn D3DXCreateTexture(
    _device: *mut D3DDevice8,
    width: u32,
    height: u32,
    levels: u32,
    _usage: u32,
    format: D3DFORMAT,
    _pool: u32,
    out: &mut LPDIRECT3DTEXTURE8,
) -> HRESULT {
    *out = unsafe { host::host_gfx_create_texture(width, height, levels, format) };
    if *out != 0 { D3D_OK } else { D3DERR }
}

/// Simplified replacement for `D3DXCreateTextureFromFileInMemoryEx`. The host
/// synchronously parses the image header to size the texture and decodes the pixels
/// asynchronously (the texture is updated as soon as decoding finishes).
pub fn D3DXCreateTextureFromFileInMemoryEx(
    _device: *mut D3DDevice8,
    data: *const u8,
    size: u32,
    _color_key: D3DCOLOR,
    format: D3DFORMAT,
    out: &mut LPDIRECT3DTEXTURE8,
) -> HRESULT {
    // The game passes the D3DCOLOR color key separately in the real function.
    // Callers that need a color key use `create_texture_from_memory_keyed`.
    let _ = size;
    let _ = data;
    let _ = format;
    *out = 0;
    D3DERR
}

/// Rust-friendly variant used by the ported `AnmManager`: loads an image from memory
/// with an explicit color key.
pub fn create_texture_from_memory(
    data: *const u8,
    size: usize,
    format: D3DFORMAT,
    color_key: D3DCOLOR,
) -> LPDIRECT3DTEXTURE8 {
    unsafe { host::host_gfx_create_texture_from_image(data, size, format, color_key) }
}

pub fn TextureGetLevelDesc(_tex: LPDIRECT3DTEXTURE8, _level: u32, desc: &mut D3DSURFACE_DESC) -> HRESULT {
    let mut w = 0i32;
    let mut h = 0i32;
    let mut fmt = 0u32;
    unsafe {
        host::host_gfx_tex_get_desc(_tex, &mut w, &mut h, &mut fmt);
    }
    desc.Width = w as u32;
    desc.Height = h as u32;
    desc.Format = fmt;
    desc.Pool = D3DPOOL_MANAGED;
    if w > 0 && h > 0 { D3D_OK } else { D3DERR }
}

/// Loads an image file from memory into `surface`, filling the logical dimensions.
/// Returns the image dimensions through `out_w` / `out_h`.
pub fn surface_load_image(
    surface: LPDIRECT3DSURFACE8,
    data: *const u8,
    size: usize,
    info: &mut D3DXIMAGE_INFO,
) -> HRESULT {
    let mut w = 0i32;
    let mut h = 0i32;
    let r = unsafe { host::host_gfx_surface_load_image(surface, data, size, &mut w, &mut h) };
    info.Width = w as u32;
    info.Height = h as u32;
    info.Depth = 1;
    info.MipLevels = 1;
    info.Format = D3DFMT_A8R8G8B8;
    info.ResourceType = 1;
    info.ImageFileFormat = 0;
    if r >= 0 { D3D_OK } else { D3DERR }
}

/// `D3DXLoadSurfaceFromSurface`: GPU blit between two resources. `dst == 0` means the
/// back buffer. Rectangles are in D3D top-left pixel coordinates.
#[allow(clippy::too_many_arguments)]
pub fn surface_blit(
    dst: LPDIRECT3DSURFACE8,
    dst_x: i32,
    dst_y: i32,
    src: LPDIRECT3DSURFACE8,
    src_x: i32,
    src_y: i32,
    width: i32,
    height: i32,
) -> HRESULT {
    let r = unsafe { host::host_gfx_blit(dst, dst_x, dst_y, src, src_x, src_y, width, height) };
    if r >= 0 { D3D_OK } else { D3DERR }
}

/// Copies a region of the back buffer into a texture (replacement for
/// `GetBackBuffer` + `texture->GetSurfaceLevel` + `D3DXLoadSurfaceFromSurface`).
pub fn backbuffer_to_texture(tex: LPDIRECT3DTEXTURE8, x: i32, y: i32, width: i32, height: i32) -> HRESULT {
    let r = unsafe { host::host_gfx_backbuffer_to_texture(tex, x, y, width, height) };
    if r >= 0 { D3D_OK } else { D3DERR }
}

/// Releases a host graphics resource (texture, surface or vertex buffer).
#[inline]
pub fn release_resource(id: u32) {
    if id != 0 {
        unsafe { host::host_gfx_resource_release(id) }
    }
}

/// Helper macro mirroring `SAFE_RELEASE` for host resource ids.
#[macro_export]
macro_rules! SAFE_RELEASE_ID {
    ($id:expr) => {{
        if $id != 0 {
            crate::dx::release_resource($id);
            $id = 0;
        }
    }};
}
