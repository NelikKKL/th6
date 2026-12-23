//! Port of `EclManager.hpp` + `EclManager.cpp`.
//!
//! The ECL interpreter is a transliteration of the original `RunEcl` state
//! machine (the C++ `goto`s become labelled loops). ECL files are 32-bit
//! structures on disk, so offsets in `EclRawHeader` are kept as `u32` and
//! resolved against the file base instead of being patched in place.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use core::ffi::c_void;
use core::ptr::{addr_of_mut, null_mut};

use crate::AnmIdx::*;
use crate::AnmManager::{g_AnmManager, AnmVm, IS_VALID_SCRIPT_ID, NO_SCRIPT};
use crate::BulletManager::{g_BulletManager, g_EffectsColor, Laser, LASER_STATE_DESPAWNING};
use crate::Chain::ChainElem;
use crate::EffectManager::g_EffectManager;
use crate::Enemy::*;
use crate::EnemyEclInstr::*;
use crate::EnemyManager::*;
use crate::GameManager::g_GameManager;
use crate::Global::*;
use crate::Gui::g_Gui;
use crate::ItemManager::g_ItemManager;
use crate::Player::g_Player;
use crate::SoundPlayer::g_SoundPlayer;
use crate::Stage::g_Stage;
use crate::Supervisor::g_Supervisor;
use crate::ZunMath::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{D3DCOLOR, D3DXVECTOR3};
use crate::i18n::*;

// ---------------------------------------------------------------------------
// Mirrored enumeration values from the headers owned by other modules. They
// are local copies so this interpreter only depends on the C++-visible names.
// ---------------------------------------------------------------------------

// GameManager.hpp: enum Difficulty / StageNumber / PowerLevels
const EASY: i32 = 0;
const Stage5: i32 = 5;
const MAX_POWER: u16 = 128;

// Gui.hpp
const MSG_SCRIPTS_PER_CHARACTER: i32 = 10;

// Stage.hpp
const SPELL_STATE_NOT_ACTIVE: i32 = 0;
const SPELL_STATE_FADING_IN: i32 = 1;

// EffectManager.hpp
const PARTICLE_SPELL_ORBIT: i32 = 13;

// ItemManager.hpp
const ITEM_RANDOM_ITEM: i32 = -1;
const ITEM_POWER_SMALL: i32 = 0;
const ITEM_POINT: i32 = 1;
const ITEM_POWER_BIG: i32 = 2;
const ITEM_STATE_FALLING: i32 = 0;
const ITEM_DROP_RANGE: f32 = 144.0;

// BulletManager.hpp
const BULLET_CLEAR: i32 = 0;
const BULLET_CANCEL: i32 = 1;
const EX_SPAWN_SOUND: u32 = 0x200;
const LASER_AIMED: u16 = 0;
const LASER_UNAIMED: u16 = 1;

// ResultScreen.hpp
const MAX_SPELL_ATTEMPTS: u16 = 9999;

// ---------------------------------------------------------------------------
// EclVarId
// ---------------------------------------------------------------------------

pub const ECL_VAR_I0: i32 = -10001;
pub const ECL_VAR_I1: i32 = -10002;
pub const ECL_VAR_I2: i32 = -10003;
pub const ECL_VAR_I3: i32 = -10004;
pub const ECL_VAR_F0: i32 = -10005;
pub const ECL_VAR_F1: i32 = -10006;
pub const ECL_VAR_F2: i32 = -10007;
pub const ECL_VAR_F3: i32 = -10008;
pub const ECL_VAR_IC0: i32 = -10009;
pub const ECL_VAR_IC1: i32 = -10010;
pub const ECL_VAR_IC2: i32 = -10011;
pub const ECL_VAR_IC3: i32 = -10012;
pub const ECL_VAR_DIFFICULTY: i32 = -10013;
pub const ECL_VAR_RANK: i32 = -10014;
pub const ECL_VAR_SELF_POS_X: i32 = -10015;
pub const ECL_VAR_SELF_POS_Y: i32 = -10016;
pub const ECL_VAR_SELF_POS_Z: i32 = -10017;
pub const ECL_VAR_PLAYER_POS_X: i32 = -10018;
pub const ECL_VAR_PLAYER_POS_Y: i32 = -10019;
pub const ECL_VAR_PLAYER_POS_Z: i32 = -10020;
pub const ECL_VAR_PLAYER_ANGLE: i32 = -10021;
pub const ECL_VAR_ENEMY_TIMER: i32 = -10022;
pub const ECL_VAR_PLAYER_DISTANCE: i32 = -10023;
pub const ECL_VAR_ENEMY_LIFE: i32 = -10024;
pub const ECL_VAR_PLAYER_SHOT: i32 = -10025;

pub type EclVarId = i32;

// ---------------------------------------------------------------------------
// ECL file structures
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone)]
pub struct TimelineEnemyCreateArgs {
    pub pos: D3DXVECTOR3,
    pub subLife: u16,
    pub itemDrop: u16,
    pub score: u32,
}

