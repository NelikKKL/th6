//! Port of `Chain.hpp`, `ChainPriorities.hpp` and the `Chain` part of `Global.cpp`.
//!
//! The engine is a pair of intrusive, priority-sorted linked lists (calc and draw)
//! with sentinel head nodes embedded in `Chain`. Elements are allocated with
//! `Box::into_raw` (C++ `ZUN_NEW`) and removed with `Cut`.

#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::ffi::c_void;

// ---------------------------------------------------------------------------
// ChainPriorities.hpp
// ---------------------------------------------------------------------------

pub const TH_CHAIN_PRIO_CALC_SUPERVISOR: i32 = 0;
pub const TH_CHAIN_PRIO_CALC_ASCIIMANAGER: i32 = 1;
pub const TH_CHAIN_PRIO_CALC_MAINMENU: i32 = 2;
pub const TH_CHAIN_PRIO_CALC_ENDING: i32 = 3;
pub const TH_CHAIN_PRIO_CALC_GAMEMANAGER: i32 = 4;
pub const TH_CHAIN_PRIO_CALC_REPLAYMANAGER_PLAYBACK: i32 = 5;
pub const TH_CHAIN_PRIO_CALC_STAGE: i32 = 6;
pub const TH_CHAIN_PRIO_CALC_PLAYER: i32 = 7;
pub const TH_CHAIN_PRIO_CALC_ENEMYMANAGER: i32 = 9;
pub const TH_CHAIN_PRIO_CALC_EFFECTMANAGER: i32 = 10;
pub const TH_CHAIN_PRIO_CALC_BULLETMANAGER: i32 = 11;
pub const TH_CHAIN_PRIO_CALC_GUI: i32 = 12;
pub const TH_CHAIN_PRIO_CALC_RESULTSCREEN: i32 = 13;
pub const TH_CHAIN_PRIO_CALC_SCREENEFFECT: i32 = 14;
pub const TH_CHAIN_PRIO_CALC_REPLAYMANAGER_RECORD: i32 = 15;
pub const TH_CHAIN_PRIO_CALC_REPLAYMANAGER_PLAYBACK_FAST_FORWARD: i32 = 16;

pub const TH_CHAIN_PRIO_DRAW_MAINMENU: i32 = 0;
pub const TH_CHAIN_PRIO_DRAW_ENDING: i32 = 1;
pub const TH_CHAIN_PRIO_DRAW_GAMEMANAGER: i32 = 2;
pub const TH_CHAIN_PRIO_DRAW_HIGH_PRIO_STAGE: i32 = 3;
pub const TH_CHAIN_PRIO_DRAW_LOW_PRIO_STAGE: i32 = 4;
pub const TH_CHAIN_PRIO_DRAW_LOW_PRIO_PLAYER: i32 = 5;
pub const TH_CHAIN_PRIO_DRAW_ENEMYMANAGER: i32 = 6;
pub const TH_CHAIN_PRIO_DRAW_HIGH_PRIO_PLAYER: i32 = 7;
pub const TH_CHAIN_PRIO_DRAW_EFFECTMANAGER: i32 = 8;
pub const TH_CHAIN_PRIO_DRAW_BULLETMANAGER: i32 = 9;
pub const TH_CHAIN_PRIO_DRAW_ASCIIMANAGER_POPUPS: i32 = 10;
pub const TH_CHAIN_PRIO_DRAW_GUI: i32 = 11;
pub const TH_CHAIN_PRIO_DRAW_RESULTSCREEN: i32 = 12;
pub const TH_CHAIN_PRIO_DRAW_REPLAYMANAGER: i32 = 13;
pub const TH_CHAIN_PRIO_DRAW_SUPERVISOR: i32 = 14;
pub const TH_CHAIN_PRIO_DRAW_ASCIIMANAGER_MENUS: i32 = 15;
pub const TH_CHAIN_PRIO_DRAW_SCREENEFFECT: i32 = 16;

// ---------------------------------------------------------------------------
// Chain.hpp
// ---------------------------------------------------------------------------

/// `ChainCallbackResult` enum values.
pub type ChainCallbackResult = i32;
pub const CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB: i32 = 0;
pub const CHAIN_CALLBACK_RESULT_CONTINUE: i32 = 1;
pub const CHAIN_CALLBACK_RESULT_EXECUTE_AGAIN: i32 = 2;
pub const CHAIN_CALLBACK_RESULT_BREAK: i32 = 3;
pub const CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS: i32 = 4;
pub const CHAIN_CALLBACK_RESULT_EXIT_GAME_ERROR: i32 = 5;
pub const CHAIN_CALLBACK_RESULT_RESTART_FROM_FIRST_JOB: i32 = 6;

