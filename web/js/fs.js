// Virtual filesystem for the game.
//
// The Rust side only ever opens files by relative path ("th06.cfg",
// "bgm/th06_01.wav", "in.dat", ...). The browser gives us flat `File` objects
// (optionally with `webkitRelativePath`), which we index by normalized path.
// Files written by the game (config, replays, log.txt) are stored in memory and
// mirrored to localStorage so they survive a reload.

const STORAGE_PREFIX = "th06web:file:";

function normalize(path) {
  return path
    .replace(/\\/g, "/")
    .replace(/^\.?\//, "")
    .replace(/\/+/g, "/")
    .toLowerCase();
}

function stripRoot(path) {
  // "MyTouhouFolder/in.dat" -> "in.dat"
  const norm = path.replace(/\\/g, "/").replace(/^\.?\//, "");
  const slash = norm.indexOf("/");
  return slash >= 0 ? norm.slice(slash + 1) : norm;
}

export class VirtualFS {
  constructor() {
    /** @type {Map<string, Uint8Array>} */
    this.files = new Map();
    /** @type {Map<number, {path: string, data: Uint8Array, pos: number}>} */
    this.handles = new Map();
    this.nextHandle = 1;
    this._restorePersisted();
  }

  _restorePersisted() {
    try {
      const keys = [];
      for (let i = 0; i < localStorage.length; i++) keys.push(localStorage.key(i));
      for (const key of keys) {
        if (!key || !key.startsWith(STORAGE_PREFIX)) continue;
        const path = key.slice(STORAGE_PREFIX.length);
        const b64 = localStorage.getItem(key);
        if (!b64) continue;
        this.files.set(path, base64ToBytes(b64));
      }
    } catch {
      /* localStorage may be disabled */
    }
  }

  _persist(path, data) {
    try {
      localStorage.setItem(STORAGE_PREFIX + path, bytesToBase64(data));
    } catch {
      /* quota / private mode: keep in-memory copy only */
    }
  }

  /** Add one file (path relative to the game root). */
  addFile(path, data) {
    this.files.set(normalize(path), data);
  }

  async addFileObject(file) {
    const rel = file.webkitRelativePath || file.name;
    const path = normalize(stripRoot(rel));
    const buf = new Uint8Array(await file.arrayBuffer());
    this.files.set(path, buf);
    return path;
  }

  /** Load a whole <input webkitdirectory> selection. */
  async loadDirectory(fileList, onProgress) {
    let done = 0;
    for (const file of fileList) {
      await this.addFileObject(file);
      done++;
      if (onProgress) onProgress(done, fileList.length, file.name);
    }
    return this.files.size;
  }

  has(path) {
    return this.files.has(normalize(path));
  }

  read(path) {
    return this.files.get(normalize(path)) || null;
  }

  /** True if a plausible game data set is present. */
  hasGameData() {
    return this.has("in.dat") || this.has("md.dat") || this.has("th06.dat");
  }

  list() {
    return [...this.files.keys()].sort();
  }

  // -- host API (called from Rust via TH06Host) ----------------------------

  open(path) {
    const data = this.read(path);
    if (!data) return 0;
    const handle = this.nextHandle++;
    this.handles.set(handle, { path: normalize(path), data, pos: 0 });
    return handle;
  }

  len(handle) {
    const h = this.handles.get(handle);
    return h ? h.data.length : 0;
  }

  readInto(handle, dst, maxLen) {
    const h = this.handles.get(handle);
    if (!h) return -1;
    const n = Math.min(maxLen, h.data.length - h.pos);
    if (n <= 0) return 0;
    dst.set(h.data.subarray(h.pos, h.pos + n));
    h.pos += n;
    return n;
  }

  close(handle) {
    this.handles.delete(handle);
  }

  exists(path) {
    return this.files.has(normalize(path));
  }

  write(path, bytes) {
    const key = normalize(path);
    const copy = new Uint8Array(bytes);
    this.files.set(key, copy);
    this._persist(key, copy);
    return 0;
  }
}

function bytesToBase64(bytes) {
  let out = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    out += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(out);
}

function base64ToBytes(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}