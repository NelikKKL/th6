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

  /** host::snd_bgm_play; loopStart is in samples (0 = from the beginning). */
  bgmPlay(id, loopStart = 0) {
    if (!this.ctx) return 0;
    const entry = this.wavs.get(id);
    if (!entry || !entry.buffer) return 0;
    this.bgmStop(0);
    const src = this.ctx.createBufferSource();
    src.buffer = entry.buffer;
    if (loopStart > 0) {
      src.loop = true;
      src.loopStart = loopStart / entry.buffer.sampleRate;
      src.loopEnd = entry.buffer.duration;
    }
    const gain = this.ctx.createGain();
    gain.gain.value = 1.0;
    src.connect(gain);
    gain.connect(this.master);
    src.start();
    const voice = { src, gain, id };
    this.bgm = voice;
    return id;
  }

  bgmSetVolume(_voice, volume) {
    if (this.bgm) this.bgm.gain.gain.value = Math.max(0, Math.min(1, volume));
  }

  bgmStop(_voice, fadeSeconds = 0) {
    if (!this.bgm) return;
    const voice = this.bgm;
    this.bgm = null;
    const now = this.ctx ? this.ctx.currentTime : 0;
    if (fadeSeconds > 0 && this.ctx) {
      voice.gain.gain.cancelScheduledValues(now);
      voice.gain.gain.setValueAtTime(voice.gain.gain.value, now);
      voice.gain.gain.linearRampToValueAtTime(0, now + fadeSeconds);
      try {
        voice.src.stop(now + fadeSeconds + 0.05);
      } catch {
        /* already stopped */
      }
    } else {
      try {
        voice.src.stop();
      } catch {
        /* already stopped */
      }
    }
  }

  bgmPause(pause) {
    if (!this.bgm) return;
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
    const wait = () => {
      if (!this.ctx) return;
      const entry = this.wavs.get(id);
      if (!entry) return;
      if (entry.buffer) this.bgmPlay(id, 0);
      else setTimeout(wait, 50);
    };
    wait();
    return id;
  }

  musicStop(fadeSeconds = 0) {
    this.bgmStop(null, fadeSeconds);
  }

  musicFade(fadeSeconds) {
    if (this.bgm) this.bgmStop(null, fadeSeconds);
  }
}