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

    /// Multimedia-timer callback, run by the host while the MIDI timer is active.
    #[wasm_bindgen]
    pub fn main_midi_timer() {
        unsafe { crate::MidiOutput::MidiTimer_HostElapsed() }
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

    // TEMPORARY debug helper (removed before the final build).
    #[wasm_bindgen]
    pub fn debug_state() -> String {
        unsafe {
            let p = &crate::Player::g_Player;
            let bm = &crate::BulletManager::g_BulletManager;
            let gm = &crate::GameManager::g_GameManager;
            let mut hist = [0i32; 6];
            let mut sample = String::new();
            for (i, b) in bm.bullets.iter().enumerate() {
                let s = b.state as usize;
                if s < 6 {
                    hist[s] += 1;
                }
                if s == 5 && sample.is_empty() {
                    sample = format!(
                        "despawnVm(sid={} script={} curInstrNull={} time={} vis={}) pos=({:.0},{:.0})",
                        b.despawnEffect.spriteId,
                        b.despawnEffect.scriptId,
                        b.despawnEffect.currentInstruction.is_null() as u8,
                        b.despawnEffect.scriptTime.current,
                        b.despawnEffect.flags.isVisible,
                        b.pos.x,
                        b.pos.y
                    );
                }
            }
            let mut es = String::new();
            let mut shown = 0;
            for (i, e) in crate::EnemyManager::g_EnemyManager.enemies.iter().enumerate() {
                if !e.flags.isSlotOccupied {
                    continue;
                }
                if shown < 10 {
                    let op = if e.currentContext.currentInstr.is_null() {
                        -1
                    } else {
                        (*e.currentContext.currentInstr).opCode as i32
                    };
                    es.push_str(&format!(
                        "[e{} sub={} t={} op={} intv={} it={} dis={} life={} pos=({:.0},{:.0}) b=({},{},{:.1},{:.1},{})] ",
                        i,
                        e.currentContext.subId,
                        e.currentContext.time.current,
                        op,
                        e.shootInterval,
                        e.shootIntervalTimer.current,
                        e.flags.shootingDisabled as u8,
                        e.life,
                        e.position.x,
                        e.position.y,
                        e.bulletProps.sprite,
                        e.bulletProps.count1,
                        e.bulletProps.speed1,
                        e.bulletProps.angle1,
                        e.bulletProps.flags
                    ));
                    shown += 1;
                }
            }
            format!(
                "lives={} deaths={} retry={} diff={} pstate={} st={} rt={} grace={} ppos=({:.0},{:.0}) bcount={} hist={:?} nextIdx={} enemies={} {} {}",
                gm.livesRemaining,
                gm.deaths,
                gm.isInRetryMenu,
                gm.difficulty,
                p.playerState,
                p.stateTimer.current,
                p.respawnTimer,
                p.bulletGracePeriod,
                p.position.x,
                p.position.y,
                bm.bulletCount,
                hist,
                bm.nextBulletIndex,
                crate::EnemyManager::g_EnemyManager.enemyCount,
                sample,
                es
            )
        }
    }

    // TEMPORARY debug helper (removed before the final build).
    #[wasm_bindgen]
    pub fn debug_goto_stage(stage: i32) {
        unsafe {
            crate::GameManager::g_GameManager.currentStage = stage;
            crate::Supervisor::g_Supervisor.curState = crate::Supervisor::SUPERVISOR_STATE_NEXT_STAGE;
        }
    }

    // TEMPORARY debug helper (removed before the final build).
    #[wasm_bindgen]
    pub fn debug_god(on: i32) {
        unsafe {
            let p = &mut crate::Player::g_Player;
            if on != 0 {
                p.playerState = crate::Player::PLAYER_STATE_INVULNERABLE;
                p.stateTimer.SetCurrent(1000000);
            } else {
                p.playerState = crate::Player::PLAYER_STATE_ALIVE;
                p.stateTimer.SetCurrent(0);
            }
        }
    }

    // TEMPORARY debug helper (removed before the final build).
    #[wasm_bindgen]
    pub fn debug_skip_timeline(t: i32) {
        unsafe {
            crate::EnemyManager::g_EnemyManager.timelineTime.SetCurrent(t);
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
