//! Port of `MusicRoom.hpp` + `MusicRoom.cpp`.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables)]

use core::ffi::c_void;

use crate::AnmIdx::*;
use crate::AnmManager::{g_AnmManager, AnmVm, AnmVmAnchor_TopLeft};
use crate::AsciiManager::g_AsciiManager;
use crate::Chain::*;
use crate::Global::*;
use crate::Supervisor::*;
use crate::ZunColor::*;
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::*;
use crate::dx::*;

pub const DESCRIPTION_LINE_LENGTH: usize = 32;

/// `TEXT_RIGHT_ARROW` from AsciiManager.hpp.
const TEXT_RIGHT_ARROW: u8 = 0x7f;

static descriptionColumnWidth: f32 = 248.0;

// ---------------------------------------------------------------------------
// TrackDescriptor / MusicRoom structs
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct TrackDescriptor {
    pub path: [u8; 64],
    pub title: [u8; 34],
    pub description: [[u8; (DESCRIPTION_LINE_LENGTH + 1) * 2]; 8],
}

impl TrackDescriptor {
    pub const fn new() -> TrackDescriptor {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
pub struct MusicRoom {
    pub calcChain: *mut ChainElem,
    pub drawChain: *mut ChainElem,
    pub waitFramesCount: i32,
    pub enableInput: BOOL,
    pub cursor: i32,
    pub selectedSongIndex: i32,
    pub listingOffset: i32,
    pub numDescriptors: i32,
    pub trackDescriptors: *mut TrackDescriptor,
    pub mainVm: [AnmVm; 1],
    pub titleSprites: [AnmVm; 32],
    pub descriptionSprites: [AnmVm; 16],
}

impl MusicRoom {
    pub const fn new() -> MusicRoom {
        unsafe { core::mem::zeroed() }
    }
}

static mut g_MusicRoom: MusicRoom = MusicRoom::new();

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn cstr_len(arr: &[u8]) -> usize {
    arr.iter().position(|&c| c == 0).unwrap_or(arr.len())
}

fn cstr_u8<'a>(arr: &'a [u8]) -> &'a str {
    let len = cstr_len(arr);
    core::str::from_utf8(&arr[..len]).unwrap_or("")
}

fn cstr_u8_lossy(arr: &[u8]) -> String {
    let len = cstr_len(arr);
    String::from_utf8_lossy(&arr[..len]).into_owned()
}

// ---------------------------------------------------------------------------
// MusicRoom methods
// ---------------------------------------------------------------------------

impl MusicRoom {
    pub unsafe fn CheckInputEnable(&mut self) -> ZunResult {
        if self.waitFramesCount >= 8 {
            self.enableInput = TRUE;
        }

        ZUN_SUCCESS
    }

    pub unsafe fn ProcessInput(&mut self) -> BOOL {
        // This variable is never used after this?
        let _listPos = self.listingOffset;

        if WAS_PRESSED(TH_BUTTON_UP) {
            // Vertical wrap-around
            self.cursor -= 1;
            if self.cursor < 0 {
                // 1.02h (!TRIALBUILD)
                self.cursor = self.numDescriptors - 1;
                self.listingOffset = self.numDescriptors - 10;
            } else if self.listingOffset > self.cursor {
                // Scroll list up
                self.listingOffset = self.cursor;
            }
        }

        if WAS_PRESSED(TH_BUTTON_DOWN) {
            // Vertical wrap-around
            self.cursor += 1;
            if self.cursor >= self.numDescriptors {
                self.cursor = 0;
                self.listingOffset = 0;
            } else {
                // Scroll list down
                if self.listingOffset <= self.cursor - 10 {
                    self.listingOffset = self.cursor - 9;
                }
            }
        }

        if WAS_PRESSED(TH_BUTTON_SELECTMENU) {
            self.selectedSongIndex = self.cursor;
            let songPath = cstr_u8(&(*self.trackDescriptors.add(self.selectedSongIndex as usize)).path);
            g_Supervisor.PlayAudio(songPath);

            // Update description to match newly selected song
            for i in 0..self.descriptionSprites.len() {
                let mut lineCharBuffer = [0u8; DESCRIPTION_LINE_LENGTH * 2];

                let td = &*self.trackDescriptors.add(self.selectedSongIndex as usize);
                let lineDesc = &td.description[i / 2];
                if i % 2 == 0 || cstr_len(lineDesc) > DESCRIPTION_LINE_LENGTH {
                    let srcStart = (i % 2) * DESCRIPTION_LINE_LENGTH;
                    lineCharBuffer[..DESCRIPTION_LINE_LENGTH].copy_from_slice(
                        &lineDesc[srcStart..srcStart + DESCRIPTION_LINE_LENGTH],
                    );
                }

                if lineCharBuffer[0] != 0 {
                    self.descriptionSprites[i].flags.isVisibleOverride = 1;
                    let text = cstr_u8_lossy(&lineCharBuffer);
                    (*g_AnmManager).DrawTextToTextureLeft(
                        &mut self.descriptionSprites[i],
                        COLOR_MUSIC_ROOM_SONG_DESC_TEXT,
                        COLOR_MUSIC_ROOM_SONG_DESC_SHADOW,
                        &text,
                    );
                } else {
                    self.descriptionSprites[i].flags.isVisibleOverride = 0;
                }

                self.descriptionSprites[i].pos.x =
                    (i % 2) as f32 * descriptionColumnWidth + 96.0;
                self.descriptionSprites[i].pos.y = 320.0 + ((i / 2) << 4) as f32;
                self.descriptionSprites[i].pos.z = 0.0;
                self.descriptionSprites[i].flags.anchor = AnmVmAnchor_TopLeft;
            }
        }

        if WAS_PRESSED(TH_BUTTON_RETURNMENU) {
            g_Supervisor.curState = SUPERVISOR_STATE_MAINMENU;
            return TRUE;
        }

        FALSE
    }
}

