// Boot: wire the JS host, load the WASM module, load the user's game data and
// drive the original 60 Hz loop.

import { createHost } from "./host.js";

const canvas = document.getElementById("game");
const loadButton = document.getElementById("load");
const input = document.getElementById("data-input");
const status = document.getElementById("status");

const host = createHost(canvas);
window.TH06Host = host;

let wasm = null;
let running = false;
let frameHandle = 0;

function setStatus(text, kind = "") {
  status.textContent = text;
  status.className = kind;
}

function showError(message) {
  setStatus(String(message), "bad");
  console.error(message);
}

async function bootWasm() {
  try {
    const module = await import("../pkg/th06_web.js");
    wasm = await module.default();
    host.gfx.setMemory(wasm.memory);
    host.midi.tick = () => wasm.main_midi_timer();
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
  loadButton.hidden = true;
  setStatus("");
  running = true;
  host.audio.unlock();
  frameHandle = requestAnimationFrame(loop);
}

function loop() {
  if (!running) return;

  let rc = 0;
  try {
    rc = wasm ? wasm.main_frame() : 0;
    // RENDER_RESULT_EXIT_ERROR is how the original asks for a restart (Options
    // changed the color mode, screen mode or frameskip): WinMain tears down and
    // does `goto restart`.
    if (rc === 2) {
      wasm.main_shutdown();
      rc = wasm.main_init() === 0 ? 0 : -1;
    }
  } catch (e) {
    showError(e.stack || e);
    running = false;
    host.midi.halt();
    return;
  }

  if (rc === 1) {
    running = false;
    stop();
    loadButton.hidden = false;
    setStatus("Игра завершена.");
    return;
  }
  if (rc === -1) {
    running = false;
    host.midi.halt();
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
  loadButton.hidden = true;
  setStatus("Запуск…");
  if (!wasm) {
    const module = await bootWasm();
    if (!module) return;
    window.__th06module = module;
  }
  // Not awaited: without a click or key press this promise stays pending, and
  // auto-loaded data must start the game anyway. Sound follows the first input.
  host.audio.unlock();
  setTimeout(() => start(window.__th06module), 50);
}

window.addEventListener("beforeunload", () => {
  if (running) stop();
});

input.addEventListener("change", async () => {
  const files = input.files;
  if (!files || files.length === 0) return;
  loadButton.hidden = true;
  setStatus("Чтение файлов…");
  try {
    await host.fs.loadDirectory(files, (done, total) => {
      if (done % 50 === 0 || done === total) setStatus(`Загружено ${done} / ${total} файлов…`);
    });
  } catch (e) {
    setStatus("Ошибка чтения файлов: " + e, "bad");
    loadButton.hidden = false;
    return;
  }
  if (!host.fs.hasGameData()) {
    setStatus(
      "Не найдены KOUMAKYO_IN.dat и KOUMAKYO_MD.dat (или 紅魔郷IN.dat / 紅魔郷MD.dat). " +
        "Выберите корневую папку игры, где лежат эти файлы.",
      "bad"
    );
    loadButton.hidden = false;
    return;
  }
  await startWithData();
});

loadButton.addEventListener("click", () => {
  input.value = ""; // so that picking the same folder again fires "change"
  input.click();
});

canvas.addEventListener("dblclick", () => canvas.requestFullscreen?.());

// Browsers allow sound only after a click or a key press. Not `once`: some
// keys (Esc) do not count, so keep trying.
const unlock = () => host.audio.unlock();
window.addEventListener("pointerdown", unlock);
window.addEventListener("keydown", unlock);

// Try the bundled `gamedata/` folder first; fall back to the folder picker.
(async () => {
  const ok = await tryAutoLoad();
  if (ok) {
    await startWithData();
  } else {
    setStatus("");
    loadButton.hidden = false;
  }
})();