//! Port of `SoundPlayer.hpp` + `SoundPlayer.cpp`.
//!
//! DirectSound playback is replaced by the WebAudio host boundary
//! (`crate::host::snd_*`). The public API and the original state machine
//! (sound-effect queue, BGM streaming object, fade-out stepping) are kept.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables)]

use core::ffi::c_void;
use crate::Global::{
    FileSystem, g_GameErrorContext, g_ReadFileSize, EXTERNAL_FILE, ZUN_FREE,
};
use crate::Supervisor::{g_Supervisor, MIDI, WAV};
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::{BOOL, FAILED, FALSE, HRESULT, TRUE};
use crate::host;
use crate::i18n::*;
use crate::zwave::*;

// ---------------------------------------------------------------------------
// SoundIdx
// ---------------------------------------------------------------------------

pub const NO_SOUND: i32 = -1;
pub const SOUND_SHOOT: i32 = 0;
pub const SOUND_SHOOT_2: i32 = 1;
pub const SOUND_ENEMY_DIE: i32 = 2;
pub const SOUND_ENEMY_DIE_2: i32 = 3;
pub const SOUND_PICHUN: i32 = 4;
pub const SOUND_CHARGE: i32 = 5;
pub const SOUND_CHARGE_2: i32 = 6;
pub const SOUND_BULLET: i32 = 7;
pub const SOUND_BULLET_2: i32 = 8;
pub const SOUND_BULLET_3: i32 = 9;
pub const SOUND_MENU_SELECT: i32 = 10;
pub const SOUND_MENU_CANCEL: i32 = 11;
pub const SOUND_MOVE_CURSOR: i32 = 12;
pub const SOUND_FANTASY_SEAL_START: i32 = 13;
pub const SOUND_SPELLCARD: i32 = 14;
pub const SOUND_FANTASY_SEAL_ATTACK: i32 = 15;
pub const SOUND_LASER: i32 = 16;
pub const SOUND_LASER_2: i32 = 17;
pub const SOUND_BOSS_DIE: i32 = 18;
pub const SOUND_MASTER_SPARK: i32 = 19;
pub const SOUND_ENEMY_HIT: i32 = 20;
pub const SOUND_ITEM_COLLECT: i32 = 21;
pub const SOUND_BULLET_4: i32 = 22;
pub const SOUND_BULLET_5: i32 = 23;
pub const SOUND_BULLET_6: i32 = 24;
pub const SOUND_SPARKLE: i32 = 25;
pub const SOUND_SPARKLE_2: i32 = 26;
pub const SOUND_SPARKLE_3: i32 = 27;
pub const SOUND_EXTEND: i32 = 28;
pub const SOUND_TIMER_WARNING: i32 = 29;
pub const SOUND_GRAZE: i32 = 30;
pub const SOUND_POWERUP: i32 = 31;

