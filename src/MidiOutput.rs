//! Port of `MidiOutput.hpp` + `MidiOutput.cpp` with `MidiSub.hpp` merged in.
//!
//! The original parses Standard MIDI Files and feeds short/long MIDI messages
//! to the WinMM MIDI mapper. On the web host playback is delegated to
//! `host::music_play` / `host::music_stop` / `host::music_fade` (see
//! `web/js/audio.js`); the SMF parser, track state machine, loop markers and
//! fade bookkeeping are ported in full and remain available for fidelity.

#![allow(non_snake_case, non_upper_case_globals, dead_code, unused_variables)]

use core::ffi::c_void;
use core::mem::size_of;
use crate::Global::{g_GameErrorContext, ZUN_ALLOC, ZUN_FREE};
use crate::Supervisor::{g_Supervisor, MIDI};
use crate::ZunResult::{ZunResult, ZUN_ERROR, ZUN_SUCCESS};
use crate::decomp::{BOOL, FAILED, FALSE, HRESULT, S_OK, TRUE};
use crate::host;
use crate::i18n::*;

// ---------------------------------------------------------------------------
// MidiSub.hpp
// ---------------------------------------------------------------------------

/// SMF Header (Standard MIDI File)
#[repr(C)]
#[derive(Copy, Clone)]
pub struct MidiHeader {
    pub magic: u32,
    pub size: u32,
}

/// SMF Info
#[repr(C)]
#[derive(Copy, Clone)]
pub struct MidiInfo {
    pub format: u16,
    pub numTracks: u16,
    pub divisions: u16,
}

/// SMF Track Header
#[repr(C)]
#[derive(Copy, Clone)]
pub struct MidiTrackHeader {
    pub magic: u32,
    pub length: u32,
}

pub const MIDI_OPCODE_CHANNEL_1: u8 = 0x01;
pub const MIDI_OPCODE_CHANNEL_2: u8 = 0x02;
pub const MIDI_OPCODE_CHANNEL_3: u8 = 0x03;
pub const MIDI_OPCODE_CHANNEL_4: u8 = 0x04;
pub const MIDI_OPCODE_CHANNEL_5: u8 = 0x05;
pub const MIDI_OPCODE_CHANNEL_6: u8 = 0x06;
pub const MIDI_OPCODE_CHANNEL_7: u8 = 0x07;
pub const MIDI_OPCODE_CHANNEL_8: u8 = 0x08;
pub const MIDI_OPCODE_CHANNEL_9: u8 = 0x09;
pub const MIDI_OPCODE_CHANNEL_A: u8 = 0x0A;
pub const MIDI_OPCODE_CHANNEL_B: u8 = 0x0B;
pub const MIDI_OPCODE_CHANNEL_C: u8 = 0x0C;
pub const MIDI_OPCODE_CHANNEL_D: u8 = 0x0D;
pub const MIDI_OPCODE_CHANNEL_E: u8 = 0x0E;
pub const MIDI_OPCODE_CHANNEL_F: u8 = 0x0F;
pub const MIDI_OPCODE_NOTE_OFF: u8 = 0x80;
pub const MIDI_OPCODE_NOTE_ON: u8 = 0x90;
pub const MIDI_OPCODE_POLYPHONIC_AFTERTOUCH: u8 = 0xA0;
pub const MIDI_OPCODE_CONTROL_CHANGE: u8 = 0xB0;
pub const MIDI_OPCODE_PROGRAM_CHANGE: u8 = 0xC0;
pub const MIDI_OPCODE_CHANNEL_AFTERTOUCH: u8 = 0xD0;
pub const MIDI_OPCODE_PITCH_BEND_CHANGE: u8 = 0xE0;
pub const MIDI_OPCODE_SYSTEM_EXCLUSIVE: u8 = 0xF0;
pub const MIDI_OPCODE_MIDI_TIME_CODE_QTR_FRAME: u8 = 0xF1;
pub const MIDI_OPCODE_SONG_POSITION_POINTER: u8 = 0xF2;
pub const MIDI_OPCODE_SONG_SELECT: u8 = 0xF3;
pub const MIDI_OPCODE_RESERVED_F4: u8 = 0xF4;
pub const MIDI_OPCODE_RESERVED_F5: u8 = 0xF5;
pub const MIDI_OPCODE_TUNE_REQUEST: u8 = 0xF6;
pub const MIDI_OPCODE_END_OF_SYSEX: u8 = 0xF7;
pub const MIDI_OPCODE_TIMING_CLOCK: u8 = 0xF8;
pub const MIDI_OPCODE_RESERVED_F9: u8 = 0xF9;
pub const MIDI_OPCODE_START: u8 = 0xFA;
pub const MIDI_OPCODE_CONTINUE: u8 = 0xFB;
pub const MIDI_OPCODE_STOP: u8 = 0xFC;
pub const MIDI_OPCODE_RESERVED_FD: u8 = 0xFD;
pub const MIDI_OPCODE_ACTIVE_SENSING: u8 = 0xFE;
pub const MIDI_OPCODE_SYSTEM_RESET: u8 = 0xFF;

