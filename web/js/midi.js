// host::midi_* backend: stands in for the WinMM timer and MIDI output device.
//
// The audio clock is the master. While the MIDI timer is running, the synth
// worklet pings this thread every 10 ms and `tick` (the Rust timer callback) is
// called once per period of song time, up to LOOKAHEAD ahead of what is heard.
// Messages sent from inside a callback are stamped with that moment, so notes
// keep their timing even when the main thread is late.
//
// A *.sf2 file in the game folder replaces the built-in instruments.

import { builtinBank, parseSf2 } from "./midi-bank.js";

const LOOKAHEAD = 0.1;

export class MidiEngine {
  constructor(audio, fs) {
    this.audio = audio;
    this.fs = fs;
    this.node = null;
    this.loading = null;
    this.tick = null;
    this.running = false;
    this.inTick = false;
    this.period = 0.001;
    this.time = 0;
  }

  open() {
    this._load();
  }

  /** midiOutReset + midiOutClose. */
  close() {
    this._post({ type: "reset" });
  }

  shortMsg(msg) {
    this._post({ type: "midi", time: this._stamp(), data: msg >>> 0 });
  }

  longMsg(bytes) {
    this._post({ type: "midi", time: this._stamp(), data: bytes });
  }

  timerStart(periodMs) {
    this.period = periodMs / 1000;
    this.time = 0;
    this.running = true;
    this._load();
  }

  timerStop() {
    this.running = false;
  }

  /** The game stopped abnormally: no more ticks, no hanging notes. */
  halt() {
    this.timerStop();
    this.close();
  }

  pump() {
    const ctx = this.audio.ctx;
    if (!this.running || !this.node || !this.tick || ctx.state !== "running") return;
    const now = ctx.currentTime;
    // After a start or a long stall, resume from now instead of firing all the
    // missed periods as one burst.
    if (this.time < now) this.time = now + 0.02;
    while (this.running && this.time < now + LOOKAHEAD) {
      this.inTick = true;
      try {
        this.tick();
      } catch (e) {
        this.running = false;
        console.error("[th06] MIDI timer callback failed:", e);
      }
      this.inTick = false;
      this.time += this.period;
    }
  }

  _stamp() {
    return this.inTick ? this.time : 0;
  }

  _post(message) {
    this.node?.port.postMessage(message);
  }

  _load() {
    const ctx = this.audio.ctx;
    if (this.loading || !ctx) return;
    if (!ctx.audioWorklet) {
      console.warn("[th06] MIDI needs AudioWorklet (serve over https or from localhost)");
      return;
    }
    this.loading = ctx.audioWorklet
      .addModule(new URL("./midi-synth.js", import.meta.url))
      .then(() => {
        const node = new AudioWorkletNode(ctx, "th06-midi", { numberOfInputs: 0, outputChannelCount: [2] });
        node.port.onmessage = () => this.pump();
        const bank = this._bank();
        node.port.postMessage({ type: "bank", bank }, [bank.data.buffer]);
        node.connect(this.audio.master);
        this.node = node;
      })
      .catch((e) => console.error("[th06] MIDI synth failed to start:", e));
  }

  _bank() {
    const path = this.fs.list().find((p) => p.endsWith(".sf2"));
    if (path) {
      try {
        return parseSf2(this.fs.read(path));
      } catch (e) {
        console.warn(`[th06] ${path}: ${e.message}; using the built-in instruments`);
      }
    }
    return builtinBank();
  }
}
