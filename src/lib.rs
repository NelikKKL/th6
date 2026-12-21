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
#[path = "sjis.rs"]
pub mod sjis;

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
    // TEMPORARY debug helpers (removed before the final build).
    #[wasm_bindgen]
    pub fn debug_msg(id: i32) {
        unsafe {
            crate::Gui::g_Gui.MsgRead(id);
        }
    }

    #[wasm_bindgen]
    pub fn debug_state() -> String {
        unsafe {
            let imp = crate::Gui::g_Gui.r#impl;
            let gui = &crate::Gui::g_Gui;
            format!(
                "msg={} stage={} char={} diff={} shot={} power={} lives={} bombs={} deaths={} timeline={} boss={} bossState={} bossPresent={} score={} livesGui={}",
                (*imp).msg.currentMsgId,
                crate::GameManager::g_GameManager.currentStage,
                crate::GameManager::g_GameManager.character,
                crate::GameManager::g_GameManager.difficulty,
                crate::GameManager::g_GameManager.shotType,
                crate::GameManager::g_GameManager.currentPower,
                crate::GameManager::g_GameManager.livesRemaining,
                crate::GameManager::g_GameManager.bombsRemaining,
                crate::GameManager::g_GameManager.deaths,
                crate::EnemyManager::g_EnemyManager.timelineTime.current,
                gui.bossLifeCount,
                (*imp).bossHealthBarState,
                gui.bossPresent,
                crate::GameManager::g_GameManager.score,
                crate::GameManager::g_GameManager.guiScore,
            )
        }
    }

    #[wasm_bindgen]
    pub fn debug_set_power(p: u16) {
        unsafe {
            crate::GameManager::g_GameManager.currentPower = p;
        }
    }

    #[wasm_bindgen]
    pub fn debug_show_spellcard() {
        // "夜符「ナイトバード」" in Shift-JIS, built at runtime to avoid the
        // invalid-literal lint.
        let raw = [0x96u8, 0xe9, 0x95, 0x84, 0x81, 0x75, 0x83, 0x69, 0x83, 0x43, 0x83, 0x67,
                   0x83, 0x6f, 0x81, 0x5b, 0x83, 0x68, 0x81, 0x76];
        unsafe {
            let s = core::str::from_utf8_unchecked(core::slice::from_raw_parts(
                core::hint::black_box(raw.as_ptr()),
                raw.len(),
            ));
            crate::Gui::g_Gui.ShowSpellcard(0, s);
        }
    }

    #[wasm_bindgen]
    pub fn debug_kill_timeline() {
        unsafe {
            let t = &mut crate::EnemyManager::g_EnemyManager.timelineTime;
            t.current = 5270;
            t.previous = 5269;
            t.subFrame = 0.0;
        }
    }

    #[wasm_bindgen]
    pub fn main_request_redraw() {
        unsafe {
            if !crate::Supervisor::g_Supervisor.d3dDevice.is_null() {
                let _ = crate::main::GameWindow_Present();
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