pub const MIDI_META_EVENT_END_OF_TRACK: u8 = 0x2f;
pub const MIDI_META_EVENT_TEMPO_CHANGE: u8 = 0x51;

pub const MIDI_CC_BANK_SELECT_MSB: u8 = 0;
pub const MIDI_CC_BREATH_CONTROL: u8 = 2;
pub const MIDI_CC_FOOT_PEDAL: u8 = 4;
pub const MIDI_CC_VOLUME: u8 = 7;
pub const MIDI_CC_PAN: u8 = 10;
pub const MIDI_CC_REVERB_DEPTH: u8 = 91;
pub const MIDI_CC_CHORUS_DEPTH: u8 = 93;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct MidiTrack {
    pub isPlaying: BOOL,
    pub time: i32,
    pub length: u32,
    pub opcode: u8,
    pub data: *mut u8,
    pub readCursor: *mut u8,
    pub loopPointCursor: *mut u8,
    pub loopPointTime: i32,
}

impl MidiTrack {
    pub const fn zeroed() -> MidiTrack {
        MidiTrack {
            isPlaying: FALSE,
            time: 0,
            length: 0,
            opcode: 0,
            data: core::ptr::null_mut(),
            readCursor: core::ptr::null_mut(),
            loopPointCursor: core::ptr::null_mut(),
            loopPointTime: 0,
        }
    }
}

pub const MAX_MIDI_FILES: usize = 32;
pub const MIDI_CHANNEL_COUNT: usize = 16;
const CHAR_BIT: i32 = 8;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct MidiChannel {
    pub keysPressed: [u8; 128 / 8],
    pub program: u8,
    pub bankMSB: u8,
    pub pan: u8,
    pub reverbDepth: u8,
    pub chorusDepth: u8,
    pub rawVolume: u8,
    pub mixedVolume: u8,
}

impl MidiChannel {
    pub const fn new() -> MidiChannel {
        MidiChannel {
            keysPressed: [0u8; 16],
            program: 0,
            bankMSB: 0,
            pan: 0,
            reverbDepth: 0,
            chorusDepth: 0,
            rawVolume: 0,
            mixedVolume: 0,
        }
    }
}

/// Minimal Win32 `MIDIHDR` (used for SysEx long messages).
#[repr(C)]
pub struct MIDIHDR {
    pub lpData: *mut u8,
    pub dwBufferLength: u32,
    pub dwBytesRecorded: u32,
    pub dwUser: usize,
    pub dwFlags: u32,
    pub dwLoops: u32,
    pub lpNext: *mut MIDIHDR,
    pub reserved: usize,
}

pub type HMIDIOUT = u32;
pub const MIDI_MAPPER: u32 = 0xFFFFFFFF;
pub const MMSYSERR_NOERROR: u32 = 0;

/// Win32 `TIMECAPS`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct TIMECAPS {
    pub wPeriodMin: u32,
    pub wPeriodMax: u32,
}

// ---------------------------------------------------------------------------
// MidiTimer
// ---------------------------------------------------------------------------

pub struct MidiTimer {
    pub timerId: u32,
    pub timeCaps: TIMECAPS,
}

impl MidiTimer {
    pub fn new() -> MidiTimer {
        MidiTimer {
            timerId: 0,
            timeCaps: TIMECAPS {
                wPeriodMin: 1,
                wPeriodMax: 1_000_000,
            },
        }
    }

    pub fn OnTimerElapsed(&mut self) {}

    pub unsafe fn StopTimer(&mut self) -> i32 {
        if self.timerId != 0 {
            // TODO: WinMM timeKillEvent; the web host drives music playback
            // itself and does not call OnTimerElapsed periodically.
            self.timerId = 0;
        }
        self.timerId = 0;
        1
    }

    pub unsafe fn StartTimer(
        &mut self,
        delay: u32,
        _cb: Option<unsafe extern "system" fn(u32, u32, usize, usize, usize)>,
        _data: usize,
    ) -> u32 {
        self.StopTimer();
        // TODO: WinMM timeSetEvent / periodic MidiTimer_DefaultTimerCallback.
        // On the web, host::music_play() plays the MIDI file (or the host
        // synthesizer) and fade is delegated to host::music_fade().
        let _ = delay;
        self.timerId = 1;
        self.timerId
    }
}

