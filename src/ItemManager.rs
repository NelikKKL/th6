//! Port of `ItemManager.hpp` + `ItemManager.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, static_mut_refs)]

use crate::AnmIdx::*;
use crate::AnmManager::{g_AnmManager, AnmVm};
use crate::AsciiManager::g_AsciiManager;
use crate::BulletManager::g_BulletManager;
use crate::Chain::ChainElem;
use crate::GameManager::{
    g_GameManager, EASY_DIFFICULTY, EXTRA_DIFFICULTY, HARD_DIFFICULTY, LUNATIC_DIFFICULTY,
    MAX_POWER, NORMAL_DIFFICULTY, POWER_PER_LEVEL,
};
use crate::Global::g_Rng;
use crate::Gui::g_Gui;
use crate::Player::g_Player;
use crate::SoundPlayer::{g_SoundPlayer, SOUND_EXTEND, SOUND_ITEM_COLLECT, SOUND_POWERUP};
use crate::Supervisor::g_Supervisor;
use crate::ZunColor::*;
use crate::ZunMath::*;
use crate::ZunTimer::ZunTimer;
use crate::decomp::*;
use crate::dx::{D3DCOLOR, D3DXVECTOR3};

// ItemType (ItemManager.hpp)
pub const ITEM_NO_ITEM: i32 = -2;
pub const ITEM_RANDOM_ITEM: i32 = -1;
pub const ITEM_POWER_SMALL: i32 = 0;
pub const ITEM_POINT: i32 = 1;
pub const ITEM_POWER_BIG: i32 = 2;
pub const ITEM_BOMB: i32 = 3;
pub const ITEM_FULL_POWER: i32 = 4;
pub const ITEM_LIFE: i32 = 5;
pub const ITEM_STAR: i32 = 6;

// ItemState
pub const ITEM_STATE_FALLING: i32 = 0;
pub const ITEM_STATE_MAGNETED: i32 = 1;
pub const ITEM_STATE_SPAWNED_BY_PLAYER_DEATH: i32 = 2;

pub const MAX_ITEMS: usize = 512;
pub const ITEM_DROP_RANGE: f32 = 144.0;

const PIV_LINE: f32 = 128.0;
const PIV_LINE_I: i32 = 128;
const ITEM_SIZE: f32 = 16.0;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct Item {
    pub vm: AnmVm,
    pub position: D3DXVECTOR3,
    pub startPositionVelocity: D3DXVECTOR3,
    pub targetPosition: D3DXVECTOR3,
    pub timer: ZunTimer,
    pub itemType: i8,
    pub isInUse: i8,
    pub isIndicatorHidden: i8,
    pub state: i8,
}

impl Default for Item {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

pub struct ItemManager {
    pub items: [Item; MAX_ITEMS + 1],
    pub nextIndex: i32,
    pub itemCount: u32,
}

impl ItemManager {
    pub fn new() -> ItemManager {
        let mut mgr: ItemManager = unsafe { core::mem::zeroed() };
        mgr.Reset();
        mgr
    }

    /// `ZERO_MEMORY(this)` (used by BulletManager_AddedCallback too).
    pub fn Reset(&mut self) {
        unsafe {
            core::ptr::write_bytes(self as *mut ItemManager, 0, 1);
        }
    }

