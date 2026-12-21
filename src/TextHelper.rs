//! Port of `TextHelper.hpp` + `TextHelper.cpp`.
//!
//! The original renders text with GDI into a DIB section and copies the pixels
//! into a D3D surface. On the web the same operation is performed by the host
//! (`TH06Host.gfxTextRenderToTexture`, a Canvas 2D implementation), so the GDI
//! plumbing is replaced by a single host call while all public names and
//! parameter orders are preserved.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_mut)]

use crate::Global::*;
use crate::Supervisor::{g_Supervisor, GAME_WINDOW_WIDTH};
use crate::ZunColor::*;
use crate::decomp::*;
use crate::dx::{self, *};
use crate::host;
use crate::i18n::*;

pub const TEXT_BUFFER_HEIGHT: i32 = 64;

/// `TextFont` (GDI font descriptor). Kept for fidelity; the web renderer uses
/// the font size passed to the host directly.
pub struct TextFont {
    pub font: u32,
    pub width: i32,
    pub height: i32,
    pub name: String,
    pub weight: i32,
}

impl TextFont {
    pub fn new() -> TextFont {
        TextFont {
            font: 0,
            width: 0,
            height: 16,
            weight: 600, // FW_SEMIBOLD
            name: String::from(TH_FONT_NAME),
        }
    }

    pub fn SetName(&mut self, value: &str) {
        self.name = String::from(value);
    }

    pub fn SetFontSize(&mut self, h: i32, w: i32) {
        self.height = h;
        self.width = w;
    }

    pub fn GetFont(&self) -> u32 {
        self.font
    }

    pub fn Create(&mut self) -> u32 {
        self.Release();
        // GDI handle: the host derives the font from the size/face name when
        // rendering. Keep a non-zero handle to mirror the original API.
        self.font = 1;
        self.font
    }

    pub fn Release(&mut self) {
        self.font = 0;
    }
}

impl Drop for TextFont {
    fn drop(&mut self) {
        self.Release();
    }
}

/// `FormatInfo`.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct FormatInfo {
    pub format: D3DFORMAT,
    pub bitCount: i32,
    pub alphaMask: u32,
    pub redMask: u32,
    pub greenMask: u32,
    pub blueMask: u32,
}

pub static g_FormatInfoArray: [FormatInfo; 7] = [
    FormatInfo { format: D3DFMT_X8R8G8B8, bitCount: 32, alphaMask: 0x0000_0000, redMask: 0x00ff_0000, greenMask: 0x0000_ff00, blueMask: 0x0000_00ff },
    FormatInfo { format: D3DFMT_A8R8G8B8, bitCount: 32, alphaMask: 0xff00_0000, redMask: 0x00ff_0000, greenMask: 0x0000_ff00, blueMask: 0x0000_00ff },
    FormatInfo { format: D3DFMT_X1R5G5B5, bitCount: 16, alphaMask: 0x0000_0000, redMask: 0x0000_7c00, greenMask: 0x0000_03e0, blueMask: 0x0000_001f },
    FormatInfo { format: D3DFMT_R5G6B5, bitCount: 16, alphaMask: 0x0000_0000, redMask: 0x0000_f800, greenMask: 0x0000_07e0, blueMask: 0x0000_001f },
    FormatInfo { format: D3DFMT_A1R5G5B5, bitCount: 16, alphaMask: 0x0000_8000, redMask: 0x0000_7c00, greenMask: 0x0000_03e0, blueMask: 0x0000_001f },
    FormatInfo { format: D3DFMT_A4R4G4B4, bitCount: 16, alphaMask: 0x0000_f000, redMask: 0x0000_0f00, greenMask: 0x0000_00f0, blueMask: 0x0000_000f },
    FormatInfo { format: u32::MAX, bitCount: 0, alphaMask: 0, redMask: 0, greenMask: 0, blueMask: 0 },
];

/// `TextHelper`: on the web the buffer lives in the host renderer, so this is a
/// thin descriptor kept for API/name compatibility.
pub struct TextHelper {
    pub format: D3DFORMAT,
    pub width: i32,
    pub height: i32,
    pub imageSizeInBytes: u32,
    pub imageWidthInBytes: i32,
    pub hdc: *mut core::ffi::c_void,
    pub gdiObj: u32,
    pub gdiObj2: u32,
    pub buffer: *mut core::ffi::c_void,
}

impl TextHelper {
    pub fn new() -> TextHelper {
        TextHelper {
            format: u32::MAX,
            width: 0,
            height: 0,
            imageSizeInBytes: 0,
            imageWidthInBytes: 0,
            hdc: core::ptr::null_mut(),
            gdiObj: 0,
            gdiObj2: 0,
            buffer: core::ptr::null_mut(),
        }
    }

    pub fn ClearBuffer(&mut self) {}

    pub fn ReleaseBuffer(&mut self) -> bool {
        if !self.hdc.is_null() {
            self.format = u32::MAX;
            self.width = 0;
            self.height = 0;
            self.hdc = core::ptr::null_mut();
            self.gdiObj2 = 0;
            self.gdiObj = 0;
            self.buffer = core::ptr::null_mut();
            true
        } else {
            false
        }
    }