impl Drop for MidiTimer {
    fn drop(&mut self) {
        unsafe {
            self.StopTimer();
        }
    }
}

pub unsafe extern "system" fn MidiTimer_DefaultTimerCallback(
    _uTimerID: u32,
    _uMsg: u32,
    dwUser: usize,
    _dw1: usize,
    _dw2: usize,
) {
    let timer = dwUser as *mut MidiTimer;
    if !timer.is_null() {
        (*timer).OnTimerElapsed();
    }
}

// ---------------------------------------------------------------------------
// MidiDevice
// ---------------------------------------------------------------------------

pub struct MidiDevice {
    pub handle: HMIDIOUT,
    pub deviceId: u32,
}

impl MidiDevice {
    pub fn new() -> MidiDevice {
        MidiDevice {
            handle: 0,
            deviceId: 0,
        }
    }

    pub unsafe fn OpenDevice(&mut self, uDeviceId: u32) -> BOOL {
        if self.handle != 0 {
            if self.deviceId != uDeviceId {
                self.Close();
            } else {
                return FALSE;
            }
        }
        self.deviceId = uDeviceId;
        // TODO: WinMM midiOutOpen. The host plays MIDI through music_play();
        // the device handle is only a non-zero "opened" marker.
        self.handle = 1;
        // NOTE: the original returns `midiOutOpen(...) != MMSYSERR_NOERROR`,
        // i.e. FALSE on success. Kept verbatim.
        FALSE
    }

    pub unsafe fn Close(&mut self) -> ZunResult {
        if self.handle == 0 {
            return ZUN_ERROR;
        }
        // TODO: midiOutReset / midiOutClose; host::music_stop covers playback.
        self.handle = 0;
        ZUN_SUCCESS
    }

    pub unsafe fn SendLongMsg(&mut self, _pmh: *mut MIDIHDR) -> BOOL {
        if self.handle == 0 {
            return FALSE;
        }
        // TODO: midiOutPrepareHeader / midiOutLongMsg (SysEx). The host API
        // has no SysEx output; playback is fully delegated to music_play().
        FALSE
    }

    pub unsafe fn SendShortMsg(&mut self, _msg: u32) -> BOOL {
        if self.handle == 0 {
            return FALSE;
        }
        // TODO: midiOutShortMsg. The host API has no per-note MIDI output.
        FALSE
    }

    pub unsafe fn SendShortMsgBytes(
        &mut self,
        midiStatus: u8,
        firstByte: u8,
        secondByte: u8,
    ) -> BOOL {
        if self.handle == 0 {
            return FALSE;
        }
        let msg = (midiStatus as u32)
            | ((firstByte as u32) << 8)
            | ((secondByte as u32) << 16);
        self.SendShortMsg(msg)
    }

    pub unsafe fn GetDeviceName(&mut self, _uDeviceId: u32, name: *mut u8) {
        // TODO: midiOutGetDevCaps. Provide a stable placeholder name.
        if !name.is_null() {
            let s = b"Host MIDI\0";
            core::ptr::copy_nonoverlapping(s.as_ptr(), name, s.len());
        }
    }
}

impl Drop for MidiDevice {
    fn drop(&mut self) {
        unsafe {
            self.Close();
        }
    }
}

// ---------------------------------------------------------------------------
// Endian / delta-time helpers (MidiOutput.cpp)
// ---------------------------------------------------------------------------

pub fn ConvWord(data: u16) -> u16 {
    data.swap_bytes()
}

pub fn ConvDWord(data: u32) -> u32 {
    data.swap_bytes()
}

pub unsafe fn GetDeltaTime(data: *mut *mut u8) -> u32 {
    let mut temp: u8;
    let mut count: u32 = 0;
    loop {
        temp = **data;
        *data = (*data).add(1);
        count = (count << 7).wrapping_add((temp & 0x7f) as u32);
        if (temp & 0x80) == 0 {
            break;
        }
    }
    count
}

#[inline]
fn tempo_to_ms(msSince: u64, divisions: i32, tempo: i32) -> u64 {
    if tempo <= 0 || divisions <= 0 {
        return 0;
    }
    msSince
        .wrapping_mul(divisions as u64)
        .wrapping_mul(1000)
        / (tempo as u64)
}