    pub unsafe fn SpawnItem(&mut self, position: *mut D3DXVECTOR3, itemType: i32, state: i32) {
        let base = self.items.as_mut_ptr();
        let mut item = base.add(self.nextIndex as usize);
        for _i in 0..MAX_ITEMS {
            self.nextIndex += 1;
            if (*item).isInUse != 0 {
                if self.nextIndex >= MAX_ITEMS as i32 {
                    self.nextIndex = 0;
                    item = base;
                } else {
                    item = item.add(1);
                }
                continue;
            }
            if self.nextIndex >= MAX_ITEMS as i32 {
                self.nextIndex = 0;
            }
            (*item).isInUse = 1;
            (*item).position = *position;
            (*item).startPositionVelocity.x = 0.0;
            (*item).startPositionVelocity.y = -2.2;
            (*item).startPositionVelocity.z = 0.0;
            (*item).itemType = itemType as i8;
            (*item).state = state as i8;
            set_timer_zero(&mut (*item).timer);
            if state == ITEM_STATE_SPAWNED_BY_PLAYER_DEATH {
                // From 48.0f to 336.0f
                (*item).targetPosition.x = g_Rng.GetRandomF32InRange(288.0) + 48.0;
                // From -64.0 to 128.0f
                (*item).targetPosition.y = g_Rng.GetRandomF32InRange(192.0) - 64.0;
                (*item).targetPosition.z = 0.0;
                // start position
                (*item).startPositionVelocity = (*item).position;
            }
            (*g_AnmManager).SetScript(&mut (*item).vm, ANM_SCRIPT_ITEMS_START + itemType);
            (*item).vm.color = COLOR_WHITE;
            (*item).isIndicatorHidden = 1;
            return;
        }
    }

