//! Port of `zwave.hpp` + `zwave.cpp` (Microsoft DSUtil wave / DirectSound helper).
//!
//! The web host has no DirectSound: WAV buffers are loaded into WebAudio via
//! `host::snd_wav_load` and played through `host::snd_wav_play` /
//! `host::snd_bgm_play`. The classes, field names and method names are kept so
//! the code can still be diffed against the C++ source; every place where the
//! DirectSound API had to be replaced by the host boundary is marked with a
//! `TODO` comment.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables)]

use core::ffi::c_void;
use crate::DebugPrint::DebugPrint;
use crate::Global::{FileSystem, ZUN_ALLOC, ZUN_FREE};
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::{BOOL, FALSE, FAILED, HRESULT, S_OK, TRUE};
use crate::host;

// ---------------------------------------------------------------------------
// DirectSound handles (web: 0 = NULL, nonzero = host audio handle)
// ---------------------------------------------------------------------------

pub type LPDIRECTSOUND = u32;
pub type LPDIRECTSOUNDBUFFER = u32;
pub type LPDIRECTSOUND3DBUFFER = u32;

/// Non-zero sentinel stored in `CSoundManager::m_pDS` after initialization.
pub const HOST_DIRECTSOUND: LPDIRECTSOUND = 1;

pub const WAVEFILE_READ: u32 = 1;
pub const WAVEFILE_WRITE: u32 = 2;
pub const WAVE_FORMAT_PCM: u16 = 1;

/// `DSBPLAY_LOOPING` from dsound.h.
pub const DSBPLAY_LOOPING: u32 = 1;

// HRESULTs not present in decomp.rs (any negative value counts as FAILED).
pub const S_FALSE: HRESULT = 1;
pub const CO_E_NOTINITIALIZED: HRESULT = -1;
pub const E_FAIL: HRESULT = -2;
pub const E_INVALIDARG: HRESULT = -3;
pub const E_OUTOFMEMORY: HRESULT = -4;
pub const E_NOTIMPL: HRESULT = -5;
pub const E_UNEXPECTED: HRESULT = -6;

pub const DSBCAPS_PRIMARYBUFFER: u32 = 0x00000001;
pub const DSBCAPS_CTRLVOLUME: u32 = 0x00000080;
pub const DSBCAPS_GETCURRENTPOSITION2: u32 = 0x00010000;
pub const DSBCAPS_CTRLPOSITIONNOTIFY: u32 = 0x00000100;
pub const DSBCAPS_GLOBALFOCUS: u32 = 0x00008000;
pub const DSBCAPS_LOCSOFTWARE: u32 = 0x00000008;

// ---------------------------------------------------------------------------
// Win32 multimedia structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone)]
pub struct WAVEFORMATEX {
    pub wFormatTag: u16,
    pub nChannels: u16,
    pub nSamplesPerSec: u32,
    pub nAvgBytesPerSec: u32,
    pub nBlockAlign: u16,
    pub wBitsPerSample: u16,
    pub cbSize: u16,
}

