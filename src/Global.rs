//! Port of `Global.hpp` / `Global.cpp`.
//!
//! Contains the globals and helpers that the original keeps in `Global`:
//! controller/input globals, the PRNG `Rng`, `FileSystem`, `ZunMemory`,
//! `GameErrorContext`, `CMyFont`, and the small math helpers.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ffi::c_void;
use crate::BuildVersion::*;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::*;
use crate::host;
use crate::i18n::*;
use crate::pbg3::Pbg3Archive::Pbg3Archive;

// ---------------------------------------------------------------------------
// Input / Controller
// ---------------------------------------------------------------------------

pub type ControllerButton = i16;
pub const INVALID_BUTTON: ControllerButton = -1;

#[inline]
pub fn IS_INVALID_BUTTON(button: ControllerButton) -> bool {
    button < 0
}

pub const TH_BUTTON_SHOOT_IDX: i32 = 0;
pub const TH_BUTTON_BOMB_IDX: i32 = 1;
pub const TH_BUTTON_FOCUS_IDX: i32 = 2;
pub const TH_BUTTON_MENU_IDX: i32 = 3;
pub const TH_BUTTON_UP_IDX: i32 = 4;
pub const TH_BUTTON_DOWN_IDX: i32 = 5;
pub const TH_BUTTON_LEFT_IDX: i32 = 6;
pub const TH_BUTTON_RIGHT_IDX: i32 = 7;
pub const TH_BUTTON_SKIP_IDX: i32 = 8;

pub const TH_BUTTON_SHOOT: u16 = 1 << TH_BUTTON_SHOOT_IDX;
pub const TH_BUTTON_BOMB: u16 = 1 << TH_BUTTON_BOMB_IDX;
pub const TH_BUTTON_FOCUS: u16 = 1 << TH_BUTTON_FOCUS_IDX;
pub const TH_BUTTON_MENU: u16 = 1 << TH_BUTTON_MENU_IDX;
pub const TH_BUTTON_UP: u16 = 1 << TH_BUTTON_UP_IDX;
pub const TH_BUTTON_DOWN: u16 = 1 << TH_BUTTON_DOWN_IDX;
pub const TH_BUTTON_LEFT: u16 = 1 << TH_BUTTON_LEFT_IDX;
pub const TH_BUTTON_RIGHT: u16 = 1 << TH_BUTTON_RIGHT_IDX;
pub const TH_BUTTON_SKIP: u16 = 1 << TH_BUTTON_SKIP_IDX;
pub const TH_BUTTON_Q: u16 = 1 << 9;
pub const TH_BUTTON_S: u16 = 1 << 10;
pub const TH_BUTTON_HOME: u16 = 1 << 11;
pub const TH_BUTTON_ENTER: u16 = 1 << 12;

pub const TH_BUTTON_UP_LEFT: u16 = TH_BUTTON_UP | TH_BUTTON_LEFT;
pub const TH_BUTTON_UP_RIGHT: u16 = TH_BUTTON_UP | TH_BUTTON_RIGHT;
pub const TH_BUTTON_DOWN_LEFT: u16 = TH_BUTTON_DOWN | TH_BUTTON_LEFT;
pub const TH_BUTTON_DOWN_RIGHT: u16 = TH_BUTTON_DOWN | TH_BUTTON_RIGHT;
pub const TH_BUTTON_DIRECTION: u16 = TH_BUTTON_DOWN | TH_BUTTON_RIGHT | TH_BUTTON_UP | TH_BUTTON_LEFT;
pub const TH_BUTTON_SELECTMENU: u16 = TH_BUTTON_ENTER | TH_BUTTON_SHOOT;
pub const TH_BUTTON_RETURNMENU: u16 = TH_BUTTON_MENU | TH_BUTTON_BOMB;
pub const TH_BUTTON_WRONG_CHEATCODE: u16 =
    TH_BUTTON_SHOOT | TH_BUTTON_BOMB | TH_BUTTON_MENU | TH_BUTTON_Q | TH_BUTTON_S | TH_BUTTON_ENTER;
pub const TH_BUTTON_ANY: u16 = 0xFFFF;

#[inline]
pub fn IS_PRESSED(key: u16) -> bool {
    unsafe { (g_CurFrameInput & key) != 0 }
}
#[inline]
pub fn WAS_PRESSED(key: u16) -> bool {
    IS_PRESSED(key) && unsafe { (g_CurFrameInput & key) != (g_PreviousFrameKeys & key) }
}
#[inline]
pub fn WAS_PRESSED_REPEATING(key: u16) -> bool {
    WAS_PRESSED(key) || (IS_PRESSED(key) && unsafe { g_IsEigthFrameInput != 0 })
}