/// Chain callbacks are plain `unsafe extern "C" fn(*mut c_void) -> i32` functions;
/// the original casts e.g. `(ChainCallback)Supervisor_OnUpdate` become
/// `Some(Supervisor_OnUpdate)` where the function takes `arg: *mut c_void` and
/// casts it to its struct pointer. The return value is `ChainCallbackResult`
/// (or `ZunResult` for added/deleted callbacks, same `i32` representation).
pub type ChainCallback = unsafe extern "C" fn(*mut c_void) -> i32;
pub type ChainAddedCallback = unsafe extern "C" fn(*mut c_void) -> i32;
pub type ChainDeletedCallback = unsafe extern "C" fn(*mut c_void) -> i32;

pub struct ChainElem {
    pub priority: i16,
    pub isHeapAllocated: bool,
    pub callback: Option<ChainCallback>,
    pub addedCallback: Option<ChainAddedCallback>,
    pub deletedCallback: Option<ChainDeletedCallback>,
    pub prev: *mut ChainElem,
    pub next: *mut ChainElem,
    pub unkPtr: *mut ChainElem,
    pub arg: *mut c_void,
}

impl ChainElem {
    pub const fn zeroed() -> ChainElem {
        ChainElem {
            priority: 0,
            isHeapAllocated: false,
            callback: None,
            addedCallback: None,
            deletedCallback: None,
            prev: core::ptr::null_mut(),
            next: core::ptr::null_mut(),
            unkPtr: core::ptr::null_mut(),
            arg: core::ptr::null_mut(),
        }
    }

    pub fn new() -> ChainElem {
        ChainElem::zeroed()
    }

    /// Sets `callback` and clears `addedCallback`/`deletedCallback`.
    pub fn SetCallback(&mut self, callback: Option<ChainCallback>) {
        self.callback = callback;
        self.addedCallback = None;
        self.deletedCallback = None;
    }
}

impl Drop for ChainElem {
    fn drop(&mut self) {
        if let Some(cb) = self.deletedCallback {
            unsafe { cb(self.arg) };
        }
        self.prev = core::ptr::null_mut();
        self.next = core::ptr::null_mut();
        self.callback = None;
        self.addedCallback = None;
        self.deletedCallback = None;
    }
}

pub struct Chain {
    pub calcChain: ChainElem,
    pub drawChain: ChainElem,
    pub midiOutputDeviceCount: u32,
    pub unk: u32,
}

impl Chain {
    pub const fn new() -> Chain {
        Chain {
            calcChain: ChainElem::zeroed(),
            drawChain: ChainElem::zeroed(),
            midiOutputDeviceCount: 0,
            unk: 0,
        }
    }

    pub unsafe fn AddToCalcChain(&mut self, elem: *mut ChainElem, priority: i32) -> i32 {
        let mut cur: *mut ChainElem = &mut self.calcChain;
        (*elem).priority = priority as i16;
        while !(*cur).next.is_null() {
            if ((*cur).priority as i32) > priority {
                break;
            }
            cur = (*cur).next;
        }
        if ((*cur).priority as i32) > priority {
            (*elem).next = cur;
            (*elem).prev = (*cur).prev;
            if !(*elem).prev.is_null() {
                (*(*elem).prev).next = elem;
            }
            (*cur).prev = elem;
        } else {
            (*elem).next = core::ptr::null_mut();
            (*elem).prev = cur;
            (*cur).next = elem;
        }
        if let Some(cb) = (*elem).addedCallback {
            let res = cb((*elem).arg);
            (*elem).addedCallback = None;
            res
        } else {
            crate::ZunResult::ZUN_SUCCESS
        }
    }

    pub unsafe fn AddToDrawChain(&mut self, elem: *mut ChainElem, priority: i32) -> i32 {
        let mut cur: *mut ChainElem = &mut self.drawChain;
        (*elem).priority = priority as i16;
        while !(*cur).next.is_null() {
            if ((*cur).priority as i32) > priority {
                break;
            }
            cur = (*cur).next;
        }
        if ((*cur).priority as i32) > priority {
            (*elem).next = cur;
            (*elem).prev = (*cur).prev;
            if !(*elem).prev.is_null() {
                (*(*elem).prev).next = elem;
            }
            (*cur).prev = elem;
        } else {
            (*elem).next = core::ptr::null_mut();
            (*elem).prev = cur;
            (*cur).next = elem;
        }
        if let Some(cb) = (*elem).addedCallback {
            cb((*elem).arg)
        } else {
            crate::ZunResult::ZUN_SUCCESS
        }
    }