#[inline]
pub fn TIMELINE_POS_NOT_SET(val: f32) -> bool {
    val <= -990.0
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct TimelineInstr {
    pub time: i16,
    pub arg0: i16,
    pub opCode: i16,
    pub size: i16,
}

#[inline]
pub unsafe fn TimelineInstr_args(instr: *mut TimelineInstr) -> *mut u8 {
    (instr as *mut u8).add(8)
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct EclRawInstrAnmSetDeathArgs {
    pub deathParticle: i8,
    pub deathSparkParticle: i8,
    pub unkParticle: i8,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstrBulletArgs {
    pub sprite: i16,
    pub color: i16,
    pub count1: EclVarId,
    pub count2: EclVarId,
    pub speed1: f32,
    pub speed2: f32,
    pub angle1: f32,
    pub angle2: f32,
    pub flags: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstrLaserArgs {
    pub sprite: i16,
    pub color: i16,
    pub angle: f32,
    pub speed: f32,
    pub startOffset: f32,
    pub endOffset: f32,
    pub maxLength: f32,
    pub maxWidth: f32,
    pub startTime: i32,
    pub duration: i32,
    pub despawnDuration: i32,
    pub hitboxStartTime: i32,
    pub hitboxEndDelay: i32,
    pub flags: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstrSpellcardEffectArgs {
    pub colorId: i32,
    pub direction: D3DXVECTOR3,
    pub radius: f32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstrLaserOffsetArgs {
    pub laserId: i32,
    pub offset: D3DXVECTOR3,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstrSpellcardStartArgs {
    pub spellcardSprite: i16,
    pub spellcardId: i16,
    pub spellcardName: [u8; 34],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstrEnemyCreateArgs {
    pub subId: i32,
    pub pos: D3DXVECTOR3,
    pub life: i16,
    pub itemDrop: i16,
    pub score: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawInstr {
    pub time: i32,
    pub opCode: i16,
    pub offsetToNext: i16,
    pub pad0: u8,
    pub skipForDifficulty: u8,
    pub pad1: [u8; 2],
}

#[inline]
pub unsafe fn EclRawInstr_args(instr: *const EclRawInstr) -> *mut u8 {
    (instr as *mut u8).add(12)
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclRawHeader {
    pub subCount: i16,
    pub mainCount: i16,
    // On disk these are 32-bit file offsets, not native pointers.
    pub timelineOffsets: [u32; 3],
}

#[inline]
pub unsafe fn EclRawHeader_subOffsets(header: *const EclRawHeader) -> *const u32 {
    (header as *const u8).add(16) as *const u32
}

pub const NO_SUB: i32 = -1;
#[inline]
pub fn IS_VALID_SUB_ID(sub: i32) -> bool {
    sub >= 0
}

// ---------------------------------------------------------------------------
// EclOpcode
// ---------------------------------------------------------------------------

pub const ECL_OPCODE_NOP: i32 = 0;
pub const ECL_OPCODE_ENEMY_DELETE: i32 = 1;
pub const ECL_OPCODE_JUMP: i32 = 2;
pub const ECL_OPCODE_LOOP: i32 = 3;
pub const ECL_OPCODE_SET_INT: i32 = 4;
pub const ECL_OPCODE_SET_FLOAT: i32 = 5;
pub const ECL_OPCODE_SET_INT_RAND: i32 = 6;
pub const ECL_OPCODE_SET_INT_RAND_MIN: i32 = 7;
pub const ECL_OPCODE_SET_FLOAT_RAND: i32 = 8;
pub const ECL_OPCODE_SET_FLOAT_RAND_MIN: i32 = 9;
pub const ECL_OPCODE_SET_VAR_SELF_X: i32 = 10;
pub const ECL_OPCODE_SET_VAR_SELF_Y: i32 = 11;
pub const ECL_OPCODE_SET_VAR_SELF_Z: i32 = 12;
pub const ECL_OPCODE_MATH_INT_ADD: i32 = 13;
pub const ECL_OPCODE_MATH_INT_SUB: i32 = 14;
pub const ECL_OPCODE_MATH_INT_MUL: i32 = 15;
pub const ECL_OPCODE_MATH_INT_DIV: i32 = 16;
pub const ECL_OPCODE_MATH_INT_MOD: i32 = 17;
pub const ECL_OPCODE_MATH_INC: i32 = 18;
pub const ECL_OPCODE_MATH_DEC: i32 = 19;
pub const ECL_OPCODE_MATH_FLOAT_ADD: i32 = 20;
pub const ECL_OPCODE_MATH_FLOAT_SUB: i32 = 21;
pub const ECL_OPCODE_MATH_FLOAT_MUL: i32 = 22;
pub const ECL_OPCODE_MATH_FLOAT_DIV: i32 = 23;
pub const ECL_OPCODE_MATH_FLOAT_MOD: i32 = 24;
pub const ECL_OPCODE_MATH_LINE_ANGLE: i32 = 25;
pub const ECL_OPCODE_MATH_REDUCE_ANGLE: i32 = 26;
pub const ECL_OPCODE_CMP_INT: i32 = 27;
pub const ECL_OPCODE_CMP_FLOAT: i32 = 28;
pub const ECL_OPCODE_JUMP_LSS: i32 = 29;
pub const ECL_OPCODE_JUMP_LEQ: i32 = 30;
pub const ECL_OPCODE_JUMP_EQU: i32 = 31;
pub const ECL_OPCODE_JUMP_GRE: i32 = 32;
pub const ECL_OPCODE_JUMP_GEQ: i32 = 33;
pub const ECL_OPCODE_JUMP_NEQ: i32 = 34;
pub const ECL_OPCODE_CALL: i32 = 35;
pub const ECL_OPCODE_RET: i32 = 36;
pub const ECL_OPCODE_CALL_LSS: i32 = 37;
pub const ECL_OPCODE_CALL_LEQ: i32 = 38;
pub const ECL_OPCODE_CALL_EQU: i32 = 39;
pub const ECL_OPCODE_CALL_GRE: i32 = 40;
pub const ECL_OPCODE_CALL_GEQ: i32 = 41;
pub const ECL_OPCODE_CALL_NEQ: i32 = 42;
pub const ECL_OPCODE_MOVE_POSITION: i32 = 43;
pub const ECL_OPCODE_MOVE_AXIS_SPEED: i32 = 44;
pub const ECL_OPCODE_MOVE_VELOCITY: i32 = 45;
pub const ECL_OPCODE_MOVE_ANGULAR_VELOCITY: i32 = 46;
pub const ECL_OPCODE_MOVE_SPEED: i32 = 47;
pub const ECL_OPCODE_MOVE_ACCELERATION: i32 = 48;
pub const ECL_OPCODE_MOVE_RAND: i32 = 49;
pub const ECL_OPCODE_MOVE_RAND_IN_BOUNDS: i32 = 50;
pub const ECL_OPCODE_MOVE_TOWARDS_PLAYER: i32 = 51;
pub const ECL_OPCODE_MOVE_VELOCITY_INTERP_DECELERATE: i32 = 52;
pub const ECL_OPCODE_MOVE_VELOCITY_INTERP_DECELERATE_FAST: i32 = 53;
pub const ECL_OPCODE_MOVE_VELOCITY_INTERP_ACCELERATE: i32 = 54;
pub const ECL_OPCODE_MOVE_VELOCITY_INTERP_ACCELERATE_FAST: i32 = 55;
pub const ECL_OPCODE_MOVE_POSITION_INTERP_LINEAR: i32 = 56;
pub const ECL_OPCODE_MOVE_POSITION_INTERP_DECELERATE: i32 = 57;
pub const ECL_OPCODE_MOVE_POSITION_INTERP_DECELERATE_FAST: i32 = 58;
pub const ECL_OPCODE_MOVE_POSITION_INTERP_ACCELERATE: i32 = 59;
pub const ECL_OPCODE_MOVE_POSITION_INTERP_ACCELERATE_FAST: i32 = 60;
pub const ECL_OPCODE_MOVE_AS_INTERP_DECELERATE: i32 = 61;
pub const ECL_OPCODE_MOVE_AS_INTERP_DECELERATE_FAST: i32 = 62;
pub const ECL_OPCODE_MOVE_AS_INTERP_ACCELERATE: i32 = 63;
pub const ECL_OPCODE_MOVE_AS_INTERP_ACCELERATE_FAST: i32 = 64;
pub const ECL_OPCODE_MOVE_BOUNDS_SET: i32 = 65;
pub const ECL_OPCODE_MOVE_BOUNDS_DISABLE: i32 = 66;
pub const ECL_OPCODE_BULLET_FAN_AIMED: i32 = 67;
pub const ECL_OPCODE_BULLET_FAN: i32 = 68;
pub const ECL_OPCODE_BULLET_CIRCLE_AIMED: i32 = 69;
pub const ECL_OPCODE_BULLET_CIRCLE: i32 = 70;
pub const ECL_OPCODE_BULLET_OFFSET_CIRCLE_AIMED: i32 = 71;
pub const ECL_OPCODE_BULLET_OFFSET_CIRCLE: i32 = 72;
pub const ECL_OPCODE_BULLET_RANDOM_ANGLE: i32 = 73;
pub const ECL_OPCODE_BULLET_RANDOM_SPEED: i32 = 74;
pub const ECL_OPCODE_BULLET_RANDOM: i32 = 75;
pub const ECL_OPCODE_SHOOT_INTERVAL: i32 = 76;
pub const ECL_OPCODE_SHOOT_INTERVAL_DELAYED: i32 = 77;
pub const ECL_OPCODE_SHOOT_DISABLE: i32 = 78;
pub const ECL_OPCODE_SHOOT_ENABLE: i32 = 79;
pub const ECL_OPCODE_SHOOT_NOW: i32 = 80;
pub const ECL_OPCODE_SHOOT_OFFSET: i32 = 81;
pub const ECL_OPCODE_BULLET_EFFECTS: i32 = 82;
pub const ECL_OPCODE_BULLET_CANCEL: i32 = 83;
pub const ECL_OPCODE_BULLET_SOUND: i32 = 84;
pub const ECL_OPCODE_LASER_CREATE: i32 = 85;
pub const ECL_OPCODE_LASER_CREATE_AIMED: i32 = 86;
pub const ECL_OPCODE_LASER_INDEX: i32 = 87;
pub const ECL_OPCODE_LASER_ROTATE: i32 = 88;
pub const ECL_OPCODE_LASER_ROTATE_FROM_PLAYER: i32 = 89;
pub const ECL_OPCODE_LASER_OFFSET: i32 = 90;
pub const ECL_OPCODE_LASER_TEST: i32 = 91;
pub const ECL_OPCODE_LASER_CANCEL: i32 = 92;
pub const ECL_OPCODE_SPELLCARD_START: i32 = 93;
pub const ECL_OPCODE_SPELLCARD_END: i32 = 94;
pub const ECL_OPCODE_ENEMY_CREATE: i32 = 95;
pub const ECL_OPCODE_ENEMY_KILL_ALL: i32 = 96;
pub const ECL_OPCODE_ANM_SET_MAIN: i32 = 97;
pub const ECL_OPCODE_ANM_SET_POSES: i32 = 98;
pub const ECL_OPCODE_ANM_SET_SLOT: i32 = 99;
pub const ECL_OPCODE_ANM_DEATH_EFFECTS: i32 = 100;
pub const ECL_OPCODE_BOSS_SET: i32 = 101;
pub const ECL_OPCODE_SPELLCARD_EFFECT: i32 = 102;
pub const ECL_OPCODE_ENEMY_SET_HITBOX: i32 = 103;
pub const ECL_OPCODE_ENEMY_FLAG_COLLISION: i32 = 104;
pub const ECL_OPCODE_ENEMY_FLAG_CAN_TAKE_DAMAGE: i32 = 105;
pub const ECL_OPCODE_EFFECT_SOUND: i32 = 106;
pub const ECL_OPCODE_ENEMY_FLAGS_DEATH: i32 = 107;
pub const ECL_OPCODE_DEATH_CALLBACK_SUB: i32 = 108;
pub const ECL_OPCODE_ENEMY_INTERRUPT_SET: i32 = 109;
pub const ECL_OPCODE_ENEMY_INTERRUPT: i32 = 110;
pub const ECL_OPCODE_ENEMY_LIFE_SET: i32 = 111;
pub const ECL_OPCODE_PHASE_TIMER_SET: i32 = 112;
pub const ECL_OPCODE_LIFE_CALLBACK_THRESHOLD: i32 = 113;
pub const ECL_OPCODE_LIFE_CALLBACK_SUB: i32 = 114;
pub const ECL_OPCODE_TIMER_CALLBACK_THRESHOLD: i32 = 115;
pub const ECL_OPCODE_TIMER_CALLBACK_SUB: i32 = 116;
pub const ECL_OPCODE_ENEMY_FLAG_INTERACTABLE: i32 = 117;
pub const ECL_OPCODE_EFFECT_PARTICLE: i32 = 118;
pub const ECL_OPCODE_DROP_ITEMS: i32 = 119;
pub const ECL_OPCODE_ANM_FLAG_ROTATION: i32 = 120;
pub const ECL_OPCODE_EX_INS_CALL: i32 = 121;
pub const ECL_OPCODE_EX_INS_REPEAT: i32 = 122;
pub const ECL_OPCODE_ECL_TIME_ADD: i32 = 123;
pub const ECL_OPCODE_DROP_ITEM_ID: i32 = 124;
pub const ECL_OPCODE_STD_UNPAUSE: i32 = 125;
pub const ECL_OPCODE_BOSS_SET_LIFE_COUNT: i32 = 126;
pub const ECL_OPCODE_DEBUG_WATCH: i32 = 127;
pub const ECL_OPCODE_ANM_INTERRUPT_MAIN: i32 = 128;
pub const ECL_OPCODE_ANM_INTERRUPT_SLOT: i32 = 129;
pub const ECL_OPCODE_ENEMY_FLAG_DISABLE_CALLSTACK: i32 = 130;
pub const ECL_OPCODE_BULLET_RANK_INFLUENCE: i32 = 131;
pub const ECL_OPCODE_ENEMY_FLAG_INVISIBLE: i32 = 132;
pub const ECL_OPCODE_PHASE_ADVANCE: i32 = 133;
pub const ECL_OPCODE_LASER_CLEAR_ALL: i32 = 134;
pub const ECL_OPCODE_SPELLCARD_FLAG_TIMEOUT: i32 = 135;

// ---------------------------------------------------------------------------
// TimelineOpcode
// ---------------------------------------------------------------------------

pub const TIMELINE_OPCODE_ENEMY_CREATE: i32 = 0;
pub const TIMELINE_OPCODE_DUMMY_CREATE: i32 = 1;
pub const TIMELINE_OPCODE_ENEMY_CREATE_MIRROR: i32 = 2;
pub const TIMELINE_OPCODE_DUMMY_CREATE_MIRROR: i32 = 3;
pub const TIMELINE_OPCODE_ENEMY_CREATE_RANDOM: i32 = 4;
pub const TIMELINE_OPCODE_DUMMY_CREATE_RANDOM: i32 = 5;
pub const TIMELINE_OPCODE_ENEMY_CREATE_MIRROR_RANDOM: i32 = 6;
pub const TIMELINE_OPCODE_DUMMY_CREATE_MIRROR_RANDOM: i32 = 7;
pub const TIMELINE_OPCODE_MSG_READ: i32 = 8;
pub const TIMELINE_OPCODE_MSG_WAIT: i32 = 9;
pub const TIMELINE_OPCODE_BOSS_INTERRUPT: i32 = 10;
pub const TIMELINE_OPCODE_PLAYER_POWER: i32 = 11;
pub const TIMELINE_OPCODE_BOSS_WAIT: i32 = 12;

// ---------------------------------------------------------------------------
// Globals
// ---------------------------------------------------------------------------

pub static g_SpellcardScore: [i32; 64] = [
    // Stage 1
    200000, 200000, 200000, // Stage 2
    200000, 200000, 200000, 200000, // Stage 3
    250000, 250000, 250000, 250000, 250000, 250000, 250000, // Stage 4
    300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000, 300000,
    300000, 300000, 300000, 300000, // Stage 5
    400000, 400000, 400000, 400000, 400000, 400000, 400000, 400000, // Stage 6
    500000, 500000, 500000, 500000, 500000, 500000, 600000, 600000, 600000, 600000, 600000, // Extra
    700000, 700000, 700000, 700000, 700000, 700000, 700000, 700000, 700000, 700000, 700000, 700000, 700000,
];

pub static mut g_EclExInsn: [ExInsn; 17] = [
    ExInsCirnoRainbowBallJank,
    ExInsShootAtRandomArea,
    ExInsShootStarPattern,
    ExInsPatchouliShottypeSetVars,
    ExInsStage56Func4,
    ExInsStage5Func5,
    ExInsBatWingEffect,
    ExInsStage6Func7,
    ExInsStage6Func8,
    ExInsStage6Func9,
    ExInsBatTransformation,
    ExInsStage6Func11,
    ExInsStage4Func12,
    ExInsStageXFunc13,
    ExInsStageXFunc14,
    ExInsStageXFunc15,
    ExInsFlandreFinalContextUpdate,
];

/// `ChainElem g_EclManagerCalcChain; // unused`
pub static mut g_EclManagerCalcChain: ChainElem = ChainElem::zeroed();

#[repr(C)]
#[derive(Copy, Clone)]
pub struct EclManagerExtraData {
    pub pad0: [u8; 0x80],
    pub starAngleTable: [f32; 6],
    pub pad1: [u8; 0x68],
    pub coords: [D3DXVECTOR3; 8],
}

impl Default for EclManagerExtraData {
    fn default() -> EclManagerExtraData {
        unsafe { core::mem::zeroed() }
    }
}

pub struct EclManager {
    pub eclFile: *mut EclRawHeader,
    pub subTable: *mut *mut EclRawInstr,
    pub timeline: *mut TimelineInstr,
    pub extra: EclManagerExtraData,
}

impl EclManager {
    pub const fn new() -> EclManager {
        unsafe { core::mem::zeroed() }
    }

    pub unsafe fn Load(&mut self, eclPath: &str) -> ZunResult {
        self.eclFile = FileSystem::OpenPath(eclPath, 0) as *mut EclRawHeader;
        if self.eclFile.is_null() {
            g_GameErrorContext.Log(TH_ERR_ECLMANAGER_ENEMY_DATA_CORRUPT);
            return ZUN_ERROR;
        }

        let base = self.eclFile as *mut u8;
        let timelineOffset = (*self.eclFile).timelineOffsets[0];
        self.timeline = base.add(timelineOffset as usize) as *mut TimelineInstr;

        let subCount = (*self.eclFile).subCount as i32;
        if subCount > 0 {
            let table = ZUN_ALLOC(subCount as usize * core::mem::size_of::<*mut EclRawInstr>())
                as *mut *mut EclRawInstr;
            let offsets = EclRawHeader_subOffsets(self.eclFile);
            for i in 0..subCount as usize {
                *table.add(i) = base.add(*offsets.add(i) as usize) as *mut EclRawInstr;
            }
            self.subTable = table;
        } else {
            self.subTable = null_mut();
        }
        ZUN_SUCCESS
    }

    pub unsafe fn Unload(&mut self) {
        if !self.subTable.is_null() {
            ZUN_FREE(self.subTable as *mut u8);
            self.subTable = null_mut();
        }
        if !self.eclFile.is_null() {
            ZUN_FREE(self.eclFile as *mut u8);
        }
        self.eclFile = null_mut();
    }

    pub unsafe fn SetContextSub(&mut self, ctx: *mut EclContext, subId: i16) -> ZunResult {
        (*ctx).currentInstr = *self.subTable.add(subId as usize);
        (*ctx).time.SetCurrent(0);
        (*ctx).subId = subId as u16;
        ZUN_SUCCESS
    }

    /// `EclManager::RunEcl` — the ECL interpreter.
    pub unsafe fn RunEcl(&mut self, enemy: *mut Enemy) -> ZunResult {
        let mut curInstr: *mut EclRawInstr;
        let mut args: *mut u8;
        let mut genericInt: i32;
        let mut genericFloat: f32;

        'restart_sub_changed: loop {
            curInstr = (*enemy).currentContext.currentInstr;
            if (*enemy).pendingInterrupt >= 0 {
                // goto run_interrupt
                (*enemy).currentContext.currentInstr =
                    offset_ptr(curInstr, (*curInstr).offsetToNext as isize);
                if !(*enemy).flags.disableCallStack {
                    (*enemy).savedContextStack[(*enemy).stackDepth as usize] = (*enemy).currentContext;
                }
                let interruptSub = (*enemy).interrupts[(*enemy).pendingInterrupt as usize];
                self.SetContextSub(&mut (*enemy).currentContext, interruptSub as i16);
                if (*enemy).stackDepth < MAX_ECL_STACK_DEPTH {
                    (*enemy).stackDepth += 1;
                }
                (*enemy).pendingInterrupt = -1;
                continue 'restart_sub_changed;
            }

            while (*enemy).currentContext.time == (*curInstr).time {
                if ((*curInstr).skipForDifficulty & (1u8 << (g_GameManager.difficulty as u32))) != 0
                {
                    args = EclRawInstr_args(curInstr);
                    match (*curInstr).opCode as i32 {
                        ECL_OPCODE_ENEMY_DELETE => return ZUN_ERROR,
                        ECL_OPCODE_LOOP => {
                            genericInt = *EclGetVar(enemy, args.add(8) as *mut i32, null_mut());
                            genericInt -= 1;
                            EclSetVar(enemy, read_arg_i32(args, 2), &mut genericInt as *mut i32 as *mut c_void);
                            if genericInt <= 0 {
                                // break out of the match: go to next_instruction
                            } else {
                                // fallthrough to handle_jump
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_JUMP => {
                            (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                            curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                            continue;
                        }
                        ECL_OPCODE_SET_INT | ECL_OPCODE_SET_FLOAT => {
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut c_void,
                            );
                        }
                        ECL_OPCODE_MATH_REDUCE_ANGLE => {
                            genericFloat = *(EclGetVar(enemy, args as *mut i32, null_mut()) as *mut f32);
                            genericFloat = ReduceAngle(genericFloat);
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut genericFloat as *mut f32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_INT_RAND => {
                            let range = *EclGetVar(enemy, args.add(4) as *mut i32, null_mut());
                            genericInt = g_Rng.GetRandomU32InRange(range as u32) as i32;
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut genericInt as *mut i32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_INT_RAND_MIN => {
                            let range = *EclGetVar(enemy, args.add(4) as *mut i32, null_mut());
                            let minVal = *EclGetVar(enemy, args.add(8) as *mut i32, null_mut());
                            genericInt = g_Rng.GetRandomU32InRange(range as u32) as i32;
                            genericInt += minVal;
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut genericInt as *mut i32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_FLOAT_RAND => {
                            let range = *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            genericFloat = g_Rng.GetRandomF32InRange(range);
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut genericFloat as *mut f32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_FLOAT_RAND_MIN => {
                            let range = *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            let minVal = *EclGetVarFloat(enemy, args.add(8) as *mut f32, null_mut());
                            genericFloat = g_Rng.GetRandomF32InRange(range);
                            genericFloat += minVal;
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut genericFloat as *mut f32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_VAR_SELF_X => {
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut (*enemy).position.x as *mut f32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_VAR_SELF_Y => {
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut (*enemy).position.y as *mut f32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_SET_VAR_SELF_Z => {
                            EclSetVar(
                                enemy,
                                read_arg_i32(args, 0),
                                &mut (*enemy).position.z as *mut f32 as *mut c_void,
                            );
                        }
                        ECL_OPCODE_MATH_INT_ADD | ECL_OPCODE_MATH_FLOAT_ADD => {
                            EclMathAdd(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut i32,
                                args.add(8) as *mut i32,
                            );
                        }
                        ECL_OPCODE_MATH_INC => {
                            let var = EclGetVar(enemy, args as *mut i32, null_mut());
                            *var += 1;
                        }
                        ECL_OPCODE_MATH_DEC => {
                            let var = EclGetVar(enemy, args as *mut i32, null_mut());
                            *var -= 1;
                        }
                        ECL_OPCODE_MATH_INT_SUB | ECL_OPCODE_MATH_FLOAT_SUB => {
                            EclMathSub(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut i32,
                                args.add(8) as *mut i32,
                            );
                        }
                        ECL_OPCODE_MATH_INT_MUL | ECL_OPCODE_MATH_FLOAT_MUL => {
                            EclMathMul(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut i32,
                                args.add(8) as *mut i32,
                            );
                        }
                        ECL_OPCODE_MATH_INT_DIV | ECL_OPCODE_MATH_FLOAT_DIV => {
                            EclMathDiv(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut i32,
                                args.add(8) as *mut i32,
                            );
                        }
                        ECL_OPCODE_MATH_INT_MOD | ECL_OPCODE_MATH_FLOAT_MOD => {
                            EclMathMod(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut i32,
                                args.add(8) as *mut i32,
                            );
                        }
                        ECL_OPCODE_MATH_LINE_ANGLE => {
                            EclMathLineAngle(
                                enemy,
                                read_arg_i32(args, 0),
                                args.add(4) as *mut f32,
                                args.add(8) as *mut f32,
                                args.add(12) as *mut f32,
                                args.add(16) as *mut f32,
                            );
                        }
                        ECL_OPCODE_CMP_INT => {
                            let lhs = *EclGetVar(enemy, args as *mut i32, null_mut());
                            let rhs = *EclGetVar(enemy, args.add(4) as *mut i32, null_mut());
                            (*enemy).currentContext.compareRegister = if lhs == rhs {
                                0
                            } else if lhs < rhs {
                                -1
                            } else {
                                1
                            };
                        }
                        ECL_OPCODE_CMP_FLOAT => {
                            let lhs = *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            let rhs = *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            (*enemy).currentContext.compareRegister = if lhs == rhs {
                                0
                            } else if lhs < rhs {
                                -1
                            } else {
                                1
                            };
                        }
                        ECL_OPCODE_JUMP_LSS => {
                            if (*enemy).currentContext.compareRegister < 0 {
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_JUMP_LEQ => {
                            if (*enemy).currentContext.compareRegister <= 0 {
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_JUMP_EQU => {
                            if (*enemy).currentContext.compareRegister == 0 {
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_JUMP_GRE => {
                            if (*enemy).currentContext.compareRegister > 0 {
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_JUMP_GEQ => {
                            if (*enemy).currentContext.compareRegister >= 0 {
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_JUMP_NEQ => {
                            if (*enemy).currentContext.compareRegister != 0 {
                                (*enemy).currentContext.time.current = read_arg_i32(args, 0);
                                curInstr = offset_ptr(curInstr, read_arg_i32(args, 1) as isize);
                                continue;
                            }
                        }
                        ECL_OPCODE_CALL => {
                            ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                            continue 'restart_sub_changed;
                        }
                        ECL_OPCODE_RET => {
                            if (*enemy).flags.disableCallStack {
                                ReportEclError("error : no Stack Ret\n");
                            }
                            (*enemy).stackDepth -= 1;
                            (*enemy).currentContext =
                                (*enemy).savedContextStack[(*enemy).stackDepth as usize];
                            continue 'restart_sub_changed;
                        }
                        ECL_OPCODE_CALL_LSS => {
                            genericInt = *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            if genericInt < read_arg_i32(args, 4) {
                                ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                                continue 'restart_sub_changed;
                            }
                        }
                        ECL_OPCODE_CALL_LEQ => {
                            genericInt = *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            if genericInt <= read_arg_i32(args, 4) {
                                ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                                continue 'restart_sub_changed;
                            }
                        }
                        ECL_OPCODE_CALL_EQU => {
                            genericInt = *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            if genericInt == read_arg_i32(args, 4) {
                                ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                                continue 'restart_sub_changed;
                            }
                        }
                        ECL_OPCODE_CALL_GRE => {
                            genericInt = *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            if genericInt > read_arg_i32(args, 4) {
                                ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                                continue 'restart_sub_changed;
                            }
                        }
                        ECL_OPCODE_CALL_GEQ => {
                            genericInt = *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            if genericInt >= read_arg_i32(args, 4) {
                                ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                                continue 'restart_sub_changed;
                            }
                        }
                        ECL_OPCODE_CALL_NEQ => {
                            genericInt = *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            if genericInt != read_arg_i32(args, 4) {
                                ecl_call(self, enemy, curInstr, args, read_arg_i32(args, 0));
                                continue 'restart_sub_changed;
                            }
                        }
                        ECL_OPCODE_ANM_SET_MAIN => {
                            (*g_AnmManager).SetScript(
                                &mut (*enemy).primaryVm,
                                read_arg_i32(args, 0) + ANM_SCRIPT_ENEMY_START,
                            );
                        }
                        ECL_OPCODE_ANM_SET_SLOT => {
                            let slot = read_arg_i32(args, 0);
                            if slot >= ENEMY_ANM_SLOTS as i32 {
                                ReportEclError("error : sub anim overflow\n");
                            }
                            (*g_AnmManager).SetScript(
                                &mut (*enemy).vms[slot as usize],
                                read_arg_i32(args, 1) + ANM_SCRIPT_ENEMY_START,
                            );
                        }
                        ECL_OPCODE_MOVE_POSITION => {
                            let mut newPos = core::ptr::read_unaligned(args as *const D3DXVECTOR3);
                            newPos.x = *EclGetVarFloat(enemy, &mut newPos.x as *mut f32, null_mut());
                            newPos.y = *EclGetVarFloat(enemy, &mut newPos.y as *mut f32, null_mut());
                            newPos.z = *EclGetVarFloat(enemy, &mut newPos.z as *mut f32, null_mut());
                            (*enemy).position = newPos;
                            (*enemy).ClampPos();
                        }
                        ECL_OPCODE_MOVE_AXIS_SPEED => {
                            let mut newSpeed = core::ptr::read_unaligned(args as *const D3DXVECTOR3);
                            newSpeed.x =
                                *EclGetVarFloat(enemy, &mut newSpeed.x as *mut f32, null_mut());
                            newSpeed.y =
                                *EclGetVarFloat(enemy, &mut newSpeed.y as *mut f32, null_mut());
                            newSpeed.z =
                                *EclGetVarFloat(enemy, &mut newSpeed.z as *mut f32, null_mut());
                            (*enemy).axisSpeed = newSpeed;
                            (*enemy).flags.movementMode = EnemyMove_AxisSpeed;
                        }
                        ECL_OPCODE_MOVE_VELOCITY => {
                            // BUG: This instruction is encoded with 2 floats, not 3.
                            (*enemy).angle =
                                *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            (*enemy).speed =
                                *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            (*enemy).flags.movementMode = EnemyMove_Velocity;
                        }
                        ECL_OPCODE_MOVE_ANGULAR_VELOCITY => {
                            // BUG: This instruction is encoded with 1 float, not 3.
                            (*enemy).angularVelocity =
                                *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            (*enemy).flags.movementMode = EnemyMove_Velocity;
                        }
                        ECL_OPCODE_MOVE_TOWARDS_PLAYER => {
                            // BUG: This instruction is encoded with 2 floats, not 3.
                            (*enemy).angle = g_Player.AngleToPlayer(&mut (*enemy).position)
                                + *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            (*enemy).speed =
                                *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            (*enemy).flags.movementMode = EnemyMove_Velocity;
                        }
                        ECL_OPCODE_MOVE_SPEED => {
                            // BUG: This instruction is encoded with 1 float, not 3.
                            (*enemy).speed =
                                *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            (*enemy).flags.movementMode = EnemyMove_Velocity;
                        }
                        ECL_OPCODE_MOVE_ACCELERATION => {
                            // BUG: This instruction is encoded with 1 float, not 3.
                            (*enemy).acceleration =
                                *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            (*enemy).flags.movementMode = EnemyMove_Velocity;
                        }
                        ECL_OPCODE_BULLET_FAN_AIMED
                        | ECL_OPCODE_BULLET_FAN
                        | ECL_OPCODE_BULLET_CIRCLE_AIMED
                        | ECL_OPCODE_BULLET_CIRCLE
                        | ECL_OPCODE_BULLET_OFFSET_CIRCLE_AIMED
                        | ECL_OPCODE_BULLET_OFFSET_CIRCLE
                        | ECL_OPCODE_BULLET_RANDOM_ANGLE
                        | ECL_OPCODE_BULLET_RANDOM_SPEED
                        | ECL_OPCODE_BULLET_RANDOM => {
                            let mut bulletArgs =
                                core::ptr::read_unaligned(args as *const EclRawInstrBulletArgs);
                            let shooter = &mut (*enemy).bulletProps;
                            shooter.sprite = bulletArgs.sprite;
                            shooter.aimMode =
                                ((*curInstr).opCode as i32 - ECL_OPCODE_BULLET_FAN_AIMED) as u16;
                            shooter.count1 =
                                *EclGetVar(enemy, &mut bulletArgs.count1 as *mut i32, null_mut())
                                    as i16;
                            shooter.count1 = (shooter.count1 as i32
                                + g_GameManager.RankLerpInt(
                                    (*enemy).bulletRankAmount1Low as i32,
                                    (*enemy).bulletRankAmount1High as i32,
                                )) as i16;
                            if shooter.count1 <= 0 {
                                shooter.count1 = 1;
                            }
                            shooter.count2 =
                                *EclGetVar(enemy, &mut bulletArgs.count2 as *mut i32, null_mut())
                                    as i16;
                            shooter.count2 = (shooter.count2 as i32
                                + g_GameManager.RankLerpInt(
                                    (*enemy).bulletRankAmount2Low as i32,
                                    (*enemy).bulletRankAmount2High as i32,
                                )) as i16;
                            if shooter.count2 <= 0 {
                                shooter.count2 = 1;
                            }
                            shooter.position = (*enemy).position + (*enemy).shootOffset;
                            shooter.angle1 = *EclGetVarFloat(
                                enemy,
                                &mut bulletArgs.angle1 as *mut f32,
                                null_mut(),
                            );
                            shooter.angle1 = ReduceAngle(shooter.angle1);
                            shooter.speed1 = *EclGetVarFloat(
                                enemy,
                                &mut bulletArgs.speed1 as *mut f32,
                                null_mut(),
                            );
                            if shooter.speed1 != 0.0 {
                                shooter.speed1 += g_GameManager.RankLerpFloat(
                                    (*enemy).bulletRankSpeedLow,
                                    (*enemy).bulletRankSpeedHigh,
                                );
                                if shooter.speed1 < 0.3 {
                                    shooter.speed1 = 0.3;
                                }
                            }
                            shooter.angle2 = *EclGetVarFloat(
                                enemy,
                                &mut bulletArgs.angle2 as *mut f32,
                                null_mut(),
                            );
                            shooter.speed2 = *EclGetVarFloat(
                                enemy,
                                &mut bulletArgs.speed2 as *mut f32,
                                null_mut(),
                            );
                            shooter.speed2 += g_GameManager.RankLerpFloat(
                                (*enemy).bulletRankSpeedLow,
                                (*enemy).bulletRankSpeedHigh,
                            ) / 2.0;
                            if shooter.speed2 < 0.3 {
                                shooter.speed2 = 0.3;
                            }
                            shooter.unk_4a = 0;
                            shooter.flags = bulletArgs.flags as u32;
                            genericInt = bulletArgs.color as i32;
                            shooter.color =
                                *EclGetVar(enemy, &mut genericInt as *mut i32, null_mut()) as i16;
                            if !(*enemy).flags.shootingDisabled {
                                g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
                            }
                        }
                        ECL_OPCODE_BULLET_EFFECTS => {
                            (*enemy).bulletProps.exInts[0] =
                                *EclGetVar(enemy, args as *mut i32, null_mut());
                            (*enemy).bulletProps.exInts[1] =
                                *EclGetVar(enemy, args.add(4) as *mut i32, null_mut());
                            (*enemy).bulletProps.exInts[2] =
                                *EclGetVar(enemy, args.add(8) as *mut i32, null_mut());
                            (*enemy).bulletProps.exInts[3] =
                                *EclGetVar(enemy, args.add(12) as *mut i32, null_mut());
                            (*enemy).bulletProps.exFloats[0] =
                                *EclGetVarFloat(enemy, args.add(16) as *mut f32, null_mut());
                            (*enemy).bulletProps.exFloats[1] =
                                *EclGetVarFloat(enemy, args.add(20) as *mut f32, null_mut());
                            (*enemy).bulletProps.exFloats[2] =
                                *EclGetVarFloat(enemy, args.add(24) as *mut f32, null_mut());
                            (*enemy).bulletProps.exFloats[3] =
                                *EclGetVarFloat(enemy, args.add(28) as *mut f32, null_mut());
                        }
                        ECL_OPCODE_ANM_DEATH_EFFECTS => {
                            let deathArgs = core::ptr::read_unaligned(
                                args as *const EclRawInstrAnmSetDeathArgs,
                            );
                            (*enemy).deathParticle = deathArgs.deathParticle as u8;
                            (*enemy).deathSparkParticle = deathArgs.deathSparkParticle as u8;
                            (*enemy).unkParticle = deathArgs.unkParticle as u8;
                        }
                        ECL_OPCODE_SHOOT_INTERVAL => {
                            (*enemy).shootInterval = read_arg_i32(args, 0);
                            (*enemy).shootInterval += g_GameManager.RankLerpInt(
                                (*enemy).shootInterval / 5,
                                -(*enemy).shootInterval / 5,
                            );
                            (*enemy).shootIntervalTimer.SetCurrent(0);
                        }
                        ECL_OPCODE_SHOOT_INTERVAL_DELAYED => {
                            (*enemy).shootInterval = read_arg_i32(args, 0);
                            (*enemy).shootInterval += g_GameManager.RankLerpInt(
                                (*enemy).shootInterval / 5,
                                -(*enemy).shootInterval / 5,
                            );
                            if (*enemy).shootInterval != 0 {
                                (*enemy).shootIntervalTimer.SetCurrent(
                                    g_Rng.GetRandomU32InRange((*enemy).shootInterval as u32) as i32,
                                );
                            }
                        }
                        ECL_OPCODE_SHOOT_DISABLE => {
                            (*enemy).flags.shootingDisabled = true;
                        }
                        ECL_OPCODE_SHOOT_ENABLE => {
                            (*enemy).flags.shootingDisabled = false;
                        }
                        ECL_OPCODE_SHOOT_NOW => {
                            (*enemy).bulletProps.position =
                                (*enemy).position + (*enemy).shootOffset;
                            g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
                        }
                        ECL_OPCODE_SHOOT_OFFSET => {
                            (*enemy).shootOffset.x =
                                *EclGetVarFloat(enemy, args as *mut f32, null_mut());
                            (*enemy).shootOffset.y =
                                *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            (*enemy).shootOffset.z =
                                *EclGetVarFloat(enemy, args.add(8) as *mut f32, null_mut());
                        }
                        ECL_OPCODE_LASER_CREATE | ECL_OPCODE_LASER_CREATE_AIMED => {
                            let laserArgs =
                                core::ptr::read_unaligned(args as *const EclRawInstrLaserArgs);
                            let shooter = &mut (*enemy).laserProps;
                            shooter.position = (*enemy).position + (*enemy).shootOffset;
                            shooter.sprite = laserArgs.sprite;
                            shooter.color = laserArgs.color;
                            shooter.angle1 =
                                *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
                            shooter.speed1 =
                                *EclGetVarFloat(enemy, args.add(8) as *mut f32, null_mut());
                            shooter.startOffset =
                                *EclGetVarFloat(enemy, args.add(12) as *mut f32, null_mut());
                            shooter.endOffset =
                                *EclGetVarFloat(enemy, args.add(16) as *mut f32, null_mut());
                            shooter.maxLength =
                                *EclGetVarFloat(enemy, args.add(20) as *mut f32, null_mut());
                            shooter.maxWidth = laserArgs.maxWidth;
                            shooter.startTime = laserArgs.startTime;
                            shooter.duration = laserArgs.duration;
                            shooter.despawnDuration = laserArgs.despawnDuration;
                            shooter.hitboxStartTime = laserArgs.hitboxStartTime;
                            shooter.hitboxEndDelay = laserArgs.hitboxEndDelay;
                            shooter.flags = laserArgs.flags as u32;
                            if (*curInstr).opCode as i32 == ECL_OPCODE_LASER_CREATE_AIMED {
                                shooter.aimMode = LASER_AIMED;
                            } else {
                                shooter.aimMode = LASER_UNAIMED;
                            }
                            (*enemy).lasers[(*enemy).laserStore as usize] =
                                g_BulletManager.SpawnLaserPattern(shooter);
                        }
                        ECL_OPCODE_LASER_INDEX => {
                            (*enemy).laserStore =
                                *EclGetVar(enemy, args as *mut i32, null_mut());
                        }
                        ECL_OPCODE_LASER_ROTATE => {
                            let idx = read_arg_i32(args, 0);
                            let laser = (*enemy).lasers[idx as usize];
                            if !laser.is_null() {
                                (*laser).angle += *EclGetVarFloat(
                                    enemy,
                                    args.add(4) as *mut f32,
                                    null_mut(),
                                );
                            }
                        }
                        ECL_OPCODE_LASER_ROTATE_FROM_PLAYER => {
                            let idx = read_arg_i32(args, 0);
                            let laser = (*enemy).lasers[idx as usize];
                            if !laser.is_null() {
                                (*laser).angle =
                                    g_Player.AngleToPlayer(&mut (*laser).pos)
                                        + *EclGetVarFloat(
                                            enemy,
                                            args.add(4) as *mut f32,
                                            null_mut(),
                                        );
                            }
                        }
                        ECL_OPCODE_LASER_OFFSET => {
                            let offsetArgs = core::ptr::read_unaligned(
                                args as *const EclRawInstrLaserOffsetArgs,
                            );
                            let laser = (*enemy).lasers[offsetArgs.laserId as usize];
                            if !laser.is_null() {
                                (*laser).pos = (*enemy).position + offsetArgs.offset;
                            }
                        }
                        ECL_OPCODE_LASER_TEST => {
                            let idx = read_arg_i32(args, 0);
                            let laser = (*enemy).lasers[idx as usize];
                            if !laser.is_null() && (*laser).inUse != 0 {
                                (*enemy).currentContext.compareRegister = 0;
                            } else {
                                (*enemy).currentContext.compareRegister = 1;
                            }
                        }
                        ECL_OPCODE_LASER_CANCEL => {
                            let idx = read_arg_i32(args, 0);
                            let laser = (*enemy).lasers[idx as usize];
                            if !laser.is_null()
                                && (*laser).inUse != 0
                                && ((*laser).state as i32) < (LASER_STATE_DESPAWNING as i32)
                            {
                                (*laser).state = LASER_STATE_DESPAWNING as u8;
                                (*laser).timer.SetCurrent(0);
                            }
                        }
                        ECL_OPCODE_LASER_CLEAR_ALL => {
                            for i in 0..MAX_LASERS_PER_ENEMY {
                                (*enemy).lasers[i] = null_mut();
                            }
                        }
                        ECL_OPCODE_BOSS_SET => {
                            let bossId = read_arg_i32(args, 0);
                            if bossId >= 0 {
                                g_EnemyManager.bosses[bossId as usize] = enemy;
                                g_Gui.SetBossPresent(true);
                                g_Gui.bossHealthBarValue = 1.0;
                                (*enemy).flags.isBoss = true;
                                (*enemy).bossId = bossId as u8;
                            } else {
                                g_Gui.SetBossPresent(false);
                                g_EnemyManager.bosses[(*enemy).bossId as usize] = null_mut();
                                (*enemy).flags.isBoss = false;
                            }
                        }
                        ECL_OPCODE_SPELLCARD_EFFECT => {
                            let effectArgs = core::ptr::read_unaligned(
                                args as *const EclRawInstrSpellcardEffectArgs,
                            );
                            let effect = g_EffectManager.SpawnParticles(
                                PARTICLE_SPELL_ORBIT,
                                &mut (*enemy).position,
                                1,
                                *g_EffectsColor.add(effectArgs.colorId as usize),
                            );
                            (*enemy).spellEffects[(*enemy).spellEffectCount as usize] = effect;
                            (*(*enemy).spellEffects[(*enemy).spellEffectCount as usize]).direction =
                                effectArgs.direction;
                            (*enemy).spellEffectRadius = effectArgs.radius;
                            (*enemy).spellEffectCount += 1;
                        }
                        ECL_OPCODE_MOVE_VELOCITY_INTERP_DECELERATE => {
                            EclMoveDirTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Decelerate;
                        }
                        ECL_OPCODE_MOVE_VELOCITY_INTERP_DECELERATE_FAST => {
                            EclMoveDirTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_DecelerateFast;
                        }
                        ECL_OPCODE_MOVE_VELOCITY_INTERP_ACCELERATE => {
                            EclMoveDirTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Accelerate;
                        }
                        ECL_OPCODE_MOVE_VELOCITY_INTERP_ACCELERATE_FAST => {
                            EclMoveDirTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_AccelerateFast;
                        }
                        ECL_OPCODE_MOVE_POSITION_INTERP_LINEAR => {
                            EclMovePosTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Linear;
                        }
                        ECL_OPCODE_MOVE_POSITION_INTERP_DECELERATE => {
                            EclMovePosTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Decelerate;
                        }
                        ECL_OPCODE_MOVE_POSITION_INTERP_DECELERATE_FAST => {
                            EclMovePosTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_DecelerateFast;
                        }
                        ECL_OPCODE_MOVE_POSITION_INTERP_ACCELERATE => {
                            EclMovePosTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Accelerate;
                        }
                        ECL_OPCODE_MOVE_POSITION_INTERP_ACCELERATE_FAST => {
                            EclMovePosTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_AccelerateFast;
                        }
                        ECL_OPCODE_MOVE_AS_INTERP_DECELERATE => {
                            EclMoveTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Decelerate;
                        }
                        ECL_OPCODE_MOVE_AS_INTERP_DECELERATE_FAST => {
                            EclMoveTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_DecelerateFast;
                        }
                        ECL_OPCODE_MOVE_AS_INTERP_ACCELERATE => {
                            EclMoveTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_Accelerate;
                        }
                        ECL_OPCODE_MOVE_AS_INTERP_ACCELERATE_FAST => {
                            EclMoveTime(enemy, curInstr);
                            (*enemy).flags.moveInterpMode = EnemyInterp_AccelerateFast;
                        }
                        ECL_OPCODE_MOVE_BOUNDS_SET => {
                            (*enemy).moveLimit.left = read_arg_f32(args, 0);
                            (*enemy).moveLimit.top = read_arg_f32(args, 1);
                            (*enemy).moveLimit.right = read_arg_f32(args, 2);
                            (*enemy).moveLimit.bottom = read_arg_f32(args, 3);
                            (*enemy).flags.hasMovementBounds = true;
                        }
                        ECL_OPCODE_MOVE_BOUNDS_DISABLE => {
                            (*enemy).flags.hasMovementBounds = false;
                        }
                        ECL_OPCODE_MOVE_RAND => {
                            // BUG: This instruction is encoded with 2 floats, not 3.
                            let min = read_arg_f32(args, 0);
                            let max = read_arg_f32(args, 1);
                            (*enemy).angle = g_Rng.GetRandomF32InRange(max - min) + min;
                        }
                        ECL_OPCODE_MOVE_RAND_IN_BOUNDS => {
                            // BUG: This instruction is encoded with 2 floats, not 3.
                            let min = read_arg_f32(args, 0);
                            let max = read_arg_f32(args, 1);
                            (*enemy).angle = g_Rng.GetRandomF32InRange(max - min) + min;
                            if (*enemy).position.x < (*enemy).moveLimit.left + 96.0 {
                                if (*enemy).angle > ZUN_HALF_PI {
                                    (*enemy).angle = ZUN_PI - (*enemy).angle;
                                } else if (*enemy).angle < -ZUN_HALF_PI {
                                    (*enemy).angle = -ZUN_PI - (*enemy).angle;
                                }
                            }
                            if (*enemy).position.x > (*enemy).moveLimit.right - 96.0 {
                                if (*enemy).angle < ZUN_HALF_PI && (*enemy).angle >= 0.0 {
                                    (*enemy).angle = ZUN_PI - (*enemy).angle;
                                } else if (*enemy).angle > -ZUN_HALF_PI && (*enemy).angle <= 0.0 {
                                    (*enemy).angle = -ZUN_PI - (*enemy).angle;
                                }
                            }
                            if (*enemy).position.y < (*enemy).moveLimit.top + 48.0
                                && (*enemy).angle < 0.0
                            {
                                (*enemy).angle = -(*enemy).angle;
                            }
                            if (*enemy).position.y > (*enemy).moveLimit.bottom - 48.0
                                && (*enemy).angle > 0.0
                            {
                                (*enemy).angle = -(*enemy).angle;
                            }
                        }
                        ECL_OPCODE_ANM_SET_POSES => {
                            (*enemy).anmPoseDefault = read_arg_i16(args, 0);
                            (*enemy).anmPoseNeutralFromLeft = read_arg_i16(args, 1);
                            (*enemy).anmPoseNeutralFromRight = read_arg_i16(args, 2);
                            (*enemy).anmPoseLeft = read_arg_i16(args, 3);
                            (*enemy).anmPoseRight = read_arg_i16(args, 4);
                            (*enemy).anmPoseCurrent = EnemyPose_Default;
                        }
                        ECL_OPCODE_ENEMY_SET_HITBOX => {
                            (*enemy).hitboxSize.x = read_arg_f32(args, 0);
                            (*enemy).hitboxSize.y = read_arg_f32(args, 1);
                            (*enemy).hitboxSize.z = read_arg_f32(args, 2);
                        }
                        ECL_OPCODE_ENEMY_FLAG_COLLISION => {
                            (*enemy).flags.hasContactHitbox = read_arg_i32(args, 0) != 0;
                        }
                        ECL_OPCODE_ENEMY_FLAG_CAN_TAKE_DAMAGE => {
                            (*enemy).flags.isDamageable = read_arg_i32(args, 0) != 0;
                        }
                        ECL_OPCODE_EFFECT_SOUND => {
                            g_SoundPlayer.PlaySoundId(read_arg_i32(args, 0));
                        }
                        ECL_OPCODE_ENEMY_FLAGS_DEATH => {
                            (*enemy).flags.deathMode = read_arg_i32(args, 0) as u8;
                        }
                        ECL_OPCODE_DEATH_CALLBACK_SUB => {
                            (*enemy).deathCallbackSub = read_arg_i32(args, 0);
                        }
                        ECL_OPCODE_ENEMY_INTERRUPT_SET => {
                            (*enemy).interrupts[read_arg_i32(args, 1) as usize] =
                                read_arg_i32(args, 0);
                        }
                        ECL_OPCODE_ENEMY_INTERRUPT => {
                            (*enemy).pendingInterrupt = read_arg_i32(args, 0);
                            // goto run_interrupt
                            (*enemy).currentContext.currentInstr =
                                offset_ptr(curInstr, (*curInstr).offsetToNext as isize);
                            if !(*enemy).flags.disableCallStack {
                                (*enemy).savedContextStack[(*enemy).stackDepth as usize] =
                                    (*enemy).currentContext;
                            }
                            let interruptSub =
                                (*enemy).interrupts[(*enemy).pendingInterrupt as usize];
                            self.SetContextSub(
                                &mut (*enemy).currentContext,
                                interruptSub as i16,
                            );
                            if (*enemy).stackDepth < MAX_ECL_STACK_DEPTH {
                                (*enemy).stackDepth += 1;
                            }
                            (*enemy).pendingInterrupt = -1;
                            continue 'restart_sub_changed;
                        }
                        ECL_OPCODE_ENEMY_LIFE_SET => {
                            (*enemy).life = read_arg_i32(args, 0);
                            (*enemy).maxLife = read_arg_i32(args, 0);
                        }
                        ECL_OPCODE_SPELLCARD_START => {
                            g_Gui.ShowSpellcard(
                                read_arg_i16(args, 0) as i32,
                                cstr_str(args.add(4)),
                            );
                            (*addr_of_mut!(g_EnemyManager.spellcard)).isCapturing = TRUE;
                            (*addr_of_mut!(g_EnemyManager.spellcard)).ticksActive = 1;
                            let spellcardId = read_arg_i16(args, 1) as u32;
                            (*addr_of_mut!(g_EnemyManager.spellcard)).id = spellcardId;
                            (*addr_of_mut!(g_EnemyManager.spellcard)).captureScore =
                                g_SpellcardScore[spellcardId as usize];
                            g_BulletManager.CancelAllBullets();
                            g_Stage.spellcardState = SPELL_STATE_FADING_IN;
                            g_Stage.spellcardTicks = 0;
                            (*enemy).ResetRank();

                            let catk = &mut g_GameManager.catk[spellcardId as usize];
                            let mut csum: i32 = 0;
                            if g_GameManager.isInReplay == 0 {
                                let namePtr = args.add(4);
                                let nameLen = cstr_len(namePtr);
                                let copyLen = core::cmp::min(nameLen, catk.name.len() - 1);
                                for i in 0..catk.name.len() {
                                    catk.name[i] = 0;
                                }
                                for i in 0..copyLen {
                                    catk.name[i] = *namePtr.add(i) as _;
                                }
                                let mut idx = core::cmp::min(nameLen, catk.name.len() - 1);
                                while idx > 0 {
                                    idx -= 1;
                                    csum += catk.name[idx] as i32;
                                }
                                if catk.nameCsum != csum as u8 {
                                    catk.captures = 0;
                                    catk.attempts = 0;
                                    catk.nameCsum = csum as u8;
                                }
                                catk.captureScore =
                                    (*addr_of_mut!(g_EnemyManager.spellcard)).captureScore;
                                if catk.attempts < MAX_SPELL_ATTEMPTS {
                                    catk.attempts += 1;
                                }
                            }
                        }
                        ECL_OPCODE_SPELLCARD_END => {
                            if (*addr_of_mut!(g_EnemyManager.spellcard)).ticksActive != 0 {
                                g_Gui.EndEnemySpellcard();
                                if (*addr_of_mut!(g_EnemyManager.spellcard)).ticksActive == 1 {
                                    let _scoreIncrease =
                                        g_BulletManager.DespawnBulletsForScore(12800, BULLET_CANCEL);
                                    if (*addr_of_mut!(g_EnemyManager.spellcard)).isCapturing != 0 {
                                        let spellcardId = (*addr_of_mut!(g_EnemyManager.spellcard)).id
                                            as usize;
                                        let captureScore =
                                            (*addr_of_mut!(g_EnemyManager.spellcard)).captureScore;
                                        let scoreIncrease = captureScore
                                            + captureScore
                                                * g_Gui.SpellcardSecondsRemaining()
                                                / 10;
                                        g_Gui.ShowSpellcardBonus(scoreIncrease as u32);
                                        g_GameManager.AddScore(scoreIncrease);
                                        if g_GameManager.isInReplay == 0 {
                                            let catk = &mut g_GameManager.catk[spellcardId];
                                            catk.captures += 1;
                                            for i in (1..catk.recentShotTypes.len()).rev() {
                                                catk.recentShotTypes[i] =
                                                    catk.recentShotTypes[i - 1];
                                            }
                                            catk.recentShotTypes[0] =
                                                (g_GameManager.character * 2
                                                    + g_GameManager.shotType)
                                                    as u8;
                                        }
                                        g_GameManager.spellcardsCaptured += 1;
                                    }
                                }
                                (*addr_of_mut!(g_EnemyManager.spellcard)).ticksActive = 0;
                            }
                            g_Stage.spellcardState = SPELL_STATE_NOT_ACTIVE;
                        }
                        ECL_OPCODE_PHASE_TIMER_SET => {
                            (*enemy).phaseTimer.SetCurrent(read_arg_i32(args, 0));
                        }
                        ECL_OPCODE_LIFE_CALLBACK_THRESHOLD => {
                            (*enemy).lifeCallbackThreshold = read_arg_i32(args, 0);
                        }
                        ECL_OPCODE_LIFE_CALLBACK_SUB => {
                            (*enemy).lifeCallbackSub = read_arg_i32(args, 0);
                        }
                        ECL_OPCODE_TIMER_CALLBACK_THRESHOLD => {
                            (*enemy).timerCallbackThreshold = read_arg_i32(args, 0);
                            (*enemy).phaseTimer.SetCurrent(0);
                        }
                        ECL_OPCODE_TIMER_CALLBACK_SUB => {
                            (*enemy).timerCallbackSub = read_arg_i32(args, 0);
                        }
                        ECL_OPCODE_ENEMY_FLAG_INTERACTABLE => {
                            (*enemy).flags.isInteractable = read_arg_i32(args, 0) != 0;
                        }
                        ECL_OPCODE_EFFECT_PARTICLE => {
                            g_EffectManager.SpawnParticles(
                                read_arg_i32(args, 0),
                                &mut (*enemy).position,
                                read_arg_i32(args, 1),
                                read_arg_i32(args, 2) as u32,
                            );
                        }
                        ECL_OPCODE_DROP_ITEMS => {
                            for i in 0..read_arg_i32(args, 0) {
                                let mut pos = (*enemy).position;
                                pos.x += g_Rng.GetRandomF32InRange(ITEM_DROP_RANGE)
                                    - (ITEM_DROP_RANGE / 2.0);
                                pos.y += g_Rng.GetRandomF32InRange(ITEM_DROP_RANGE)
                                    - (ITEM_DROP_RANGE / 2.0);
                                if g_GameManager.currentPower < MAX_POWER {
                                    g_ItemManager.SpawnItem(
                                        &mut pos,
                                        if i == 0 { ITEM_POWER_BIG } else { ITEM_POWER_SMALL },
                                        ITEM_STATE_FALLING,
                                    );
                                } else {
                                    g_ItemManager.SpawnItem(
                                        &mut pos,
                                        ITEM_POINT,
                                        ITEM_STATE_FALLING,
                                    );
                                }
                            }
                        }
                        ECL_OPCODE_ANM_FLAG_ROTATION => {
                            (*enemy).flags.rotateAnm = read_arg_i32(args, 0) != 0;
                        }
                        ECL_OPCODE_EX_INS_CALL => {
                            g_EclExInsn[read_arg_i32(args, 0) as usize](enemy, curInstr);
                        }
                        ECL_OPCODE_EX_INS_REPEAT => {
                            let insn = read_arg_i32(args, 0);
                            if insn >= 0 {
                                (*enemy).currentContext.funcSetFunc =
                                    Some(g_EclExInsn[insn as usize]);
                            } else {
                                (*enemy).currentContext.funcSetFunc = None;
                            }
                        }
                        ECL_OPCODE_ECL_TIME_ADD => {
                            (*enemy).currentContext.time.Increment(*EclGetVar(
                                enemy,
                                args as *mut i32,
                                null_mut(),
                            ));
                        }
                        ECL_OPCODE_DROP_ITEM_ID => {
                            g_ItemManager.SpawnItem(
                                &mut (*enemy).position,
                                read_arg_i32(args, 0),
                                ITEM_STATE_FALLING,
                            );
                        }
                        ECL_OPCODE_STD_UNPAUSE => {
                            g_Stage.unpauseFlag = 1;
                        }
                        ECL_OPCODE_BOSS_SET_LIFE_COUNT => {
                            g_Gui.SetLives(read_arg_i32(args, 0));
                            g_GameManager.gameplayTicks += 1800;
                        }
                        ECL_OPCODE_ENEMY_CREATE => {
                            let mut createArgs = core::ptr::read_unaligned(
                                args as *const EclRawInstrEnemyCreateArgs,
                            );
                            createArgs.pos.x = *EclGetVarFloat(
                                enemy,
                                &mut createArgs.pos.x as *mut f32,
                                null_mut(),
                            );
                            createArgs.pos.y = *EclGetVarFloat(
                                enemy,
                                &mut createArgs.pos.y as *mut f32,
                                null_mut(),
                            );
                            createArgs.pos.z = *EclGetVarFloat(
                                enemy,
                                &mut createArgs.pos.z as *mut f32,
                                null_mut(),
                            );
                            g_EnemyManager.SpawnEnemy(
                                createArgs.subId,
                                &mut createArgs.pos,
                                createArgs.life,
                                createArgs.itemDrop,
                                createArgs.score,
                            );
                        }
                        ECL_OPCODE_ENEMY_KILL_ALL => {
                            let enemies = addr_of_mut!(g_EnemyManager.enemies) as *mut Enemy;
                            for i in 0..MAX_ENEMY_COUNT {
                                let currentEnemy = enemies.add(i);
                                if !(*currentEnemy).flags.isSlotOccupied {
                                    continue;
                                }
                                if (*currentEnemy).flags.isBoss {
                                    continue;
                                }
                                (*currentEnemy).life = 0;
                                if !(*currentEnemy).flags.isInteractable
                                    && IS_VALID_SUB_ID((*currentEnemy).deathCallbackSub)
                                {
                                    self.SetContextSub(
                                        &mut (*currentEnemy).currentContext,
                                        (*currentEnemy).deathCallbackSub as i16,
                                    );
                                    (*currentEnemy).deathCallbackSub = NO_SUB;
                                }
                            }
                        }
                        ECL_OPCODE_ANM_INTERRUPT_MAIN => {
                            (*enemy).primaryVm.pendingInterrupt = read_arg_i32(args, 0) as i16;
                        }
                        ECL_OPCODE_ANM_INTERRUPT_SLOT => {
                            let slot = read_arg_i32(args, 0);
                            (*enemy).vms[slot as usize].pendingInterrupt =
                                read_arg_i32(args, 1) as i16;
                        }
                        ECL_OPCODE_BULLET_CANCEL => {
                            g_BulletManager.CancelAllBullets();
                        }
                        ECL_OPCODE_BULLET_SOUND => {
                            let sfx = read_arg_i32(args, 0);
                            if sfx >= 0 {
                                (*enemy).bulletProps.shootSfx = sfx;
                                (*enemy).bulletProps.flags |= EX_SPAWN_SOUND;
                            } else {
                                (*enemy).bulletProps.flags &= !EX_SPAWN_SOUND;
                            }
                        }
                        ECL_OPCODE_ENEMY_FLAG_DISABLE_CALLSTACK => {
                            (*enemy).flags.disableCallStack = read_arg_i32(args, 0) != 0;
                        }
                        ECL_OPCODE_BULLET_RANK_INFLUENCE => {
                            (*enemy).bulletRankSpeedLow = read_arg_f32(args, 0);
                            (*enemy).bulletRankSpeedHigh = read_arg_f32(args, 1);
                            (*enemy).bulletRankAmount1Low = read_arg_i32(args, 2) as i16;
                            (*enemy).bulletRankAmount1High = read_arg_i32(args, 3) as i16;
                            (*enemy).bulletRankAmount2Low = read_arg_i32(args, 4) as i16;
                            (*enemy).bulletRankAmount2High = read_arg_i32(args, 5) as i16;
                        }
                        ECL_OPCODE_ENEMY_FLAG_INVISIBLE => {
                            (*enemy).flags.isInvisible = read_arg_i32(args, 0) != 0;
                        }
                        ECL_OPCODE_PHASE_ADVANCE => {
                            (*enemy).timerCallbackSub = (*enemy).deathCallbackSub;
                            (*enemy).phaseTimer.SetCurrent(0);
                        }
                        ECL_OPCODE_SPELLCARD_FLAG_TIMEOUT => {
                            (*enemy).flags.isTimeoutSpell = read_arg_i32(args, 0) != 0;
                        }
                        _ => {}
                    }
                }
                // next_instruction:
                curInstr = offset_ptr(curInstr, (*curInstr).offsetToNext as isize);
            }

            // Movement update.
            match (*enemy).flags.movementMode {
                EnemyMove_Velocity => {
                    (*enemy).angle = ReduceAngleAdd(
                        (*enemy).angle,
                        g_Supervisor.gameSpeed * (*enemy).angularVelocity,
                    );
                    (*enemy).speed += g_Supervisor.gameSpeed * (*enemy).acceleration;
                    sincosmul(&mut (*enemy).axisSpeed, (*enemy).angle, (*enemy).speed);
                    (*enemy).axisSpeed.z = 0.0;
                }
                EnemyMove_Interp => {
                    (*enemy).moveInterpTime.Decrement(1);
                    let mut interpVal = ((*enemy).moveInterpTime.current as f32
                        + (*enemy).moveInterpTime.subFrame)
                        / (*enemy).moveInterpDuration as f32;
                    if interpVal >= 1.0 {
                        interpVal = 1.0;
                    }
                    match (*enemy).flags.moveInterpMode {
                        EnemyInterp_Linear => {
                            interpVal = 1.0 - interpVal;
                        }
                        EnemyInterp_Decelerate => {
                            interpVal = 1.0 - interpVal * interpVal;
                        }
                        EnemyInterp_DecelerateFast => {
                            interpVal = 1.0 - interpVal * interpVal * interpVal * interpVal;
                        }
                        EnemyInterp_Accelerate => {
                            interpVal = 1.0 - interpVal;
                            interpVal *= interpVal;
                        }
                        EnemyInterp_AccelerateFast => {
                            interpVal = 1.0 - interpVal;
                            interpVal = interpVal * interpVal * interpVal * interpVal;
                        }
                        _ => {}
                    }
                    (*enemy).axisSpeed = interpVal * (*enemy).moveInterpOffset
                        + (*enemy).moveInterpInitialPos
                        - (*enemy).position;
                    (*enemy).angle = (*enemy).axisSpeed.y.atan2((*enemy).axisSpeed.x);
                    if (*enemy).moveInterpTime <= 0 {
                        (*enemy).flags.movementMode = EnemyMove_AxisSpeed;
                        (*enemy).position =
                            (*enemy).moveInterpInitialPos + (*enemy).moveInterpOffset;
                        (*enemy).axisSpeed = D3DXVECTOR3::zero();
                    }
                }
                _ => {}
            }

            if (*enemy).life > 0 {
                if (*enemy).shootInterval > 0 {
                    (*enemy).shootIntervalTimer.Tick();
                    if (*enemy).shootIntervalTimer >= (*enemy).shootInterval {
                        (*enemy).bulletProps.position = (*enemy).position + (*enemy).shootOffset;
                        g_BulletManager.SpawnBulletPattern(&mut (*enemy).bulletProps);
                        (*enemy).shootIntervalTimer.SetCurrent(0);
                    }
                }
                if IS_VALID_SCRIPT_ID((*enemy).anmPoseLeft as i32) {
                    let mut newPose = EnemyPose_Neutral;
                    if (*enemy).axisSpeed.x < 0.0 {
                        newPose = EnemyPose_Left;
                    } else if (*enemy).axisSpeed.x > 0.0 {
                        newPose = EnemyPose_Right;
                    }
                    if (*enemy).anmPoseCurrent != newPose {
                        match newPose {
                            EnemyPose_Neutral => {
                                if (*enemy).anmPoseCurrent == EnemyPose_Default {
                                    (*g_AnmManager).SetScript(
                                        &mut (*enemy).primaryVm,
                                        (*enemy).anmPoseDefault as i32 + ANM_OFFSET_ENEMY,
                                    );
                                } else if (*enemy).anmPoseCurrent == EnemyPose_Left {
                                    (*g_AnmManager).SetScript(
                                        &mut (*enemy).primaryVm,
                                        (*enemy).anmPoseNeutralFromLeft as i32 + ANM_OFFSET_ENEMY,
                                    );
                                } else {
                                    (*g_AnmManager).SetScript(
                                        &mut (*enemy).primaryVm,
                                        (*enemy).anmPoseNeutralFromRight as i32 + ANM_OFFSET_ENEMY,
                                    );
                                }
                            }
                            EnemyPose_Left => {
                                (*g_AnmManager).SetScript(
                                    &mut (*enemy).primaryVm,
                                    (*enemy).anmPoseLeft as i32 + ANM_OFFSET_ENEMY,
                                );
                            }
                            EnemyPose_Right => {
                                (*g_AnmManager).SetScript(
                                    &mut (*enemy).primaryVm,
                                    (*enemy).anmPoseRight as i32 + ANM_OFFSET_ENEMY,
                                );
                            }
                            _ => {}
                        }
                        (*enemy).anmPoseCurrent = newPose;
                    }
                }
                if let Some(funcSetFunc) = (*enemy).currentContext.funcSetFunc {
                    funcSetFunc(enemy, null_mut());
                }
            }
            (*enemy).currentContext.currentInstr = curInstr;
            (*enemy).currentContext.time.Tick();
            return ZUN_SUCCESS;
        }
    }

    /// Dead: nothing calls this. Scripts use `ECL_OPCODE_DEBUG_WATCH`, which
    /// `RunEcl` has no case for.
    pub fn DebugWatch(&mut self, value: i32) {}
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[inline]
pub unsafe fn offset_ptr<T>(base: *mut T, offset: isize) -> *mut T {
    (base as *mut u8).offset(offset) as *mut T
}

#[inline]
pub unsafe fn read_arg_i32(args: *const u8, num: usize) -> i32 {
    core::ptr::read_unaligned((args as *const i32).add(num))
}

#[inline]
pub unsafe fn read_arg_f32(args: *const u8, num: usize) -> f32 {
    core::ptr::read_unaligned((args as *const f32).add(num))
}

#[inline]
pub unsafe fn read_arg_i16(args: *const u8, num: usize) -> i16 {
    core::ptr::read_unaligned((args as *const i16).add(num))
}

unsafe fn cstr_len(ptr: *const u8) -> usize {
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    len
}

unsafe fn cstr_str<'a>(ptr: *const u8) -> &'a str {
    let len = cstr_len(ptr);
    core::str::from_utf8_unchecked(core::slice::from_raw_parts(ptr, len))
}



unsafe fn ecl_call(
    mgr: &mut EclManager,
    enemy: *mut Enemy,
    curInstr: *mut EclRawInstr,
    args: *mut u8,
    subId: i32,
) {
    (*enemy).currentContext.currentInstr =
        offset_ptr(curInstr, (*curInstr).offsetToNext as isize);
    if !(*enemy).flags.disableCallStack {
        (*enemy).savedContextStack[(*enemy).stackDepth as usize] = (*enemy).currentContext;
    }
    mgr.SetContextSub(&mut (*enemy).currentContext, subId as i16);
    if !(*enemy).flags.disableCallStack && (*enemy).stackDepth < MAX_ECL_STACK_DEPTH {
        (*enemy).stackDepth += 1;
    }
    (*enemy).currentContext.int0 = read_arg_i32(args, 1);
    (*enemy).currentContext.float0 = read_arg_f32(args, 2);
}

unsafe fn EclMoveDirTime(enemy: *mut Enemy, instr: *mut EclRawInstr) {
    let args = EclRawInstr_args(instr);
    let duration = read_arg_i32(args, 0);
    let angle = *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
    (*enemy).moveInterpOffset.x = angle.cos() * read_arg_f32(args, 2) * duration as f32 / 2.0;
    (*enemy).moveInterpOffset.y = angle.sin() * read_arg_f32(args, 2) * duration as f32 / 2.0;
    (*enemy).moveInterpOffset.z = 0.0;

    (*enemy).moveInterpInitialPos = (*enemy).position;
    (*enemy).moveInterpDuration = duration;
    (*enemy).moveInterpTime.SetCurrent((*enemy).moveInterpDuration);
    (*enemy).flags.movementMode = EnemyMove_Interp;
}

unsafe fn EclMovePosTime(enemy: *mut Enemy, instr: *mut EclRawInstr) {
    let args = EclRawInstr_args(instr);
    let duration = read_arg_i32(args, 0);
    let mut newPos = D3DXVECTOR3::zero();
    newPos.x = *EclGetVarFloat(enemy, args.add(4) as *mut f32, null_mut());
    newPos.y = *EclGetVarFloat(enemy, args.add(8) as *mut f32, null_mut());
    newPos.z = *EclGetVarFloat(enemy, args.add(12) as *mut f32, null_mut());
    (*enemy).moveInterpOffset = newPos - (*enemy).position;

    (*enemy).moveInterpInitialPos = (*enemy).position;
    (*enemy).moveInterpDuration = duration;
    (*enemy).moveInterpTime.SetCurrent((*enemy).moveInterpDuration);
    (*enemy).flags.movementMode = EnemyMove_Interp;
    (*enemy).axisSpeed = D3DXVECTOR3::zero();
}

unsafe fn EclMoveTime(enemy: *mut Enemy, instr: *mut EclRawInstr) {
    let args = EclRawInstr_args(instr);
    let duration = read_arg_i32(args, 0);
    let anglePtr = &mut (*enemy).angle as *mut f32;
    let angle = *EclGetVarFloat(enemy, anglePtr, null_mut());
    (*enemy).moveInterpOffset.x =
        angle.cos() * (*enemy).speed * duration as f32 / 2.0;
    (*enemy).moveInterpOffset.y =
        angle.sin() * (*enemy).speed * duration as f32 / 2.0;
    (*enemy).moveInterpOffset.z = 0.0;

    (*enemy).moveInterpInitialPos = (*enemy).position;
    (*enemy).moveInterpDuration = duration;
    (*enemy).moveInterpTime.SetCurrent((*enemy).moveInterpDuration);
    (*enemy).flags.movementMode = EnemyMove_Interp;
}

fn ReportEclError(message: &str) {
    #[cfg(debug_assertions)]
    {
        crate::DebugPrint::DebugPrint(message);
    }
    let _ = message;
}

// ---------------------------------------------------------------------------
// ECL variable access
// ---------------------------------------------------------------------------

pub unsafe fn EclGetVar(
    enemy: *mut Enemy,
    eclVarId: *mut i32,
    valueType: *mut i32,
) -> *mut i32 {
    if !valueType.is_null() {
        *valueType = ECL_VALUE_TYPE_UNDEFINED;
    }

    match *eclVarId {
        ECL_VAR_I0 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.int0)
        }
        ECL_VAR_I1 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.int1)
        }
        ECL_VAR_I2 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.int2)
        }
        ECL_VAR_I3 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.int3)
        }
        ECL_VAR_F0 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).currentContext.float0) as *mut i32
        }
        ECL_VAR_F1 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).currentContext.float1) as *mut i32
        }
        ECL_VAR_F2 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).currentContext.float2) as *mut i32
        }
        ECL_VAR_F3 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).currentContext.float3) as *mut i32
        }
        ECL_VAR_IC0 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.counter0)
        }
        ECL_VAR_IC1 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.counter1)
        }
        ECL_VAR_IC2 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.counter2)
        }
        ECL_VAR_IC3 => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).currentContext.counter3)
        }
        ECL_VAR_DIFFICULTY => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_GameManager.difficulty)
        }
        ECL_VAR_RANK => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_GameManager.rank)
        }
        ECL_VAR_SELF_POS_X => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).position.x) as *mut i32
        }
        ECL_VAR_SELF_POS_Y => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).position.y) as *mut i32
        }
        ECL_VAR_SELF_POS_Z => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_FLOAT;
            }
            addr_of_mut!((*enemy).position.z) as *mut i32
        }
        ECL_VAR_PLAYER_POS_X => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_Player.position.x) as *mut i32
        }
        ECL_VAR_PLAYER_POS_Y => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_Player.position.y) as *mut i32
        }
        ECL_VAR_PLAYER_POS_Z => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_Player.position.z) as *mut i32
        }
        ECL_VAR_PLAYER_ANGLE => {
            static mut g_PlayerAngle: f32 = 0.0;
            g_PlayerAngle = g_Player.AngleToPlayer(&mut (*enemy).position);
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_PlayerAngle) as *mut i32
        }
        ECL_VAR_ENEMY_TIMER => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).phaseTimer.current)
        }
        ECL_VAR_PLAYER_DISTANCE => {
            static mut g_PlayerDistance: f32 = 0.0;
            let distance = g_Player.position - (*enemy).position;
            g_PlayerDistance = crate::dx::D3DXVec3Length(&distance);
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_READONLY;
            }
            addr_of_mut!(g_PlayerDistance) as *mut i32
        }
        ECL_VAR_ENEMY_LIFE => {
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!((*enemy).life)
        }
        ECL_VAR_PLAYER_SHOT => {
            static mut g_PlayerShot: i32 = 0;
            g_PlayerShot = (g_GameManager.character * 2 + g_GameManager.shotType) as i32;
            if !valueType.is_null() {
                *valueType = ECL_VALUE_TYPE_INT;
            }
            addr_of_mut!(g_PlayerShot)
        }
        _ => eclVarId,
    }
}

