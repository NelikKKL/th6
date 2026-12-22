// WebAudio backend for host::snd_* / host::music_*.
//
// WAV effects and BGM tracks come from the virtual filesystem as raw bytes.
// The original passes a loop start offset (samples, read from a .pos file) to
// snd_bgm_play; we reproduce it with AudioBufferSourceNode.loopStart.

export class AudioEngine {
  constructor(fs) {
    this.fs = fs;
    this.ctx = null;
    this.master = null;
    /** @type {Map<number, {buffer: AudioBuffer|null, bytes: Uint8Array}>} */
    this.wavs = new Map();
    this.nextId = 1;
    this.bgm = null;
    this.nextBgmVoice = 1;
    this.volume = 0.8;
  }

  /** Must be called from a user gesture (click / keydown). */
  async unlock() {
    if (!this.ctx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return;
      this.ctx = new Ctx();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.volume;
      this.master.connect(this.ctx.destination);
    }
    if (this.ctx.state === "suspended") {
      try {
        await this.ctx.resume();
      } catch {
        /* ignore */
      }
    }
    // A BGM may have been requested before the audio context existed.
    if (this.bgm && !this.bgm.src) {
      const entry = this.wavs.get(this.bgm.wavId);
      if (entry && entry.buffer) this._startBgmVoice(this.bgm, entry);
    }
  }

  _decode(bytes) {
    if (!this.ctx) return Promise.resolve(null);
    return new Promise((resolve) => {
      // decodeAudioData detaches the ArrayBuffer in some browsers; pass a copy.
      const copy = bytes.slice().buffer;
      this.ctx.decodeAudioData(copy, resolve, () => resolve(null));
    });
  }

  /** host::snd_wav_load */
  wavLoad(bytes) {
    const id = this.nextId++;
    const entry = { buffer: null, bytes };
    this.wavs.set(id, entry);
    this._decode(bytes).then((buf) => {
      entry.buffer = buf;
      // The game calls snd_bgm_play immediately after loading the BGM WAV,
      // while decodeAudioData is still running asynchronously. Start the
      // pending BGM as soon as the buffer is ready.
      if (buf && this.bgm && this.bgm.wavId === id && !this.bgm.src) {
        this._startBgmVoice(this.bgm, entry);
      }
    });
    return id;
  }

  /** host::snd_wav_load from a known path (used by SoundPlayer). */
  wavLoadPath(path) {
    const bytes = this.fs.read(path);
    if (!bytes) return 0;
    return this.wavLoad(bytes);
  }

  /** host::snd_wav_play */
  wavPlay(id, volume = 1, panning = 0) {
    if (!this.ctx) return;
    const entry = this.wavs.get(id);
    if (!entry || !entry.buffer) return;
    const src = this.ctx.createBufferSource();
    src.buffer = entry.buffer;
    const gain = this.ctx.createGain();
    gain.gain.value = Math.max(0, Math.min(1, volume));
    let node = gain;
    if (this.ctx.createStereoPanner) {
      const panner = this.ctx.createStereoPanner();
      panner.pan.value = Math.max(-1, Math.min(1, panning));
      gain.connect(panner);
      node = panner;
    }
    node.connect(this.master);
    src.connect(gain);
    src.start();
  }

  /**
   * host::snd_bgm_play. `loopStart` is a byte offset into the 16-bit stereo
   * WAV (`-1` means play once, `>= 0` means loop from that byte offset).
   * Returns a voice token immediately; if the WAV is still being decoded the
   * playback starts as soon as decoding finishes.
   */
  bgmPlay(id, loopStart = 0) {
    const entry = this.wavs.get(id);
    if (!entry) return 0;
    this.bgmStop(0);
    const token = this.nextBgmVoice++;
    const voice = {
      token,
      wavId: id,
      loopStart,
      src: null,
      gain: null,
      volume: 1,
    };
    this.bgm = voice;
    if (entry.buffer) this._startBgmVoice(voice, entry);
    return token;
  }

  _startBgmVoice(voice, entry) {
    if (this.bgm !== voice || !this.ctx || !entry.buffer) return;
    const src = this.ctx.createBufferSource();
    src.buffer = entry.buffer;
    if (voice.loopStart >= 0) {
      src.loop = true;
      // .pos loop points are stored as sample indices; the Rust side converts
      // them to bytes by multiplying by 4 (16-bit stereo block align).
      const startSamples = Math.max(0, voice.loopStart) / 4;
      src.loopStart = Math.min(entry.buffer.duration, startSamples / entry.buffer.sampleRate);
      src.loopEnd = entry.buffer.duration;
      if (src.loopStart >= src.loopEnd) src.loopStart = 0;
    }
    const gain = this.ctx.createGain();
    gain.gain.value = voice.volume;
    src.connect(gain);
    gain.connect(this.master);
    src.start();
    voice.src = src;
    voice.gain = gain;
  }

  bgmSetVolume(voice, volume) {
    if (!this.bgm) return;
    if (voice && this.bgm.token !== voice) return;
    const v = Math.max(0, Math.min(1, volume));
    this.bgm.volume = v;
    if (this.bgm.gain && this.ctx) {
      const now = this.ctx.currentTime;
      this.bgm.gain.gain.cancelScheduledValues(now);
      this.bgm.gain.gain.setValueAtTime(v, now);
    }
  }

  bgmStop(voice = 0, fadeSeconds = 0) {
    if (!this.bgm) return;
    if (voice && this.bgm.token !== voice) return;
    const v = this.bgm;
    this.bgm = null;
    if (!v.src) return;
    const now = this.ctx ? this.ctx.currentTime : 0;
    if (fadeSeconds > 0 && this.ctx) {
      v.gain.gain.cancelScheduledValues(now);
      v.gain.gain.setValueAtTime(v.gain.gain.value, now);
      v.gain.gain.linearRampToValueAtTime(0, now + fadeSeconds);
      try {
        v.src.stop(now + fadeSeconds + 0.05);
      } catch {
        /* already stopped */
      }
    } else {
      try {
        v.src.stop();
      } catch {
        /* already stopped */
      }
    }
  }

  bgmPause(voice, pause) {
    if (!this.bgm || !this.bgm.src) return;
    if (voice && this.bgm.token !== voice) return;
    try {
      if (pause) this.bgm.src.stop();
      else this.bgm.src.start();
    } catch {
      /* ignore */
    }
  }

  /** host::music_play(path) */
  musicPlay(path) {
    let bytes = this.fs.read(path);
    if (!bytes && /\.mid$/i.test(path)) {
      // No MIDI synthesizer: fall back to a same-named WAV when present.
      bytes = this.fs.read(path.replace(/\.mid$/i, ".wav"));
    }
    if (!bytes) return 0;
    const id = this.wavLoad(bytes);
    // The original MIDI path is emulated by playing a same-named WAV when it
    // exists; the archive's bgm/*.wav is what we have.
    this.bgmPlay(id, 0);
    return id;
  }

  musicStop(fadeSeconds = 0) {
    this.bgmStop(null, fadeSeconds);
  }

  musicFade(fadeSeconds) {
    if (this.bgm) this.bgmStop(null, fadeSeconds);
  }
}