impl WAVEFORMATEX {
    pub const fn zeroed() -> WAVEFORMATEX {
        WAVEFORMATEX {
            wFormatTag: 0,
            nChannels: 0,
            nSamplesPerSec: 0,
            nAvgBytesPerSec: 0,
            nBlockAlign: 0,
            wBitsPerSample: 0,
            cbSize: 0,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct MMCKINFO {
    pub ckid: u32,
    pub cksize: u32,
    pub fccType: u32,
    pub dwDataOffset: u32,
    pub dwFlags: u32,
}

impl MMCKINFO {
    pub const fn zeroed() -> MMCKINFO {
        MMCKINFO {
            ckid: 0,
            cksize: 0,
            fccType: 0,
            dwDataOffset: 0,
            dwFlags: 0,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct MMIOINFO {
    pub dwFlags: u32,
}

impl MMIOINFO {
    pub const fn zeroed() -> MMIOINFO {
        MMIOINFO { dwFlags: 0 }
    }
}

#[inline]
pub fn mmioFOURCC(c0: u8, c1: u8, c2: u8, c3: u8) -> u32 {
    (c0 as u32) | ((c1 as u32) << 8) | ((c2 as u32) << 16) | ((c3 as u32) << 24)
}

/// Converts DirectSound centibels (-10000..=0) to a linear 0..=1 gain.
/// The host audio API (`snd_wav_play`, `snd_bgm_set_volume`) works with linear
/// gains, while the original DirectSound code uses hundredths of a decibel.
pub fn CentibelsToLinear(centibels: i32) -> f32 {
    if centibels <= -10000 {
        0.0
    } else if centibels >= 0 {
        1.0
    } else {
        10.0_f32.powf(centibels as f32 / 2000.0)
    }
}

// ---------------------------------------------------------------------------
// CSoundManager
// ---------------------------------------------------------------------------

pub struct CSoundManager {
    pub m_pDS: LPDIRECTSOUND,
}

impl CSoundManager {
    pub const fn new() -> CSoundManager {
        CSoundManager { m_pDS: 0 }
    }

    /// `CSoundManager::Initialize`: on the web host this just boots WebAudio.
    pub unsafe fn Initialize(
        &mut self,
        _hWnd: *mut c_void,
        _dwCoopLevel: u32,
        dwPrimaryChannels: u32,
        dwPrimaryFreq: u32,
        dwPrimaryBitRate: u32,
    ) -> HRESULT {
        host::snd_init();
        // TODO: DirectSoundCreate8 / SetCooperativeLevel are replaced by the
        // host WebAudio context created in host::snd_init().
        self.m_pDS = HOST_DIRECTSOUND;
        self.SetPrimaryBufferFormat(dwPrimaryChannels, dwPrimaryFreq, dwPrimaryBitRate);
        S_OK
    }

    pub fn GetDirectSound(&self) -> LPDIRECTSOUND {
        self.m_pDS
    }

    /// `CSoundManager::SetPrimaryBufferFormat`: the browser audio context has
    /// a fixed output format, so there is no primary buffer to reconfigure.
    pub unsafe fn SetPrimaryBufferFormat(
        &mut self,
        _dwPrimaryChannels: u32,
        _dwPrimaryFreq: u32,
        _dwPrimaryBitRate: u32,
    ) -> HRESULT {
        if self.m_pDS == 0 {
            return CO_E_NOTINITIALIZED;
        }
        // TODO: DirectSound primary buffer format selection; the WebAudio
        // context in web/js/audio.js decides the actual output format.
        S_OK
    }

    /// `CSoundManager::Create`: opens a wave file and registers its bytes with
    /// the host as a playable WAV id, then creates a `CSound`.
    pub unsafe fn Create(
        &mut self,
        ppSound: *mut *mut CSound,
        strWaveFileName: &str,
        dwCreationFlags: u32,
        _guid3DAlgorithm: u32,
        dwNumBuffers: u32,
    ) -> HRESULT {
        let mut pWaveFile = Box::new(CWaveFile::new());
        let hr = pWaveFile.Open(strWaveFileName, core::ptr::null_mut(), WAVEFILE_READ);
        if FAILED(hr) {
            return hr;
        }
        let wavId = host::snd_wav_load(pWaveFile.m_pbData, pWaveFile.m_ulDataSize as usize);
        let dwDSBufferSize = pWaveFile.GetSize();
        let waveFilePtr = Box::into_raw(pWaveFile);
        let mut buffers = Vec::new();
        for _ in 0..dwNumBuffers {
            buffers.push(wavId);
        }
        let sound = Box::into_raw(Box::new(CSound::new(
            buffers,
            dwDSBufferSize,
            dwNumBuffers,
            waveFilePtr,
        )));
        if !ppSound.is_null() {
            *ppSound = sound;
        } else {
            drop(Box::from_raw(sound));
        }
        // TODO: dwCreationFlags (DSBCAPS_*) are not needed by the host API.
        S_OK
    }

    /// `CSoundManager::CreateFromMemory`: the host loader expects a complete
    /// WAV container; if `pbData` is raw PCM the host may reject it.
    pub unsafe fn CreateFromMemory(
        &mut self,
        ppSound: *mut *mut CSound,
        pbData: *mut u8,
        ulDataSize: u32,
        pwfx: *mut WAVEFORMATEX,
        dwCreationFlags: u32,
        _guid3DAlgorithm: u32,
        dwNumBuffers: u32,
    ) -> HRESULT {
        let mut pWaveFile = Box::new(CWaveFile::new());
        let hr = pWaveFile.OpenFromMemory(pbData, ulDataSize, pwfx, dwCreationFlags);
        if FAILED(hr) {
            return hr;
        }
        let wavId = host::snd_wav_load(pbData, ulDataSize as usize);
        let waveFilePtr = Box::into_raw(pWaveFile);
        let mut buffers = Vec::new();
        for _ in 0..dwNumBuffers {
            buffers.push(wavId);
        }
        let sound = Box::into_raw(Box::new(CSound::new(
            buffers,
            ulDataSize,
            dwNumBuffers,
            waveFilePtr,
        )));
        if !ppSound.is_null() {
            *ppSound = sound;
        } else {
            drop(Box::from_raw(sound));
        }
        S_OK
    }

    /// `CSoundManager::CreateStreaming`: on the web host the whole WAV file is
    /// decoded and handed to WebAudio; looping/streaming notifications are
    /// handled by `web/js/audio.js` instead of a DirectSound circular buffer.
    pub unsafe fn CreateStreaming(
        &mut self,
        ppStreamingSound: *mut *mut CStreamingSound,
        strWaveFileName: &str,
        dwCreationFlags: u32,
        _guid3DAlgorithm: u32,
        dwNotifyCount: u32,
        dwNotifySize: u32,
        hNotifyEvent: *mut c_void,
    ) -> HRESULT {
        if self.m_pDS == 0 {
            return CO_E_NOTINITIALIZED;
        }
        let mut pWaveFile = Box::new(CWaveFile::new());
        let hr = pWaveFile.Open(strWaveFileName, core::ptr::null_mut(), WAVEFILE_READ);
        if FAILED(hr) {
            return E_FAIL;
        }
        let wavId = host::snd_wav_load(pWaveFile.m_pbData, pWaveFile.m_ulDataSize as usize);
        let dwDSBufferSize = dwNotifySize.saturating_mul(dwNotifyCount);
        let waveFilePtr = Box::into_raw(pWaveFile);
        let mut streaming = Box::new(CStreamingSound::new(wavId, dwDSBufferSize, waveFilePtr, dwNotifySize));
        streaming.m_dwNotifyCount = dwNotifyCount;
        streaming.m_hNotifyEvent = hNotifyEvent;
        if !ppStreamingSound.is_null() {
            *ppStreamingSound = Box::into_raw(streaming);
        } else {
            drop(streaming);
        }
        // TODO: dwCreationFlags / DSBPOSITIONNOTIFY events are not used by the
        // WebAudio host; streaming refill lives in web/js/audio.js.
        S_OK
    }
}

impl Default for CSoundManager {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// CSound
// ---------------------------------------------------------------------------

pub struct CSound {
    pub m_apDSBuffer: Vec<LPDIRECTSOUNDBUFFER>,
    pub m_dwDSBufferSize: u32,
    pub m_pWaveFile: *mut CWaveFile,
    pub m_dwNumBuffers: u32,

    // th06 extensions for fadeout
    pub m_dwCurFadeoutProgress: i32,
    pub m_dwTotalFadeout: i32,
    pub m_dwIsFadingOut: BOOL,

    /// Web extension: host BGM voice id returned by `snd_bgm_play` (0 = none).
    pub m_voice: u32,
}

impl CSound {
    pub unsafe fn new(
        apDSBuffer: Vec<LPDIRECTSOUNDBUFFER>,
        dwDSBufferSize: u32,
        dwNumBuffers: u32,
        pWaveFile: *mut CWaveFile,
    ) -> CSound {
        let mut s = CSound {
            m_apDSBuffer: apDSBuffer,
            m_dwDSBufferSize: dwDSBufferSize,
            m_pWaveFile: pWaveFile,
            m_dwNumBuffers: dwNumBuffers,
            m_dwCurFadeoutProgress: 0,
            m_dwTotalFadeout: 0,
            m_dwIsFadingOut: FALSE,
            m_voice: 0,
        };
        // Original constructor pre-fills the buffer; the host decodes the
        // whole WAV during snd_wav_load(), so nothing to fill here.
        if !s.m_apDSBuffer.is_empty() {
            let first = s.m_apDSBuffer[0];
            s.FillBufferWithSound(first, FALSE);
        }
        s
    }

    pub unsafe fn FillBufferWithSound(
        &mut self,
        pDSB: LPDIRECTSOUNDBUFFER,
        _bRepeatWavIfBufferLarger: BOOL,
    ) -> HRESULT {
        if pDSB == 0 {
            return CO_E_NOTINITIALIZED;
        }
        // TODO: DirectSound Lock/Unlock buffer filling. The host keeps the
        // decoded WAV in memory and handles looping/silence itself.
        S_OK
    }

    pub unsafe fn RestoreBuffer(
        &mut self,
        pDSB: LPDIRECTSOUNDBUFFER,
        pbWasRestored: *mut BOOL,
    ) -> HRESULT {
        if pDSB == 0 {
            return CO_E_NOTINITIALIZED;
        }
        if !pbWasRestored.is_null() {
            *pbWasRestored = FALSE;
        }
        // WebAudio buffers are never lost; report "not restored".
        S_FALSE
    }

    pub unsafe fn GetFreeBuffer(&mut self) -> LPDIRECTSOUNDBUFFER {
        if self.m_apDSBuffer.is_empty() {
            return 0;
        }
        // TODO: DirectSound GetStatus(DSBSTATUS_PLAYING) voice management is
        // not exposed by the host; always reuse the first buffer.
        self.m_apDSBuffer[0]
    }

    pub unsafe fn GetBuffer(&self, dwIndex: u32) -> LPDIRECTSOUNDBUFFER {
        if self.m_apDSBuffer.is_empty() {
            return 0;
        }
        if dwIndex >= self.m_dwNumBuffers && dwIndex as usize >= self.m_apDSBuffer.len() {
            return 0;
        }
        if (dwIndex as usize) < self.m_apDSBuffer.len() {
            self.m_apDSBuffer[dwIndex as usize]
        } else {
            0
        }
    }

    pub unsafe fn Get3DBufferInterface(
        &mut self,
        _dwIndex: u32,
        ppDS3DBuffer: *mut LPDIRECTSOUND3DBUFFER,
    ) -> HRESULT {
        if self.m_apDSBuffer.is_empty() {
            return CO_E_NOTINITIALIZED;
        }
        if !ppDS3DBuffer.is_null() {
            *ppDS3DBuffer = 0;
        }
        // TODO: 3D DirectSound buffers are not supported by the host.
        E_NOTIMPL
    }

    pub unsafe fn Play(&mut self, _dwPriority: u32, dwFlags: u32) -> HRESULT {
        if self.m_apDSBuffer.is_empty() {
            return CO_E_NOTINITIALIZED;
        }
        let pDSB = self.GetFreeBuffer();
        if pDSB == 0 {
            return E_FAIL;
        }
        self.m_dwIsFadingOut = FALSE;
        self.m_dwCurFadeoutProgress = 0;
        self.m_dwTotalFadeout = 0;

        if (dwFlags & DSBPLAY_LOOPING) != 0 {
            let loopStart = if !self.m_pWaveFile.is_null() && (*self.m_pWaveFile).m_loopStartPoint > 0 {
                (*self.m_pWaveFile).m_loopStartPoint
            } else {
                0
            };
            self.m_voice = host::snd_bgm_play(pDSB, loopStart);
        } else {
            host::snd_wav_play(pDSB, 1.0, 0.0);
        }
        S_OK
    }

    pub unsafe fn Stop(&mut self) -> HRESULT {
        if self.m_apDSBuffer.is_empty() {
            return CO_E_NOTINITIALIZED;
        }
        // TODO: there is no host API to stop one-shot WAV effects; BGM voices
        // (started through snd_bgm_play) can be stopped.
        if self.m_voice != 0 {
            host::snd_bgm_stop(self.m_voice, 0.0);
            self.m_voice = 0;
        }
        self.m_dwIsFadingOut = FALSE;
        S_OK
    }

    pub unsafe fn Reset(&mut self) -> HRESULT {
        if self.m_apDSBuffer.is_empty() {
            return CO_E_NOTINITIALIZED;
        }
        // TODO: DirectSound SetCurrentPosition(0). The host restarts playback
        // from the beginning on the next snd_bgm_play / snd_wav_play call.
        S_OK
    }

    pub unsafe fn IsSoundPlaying(&self) -> BOOL {
        // TODO: the host does not expose playback state; always report false.
        FALSE
    }

    pub fn GetWaveFile(&self) -> *mut CWaveFile {
        self.m_pWaveFile
    }
}

impl Drop for CSound {
    fn drop(&mut self) {
        unsafe {
            if self.m_voice != 0 {
                host::snd_bgm_stop(self.m_voice, 0.0);
                self.m_voice = 0;
            }
            if !self.m_pWaveFile.is_null() {
                drop(Box::from_raw(self.m_pWaveFile));
                self.m_pWaveFile = core::ptr::null_mut();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// CStreamingSound
// ---------------------------------------------------------------------------

pub struct CStreamingSound {
    pub base: CSound,
    pub m_dwLastPlayPos: u32,
    pub m_dwPlayProgress: u32,
    pub m_dwNotifySize: u32,
    pub m_dwNextWriteOffset: u32,
    pub m_bFillNextNotificationWithSilence: BOOL,
    // Web additions: notification setup is kept for structure fidelity.
    pub m_dwNotifyCount: u32,
    pub m_hNotifyEvent: *mut c_void,
}

impl core::ops::Deref for CStreamingSound {
    type Target = CSound;
    fn deref(&self) -> &CSound {
        &self.base
    }
}

impl core::ops::DerefMut for CStreamingSound {
    fn deref_mut(&mut self) -> &mut CSound {
        &mut self.base
    }
}

impl CStreamingSound {
    pub unsafe fn new(
        pDSBuffer: LPDIRECTSOUNDBUFFER,
        dwDSBufferSize: u32,
        pWaveFile: *mut CWaveFile,
        dwNotifySize: u32,
    ) -> CStreamingSound {
        CStreamingSound {
            base: CSound::new(vec![pDSBuffer], dwDSBufferSize, 1, pWaveFile),
            m_dwLastPlayPos: 0,
            m_dwPlayProgress: 0,
            m_dwNotifySize: dwNotifySize,
            m_dwNextWriteOffset: 0,
            m_bFillNextNotificationWithSilence: FALSE,
            m_dwNotifyCount: 0,
            m_hNotifyEvent: core::ptr::null_mut(),
        }
    }

    pub unsafe fn UpdateFadeOut(&mut self) -> HRESULT {
        if self.base.m_dwIsFadingOut != 0 {
            self.base.m_dwCurFadeoutProgress -= 1;
            if self.base.m_dwCurFadeoutProgress <= 0 {
                self.base.m_dwIsFadingOut = FALSE;
                if self.base.m_voice != 0 {
                    host::snd_bgm_stop(self.base.m_voice, 0.0);
                    self.base.m_voice = 0;
                }
                return 1;
            }
            if self.base.m_dwTotalFadeout > 0 {
                let vol = ((self.base.m_dwCurFadeoutProgress * 5000) / self.base.m_dwTotalFadeout) - 5000;
                if self.base.m_voice != 0 {
                    host::snd_bgm_set_volume(self.base.m_voice, CentibelsToLinear(vol));
                }
            }
        }
        0
    }

    /// `HandleWaveStreamNotification`: DirectSound circular-buffer refill.
    /// On the web host the audio backend streams and loops the decoded WAV
    /// itself, so the manual Lock/Read/Unlock cycle is not needed.
    pub unsafe fn HandleWaveStreamNotification(&mut self, _bLoopedPlay: BOOL) -> HRESULT {
        if self.base.m_apDSBuffer.is_empty() || self.base.m_pWaveFile.is_null() {
            return CO_E_NOTINITIALIZED;
        }
        // TODO: DirectSound streaming notifications (Lock/Read/Unlock, play
        // position tracking, silence fill). Handled by web/js/audio.js.
        S_OK
    }

    pub unsafe fn Reset(&mut self) -> HRESULT {
        if self.base.m_apDSBuffer.is_empty() || self.base.m_pWaveFile.is_null() {
            return CO_E_NOTINITIALIZED;
        }
        self.m_dwLastPlayPos = 0;
        self.m_dwPlayProgress = 0;
        self.m_dwNextWriteOffset = 0;
        self.m_bFillNextNotificationWithSilence = FALSE;
        if !self.base.m_pWaveFile.is_null() {
            (*self.base.m_pWaveFile).ResetFile(false);
        }
        S_OK
    }

    pub fn StartFadeOut(&mut self, seconds: f32) {
        self.base.m_dwIsFadingOut = TRUE;
        self.base.m_dwCurFadeoutProgress = (seconds * 60.0) as i32;
        self.base.m_dwTotalFadeout = self.base.m_dwCurFadeoutProgress;
    }
}

// ---------------------------------------------------------------------------
// CWaveFile
// ---------------------------------------------------------------------------

pub struct CWaveFile {
    pub m_pwfx: *mut WAVEFORMATEX,
    pub m_hmmio: u32,
    pub m_ck: MMCKINFO,
    pub m_ckRiff: MMCKINFO,
    pub m_dwSize: u32,
    pub m_mmioinfoOut: MMIOINFO,
    pub m_dwFlags: u32,
    pub m_bIsReadingFromMemory: BOOL,
    pub m_pbData: *mut u8,
    pub m_pbDataCur: *mut u8,
    pub m_ulDataSize: u32,

    // Zun extensions
    pub m_loopStartPoint: i32,
    pub m_loopEndPoint: i32,

    // Web additions: data-chunk size and ownership of m_pbData.
    pub m_dataSize: u32,
    pub m_ownsData: BOOL,
}

impl CWaveFile {
    pub const fn new() -> CWaveFile {
        CWaveFile {
            m_pwfx: core::ptr::null_mut(),
            m_hmmio: 0,
            m_ck: MMCKINFO::zeroed(),
            m_ckRiff: MMCKINFO::zeroed(),
            m_dwSize: 0,
            m_mmioinfoOut: MMIOINFO::zeroed(),
            m_dwFlags: 0,
            m_bIsReadingFromMemory: FALSE,
            m_pbData: core::ptr::null_mut(),
            m_pbDataCur: core::ptr::null_mut(),
            m_ulDataSize: 0,
            m_loopStartPoint: 0,
            m_loopEndPoint: 0,
            m_dataSize: 0,
            m_ownsData: FALSE,
        }
    }

    pub fn SetLoopPoints(&mut self, start: i32, end: i32) {
        self.m_loopStartPoint = start;
        self.m_loopEndPoint = end;
    }

    fn free_pwfx(&mut self) {
        if !self.m_pwfx.is_null() {
            unsafe {
                drop(Box::from_raw(self.m_pwfx));
            }
            self.m_pwfx = core::ptr::null_mut();
        }
    }

    /// `CWaveFile::Open`: reads the whole external wave file through the host
    /// filesystem into a `ZUN_ALLOC` buffer and parses the RIFF chunks.
    pub unsafe fn Open(
        &mut self,
        strFileName: &str,
        _pwfx: *mut WAVEFORMATEX,
        dwFlags: u32,
    ) -> HRESULT {
        let wasReadingFromMemory = self.m_bIsReadingFromMemory != 0;
        self.m_dwFlags = dwFlags;
        self.m_bIsReadingFromMemory = FALSE;

        if self.m_dwFlags == WAVEFILE_READ {
            if !wasReadingFromMemory {
                self.free_pwfx();
            }
            self.Close();

            let handle = host::fs_open(strFileName);
            if handle == 0 {
                DebugPrint("error : mmioOpen in CWaveFile::Open()\n");
                return E_FAIL;
            }
            let file_size = host::fs_len(handle);
            if file_size < 12 {
                host::fs_close(handle);
                DebugPrint("error : ReadOpen in CWaveFile::Open()\n");
                return E_FAIL;
            }
            let raw = ZUN_ALLOC(file_size as usize);
            if raw.is_null() {
                host::fs_close(handle);
                return E_OUTOFMEMORY;
            }
            let nread = host::fs_read(handle, raw, file_size);
            host::fs_close(handle);
            if nread < 0 {
                ZUN_FREE(raw);
                return E_FAIL;
            }

            let bytes = core::slice::from_raw_parts(raw, file_size as usize);
            if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
                DebugPrint("error : ReadOpen in CWaveFile::Open()\n");
                ZUN_FREE(raw);
                return E_FAIL;
            }

            self.m_ckRiff.ckid = mmioFOURCC(b'R', b'I', b'F', b'F');
            self.m_ckRiff.fccType = mmioFOURCC(b'W', b'A', b'V', b'E');
            self.m_ckRiff.dwDataOffset = 0;
            self.m_ckRiff.cksize = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);

            let mut fmt: Option<WAVEFORMATEX> = None;
            let mut dataOffset: usize = 0;
            let mut dataSize: usize = 0;
            let mut pos: usize = 12;
            while pos + 8 <= bytes.len() {
                let ckid = &bytes[pos..pos + 4];
                let cksize = u32::from_le_bytes([
                    bytes[pos + 4],
                    bytes[pos + 5],
                    bytes[pos + 6],
                    bytes[pos + 7],
                ]) as usize;
                let body = pos + 8;
                if ckid == b"fmt " {
                    if cksize >= 16 && body + 16 <= bytes.len() {
                        let mut wfx = WAVEFORMATEX::zeroed();
                        wfx.wFormatTag = u16::from_le_bytes([bytes[body], bytes[body + 1]]);
                        wfx.nChannels = u16::from_le_bytes([bytes[body + 2], bytes[body + 3]]);
                        wfx.nSamplesPerSec = u32::from_le_bytes([
                            bytes[body + 4],
                            bytes[body + 5],
                            bytes[body + 6],
                            bytes[body + 7],
                        ]);
                        wfx.nAvgBytesPerSec = u32::from_le_bytes([
                            bytes[body + 8],
                            bytes[body + 9],
                            bytes[body + 10],
                            bytes[body + 11],
                        ]);
                        wfx.nBlockAlign = u16::from_le_bytes([bytes[body + 12], bytes[body + 13]]);
                        wfx.wBitsPerSample = u16::from_le_bytes([bytes[body + 14], bytes[body + 15]]);
                        wfx.cbSize = if cksize >= 18 && body + 18 <= bytes.len() {
                            u16::from_le_bytes([bytes[body + 16], bytes[body + 17]])
                        } else {
                            0
                        };
                        fmt = Some(wfx);
                    }
                } else if ckid == b"data" {
                    dataOffset = body;
                    let avail = bytes.len().saturating_sub(body);
                    dataSize = cksize.min(avail);
                    break;
                }
                let advance = 8usize.saturating_add(cksize).saturating_add(cksize & 1);
                if advance == 0 {
                    break;
                }
                pos = pos.saturating_add(advance);
            }

            let wfx = match fmt {
                Some(w) => w,
                None => {
                    DebugPrint("error : ReadMMIO in CWaveFile::Open()\n");
                    ZUN_FREE(raw);
                    return E_FAIL;
                }
            };
            if dataOffset == 0 && dataSize == 0 {
                DebugPrint("error : ReadMMIO in CWaveFile::Open()\n");
                ZUN_FREE(raw);
                return E_FAIL;
            }

            self.m_pwfx = Box::into_raw(Box::new(wfx));
            self.m_pbData = raw;
            self.m_ulDataSize = file_size;
            self.m_ownsData = TRUE;
            self.m_hmmio = 1; // web sentinel: external file was loaded
            self.m_ck.ckid = mmioFOURCC(b'd', b'a', b't', b'a');
            self.m_ck.cksize = dataSize as u32;
            self.m_ck.dwDataOffset = dataOffset as u32;
            self.m_dataSize = dataSize as u32;

            let hr = self.ResetFile(false);
            if FAILED(hr) {
                DebugPrint("error : ResetFile in CWaveFile::Open()\n");
                return E_FAIL;
            }
            self.m_dwSize = self.m_ck.cksize;
        }
        S_OK
    }

    pub unsafe fn OpenFromMemory(
        &mut self,
        pbData: *mut u8,
        ulDataSize: u32,
        pwfx: *mut WAVEFORMATEX,
        dwFlags: u32,
    ) -> HRESULT {
        if self.m_ownsData != 0 {
            self.Close();
        }
        self.m_pwfx = pwfx;
        self.m_ulDataSize = ulDataSize;
        self.m_pbData = pbData;
        self.m_pbDataCur = pbData;
        self.m_bIsReadingFromMemory = TRUE;
        self.m_dwFlags = dwFlags;
        self.m_dataSize = ulDataSize;
        self.m_ck = MMCKINFO::zeroed();
        self.m_ck.ckid = mmioFOURCC(b'd', b'a', b't', b'a');
        self.m_ck.cksize = ulDataSize;
        self.m_ck.dwDataOffset = 0;
        self.m_dwSize = ulDataSize;

        if dwFlags != WAVEFILE_READ {
            return E_NOTIMPL;
        }
        S_OK
    }

    /// `CWaveFile::ReadMMIO`: chunk parsing is done inside `Open`; this stub is
    /// kept because the original exposes the protected method.
    pub unsafe fn ReadMMIO(&mut self) -> HRESULT {
        if self.m_pwfx.is_null() {
            E_FAIL
        } else {
            S_OK
        }
    }

    pub fn GetSize(&self) -> u32 {
        self.m_dwSize
    }

    /// `CWaveFile::ResetFile`: rewinds to the start of the data chunk, applying
    /// the ZUN loop points (byte offsets) exactly like the original mmio code.
    pub unsafe fn ResetFile(&mut self, loopPlayback: bool) -> HRESULT {
        if self.m_pbData.is_null() {
            DebugPrint("error : m_hmmio\t== NULL in CWaveFile::ResetFile\n");
            return CO_E_NOTINITIALIZED;
        }
        if self.m_dwFlags != WAVEFILE_READ {
            return S_OK;
        }
        let mut size = self.m_dataSize;
        if self.m_loopEndPoint > 0 && (self.m_loopEndPoint as u32) < size {
            size = self.m_loopEndPoint as u32;
        }
        let mut offset = self.m_ck.dwDataOffset;
        if loopPlayback && self.m_loopStartPoint > 0 && (self.m_loopStartPoint as u32) < size {
            offset += self.m_loopStartPoint as u32;
            size -= self.m_loopStartPoint as u32;
        }
        self.m_pbDataCur = self.m_pbData.add(offset as usize);
        self.m_ck.cksize = size;
        S_OK
    }

    pub unsafe fn Read(
        &mut self,
        pBuffer: *mut u8,
        dwSizeToRead: u32,
        pdwSizeRead: *mut u32,
    ) -> HRESULT {
        if self.m_pbDataCur.is_null() {
            return CO_E_NOTINITIALIZED;
        }
        if pBuffer.is_null() || pdwSizeRead.is_null() {
            return E_INVALIDARG;
        }
        *pdwSizeRead = 0;
        let cbDataIn = dwSizeToRead.min(self.m_ck.cksize);
        if cbDataIn > 0 {
            core::ptr::copy_nonoverlapping(self.m_pbDataCur, pBuffer, cbDataIn as usize);
            self.m_pbDataCur = self.m_pbDataCur.add(cbDataIn as usize);
            self.m_ck.cksize -= cbDataIn;
        }
        *pdwSizeRead = cbDataIn;
        S_OK
    }

    pub unsafe fn Close(&mut self) -> HRESULT {
        if self.m_ownsData != 0 {
            if !self.m_pbData.is_null() {
                ZUN_FREE(self.m_pbData);
            }
            self.m_pbData = core::ptr::null_mut();
            self.m_pbDataCur = core::ptr::null_mut();
            self.m_ownsData = FALSE;
        }
        self.m_hmmio = 0;
        S_OK
    }

    pub fn GetFormat(&self) -> *mut WAVEFORMATEX {
        self.m_pwfx
    }
}

impl Default for CWaveFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CWaveFile {
    fn drop(&mut self) {
        unsafe {
            self.Close();
            if self.m_bIsReadingFromMemory == 0 {
                self.free_pwfx();
            }
        }
    }
}
