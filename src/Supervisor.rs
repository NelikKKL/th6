//! Port of `Supervisor.hpp` + `Supervisor.cpp` (game state machine, config,
//! archive loading, music dispatch, frame timing, FPS counter) and the
//! `ZunTimer` methods that live in `Supervisor.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables, unused_assignments)]

use core::ffi::c_void;
use crate::BuildVersion::*;
use crate::Chain::*;
use crate::Global::*;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::{self, *};
use crate::host;
use crate::i18n::*;
use crate::pbg3::Pbg3Archive::Pbg3Archive;
use crate::SoundPlayer::g_SoundPlayer;
use crate::GameManager::{GameManager_CutChain, GameManager_RegisterChain};
use crate::MainMenu::MainMenu_RegisterChain;
use crate::ResultScreen::ResultScreen_RegisterChain;
use crate::MusicRoom::MusicRoom_RegisterChain;
use crate::Ending::Ending_RegisterChain;
use crate::ReplayManager::SaveReplay;

// ---------------------------------------------------------------------------
// Constants (Supervisor.hpp)
// ---------------------------------------------------------------------------

pub const GAME_WINDOW_WIDTH: i32 = 640;
pub const GAME_WINDOW_HEIGHT: i32 = 480;

pub const GAME_REGION_POS_X: f32 = 32.0;
pub const GAME_REGION_POS_Y: f32 = 16.0;
pub const GAME_REGION_WIDTH: f32 = 384.0;
pub const GAME_REGION_HEIGHT: f32 = 448.0;
pub const GAME_REGION_POS_RIGHT: f32 = GAME_REGION_POS_X + GAME_REGION_WIDTH;
pub const GAME_REGION_POS_BOTTOM: f32 = GAME_REGION_POS_Y + GAME_REGION_HEIGHT;
pub const GAME_REGION_LEFT: f32 = 0.0;
pub const GAME_REGION_TOP: f32 = 0.0;
pub const GAME_REGION_RIGHT: f32 = GAME_REGION_LEFT + GAME_REGION_WIDTH;
pub const GAME_REGION_BOTTOM: f32 = GAME_REGION_TOP + GAME_REGION_HEIGHT;
pub const GAME_REGION_CENTER_X: f32 = (GAME_REGION_RIGHT - GAME_REGION_LEFT) / 2.0;
pub const GAME_REGION_CENTER_Y: f32 = (GAME_REGION_BOTTOM - GAME_REGION_TOP) / 2.0;

pub const DEFAULT_LIFE_COUNT: u8 = 2;
pub const DEFAULT_BOMB_COUNT: u8 = 3;

/// `CONFIG_VERSION` / `REPLAY_VERSION` for 1.02h: both are `GAME_VERSION` (0x102).
pub const CONFIG_VERSION: i32 = GAME_VERSION as i32;
pub const REPLAY_VERSION: i32 = GAME_VERSION as i32;

// MusicMode
pub const OFF: u8 = 0; // NOTE: name collides with nothing in our modules; use Supervisor::OFF explicitly if needed
pub const WAV: u8 = 1;
pub const MIDI: u8 = 2;

pub const IN_PBG3_INDEX: usize = 0;
pub const MD_PBG3_INDEX: usize = 1;
pub const ST_PBG3_INDEX: usize = 2;
pub const TL_PBG3_INDEX: usize = 3;
pub const CM_PBG3_INDEX: usize = 4;
pub const ED_PBG3_INDEX: usize = 5;

pub type Pbg3ArchiveName = [u8; 32];

// SupervisorState
pub const SUPERVISOR_STATE_INIT: i32 = 0;
pub const SUPERVISOR_STATE_MAINMENU: i32 = 1;
pub const SUPERVISOR_STATE_GAMEMANAGER: i32 = 2;
pub const SUPERVISOR_STATE_NEXT_STAGE: i32 = 3;
pub const SUPERVISOR_STATE_EXITSUCCESS: i32 = 4;
pub const SUPERVISOR_STATE_EXITERROR: i32 = 5;
pub const SUPERVISOR_STATE_RESULTSCREEN: i32 = 6;
pub const SUPERVISOR_STATE_RESULTSCREEN_FROMGAME: i32 = 7;
pub const SUPERVISOR_STATE_MAINMENU_REPLAY: i32 = 8;
pub const SUPERVISOR_STATE_MUSICROOM: i32 = 9;
pub const SUPERVISOR_STATE_ENDING: i32 = 10;

// Difficulty values (th06.hpp)
pub const EASY: u8 = 0;
pub const NORMAL: u8 = 1;
pub const HARD: u8 = 2;
pub const LUNATIC: u8 = 3;
pub const EXTRA: u8 = 4;

// ---------------------------------------------------------------------------
// GameConfigOpts / GameConfiguration
// ---------------------------------------------------------------------------

/// The 1.02h config bitfield `opts` (12 bits used, rest zero) stored as a u32.
/// Fields are exposed as plain `u32` so ported conditions read the same as C++.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct GameConfigOpts {
    pub useSwTextureBlending: u32,
    pub dontUseVertexBuf: u32,
    pub force16bitColorMode: u32,
    pub clearBackBufferOnRefresh: u32,
    pub displayMinimumGraphics: u32,
    pub suppressUseOfGoroudShading: u32,
    pub disableDepthTest: u32,
    pub force60Fps: u32,
    pub disableColorCompositing: u32,
    pub referenceRasterizerMode: u32,
    pub disableFog: u32,
    pub dontUseDirectInput: u32,
}

