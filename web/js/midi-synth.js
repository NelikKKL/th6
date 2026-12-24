// General MIDI software synthesizer: the web replacement for the WinMM device
// that MidiOutput feeds. It runs in an AudioWorklet; SynthCore itself has no
// WebAudio dependency. Banks come from midi-bank.js.

const CONTROL = 64; // samples between envelope / pitch updates
const MAX_VOICES = 64;
const MASTER = 0.5;

export class SynthCore {
  constructor(sampleRate) {
    this.sr = sampleRate;
    this.bank = null;
    this.queue = [];
    this.voices = [];
    this.serial = 0;
    this._initEffects();
    this.reset();
  }

  setBank(bank) {
    this.bank = bank;
  }

  /** midiOutReset: drop queued events, silence the voices, restore defaults. */
  reset() {
    this.queue.length = 0;
    this._resetChannels();
  }

  _resetChannels() {
    for (const v of this.voices) this._cut(v);
    this.masterVolume = 1;
    this.channels = Array.from({ length: 16 }, (_, i) => ({
      program: 0, bank: 0, volume: 100, pan: 64, reverb: 40, chorus: 0, bendRange: 2, drum: i === 9,
    }));
    for (const c of this.channels) this._resetControllers(c);
  }

  _resetControllers(c) {
    Object.assign(c, { expression: 127, mod: 0, bend: 0, sustain: false, rpnMsb: 127, rpnLsb: 127 });
  }

  /** `data` is a packed short message or the bytes of a SysEx message. */
  push(time, data) {
    this.queue.push({ time, data });
  }

  _apply(data) {
    if (typeof data !== "number") {
      this._sysex(data);
      return;
    }
    const status = data & 0xff;
    const d1 = (data >>> 8) & 0x7f;
    const d2 = (data >>> 16) & 0x7f;
    const n = status & 0x0f;
    switch (status & 0xf0) {
      case 0x80:
        this._noteOff(n, d1);
        break;
      case 0x90:
        if (d2) this._noteOn(n, d1, d2);
        else this._noteOff(n, d1);
        break;
      case 0xb0:
        this._control(n, d1, d2);
        break;
      case 0xc0:
        this.channels[n].program = d1;
        break;
      case 0xe0:
        this.channels[n].bend = ((d2 << 7) | d1) - 8192;
        break;
    }
  }

  _control(n, cc, value) {
    const c = this.channels[n];
    switch (cc) {
      case 0: c.bank = value; break;
      case 1: c.mod = value; break;
      case 6: if (c.rpnMsb === 0 && c.rpnLsb === 0) c.bendRange = value; break;
      case 7: c.volume = value; break;
      case 10: c.pan = value; break;
      case 11: c.expression = value; break;
      case 64:
        c.sustain = value >= 64;
        if (!c.sustain) this._releaseSustained(n);
        break;
      case 91: c.reverb = value; break;
      case 93: c.chorus = value; break;
      case 98: case 99: c.rpnMsb = c.rpnLsb = 127; break; // NRPN
      case 100: c.rpnLsb = value; break;
      case 101: c.rpnMsb = value; break;
      case 120:
        for (const v of this.voices) if (v.ch === n) this._cut(v);
        break;
      case 121:
        this._resetControllers(c);
        this._releaseSustained(n);
        break;
      case 123: case 124: case 125: case 126: case 127:
        for (const v of this.voices) if (v.ch === n) this._noteOff(n, v.key);
        break;
      // CC2 / CC4 are ZUN's loop markers; the sequencer handles them.
    }
  }

