// Instrument banks for midi-synth.js.
//
// A bank is { data: Int16Array, presets: Map<bank * 128 + program, zone[]> },
// with drum kits in bank 128. parseSf2() builds one from a user's SoundFont;
// builtinBank() synthesizes a small General MIDI set so MIDI mode works with
// no extra files.

// ---- SoundFont 2 -----------------------------------------------------------

// Generator defaults, keyed by SF2 generator number.
const DEFAULTS = {
  7: 0, 8: 13500, 9: 0, 11: 0, 17: 0, 25: -12000, 26: -12000, 27: -12000, 28: -12000, 29: 0, 30: -12000, 33: -12000, 34: -12000, 35: -12000, 36: -12000, 37: 0, 38: -12000,
  48: 0, 51: 0, 52: 0, 54: 0, 56: 100, 57: 0, 58: -1,
};
// Generators that a preset zone may not add to (addresses, indices, ranges).
const INSTRUMENT_ONLY = new Set([0, 1, 2, 3, 4, 12, 41, 43, 44, 45, 46, 47, 50, 53, 54, 57, 58]);

export function parseSf2(bytes) {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (o) => String.fromCharCode(...bytes.subarray(o, o + 4));
  if (bytes.length < 12 || tag(0) !== "RIFF" || tag(8) !== "sfbk") throw new Error("not a SoundFont 2 file");

  const chunks = {};
  const walk = (from, to) => {
    for (let o = from; o + 8 <= to; ) {
      const name = tag(o);
      const len = dv.getUint32(o + 4, true);
      const end = Math.min(to, o + 8 + len);
      if (name === "LIST") walk(o + 12, end);
      else chunks[name] = { at: o + 8, len: end - o - 8 };
      o += 8 + len + (len & 1);
    }
  };
  walk(12, bytes.length);
  for (const name of ["smpl", "phdr", "pbag", "pgen", "inst", "ibag", "igen", "shdr"]) {
    if (!chunks[name]) throw new Error(`SoundFont has no ${name} chunk`);
  }
  const records = (name, size) =>
    Array.from({ length: Math.floor(chunks[name].len / size) }, (_, i) => chunks[name].at + i * size);
  const u16 = (o) => dv.getUint16(o, true);
  const u32 = (o) => dv.getUint32(o, true);

  // Zones of each preset / instrument, with its global zone already applied.
  // `link` is the generator that ends a zone (41 instrument, 53 sample).
  const zonesOf = (headers, bagField, bags, gens, link) => {
    const out = [];
    for (let i = 0; i + 1 < headers.length; i++) {
      const zones = [];
      let global = {};
      const first = u16(headers[i] + bagField);
      const last = u16(headers[i + 1] + bagField);
      for (let b = first; b < last; b++) {
        const zone = {};
        for (let g = u16(bags[b]); g < u16(bags[b + 1]); g++) {
          const at = gens[g];
          const op = u16(at);
          if (op === 43 || op === 44) zone[op] = [bytes[at + 2], bytes[at + 3]];
          else zone[op] = op === link ? u16(at + 2) : dv.getInt16(at + 2, true);
        }
        if (zone[link] !== undefined) zones.push({ ...global, ...zone });
        else if (b === first) global = zone;
      }
      out.push(zones);
    }
    return out;
  };

  const phdr = records("phdr", 38);
  const shdr = records("shdr", 46);
  const instruments = zonesOf(records("inst", 22), 20, records("ibag", 4), records("igen", 4), 53);
  const presetZones = zonesOf(phdr, 24, records("pbag", 4), records("pgen", 4), 41);

  const smpl = chunks.smpl;
  const data = new Int16Array(new Uint8Array(bytes.subarray(smpl.at, smpl.at + (smpl.len & ~1))).buffer);
  const seconds = (timecents) => (timecents <= -12000 ? 0 : 2 ** (timecents / 1200));
  const both = (a = [0, 127], b = [0, 127]) => [Math.max(a[0], b[0]), Math.min(a[1], b[1])];

  const presets = new Map();
  presetZones.forEach((pzones, p) => {
    const zones = [];
    for (const pz of pzones) {
      for (const iz of instruments[pz[41]] || []) {
        const sh = shdr[iz[53]];
        if (sh === undefined || u16(sh + 44) & 0x8000) continue; // ROM sample
        const g = { ...DEFAULTS, ...iz };
        for (const op in pz) {
          if (!INSTRUMENT_ONLY.has(+op)) g[op] = (g[op] ?? 0) + pz[op];
        }
        const [keyLo, keyHi] = both(iz[43], pz[43]);
        const [velLo, velHi] = both(iz[44], pz[44]);
        const offset = (field, fine, coarse) => u32(sh + field) + (g[fine] ?? 0) + 32768 * (g[coarse] ?? 0);
        const start = offset(20, 0, 4);
        const end = Math.min(offset(24, 1, 12), data.length - 1);
        if (end <= start + 1 || keyLo > keyHi || velLo > velHi) continue;
        zones.push({
          keyLo, keyHi, velLo, velHi, start, end,
          loopStart: Math.max(start, offset(28, 2, 45)),
          loopEnd: Math.min(end, offset(32, 3, 50)),
          loop: g[54] & 3,
          rate: u32(sh + 36),
          root: g[58] >= 0 ? g[58] : bytes[sh + 40] <= 127 ? bytes[sh + 40] : 60,
          tune: g[51] * 100 + g[52] + dv.getInt8(sh + 41),
          scale: g[56],
          atten: (0.4 * Math.max(0, g[48])) / 10, // EMU hardware scaling
          pan: Math.max(-500, Math.min(500, g[17])) / 1000,
          delay: seconds(g[33]),
          attack: seconds(g[34]),
          hold: seconds(g[35]),
          decay: seconds(g[36]),
          sustain: Math.max(0, g[37]) / 10,
          release: seconds(g[38]),
          cutoff: 8.176 * 2 ** (g[8] / 1200),
          q: g[9] / 10,
          excl: g[57],
          // modulation envelope and its two targets, in cents
          modToPitch: g[7],
          modToCutoff: g[11],
          modDelay: seconds(g[25]),
          modAttack: seconds(g[26]),
          modHold: seconds(g[27]),
          modDecay: seconds(g[28]),
          modSustain: 1 - Math.max(0, Math.min(1000, g[29])) / 1000,
          modRelease: seconds(g[30]),
        });
      }
    }
    if (zones.length) presets.set(u16(phdr[p] + 22) * 128 + u16(phdr[p] + 20), zones);
  });
  if (presets.size === 0) throw new Error("SoundFont has no usable presets");
  return { data, presets };
}