impl GameConfigOpts {
    pub const fn zeroed() -> Self {
        GameConfigOpts {
            useSwTextureBlending: 0,
            dontUseVertexBuf: 0,
            force16bitColorMode: 0,
            clearBackBufferOnRefresh: 0,
            displayMinimumGraphics: 0,
            suppressUseOfGoroudShading: 0,
            disableDepthTest: 0,
            force60Fps: 0,
            disableColorCompositing: 0,
            referenceRasterizerMode: 0,
            disableFog: 0,
            dontUseDirectInput: 0,
        }
    }

    pub fn to_bits(&self) -> u32 {
        (self.useSwTextureBlending & 1)
            | ((self.dontUseVertexBuf & 1) << 1)
            | ((self.force16bitColorMode & 1) << 2)
            | ((self.clearBackBufferOnRefresh & 1) << 3)
            | ((self.displayMinimumGraphics & 1) << 4)
            | ((self.suppressUseOfGoroudShading & 1) << 5)
            | ((self.disableDepthTest & 1) << 6)
            | ((self.force60Fps & 1) << 7)
            | ((self.disableColorCompositing & 1) << 8)
            | ((self.referenceRasterizerMode & 1) << 9)
            | ((self.disableFog & 1) << 10)
            | ((self.dontUseDirectInput & 1) << 11)
    }

    pub fn from_bits(b: u32) -> Self {
        GameConfigOpts {
            useSwTextureBlending: b & 1,
            dontUseVertexBuf: (b >> 1) & 1,
            force16bitColorMode: (b >> 2) & 1,
            clearBackBufferOnRefresh: (b >> 3) & 1,
            displayMinimumGraphics: (b >> 4) & 1,
            suppressUseOfGoroudShading: (b >> 5) & 1,
            disableDepthTest: (b >> 6) & 1,
            force60Fps: (b >> 7) & 1,
            disableColorCompositing: (b >> 8) & 1,
            referenceRasterizerMode: (b >> 9) & 1,
            disableFog: (b >> 10) & 1,
            dontUseDirectInput: (b >> 11) & 1,
        }
    }
}

/// On-disk `GameConfiguration` (1.02h): 0x38 bytes, little-endian.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct GameConfiguration {
    pub controllerMapping: ControllerMapping,
    pub version: i32,
    pub lifeCount: u8,
    pub bombCount: u8,
    pub colorMode16bit: u8,
    pub musicMode: u8,
    pub playSounds: u8,
    pub defaultDifficulty: u8,
    pub windowed: u8,
    pub frameskipConfig: u8,
    pub padXAxis: i16,
    pub padYAxis: i16,
    pub opts: GameConfigOpts,
}

pub const GAME_CONFIGURATION_SIZE: usize = 0x38;

impl GameConfiguration {
    pub const fn zeroed() -> Self {
        GameConfiguration {
            controllerMapping: ControllerMapping::default_mapping(),
            version: 0,
            lifeCount: 0,
            bombCount: 0,
            colorMode16bit: 0,
            musicMode: 0,
            playSounds: 0,
            defaultDifficulty: 0,
            windowed: 0,
            frameskipConfig: 0,
            padXAxis: 0,
            padYAxis: 0,
            opts: GameConfigOpts::zeroed(),
        }
    }

    /// Replaces the C++ POD copy `cfg = *data`.
    pub fn from_bytes(b: &[u8]) -> GameConfiguration {
        let mut c = GameConfiguration::zeroed();
        if b.len() < GAME_CONFIGURATION_SIZE {
            return c;
        }
        let r16 = |o: usize| i16::from_le_bytes([b[o], b[o + 1]]);
        let r32 = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        c.controllerMapping = ControllerMapping {
            shootButton: r16(0),
            bombButton: r16(2),
            focusButton: r16(4),
            menuButton: r16(6),
            upButton: r16(8),
            downButton: r16(10),
            leftButton: r16(12),
            rightButton: r16(14),
            skipButton: r16(16),
        };
        c.version = r32(0x14);
        c.lifeCount = b[0x18];
        c.bombCount = b[0x19];
        c.colorMode16bit = b[0x1a];
        c.musicMode = b[0x1b];
        c.playSounds = b[0x1c];
        c.defaultDifficulty = b[0x1d];
        c.windowed = b[0x1e];
        c.frameskipConfig = b[0x1f];
        c.padXAxis = r16(0x20);
        c.padYAxis = r16(0x22);
        c.opts = GameConfigOpts::from_bits(r32(0x34) as u32);
        c
    }

    /// Replaces `FileSystem::WriteDataToFile(path, &cfg, sizeof(GameConfiguration))`.
    pub fn to_bytes(&self) -> [u8; GAME_CONFIGURATION_SIZE] {
        let mut b = [0u8; GAME_CONFIGURATION_SIZE];
        let w16 = |b: &mut [u8; GAME_CONFIGURATION_SIZE], o: usize, v: i16| {
            b[o..o + 2].copy_from_slice(&v.to_le_bytes());
        };
        w16(&mut b, 0, self.controllerMapping.shootButton);
        w16(&mut b, 2, self.controllerMapping.bombButton);
        w16(&mut b, 4, self.controllerMapping.focusButton);
        w16(&mut b, 6, self.controllerMapping.menuButton);
        w16(&mut b, 8, self.controllerMapping.upButton);
        w16(&mut b, 10, self.controllerMapping.downButton);
        w16(&mut b, 12, self.controllerMapping.leftButton);
        w16(&mut b, 14, self.controllerMapping.rightButton);
        w16(&mut b, 16, self.controllerMapping.skipButton);
        b[0x14..0x18].copy_from_slice(&self.version.to_le_bytes());
        b[0x18] = self.lifeCount;
        b[0x19] = self.bombCount;
        b[0x1a] = self.colorMode16bit;
        b[0x1b] = self.musicMode;
        b[0x1c] = self.playSounds;
        b[0x1d] = self.defaultDifficulty;
        b[0x1e] = self.windowed;
        b[0x1f] = self.frameskipConfig;
        w16(&mut b, 0x20, self.padXAxis);
        w16(&mut b, 0x22, self.padYAxis);
        b[0x34..0x38].copy_from_slice(&self.opts.to_bits().to_le_bytes());
        b
    }
}