    pub fn GetFormatInfo(&self, format: D3DFORMAT) -> Option<&'static FormatInfo> {
        if format == u32::MAX {
            return None;
        }
        g_FormatInfoArray.iter().find(|f| f.format == format)
    }

    pub fn AllocateBufferWithFallback(&mut self, width: i32, height: i32, format: D3DFORMAT) -> bool {
        if self.TryAllocateBuffer(width, height, format) {
            return true;
        }
        if format == D3DFMT_A1R5G5B5 || format == D3DFMT_A4R4G4B4 {
            return self.TryAllocateBuffer(width, height, D3DFMT_A8R8G8B8);
        }
        if format == D3DFMT_R5G6B5 {
            return self.TryAllocateBuffer(width, height, D3DFMT_X8R8G8B8);
        }
        false
    }

    pub fn TryAllocateBuffer(&mut self, width: i32, height: i32, format: D3DFORMAT) -> bool {
        self.ReleaseBuffer();
        let info = match self.GetFormatInfo(format) {
            Some(i) => *i,
            None => return false,
        };
        let imageWidthInBytes = ((((width * info.bitCount) / 8) + 3) / 4) * 4;
        self.width = width;
        self.height = height;
        self.format = format;
        self.imageWidthInBytes = imageWidthInBytes;
        self.imageSizeInBytes = (height * imageWidthInBytes) as u32;
        // Non-null marker: the actual pixels are owned by the host.
        self.hdc = core::ptr::null_mut::<core::ffi::c_void>().wrapping_add(1);
        self.buffer = core::ptr::null_mut::<core::ffi::c_void>().wrapping_add(1);
        true
    }

    pub fn IsAllocated(&self) -> bool {
        !self.gdiObj2_allocated()
    }

    fn gdiObj2_allocated(&self) -> bool {
        self.hdc.is_null()
    }

    pub fn GetFormat(&self) -> D3DFORMAT {
        self.format
    }
    pub fn GetWidth(&self) -> i32 {
        self.width
    }
    pub fn GetHeight(&self) -> i32 {
        self.height
    }
    pub fn GetImageWidthInBytes(&self) -> u32 {
        self.imageWidthInBytes as u32
    }
    pub fn GetHDC(&self) -> *mut core::ffi::c_void {
        self.hdc
    }
    pub fn GetBuffer(&self) -> *mut u8 {
        self.buffer as *mut u8
    }

    /// `TextHelper::SetAlpha` — a no-op on the web (alpha is set by the text
    /// renderer itself).
    pub fn SetAlpha(&mut self, _alpha: u8) -> bool {
        true
    }

    /// `TextHelper::InvertAlpha` — a no-op on the web.
    pub fn InvertAlpha(&mut self, _x: i32, _y: i32, _width: i32, _height: i32) -> bool {
        true
    }

    /// `TextHelper::CopyTextToSurface` — a no-op on the web.
    pub fn CopyTextToSurface(&mut self, _outSurface: LPDIRECT3DSURFACE8) -> bool {
        true
    }

    pub fn DrawString(&mut self, x: i32, y: i32, fontSize: i32, color: D3DCOLOR, shadow: D3DCOLOR, text: &str) -> bool {
        let mut font = TextFont::new();
        font.SetFontSize(fontSize, 0);
        font.Create();
        self.DrawStringWithFont(x, y, font.GetFont(), color, shadow, text)
    }

    pub fn DrawStringWithFont(
        &mut self,
        _x: i32,
        _y: i32,
        _font: u32,
        _color: D3DCOLOR,
        _shadow: D3DCOLOR,
        _text: &str,
    ) -> bool {
        false // GDI path is not available in the browser
    }
}

impl Default for TextHelper {
    fn default() -> Self {
        Self::new()
    }
}

pub static mut g_TextBufferSurface: LPDIRECT3DSURFACE8 = 0;

/// `TextHelper_CreateTextBuffer`.
pub unsafe fn TextHelper_CreateTextBuffer() {
    let mut surface: LPDIRECT3DSURFACE8 = 0;
    dx::dev().CreateImageSurface(
        GAME_WINDOW_WIDTH as u32,
        TEXT_BUFFER_HEIGHT as u32,
        D3DFMT_A1R5G5B5,
        &mut surface,
    );
    g_TextBufferSurface = surface;
}

/// `TextHelper_ReleaseTextBuffer`.
pub unsafe fn TextHelper_ReleaseTextBuffer() {
    if g_TextBufferSurface != 0 {
        dx::release_resource(g_TextBufferSurface);
        g_TextBufferSurface = 0;
    }
}

/// `TextHelper_RenderTextToTexture`.
///
/// Note the parameter order quirks of the original declaration: the C++
/// header names the two size parameters `fontHeight, fontWidth`, and callers
/// pass `(fontWidth, fontHeight)`. They are preserved verbatim.
pub unsafe fn TextHelper_RenderTextToTexture(
    xPos: i32,
    yPos: i32,
    spriteWidth: i32,
    spriteHeight: i32,
    fontHeight: i32,
    fontWidth: i32,
    textColor: D3DCOLOR,
    shadowColor: D3DCOLOR,
    string: &str,
    outTexture: LPDIRECT3DTEXTURE8,
) {
    if outTexture == 0 {
        return;
    }
    host::host_gfx_text_render_to_texture(
        outTexture,
        xPos,
        yPos,
        spriteWidth,
        spriteHeight,
        fontHeight,
        fontWidth,
        textColor,
        shadowColor,
        string.as_ptr(),
        string.len(),
    );
}