    pub unsafe fn RunCalcChain(&mut self) -> i32 {
        'restart_from_first_job: loop {
            let mut updatedCount: i32 = 0;
            let mut current: *mut ChainElem = &mut self.calcChain;
            while !current.is_null() {
                if let Some(cb) = (*current).callback {
                    loop {
                        match cb((*current).arg) {
                            CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB => {
                                let old = current;
                                current = (*current).next;
                                self.Cut(old);
                                updatedCount += 1;
                                break;
                            }
                            CHAIN_CALLBACK_RESULT_EXECUTE_AGAIN => continue,
                            CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS => return 0,
                            CHAIN_CALLBACK_RESULT_BREAK => return 1,
                            CHAIN_CALLBACK_RESULT_EXIT_GAME_ERROR => return -1,
                            CHAIN_CALLBACK_RESULT_RESTART_FROM_FIRST_JOB => {
                                continue 'restart_from_first_job;
                            }
                            _ => break,
                        }
                    }
                    updatedCount += 1;
                }
                current = (*current).next;
            }
            return updatedCount;
        }
    }

    pub unsafe fn RunDrawChain(&mut self) -> i32 {
        let mut updatedCount: i32 = 0;
        let mut current: *mut ChainElem = &mut self.drawChain;
        while !current.is_null() {
            if let Some(cb) = (*current).callback {
                loop {
                    match cb((*current).arg) {
                        CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB => {
                            let old = current;
                            current = (*current).next;
                            self.Cut(old);
                            updatedCount += 1;
                            break;
                        }
                        CHAIN_CALLBACK_RESULT_EXECUTE_AGAIN => continue,
                        CHAIN_CALLBACK_RESULT_EXIT_GAME_SUCCESS => return 0,
                        CHAIN_CALLBACK_RESULT_BREAK => return 1,
                        CHAIN_CALLBACK_RESULT_EXIT_GAME_ERROR => return -1,
                        _ => break,
                    }
                }
                updatedCount += 1;
            }
            current = (*current).next;
        }
        updatedCount
    }

    unsafe fn ReleaseSingleChain(&mut self, root: *mut ChainElem) {
        let mut elems: Vec<*mut ChainElem> = Vec::new();
        let mut current = root;
        while !current.is_null() {
            elems.push(current);
            current = (*current).next;
        }
        for e in elems {
            self.Cut(e);
        }
    }

    pub unsafe fn Release(&mut self) {
        let calc = &mut self.calcChain as *mut ChainElem;
        self.ReleaseSingleChain(calc);
        let draw = &mut self.drawChain as *mut ChainElem;
        self.ReleaseSingleChain(draw);
    }

    pub unsafe fn CreateElem(&mut self, callback: Option<ChainCallback>) -> *mut ChainElem {
        let mut elem = Box::new(ChainElem::new());
        elem.SetCallback(callback);
        elem.isHeapAllocated = true;
        Box::into_raw(elem)
    }

    pub unsafe fn Cut(&mut self, to_remove: *mut ChainElem) {
        if to_remove.is_null() {
            return;
        }
        let mut found = false;
        let mut tmp: *mut ChainElem = &mut self.calcChain;
        while !tmp.is_null() {
            if tmp == to_remove {
                found = true;
                break;
            }
            tmp = (*tmp).next;
        }
        if !found {
            tmp = &mut self.drawChain;
            while !tmp.is_null() {
                if tmp == to_remove {
                    found = true;
                    break;
                }
                tmp = (*tmp).next;
            }
        }
        if !found {
            return;
        }
        // destroy_elem:
        if !(*to_remove).prev.is_null() {
            (*to_remove).callback = None;
            (*(*to_remove).prev).next = (*to_remove).next;
            if !(*to_remove).next.is_null() {
                (*(*to_remove).next).prev = (*to_remove).prev;
            }
            (*to_remove).prev = core::ptr::null_mut();
            (*to_remove).next = core::ptr::null_mut();
            if (*to_remove).isHeapAllocated {
                drop(Box::from_raw(to_remove));
            } else if let Some(cb) = (*to_remove).deletedCallback {
                (*to_remove).deletedCallback = None;
                cb((*to_remove).arg);
            }
        }
    }
}

/// Global function chain (C++ `g_FuncChain`).
pub static mut g_FuncChain: Chain = Chain::new();
