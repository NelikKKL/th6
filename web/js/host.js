// The `TH06Host` object imported by src/host.rs.
//
// All pointers passed from WASM are byte offsets into the exported linear
// memory; functions that read or write memory use the Gfx memory accessor or
// the local helpers below.

import { VirtualFS } from "./fs.js";
import { Input } from "./input.js";
import { AudioEngine } from "./audio.js";
import { MidiEngine } from "./midi.js";
import { Gfx } from "./gfx.js";

const decoder = new TextDecoder();
const encoder = new TextEncoder();

export function createHost(canvas) {
  const fs = new VirtualFS();
  const input = new Input();
  const audio = new AudioEngine(fs);
  const midi = new MidiEngine(audio, fs);
  const gfx = new Gfx(canvas);

  const readString = (ptr, len) => decoder.decode(gfx._u8(ptr, len));

  const host = {
    fs,
    input,
    audio,
    midi,
    gfx,

    // ---- logging / time ----
    log(ptr, len) {
      console.log("[th06]", readString(ptr, len).replace(/\n$/, ""));
    },
    logDebug(ptr, len) {
      console.debug("[th06:debug]", readString(ptr, len).replace(/\n$/, ""));
    },
    timeMs() {
      return performance.now() >>> 0;
    },

    // ---- filesystem ----
    fsOpen(ptr, len) {
      return fs.open(readString(ptr, len));
    },
    fsLen(handle) {
      return fs.len(handle);
    },
    fsRead(handle, dst, len) {
      return fs.readInto(handle, gfx._u8(dst, len), len);
    },
    fsClose(handle) {
      fs.close(handle);
    },
    fsExists(ptr, len) {
      return fs.exists(readString(ptr, len)) ? 1 : 0;
    },
    fsWrite(pathPtr, pathLen, dataPtr, dataLen) {
      const path = readString(pathPtr, pathLen);
      const bytes = gfx._u8(dataPtr, dataLen).slice();
      try {
        return fs.write(path, bytes);
      } catch {
        return -1;
      }
    },

    // ---- input ----
    inputButtons() {
      return input.buttons();
    },

    // ---- graphics ----
    gfxSetRenderState(state, value) {
      gfx.setRenderState(state, value);
    },
    gfxSetTextureStageState(stage, kind, value) {
      gfx.setTextureStageState(stage, kind, value);
    },
    gfxSetTexture(stage, tex) {
      gfx.setTexture(stage, tex);
    },
    gfxSetTransform(state, ptr) {
      gfx.setTransform(state, ptr);
    },
    gfxSetViewport(x, y, w, h, minZ, maxZ) {
      gfx.setViewport(x, y, w, h, minZ, maxZ);
    },
    gfxGetViewport(out) {
      gfx.getViewport(out);
    },
    gfxSetFvf(fvf) {
      gfx.setFvf(fvf);
    },
    gfxSetStreamSource(vb, stride) {
      gfx.setStreamSource(vb, stride);
    },
    gfxDrawPrimitive(pt, start, count) {
      gfx.drawPrimitive(pt, start, count);
    },
    gfxDrawPrimitiveUp(pt, count, ptr, stride) {
      gfx.drawPrimitiveUp(pt, count, ptr, stride);
    },
    gfxClear(flags, color, z) {
      gfx.clear(flags, color, z);
    },
    gfxBeginScene() {
      gfx.beginScene();
    },
    gfxEndScene() {
      gfx.endScene();
    },
    gfxPresent() {
      return gfx.present();
    },
    gfxReset() {
      return gfx.reset();
    },
    gfxCreateTexture(w, h, levels, format) {
      return gfx.createTexture(w, h, levels, format);
    },
    gfxCreateTextureFromImage(ptr, size, format, colorKey) {
      return gfx.createTextureFromImage(ptr, size, format, colorKey);
    },
    gfxTextureSetAlphaFromImage(tex, ptr, size, colorKey) {
      return gfx.textureSetAlphaFromImage(tex, ptr, size, colorKey);
    },
    gfxTexGetDesc(tex, wPtr, hPtr, fPtr) {
      gfx.texGetDesc(tex, wPtr, hPtr, fPtr);
    },
    gfxCreateSurface(w, h, format, isRT) {
      return gfx.createSurface(w, h, format, isRT);
    },
    gfxCreateVertexBuffer(size, fvf) {
      return gfx.createVertexBuffer(size, fvf);
    },
    gfxVertexBufferUpload(vb, src, size) {
      gfx.vertexBufferUpload(vb, src, size);
    },
    gfxResourceRelease(id) {
      gfx.resourceRelease(id);
    },
    gfxSurfaceLoadImage(surface, data, size, wPtr, hPtr) {
      return gfx.surfaceLoadImage(surface, data, size, wPtr, hPtr);
    },
    gfxBlit(dst, dx, dy, src, sx, sy, w, h) {
      return gfx.blit(dst, dx, dy, src, sx, sy, w, h);
    },
    gfxBackbufferToTexture(tex, x, y, w, h) {
      return gfx.backbufferToTexture(tex, x, y, w, h);
    },
    gfxTextRenderToTexture(tex, x, y, spriteW, spriteH, fontH, fontW, textColor, shadowColor, ptr, len) {
      gfx.textRenderToTexture(tex, x, y, spriteW, spriteH, fontH, fontW, textColor, shadowColor, ptr, len);
    },

    // ---- audio ----
    sndInit() {
      audio.unlock();
    },
    sndWavLoad(ptr, len) {
      return audio.wavLoad(gfx._u8(ptr, len).slice());
    },
    sndWavPlay(id, volume, panning) {
      audio.wavPlay(id, volume, panning);
    },
    sndBgmPlay(id, loopStart) {
      return audio.bgmPlay(id, loopStart);
    },
    sndBgmSetVolume(voice, volume) {
      audio.bgmSetVolume(voice, volume);
    },
    sndBgmStop(voice, fadeSeconds) {
      audio.bgmStop(voice, fadeSeconds);
    },
    sndBgmPause(voice, pause) {
      audio.bgmPause(pause);
    },
    // ---- MIDI (WinMM device and timer) ----
    midiOpen() {
      midi.open();
    },
    midiClose() {
      midi.close();
    },
    midiShortMsg(msg) {
      midi.shortMsg(msg);
    },
    midiLongMsg(ptr, len) {
      midi.longMsg(gfx._u8(ptr, len).slice());
    },
    midiTimerStart(periodMs) {
      midi.timerStart(periodMs);
    },
    midiTimerStop() {
      midi.timerStop();
    },
  };

  return host;
}