/// 1.02+ controller mapping: button indices (`INVALID_BUTTON` = unbound).
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ControllerMapping {
    pub shootButton: ControllerButton,
    pub bombButton: ControllerButton,
    pub focusButton: ControllerButton,
    pub menuButton: ControllerButton,
    pub upButton: ControllerButton,
    pub downButton: ControllerButton,
    pub leftButton: ControllerButton,
    pub rightButton: ControllerButton,
    pub skipButton: ControllerButton,
}

impl ControllerMapping {
    pub const fn default_mapping() -> ControllerMapping {
        ControllerMapping {
            shootButton: 0,
            bombButton: 1,
            focusButton: 2,
            menuButton: 4,
            upButton: INVALID_BUTTON,
            downButton: INVALID_BUTTON,
            leftButton: INVALID_BUTTON,
            rightButton: INVALID_BUTTON,
            skipButton: 3,
        }
    }
}

pub static mut g_ControllerMapping: ControllerMapping = ControllerMapping::default_mapping();
pub static mut g_PreviousFrameKeys: u16 = 0;
pub static mut g_CurFrameInput: u16 = 0;
pub static mut g_IsEigthFrameInput: u16 = 0;
pub static mut g_CountFramesInputsWereHeld: u16 = 0;
pub static mut g_FocusTimer: u16 = 0;

pub mod Controller {
    use super::*;

    /// WinMM joystick probing is replaced by the web host (Gamepad API).
    pub unsafe fn GetJoystickCaps() -> u16 {
        0
    }

    /// The host already produces the final `TouhouButton` bitmask (keyboard +
    /// gamepad mapped exactly like the original keyboard layout).
    pub unsafe fn GetInput() -> u16 {
        host::input_buttons()
    }

    /// The host merges gamepad input into `GetInput`; nothing extra to do.
    pub unsafe fn GetControllerInput(buttons: u16) -> u16 {
        buttons
    }

    /// Returns a 128-byte buffer of DirectInput-style controller state
    /// (bit 7 of each byte = pressed). Only used for key rebinding.
    pub unsafe fn GetControllerState() -> *mut u8 {
        static mut g_ControllerData: [u8; 128] = [0u8; 128];
        let p = &raw mut g_ControllerData as *mut u8;
        core::ptr::write_bytes(p, 0, 128);
        p
    }

    pub unsafe fn ResetKeyboard() {}
}

// ---------------------------------------------------------------------------
// ZunMemory
// ---------------------------------------------------------------------------

/// Replaces `new`/`malloc` for game data. Raw allocations carry a 16-byte
/// header holding the original size so that `Free(ptr)` can rebuild the Layout.
pub struct ZunMemory {
    pub bRegistryInUse: BOOL,
}

const ZUN_MEM_HEADER: usize = 16;
const ZUN_MEM_ALIGN: usize = 16;

impl ZunMemory {
    pub const fn new() -> ZunMemory {
        ZunMemory { bRegistryInUse: FALSE }
    }

    pub fn Alloc(&mut self, size: i32) -> *mut u8 {
        let size = if size < 0 { 0 } else { size as usize };
        let total = size + ZUN_MEM_HEADER;
        let layout = match std::alloc::Layout::from_size_align(total, ZUN_MEM_ALIGN) {
            Ok(l) => l,
            Err(_) => return core::ptr::null_mut(),
        };
        unsafe {
            let raw = std::alloc::alloc(layout);
            if raw.is_null() {
                return core::ptr::null_mut();
            }
            *(raw as *mut usize) = size;
            raw.add(ZUN_MEM_HEADER)
        }
    }

    pub fn Free(&mut self, ptr: *mut u8) {
        if ptr.is_null() {
            return;
        }
        unsafe {
            let raw = ptr.sub(ZUN_MEM_HEADER);
            let size = *(raw as *const usize);
            let total = size + ZUN_MEM_HEADER;
            if let Ok(layout) = std::alloc::Layout::from_size_align(total, ZUN_MEM_ALIGN) {
                std::alloc::dealloc(raw, layout);
            }
        }
    }

    pub fn AddToRegistry(&mut self, ptr: *mut c_void, _size: usize, _name: &str) -> *mut c_void {
        ptr
    }

    pub fn RemoveFromRegistry(&mut self, _ptr: *mut c_void) {}
}

pub static mut g_ZunMemoryMgr: ZunMemory = ZunMemory::new();

/// `ZUN_ALLOC(size)`.
#[inline]
pub unsafe fn ZUN_ALLOC(size: usize) -> *mut u8 {
    g_ZunMemoryMgr.Alloc(size as i32)
}

/// `ZUN_FREE(ptr)`.
#[inline]
pub unsafe fn ZUN_FREE(ptr: *mut u8) {
    g_ZunMemoryMgr.Free(ptr);
}

