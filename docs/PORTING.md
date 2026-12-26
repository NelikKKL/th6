# TH06 → Rust/WASM — единый документ по порту

Этот файл — главный документ проекта. Здесь: цель, архитектура, правила
перевода, карта модулей и их статус, API фундамента, инструкции по сборке и
протокол работы субагентов.

## 1. Цель

Перевести C++ декомпиляцию **Touhou 6 ~ the Embodiment of Scarlet Devil**
(каталог `../th6/th06-master`) на Rust и собрать её для браузера
(WebAssembly). Оригинальные имена файлов, структур, полей, глобальных
переменных и функций сохраняются, чтобы код можно было построчно сверять с
C++.

- Целевая версия игры: **1.02h** (`BuildVersion::BUILD_VERSION_102H = 0x1028`,
  `GAME_VERSION = 0x102`).
- Исходники игры (`.dat`, текстуры, музыка) **не входят** в репозиторий:
  пользователь загружает их в браузере (см. `web/README.md`).
- Всё, что относится к веб-обвязке, лежит в `web/`. Rust-код — в `src/`.

## 2. Структура репозитория

```
th06-web/
  Cargo.toml            # crate th06_web, cdylib+rlib, wasm-bindgen
  src/                  # порт C++ (одна .rs на пару .cpp+.hpp)
    lib.rs              # корень crate: список модулей, wasm-экспорт, th_fmt!
    BuildVersion.rs     # BuildVersion.hpp
    decomp.rs           # decomp.hpp (BOOL, HRESULT, ZUN_* макросы)
    ZunResult.rs        # ZunResult.hpp
    ZunColor.rs         # ZunColor.hpp
    ZunMath.rs          # ZunMath.hpp
    ZunTimer.rs         # ZunTimer.hpp
    dx.rs               # эмуляция нужного подмножества Direct3D 8 / D3DX8
    host.rs             # граница Rust <-> JS (TH06Host), нативные заглушки
    DebugPrint.rs       # DebugPrint (через host::log)
    i18n.rs             # сгенерирован из i18n.tpl (tools/gen_i18n.py)
    Chain.rs            # Chain.hpp (calc/draw цепочки)
    Global.rs           # Global.hpp/.cpp (файлы, ошибки, RNG, ввод, память)
    pbg3/               # pbg3/*.hpp/.cpp (архивы .dat)
    Supervisor.rs       # Supervisor.hpp/.cpp
    AnmManager.rs       # AnmManager.hpp + AnmVm.hpp + AnmIdx.hpp + .cpp
    TextHelper.rs       # TextHelper.hpp/.cpp
    ...                 # игровые модули, см. таблицу ниже
  web/                  # HTML/CSS/JS-обвязка, WebGL2-рендерер, WebAudio, ввод
  docs/PORTING.md       # этот файл
  tools/check_playground.py  # проверка компиляции без локального Rust
  tools/gen_i18n.py     # генератор src/i18n.rs
  .github/workflows/ci.yml   # GitHub Actions: тесты + wasm-сборка
```

## 3. Правила перевода (конвенции)

1. **Один `.rs` на пару `.cpp` + `.hpp`.** `AnmManager.cpp` + `AnmManager.hpp`
   → `src/AnmManager.rs`. Заголовочные-only файлы (`AnmVm.hpp`, `AnmIdx.hpp`)
   вливаются в соответствующий `.rs`.
2. **Имена сохраняются**: `struct AnmVm`, `vm.pos.x`, `g_AnmManager`,
   `AnmManager_RegisterChain`, `ANM_OPCODE_SET_SPRITE`. Rust-идиомы не
   навязываются: это транслитерация, а не редизайн.
3. **Типы**: `i32/u32/u16/u8/f32`, `BOOL = i32`, `TRUE = 1`, `FALSE = 0`,
   `HRESULT = i32`.
4. **Глобалы**: `pub static mut g_X: T = ...;` (crate включает
   `#![allow(static_mut_refs)]`). Доступ — в `unsafe`.
5. **Указатели**: сырые `*mut T` / `*const T`, `null_mut()`, `Box::into_raw`,
   `Box::from_raw` для объектов, которыми владеет игра.