#[inline]
pub fn IS_VALID_SFX(sfx: i32) -> bool {
    sfx >= 0
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SoundEffectData {
    pub fileIdx: i32,
    pub volume: i16,
    pub unk: i16,
}

/// This is more than the actual number of sound effects.
pub const SOUND_EFFECT_COUNT: usize = 128;
pub const SFX_QUEUE_LENGTH: usize = 3;

// 1.02h halved the later buffer and notification count.
pub const BACKGROUND_MUSIC_STREAM_SECONDS: u32 = 2;
pub const BACKGROUND_MUSIC_STREAM_NOTIFICATIONS: u32 = 4;

const BACKGROUND_MUSIC_BUFFER_SIZE: u32 = 0x8000;
const BACKGROUND_MUSIC_WAV_NUM_CHANNELS: u32 = 2;
const BACKGROUND_MUSIC_WAV_BITS_PER_SAMPLE: u32 = 16;
const BACKGROUND_MUSIC_WAV_BLOCK_ALIGN: u32 =
    BACKGROUND_MUSIC_WAV_BITS_PER_SAMPLE / 8 * BACKGROUND_MUSIC_WAV_NUM_CHANNELS;

// ---------------------------------------------------------------------------
// SoundEffectFiles
// ---------------------------------------------------------------------------

pub const SFX_PLST00: i32 = 0;
pub const SFX_ENEP00: i32 = 1;
pub const SFX_PLDEAD00: i32 = 2;
pub const SFX_POWER0: i32 = 3;
pub const SFX_POWER1: i32 = 4;
pub const SFX_TAN00: i32 = 5;
pub const SFX_TAN01: i32 = 6;
pub const SFX_TAN02: i32 = 7;
pub const SFX_OK00: i32 = 8;
pub const SFX_CANCEL00: i32 = 9;
pub const SFX_SELECT00: i32 = 10;
pub const SFX_GUN00: i32 = 11;
pub const SFX_CAT00: i32 = 12;
pub const SFX_LAZER00: i32 = 13;
pub const SFX_LAZER01: i32 = 14;
pub const SFX_ENEP01: i32 = 15;
pub const SFX_NEP00: i32 = 16;
pub const SFX_DAMAGE00: i32 = 17;
pub const SFX_ITEM00: i32 = 18;
pub const SFX_KIRA00: i32 = 19;
pub const SFX_KIRA01: i32 = 20;
pub const SFX_KIRA02: i32 = 21;
pub const SFX_EXTEND: i32 = 22;
pub const SFX_TIMEOUT: i32 = 23;
pub const SFX_GRAZE: i32 = 24;
pub const SFX_POWERUP: i32 = 25;

pub static g_SoundEffects: [SoundEffectData; 32] = [
    SoundEffectData { fileIdx: SFX_PLST00, volume: -1500, unk: 0 },
    SoundEffectData { fileIdx: SFX_PLST00, volume: -2000, unk: 0 },
    SoundEffectData { fileIdx: SFX_ENEP00, volume: -1200, unk: 5 },
    SoundEffectData { fileIdx: SFX_ENEP00, volume: -1400, unk: 5 },
    SoundEffectData { fileIdx: SFX_PLDEAD00, volume: -1000, unk: 100 },
    SoundEffectData { fileIdx: SFX_POWER0, volume: -500, unk: 100 },
    SoundEffectData { fileIdx: SFX_POWER1, volume: -500, unk: 100 },
    SoundEffectData { fileIdx: SFX_TAN00, volume: -1700, unk: 50 },
    SoundEffectData { fileIdx: SFX_TAN01, volume: -1700, unk: 50 },
    SoundEffectData { fileIdx: SFX_TAN02, volume: -1700, unk: 50 },
    SoundEffectData { fileIdx: SFX_OK00, volume: -1000, unk: 100 },
    SoundEffectData { fileIdx: SFX_CANCEL00, volume: -1000, unk: 100 },
    SoundEffectData { fileIdx: SFX_SELECT00, volume: -1900, unk: 10 },
    SoundEffectData { fileIdx: SFX_GUN00, volume: -1200, unk: 10 },
    SoundEffectData { fileIdx: SFX_CAT00, volume: -900, unk: 100 },
    SoundEffectData { fileIdx: SFX_TAN00, volume: -1500, unk: 50 },
    SoundEffectData { fileIdx: SFX_LAZER00, volume: -900, unk: 50 },
    SoundEffectData { fileIdx: SFX_LAZER01, volume: -900, unk: 50 },
    SoundEffectData { fileIdx: SFX_ENEP01, volume: -600, unk: 100 },
    SoundEffectData { fileIdx: SFX_NEP00, volume: -400, unk: 100 },
    SoundEffectData { fileIdx: SFX_DAMAGE00, volume: -1100, unk: 0 },
    SoundEffectData { fileIdx: SFX_ITEM00, volume: -900, unk: 0 },
    SoundEffectData { fileIdx: SFX_TAN00, volume: -1800, unk: 20 },
    SoundEffectData { fileIdx: SFX_TAN01, volume: -1800, unk: 20 },
    SoundEffectData { fileIdx: SFX_TAN02, volume: -1800, unk: 20 },
    SoundEffectData { fileIdx: SFX_KIRA00, volume: -300, unk: 50 },
    SoundEffectData { fileIdx: SFX_KIRA01, volume: -600, unk: 50 },
    SoundEffectData { fileIdx: SFX_KIRA02, volume: -800, unk: 50 },
    SoundEffectData { fileIdx: SFX_EXTEND, volume: -100, unk: 140 },
    SoundEffectData { fileIdx: SFX_TIMEOUT, volume: -500, unk: 100 },
    SoundEffectData { fileIdx: SFX_GRAZE, volume: -1000, unk: 20 },
    SoundEffectData { fileIdx: SFX_POWERUP, volume: -1000, unk: 90 },
];

pub static g_SoundEffectFiles: [&str; 26] = [
    "data/wav/plst00.wav",
    "data/wav/enep00.wav",
    "data/wav/pldead00.wav",
    "data/wav/power0.wav",
    "data/wav/power1.wav",
    "data/wav/tan00.wav",
    "data/wav/tan01.wav",
    "data/wav/tan02.wav",
    "data/wav/ok00.wav",
    "data/wav/cancel00.wav",
    "data/wav/select00.wav",
    "data/wav/gun00.wav",
    "data/wav/cat00.wav",
    "data/wav/lazer00.wav",
    "data/wav/lazer01.wav",
    "data/wav/enep01.wav",
    "data/wav/nep00.wav",
    "data/wav/damage00.wav",
    "data/wav/item00.wav",
    "data/wav/kira00.wav",
    "data/wav/kira01.wav",
    "data/wav/kira02.wav",
    "data/wav/extend.wav",
    "data/wav/timeout.wav",
    "data/wav/graze.wav",
    "data/wav/powerup.wav",
];

// ---------------------------------------------------------------------------
// SoundPlayer
// ---------------------------------------------------------------------------

pub struct SoundPlayer {
    pub dsoundHdl: LPDIRECTSOUND,
    pub soundBuffers: [LPDIRECTSOUNDBUFFER; SOUND_EFFECT_COUNT],
    pub duplicateSoundBuffers: [LPDIRECTSOUNDBUFFER; SOUND_EFFECT_COUNT],
    pub unk408: [i32; SOUND_EFFECT_COUNT],
    pub initSoundBuffer: LPDIRECTSOUNDBUFFER,
    pub gameWindow: *mut c_void,
    pub manager: *mut CSoundManager,
    pub backgroundMusicThreadId: u32,
    pub backgroundMusicThreadHandle: *mut c_void,
    pub soundBuffersToPlay: [i32; SFX_QUEUE_LENGTH],
    pub backgroundMusic: *mut CStreamingSound,
    pub backgroundMusicUpdateEvent: *mut c_void,
    pub isLooping: BOOL,
}

impl SoundPlayer {
    pub const fn new() -> SoundPlayer {
        SoundPlayer {
            dsoundHdl: 0,
            soundBuffers: [0; SOUND_EFFECT_COUNT],
            duplicateSoundBuffers: [0; SOUND_EFFECT_COUNT],
            unk408: [-1; SOUND_EFFECT_COUNT],
            initSoundBuffer: 0,
            gameWindow: core::ptr::null_mut(),
            manager: core::ptr::null_mut(),
            backgroundMusicThreadId: 0,
            backgroundMusicThreadHandle: core::ptr::null_mut(),
            soundBuffersToPlay: [NO_SOUND; SFX_QUEUE_LENGTH],
            backgroundMusic: core::ptr::null_mut(),
            backgroundMusicUpdateEvent: core::ptr::null_mut(),
            isLooping: FALSE,
        }
    }
}

pub static mut g_SoundPlayer: SoundPlayer = SoundPlayer::new();

impl SoundPlayer {
    pub unsafe fn InitializeDSound(&mut self, hwnd: *mut c_void) -> ZunResult {
        if !self.manager.is_null() {
            drop(Box::from_raw(self.manager));
            self.manager = core::ptr::null_mut();
        }
        self.manager = Box::into_raw(Box::new(CSoundManager::new()));
        if FAILED((*self.manager).Initialize(hwnd, 2, 2, 44100, 16)) {
            g_GameErrorContext.Log(TH_ERR_SOUNDPLAYER_FAILED_TO_INITIALIZE_OBJECT);
            drop(Box::from_raw(self.manager));
            self.manager = core::ptr::null_mut();
            return ZUN_ERROR;
        }
        self.dsoundHdl = (*self.manager).GetDirectSound();

        self.backgroundMusicThreadHandle = core::ptr::null_mut();
        // TODO: original creates and loops a silent `initSoundBuffer` through
        // DirectSound. The WebAudio host has no equivalent need; skipped.
        self.initSoundBuffer = 0;
        // TODO: SetTimer(gameWindow, 0, 250, NULL) is not used on the web;
        // fade stepping is driven from UpdateFades() each frame.

        self.gameWindow = hwnd;
        g_GameErrorContext.Log(TH_DBG_SOUNDPLAYER_INIT_SUCCESS);
        ZUN_SUCCESS
    }

    pub unsafe fn Release(&mut self) -> ZunResult {
        if self.manager.is_null() {
            return ZUN_SUCCESS;
        }
        for i in 0..SOUND_EFFECT_COUNT {
            self.duplicateSoundBuffers[i] = 0;
            self.soundBuffers[i] = 0;
        }
        self.StopBGM();
        self.dsoundHdl = 0;
        self.initSoundBuffer = 0;
        if !self.manager.is_null() {
            drop(Box::from_raw(self.manager));
            self.manager = core::ptr::null_mut();
        }
        ZUN_SUCCESS
    }

    /// `SoundPlayer::LoadSound`: loads a sound effect WAV from the PBG3
    /// archives into the host and stores the returned host WAV id.
    pub unsafe fn LoadSound(&mut self, idx: i32, path: &str) -> ZunResult {
        if self.manager.is_null() {
            return ZUN_SUCCESS;
        }
        if idx < 0 || idx as usize >= SOUND_EFFECT_COUNT {
            return ZUN_ERROR;
        }
        self.soundBuffers[idx as usize] = 0;

        let soundFileData = FileSystem::OpenPath(path, 0);
        if soundFileData.is_null() {
            return ZUN_ERROR;
        }
        let fileSize = g_ReadFileSize;
        if fileSize < 12 {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_NOT_A_WAV_FILE_A, path));
            ZUN_FREE(soundFileData);
            return ZUN_ERROR;
        }
        if core::slice::from_raw_parts(soundFileData, 4) != b"RIFF" {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_NOT_A_WAV_FILE_A, path));
            ZUN_FREE(soundFileData);
            return ZUN_ERROR;
        }
        if core::slice::from_raw_parts(soundFileData.add(8), 4) != b"WAVE" {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_NOT_A_WAV_FILE_B, path));
            ZUN_FREE(soundFileData);
            return ZUN_ERROR;
        }
        let mut formatSize: i32 = 0;
        let wavDataPtr = GetWavFormatData(
            soundFileData.add(12),
            b"fmt ",
            &mut formatSize,
            (fileSize - 12) as u32,
        );
        if wavDataPtr.is_null() {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_NOT_A_WAV_FILE_B, path));
            ZUN_FREE(soundFileData);
            return ZUN_ERROR;
        }
        let wavDataPtr = GetWavFormatData(
            soundFileData.add(12),
            b"data",
            &mut formatSize,
            (fileSize - 12) as u32,
        );
        if wavDataPtr.is_null() {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_NOT_A_WAV_FILE_B, path));
            ZUN_FREE(soundFileData);
            return ZUN_ERROR;
        }

        // Web: the host parses the RIFF container and decodes it into WebAudio.
        let id = host::snd_wav_load(soundFileData, fileSize as usize);
        self.soundBuffers[idx as usize] = id;
        ZUN_FREE(soundFileData);
        ZUN_SUCCESS
    }

    pub unsafe fn LoadWav(&mut self, path: &str) -> ZunResult {
        if self.manager.is_null() {
            return ZUN_ERROR;
        }
        if g_Supervisor.cfg.playSounds == 0 {
            return ZUN_ERROR;
        }
        if self.dsoundHdl == 0 {
            return ZUN_ERROR;
        }
        self.StopBGM();
        crate::DebugPrint::DebugPrint("load BGM\n");

        let mut waveFile = CWaveFile::new();
        let res = waveFile.Open(path, core::ptr::null_mut(), WAVEFILE_READ);
        if FAILED(res) {
            crate::DebugPrint::DebugPrint(&format!("error : wav file load error {}\n", path));
            waveFile.Close();
            return ZUN_ERROR;
        }
        if waveFile.GetSize() == 0 {
            waveFile.Close();
            return ZUN_ERROR;
        }
        // TODO: original waits 100ms with timeGetTime() here (BUILT_SINCE 101).
        // Skipped on the web to avoid blocking the browser main thread.
        waveFile.Close();
        let (blockAlign, numSamplesPerSec) = if !waveFile.m_pwfx.is_null() {
            ((*waveFile.m_pwfx).nBlockAlign as u32, (*waveFile.m_pwfx).nSamplesPerSec)
        } else {
            (BACKGROUND_MUSIC_WAV_BLOCK_ALIGN, 44100)
        };
        let mut notifySize = numSamplesPerSec * BACKGROUND_MUSIC_STREAM_SECONDS * blockAlign
            / BACKGROUND_MUSIC_STREAM_NOTIFICATIONS;
        if blockAlign != 0 {
            notifySize -= notifySize % blockAlign;
        }

        // TODO: original spawns SoundPlayer_BackgroundMusicPlayerThread and
        // creates backgroundMusicUpdateEvent. WebAudio streams/loops in the
        // browser audio thread instead.
        let res = (*self.manager).CreateStreaming(
            &mut self.backgroundMusic,
            path,
            DSBCAPS_GETCURRENTPOSITION2 | DSBCAPS_CTRLPOSITIONNOTIFY,
            0,
            BACKGROUND_MUSIC_STREAM_NOTIFICATIONS,
            notifySize,
            self.backgroundMusicUpdateEvent,
        );
        if FAILED(res) {
            crate::DebugPrint::DebugPrint(TH_ERR_SOUNDPLAYER_FAILED_TO_CREATE_BGM_SOUND_BUFFER);
            return ZUN_ERROR;
        }
        crate::DebugPrint::DebugPrint("comp\n");
        // TODO: second 100ms wait from the original (BUILT_SINCE 101) skipped.
        ZUN_SUCCESS
    }

    /// `SoundPlayer::LoadPos`: reads the ZUN `.pos` loop-point file (two
    /// little-endian i32 sample counts) and sets loop points in bytes.
    pub unsafe fn LoadPos(&mut self, path: &str) -> ZunResult {
        if self.manager.is_null() {
            return ZUN_ERROR;
        }
        if g_Supervisor.cfg.playSounds == 0 {
            return ZUN_ERROR;
        }
        if self.backgroundMusic.is_null() {
            return ZUN_ERROR;
        }

        // Web: `.pos` files may live next to the external BGM WAVs, or inside
        // the MD archive (where the original game stores them).
        let mut buf = [0u8; 8];
        let mut n = 0i32;
        let handle = host::fs_open(path);
        if handle != 0 {
            let len = host::fs_len(handle);
            if len >= 8 {
                n = host::fs_read(handle, buf.as_mut_ptr(), 8);
            }
            host::fs_close(handle);
        }
        if n < 8 {
            let data = FileSystem::OpenPath(path, FALSE);
            if data.is_null() {
                return ZUN_ERROR;
            }
            if g_ReadFileSize < 8 {
                ZUN_FREE(data);
                return ZUN_ERROR;
            }
            core::ptr::copy_nonoverlapping(data, buf.as_mut_ptr(), 8);
            ZUN_FREE(data);
        }
        let loopStart = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let loopEnd = i32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);

        let bgmFile = (*self.backgroundMusic).GetWaveFile();
        if bgmFile.is_null() {
            return ZUN_ERROR;
        }
        (*bgmFile).SetLoopPoints(loopStart.wrapping_mul(4), loopEnd.wrapping_mul(4));
        ZUN_SUCCESS
    }

    pub unsafe fn PlayBGM(&mut self, isLooping: BOOL) -> ZunResult {
        crate::DebugPrint::DebugPrint("play BGM\n");
        if self.backgroundMusic.is_null() {
            return ZUN_ERROR;
        }
        let res = (*self.backgroundMusic).Reset();
        if FAILED(res) {
            return ZUN_ERROR;
        }
        let buffer = (*self.backgroundMusic).GetBuffer(0);
        let res = (*self.backgroundMusic).FillBufferWithSound(buffer, isLooping);
        if FAILED(res) {
            return ZUN_ERROR;
        }

        // Web: start the BGM through the host instead of DirectSound.
        // `loop_start` is the loop start offset in bytes (matching
        // CWaveFile::m_loopStartPoint); -1 tells the host not to loop.
        let wavId = if (&(*self.backgroundMusic).base.m_apDSBuffer).is_empty() {
            0
        } else {
            (&(*self.backgroundMusic).base.m_apDSBuffer)[0]
        };
        let loopStart = if isLooping != 0 {
            let wf = (*self.backgroundMusic).GetWaveFile();
            if !wf.is_null() && (*wf).m_loopStartPoint > 0 {
                (*wf).m_loopStartPoint
            } else {
                0
            }
        } else {
            -1
        };
        let voice = host::snd_bgm_play(wavId, loopStart);
        (*self.backgroundMusic).base.m_voice = voice;
        (*self.backgroundMusic).base.m_dwIsFadingOut = FALSE;
        (*self.backgroundMusic).base.m_dwCurFadeoutProgress = 0;
        (*self.backgroundMusic).base.m_dwTotalFadeout = 0;

        crate::DebugPrint::DebugPrint("comp\n");
        self.isLooping = isLooping;
        ZUN_SUCCESS
    }

    pub unsafe fn StopBGM(&mut self) {
        if !self.backgroundMusic.is_null() {
            (*self.backgroundMusic).Stop();
            // TODO: original posts WM_QUIT to and joins the BGM streaming
            // thread; there is no thread on the web.
            drop(Box::from_raw(self.backgroundMusic));
            self.backgroundMusic = core::ptr::null_mut();
            crate::DebugPrint::DebugPrint("stop BGM\n");
        }
    }

    pub unsafe fn UpdateFades(&mut self) {
        if !self.backgroundMusic.is_null() {
            (*self.backgroundMusic).UpdateFadeOut();
        }
    }

    pub unsafe fn FadeOut(&mut self, seconds: f32) {
        if !self.backgroundMusic.is_null() {
            (*self.backgroundMusic).StartFadeOut(seconds);
        }
    }

    pub unsafe fn InitSoundBuffers(&mut self) -> ZunResult {
        if self.manager.is_null() {
            return ZUN_ERROR;
        } else if self.dsoundHdl == 0 {
            return ZUN_SUCCESS;
        } else {
            for i in 0..SFX_QUEUE_LENGTH {
                self.soundBuffersToPlay[i] = NO_SOUND;
            }
            for i in 0..g_SoundEffectFiles.len() {
                if self.LoadSound(i as i32, g_SoundEffectFiles[i]) != ZUN_SUCCESS {
                    g_GameErrorContext.Log(&crate::th_fmt!(
                        TH_ERR_SOUNDPLAYER_FAILED_TO_LOAD_SOUND_FILE,
                        g_SoundEffectFiles[i]
                    ));
                    return ZUN_ERROR;
                }
            }
            for i in 0..g_SoundEffects.len() {
                let fileIdx = g_SoundEffects[i].fileIdx;
                let bufId = if fileIdx >= 0 && (fileIdx as usize) < SOUND_EFFECT_COUNT {
                    self.soundBuffers[fileIdx as usize]
                } else {
                    0
                };
                // Web: "duplicate" DirectSound buffers are just the same host
                // WAV id; each snd_wav_play starts a fresh voice.
                self.duplicateSoundBuffers[i] = bufId;
            }
        }
        ZUN_SUCCESS
    }

    pub unsafe fn PlaySoundId(&mut self, sound: i32) {
        if sound < 0 || sound as usize >= g_SoundEffects.len() {
            return;
        }
        let unk = g_SoundEffects[sound as usize].unk;
        let mut i = 0usize;
        while i < SFX_QUEUE_LENGTH {
            if !IS_VALID_SFX(self.soundBuffersToPlay[i]) {
                break;
            }
            if self.soundBuffersToPlay[i] == sound {
                return;
            }
            i += 1;
        }
        if i >= SFX_QUEUE_LENGTH {
            return;
        }
        self.soundBuffersToPlay[i] = sound;
        self.unk408[sound as usize] = unk as i32;
    }

    pub unsafe fn PlaySounds(&mut self) {
        if self.manager.is_null() {
            return;
        }
        if g_Supervisor.cfg.playSounds == 0 {
            return;
        }
        for i in 0..SFX_QUEUE_LENGTH {
            if !IS_VALID_SFX(self.soundBuffersToPlay[i]) {
                break;
            }
            let sndBufIdx = self.soundBuffersToPlay[i];
            self.soundBuffersToPlay[i] = NO_SOUND;
            if sndBufIdx < 0 || sndBufIdx as usize >= SOUND_EFFECT_COUNT {
                continue;
            }
            let id = self.duplicateSoundBuffers[sndBufIdx as usize];
            if id == 0 {
                continue;
            }
            let sfx = g_SoundEffects[sndBufIdx as usize];
            // DirectSound volume is in centibels; convert to linear gain for
            // the host. TODO: the original `unk` field was never applied to
            // playback (only stored in unk408), so panning is centered.
            let volume = CentibelsToLinear(sfx.volume as i32);
            host::snd_wav_play(id, volume, 0.0);
        }
    }
}

/// `SoundPlayer_BackgroundMusicPlayerThread`: the web host streams BGM in
/// WebAudio, so the Win32 message/notification loop is not needed.
pub unsafe extern "system" fn SoundPlayer_BackgroundMusicPlayerThread(
    _lpThreadParameter: *mut c_void,
) -> u32 {
    // TODO: DirectSound notification pump; replaced by web/js/audio.js.
    0
}

/// `GetWavFormatData` from SoundPlayer.cpp.
unsafe fn GetWavFormatData(
    mut soundData: *mut u8,
    formatString: &[u8; 4],
    formatSize: *mut i32,
    mut fileSizeExcludingFormat: u32,
) -> *mut u8 {
    while fileSizeExcludingFormat > 0 {
        *formatSize = core::ptr::read_unaligned(soundData.add(4) as *const i32);
        let chunkId = core::slice::from_raw_parts(soundData, 4);
        if chunkId == formatString {
            return soundData.add(8);
        }
        if *formatSize < 0 {
            break;
        }
        let step = (*formatSize as u32).saturating_add(8);
        if step > fileSizeExcludingFormat {
            break;
        }
        fileSizeExcludingFormat -= step;
        soundData = soundData.add(step as usize);
    }
    core::ptr::null_mut()
}