// ---------------------------------------------------------------------------
// Rng
// ---------------------------------------------------------------------------

pub struct Rng {
    pub seed: u16,
    pub generationCount: u32,
}

impl Rng {
    pub const fn new() -> Rng {
        Rng { seed: 0, generationCount: 0 }
    }

    pub fn Initialize(&mut self, seed: u16) {
        self.seed = seed;
        self.generationCount = 0;
    }

    pub fn ResetGenerationCount(&mut self) {
        self.generationCount = 0;
    }

    pub fn GetSeed(&self) -> u16 {
        self.seed
    }

    pub fn GetRandomU16(&mut self) -> u16 {
        let a = ((self.seed as u32 ^ 0x9630).wrapping_sub(0x6553)) & 0xFFFF;
        self.seed = ((((a & 0xc000) >> 14) + a * 4) & 0xFFFF) as u16;
        self.generationCount = self.generationCount.wrapping_add(1);
        self.seed
    }

    pub fn GetRandomU32(&mut self) -> u32 {
        ((self.GetRandomU16() as u32) << 16) | self.GetRandomU16() as u32
    }

    pub fn GetRandomF32(&mut self) -> f32 {
        (self.GetRandomU32() as f32) / (0xFFFFFFFFu32 as f32)
    }

    pub fn GetRandomU16InRange(&mut self, range: u16) -> u16 {
        if range != 0 {
            self.GetRandomU16() % range
        } else {
            0
        }
    }

    pub fn GetRandomU32InRange(&mut self, range: u32) -> u32 {
        if range != 0 {
            self.GetRandomU32() % range
        } else {
            0
        }
    }

    pub fn GetRandomF32InRange(&mut self, range: f32) -> f32 {
        self.GetRandomF32() * range
    }
}

pub static mut g_Rng: Rng = Rng::new();

// ---------------------------------------------------------------------------
// FileSystem
// ---------------------------------------------------------------------------

pub static mut g_ReadFileSize: i32 = 0;
/// Points at `g_Supervisor.pbg3Archives[0]` (array of 16 archive pointers).
pub static mut g_Pbg3ArcList: *mut *mut Pbg3Archive = core::ptr::null_mut();

/// `EXTERNAL_FILE` — read from the host filesystem instead of the PBG3 archives.
pub const EXTERNAL_FILE: BOOL = TRUE;

pub mod FileSystem {
    use super::*;

    #[inline]
    fn basename(path: &str) -> &str {
        let mut name = path;
        if let Some(p) = name.rfind('\\') {
            name = &name[p + 1..];
        }
        if let Some(p) = name.rfind('/') {
            name = &name[p + 1..];
        }
        name
    }

    /// Port of `FileSystem::OpenPath` (1.02). Returned memory is owned by the
    /// caller and released with `ZUN_FREE` / `g_ZunMemoryMgr.Free`.
    pub unsafe fn OpenPath(filepath: &str, isExternalResource: BOOL) -> *mut u8 {
        let mut entryIdx: i32 = -1;
        let mut pbg3Idx: i32 = 0;
        let mut entryname: &str = filepath;

        if isExternalResource == 0 {
            entryname = basename(filepath);
            if !g_Pbg3ArcList.is_null() {
                pbg3Idx = 0;
                while pbg3Idx < 16 {
                    let arc = *g_Pbg3ArcList.offset(pbg3Idx as isize);
                    if !arc.is_null() {
                        entryIdx = (*arc).FindEntry(entryname);
                        if entryIdx >= 0 {
                            break;
                        }
                    }
                    pbg3Idx += 1;
                }
            }
            if entryIdx < 0 {
                return core::ptr::null_mut();
            }
        }

        if entryIdx >= 0 {
            let arc = *g_Pbg3ArcList.offset(pbg3Idx as isize);
            let data = (*arc).ReadDecompressEntry(entryIdx, entryname);
            g_ReadFileSize = (*arc).GetEntrySize(entryIdx);
            data
        } else {
            let handle = host::fs_open(filepath);
            if handle == 0 {
                return core::ptr::null_mut();
            }
            let fsize = host::fs_len(handle);
            let data = g_ZunMemoryMgr.Alloc(fsize as i32);
            if !data.is_null() {
                host::fs_read(handle, data, fsize);
            }
            host::fs_close(handle);
            g_ReadFileSize = fsize as i32;
            data
        }
    }

    /// Reads an external file even if an archive contains an entry of the same
    /// name (useful for user overrides such as `th06.cfg`).
    pub unsafe fn OpenExternal(filepath: &str) -> *mut u8 {
        OpenPath(filepath, EXTERNAL_FILE)
    }