    pub unsafe fn OnUpdate(&mut self) {
        let mut itemScore: i32 = 0;
        let base = self.items.as_mut_ptr();

        static mut g_ItemHitSize: D3DXVECTOR3 = D3DXVECTOR3::new(ITEM_SIZE, ITEM_SIZE, ITEM_SIZE);

        let mut itemAcquired: BOOL = FALSE;
        self.itemCount = 0;
        for i in 0..MAX_ITEMS {
            let curItem = base.add(i);
            if (*curItem).isInUse == 0 {
                continue;
            }
            self.itemCount += 1;
            let mut skip_to_yolo = false;
            if (*curItem).state as i32 == ITEM_STATE_SPAWNED_BY_PLAYER_DEATH {
                if (*curItem).timer.current < 60 {
                    let fVar5 = (*curItem).timer.current as f32 / 60.0;
                    // start position
                    (*curItem).position = (*curItem).targetPosition * fVar5
                        + (*curItem).startPositionVelocity * (1.0 - fVar5);
                    skip_to_yolo = true;
                } else if (*curItem).timer.current == 60 {
                    (*curItem).startPositionVelocity = D3DXVECTOR3::new(0.0, 0.0, 0.0);
                }
            } else {
                if (*curItem).state as i32 == ITEM_STATE_MAGNETED
                    || (g_GameManager.currentPower >= MAX_POWER as u16
                        && g_Player.position.y < PIV_LINE)
                {
                    let playerAngle = g_Player.AngleToPlayer(&mut (*curItem).position);
                    sincosmul(&mut (*curItem).startPositionVelocity, playerAngle, 8.0);
                    (*curItem).state = ITEM_STATE_MAGNETED as i8;
                } else {
                    (*curItem).startPositionVelocity.x = 0.0;
                    (*curItem).startPositionVelocity.z = 0.0;
                    if (*curItem).startPositionVelocity.y < -2.2 {
                        (*curItem).startPositionVelocity.y = -2.2;
                    }
                }
            }
            if !skip_to_yolo {
                (*curItem).position += (*curItem).startPositionVelocity * g_Supervisor.gameSpeed;
                if g_GameManager.gameRegionSize.y + ITEM_SIZE <= (*curItem).position.y {
                    (*curItem).isInUse = 0;
                    g_GameManager.DecreaseSubrank(3);
                    continue;
                }
                if (*curItem).startPositionVelocity.y < 3.0 {
                    (*curItem).startPositionVelocity.y += 0.03 * g_Supervisor.gameSpeed;
                } else {
                    (*curItem).startPositionVelocity.y = 3.0;
                }
            }
            // yolo:
            if g_Player.CalcItemBoxCollision(&mut (*curItem).position, &mut g_ItemHitSize) != 0 {
                match (*curItem).itemType as i32 {
                    ITEM_POWER_SMALL => {
                        if g_GameManager.currentPower >= MAX_POWER as u16 {
                            g_GameManager.fullPowerScoreIdx += 1;
                            if g_GameManager.fullPowerScoreIdx as usize >= g_PowerItemScore.len() {
                                g_GameManager.fullPowerScoreIdx = (g_PowerItemScore.len() - 1) as i8;
                            }
                            itemScore = g_PowerItemScore[g_GameManager.fullPowerScoreIdx as usize];
                            g_GameManager.AddScore(itemScore);
                            g_AsciiManager.CreateScorePopup(
                                &mut (*curItem).position,
                                itemScore,
                                if itemScore >= 12800 {
                                    COLOR_YELLOW
                                } else {
                                    COLOR_WHITE
                                },
                            );
                        } else {
                            let mut powerLevel: i32 = 0;
                            while (g_GameManager.currentPower as i32)
                                >= g_PowerUpThresholds[powerLevel as usize]
                            {
                                powerLevel += 1;
                            }
                            let prevPowerLevel = powerLevel;
                            g_GameManager.fullPowerScoreIdx = 0;
                            g_GameManager.currentPower += 1;
                            if g_GameManager.currentPower >= MAX_POWER as u16 {
                                g_GameManager.currentPower = MAX_POWER as u16;
                                g_BulletManager.CancelAllBullets();
                                g_Gui.ShowFullPowerMode(0);
                            }
                            g_GameManager.AddScore(10);
                            g_Gui.redrawFrames.powerGauge = 2;
                            while (g_GameManager.currentPower as i32)
                                >= g_PowerUpThresholds[powerLevel as usize]
                            {
                                powerLevel += 1;
                            }
                            if powerLevel != prevPowerLevel {
                                // CreatePowerUpPopup(&pos, COLOR_BABY_BLUE)
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    -1,
                                    COLOR_BABY_BLUE,
                                );
                                g_SoundPlayer.PlaySoundId(SOUND_POWERUP);
                            } else {
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    10,
                                    COLOR_WHITE,
                                );
                            }
                        }
                        g_GameManager.IncreaseSubrank(1);
                    }
                    ITEM_POINT => {
                        match g_GameManager.difficulty {
                            EASY_DIFFICULTY | NORMAL_DIFFICULTY => {
                                itemScore = calculate_point_score(
                                    (*curItem).position.y,
                                    100000,
                                    60000,
                                    100,
                                );
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    itemScore,
                                    if itemScore >= 100000 {
                                        COLOR_YELLOW
                                    } else {
                                        COLOR_WHITE
                                    },
                                );
                            }
                            HARD_DIFFICULTY => {
                                itemScore = calculate_point_score(
                                    (*curItem).position.y,
                                    150000,
                                    100000,
                                    180,
                                );
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    itemScore,
                                    if itemScore >= 150000 {
                                        COLOR_YELLOW
                                    } else {
                                        COLOR_WHITE
                                    },
                                );
                            }
                            LUNATIC_DIFFICULTY => {
                                itemScore = calculate_point_score(
                                    (*curItem).position.y,
                                    200000,
                                    150000,
                                    270,
                                );
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    itemScore,
                                    if itemScore >= 200000 {
                                        COLOR_YELLOW
                                    } else {
                                        COLOR_WHITE
                                    },
                                );
                            }
                            EXTRA_DIFFICULTY => {
                                itemScore = calculate_point_score(
                                    (*curItem).position.y,
                                    300000,
                                    200000,
                                    400,
                                );
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    itemScore,
                                    if itemScore >= 300000 {
                                        COLOR_YELLOW
                                    } else {
                                        COLOR_WHITE
                                    },
                                );
                            }
                            _ => {}
                        }
                        g_GameManager.AddScore(itemScore);
                        g_GameManager.pointItemsCollectedInStage += 1;
                        g_GameManager.pointItemsCollected += 1;
                        g_Gui.redrawFrames.pointItemCounter = 2;
                        if (*curItem).position.y < PIV_LINE {
                            g_GameManager.IncreaseSubrank(30);
                        } else {
                            g_GameManager.IncreaseSubrank(3);
                        }
                    }
                    ITEM_POWER_BIG => {
                        if g_GameManager.currentPower >= MAX_POWER as u16 {
                            g_GameManager.fullPowerScoreIdx += (POWER_PER_LEVEL / 2) as i8;
                            if g_GameManager.fullPowerScoreIdx as usize >= g_PowerItemScore.len() {
                                g_GameManager.fullPowerScoreIdx = (g_PowerItemScore.len() - 1) as i8;
                            }
                            itemScore = g_PowerItemScore[g_GameManager.fullPowerScoreIdx as usize];
                            g_GameManager.AddScore(itemScore);
                            g_AsciiManager.CreateScorePopup(
                                &mut (*curItem).position,
                                itemScore,
                                if itemScore >= 12800 {
                                    COLOR_YELLOW
                                } else {
                                    COLOR_WHITE
                                },
                            );
                        } else {
                            let mut powerLevel: i32 = 0;
                            while (g_GameManager.currentPower as i32)
                                >= g_PowerUpThresholds[powerLevel as usize]
                            {
                                powerLevel += 1;
                            }
                            let prevPowerLevel = powerLevel;
                            // BUG (kept): fullPowerScoreIdx is not reset to 0 like for small power items.
                            g_GameManager.currentPower += (POWER_PER_LEVEL / 2) as u16;
                            if g_GameManager.currentPower >= MAX_POWER as u16 {
                                g_GameManager.currentPower = MAX_POWER as u16;
                                g_BulletManager.CancelAllBullets();
                                g_Gui.ShowFullPowerMode(0);
                            }
                            g_Gui.redrawFrames.powerGauge = 2;
                            g_GameManager.AddScore(10);
                            while (g_GameManager.currentPower as i32)
                                >= g_PowerUpThresholds[powerLevel as usize]
                            {
                                powerLevel += 1;
                            }
                            if powerLevel != prevPowerLevel {
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    -1,
                                    COLOR_BABY_BLUE,
                                );
                                g_SoundPlayer.PlaySoundId(SOUND_POWERUP);
                            } else {
                                g_AsciiManager.CreateScorePopup(
                                    &mut (*curItem).position,
                                    10,
                                    COLOR_WHITE,
                                );
                            }
                        }
                    }
                    ITEM_BOMB => {
                        if g_GameManager.bombsRemaining < 8 {
                            g_GameManager.bombsRemaining += 1;
                            g_Gui.redrawFrames.bombIcons = 2;
                        }
                        g_GameManager.IncreaseSubrank(5);
                    }
                    ITEM_LIFE => {
                        if g_GameManager.livesRemaining < 8 {
                            g_GameManager.livesRemaining += 1;
                            g_Gui.redrawFrames.lifeIcons = 2;
                        }
                        g_GameManager.IncreaseSubrank(200);
                        g_SoundPlayer.PlaySoundId(SOUND_EXTEND);
                    }
                    ITEM_FULL_POWER => {
                        if g_GameManager.currentPower < MAX_POWER as u16 {
                            g_BulletManager.CancelAllBullets();
                            g_Gui.ShowFullPowerMode(0);
                            g_SoundPlayer.PlaySoundId(SOUND_POWERUP);
                            g_AsciiManager.CreateScorePopup(
                                &mut (*curItem).position,
                                -1,
                                COLOR_BABY_BLUE,
                            );
                        }
                        g_GameManager.currentPower = MAX_POWER as u16;
                        g_GameManager.AddScore(1000);
                        g_AsciiManager.CreateScorePopup(
                            &mut (*curItem).position,
                            1000,
                            COLOR_WHITE,
                        );
                        g_Gui.redrawFrames.powerGauge = 2;
                    }
                    ITEM_STAR => {
                        itemScore = (g_GameManager.grazeInStage / 3) * 10 + 500;
                        if g_Player.bomb.isActive != 0 {
                            itemScore = 100;
                        }
                        g_GameManager.AddScore(itemScore);
                        g_AsciiManager.CreateStarPopup(
                            &mut (*curItem).position,
                            itemScore,
                            COLOR_WHITE,
                        );
                    }
                    _ => {}
                }
                (*curItem).isInUse = 0;
                itemAcquired = TRUE;
                continue;
            }
            (*curItem).timer.Tick();
            (*g_AnmManager).RunAnm(&mut (*curItem).vm);
        }
        if itemAcquired != 0 {
            g_SoundPlayer.PlaySoundId(SOUND_ITEM_COLLECT);
        }
    }

    pub unsafe fn MagnetAllItems(&mut self) {
        let base = self.items.as_mut_ptr();
        for i in 0..MAX_ITEMS {
            let curItem = base.add(i);
            if (*curItem).isInUse == 0 {
                continue;
            }
            (*curItem).state = ITEM_STATE_MAGNETED as i8;
        }
    }

    pub unsafe fn OnDraw(&mut self) {
        let base = self.items.as_mut_ptr();
        for i in 0..MAX_ITEMS {
            let curItem = base.add(i);
            if (*curItem).isInUse == 0 {
                continue;
            }
            (*curItem).vm.pos.x = g_GameManager.gameRegionPosition.x + (*curItem).position.x;
            (*curItem).vm.pos.y = g_GameManager.gameRegionPosition.y + (*curItem).position.y;
            (*curItem).vm.pos.z = 0.01;
            if (*curItem).position.y < -(ITEM_SIZE / 2.0) {
                (*curItem).vm.pos.y = (ITEM_SIZE / 2.0) + g_GameManager.gameRegionPosition.y;
                if (*curItem).isIndicatorHidden != 0 {
                    (*g_AnmManager).SetSprite(
                        &mut (*curItem).vm,
                        ANM_SPRITE_ITEM_INDICATORS_START + (*curItem).itemType as i32,
                    );
                    (*curItem).isIndicatorHidden = 0;
                }
                let mut itemAlpha: i32 = 255
                    - RAMP_UP(
                        255.0,
                        (ITEM_SIZE / 2.0) - (*curItem).position.y,
                        128.0,
                    ) as i32;
                if itemAlpha < 0x40 {
                    itemAlpha = 0x40;
                }
                (*curItem).vm.color = COLOR_SET_ALPHA2((*curItem).vm.color, itemAlpha as u32);
            } else {
                if (*curItem).isIndicatorHidden == 0 {
                    (*g_AnmManager).SetSprite(
                        &mut (*curItem).vm,
                        ANM_SPRITE_ITEM_START + (*curItem).itemType as i32,
                    );
                    (*curItem).isIndicatorHidden = 1;
                    (*curItem).vm.color = COLOR_WHITE;
                }
            }
            (*g_AnmManager).Draw2D(&mut (*curItem).vm);
        }
    }
}