/// Reads a file through the host filesystem into a `ZUN_ALLOC` buffer.
/// `.mid` files are not external on the web: the original game stores them in
/// `KOUMAKYO_MD.dat`, so fall back to the PBG3 archives when the host FS has no
/// such file (the host then plays the same-named WAV track).
unsafe fn ReadHostFileZun(path: &str) -> *mut u8 {
    let handle = host::fs_open(path);
    if handle == 0 {
        return crate::Global::FileSystem::OpenPath(path, FALSE);
    }
    let len = host::fs_len(handle);
    let data = ZUN_ALLOC(len as usize);
    if !data.is_null() && len > 0 {
        let n = host::fs_read(handle, data, len);
        if n < 0 {
            host::fs_close(handle);
            ZUN_FREE(data);
            return core::ptr::null_mut();
        }
    }
    host::fs_close(handle);
    data
}

// ---------------------------------------------------------------------------
// MidiOutput
// ---------------------------------------------------------------------------

pub struct MidiOutput {
    pub midiHeaders: [*mut MIDIHDR; MAX_MIDI_FILES],
    pub midiHeadersCursor: i32,
    pub midiFileData: [*mut u8; MAX_MIDI_FILES],
    pub numTracks: i32,
    pub format: u32,
    pub divisions: i32,
    pub tempo: i32,
    pub msSinceLastTempoEvent: u64,
    pub msOfLastTempoEvent: u64,
    pub tracks: *mut MidiTrack,
    pub midiOutDev: MidiDevice,
    pub channels: [MidiChannel; MIDI_CHANNEL_COUNT],
    pub transpose: i8,
    pub volumeMultiplier: f32,
    pub prevFadeOutVolume: u32,
    pub unk2d0: u32,
    pub isVolumeLocked: BOOL,
    pub unk2d8: u32,
    pub unk2dc: u32,
    pub isFadingOut: BOOL,
    pub fadeOutDuration: i32,
    pub fadeOutTimer: i32,
    pub loopTempo: i32,
    pub loopMsSinceLastTempoEvent: u64,
    pub loopMsOfLastTempoEvent: u64,

    // Web additions.
    pub timer: MidiTimer,
    pub midiFilePaths: [Option<String>; MAX_MIDI_FILES],
    pub currentMidiPath: Option<String>,
    pub hostVoice: u32,
}

impl MidiOutput {
    pub fn new() -> MidiOutput {
        MidiOutput {
            midiHeaders: core::array::from_fn(|_| core::ptr::null_mut()),
            midiHeadersCursor: 0,
            midiFileData: core::array::from_fn(|_| core::ptr::null_mut()),
            numTracks: 0,
            format: 0,
            divisions: 0,
            tempo: 0,
            msSinceLastTempoEvent: 0,
            msOfLastTempoEvent: 0,
            tracks: core::ptr::null_mut(),
            midiOutDev: MidiDevice::new(),
            channels: core::array::from_fn(|_| MidiChannel::new()),
            transpose: 0,
            volumeMultiplier: 0.0,
            prevFadeOutVolume: 0,
            unk2d0: 0,
            isVolumeLocked: FALSE,
            unk2d8: 0,
            unk2dc: 0,
            isFadingOut: FALSE,
            fadeOutDuration: 0,
            fadeOutTimer: 0,
            loopTempo: 0,
            loopMsSinceLastTempoEvent: 0,
            loopMsOfLastTempoEvent: 0,
            timer: MidiTimer::new(),
            midiFilePaths: core::array::from_fn(|_| None),
            currentMidiPath: None,
            hostVoice: 0,
        }
    }

    pub unsafe fn StartTimer(
        &mut self,
        delay: u32,
        cb: Option<unsafe extern "system" fn(u32, u32, usize, usize, usize)>,
        data: usize,
    ) -> u32 {
        self.timer.StartTimer(delay, cb, data)
    }

    pub unsafe fn StopTimer(&mut self) -> i32 {
        self.timer.StopTimer()
    }

    pub unsafe fn ReadFileData(&mut self, idx: u32, path: &str) -> ZunResult {
        if g_Supervisor.cfg.musicMode != MIDI {
            return ZUN_SUCCESS;
        }
        self.StopPlayback();
        self.ReleaseFileData(idx);

        if (idx as usize) >= MAX_MIDI_FILES {
            return ZUN_ERROR;
        }
        let data = ReadHostFileZun(path);
        self.midiFileData[idx as usize] = data;
        if data.is_null() {
            g_GameErrorContext.Log(&crate::th_fmt!(TH_ERR_MIDI_FAILED_TO_READ_FILE, path));
            return ZUN_ERROR;
        }
        self.midiFilePaths[idx as usize] = Some(path.to_string());
        ZUN_SUCCESS
    }