  _sysex(d) {
    const is = (...head) => head.every((b, i) => b === null || d[i] === b);
    const gmReset = is(0xf0, 0x7e, null, 0x09, 0x01);
    const gsReset = is(0xf0, 0x41, null, 0x42, 0x12, 0x40, 0x00, 0x7f, 0x00);
    const xgReset = is(0xf0, 0x43, null, 0x4c, 0x00, 0x00, 0x7e, 0x00);
    if (gmReset || gsReset || xgReset) {
      this._resetChannels();
    } else if (is(0xf0, 0x7f, null, 0x04, 0x01)) {
      this.masterVolume = (d[6] / 127) ** 2;
    } else if (is(0xf0, 0x41, null, 0x42, 0x12, 0x40) && (d[6] & 0xf0) === 0x10 && d[7] === 0x15) {
      // GS "use for rhythm part": part 0 is channel 10.
      const part = d[6] & 0x0f;
      this.channels[part === 0 ? 9 : part <= 9 ? part - 1 : part].drum = d[8] !== 0;
    }
  }

  _noteOn(n, key, vel) {
    if (!this.bank) return;
    const c = this.channels[n];
    const p = this.bank.presets;
    const zones = c.drum
      ? p.get(128 * 128 + c.program) || p.get(128 * 128)
      : p.get(c.bank * 128 + c.program) || p.get(c.program) || p.get(0);
    if (!zones) return;
    for (const v of this.voices) if (v.ch === n && v.key === key && !v.released) this._release(v);
    const serial = ++this.serial;
    for (const z of zones) {
      if (key < z.keyLo || key > z.keyHi || vel < z.velLo || vel > z.velHi) continue;
      if (z.excl) {
        for (const v of this.voices) {
          if (v.ch === n && v.serial !== serial && v.zone.excl === z.excl) this._cut(v);
        }
      }
      this.voices.push(this._voice(n, key, vel, z, serial));
    }
    while (this.voices.length > MAX_VOICES) {
      const i = this.voices.findIndex((v) => v.released);
      this.voices.splice(Math.max(i, 0), 1);
    }
  }

  _noteOff(n, key) {
    for (const v of this.voices) {
      if (v.ch !== n || v.key !== key || v.released || v.sustained) continue;
      if (this.channels[n].sustain) v.sustained = true;
      else this._release(v);
    }
  }

  _releaseSustained(n) {
    for (const v of this.voices) if (v.ch === n && v.sustained) this._release(v);
  }

  _voice(ch, key, vel, zone, serial) {
    const v = {
      ch, key, zone, serial, time: 0, pos: zone.start,
      released: false, sustained: false, done: false, relLevel: 0, relTime: 0, release: 0,
      gain: (vel / 127) ** 2 * 10 ** (-zone.atten / 20),
      left: 0, right: 0, filter: null, z1: 0, z2: 0,
    };
    if (zone.cutoff < 0.45 * this.sr || zone.modToCutoff) v.filter = this._lowPass(zone.cutoff, zone.q);
    return v;
  }

  /** RBJ low-pass biquad: [b0, b1, b2, a1, a2]. */
  _lowPass(cutoff, q) {
    const w = (2 * Math.PI * Math.min(cutoff, 0.45 * this.sr)) / this.sr;
    const alpha = Math.sin(w) / (2 * Math.max(Math.SQRT1_2, 10 ** ((q - 3) / 20)));
    const cos = Math.cos(w);
    const a0 = 1 + alpha;
    const b0 = (1 - cos) / 2 / a0;
    return [b0, 2 * b0, b0, (-2 * cos) / a0, (1 - alpha) / a0];
  }

  /** SF2 modulation envelope, 0..1. */
  _modEnvelope(v) {
    const z = v.zone;
    const held = (t) => {
      if (t < 0) return 0;
      // convex attack, as SF2 specifies for this envelope
      if (t < z.modAttack) return Math.max(0, 1 + (5 / 12) * Math.log10(t / z.modAttack));
      t -= z.modAttack + z.modHold;
      if (t <= 0) return 1;
      return Math.max(z.modSustain, 1 - t / Math.max(z.modDecay, 0.001));
    };
    if (!v.released) return held(v.time - z.modDelay);
    return Math.max(0, held(v.relTime - z.modDelay) - (v.time - v.relTime) / Math.max(z.modRelease, 0.005));
  }

  _release(v) {
    if (!v.zone.oneShot) this._startRelease(v, v.zone.release);
  }

  _cut(v) {
    this._startRelease(v, 0.01);
  }