// ---- built-in instruments --------------------------------------------------

const DRUM_RATE = 32000;
const CYCLE = 1024;

const saw = (n) => Array.from({ length: n }, (_, i) => 1 / (i + 1));
const square = (n) => Array.from({ length: n }, (_, i) => (i % 2 ? 0 : 1 / (i + 1)));

// One row per GM family (program >> 3):
// harmonics, attack, decay, sustain (dB down), release, cutoff, detune (cents).
const FAMILIES = [
  [[1, 0.5, 0.33, 0.2, 0.13, 0.09, 0.06, 0.04, 0.03, 0.02], 0.002, 6, 100, 0.35, 5000, 0], // piano
  [[1, 0, 0, 0.35, 0, 0, 0, 0, 0, 0.12], 0.001, 2.5, 100, 0.6, 12000, 0], // chromatic percussion
  [[1, 0.8, 0.6, 0.5, 0, 0.3, 0, 0.4], 0.006, 0, 0, 0.08, 8000, 0], // organ
  [[1, 0.6, 0.45, 0.3, 0.25, 0.15, 0.1, 0.08, 0.05], 0.002, 4, 100, 0.2, 3500, 0], // guitar
  [[1, 0.5, 0.3, 0.15, 0.08, 0.04], 0.003, 5, 100, 0.12, 1500, 0], // bass
  [saw(24), 0.08, 1, 2, 0.25, 4000, 0], // strings
  [saw(20), 0.15, 1, 2, 0.45, 3200, 8], // ensemble
  [saw(20), 0.045, 1.5, 6, 0.12, 3000, 0], // brass
  [[1, 0.25, 0.55, 0.15, 0.3, 0.08, 0.16, 0.04, 0.08], 0.03, 1, 3, 0.1, 4500, 0], // reed
  [[1, 0.2, 0.08, 0.03], 0.06, 0, 0, 0.15, 6000, 0], // pipe
  [square(20), 0.005, 1, 4, 0.1, 5000, 4], // synth lead
  [saw(14), 0.4, 1, 2, 0.9, 2000, 10], // synth pad
  [[1, 0.5, 0, 0.25, 0, 0.12], 0.1, 6, 12, 1, 3000, 10], // synth effects
  [[1, 0.7, 0.4, 0.5, 0.2, 0.1], 0.002, 3, 100, 0.3, 4000, 0], // ethnic
  [[1, 0, 0.4, 0, 0, 0.2], 0.001, 1.2, 100, 0.3, 6000, 0], // percussive
  [[1, 0.3, 0.5, 0.2, 0.3], 0.01, 2, 100, 0.3, 3000, 30], // sound effects
];