    pub unsafe fn ReleaseFileData(&mut self, idx: u32) {
        if (idx as usize) < MAX_MIDI_FILES {
            ZUN_FREE(self.midiFileData[idx as usize]);
            self.midiFileData[idx as usize] = core::ptr::null_mut();
        }
    }

    pub unsafe fn ClearTracks(&mut self) {
        if !self.tracks.is_null() {
            for i in 0..self.numTracks {
                ZUN_FREE((*self.tracks.offset(i as isize)).data);
                (*self.tracks.offset(i as isize)).data = core::ptr::null_mut();
            }
            ZUN_FREE(self.tracks as *mut u8);
        }
        self.tracks = core::ptr::null_mut();
        self.numTracks = 0;
    }

    pub unsafe fn ParseFile(&mut self, fileIdx: i32) -> ZunResult {
        self.ClearTracks();

        let fileData = if fileIdx >= 0 && (fileIdx as usize) < MAX_MIDI_FILES {
            self.midiFileData[fileIdx as usize]
        } else {
            core::ptr::null_mut()
        };
        let mut currentCursor = fileData;
        if currentCursor.is_null() {
            crate::DebugPrint::DebugPrint(TH_ERR_MIDI_NOT_LOADED);
            return ZUN_ERROR;
        }

        if fileIdx >= 0 && (fileIdx as usize) < MAX_MIDI_FILES {
            self.currentMidiPath = self.midiFilePaths[fileIdx as usize].clone();
        } else {
            self.currentMidiPath = None;
        }

        // Read midi header chunk.
        let header = core::ptr::read_unaligned(currentCursor as *const MidiHeader);
        currentCursor = currentCursor.add(size_of::<MidiHeader>());
        let hdrLength = ConvDWord(header.size);

        let info = core::ptr::read_unaligned(currentCursor as *const MidiInfo);
        currentCursor = currentCursor.add(hdrLength as usize);

        self.format = ConvWord(info.format) as u32;
        self.divisions = ConvWord(info.divisions) as i32;
        self.numTracks = ConvWord(info.numTracks) as i32;

        let tracksSize = size_of::<MidiTrack>() * self.numTracks as usize;
        let tracks = ZUN_ALLOC(tracksSize) as *mut MidiTrack;
        if tracks.is_null() {
            self.numTracks = 0;
            return ZUN_ERROR;
        }
        core::ptr::write_bytes(tracks, 0, self.numTracks as usize);
        self.tracks = tracks;

        for i in 0..self.numTracks {
            let currentTrack = core::ptr::read_unaligned(currentCursor as *const MidiTrackHeader);
            currentCursor = currentCursor.add(size_of::<MidiTrackHeader>());
            let trackLength = ConvDWord(currentTrack.length);
            let t = self.tracks.offset(i as isize);
            (*t).length = trackLength;
            (*t).data = ZUN_ALLOC(trackLength as usize);
            (*t).isPlaying = TRUE;
            if !(*t).data.is_null() && trackLength > 0 {
                core::ptr::copy_nonoverlapping(currentCursor, (*t).data, trackLength as usize);
            }
            currentCursor = currentCursor.add(trackLength as usize);
        }
        self.tempo = 1000000;
        ZUN_SUCCESS
    }

    pub unsafe fn LoadFile(&mut self, midiPath: &str) -> ZunResult {
        if self.ReadFileData((MAX_MIDI_FILES - 1) as u32, midiPath) != ZUN_SUCCESS {
            return ZUN_ERROR;
        }
        self.ParseFile((MAX_MIDI_FILES - 1) as i32);
        self.ReleaseFileData((MAX_MIDI_FILES - 1) as u32);
        ZUN_SUCCESS
    }

    pub unsafe fn PlayTracks(&mut self) {
        self.volumeMultiplier = 1.0;
        self.unk2dc = 0;
        self.isFadingOut = FALSE;
        self.msSinceLastTempoEvent = 0;
        self.msOfLastTempoEvent = 0;

        let mut track = self.tracks;
        for _i in 0..self.numTracks {
            if track.is_null() {
                break;
            }
            (*track).readCursor = (*track).data;
            (*track).loopPointCursor = (*track).readCursor;
            (*track).isPlaying = TRUE;
            (*track).time = GetDeltaTime(&mut (*track).readCursor) as i32;
            track = track.add(1);
        }
    }

    pub unsafe fn Play(&mut self) -> ZunResult {
        if self.tracks.is_null() {
            return ZUN_ERROR;
        }
        self.PlayTracks();
        self.midiOutDev.OpenDevice(MIDI_MAPPER);
        self.StartTimer(1, None, 0);

        // Web: hand the file to the host audio backend. The host plays/loops
        // the SMF (or renders it to WAV) and reports a voice handle.
        if let Some(path) = self.currentMidiPath.clone() {
            self.hostVoice = host::music_play(&path);
        }
        ZUN_SUCCESS
    }