  _startRelease(v, seconds) {
    v.relLevel = this._envelope(v);
    v.relTime = v.time;
    v.release = Math.max(seconds, 0.005);
    v.released = true;
    v.sustained = false;
  }

  /** SF2 volume envelope; decay and release are linear in dB (100 dB per time). */
  _envelope(v) {
    const z = v.zone;
    if (v.released) return v.relLevel * 10 ** ((-5 * (v.time - v.relTime)) / v.release);
    let t = v.time - z.delay;
    if (t < 0) return 0;
    if (t < z.attack) return t / z.attack;
    t -= z.attack + z.hold;
    if (t <= 0) return 1;
    return 10 ** (-Math.min(z.sustain, (100 * t) / Math.max(z.decay, 0.001)) / 20);
  }

  /** Fill L / R with the audio starting at stream time `time` (seconds). */
  render(L, R, time) {
    const n = L.length;
    L.fill(0);
    R.fill(0);
    if (this.reverbIn.length < n) {
      this.reverbIn = new Float32Array(n);
      this.chorusIn = new Float32Array(n);
    }
    this.reverbIn.fill(0);
    this.chorusIn.fill(0);
    let i = 0;
    while (i < n) {
      while (this.queue.length && this.queue[0].time <= time + (i + 0.5) / this.sr) {
        this._apply(this.queue.shift().data);
      }
      let end = Math.min(n, i + CONTROL);
      // Split the block so the next event lands on its sample.
      if (this.queue.length) {
        end = Math.min(end, Math.max(i + 1, Math.round((this.queue[0].time - time) * this.sr)));
      }
      let kept = 0;
      for (const v of this.voices) {
        this._renderVoice(v, L, R, i, end);
        if (!v.done) this.voices[kept++] = v;
      }
      this.voices.length = kept;
      i = end;
    }
    this._effects(L, R, n);
  }

  _renderVoice(v, L, R, from, to) {
    const z = v.zone;
    const c = this.channels[v.ch];
    const data = this.bank.data;
    const count = to - from;
    v.time += count / this.sr;
    const env = this._envelope(v);
    const level = env * v.gain * ((c.volume / 127) * (c.expression / 127)) ** 2 * this.masterVolume;
    const angle = (Math.max(-0.5, Math.min(0.5, z.pan + (c.pan - 64) / 127)) + 0.5) * (Math.PI / 2);
    const dl = (level * Math.cos(angle) - v.left) / count;
    const dr = (level * Math.sin(angle) - v.right) / count;
    const vibrato = (c.mod / 127) * 50 * Math.sin(2 * Math.PI * 5.5 * v.time);
    let cents = (v.key - z.root) * z.scale + z.tune + (c.bend / 8192) * c.bendRange * 100 + vibrato;
    if (z.modToPitch || z.modToCutoff) {
      const mod = this._modEnvelope(v);
      cents += z.modToPitch * mod;
      if (z.modToCutoff) v.filter = this._lowPass(z.cutoff * 2 ** ((z.modToCutoff * mod) / 1200), z.q);
    }
    const step = (z.rate / this.sr) * 2 ** (cents / 1200);
    const looping = z.loopEnd > z.loopStart && (z.loop === 1 || (z.loop === 3 && !v.released));
    const reverb = c.reverb / 127;
    const chorus = c.chorus / 127;
    const reverbIn = this.reverbIn;
    const chorusIn = this.chorusIn;
    const f = v.filter;
    let { pos, z1, z2, left, right } = v;
    for (let i = from; i < to; i++) {
      const at = pos | 0;
      let s = data[at] + (data[at + 1] - data[at]) * (pos - at);
      if (f) {
        const y = f[0] * s + z1;
        z1 = f[1] * s - f[3] * y + z2;
        z2 = f[2] * s - f[4] * y;
        s = y;
      }
      s /= 32768;
      left += dl;
      right += dr;
      L[i] += s * left;
      R[i] += s * right;
      const mono = s * (left + right);
      reverbIn[i] += mono * reverb;
      chorusIn[i] += mono * chorus;
      pos += step;
      if (looping) {
        while (pos >= z.loopEnd) pos -= z.loopEnd - z.loopStart;
      } else if (pos >= z.end) {
        v.done = true;
        break;
      }
    }
    v.pos = pos;
    v.z1 = z1;
    v.z2 = z2;
    v.left = left;
    v.right = right;
    if (env < 1e-4 && (v.released || v.time > z.delay + z.attack + z.hold)) v.done = true;
  }

