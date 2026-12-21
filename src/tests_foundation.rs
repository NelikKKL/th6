//! Native unit tests for the foundation modules. Run with `cargo test` (or
//! `python tools/check_playground.py --tests`). No game data is required.

#![allow(non_snake_case)]

use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering};

use crate::BuildVersion::*;
use crate::Chain::*;
use crate::Global::*;
use crate::Supervisor::{GameConfiguration, CONFIG_VERSION, REPLAY_VERSION, GAME_CONFIGURATION_SIZE};
use crate::ZunColor::*;
use crate::ZunResult::*;

static CHAIN_CALLS: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn test_callback(_arg: *mut c_void) -> i32 {
    CHAIN_CALLS.fetch_add(1, Ordering::SeqCst);
    CHAIN_CALLBACK_RESULT_CONTINUE
}

#[test]
fn build_version_is_102h() {
    assert_eq!(GAME_VERSION, 0x102);
    assert_eq!(CONFIG_VERSION, 0x102);
    assert_eq!(REPLAY_VERSION, 0x102);
    assert_eq!(BUILD_VERSION_102H, 0x1028);
}

#[test]
fn color_channels_roundtrip() {
    let c = COLOR_WHITE;
    assert_eq!(COLOR_ALPHA(c), 0xff);
    let mut v = COLOR_BLACK;
    set_alpha(&mut v, 0x42);
    set_red(&mut v, 0x11);
    set_green(&mut v, 0x22);
    set_blue(&mut v, 0x33);
    assert_eq!(v, 0x4211_2233);
    assert_eq!(COLOR_CHANNEL(v, 0), 0x33);
    assert_eq!(COLOR_CHANNEL(v, 1), 0x22);
    assert_eq!(COLOR_CHANNEL(v, 2), 0x11);
    assert_eq!(COLOR_CHANNEL(v, 3), 0x42);
    assert_eq!(COLOR_RGB(COLOR_WHITE), 0x00ff_ffff);
    assert_eq!(COLOR_COMBINE_ALPHA(COLOR_WHITE, 0x5500_0000), 0x55ff_ffff);
}

#[test]
fn rng_produces_values_in_range() {
    let mut rng = Rng::new();
    rng.Initialize(0x1234);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..64 {
        let v = rng.GetRandomU16InRange(10);
        assert!(v < 10);
        seen.insert(v);
    }
    assert!(seen.len() > 1, "RNG should not be constant");
    assert_eq!(rng.GetRandomU16InRange(0), 0);
}

#[test]
fn chain_runs_and_cuts_elements() {
    unsafe {
        let mut chain = Chain::new();
        CHAIN_CALLS.store(0, Ordering::SeqCst);
        let elem = chain.CreateElem(Some(test_callback));
        assert!(!elem.is_null());
        assert_eq!(chain.AddToCalcChain(elem, TH_CHAIN_PRIO_CALC_SUPERVISOR), ZUN_SUCCESS);
        let res = chain.RunCalcChain();
        assert_eq!(res, CHAIN_CALLBACK_RESULT_CONTINUE);
        assert_eq!(CHAIN_CALLS.load(Ordering::SeqCst), 1);
        chain.Cut(elem);
        chain.RunCalcChain();
        assert_eq!(CHAIN_CALLS.load(Ordering::SeqCst), 1, "cut element must not run");
        chain.Release();
    }
}

#[test]
fn game_configuration_roundtrip() {
    let mut cfg = GameConfiguration::zeroed();
    cfg.version = CONFIG_VERSION;
    cfg.lifeCount = 5;
    cfg.bombCount = 3;
    cfg.colorMode16bit = 1;
    cfg.musicMode = 2;
    cfg.playSounds = 1;
    cfg.defaultDifficulty = 4;
    cfg.windowed = 1;
    cfg.frameskipConfig = 2;
    cfg.padXAxis = 600;
    cfg.padYAxis = -600;
    cfg.opts.force60Fps = 1;
    cfg.opts.dontUseDirectInput = 1;
    cfg.controllerMapping.shootButton = 7;

    let bytes = cfg.to_bytes();
    assert_eq!(bytes.len(), GAME_CONFIGURATION_SIZE);
    let back = GameConfiguration::from_bytes(&bytes);
    assert_eq!(back.version, CONFIG_VERSION);
    assert_eq!(back.lifeCount, 5);
    assert_eq!(back.bombCount, 3);
    assert_eq!(back.colorMode16bit, 1);
    assert_eq!(back.musicMode, 2);
    assert_eq!(back.defaultDifficulty, 4);
    assert_eq!(back.windowed, 1);
    assert_eq!(back.frameskipConfig, 2);
    assert_eq!(back.padXAxis, 600);
    assert_eq!(back.padYAxis, -600);
    assert_eq!(back.opts.force60Fps, 1);
    assert_eq!(back.opts.dontUseDirectInput, 1);
    assert_eq!(back.controllerMapping.shootButton, 7);
}

#[test]
fn i18n_strings_exist() {
    assert!(!crate::i18n::TH_FONT_NAME.is_empty());
    assert!(!crate::i18n::TH_WINDOW_TITLE.is_empty());
    assert_eq!(crate::i18n::TH_CONFIG_FILE, "th06.cfg");
    let msg = crate::th_fmt!(crate::i18n::TH_ERR_CANNOT_BE_LOADED, "foo.dat");
    assert!(msg.contains("foo.dat"));
}

#[test]
fn th_fmt_replaces_placeholders() {
    let msg = crate::th_fmt!("{} + {} = {}", 1, 2, 3);
    assert_eq!(msg, "1 + 2 = 3");
}