    pub unsafe fn StopPlayback(&mut self) -> ZunResult {
        if self.tracks.is_null() {
            return ZUN_ERROR;
        } else {
            for _i in 0..MAX_MIDI_FILES {
                let cursor = self.midiHeadersCursor as usize;
                if cursor < MAX_MIDI_FILES && !self.midiHeaders[cursor].is_null() {
                    let h = self.midiHeaders[cursor];
                    self.UnprepareHeader(h);
                }
            }
            self.StopTimer();
            self.midiOutDev.Close();
            host::music_stop(0.0);
            self.hostVoice = 0;
            ZUN_SUCCESS
        }
    }

    pub unsafe fn UnprepareHeader(&mut self, pmh: *mut MIDIHDR) -> ZunResult {
        if pmh.is_null() {
            crate::DebugPrint::DebugPrint("error :\n");
            return ZUN_ERROR;
        }
        if self.midiOutDev.handle == 0 {
            crate::DebugPrint::DebugPrint("error :\n");
        }
        let mut found = false;
        for i in 0..MAX_MIDI_FILES {
            if self.midiHeaders[i] == pmh {
                self.midiHeaders[i] = core::ptr::null_mut();
                found = true;
                break;
            }
        }
        if !found {
            return ZUN_ERROR;
        }
        // TODO: midiOutUnprepareHeader; host owns the actual playback buffers.
        ZUN_FREE((*pmh).lpData);
        ZUN_FREE(pmh as *mut u8);
        ZUN_SUCCESS
    }

    pub unsafe fn SetFadeOut(&mut self, fadeOutMs: f32) {
        self.volumeMultiplier = 0.0;
        self.fadeOutDuration = fadeOutMs as i32;
        self.fadeOutTimer = 0;
        self.unk2dc = 0;
        self.isFadingOut = TRUE;

        // Web: host fades the active music stream in real time (seconds).
        // (The original C++ returned u32 = 0; the existing Rust API contract
        // declares `()`, which callers rely on.)
        host::music_fade(fadeOutMs / 1000.0);
    }

    pub unsafe fn OnTimerElapsed(&mut self) {
        let mut tracksPlaying: BOOL = FALSE;
        let mut now: u64 = self.msOfLastTempoEvent
            + tempo_to_ms(self.msSinceLastTempoEvent, self.divisions, self.tempo);
        if self.isFadingOut != 0 {
            if self.fadeOutTimer < self.fadeOutDuration {
                if self.fadeOutDuration > 0 {
                    self.volumeMultiplier =
                        1.0 - (self.fadeOutTimer as f32) / (self.fadeOutDuration as f32);
                }
                if (self.volumeMultiplier * 128.0) as u32 != self.prevFadeOutVolume {
                    self.SetVolume(0);
                }
                self.prevFadeOutVolume = (self.volumeMultiplier * 128.0) as u32;
                self.fadeOutTimer += 1;
            } else {
                self.volumeMultiplier = 0.0;
                return;
            }
        }
        for i in 0..self.numTracks {
            let t = self.tracks.offset(i as isize);
            if (*t).isPlaying != 0 {
                tracksPlaying = TRUE;
                while (*t).isPlaying != 0 && ((*t).time as i64) <= (now as i64) {
                    self.ProcessMsg(t);
                    now = self.msOfLastTempoEvent
                        + tempo_to_ms(self.msSinceLastTempoEvent, self.divisions, self.tempo);
                }
            }
        }
        self.msSinceLastTempoEvent = self.msSinceLastTempoEvent.wrapping_add(1);
        if tracksPlaying == 0 {
            self.PlayTracks();
        }
    }