  _initEffects() {
    const scale = this.sr / 44100;
    const line = (n) => ({ buf: new Float32Array(Math.round(n * scale)), at: 0, low: 0 });
    // Freeverb layout: damped combs in parallel, then all-passes, per side.
    this.combs = [[1116, 1188, 1277, 1356], [1139, 1211, 1300, 1379]].map((s) => s.map(line));
    this.allpasses = [[556, 441], [579, 464]].map((s) => s.map(line));
    this.chorusLine = new Float32Array(Math.ceil(0.03 * this.sr));
    this.chorusAt = 0;
    this.chorusPhase = 0;
    this.reverbIn = new Float32Array(128);
    this.chorusIn = new Float32Array(128);
  }

  _effects(L, R, n) {
    const out = [L, R];
    for (let side = 0; side < 2; side++) {
      for (let i = 0; i < n; i++) {
        const x = this.reverbIn[i] * 0.04;
        let y = 0;
        for (const comb of this.combs[side]) {
          const d = comb.buf[comb.at];
          comb.low = d * 0.7 + comb.low * 0.3;
          if (Math.abs(comb.low) < 1e-15) comb.low = 0; // no denormals in the tail
          comb.buf[comb.at] = x + comb.low * 0.8;
          comb.at = (comb.at + 1) % comb.buf.length;
          y += d;
        }
        for (const pass of this.allpasses[side]) {
          const d = pass.buf[pass.at];
          pass.buf[pass.at] = y + d * 0.5;
          pass.at = (pass.at + 1) % pass.buf.length;
          y = d - y;
        }
        out[side][i] += y;
      }
    }

    const line = this.chorusLine;
    const size = line.length;
    for (let i = 0; i < n; i++) {
      line[this.chorusAt] = this.chorusIn[i] * 0.25;
      this.chorusPhase += (2 * Math.PI * 1.5) / this.sr;
      for (let side = 0; side < 2; side++) {
        const delay = (0.012 + 0.004 * Math.sin(this.chorusPhase + (side * Math.PI) / 2)) * this.sr;
        const p = (this.chorusAt - delay + size) % size;
        const at = p | 0;
        out[side][i] += line[at] + (line[(at + 1) % size] - line[at]) * (p - at);
      }
      this.chorusAt = (this.chorusAt + 1) % size;
    }

    // Master gain with a soft knee instead of hard clipping.
    for (const o of out) {
      for (let i = 0; i < n; i++) {
        const x = o[i] * MASTER;
        const m = Math.abs(x);
        o[i] = m > 0.8 ? Math.sign(x) * (0.8 + 0.2 * Math.tanh((m - 0.8) / 0.2)) : x;
      }
    }
  }
}

if (typeof registerProcessor === "function") {
  registerProcessor(
    "th06-midi",
    class extends AudioWorkletProcessor {
      constructor() {
        super();
        this.core = new SynthCore(sampleRate);
        this.sinceTick = 0;
        this.port.onmessage = ({ data: m }) => {
          if (m.type === "midi") this.core.push(m.time, m.data);
          else if (m.type === "reset") this.core.reset();
          else if (m.type === "bank") this.core.setBank(m.bank);
        };
      }

      process(_inputs, outputs) {
        const [left, right] = outputs[0];
        this.core.render(left, right, currentTime);
        // Ping the main thread every 10 ms so it runs the sequencer. Unlike
        // setInterval, this is not throttled in background tabs.
        this.sinceTick += left.length;
        if (this.sinceTick >= sampleRate / 100) {
          this.sinceTick = 0;
          this.port.postMessage(0);
        }
        return true;
      }
    },
  );
}