// ---------------------------------------------------------------------------
// Supervisor struct
// ---------------------------------------------------------------------------

pub struct Supervisor {
    // Win32/DirectInput handles: opaque on the web host (unused by game logic).
    pub hInstance: *mut c_void,
    pub d3dIface: LPDIRECT3D8,
    pub d3dDevice: LPDIRECT3DDEVICE8,
    pub dinputIface: *mut c_void,
    pub keyboard: *mut c_void,
    pub controller: *mut c_void,
    pub hwndGameWindow: *mut c_void,

    pub viewMatrix: D3DXMATRIX,
    pub projectionMatrix: D3DXMATRIX,
    pub viewport: D3DVIEWPORT8,
    pub presentParameters: D3DPRESENT_PARAMETERS,
    pub cfg: GameConfiguration,
    pub defaultConfig: GameConfiguration,

    pub calcCount: i32,
    pub wantedState: i32,
    pub curState: i32,
    pub prevState: i32,
    pub forceRedrawFrames: i32,
    pub isInEnding: BOOL,
    pub vsyncEnabled: BOOL,
    pub lastFrameTime: i32,
    pub gameSpeed: f32,
    pub framerateMultiplier: f32,

    pub midiOutput: *mut crate::MidiOutput::MidiOutput,

    pub effectiveTotalFrameTime: f32,
    pub targetTotalFrameTime: f32,

    pub pbg3Archives: [*mut Pbg3Archive; 16],
    pub pbg3ArchiveNames: [Pbg3ArchiveName; 16],

    pub hasD3dHardwareVertexProcessing: u8,
    pub lockableBackbuffer: u8,
    pub colorMode16Bits: u8,

    pub startupTimeBeforeMenuMusic: u32,
    pub d3dCaps: D3DCAPS8,
}

impl Supervisor {
    pub const fn new() -> Supervisor {
        Supervisor {
            hInstance: core::ptr::null_mut(),
            d3dIface: core::ptr::null_mut(),
            d3dDevice: core::ptr::null_mut(),
            dinputIface: core::ptr::null_mut(),
            keyboard: core::ptr::null_mut(),
            controller: core::ptr::null_mut(),
            hwndGameWindow: core::ptr::null_mut(),
            viewMatrix: D3DXMATRIX::zero(),
            projectionMatrix: D3DXMATRIX::zero(),
            viewport: D3DVIEWPORT8 { X: 0, Y: 0, Width: 640, Height: 480, MinZ: 0.0, MaxZ: 1.0 },
            presentParameters: unsafe { core::mem::zeroed() },
            cfg: GameConfiguration::zeroed(),
            defaultConfig: GameConfiguration::zeroed(),
            calcCount: 0,
            wantedState: 0,
            curState: 0,
            prevState: 0,
            forceRedrawFrames: 0,
            isInEnding: 0,
            vsyncEnabled: 0,
            lastFrameTime: 0,
            gameSpeed: 0.0,
            framerateMultiplier: 0.0,
            midiOutput: core::ptr::null_mut(),
            effectiveTotalFrameTime: 0.0,
            targetTotalFrameTime: 0.0,
            pbg3Archives: [core::ptr::null_mut(); 16],
            pbg3ArchiveNames: [[0u8; 32]; 16],
            hasD3dHardwareVertexProcessing: 0,
            lockableBackbuffer: 0,
            colorMode16Bits: 0,
            startupTimeBeforeMenuMusic: 0,
            d3dCaps: unsafe { core::mem::zeroed() },
        }
    }

    // --- inline flags from Supervisor.hpp -----------------------------------

