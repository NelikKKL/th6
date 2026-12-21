//! # th06_web
//!
//! Web (WebAssembly) port of *Touhou Koumakyou ~ the Embodiment of Scarlet Devil*
//! (th06), translated from the C++ decompilation in `../th6/th06-master`.
//!
//! Conventions (see `docs/PORTING.md`):
//! * every original `.cpp` + `.hpp` pair becomes a single `src/<Name>.rs` file;
//! * original file, struct, field, global and function names are kept;
//! * the code is a transliteration (raw pointers, `static mut` globals,
//!   `unsafe` blocks) rather than idiomatic Rust, so it can be diffed against
//!   the C++ sources;
//! * everything web-host specific lives in `web/` and in [`host`].
//!
//! Target build: 1.02h (`BuildVersion::BUILD_VERSION_102H`).

#![allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    static_mut_refs,
    unused_variables,
    unused_mut,
    unused_assignments,
    dead_code,
    unused_imports,
    unused_parens,
    unused_must_use,
    unreachable_patterns,
    unused_unsafe,
    unused_braces,
    unused_comparisons,
    unused_labels,
    unused_macros,
    clippy::all
)]

// ---------------------------------------------------------------------------
// Foundation: build version, C typedefs, math, colors, D3D8 emulation, host
// ---------------------------------------------------------------------------

#[path = "BuildVersion.rs"]
pub mod BuildVersion;
#[path = "decomp.rs"]
pub mod decomp;
#[path = "ZunResult.rs"]
pub mod ZunResult;
#[path = "ZunColor.rs"]
pub mod ZunColor;
#[path = "ZunMath.rs"]
pub mod ZunMath;
#[path = "dx.rs"]
pub mod dx;
#[path = "host.rs"]
pub mod host;
#[path = "DebugPrint.rs"]
pub mod DebugPrint;
#[path = "i18n.rs"]
pub mod i18n;

// ---------------------------------------------------------------------------
// Engine core (hand-written transliterations)
// ---------------------------------------------------------------------------

#[path = "Chain.rs"]
pub mod Chain;
#[path = "Global.rs"]
pub mod Global;
#[path = "pbg3/mod.rs"]
pub mod pbg3;
#[path = "ZunTimer.rs"]
pub mod ZunTimer;
#[path = "AnmIdx.rs"]
pub mod AnmIdx;
#[path = "SoundPlayer.rs"]
pub mod SoundPlayer;
#[path = "zwave.rs"]
pub mod zwave;
#[path = "MidiOutput.rs"]
pub mod MidiOutput;
#[path = "Supervisor.rs"]
pub mod Supervisor;
#[path = "AnmManager.rs"]
pub mod AnmManager;
#[path = "TextHelper.rs"]
pub mod TextHelper;

// ---------------------------------------------------------------------------
// Gameplay / UI modules (ported by sub-agents)
// ---------------------------------------------------------------------------

#[path = "ReplayData.rs"]
pub mod ReplayData;
#[path = "ReplayManager.rs"]
pub mod ReplayManager;
#[path = "Stage.rs"]
pub mod Stage;
#[path = "Player.rs"]
pub mod Player;
#[path = "BulletData.rs"]
pub mod BulletData;
#[path = "BulletManager.rs"]
pub mod BulletManager;
#[path = "Enemy.rs"]
pub mod Enemy;
#[path = "EnemyEclInstr.rs"]
pub mod EnemyEclInstr;
#[path = "EnemyManager.rs"]
pub mod EnemyManager;
#[path = "ItemManager.rs"]
pub mod ItemManager;
#[path = "EclManager.rs"]
pub mod EclManager;
#[path = "Effect.rs"]
pub mod Effect;
#[path = "EffectManager.rs"]
pub mod EffectManager;
#[path = "BombData.rs"]
pub mod BombData;
#[path = "AsciiManager.rs"]
pub mod AsciiManager;
#[path = "ScreenEffect.rs"]
pub mod ScreenEffect;
#[path = "GameManager.rs"]
pub mod GameManager;
#[path = "MainMenu.rs"]
pub mod MainMenu;
#[path = "ResultScreen.rs"]
pub mod ResultScreen;
#[path = "Ending.rs"]
pub mod Ending;
#[path = "MusicRoom.rs"]
pub mod MusicRoom;
#[path = "Gui.rs"]
pub mod Gui;
#[path = "main.rs"]
pub mod main;