#[inline]
unsafe fn set_timer_zero(timer: *mut ZunTimer) {
    // ZunTimer::operator=(0): SetCurrent(0), previous = -999.
    (*timer).current = 0;
    (*timer).subFrame = 0.0;
    (*timer).previous = -999;
}

#[inline]
fn calculate_point_score(position_y: f32, top: i32, bottom: i32, multiplier: i32) -> i32 {
    // CALCULATE_POINT_SCORE(item, top, bottom, multiplier)
    let y = position_y as i32;
    if y < PIV_LINE_I {
        top
    } else {
        bottom - ((y - PIV_LINE_I) * multiplier)
    }
}

pub static mut g_PowerItemScore: [i32; 31] = [
    10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 2000,
    3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000, 11000, 12000, 51200,
];

pub static mut g_PowerUpThresholds: [i32; 11] = [
    crate::GameManager::LEVEL_1,
    crate::GameManager::LEVEL_2,
    crate::GameManager::LEVEL_3,
    crate::GameManager::LEVEL_4,
    crate::GameManager::LEVEL_5,
    crate::GameManager::LEVEL_6,
    crate::GameManager::LEVEL_7,
    MAX_POWER,
    crate::GameManager::LEVEL_UNREACHABLE,
    1,
    0,
];

pub static mut g_ItemManager: ItemManager = unsafe { core::mem::zeroed() };
pub static mut g_ItemManagerCalcChain: ChainElem = ChainElem::zeroed(); // unused
pub static mut g_ItemMgrOnDrawElem: ChainElem = ChainElem::zeroed(); // unused
