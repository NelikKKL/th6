# web/ — браузерная обвязка

Всё, что относится к запуску порта в браузере, лежит здесь.

```
web/
  index.html          страница: кадр игры и кнопка выбора папки (стили внутри)
  js/main.js          загрузка WASM, выбор данных, цикл requestAnimationFrame
  js/host.js          объект TH06Host (импортируется из src/host.rs)
  js/fs.js            виртуальная ФС + localStorage для th06.cfg/реплеев
  js/input.js         клавиатура/геймпад -> битовая маска кнопок
  js/audio.js         WebAudio: WAV-эффекты, BGM с loopStart и fade
  js/midi.js          MIDI-таймер и устройство (host::midi_*)
  js/midi-synth.js    GM-синтезатор (AudioWorklet)
  js/midi-bank.js     банк инструментов: SoundFont .sf2 или встроенный
  js/gfx.js           WebGL2-эмуляция подмножества Direct3D 8
  pkg/                результат `wasm-pack build --target web --out-dir web/pkg`
  gamedata/           пользовательские данные игры (в git не попадают)
```

## Сборка

```bash
rustup target add wasm32-unknown-unknown
wasm-pack build --target web --out-dir web/pkg --release
```

`web/pkg` создаётся автоматически и в репозиторий не коммитится. CI
(`.github/workflows/ci.yml`) собирает его и прикладывает весь каталог `web/`
артефактом.

## Запуск

ES-модули и WASM не загружаются с `file://`, поэтому нужен любой статический
HTTP-сервер:

```bash
cd web
python -m http.server 8000
# открыть http://localhost:8000/
```

1. Если в каталоге сайта есть папка `gamedata/` с `manifest.json` и файлами
   игры — они загрузятся автоматически, и игра запустится сразу.
2. Иначе нажмите «Выбрать папку игры» и укажите корень установленной игры (там, где
   лежат `KOUMAKYO_IN.dat`, `KOUMAKYO_MD.dat`, `KOUMAKYO_ST.dat`,
   `KOUMAKYO_TL.dat`, `KOUMAKYO_CM.dat`, `KOUMAKYO_ED.dat` и папка `bgm/` с
   `th06_*.wav`). Японские имена `紅魔郷*.dat` тоже подходят.
2. Файлы читаются локально, в память браузера; ничего не отправляется в сеть.
3. Игра запускается в том же окне (двойной клик по кадру — полный экран). Настройки (`th06.cfg`) и реплеи
   сохраняются в `localStorage`.

## Управление

| Клавиша | Кнопка |
|---|---|
| Стрелки, NumPad 8/2/4/6/7/9/1/3 | направление |
| Z | выстрел / подтвердить |
| X | бомба / отмена |
| Shift | фокус |
| Esc | меню / пауза |
| Ctrl | пропуск диалогов |
| Enter, Q, S, Home | как в оригинале |

Геймпад (Gamepad API): A — выстрел, B — бомба, X/Y — бомба, LB/RB/LT/RT —
фокус, Start — меню, Back — пропуск.

## Заметки по реализации рендерера

`js/gfx.js` реализует только то подмножество D3D8, которое использует игра:

- FVF `XYZRHW` и `XYZ` с `DIFFUSE` и `TEX1`;
- линейный туман, flat/Gouraud shading, 16-битные форматы текстур;
- texture stage 0: `MODULATE`, `ADD`, `SELECTARG1`; аргументы `TEXTURE`,
  `TFACTOR`, `DIFFUSE`; alpha-op `MODULATE`/`SELECTARG1`;
- blend `SRCALPHA/INVSRCALPHA`, `ONE/ONE`, alpha-test (через `discard`);
- Z-тест `LESSEQUAL`/`ALWAYS`, Z-write;
- `D3DTTFF_COUNT2` + `D3DTS_TEXTURE0` для 3D-спрайтов;
- render targets / surfaces, blit, backbuffer→texture, текст в текстуру
  (Canvas 2D вместо GDI).

Back buffer и сурфейсы всегда 32-битные.
