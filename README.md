# th06-web — Touhou 6 (EoSD) на Rust + WebAssembly

Порт C++ декомпиляции **Touhou Koumakyou ~ the Embodiment of Scarlet Devil**
(проект `th6/th06-master`) на Rust для запуска в браузере.

- Исходный C++: `../th6/th06-master` (не изменяется).
- Порт: этот каталог. Один `.rs` на пару `.cpp` + `.hpp`, имена сохранены.
- Документация: **[docs/PORTING.md](docs/PORTING.md)** — читать в первую очередь.
- Целевая версия игры: 1.02h.

## Быстрый старт

```bash
# проверка компиляции без локального Rust (через Rust Playground)
python tools/check_playground.py

# полноценная сборка (нужен Rust + wasm-pack)
rustup target add wasm32-unknown-unknown
wasm-pack build --target web --out-dir web/pkg
```

Затем поднимите статический сервер в каталоге `web/` (ES-модули не работают
с `file://`):

```bash
cd web
python -m http.server 8000
```

Откройте `http://localhost:8000/` и укажите папку с данными игры. Данные
игры (`.dat`, `bgm/*.wav`) не входят в репозиторий и не загружаются на
сервер — браузер читает их локально.

## Сборка через GitHub Actions

`.github/workflows/ci.yml` собирает крейт, запускает тесты и публикует
`web/` + `web/pkg` артефактом. Для GitHub Pages включите публикацию
(закомментированный шаг `deploy-pages`).

## Состояние

Проект находится в активной разработке. Актуальная таблица готовности
модулей — в [docs/PORTING.md](docs/PORTING.md#5-статус-модулей).

## Лицензия и данные

Код порта — для исследования и обучения. Оригинальная игра и её ресурсы
принадлежат Team Shanghai Alice; ресурсы в репозиторий не включаются.