    #[inline]
    pub fn IsForced60Fps(&self) -> BOOL {
        self.cfg.opts.force60Fps as BOOL
    }
    #[inline]
    pub fn IsReferenceRasterizerMode(&self) -> BOOL {
        self.cfg.opts.referenceRasterizerMode as BOOL
    }
    #[inline]
    pub fn IsFogDisabled(&self) -> BOOL {
        self.cfg.opts.disableFog as BOOL
    }
    #[inline]
    pub fn IsShadingDisabled(&self) -> BOOL {
        self.cfg.opts.suppressUseOfGoroudShading as BOOL
    }
    #[inline]
    pub fn IsVertexBufferDisabled(&self) -> BOOL {
        self.cfg.opts.dontUseVertexBuf as BOOL
    }
    #[inline]
    pub fn Is16bitColorMode(&self) -> BOOL {
        self.cfg.opts.force16bitColorMode as BOOL
    }
    #[inline]
    pub fn IsMinimumGraphicsMode(&self) -> BOOL {
        self.cfg.opts.displayMinimumGraphics as BOOL
    }
    #[inline]
    pub fn IsDepthTestDisabled(&self) -> BOOL {
        self.cfg.opts.disableDepthTest as BOOL
    }
    #[inline]
    pub fn IsColorCompositingDisabled(&self) -> BOOL {
        self.cfg.opts.disableColorCompositing as BOOL
    }
    #[inline]
    pub fn IsDInputDisabled(&self) -> BOOL {
        self.cfg.opts.dontUseDirectInput as BOOL
    }
    #[inline]
    pub fn ShouldForceBackbufferClear(&self) -> BOOL {
        (self.cfg.opts.clearBackBufferOnRefresh | self.cfg.opts.displayMinimumGraphics) as BOOL
    }
    #[inline]
    pub fn IsSoftwareTexturing(&self) -> BOOL {
        (self.cfg.opts.disableColorCompositing | self.cfg.opts.useSwTextureBlending) as BOOL
    }
    #[inline]
    pub fn IsHardwareBlendingDisabled(&self) -> BOOL {
        self.cfg.opts.useSwTextureBlending as BOOL
    }
    #[inline]
    pub fn ShouldRunAt60Fps(&self) -> BOOL {
        (self.IsForced60Fps() != 0 && self.vsyncEnabled != 0) as BOOL
    }
    #[inline]
    pub fn IsWindowed(&self) -> BOOL {
        self.cfg.windowed as BOOL
    }
    #[inline]
    pub fn IsNotLoadingNextStage(&self) -> BOOL {
        (self.curState != SUPERVISOR_STATE_NEXT_STAGE) as BOOL
    }

    // --- methods ported from Supervisor.cpp ---------------------------------

    /// `Supervisor::TickTimer` — advances a frame counter/sub-frame pair
    /// according to the current speed multipliers.
    pub fn TickTimer(&mut self, frames: &mut i32, subframes: &mut f32) {
        if self.framerateMultiplier <= 0.99 {
            *subframes += self.gameSpeed;
            if *subframes >= 1.0 {
                *frames += 1;
                *subframes -= 1.0;
            }
        } else {
            *frames += 1;
        }
    }

    pub unsafe fn ReleasePbg3(&mut self, pbg3FileIdx: usize) {
        if self.pbg3Archives[pbg3FileIdx].is_null() {
            return;
        }
        let arc = self.pbg3Archives[pbg3FileIdx];
        (*arc).Release();
        drop(Box::from_raw(arc));
        self.pbg3Archives[pbg3FileIdx] = core::ptr::null_mut();
    }

    pub unsafe fn LoadPbg3(&mut self, pbg3FileIdx: usize, filename: &str) -> BOOL {
        let same = !self.pbg3Archives[pbg3FileIdx].is_null()
            && cstr_array_eq(&self.pbg3ArchiveNames[pbg3FileIdx], filename);
        if !same {
            self.ReleasePbg3(pbg3FileIdx);
            self.pbg3Archives[pbg3FileIdx] = Box::into_raw(Box::new(Pbg3Archive::new()));
            crate::DebugPrint::DebugPrint(&format!("{} open ...\n", filename));
            let arc = self.pbg3Archives[pbg3FileIdx];
            if (*arc).Load(filename) != 0 {
                set_cstr_array(&mut self.pbg3ArchiveNames[pbg3FileIdx], filename);
                let verPath = format!("ver{:04x}.dat", GAME_VERSION);
                let res = (*arc).FindEntry(&verPath);
                if res < 0 {
                    g_GameErrorContext.Fatal(TH_ERR_WRONG_DATA_VERSION);
                    return TRUE;
                }
            } else {
                drop(Box::from_raw(arc));
                self.pbg3Archives[pbg3FileIdx] = core::ptr::null_mut();
            }
        }
        FALSE
    }

    unsafe fn set_default_cfg(&mut self) {
        let cfg = &mut self.cfg;
        cfg.lifeCount = DEFAULT_LIFE_COUNT;
        cfg.bombCount = DEFAULT_BOMB_COUNT;
        cfg.colorMode16bit = 0xff;
        cfg.version = CONFIG_VERSION;
        cfg.padXAxis = 600;
        cfg.padYAxis = 600;
        let hasWav = host::fs_exists("bgm/th06_01.wav");
        if hasWav {
            cfg.musicMode = WAV;
        } else {
            cfg.musicMode = MIDI;
            crate::DebugPrint::DebugPrint(TH_ERR_NO_WAVE_FILE);
        }
        cfg.playSounds = 1;
        cfg.defaultDifficulty = NORMAL;
        cfg.windowed = 0;
        cfg.frameskipConfig = 0;
        cfg.controllerMapping = g_ControllerMapping;
    }