// ---------------------------------------------------------------------------
// Chain callbacks
// ---------------------------------------------------------------------------

unsafe extern "C" fn MusicRoom_OnUpdate(arg: *mut c_void) -> ChainCallbackResult {
    let musicRoom = arg as *mut MusicRoom;
    let oldInputSetting = (*musicRoom).enableInput;
    loop {
        if (*musicRoom).enableInput == 0 {
            if (*musicRoom).CheckInputEnable() == ZUN_SUCCESS {
                break;
            }
            continue;
        } else if (*musicRoom).enableInput == 1 {
            if (*musicRoom).ProcessInput() != 0 {
                return CHAIN_CALLBACK_RESULT_CONTINUE_AND_REMOVE_JOB;
            }
            break;
        } else {
            break;
        }
    }

    if oldInputSetting != (*musicRoom).enableInput {
        (*musicRoom).waitFramesCount = 0;
    } else {
        (*musicRoom).waitFramesCount += 1;
    }
    (*g_AnmManager).RunAnm(&mut (*musicRoom).mainVm[0]);
    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn MusicRoom_OnDraw(arg: *mut c_void) -> ChainCallbackResult {
    let musicRoom = arg as *mut MusicRoom;

    let rightArrowStr = "\x7f";

    (*g_AnmManager).ClearTexture();
    (*g_AnmManager).CopySurfaceToBackBuffer(0, 0, 0, 0, 0);
    (*g_AnmManager).Draw2D(&mut (*musicRoom).mainVm[0]);

    // Draw the 10 songs in the song select window, and list indices
    let mut i = (*musicRoom).listingOffset;
    while i < (*musicRoom).listingOffset + 10 {
        let vm = &mut (*musicRoom).titleSprites[i as usize];
        if (*musicRoom).cursor != i {
            vm.color = COLOR_SET_ALPHA(COLOR_GREY, 0xe0);
            g_AsciiManager.SetColor(COLOR_SET_ALPHA(COLOR_GREY, 0xe0));
        } else {
            vm.color = COLOR_WHITE;
            g_AsciiManager.SetColor(COLOR_WHITE);
        }

        vm.pos.x = 93.0;
        vm.pos.y = 104.0
            + (((i + 1) - (*musicRoom).listingOffset) as f32 * 18.0)
            - 20.0;
        vm.pos.z = 0.0;
        (*g_AnmManager).Draw2D(vm);

        let mut textPos = vm.pos;
        textPos.x -= 60.0;

        if (*musicRoom).cursor == i {
            g_AsciiManager.AddString(&textPos, rightArrowStr);
        }

        textPos.x += 15.0;
        g_AsciiManager.AddString(&textPos, &format!("{:2}.", i + 1));
        i += 1;
    }
    // i++; // ??? (dead in C++)

    for i in 0..(*musicRoom).descriptionSprites.len() {
        (*g_AnmManager).Draw2D(&mut (*musicRoom).descriptionSprites[i]);
    }

    g_AsciiManager.SetColor(COLOR_WHITE);

    CHAIN_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn MusicRoom_AddedCallback(arg: *mut c_void) -> ZunResult {
    let musicRoom = arg as *mut MusicRoom;

    if (*g_AnmManager).LoadSurface(0, "data/result/music.jpg") != ZUN_SUCCESS {
        return ZUN_ERROR;
    }

    if (*g_AnmManager).LoadAnm(ANM_FILE_MUSIC00, "data/music00.anm", ANM_OFFSET_MUSIC00)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    if (*g_AnmManager).LoadAnm(ANM_FILE_MUSIC01, "data/music01.anm", ANM_OFFSET_MUSIC01)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    if (*g_AnmManager).LoadAnm(ANM_FILE_MUSIC02, "data/music02.anm", ANM_OFFSET_MUSIC02)
        != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    (*g_AnmManager).SetScript(&mut (*musicRoom).mainVm[0], ANM_OFFSET_MUSIC00);
    (*musicRoom).waitFramesCount = 0;
    let fileBase = FileSystem::OpenPath("data/musiccmt.txt", FALSE);

    if fileBase.is_null() {
        return ZUN_ERROR;
    }

    let descriptorCount = (*musicRoom).titleSprites.len();
    let allocSize = core::mem::size_of::<TrackDescriptor>() * descriptorCount;
    let descriptors = ZUN_ALLOC(allocSize) as *mut TrackDescriptor;
    core::ptr::write_bytes(descriptors as *mut u8, 0, allocSize);
    (*musicRoom).trackDescriptors = descriptors;

    let fileSize = g_ReadFileSize as isize;
    let mut pos: isize = 0;
    let mut i: i32 = -1;
    let mut charIndex: usize;
    let mut lineIndex: i32;

    'finishMusiccmtRead: loop {
        if !(pos < fileSize) {
            break 'finishMusiccmtRead;
        }
        if *fileBase.offset(pos) == b'@' {
            pos += 1;
            i += 1;
            charIndex = 0;

            if pos >= fileSize {
                break 'finishMusiccmtRead;
            }
            while *fileBase.offset(pos) != b'\n' && *fileBase.offset(pos) != b'\r' {
                (*(descriptors.add(i as usize))).path[charIndex] = *fileBase.offset(pos);
                pos += 1;
                charIndex += 1;
                if pos >= fileSize {
                    break 'finishMusiccmtRead;
                }
            }

            while *fileBase.offset(pos) == b'\n' || *fileBase.offset(pos) == b'\r' {
                pos += 1;
                if pos >= fileSize {
                    break 'finishMusiccmtRead;
                }
            }

            charIndex = 0;
            while *fileBase.offset(pos) != b'\n' && *fileBase.offset(pos) != b'\r' {
                (*(descriptors.add(i as usize))).title[charIndex] = *fileBase.offset(pos);
                pos += 1;
                charIndex += 1;
                if pos >= fileSize {
                    break 'finishMusiccmtRead;
                }
            }

            // Dead code in the original: while (*currChar == '\n' && *currChar == '\r')
            while *fileBase.offset(pos) == b'\n' && *fileBase.offset(pos) == b'\r' {
                pos += 1;
                if pos >= fileSize {
                    break 'finishMusiccmtRead;
                }
            }

            lineIndex = 0;
            while lineIndex < 8 {
                if *fileBase.offset(pos) == b'@' {
                    break;
                }
                (*(descriptors.add(i as usize))).description[lineIndex as usize] =
                    [0u8; (DESCRIPTION_LINE_LENGTH + 1) * 2];
                charIndex = 0;
                while *fileBase.offset(pos) != b'\n' && *fileBase.offset(pos) != b'\r' {
                    (*(descriptors.add(i as usize))).description[lineIndex as usize][charIndex] =
                        *fileBase.offset(pos);
                    pos += 1;
                    charIndex += 1;
                    if pos >= fileSize {
                        break 'finishMusiccmtRead;
                    }
                }

                while *fileBase.offset(pos) == b'\n' || *fileBase.offset(pos) == b'\r' {
                    pos += 1;
                    if pos >= fileSize {
                        break 'finishMusiccmtRead;
                    }
                }
                lineIndex += 1;
            }
        } else {
            pos += 1;
        }
    }

    (*musicRoom).numDescriptors = i + 1;

    for i in 0..(*musicRoom).numDescriptors {
        let td = &*descriptors.add(i as usize);
        let vm = &mut (*musicRoom).titleSprites[i as usize];
        (*g_AnmManager).SetNewSprite(vm, ANM_OFFSET_MUSIC01 + i);
        let title = cstr_u8_lossy(&td.title);
        (*g_AnmManager).DrawTextToTextureLeft(
            vm,
            COLOR_MUSIC_ROOM_SONG_TITLE_TEXT,
            COLOR_MUSIC_ROOM_SONG_TITLE_SHADOW,
            &title,
        );
        vm.pos.x = 93.0;
        vm.pos.y = 104.0 + ((i + 1) * 18) as f32 - 20.0;
        vm.pos.z = 0.0;
        vm.flags.anchor = AnmVmAnchor_TopLeft;
    }

    // Two sprites are used for each line, with a split at the 32nd byte
    for i in 0..(*musicRoom).descriptionSprites.len() {
        let vm = &mut (*musicRoom).descriptionSprites[i];
        (*g_AnmManager).SetNewSprite(vm, ANM_SCRIPT_TEXT_MUSIC_ROOM_DESC + i as i32);

        let mut lineCharBuffer = [0u8; DESCRIPTION_LINE_LENGTH * 2];

        let tdSelected = &*descriptors.add((*musicRoom).selectedSongIndex as usize);
        let tdZero = &*descriptors;
        if i % 2 == 0
            || cstr_len(&tdSelected.description[i / 2]) > DESCRIPTION_LINE_LENGTH
        {
            let srcStart = (i % 2) * DESCRIPTION_LINE_LENGTH;
            lineCharBuffer[..DESCRIPTION_LINE_LENGTH].copy_from_slice(
                &tdZero.description[i / 2][srcStart..srcStart + DESCRIPTION_LINE_LENGTH],
            );
        }

        if lineCharBuffer[0] != 0 {
            vm.flags.isVisibleOverride = 1;
            let text = cstr_u8_lossy(&lineCharBuffer);
            (*g_AnmManager).DrawTextToTextureLeft(
                vm,
                COLOR_MUSIC_ROOM_SONG_DESC_TEXT,
                COLOR_MUSIC_ROOM_SONG_DESC_SHADOW,
                &text,
            );
        } else {
            vm.flags.isVisibleOverride = 0;
        }

        vm.pos.x = (i % 2) as f32 * descriptionColumnWidth + 96.0;
        vm.pos.y = 320.0 + ((i / 2) << 4) as f32;
        vm.pos.z = 0.0;
        vm.flags.anchor = AnmVmAnchor_TopLeft;
    }

    ZUN_FREE(fileBase);

    ZUN_SUCCESS
}

unsafe extern "C" fn MusicRoom_DeletedCallback(arg: *mut c_void) -> ZunResult {
    let musicRoom = arg as *mut MusicRoom;

    // BUG: Should be ZUN_DELETE_ARRAY (kept from C++).
    ZUN_FREE((*musicRoom).trackDescriptors as *mut u8);
    (*musicRoom).trackDescriptors = core::ptr::null_mut();

    (*g_AnmManager).UnloadSurface(0);
    (*g_AnmManager).UnloadAnm(ANM_FILE_MUSIC00);
    (*g_AnmManager).UnloadAnm(ANM_FILE_MUSIC01);
    (*g_AnmManager).UnloadAnm(ANM_FILE_MUSIC02);
    g_FuncChain.Cut((*musicRoom).drawChain);
    (*musicRoom).drawChain = core::ptr::null_mut();

    ZUN_SUCCESS
}

pub unsafe fn MusicRoom_RegisterChain() -> ZunResult {
    let musicRoom: *mut MusicRoom = &raw mut g_MusicRoom;
    core::ptr::write_bytes(musicRoom as *mut u8, 0, core::mem::size_of::<MusicRoom>());

    let elem = g_FuncChain.CreateElem(Some(MusicRoom_OnUpdate));
    (*musicRoom).calcChain = elem;
    (*elem).arg = musicRoom as *mut c_void;
    (*elem).addedCallback = Some(MusicRoom_AddedCallback);
    (*elem).deletedCallback = Some(MusicRoom_DeletedCallback);

    if g_FuncChain.AddToCalcChain((*musicRoom).calcChain, TH_CHAIN_PRIO_CALC_MAINMENU) != ZUN_SUCCESS
    {
        return ZUN_ERROR;
    }

    let elem = g_FuncChain.CreateElem(Some(MusicRoom_OnDraw));
    (*musicRoom).drawChain = elem;
    (*elem).arg = musicRoom as *mut c_void;
    g_FuncChain.AddToDrawChain((*musicRoom).drawChain, TH_CHAIN_PRIO_DRAW_MAINMENU);

    ZUN_SUCCESS
}