    pub unsafe fn ProcessMsg(&mut self, track: *mut MidiTrack) {
        let mut arg1: u8 = 0;
        let mut arg2: u8 = 0;

        let mut opcode = *(*track).readCursor;
        if opcode < MIDI_OPCODE_NOTE_OFF {
            opcode = (*track).opcode;
        } else {
            (*track).readCursor = (*track).readCursor.add(1);
        }
        // we AND the opcode to filter out the channel
        let opcodeHigh = opcode & 0xf0;
        let opcodeLow = opcode & 0x0f;
        match opcodeHigh {
            MIDI_OPCODE_SYSTEM_EXCLUSIVE => {
                if opcode == MIDI_OPCODE_SYSTEM_EXCLUSIVE {
                    let cursorIdx = self.midiHeadersCursor as usize;
                    if cursorIdx < MAX_MIDI_FILES && !self.midiHeaders[cursorIdx].is_null() {
                        let old = self.midiHeaders[cursorIdx];
                        self.UnprepareHeader(old);
                    }
                    let midiHdr = ZUN_ALLOC(size_of::<MIDIHDR>()) as *mut MIDIHDR;
                    if midiHdr.is_null() {
                        return;
                    }
                    core::ptr::write_bytes(midiHdr, 0, 1);
                    if cursorIdx < MAX_MIDI_FILES {
                        self.midiHeaders[cursorIdx] = midiHdr;
                    }
                    let length = GetDeltaTime(&mut (*track).readCursor) as i32;
                    (*midiHdr).lpData = ZUN_ALLOC((length + 1) as usize);
                    if !(*midiHdr).lpData.is_null() {
                        *(*midiHdr).lpData = 0xf0;
                    }
                    (*midiHdr).dwFlags = 0;
                    (*midiHdr).dwBufferLength = (length + 1) as u32;
                    for i in 0..length {
                        if !(*midiHdr).lpData.is_null() {
                            *(*midiHdr).lpData.offset((i + 1) as isize) = *(*track).readCursor;
                        }
                        (*track).readCursor = (*track).readCursor.add(1);
                    }
                    if self.midiOutDev.SendLongMsg(midiHdr) != 0 {
                        ZUN_FREE((*midiHdr).lpData);
                        ZUN_FREE(midiHdr as *mut u8);
                        if cursorIdx < MAX_MIDI_FILES {
                            self.midiHeaders[cursorIdx] = core::ptr::null_mut();
                        }
                    }
                    self.midiHeadersCursor += 1;
                    self.midiHeadersCursor %= MAX_MIDI_FILES as i32;
                } else if opcode == MIDI_OPCODE_SYSTEM_RESET {
                    // Meta-event: in an SMF file 0xFF introduces meta events.
                    let code = *(*track).readCursor;
                    (*track).readCursor = (*track).readCursor.add(1);
                    let length = GetDeltaTime(&mut (*track).readCursor) as i32;

                    if code == MIDI_META_EVENT_END_OF_TRACK {
                        (*track).isPlaying = FALSE;
                        return;
                    }

                    if code == MIDI_META_EVENT_TEMPO_CHANGE {
                        self.msOfLastTempoEvent += tempo_to_ms(
                            self.msSinceLastTempoEvent,
                            self.divisions,
                            self.tempo,
                        );
                        self.msSinceLastTempoEvent = 0;
                        self.tempo = 0;
                        for _i in 0..length {
                            let b = *(*track).readCursor as i32;
                            (*track).readCursor = (*track).readCursor.add(1);
                            self.tempo = self
                                .tempo
                                .wrapping_add(self.tempo.wrapping_shl(CHAR_BIT as u32).wrapping_add(b));
                        }
                        let _bpm = if self.tempo != 0 { 60000000 / self.tempo } else { 0 };
                    } else {
                        (*track).readCursor = (*track).readCursor.add(length as usize);
                    }
                }
            }
            MIDI_OPCODE_NOTE_OFF
            | MIDI_OPCODE_NOTE_ON
            | MIDI_OPCODE_POLYPHONIC_AFTERTOUCH
            | MIDI_OPCODE_CONTROL_CHANGE
            | MIDI_OPCODE_PITCH_BEND_CHANGE => {
                arg1 = *(*track).readCursor;
                (*track).readCursor = (*track).readCursor.add(1);
                arg2 = *(*track).readCursor;
                (*track).readCursor = (*track).readCursor.add(1);
            }
            MIDI_OPCODE_PROGRAM_CHANGE | MIDI_OPCODE_CHANNEL_AFTERTOUCH => {
                arg1 = *(*track).readCursor;
                (*track).readCursor = (*track).readCursor.add(1);
                arg2 = 0;
            }
            _ => {}
        }

        match opcodeHigh {
            MIDI_OPCODE_NOTE_ON => {
                if arg2 != 0 {
                    arg1 = arg1.wrapping_add(self.transpose as u8);
                    self.channels[opcodeLow as usize].keysPressed[(arg1 >> 3) as usize] |=
                        1u8 << (arg1 & 7);
                } else {
                    arg1 = arg1.wrapping_add(self.transpose as u8);
                    self.channels[opcodeLow as usize].keysPressed[(arg1 >> 3) as usize] &=
                        !(1u8 << (arg1 & 7));
                }
            }
            MIDI_OPCODE_NOTE_OFF => {
                arg1 = arg1.wrapping_add(self.transpose as u8);
                self.channels[opcodeLow as usize].keysPressed[(arg1 >> 3) as usize] &=
                    !(1u8 << (arg1 & 7));
            }
            MIDI_OPCODE_PROGRAM_CHANGE => {
                self.channels[opcodeLow as usize].program = arg1;
            }
            MIDI_OPCODE_CONTROL_CHANGE => {
                let ch = opcodeLow as usize;
                match arg1 {
                    MIDI_CC_BANK_SELECT_MSB => {
                        self.channels[ch].bankMSB = arg2;
                    }
                    MIDI_CC_VOLUME => {
                        self.channels[ch].rawVolume = arg2;
                        let mut volume = (arg2 as f32 * self.volumeMultiplier) as i32;
                        if volume < 0 {
                            volume = 0;
                        } else if volume > 127 {
                            volume = 127;
                        }
                        arg2 = volume as u8;
                        self.channels[ch].mixedVolume = arg2;
                    }
                    MIDI_CC_REVERB_DEPTH => {
                        self.channels[ch].reverbDepth = arg2;
                    }
                    MIDI_CC_CHORUS_DEPTH => {
                        self.channels[ch].chorusDepth = arg2;
                    }
                    MIDI_CC_PAN => {
                        self.channels[ch].pan = arg2;
                    }
                    MIDI_CC_BREATH_CONTROL => {
                        // Used by ZUN as the loop start marker.
                        let mut t = self.tracks;
                        for _i in 0..self.numTracks {
                            if t.is_null() {
                                break;
                            }
                            (*t).loopPointCursor = (*t).readCursor;
                            (*t).loopPointTime = (*t).time;
                            t = t.add(1);
                        }
                        self.loopTempo = self.tempo;
                        self.loopMsSinceLastTempoEvent = self.msSinceLastTempoEvent;
                        self.loopMsOfLastTempoEvent = self.msOfLastTempoEvent;
                    }
                    MIDI_CC_FOOT_PEDAL => {
                        // Used by ZUN as the loop end marker.
                        let mut t = self.tracks;
                        for _i in 0..self.numTracks {
                            if t.is_null() {
                                break;
                            }
                            (*t).readCursor = (*t).loopPointCursor;
                            (*t).time = (*t).loopPointTime;
                            t = t.add(1);
                        }
                        self.tempo = self.loopTempo;
                        self.msSinceLastTempoEvent = self.loopMsSinceLastTempoEvent;
                        self.msOfLastTempoEvent = self.loopMsOfLastTempoEvent;
                    }
                    _ => {}
                }
            }
            _ => {}
        }

        if opcode < MIDI_OPCODE_SYSTEM_EXCLUSIVE {
            self.midiOutDev.SendShortMsgBytes(opcode, arg1, arg2);
        }
        (*track).opcode = opcode;
        let delta = GetDeltaTime(&mut (*track).readCursor) as i32;
        (*track).time = (*track).time.wrapping_add(delta);
    }