pub unsafe fn EclGetVarFloat(
    enemy: *mut Enemy,
    eclVarId: *mut f32,
    valueType: *mut i32,
) -> *mut f32 {
    // C++ does `i32 varId = *eclVarId;` on a float: a variable reference is
    // encoded in the ECL as the float value of its id (e.g. -10005.0f for
    // ECL_VAR_F0), so convert by value rather than reinterpreting the bits.
    let mut varId = *eclVarId as i32;
    let res = EclGetVar(enemy, &mut varId as *mut i32, valueType);
    if res == &mut varId as *mut i32 {
        eclVarId
    } else {
        res as *mut f32
    }
}

pub unsafe fn EclSetVar(enemy: *mut Enemy, out: EclVarId, value: *mut c_void) {
    let rhsPtr = EclGetVar(enemy, value as *mut i32, null_mut());
    let mut outVar = out;
    let mut lhsType: i32 = 0;
    let lhsPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut lhsType);
    if lhsType == ECL_VALUE_TYPE_INT {
        *lhsPtr = *rhsPtr;
    } else if lhsType == ECL_VALUE_TYPE_FLOAT {
        *(lhsPtr as *mut f32) = *(rhsPtr as *mut f32);
    }
}

pub unsafe fn EclMathAdd(
    enemy: *mut Enemy,
    outVarId: EclVarId,
    lhsVarId: *mut EclVarId,
    rhsVarId: *mut EclVarId,
) {
    let mut outVar = outVarId;
    let mut outType: i32 = 0;
    let outPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut outType);
    if outType == ECL_VALUE_TYPE_INT {
        let lhsPtr = EclGetVar(enemy, lhsVarId, null_mut());
        let rhsPtr = EclGetVar(enemy, rhsVarId, null_mut());
        *outPtr = *lhsPtr + *rhsPtr;
    } else if outType == ECL_VALUE_TYPE_FLOAT {
        let lhsPtr = EclGetVarFloat(enemy, lhsVarId as *mut f32, null_mut()) as *mut i32;
        let rhsPtr = EclGetVarFloat(enemy, rhsVarId as *mut f32, null_mut()) as *mut i32;
        *(outPtr as *mut f32) = *(lhsPtr as *mut f32) + *(rhsPtr as *mut f32);
    }
}