6. **Строки**: C++ `const char*` в игровых данных → `&str`; если параметр
   может быть NULL (например `SaveReplay`) → `Option<&str>`. Форматирование
   локализованных сообщений — `crate::th_fmt!(TH_ERR_..., arg)` (в i18n
   строки используют `{}` вместо `%s/%d`).
7. **Колбэки цепочек**: `unsafe extern "C" fn(arg: *mut c_void) -> i32`,
   внутри `let s = arg as *mut Supervisor;`. Регистрация:
   `g_FuncChain.CreateElem(Some(f))`, затем `AddToCalcChain/AddToDrawChain`.
8. **Модули** объявляются в `src/lib.rs` только через
   `#[path = "Имя.rs"] mod Имя;` — это сохраняет регистр имён файлов.
9. **Никаких новых зависимостей** кроме `wasm-bindgen` (и только под
   `cfg(target_arch = "wasm32")`). Всё, что нужно от браузера, идёт через
   `host.rs`.
10. **Ошибки/логи**: `g_GameErrorContext.Log(&str)` / `.Fatal(&str)` /
    `.Flush()`. Параметризованные строки — через `th_fmt!`.

## 4. Архитектура веб-версии

```
web/js/main.js ──► wasm (main_init / main_frame / main_shutdown)
     │                    │
     │                    ├─ Supervisor: состояния игры, конфиг, архивы
     │                    ├─ Chain: calc/draw цепочки (как в оригинале)
     │                    └─ host.rs ──► JS TH06Host
     ├─ gfx.js   (WebGL2: эмуляция fixed-function D3D8)
     ├─ audio.js (WebAudio: WAV SFX, BGM с loop_start/fade)
     ├─ midi*.js (таймер и устройство MIDI, GM-синтезатор в AudioWorklet)
     ├─ input.js (клавиатура/геймпад → битовая маска как DirectInput)
     └─ fs.js    (виртуальная ФС: файлы пользователя, th06.cfg, реплеи)
```

`host.rs` объявляет JS-объект `TH06Host` (`#[wasm_bindgen(js_namespace =
TH06Host)]`). На native-сборке (тесты, Playground) используются заглушки,
поэтому crate компилируется и без браузера.

### Границы host API (кратко)

- `log`, `log_debug`, `time_ms`
- `fs_open/fs_len/fs_read/fs_close/fs_exists/fs_write`
- `input_buttons`
- `host_gfx_*`: render state, texture stage state, texture/transform/viewport,
  FVF, stream source, draw, clear, scene, present/reset, texture/surface/VB
  создание, upload, release, blit, backbuffer→texture, текст в текстуру
- `snd_*`: инициализация, WAV-загрузка/проигрывание, BGM (loop/fade)
- `midi_*`: MIDI-устройство (short/long сообщения) и периодический таймер;
  таймер вызывает wasm-экспорт `main_midi_timer`

Полные сигнатуры — в `src/host.rs`; JS-реализация — `web/js/*.js`.

### Рендерер

`web/js/gfx.js` реализует подмножество D3D8, которое использует игра:

- FVF: `XYZRHW`, `XYZ`, `DIFFUSE`, `TEX1` (2 float UV);
- texture stage 0: `COLOROP` = `MODULATE`/`ADD`/`SELECTARG1`,
  `COLORARG1/2` = `TEXTURE`/`TFACTOR`/`DIFFUSE`, alpha-op аналогично;
- табличный линейный туман (по W при перспективной проекции, как в D3D8),
  flat/Gouraud shading;
- форматы текстур `A8R8G8B8`, `X8R8G8B8`, `A4R4G4B4`, `A1R5G5B5`,
  `X1R5G5B5`, `R5G6B5` (16-битные хранятся как 16-битные текстуры WebGL2);
- blend: `SRCALPHA/INVSRCALPHA`, `ONE/ONE`; alpha test; Z-тест `LESSEQUAL`
  и Z-write;
