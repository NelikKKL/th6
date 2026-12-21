//! Port of `ReplayData.hpp`.
//!
//! Binary layout matches the 32-bit original (pointers are 4 bytes in the
//! wasm32 target): `ReplayInputData` = 0x8, `ReplayStageData` = 0x10,
//! `ReplayData` = 0x50.

#![allow(non_snake_case, non_upper_case_globals, dead_code)]

pub const MAX_NAME_LENGTH: usize = 8;

/// The number of stages stored in a replay (C++ `STAGE_COUNT` from
/// `GameManager.hpp`).
pub const REPLAY_STAGE_COUNT: usize = 7;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplayInputData {
    pub frameNum: i32,
    pub inputKey: u16,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct ReplayStageData {
    pub score: i32,
    pub randomSeed: i16,
    pub pointItemsCollected: i16,
    pub power: u8,
    pub livesRemaining: i8,
    pub bombsRemaining: i8,
    pub rank: u8,
    pub fullPowerScoreIdx: i8,
    /// Flexible array member `ReplayInputData replayInputs[]` (offset 0x10).
    pub replayInputs: [ReplayInputData; 0],
}

impl Default for ReplayStageData {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct ReplayData {
    pub magic: [u8; 4],
    pub version: u16,
    pub shottypeId: u8,
    pub difficulty: u8,
    pub checksum: i32,
    pub rngValue1: u8,
    pub rngValue2: u8,
    pub key: i8,
    pub rngValue3: i8,
    pub date: [u8; 9],
    pub name: [u8; MAX_NAME_LENGTH + 1],
    pub score: i32,
    pub slowdownRate2: f32,
    pub slowdownRate: f32,
    pub slowdownRate3: f32,
    pub stageReplayData: [*mut ReplayStageData; REPLAY_STAGE_COUNT],
}

impl Default for ReplayData {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