pub unsafe fn EclMathSub(
    enemy: *mut Enemy,
    outVarId: EclVarId,
    lhsVarId: *mut EclVarId,
    rhsVarId: *mut EclVarId,
) {
    let mut outVar = outVarId;
    let mut outType: i32 = 0;
    let outPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut outType);
    if outType == ECL_VALUE_TYPE_INT {
        let lhsPtr = EclGetVar(enemy, lhsVarId, null_mut());
        let rhsPtr = EclGetVar(enemy, rhsVarId, null_mut());
        *outPtr = *lhsPtr - *rhsPtr;
    } else if outType == ECL_VALUE_TYPE_FLOAT {
        let lhsPtr = EclGetVarFloat(enemy, lhsVarId as *mut f32, null_mut()) as *mut i32;
        let rhsPtr = EclGetVarFloat(enemy, rhsVarId as *mut f32, null_mut()) as *mut i32;
        *(outPtr as *mut f32) = *(lhsPtr as *mut f32) - *(rhsPtr as *mut f32);
    }
}

pub unsafe fn EclMathMul(
    enemy: *mut Enemy,
    outVarId: EclVarId,
    lhsVarId: *mut EclVarId,
    rhsVarId: *mut EclVarId,
) {
    let mut outVar = outVarId;
    let mut outType: i32 = 0;
    let lhsPtr = EclGetVar(enemy, lhsVarId, null_mut());
    let rhsPtr = EclGetVar(enemy, rhsVarId, null_mut());
    let outPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut outType);
    if outType == ECL_VALUE_TYPE_INT {
        let lhsPtr = EclGetVar(enemy, lhsVarId, null_mut());
        let rhsPtr = EclGetVar(enemy, rhsVarId, null_mut());
        *outPtr = *lhsPtr * *rhsPtr;
    } else if outType == ECL_VALUE_TYPE_FLOAT {
        let lhsPtr = EclGetVarFloat(enemy, lhsVarId as *mut f32, null_mut()) as *mut i32;
        let rhsPtr = EclGetVarFloat(enemy, rhsVarId as *mut f32, null_mut()) as *mut i32;
        *(outPtr as *mut f32) = *(lhsPtr as *mut f32) * *(rhsPtr as *mut f32);
    }
}