    /// `Supervisor::LoadConfig`.
    pub unsafe fn LoadConfig(&mut self, path: &str) -> ZunResult {
        self.cfg = GameConfiguration::zeroed();
        self.cfg.opts.useSwTextureBlending = 1;

        let data = FileSystem::OpenPath(path, EXTERNAL_FILE);
        if data.is_null() {
            self.set_default_cfg();
            g_GameErrorContext.Log(TH_ERR_CONFIG_NOT_FOUND);
        } else {
            let bytes = core::slice::from_raw_parts(data, g_ReadFileSize as usize);
            self.cfg = GameConfiguration::from_bytes(bytes);
            let cfg = &self.cfg;
            if cfg.lifeCount >= 5
                || cfg.bombCount >= 4
                || cfg.colorMode16bit >= 2
                || cfg.musicMode >= 3
                || cfg.defaultDifficulty >= 5
                || cfg.playSounds >= 2
                || cfg.windowed >= 2
                || cfg.frameskipConfig >= 3
                || cfg.version != CONFIG_VERSION
                || g_ReadFileSize != GAME_CONFIGURATION_SIZE as i32
            {
                let optsBackup = self.cfg.opts;
                self.set_default_cfg();
                let _ = optsBackup;
                self.cfg.opts = GameConfigOpts::zeroed();
                self.cfg.opts.useSwTextureBlending = 1;
                g_GameErrorContext.Log(TH_ERR_CONFIG_CORRUPTED);
            }
            g_ControllerMapping = self.cfg.controllerMapping;
            ZUN_FREE(data);
        }

        if self.cfg.opts.dontUseVertexBuf != 0 {
            g_GameErrorContext.Log(TH_ERR_NO_VERTEX_BUFFER);
        }
        if self.cfg.opts.disableFog != 0 {
            g_GameErrorContext.Log(TH_ERR_NO_FOG);
        }
        if self.cfg.opts.force16bitColorMode != 0 {
            g_GameErrorContext.Log(TH_ERR_USE_16BIT_TEXTURES);
        }
        if self.ShouldForceBackbufferClear() != 0 {
            g_GameErrorContext.Log(TH_ERR_FORCE_BACKBUFFER_CLEAR);
        }
        if self.cfg.opts.displayMinimumGraphics != 0 {
            g_GameErrorContext.Log(TH_ERR_DONT_RENDER_ITEMS);
        }
        if self.cfg.opts.suppressUseOfGoroudShading != 0 {
            g_GameErrorContext.Log(TH_ERR_NO_GOURAUD_SHADING);
        }
        if self.cfg.opts.disableDepthTest != 0 {
            g_GameErrorContext.Log(TH_ERR_NO_DEPTH_TESTING);
        }
        if self.cfg.opts.force60Fps != 0 {
            g_GameErrorContext.Log(TH_ERR_FORCE_60FPS_MODE);
            self.vsyncEnabled = 0;
        }
        if self.cfg.opts.disableColorCompositing != 0 {
            g_GameErrorContext.Log(TH_ERR_NO_TEXTURE_COLOR_COMPOSITING);
        }
        // NOTE: the decompilation checks disableColorCompositing twice (a known
        // quirk of the original source); preserved verbatim.
        if self.cfg.opts.disableColorCompositing != 0 {
            g_GameErrorContext.Log(TH_ERR_LAUNCH_WINDOWED);
        }
        if self.cfg.opts.referenceRasterizerMode != 0 {
            g_GameErrorContext.Log(TH_ERR_FORCE_REFERENCE_RASTERIZER);
        }
        if self.cfg.opts.dontUseDirectInput != 0 {
            g_GameErrorContext.Log(TH_ERR_DO_NOT_USE_DIRECTINPUT);
        }
        let bytes = self.cfg.to_bytes();
        if FileSystem::WriteDataToFile(path, bytes.as_ptr() as *const c_void, bytes.len()) != 0 {
            g_GameErrorContext.Fatal(&crate::th_fmt!(TH_ERR_FILE_CANNOT_BE_EXPORTED, path));
            g_GameErrorContext.Fatal(TH_ERR_FOLDER_HAS_WRITE_PROTECT_OR_DISK_FULL);
            return ZUN_ERROR;
        }
        ZUN_SUCCESS
    }

    /// `Supervisor::ReadMidiFile` (note the inverted-looking return values are
    /// kept from the original).
    pub unsafe fn ReadMidiFile(&mut self, midiFileIdx: u32, path: &str) -> BOOL {
        if g_Supervisor.cfg.musicMode == MIDI {
            if !g_Supervisor.midiOutput.is_null() {
                (*g_Supervisor.midiOutput).ReadFileData(midiFileIdx, path);
            }
            return FALSE;
        }
        TRUE
    }

    /// `Supervisor::PlayMidiFile`.
    pub unsafe fn PlayMidiFile(&mut self, midiFileIdx: i32) -> BOOL {
        if g_Supervisor.cfg.musicMode == MIDI {
            if !g_Supervisor.midiOutput.is_null() {
                (*g_Supervisor.midiOutput).PlayFile(midiFileIdx);
            }
            return FALSE;
        }
        TRUE
    }

    /// `Supervisor::SetupMidiPlayback`: a no-op body in the original, only the
    /// mode validation remains.
    pub unsafe fn SetupMidiPlayback(&mut self, _path: &str) -> ZunResult {
        if g_Supervisor.cfg.musicMode == MIDI {
        } else if g_Supervisor.cfg.musicMode == WAV {
        } else {
            return ZUN_ERROR;
        }
        ZUN_SUCCESS
    }

    /// `Supervisor::PlayAudio`: music mode dispatch. MIDI goes to `midiOutput`;
    /// WAV loads the `.wav` + optional `.pos` loop markers into `g_SoundPlayer`.
    pub unsafe fn PlayAudio(&mut self, path: &str) -> ZunResult {
        if g_Supervisor.cfg.musicMode == MIDI {
            if !g_Supervisor.midiOutput.is_null() {
                (*g_Supervisor.midiOutput).LoadAndPlay(path);
            }
        } else if g_Supervisor.cfg.musicMode == WAV {
            let (wavPath, posPath) = {
                let dot = path.rfind('.').unwrap_or(path.len());
                let stem = if dot < path.len() { &path[..dot] } else { path };
                (format!("{}.wav", stem), format!("{}.pos", stem))
            };
            g_SoundPlayer.LoadWav(&wavPath);
            if g_SoundPlayer.LoadPos(&posPath) < ZUN_SUCCESS {
                g_SoundPlayer.PlayBGM(FALSE);
            } else {
                g_SoundPlayer.PlayBGM(TRUE);
            }
        } else {
            return ZUN_ERROR;
        }
        ZUN_SUCCESS
    }