    pub unsafe fn WriteDataToFile(path: &str, data: *const c_void, size: usize) -> i32 {
        let bytes = if size == 0 || data.is_null() {
            &[][..]
        } else {
            core::slice::from_raw_parts(data as *const u8, size)
        };
        let res = host::fs_write(path, bytes);
        if res < 0 {
            -1
        } else {
            0
        }
    }
}

// ---------------------------------------------------------------------------
// GameErrorContext
// ---------------------------------------------------------------------------

pub struct GameErrorContext {
    pub m_Buffer: [u8; 0x800],
    pub m_BufferEnd: usize,
    pub m_ShowMessageBox: i8,
}

impl GameErrorContext {
    pub const fn new() -> GameErrorContext {
        GameErrorContext { m_Buffer: [0u8; 0x800], m_BufferEnd: 0, m_ShowMessageBox: 0 }
    }

    pub fn ResetContext(&mut self) {
        self.m_BufferEnd = 0;
        self.m_Buffer[0] = 0;
    }

    fn append(&mut self, msg: &str) {
        let bytes = msg.as_bytes();
        if self.m_BufferEnd + bytes.len() < self.m_Buffer.len() - 1 {
            self.m_Buffer[self.m_BufferEnd..self.m_BufferEnd + bytes.len()].copy_from_slice(bytes);
            self.m_BufferEnd += bytes.len();
            self.m_Buffer[self.m_BufferEnd] = 0;
        }
    }

    /// Appends to the error log. Variadic arguments in the original are folded
    /// into `fmt` by the caller (`&format!(...)`).
    pub fn Log<'a>(&mut self, fmt: &'a str) -> &'a str {
        self.append(fmt);
        fmt
    }

    /// Same as `Log`, but also flags the message for the error dialog.
    pub fn Fatal<'a>(&mut self, fmt: &'a str) -> &'a str {
        self.append(fmt);
        self.m_ShowMessageBox = 1;
        fmt
    }

    /// Writes the accumulated log to `log.txt` and the browser console.
    pub fn Flush(&mut self) {
        if self.m_BufferEnd != 0 {
            self.Log("---------------------------------------------------------- \n");
            let text = String::from_utf8_lossy(&self.m_Buffer[..self.m_BufferEnd]).into_owned();
            host::log(&text);
            if self.m_ShowMessageBox != 0 {
                host::log_debug(&format!("FATAL: {}", text));
            }
            host::fs_write("log.txt", &self.m_Buffer[..self.m_BufferEnd]);
        }
    }
}

pub static mut g_GameErrorContext: GameErrorContext = GameErrorContext::new();

// ---------------------------------------------------------------------------
// CMyFont (t-pot font.cpp) — debug font; the web host draws text elsewhere.
// ---------------------------------------------------------------------------

pub struct CMyFont {
    pub m_lpFont: u32,
}

impl CMyFont {
    pub const fn new() -> CMyFont {
        CMyFont { m_lpFont: 0 }
    }

    pub fn Init(&mut self, _lpD3DDEV: *mut c_void, _w: i32, _h: i32) {}

    pub fn Print(&mut self, _str: &str, _x: i32, _y: i32, _color: u32) {}

    pub fn Clean(&mut self) {
        self.m_lpFont = 0;
    }
}

pub static mut g_CMyFonts: CMyFont = CMyFont::new();

// ---------------------------------------------------------------------------
// Math helpers from Global.cpp
// ---------------------------------------------------------------------------

pub fn ReduceAngleAdd(mut angle: f32, add: f32) -> f32 {
    let mut i: i32 = 0;
    angle += add;
    while angle > ZUN_PI {
        angle -= ZUN_2PI;
        if i > 16 {
            break;
        }
        i += 1;
    }
    while angle < -ZUN_PI {
        angle += ZUN_2PI;
        if i > 16 {
            break;
        }
        i += 1;
    }
    angle
}

/// `ReduceAngle(angle)` macro.
#[inline]
pub fn ReduceAngle(angle: f32) -> f32 {
    ReduceAngleAdd(angle, 0.0)
}

pub unsafe fn RotatePoint(outVector: *mut D3DXVECTOR3, point: *const D3DXVECTOR3, angle: f32) {
    let sinOut = angle.sin();
    let cosOut = angle.cos();
    (*outVector).x = cosOut * (*point).x + sinOut * (*point).y;
    (*outVector).y = cosOut * (*point).y - sinOut * (*point).x;
}

/// Initializes the global error context log header (C++ constructor side effect).
pub unsafe fn global_init() {
    g_GameErrorContext.ResetContext();
    g_GameErrorContext.m_ShowMessageBox = 0;
    g_GameErrorContext.Log(TH_ERR_LOGGER_START);
}