const OCTAVES = [[0, 35], [36, 47], [48, 59], [60, 71], [72, 83], [84, 95], [96, 127]];

export function builtinBank() {
  const chunks = [];
  let length = 0;
  const append = (samples) => {
    const at = length;
    chunks.push(samples);
    length += samples.length;
    return at;
  };
  const base = {
    velLo: 0, velHi: 127, scale: 100, tune: 0, atten: 0, pan: 0,
    delay: 0, attack: 0, hold: 0, decay: 0, sustain: 0, release: 0.2, q: 0, excl: 0,
  };

  // Band-limited single cycles, one per octave so high notes do not alias.
  const families = FAMILIES.map(([harmonics, attack, decay, sustain, release, cutoff, detune]) => {
    const wave = (count) => {
      const out = new Float64Array(CYCLE);
      for (let h = 0; h < count; h++) {
        for (let i = 0; i < CYCLE; i++) out[i] += harmonics[h] * Math.sin((2 * Math.PI * (h + 1) * i) / CYCLE);
      }
      return out;
    };
    const peak = wave(harmonics.length).reduce((m, v) => Math.max(m, Math.abs(v)), 0);
    const zones = [];
    for (const [keyLo, keyHi] of OCTAVES) {
      const top = 440 * 2 ** ((keyHi - 69) / 12);
      const cycle = wave(Math.max(1, Math.min(harmonics.length, Math.floor(14000 / top))));
      const samples = new Int16Array(CYCLE + 1);
      for (let i = 0; i <= CYCLE; i++) samples[i] = (cycle[i % CYCLE] / peak) * 20000;
      const at = append(samples);
      const zone = {
        ...base, keyLo, keyHi, attack, decay, sustain, release, cutoff,
        start: at, end: at + CYCLE, loopStart: at, loopEnd: at + CYCLE, loop: 1,
        rate: CYCLE * 440, root: 69,
      };
      if (detune) {
        zones.push({ ...zone, tune: -detune, pan: -0.2, atten: 4 }, { ...zone, tune: detune, pan: 0.2, atten: 4 });
      } else {
        zones.push(zone);
      }
    }
    return zones;
  });

  // Percussion one-shots.
  let seed = 1;
  const noise = () => {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
    return seed / 2147483648 - 1;
  };
  let last = 0;
  const hiss = () => {
    const n = noise();
    const out = (n - last) / 2; // crude high-pass
    last = n;
    return out;
  };
  const sine = (f, t) => Math.sin(2 * Math.PI * f * t);
  const decay = (t, tau) => Math.exp(-t / tau);
  const drum = (duration, fn) => {
    const count = Math.round(duration * DRUM_RATE);
    const samples = new Int16Array(count + 1);
    for (let i = 0; i < count; i++) {
      const t = i / DRUM_RATE;
      const fade = Math.min(1, (count - i) / 200);
      samples[i] = Math.max(-1, Math.min(1, fn(t))) * fade * 26000;
    }
    return { at: append(samples), count };
  };
  // A sine whose pitch falls from f + drop to f.
  const sweep = (f, drop, tau, t) => Math.sin(2 * Math.PI * (f * t + drop * tau * (1 - decay(t, tau))));

  const kit = {
    kick: drum(0.35, (t) => sweep(45, 105, 0.03, t) * decay(t, 0.09)),
    snare: drum(0.25, (t) => 0.6 * noise() * decay(t, 0.06) + 0.5 * sine(185, t) * decay(t, 0.04)),
    rim: drum(0.05, (t) => 0.7 * sine(1700, t) * decay(t, 0.008) + 0.3 * noise() * decay(t, 0.004)),
    clap: drum(0.2, (t) => 0.8 * noise() * (t < 0.03 ? decay(t % 0.01, 0.003) : decay(t - 0.03, 0.04))),
    closedHat: drum(0.08, (t) => hiss() * decay(t, 0.015)),
    openHat: drum(0.45, (t) => hiss() * decay(t, 0.12)),
    tom: drum(0.4, (t) => 0.85 * sweep(110, 55, 0.05, t) * decay(t, 0.12) + 0.1 * noise() * decay(t, 0.03)),
    crash: drum(1.4, (t) => 0.8 * hiss() * decay(t, 0.45)),
    ride: drum(0.9, (t) => (0.35 * hiss() + 0.12 * (sine(3150, t) + sine(4420, t) + sine(5870, t))) * decay(t, 0.3)),
    bell: drum(0.3, (t) => 0.3 * (Math.sign(sine(540, t)) + Math.sign(sine(800, t))) * decay(t, 0.08)),
    shaker: drum(0.2, (t) => 0.7 * hiss() * decay(t, 0.05)),
    conga: drum(0.25, (t) => sweep(250, 40, 0.02, t) * decay(t, 0.07)),
    block: drum(0.08, (t) => sine(2200, t) * decay(t, 0.012)),
  };
  const map = {
    35: "kick", 36: "kick", 37: "rim", 38: "snare", 39: "clap", 40: "snare",
    41: "tom", 42: "closedHat", 43: "tom", 44: "closedHat", 45: "tom", 46: "openHat", 47: "tom", 48: "tom",
    49: "crash", 50: "tom", 51: "ride", 52: "crash", 53: "ride", 54: "shaker", 55: "crash", 56: "bell",
    57: "crash", 58: "shaker", 59: "ride", 60: "conga", 61: "conga", 62: "conga", 63: "conga", 64: "conga",
    65: "conga", 66: "conga", 67: "bell", 68: "bell", 69: "shaker", 70: "shaker",
  };
  const drums = [];
  for (let key = 27; key <= 87; key++) {
    const name = map[key] || "block";
    const { at, count } = kit[name];
    drums.push({
      ...base, keyLo: key, keyHi: key, cutoff: 20000, oneShot: true,
      start: at, end: at + count, loopStart: at, loopEnd: at, loop: 0,
      rate: DRUM_RATE, root: key,
      tune: name === "tom" ? (key - 45) * 150 : name === "conga" ? (key - 62) * 150 : 0,
      pan: name.endsWith("Hat") || name === "ride" ? 0.15 : name === "crash" ? -0.15 : 0,
      excl: name.endsWith("Hat") ? 1 : 0,
    });
  }

  const data = new Int16Array(length);
  let at = 0;
  for (const samples of chunks) {
    data.set(samples, at);
    at += samples.length;
  }
  const presets = new Map();
  for (let program = 0; program < 128; program++) {
    // Pizzicato and harp are plucked, timpani is struck.
    const family = program === 45 || program === 46 ? 3 : program === 47 ? 14 : program >> 3;
    presets.set(program, families[family]);
  }
  presets.set(128 * 128, drums);
  return { data, presets };
}