    /// `Supervisor::StopAudio`.
    pub unsafe fn StopAudio(&mut self) -> ZunResult {
        if g_Supervisor.cfg.musicMode == MIDI {
            if !g_Supervisor.midiOutput.is_null() {
                (*g_Supervisor.midiOutput).StopPlayback();
            }
        } else if g_Supervisor.cfg.musicMode == WAV {
            g_SoundPlayer.StopBGM();
        } else {
            return ZUN_ERROR;
        }
        ZUN_SUCCESS
    }

    /// `Supervisor::FadeOutMusic`.
    pub unsafe fn FadeOutMusic(&mut self, fadeOutSeconds: f32) -> ZunResult {
        if g_Supervisor.cfg.musicMode == MIDI {
            if !g_Supervisor.midiOutput.is_null() {
                (*g_Supervisor.midiOutput).SetFadeOut(1000.0 * fadeOutSeconds);
            }
        } else if g_Supervisor.cfg.musicMode == WAV {
            if self.gameSpeed == 0.0 {
                g_SoundPlayer.FadeOut(fadeOutSeconds);
            } else if self.gameSpeed > 1.0 {
                g_SoundPlayer.FadeOut(fadeOutSeconds);
            } else {
                g_SoundPlayer.FadeOut(fadeOutSeconds / self.gameSpeed);
            }
        } else {
            return ZUN_ERROR;
        }
        ZUN_SUCCESS
    }
}

fn cstr_array_eq(arr: &Pbg3ArchiveName, s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < arr.len() {
        let a = arr[i];
        let b = if i < bytes.len() { bytes[i] } else { 0 };
        if a != b {
            return false;
        }
        if a == 0 {
            return true;
        }
        i += 1;
    }
    bytes.len() == arr.len()
}

fn set_cstr_array(arr: &mut Pbg3ArchiveName, s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(arr.len() - 1);
    arr[..n].copy_from_slice(&bytes[..n]);
    arr[n] = 0;
}

impl Default for Supervisor {
    fn default() -> Self {
        Supervisor::new()
    }
}

pub static mut g_Supervisor: Supervisor = Supervisor::new();

// ---------------------------------------------------------------------------
// Calc / draw callbacks
// ---------------------------------------------------------------------------

