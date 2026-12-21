// Boot: wire the JS host, load the WASM module, load the user's game data and
// drive the original 60 Hz loop.

import { createHost } from "./host.js";

const canvas = document.getElementById("game");
const overlay = document.getElementById("overlay");
const input = document.getElementById("data-input");
const status = document.getElementById("data-status");
const errorBox = document.getElementById("error");
const fpsLabel = document.getElementById("fps");
const restartBtn = document.getElementById("restart");
const fullscreenBtn = document.getElementById("fullscreen");

const host = createHost(canvas);
window.TH06Host = host;

let wasm = null;
let running = false;
let frameHandle = 0;
let frames = 0;
let fpsTime = performance.now();

function showError(message) {
  errorBox.textContent = String(message);
  errorBox.classList.remove("hidden");
  overlay.classList.remove("visible");
  console.error(message);
}

function setStatus(text, kind = "") {
  status.textContent = text;
  status.className = "status " + kind;
}

async function bootWasm() {
  try {
    const module = await import("../pkg/th06_web.js");
    wasm = await module.default();
    host.gfx.setMemory(wasm.memory);
    return module;
  } catch (e) {
    showError(
      "Не удалось загрузить WASM-модуль.\n" +
        "Соберите его командой `wasm-pack build --target web --out-dir web/pkg` " +
        "(или возьмите артефакт GitHub Actions).\n\n" +
        e
    );
    return null;
  }
}

async function start(module) {
  if (running) return;
  const rc = module.main_init();
  if (rc !== 0) {
    showError("main_init() завершился с ошибкой " + rc + ". Проверьте данные игры и консоль.");
    return;
  }
  overlay.classList.remove("visible");
  running = true;
  frames = 0;
  fpsTime = performance.now();
  fpsLabel.textContent = "";
  host.audio.unlock();
  frameHandle = requestAnimationFrame(loop);
}

function loop(now) {
  if (!running) return;

  let rc = 0;
  try {
    rc = wasm ? wasm.main_frame() : 0;
  } catch (e) {
    showError(e.stack || e);
    running = false;
    return;
  }

  frames++;
  if (now - fpsTime >= 500) {
    fpsLabel.textContent = ((frames * 1000) / (now - fpsTime)).toFixed(1) + " fps";
    frames = 0;
    fpsTime = now;
  }

  if (rc === 1) {
    running = false;
    stop();
    overlay.classList.add("visible");
    setStatus("Игра завершена.", "ok");
    return;
  }
  if (rc === 2 || rc === -1) {
    running = false;
    showError("Игра завершилась с ошибкой (код " + rc + ").");
    return;
  }
  frameHandle = requestAnimationFrame(loop);
}

function stop() {
  if (frameHandle) cancelAnimationFrame(frameHandle);
  frameHandle = 0;
  try {
    if (wasm && wasm.main_shutdown) wasm.main_shutdown();
  } catch {
    /* ignore */
  }
}

/**
 * Optional zero-click startup: if the site is deployed together with game
 * assets in `gamedata/` (listed in `gamedata/manifest.json`), fetch them into
 * the virtual filesystem. Missing optional files (e.g. `.pos`) are skipped.
 */
async function tryAutoLoad() {
  let manifest;
  try {
    const resp = await fetch("gamedata/manifest.json", { cache: "no-store" });
    if (!resp.ok) return false;
    manifest = await resp.json();
  } catch {
    return false;
  }
  const files = [...(manifest.required || []), ...(manifest.optional || [])];
  if (files.length === 0) return false;

  let loaded = 0;
  let totalBytes = 0;
  for (const path of files) {
    try {
      const url = "gamedata/" + path.split("/").map(encodeURIComponent).join("/");
      const resp = await fetch(url);
      if (!resp.ok) continue;
      const buf = new Uint8Array(await resp.arrayBuffer());
      host.fs.addFile(path, buf);
      loaded++;
      totalBytes += buf.length;
      setStatus(
        `Загрузка данных из gamedata/: ${loaded} файлов (${(totalBytes / 1048576).toFixed(1)} МБ)…`
      );
    } catch {
      /* skip missing / unreadable optional file */
    }
  }
  return host.fs.hasGameData();
}

async function startWithData() {
  setStatus(`Файлов загружено: ${host.fs.list().length}. Запуск…`, "ok");
  if (!wasm) {
    const module = await bootWasm();
    if (!module) return;
    window.__th06module = module;
  }
  await host.audio.unlock();
  setTimeout(() => start(window.__th06module), 50);
}

window.addEventListener("beforeunload", () => {
  if (running) stop();
});

input.addEventListener("change", async () => {
  const files = input.files;
  if (!files || files.length === 0) return;
  setStatus("Чтение файлов…");
  try {
    await host.fs.loadDirectory(files, (done, total) => {
      if (done % 50 === 0 || done === total) setStatus(`Загружено ${done} / ${total} файлов…`);
    });
  } catch (e) {
    setStatus("Ошибка чтения файлов: " + e, "bad");
    return;
  }
  if (!host.fs.hasGameData()) {
    setStatus(
      "Не найдены KOUMAKYO_IN.dat и KOUMAKYO_MD.dat (или 紅魔郷IN.dat / 紅魔郷MD.dat). " +
        "Выберите корневую папку игры, где лежат эти файлы.",
      "bad"
    );
    return;
  }
  await startWithData();
});

restartBtn.addEventListener("click", () => {
  if (running) stop();
  location.reload();
});

fullscreenBtn.addEventListener("click", () => {
  const stage = document.getElementById("stage");
  if (!document.fullscreenElement) {
    stage.requestFullscreen?.();
  } else {
    document.exitFullscreen?.();
  }
});

// Unlock audio on the first gesture, as required by browsers.
const unlock = () => host.audio.unlock();
window.addEventListener("pointerdown", unlock, { once: true });
window.addEventListener("keydown", unlock, { once: true });

setStatus("Ожидание данных игры…");

// Try the bundled `gamedata/` folder first; fall back to the folder picker.
(async () => {
  const ok = await tryAutoLoad();
  if (ok) {
    await startWithData();
  } else {
    setStatus("Данные в gamedata/ не найдены — выберите папку игры вручную.");
  }
})();