// ---------------------------------------------------------------------------
// WebAssembly exports (only compiled for wasm32; the Playground/native build
// strips this module, which also keeps `wasm-bindgen` out of native builds).
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use wasm_bindgen::prelude::*;

    /// One-time boot called from `web/js/main.js` after `TH06Host.attach(wasm)`.
    /// Runs the original WinMain flow up to entering the message loop.
    #[wasm_bindgen]
    pub fn main_init() -> i32 {
        unsafe { crate::main::GameMain_Init() }
    }

    /// Advance one emulated 60 Hz frame (calc chain + draw chain + present).
    /// Returns 0 to keep running, 1 on exit success, 2 on exit error
    /// (`RENDER_RESULT_*` in `main.rs`).
    #[wasm_bindgen]
    pub fn main_frame() -> i32 {
        unsafe { crate::main::GameMain_Frame() }
    }

    /// Called before the page unloads: writes `th06.cfg` and stops audio.
    #[wasm_bindgen]
    pub fn main_shutdown() {
        unsafe { crate::main::GameMain_Shutdown() }
    }

    /// Frame time in seconds measured by the host (`performance.now()` delta).
    /// The Rust side uses the host clock (`host::time_ms`) for original pacing.
    #[wasm_bindgen]
    pub fn main_request_redraw() {
        unsafe {
            if !crate::Supervisor::g_Supervisor.d3dDevice.is_null() {
                let _ = crate::main::GameWindow_Present();
            }
        }
    }

    /// TEMPORARY debugging helper: returns a field of `g_MainMenu.vm[i]`.
    #[wasm_bindgen]
    pub fn debug_vm(i: usize, field: u32) -> f32 {
        unsafe {
            let m = &crate::MainMenu::g_MainMenu;
            let vm = &m.vm[i];
            match field {
                0 => vm.flags.bits() as f32,
                1 => vm.spriteId as f32,
                2 => vm.scriptId as f32,
                3 => vm.pos.x,
                4 => vm.pos.y,
                5 => vm.rotation.z,
                6 => vm.scriptTime.current as f32,
                7 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).textureId as f32 },
                8 => if vm.currentInstruction.is_null() { -1.0 } else { (*vm.currentInstruction).opcode as f32 },
                9 => if vm.currentInstruction.is_null() { -1.0 } else { (*vm.currentInstruction).time as f32 },
                10 => vm.scaleX,
                11 => vm.scaleY,
                12 => vm.flags.isStopped as f32,
                13 => vm.flags.isVisible as f32,
                14 => vm.pendingInterrupt as f32,
                15 => m.gameState as f32,
                16 => m.stateTimer as f32,
                17 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).width },
                18 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).height },
                19 => ((vm.color >> 24) & 0xff) as f32,
                20 => ((vm.color >> 16) & 0xff) as f32,
                21 => ((vm.color >> 8) & 0xff) as f32,
                22 => (vm.color & 0xff) as f32,
                23 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).uv.left },
                24 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).uv.top },
                25 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).uv.right },
                26 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).uv.bottom },
                27 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).bounds.left },
                28 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).bounds.top },
                29 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).textureWidth },
                30 => if vm.sprite.is_null() { -1.0 } else { (*vm.sprite).textureHeight },
                31 => vm.matrix.m[0][0],
                32 => vm.matrix.m[1][1],
                33 => vm.flags.blendMode as f32,
                34 => vm.flags.colorOp as f32,
                35 => vm.flags.positionMode as f32,
                36 => vm.uvScroll.x,
                37 => vm.uvScroll.y,
                _ => 0.0,
            }
        }
    }
}

/// Formats an `i18n` template: replaces each `{}` with the next argument's
/// `Display` output. Mirrors C++ `printf`-style localized messages.
/// Usage: `crate::th_fmt!(TH_ERR_SOME_MSG, arg1, arg2)`.
#[macro_export]
macro_rules! th_fmt {
    ($tpl:expr $(, $arg:expr)* $(,)?) => {{
        let mut __s = String::from($tpl);
        $(
            __s = __s.replacen("{}", &format!("{}", $arg), 1);
        )*
        __s
    }};
}

// ---------------------------------------------------------------------------
// Tests (run via `cargo test` on the host and by tools/check_playground.py --run)
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "tests_foundation.rs"]
mod tests_foundation;