pub unsafe fn EclMathDiv(
    enemy: *mut Enemy,
    outVarId: EclVarId,
    lhsVarId: *mut EclVarId,
    rhsVarId: *mut EclVarId,
) {
    let mut outVar = outVarId;
    let mut outType: i32 = 0;
    let outPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut outType);
    if outType == ECL_VALUE_TYPE_INT {
        let lhsPtr = EclGetVar(enemy, lhsVarId, null_mut());
        let rhsPtr = EclGetVar(enemy, rhsVarId, null_mut());
        *outPtr = *lhsPtr / *rhsPtr;
    } else if outType == ECL_VALUE_TYPE_FLOAT {
        let lhsPtr = EclGetVarFloat(enemy, lhsVarId as *mut f32, null_mut()) as *mut i32;
        let rhsPtr = EclGetVarFloat(enemy, rhsVarId as *mut f32, null_mut()) as *mut i32;
        *(outPtr as *mut f32) = *(lhsPtr as *mut f32) / *(rhsPtr as *mut f32);
    }
}

pub unsafe fn EclMathMod(
    enemy: *mut Enemy,
    outVarId: EclVarId,
    lhsVarId: *mut EclVarId,
    rhsVarId: *mut EclVarId,
) {
    let mut outVar = outVarId;
    let mut outType: i32 = 0;
    let outPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut outType);
    if outType == ECL_VALUE_TYPE_INT {
        let lhsPtr = EclGetVar(enemy, lhsVarId, null_mut());
        let rhsPtr = EclGetVar(enemy, rhsVarId, null_mut());
        *outPtr = *lhsPtr % *rhsPtr;
    } else if outType == ECL_VALUE_TYPE_FLOAT {
        let lhsPtr = EclGetVarFloat(enemy, lhsVarId as *mut f32, null_mut()) as *mut i32;
        let rhsPtr = EclGetVarFloat(enemy, rhsVarId as *mut f32, null_mut()) as *mut i32;
        *(outPtr as *mut f32) = *(lhsPtr as *mut f32) % *(rhsPtr as *mut f32);
    }
}

pub unsafe fn EclMathLineAngle(
    enemy: *mut Enemy,
    outVarId: EclVarId,
    x1: *mut f32,
    y1: *mut f32,
    y2: *mut f32,
    x2: *mut f32,
) {
    let mut outVar = outVarId;
    let mut outType: i32 = 0;
    let outPtr = EclGetVar(enemy, &mut outVar as *mut i32, &mut outType) as *mut f32;
    if outType == ECL_VALUE_TYPE_FLOAT {
        let y1Ptr = EclGetVarFloat(enemy, x1, null_mut());
        let x1Ptr = EclGetVarFloat(enemy, y1, null_mut());
        let y2Ptr = EclGetVarFloat(enemy, y2, null_mut());
        let x2Ptr = EclGetVarFloat(enemy, x2, null_mut());
        *outPtr = (*x2Ptr - *x1Ptr).atan2(*y2Ptr - *y1Ptr);
    }
}

// ---------------------------------------------------------------------------
// Global EclManager
// ---------------------------------------------------------------------------

pub static mut g_EclManager: EclManager = EclManager::new();