- `D3DTTFF_COUNT2` + `D3DTS_TEXTURE0` (текстурная матрица для 3D-спрайтов);
- render targets/сурфейсы, `CopyRects`-эквивалент (blit), копирование
  backbuffer → texture, `Clear`;
- DrawPrimitive из vertex buffer и DrawPrimitiveUP.

## 5. Статус модулей

Обозначения: **готово** — полный порт; **в работе** — портируется; **каркас** —
сигнатуры/константы без тел; **заглушка** — временная пустышка.

| C++ | Rust | Статус |
|---|---|---|
| BuildVersion.hpp | BuildVersion.rs | готово |
| decomp.hpp | decomp.rs | готово |
| ZunResult.hpp | ZunResult.rs | готово |
| ZunColor.hpp | ZunColor.rs | готово |
| ZunMath.hpp | ZunMath.rs | готово |
| ZunTimer.hpp | ZunTimer.rs | готово |
| d3d8/d3dx8 (подмножество) | dx.rs | готово |
| (веб-граница) | host.rs | готово |
| DebugPrint.cpp | DebugPrint.rs | готово |
| i18n.tpl | i18n.rs | готово (генератор) |
| Chain.hpp/.cpp | Chain.rs | готово |
| Global.hpp/.cpp | Global.rs | готово |
| pbg3/* | pbg3/*.rs | готово |
| Supervisor.hpp/.cpp | Supervisor.rs | готово |
| AnmManager+AnmVm+AnmIdx | AnmManager.rs + AnmIdx.rs | готово |
| TextHelper.hpp/.cpp | TextHelper.rs | готово |
| SoundPlayer.hpp/.cpp | SoundPlayer.rs | готово |
| MidiOutput+MidiSub+zwave | MidiOutput.rs + zwave.rs | готово |
| ReplayData/ReplayManager | ReplayData.rs, ReplayManager.rs | готово |
| Stage | Stage.rs | готово |
| Player | Player.rs | готово |
| BulletData/BulletManager | BulletData.rs, BulletManager.rs | готово |
| Enemy/EnemyEclInstr/EnemyManager | Enemy*.rs | готово |
| EclManager | EclManager.rs | готово |
| ItemManager | ItemManager.rs | готово |
| Effect/EffectManager | Effect.rs, EffectManager.rs | готово |
| BombData | BombData.rs | готово |
| AsciiManager | AsciiManager.rs | готово |
| Gui | Gui.rs | готово |
| ScreenEffect | ScreenEffect.rs | готово |
| GameManager | GameManager.rs | готово |
| MainMenu | MainMenu.rs | готово |
| ResultScreen | ResultScreen.rs | готово |
| Ending | Ending.rs | готово |
| MusicRoom | MusicRoom.rs | готово |
| main.cpp | main.rs | готово |
| (веб) | web/* | готово |

## 6. API фундамента, на который опираются все модули

### `crate::dx`

- `dx::dev() -> &'static D3DDevice8` — устройство; методы:
  `SetRenderState`, `SetTextureStageState`, `SetTexture`, `SetTransform`,
  `SetViewport`, `GetViewport`, `SetVertexShader`, `SetStreamSource`,
  `DrawPrimitive`, `DrawPrimitiveUP`, `Clear`, `BeginScene`, `EndScene`,
  `Present`, `Reset`, `TestCooperativeLevel`, `ResourceManagerDiscardBytes`,
  `CreateImageSurface`, `CreateRenderTarget`, `CreateVertexBuffer`,
  `ReleaseResource`.
- `dx::device() -> LPDIRECT3DDEVICE8` (сырой указатель), `dx::d3d()`.
- Свободные функции: `D3DXCreateTexture`, `create_texture_from_memory`,
  `TextureGetLevelDesc`, `surface_load_image`, `surface_blit`,
  `backbuffer_to_texture`, `release_resource`, `vertex_buffer_upload`,
  `Direct3DCreate8`, `D3DXMatrix*`, `D3DXVec3*`.
- Типы-хендлы: `LPDIRECT3DTEXTURE8 = u32`, `LPDIRECT3DSURFACE8 = u32`,
  `LPDIRECT3DVERTEXBUFFER8 = u32` (0 = NULL). `D3DXMATRIX`, `D3DXVECTOR3`,
  `D3DVIEWPORT8`, `D3DPRESENT_PARAMETERS`, `D3DXIMAGE_INFO`, `D3DCAPS8`.
- Макрос `SAFE_RELEASE_ID!` для хендлов.

### `crate::Global`

- `FileSystem::OpenPath(path: &str, isExternalResource: BOOL) -> *mut u8`
  (размер — `g_ReadFileSize`), `OpenExternal`, `WriteDataToFile`.
- `ZUN_ALLOC(size) -> *mut u8`, `ZUN_FREE(ptr)`.
- `g_GameErrorContext.Log/Fatal/Flush`.
- `g_Rng` (`GetRandomU16`, `GetRandomU16InRange`, ...).
- `g_ControllerMapping`, `IS_PRESSED/WAS_PRESSED/WAS_PRESSED_REPEATING`.
- `ReduceAngleAdd`, `ReduceAngle`, `RotatePoint`.

### `crate::Chain`

`g_FuncChain.CreateElem(Some(cb))`, `AddToCalcChain(elem, prio)`,
`AddToDrawChain`, `Cut`, `Release`; `ChainCallbackResult`
(`CONTINUE=0`, `EXIT_GAME_SUCCESS=-1`? — см. `Chain.rs`), приоритеты
`TH_CHAIN_PRIO_*`.

### `crate::AnmManager`

`g_AnmManager: *mut AnmManager`; `AnmVm` (все поля публичные),
`AnmManager::{LoadAnm, UnloadAnm, SetAndExecuteScript, SetNewScript,
SetNewSprite, SetScript, SetSprite, RunAnm, Draw2D, Draw2DRotated,
Draw2DSmooth, Draw3D, Draw3DRotated, LoadSurface, UnloadSurface,
CopySurfaceToBackBuffer, LoadTexture, UnloadTexture, CreateEmptyTexture,
SetupVertexBuffer, ReleaseVertexBuffer, Clear*}`.

## 7. Сборка

### GitHub Actions (основной путь)

`.github/workflows/ci.yml`:

1. `cargo test` на нативном таргете (юнит-тесты фундамента).
2. Установка `wasm-pack`, сборка:
   `wasm-pack build --target web --out-dir web/pkg`.
3. Публикация `web/` + `web/pkg/` как артефакта (опционально — GitHub Pages).

### Локально без установки Rust

`python tools/check_playground.py` собирает все `#[path]`-модули в один файл
и отправляет его в Rust Playground API (`play.rust-lang.org`). Это проверка
**компиляции**, не запуск игры. Полезные флаги:

- `--filter Имя.rs` — показывать ошибки только в этом файле;
- `--tests` — запустить `#[cfg(test)]`-тесты на Playground;
- `--out bundle.rs` — сохранить собранный файл.

### Запуск игры

1. Скачать `web/` (или артефакт CI) и открыть через любой статический сервер
   (например `python -m http.server` в корне `th06-web/web`) — из-за
   ES-модулей `file://` не подходит.
2. В браузере указать корневую папку с данными игры (`KOUMAKYO_IN.dat`,
   `KOUMAKYO_MD.dat`, `KOUMAKYO_ST.dat`, `KOUMAKYO_TL.dat`, `KOUMAKYO_CM.dat`,
   `KOUMAKYO_ED.dat`, `bgm/th06_*.wav`; японские `紅魔郷*.dat` принимаются как
   алиасы) — они читаются через `<input type=file webkitdirectory>`. Если же
   файлы лежат в `gamedata/` рядом с `index.html` и описаны в
   `gamedata/manifest.json`, страница загружает их автоматически при открытии.
3. Данные не загружаются на сервер: всё выполняется локально.

## 8. Протокол субагентов

Каждый субагент получает **одну цель — переписать код** своего набора
модулей.

Обязательно:

1. Прочитать оригинальные `.cpp`/`.hpp` в
   `D:\opencode\Проект\th6\th06-master\src` (и `src\pbg3`).
2. Писать только в свои файлы из задания. **Не редактировать** `src/lib.rs`,
   `src/dx.rs`, `src/host.rs`, `src/Global.rs`, `src/Chain.rs`,
   `src/ZunTimer.rs`, `src/AnmManager.rs`, `src/Supervisor.rs`, `src/main.rs`
   и файлы других субагентов.
3. Сохранять имена и сигнатуры; сохранять уже существующие публичные
   функции-заглушки (их вызывают другие модули).
4. Использовать API фундамента (раздел 6), не добавлять зависимостей.
5. Проверять компиляцию:
   `python tools\check_playground.py --filter <СвойФайл.rs>`.
   Ошибки в чужих файлах игнорировать (они ещё в работе).
6. В конце отчитаться: какие файлы готовы, что осталось заглушено, статус
   компиляции своих файлов.

## 9. Журнал работ

- 2026-12-21: создан crate, фундамент (BuildVersion, decomp, ZunResult,
  ZunColor, ZunMath, dx, host, DebugPrint, i18n, Chain, Global, ZunTimer),
  `Supervisor.rs`, `AnmIdx.rs`, типы `AnmManager`/`AnmVm`; налажена
  Playground-проверка; создан этот документ и каркас CI.
- 2026-12-21 (продолжение): полностью портированы `AnmManager.cpp`,
  `TextHelper.cpp`, `main.cpp`; субагентами портированы `pbg3/*`,
  `SoundPlayer`/`MidiOutput`/`zwave`, `ReplayData`/`ReplayManager`/`Stage`/
  `ScreenEffect`, `BulletData`/`BulletManager`/`ItemManager`/`Effect`/
  `EffectManager`, `Enemy`/`EnemyEclInstr`/`EnemyManager`/`EclManager`,
  `Player`/`BombData`, `AsciiManager`/`Gui`/`GameManager`, `MainMenu`/
  `MusicRoom`, `ResultScreen`/`Ending`.
- Написана веб-обвязка `web/` (WebGL2-рендерер, WebAudio, ввод, виртуальная
  ФС, загрузка папки с данными игры).
- Весь crate проходит проверку компиляции через Playground
  (`python tools/check_playground.py`) и 7 юнит-тестов фундамента
  (`--tests`). Проверка выполняется на сжатом бандле (`squeeze` в
  `tools/check_playground.py`), т.к. Playground ограничивает размер запроса и
  объём stderr.

- 2026-12-21 (веб-отладка): после первого запуска в браузере исправлены:
  проверка результата `RunCalcChain` в `main.rs` (игра завершалась на 1-м
  кадре из-за совпадения числа задач с константой), `DrawSprite` (округление
  вершин сплющивало 2D-квады — не рисовались пункты меню и FPS-счётчик),
  рендерер (`D3DTS_TEXTURE0` с w=1, ориентация текстур, аргументы
  texture stage, альфа-канал из масок, отложенные блиты освобождённых
  поверхностей). Проверено в headless Edge: титульный экран, меню и экран
  выбора сложности отрисовываются корректно.

- 2026-12-21 (геймплей): исправлена отрисовка HUD — текстурная матрица
  теперь применяется только к `XYZ`-вершинам (2D-спрайты больше не
  используют устаревшую матрицу от 3D-спрайтов), включён
  `preserveDrawingBuffer` (оригинал не очищает backbuffer и рисует HUD
  инкрементально), увеличен `forceRedrawFrames` на старте стадии, чтобы
  панель HUD перекрывала призрак логотипа загрузки. Проверено: стадия 1,
  игрок, враги, пули, HUD и счётчики отрисовываются корректно.

- 2026-12-22 (текст и диалоги): `TextHelper_RenderTextToTexture` теперь
  игнорирует альфа-байт `D3DCOLOR` (как GDI `SetTextColor`/`InvertAlpha`),
  использует порядок каналов COLORREF (BGR), рисует тень по условию
  оригинала и рендерит шрифт в 2x с уменьшением, как GDI + D3DX; строка
  очищается перед перерисовкой. Добавлен компактный декодер Shift-JIS
  (`src/sjis.rs`, таблица JIS X 0208): имена стадий/песен, реплики диалогов,
  названия заклинаний, комментарии Music Room и текст концовок переводятся
  в UTF-8 до передачи в Canvas, ширина текста считается по «полуширинным»
  единицам SJIS. Проверено: заголовок стадии, название песни, диалоги с
  портретами, имя заклинания и бомбы отображаются корректно.

- 2026-12-22 (глубина/обрезка): WebGL-рендерер теперь применяет
  `viewport.MinZ..MaxZ` через `gl.depthRange` (как D3D8). Оригинал рисует
  фон стадии в диапазоне глубины 0.5..1.0, а игровые объекты (игрок, враги,
  пули, спрайты) — в 0.0..0.5; без этого фоновые квады местами перекрывали
  игровые объекты («поля обрезки»). Также проверены все 4 типа выстрелов
  (Рейму A/B, Мариса A/B), бомбы, HUD и враги.

- 2026-12-22 (музыка): исправлена гонка при запуске BGM в WebAudio —
  `snd_bgm_play` вызывается сразу после `snd_wav_load`, когда
  `decodeAudioData` ещё не завершён; теперь голос BGM создаётся сразу и
  запускается по готовности буфера. Циклы `.pos` читаются из внешней ФС или
  из архива `KOUMAKYO_MD.dat`, смещение корректируется на размер кадра
  (16-бит стерео). Проверено: BGM стадии играет и зацикливается.

- 2026-12-22 (режим MIDI): `MidiOutput::ReadHostFileZun` теперь при
  отсутствии `.mid` во внешней ФС читает его из архива `KOUMAKYO_MD.dat`
  (там лежат оригинальные MIDI-файлы). В браузере нет MIDI-синтезатора,
  поэтому `audio.musicPlay` для `*.mid` всегда выбирает одноимённый
  `*.wav` из `gamedata/bgm/` и проигрывает его с циклом. Проверено в режиме
  MIDI: музыкант меню/стадии играет, SFX работают.

- 2026-12-22 (концовки/титры): исправлена отрисовка концовок и staff
  roll. `_blitRec`/`surface_blit` теперь работают в координатах целевой
  поверхности и сами выставляют `gl.viewport` (как `CopyRects`/
  `D3DXLoadSurfaceFromSurface`, игнорируя D3D-вьюпорт); `XYZRHW`-вершины
  сдвигаются на полпикселя под центры пикселей OpenGL, чтобы 1:1 спрайты
  (текст титров) оставались чёткими. Проверено: бейд-эндинг N2 (end10b.end, Reimu/Marisa),
  текстовые страницы, фон и прокрутка staff00.end с титрами отображаются
  корректно. Дополнительно проверены все остальные концовки: Reimu A/B
  (`end00.end`, `end01.end`, фоны `end00`–`end06`, `ENDING No. 3/4`),
  Marisa A/B (`end10.end`, `end11.end`, фоны `end07`–`end13`, `ENDING No.
  5/6`), оба плохих эндинга (`end00b.end`, `end10b.end`, `ENDING No. 1/2`),
  а также полный staff roll с текстурами `staff01`–`staff03` и переход на
  Result Screen.

- 2026-12-23 (HUD/вьюпорт): возвращена обрезка `XYZRHW`-примитивов текущим
  D3D-вьюпортом (как в D3D8). После патча концовок `XYZRHW` рисовались поверх
  всего canvas, поэтому спрайты игрового поля у края (игрок, предметы, пули,
  эффекты) залезали на рамку/HUD, а в демо-режиме и при касании края
  интерфейс рассыпался на фрагменты чужих текстур. Теперь шейдер пересчитывает
  `XYZRHW` относительно прямоугольника вьюпорта и включает `gl.viewport`
  текущего вьюпорта; полпиксельный сдвиг сохранён. Портреты/титры концовок
  по-прежнему рисуются в полный экран, т.к. к началу концовки вьюпорт уже
  `640x480`. Проверено в браузере OpenCode: стадия 1, игрок у нижнего/правого
  края, рамка и HUD чистые, артефакты не появляются.

- 2026-12-23 (экран победы в уровне): исправлен `ColorKey` при загрузке
  текстур. D3DX8 считает `ColorKey == 0` отключённым («нет цветового ключа»),
  а порт трактовал 0 как чёрный ключ и делал все чисто-чёрные пиксели
  прозрачными. Из-за этого `loading.png` (экран «Stage Clear», формат без
  альфы) просвечивал, и сквозь его тёмные области были видны спрайты игрока,
  опций и предметов с уровня (те самые фиолетово-серые фрагменты), а также
  портились другие текстуры без альфа-маски (`eff0x`, `stg2bg`, `stg6bg`).
  Теперь ключ применяется только при `ColorKey != 0` (чёрный ключ
  `0xff000000` используется в `ascii.anm`, `asciis.anm`, `result01/02.anm`).
  Проверено на экране Stage Clear: фон непрозрачный, спрайты уровня не
  проступают.

- 2026-12-23 (мидбосс 2-го уровня / ECL): исправлен `EclGetVarFloat`. В
  оригинале `i32 varId = *eclVarId;` — это преобразование значения `f32` в
  `i32`, а в порте было побитовое перечитывание (`*(eclVarId as *const i32)`).
  Ссылки на float-переменные в ECL закодированы как float-значение номера
  переменной (например, `-10005.0f` = `ECL_VAR_F0`), поэтому порт их не
  распознавал и подставлял само число: у мидбосса 2-го уровня (субрутина 20,
  routines 17/19) `MOVE_POSITION (F0, 96, 0)` отправлял врага в
  `x = -10005`, тот вылетал за границы и удалялся — визуально «мидбосс
  исчезал» после первой атаки. Также портились скорости/углы пуль и
  интерполяции, заданные через float-переменные. Теперь используется
  `*eclVarId as i32`. Проверено: мидбосс 2-го уровня после атаки
  телепортируется в допустимую позицию (например, x=261/161) и продолжает
  цикл атак; мидбоссы уровней 1, 3, 5, 6 и Extra также остаются на месте,
  атакуют и перемещаются (проверено через временные debug-хуки, удалены).

- 2026-12-24 (туман и 16-битные текстуры): `gfx.js` эмулирует `D3DRS_FOG*`
  и `D3DRS_SHADEMODE`, создаёт текстуры в запрошенном формате (включая
  `force16bitColorMode`), `TextureGetLevelDesc` возвращает настоящий формат.
  Исправлено: копия backbuffer в 32-битную текстуру падала с
  `INVALID_OPERATION`. Отключение ключа при `ColorKey = 0` (запись выше)
  сохранено. Проверено пиксельными тестами в headless Chromium; с данными игры
  и WASM-сборкой не запускалось.

- 2026-12-24 (MIDI): вместо подмены WAV-треками работает полный MIDI-путь:
  `MidiOutput` тикает раз в 1 мс и шлёт short/SysEx-сообщения в синтезатор;
  громкость, fade и петли (CC2/CC4) выполняет порт оригинального секвенсора.
  Синтезатор проверен в Node и Chromium, загрузчик SF2 сверен с FluidSynth
  на TimGM6mb. Rust-изменения не компилировались (нет тулчейна и сети).

- 2026-12-26 (фон 3-го уровня / жёлтые сферы): в `gfx.js` исправлена
  глубина для `XYZRHW`-вершин. `gl.depthRange(MinZ, MaxZ)` теперь
  применяется только к `XYZ`-вершинам (как viewport transform в D3D8), а
  для `XYZRHW` depth range равен `[0, 1]`: их `z` — уже готовое значение
  z-буфера (в шейдере `z*2-1`). Раньше фон 3-го уровня рисовался с
  `MinZ=0.5, MaxZ=1.0`, и z билбордов (сферы, `AnmAutoRotate_Billboard` →
  `Draw2DSmooth`) повторно отображался в `[0.5, 1.0]`: сферы оказывались
  глубже стены (0.93 против 0.89) и отсекались по z-тесту, поэтому были видны
  только кольца (`Draw3DRotated`, `XYZ`-путь). Проверено A/B на Stage 3 в
  headless Edge (временные debug-хуки перехода к концу таймлайна фона
  удалены). Заодно закоммичены правки пользователя: масштабирование при
  копировании backbuffer в текстуру паузы (`blitFramebuffer` с `LINEAR`) и
  перезапуск `main_init` при `RENDER_RESULT_EXIT_ERROR`.

## 10. Известные ограничения и отступления от оригинала

- **Нет локального тулчейна**: `cargo test`/`wasm-pack` здесь не запускались;
  компиляция проверена только через Rust Playground (native-профиль,
  `target_arch != wasm32`). WASM-сборка и запуск в браузере требуют проверки
  в GitHub Actions / локально.
- **GDI/DirectInput/DirectSound/WinMM** заменены хостом: текст рисуется
  Canvas 2D, ввод идёт из `web/js/input.js`, звук — WebAudio, MIDI —
  `host::midi_*`; соответствующие Win32-ветки в коде отсутствуют.
- **MIDI**: секвенсор (`MidiOutput.rs`) повторяет оригинал, а вместо
  системного синтезатора Windows играет `web/js/midi-synth.js`. Тембры
  зависят от банка: `*.sf2` из папки игры или встроенный упрощённый набор.
  Из SF2 не поддерживаются LFO и произвольные модуляторы. Нужен AudioWorklet
  (https или localhost).
- **`TextHelper_RenderTextToTexture`** сохраняет причудливый порядок
  параметров оригинала (`fontHeight, fontWidth`).
- **`CopySurfaceToBackBuffer`**: в C++ две перегрузки; в Rust 5-аргументная
  осталась `CopySurfaceToBackBuffer`, 7-аргументная называется
  `CopySurfaceToBackBufferRect`.
- **Вариативные `DrawTextToTexture*`** принимают уже отформатированную `&str`.
- **Рендерер**: туман только линейный табличный (`EXP`/`EXP2` игра не
  использует). Back buffer и сурфейсы всегда 32-битные: порт форсирует
  оконный режим, а там оригинал берёт формат рабочего стола. `Clear` очищает
  весь буфер, а не только вьюпорт. `MinZ..MaxZ` вьюпорта применяются через
  `gl.depthRange` только к `XYZ`-вершинам; для `XYZRHW` (z — готовое
  значение z-буфера в [0,1], как в D3D8) depth range принудительно [0,1].
  Texture stage 0 поддерживает
  `MODULATE`/`ADD`/`SELECTARG1` и аргументы `TEXTURE`/`DIFFUSE`/`TFACTOR`.
  `BackBufferToTexture` использует `blitFramebuffer` и флаг `flipSample`.
  `XYZRHW`-вершины, как и в D3D8, обрезаются текущим вьюпортом (игровое поле
  `32,16,384x448` или весь экран `640x480` для HUD/концовок) и сдвигаются на
  +0.5 px под пиксельные центры OpenGL; блиты поверхностей от вьюпорта не
  зависят. `ColorKey` из `.anm` применяется как в D3DX8: `0` — ключ
  отключён, иначе пиксели цвета ключа получают альфу 0.
- **Текст**: GDI-рендеринг заменён Canvas 2D (шрифт `MS Gothic`, 2x
  суперсэмплинг, цвета в порядке COLORREF); Shift-JIS декодируется в Rust
  (`src/sjis.rs`, только JIS X 0208 + полуширинная катакана).
- **Виртуальная ФС**: нет листинга каталогов (`th6_ud*.rpy` в MainMenu),
  `_mkdir` — no-op, дата в реплеях/результатах фиксированная; `th06.cfg`,
  реплеи и `log.txt` хранятся в памяти + `localStorage`.
- **pbg3**: `LoadR` (Win32 RCDATA) — заглушка; `FileAbstraction` буферизует
  файл в памяти (нет seek/delete в host API).
- **`PlaySoundId`** принимает один аргумент (в C++ второй имел значение по
  умолчанию 0).
- **`GameMain_Frame`** возвращает 0/1/2 (keep running / exit success / exit
  error); см. `main.rs`, `lib.rs`, `web/js/main.js`.
- **Игровые данные** отсутствуют; без них запуск в браузере невозможен.