    pub unsafe fn SetVolume(&mut self, volume: i32) {
        if self.isVolumeLocked != 0 {
            return;
        }
        let arg1 = MIDI_CC_VOLUME;
        for i in 0..MIDI_CHANNEL_COUNT {
            let midiStatus = (i as u8).wrapping_add(MIDI_OPCODE_CONTROL_CHANGE);
            let mut volumeClamped =
                (self.channels[i].rawVolume as f32 * self.volumeMultiplier) as i32 + volume;
            if volumeClamped < 0 {
                volumeClamped = 0;
            } else if volumeClamped > 127 {
                volumeClamped = 127;
            }
            let volumeByte = volumeClamped as u8;
            self.midiOutDev
                .SendShortMsgBytes(midiStatus, arg1, volumeByte);
        }
    }

    /// `MidiOutput::LoadAndPlay` (inline in the header).
    pub unsafe fn LoadAndPlay(&mut self, midiPath: &str) -> ZunResult {
        self.StopPlayback();
        self.LoadFile(midiPath);
        self.Play()
    }

    /// `MidiOutput::PlayFile` (inline in the header).
    pub unsafe fn PlayFile(&mut self, idx: i32) -> ZunResult {
        self.StopPlayback();
        self.ParseFile(idx);
        self.Play()
    }
}

impl Drop for MidiOutput {
    fn drop(&mut self) {
        unsafe {
            self.StopPlayback();
            self.ClearTracks();
            for i in 0..MAX_MIDI_FILES {
                self.ReleaseFileData(i as u32);
            }
            if self.hostVoice != 0 {
                host::music_stop(0.0);
                self.hostVoice = 0;
            }
        }
    }
}

impl Default for MidiOutput {
    fn default() -> Self {
        Self::new()
    }
}