pub unsafe extern "C" fn Supervisor_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let s = arg as *mut Supervisor;

    g_SoundPlayer.UpdateFades();
    g_PreviousFrameKeys = g_CurFrameInput;
    g_CurFrameInput = Controller::GetInput();
    g_IsEigthFrameInput = 0;
    if g_PreviousFrameKeys == g_CurFrameInput {
        if g_CountFramesInputsWereHeld >= 30 {
            if g_CountFramesInputsWereHeld % 8 == 0 {
                g_IsEigthFrameInput = 1;
            }
            if g_CountFramesInputsWereHeld >= 38 {
                g_CountFramesInputsWereHeld = 30;
            }
        }
        g_CountFramesInputsWereHeld = g_CountFramesInputsWereHeld.wrapping_add(1);
    } else {
        g_CountFramesInputsWereHeld = 0;
    }

    if (*s).wantedState != (*s).curState {
        (*s).prevState = (*s).wantedState;
        let mut reinit_mainmenu = false;
        let mut return_to_menu = false;

        match (*s).wantedState {
            SUPERVISOR_STATE_INIT => {
                reinit_mainmenu = true;
            }
            SUPERVISOR_STATE_MAINMENU => match (*s).curState {
                SUPERVISOR_STATE_EXITSUCCESS => return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS,
                SUPERVISOR_STATE_GAMEMANAGER => {
                    if GameManager_RegisterChain() != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                SUPERVISOR_STATE_EXITERROR => return CHAIN_CALLBACK_RESULT_EXIT_GAME_ERROR,
                SUPERVISOR_STATE_RESULTSCREEN => {
                    if ResultScreen_RegisterChain(false) != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                SUPERVISOR_STATE_MUSICROOM => {
                    if MusicRoom_RegisterChain() != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                SUPERVISOR_STATE_ENDING => {
                    GameManager_CutChain();
                    if Ending_RegisterChain() != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                _ => {}
            },
            SUPERVISOR_STATE_RESULTSCREEN => match (*s).curState {
                SUPERVISOR_STATE_EXITSUCCESS => return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS,
                SUPERVISOR_STATE_MAINMENU => {
                    (*s).curState = SUPERVISOR_STATE_INIT;
                    reinit_mainmenu = true;
                }
                _ => {}
            },
            SUPERVISOR_STATE_GAMEMANAGER => match (*s).curState {
                SUPERVISOR_STATE_EXITSUCCESS => return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS,
                SUPERVISOR_STATE_MAINMENU => {
                    return_to_menu = true;
                }
                SUPERVISOR_STATE_RESULTSCREEN_FROMGAME => {
                    GameManager_CutChain();
                    if ResultScreen_RegisterChain(true) != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                SUPERVISOR_STATE_NEXT_STAGE => {
                    GameManager_CutChain();
                    if GameManager_RegisterChain() != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                    if (*s).curState == SUPERVISOR_STATE_MAINMENU {
                        return_to_menu = true;
                    } else {
                        (*s).curState = SUPERVISOR_STATE_GAMEMANAGER;
                    }
                }
                SUPERVISOR_STATE_MAINMENU_REPLAY => {
                    GameManager_CutChain();
                    (*s).curState = SUPERVISOR_STATE_INIT;
                    SaveReplay(None, None);
                    (*s).curState = SUPERVISOR_STATE_MAINMENU;
                    dx::dev().ResourceManagerDiscardBytes(0);
                    if MainMenu_RegisterChain(TRUE) != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                10 => {
                    // SUPERVISOR_STATE_ENDING, kept as a numeric case like the original.
                    GameManager_CutChain();
                    if Ending_RegisterChain() != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                _ => {}
            },
            SUPERVISOR_STATE_RESULTSCREEN_FROMGAME => match (*s).curState {
                SUPERVISOR_STATE_EXITSUCCESS => {
                    SaveReplay(None, None);
                    return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                }
                SUPERVISOR_STATE_MAINMENU => {
                    (*s).curState = SUPERVISOR_STATE_INIT;
                    SaveReplay(None, None);
                    reinit_mainmenu = true;
                }
                _ => {}
            },
            SUPERVISOR_STATE_MUSICROOM => match (*s).curState {
                SUPERVISOR_STATE_EXITSUCCESS => return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS,
                SUPERVISOR_STATE_MAINMENU => {
                    (*s).curState = SUPERVISOR_STATE_INIT;
                    reinit_mainmenu = true;
                }
                _ => {}
            },
            SUPERVISOR_STATE_ENDING => match (*s).curState {
                SUPERVISOR_STATE_EXITSUCCESS => return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS,
                SUPERVISOR_STATE_MAINMENU => {
                    (*s).curState = SUPERVISOR_STATE_INIT;
                    reinit_mainmenu = true;
                }
                SUPERVISOR_STATE_RESULTSCREEN_FROMGAME => {
                    if ResultScreen_RegisterChain(true) != ZUN_SUCCESS {
                        return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
                    }
                }
                _ => {}
            },
            _ => {}
        }

        if return_to_menu {
            // RETURN_TO_MENU_FROM_GAME:
            GameManager_CutChain();
            (*s).curState = SUPERVISOR_STATE_INIT;
            SaveReplay(None, None);
            reinit_mainmenu = true;
        }
        if reinit_mainmenu {
            // REINIT_MAINMENU:
            (*s).curState = SUPERVISOR_STATE_MAINMENU;
            dx::dev().ResourceManagerDiscardBytes(0);
            if MainMenu_RegisterChain(FALSE) != ZUN_SUCCESS {
                return CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS;
            }
        }

        g_CurFrameInput = 0;
        g_PreviousFrameKeys = 0;
        g_IsEigthFrameInput = 0;
    }

    (*s).wantedState = (*s).curState;
    (*s).calcCount += 1;
    CHAIN_CALLBACK_RESULT_CONTINUE
}

pub unsafe extern "C" fn Supervisor_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let _s = arg as *mut Supervisor;
    let anm = &mut *crate::AnmManager::g_AnmManager;
    anm.ClearVertexShader();
    anm.ClearSprite();
    anm.ClearTexture();
    anm.ClearColorOp();
    anm.ClearBlendMode();
    anm.ClearZWrite();

    DrawFpsCounter();
    CHAIN_CALLBACK_RESULT_CONTINUE
}

/// `SetupDInput`: on the web host keyboard/gamepad input is handled by
/// `web/js/input.js`; the original DirectInput setup is reported as
/// initialized so the game proceeds normally.
unsafe fn SetupDInput(_supervisor: *mut Supervisor) -> ZunResult {
    if (*_supervisor).IsDInputDisabled() != 0 {
        return ZUN_ERROR;
    }
    g_GameErrorContext.Log(TH_ERR_DIRECTINPUT_INITIALIZED);
    ZUN_SUCCESS
}

pub unsafe extern "C" fn Supervisor_AddedCallback(arg: *mut c_void) -> ZunResult {
    let s = arg as *mut Supervisor;

    for i in 0..16 {
        (*s).pbg3Archives[i] = core::ptr::null_mut();
    }

    g_Pbg3ArcList = (*s).pbg3Archives.as_mut_ptr();
    if (*s).LoadPbg3(IN_PBG3_INDEX, TH_IN_DAT_FILE) != 0 {
        return ZUN_ERROR;
    }

    let anm_mgr = &mut *crate::AnmManager::g_AnmManager;
    anm_mgr.LoadSurface(0, "data/title/th06logo.jpg");
    anm_mgr.CopySurfaceToBackBuffer(0, 0, 0, 0, 0);
    let dev = dx::dev();
    if FAILED(dev.Present(core::ptr::null(), core::ptr::null(), core::ptr::null(), core::ptr::null())) {
        dev.Reset(&g_Supervisor.presentParameters);
    }

    let anm_mgr = &mut *crate::AnmManager::g_AnmManager;
    anm_mgr.CopySurfaceToBackBuffer(0, 0, 0, 0, 0);
    if FAILED(dev.Present(core::ptr::null(), core::ptr::null(), core::ptr::null(), core::ptr::null())) {
        dev.Reset(&g_Supervisor.presentParameters);
    }
    anm_mgr.UnloadSurface(0);

    (*s).startupTimeBeforeMenuMusic = host::time_ms();
    SetupDInput(s);

    (*s).midiOutput = Box::into_raw(Box::new(crate::MidiOutput::MidiOutput::new()));

    g_Rng.Initialize(host::time_ms() as u16);

    g_SoundPlayer.InitSoundBuffers();
    let anm_mgr = &mut *crate::AnmManager::g_AnmManager;
    if anm_mgr.LoadAnm(crate::AnmIdx::ANM_FILE_TEXT, "data/text.anm", crate::AnmIdx::ANM_OFFSET_TEXT) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    if crate::AsciiManager::AsciiManager_RegisterChain() != ZUN_SUCCESS {
        g_GameErrorContext.Log(TH_ERR_ASCIIMANAGER_INIT_FAILED);
        return ZUN_ERROR;
    }

    (*s).forceRedrawFrames = 0;
    anm_mgr.SetupVertexBuffer();
    crate::TextHelper::TextHelper_CreateTextBuffer();
    (*s).ReleasePbg3(IN_PBG3_INDEX);
    if (*s).LoadPbg3(MD_PBG3_INDEX, TH_MD_DAT_FILE) != 0 {
        return ZUN_ERROR;
    }

    ZUN_SUCCESS
}

pub unsafe extern "C" fn Supervisor_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let s = arg as *mut Supervisor;
    let anm_mgr = &mut *crate::AnmManager::g_AnmManager;
    anm_mgr.ReleaseVertexBuffer();
    for i in 0..16 {
        (*s).ReleasePbg3(i);
    }
    anm_mgr.UnloadAnm(0);
    crate::AsciiManager::AsciiManager_CutChain();
    g_SoundPlayer.StopBGM();
    if !(*s).midiOutput.is_null() {
        (*((*s).midiOutput)).StopPlayback();
        drop(Box::from_raw((*s).midiOutput));
        (*s).midiOutput = core::ptr::null_mut();
    }
    SaveReplay(None, None);
    crate::TextHelper::TextHelper_ReleaseTextBuffer();
    ZUN_SUCCESS
}

pub unsafe fn Supervisor_RegisterChain() -> ZunResult {
    let supervisor: *mut Supervisor = &raw mut g_Supervisor;

    (*supervisor).wantedState = 0;
    (*supervisor).curState = -1;
    (*supervisor).calcCount = 0;

    let chain = g_FuncChain.CreateElem(Some(Supervisor_OnUpdate));
    (*chain).arg = supervisor as *mut c_void;
    (*chain).addedCallback = Some(Supervisor_AddedCallback);
    (*chain).deletedCallback = Some(Supervisor_DeletedCallback);
    if g_FuncChain.AddToCalcChain(chain, TH_CHAIN_PRIO_CALC_SUPERVISOR) != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    let chain = g_FuncChain.CreateElem(Some(Supervisor_OnDraw));
    (*chain).arg = supervisor as *mut c_void;
    g_FuncChain.AddToDrawChain(chain, TH_CHAIN_PRIO_DRAW_SUPERVISOR);

    ZUN_SUCCESS
}

/// FPS counter drawn into the top-left corner of the playfield via the ASCII
/// manager (adapted from fps_disp by t-pot; preserved logic).
unsafe fn DrawFpsCounter() {
    use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
    static LAST_TIME: AtomicI32 = AtomicI32::new(-1);
    static NUM_FRAMES: AtomicU32 = AtomicU32::new(0);
    static mut FPS_COUNTER_BUFFER: [u8; 256] = [0u8; 256];

    let curTime = host::time_ms() as i32;
    let mut lastTime = LAST_TIME.load(Ordering::Relaxed);
    if lastTime == -1 {
        lastTime = curTime;
        LAST_TIME.store(lastTime, Ordering::Relaxed);
    }
    NUM_FRAMES.fetch_add(1 + g_Supervisor.cfg.frameskipConfig as u32, Ordering::Relaxed);

    let diff = (curTime as u32).wrapping_sub(lastTime as u32);
    if diff >= 500 {
        let elapsed = diff as f32 / 1000.0;
        let num = NUM_FRAMES.load(Ordering::Relaxed);
        let fps = num as f32 / elapsed;
        LAST_TIME.store(curTime, Ordering::Relaxed);
        NUM_FRAMES.store(0, Ordering::Relaxed);
        let text = format!("{:.2}fps", fps);
        let bytes = text.as_bytes();
        let n = bytes.len().min(255);
        FPS_COUNTER_BUFFER[..n].copy_from_slice(&bytes[..n]);
        FPS_COUNTER_BUFFER[n] = 0;
        if crate::GameManager::g_GameManager.isInGameplay != 0 {
            let frameTime = 60.0 / g_Supervisor.framerateMultiplier;
            g_Supervisor.targetTotalFrameTime += frameTime;

            if frameTime * 0.9 < fps {
                g_Supervisor.effectiveTotalFrameTime += frameTime;
            } else if frameTime * 0.7 < fps {
                g_Supervisor.effectiveTotalFrameTime += frameTime * 0.8;
            } else if fps > frameTime * 0.5 {
                g_Supervisor.effectiveTotalFrameTime += frameTime * 0.6;
            } else {
                g_Supervisor.effectiveTotalFrameTime += frameTime * 0.5;
            }
        }
    }
    if g_Supervisor.isInEnding == 0 {
        let len = FPS_COUNTER_BUFFER.iter().position(|&c| c == 0).unwrap_or(0);
        let s = core::str::from_utf8_unchecked(&FPS_COUNTER_BUFFER[..len]);
        crate::AsciiManager::g_AsciiManager.AddString(&D3DXVECTOR3::new(512.0, 464.0, 0.0), s);
    }
}
