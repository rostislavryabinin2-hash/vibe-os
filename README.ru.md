# VibeOS

[English](README.md) | **Русский**

**VibeOS** — ультралёгкая операционная оболочка поверх Windows 10/11 для вайбкодинга на **Rust** с собственным событийным GPU-движком (`wgpu` DX12 + честные sRGB WGSL SDF-шейдеры + `glyphon`).

Создана для разработчиков на ноутбуках с **8 ГБ ОЗУ**, которым нужна чистая, быстрая среда под ИИ-разработку без фонового мусора Windows.

- **~18 МБ ОЗУ** (`WorkingSet`) и **0% ЦП / 0% ГП** в простое (`ControlFlow::Wait`)
- **~5.4 МБ** нативный бинарник — без Electron, без WebView и тяжёлых фреймворков
- **Двуязычный интерфейс (Русский / English)** — автодетект языка Windows при первом запуске и переключение в 1 клик в Настройках
- **Железный откат Windows** — независимый сторожевой процесс `vibe-watchdog.exe` (0.45 МБ) восстанавливает `explorer.exe` и службы даже при сбое, плюс **Safe Mode**, который вообще не трогает систему

---

## Главные возможности

### 1. Собственный событийный Rust GPU-движок
- DirectX 12 (`wgpu` + fallback на программный адаптер) с честным переводом `srgb_to_linear` для глубокого OLED-обсидиана, плавными пружинными анимациями 120 FPS и мгновенным засыпанием в **0% CPU/GPU**.
- Инженерный гротеск **Bahnschrift** (DIN 1451) + **Consolas** с точным оптическим выравниванием глифов через `cosmic-text` (без индексации 300+ системных шрифтов).
- **6 цветовых палитр** (*Шалфей, Янтарь, Кобальт, Коралл, Монохром, Лайм*) и **3 вида поверхностей** (*Стекло, Сплошной, Мягкий цвет*).
- **3-колоночная студийная композиция**: 5 ролей слева · рабочая сцена и проекты `V:\` по центру · живая телеметрия справа (кольцевой индикатор ОЗУ, прогресс диска `V:`, статус сети и горячие клавиши).

### 2. Пять ролей + 1-клик установка без браузера
В **Настройках → Приложения** можно заменить любой слот и тихо установить официальную версию через `winget`:
- **ИИ-агент (`Alt+1`)**: Antigravity, Claude Code, Codex, Cursor, Windsurf
- **Редактор кода (`Alt+2`)**: VS Code, PyCharm, Zed, Cursor, Windsurf
- **Десктоп ИИ (`Alt+3`)**: Gemini, Claude, ChatGPT, LM Studio, Cherry Studio
- **Браузер (`Alt+4`)**: Chrome, Brave, Zen Browser, Comet
- **VPN и прокси (`Alt+5`)**: Happ, Hiddify, v2rayN, AmneziaVPN
- **Инструменты разработчика (`Настройки → Инструменты`)**: Git, GitHub CLI, Node.js LTS, Bun, uv (Python), Rust, Ollama, Windows Terminal, Figma, Bruno API

### 3. Отдельный динамический диск `V:\` на 50 ГБ (VHDX)
- Идемпотентно создаётся и монтируется как `V:\` (`V:\projects`, `V:\chrome-profile`, `V:\vibe-os`).
- Браузер запускается с изолированным лёгким профилем `--user-data-dir=V:\chrome-profile` (только когда диск `V:` смонтирован).

### 4. Безопасная разгрузка Windows и EcoQoS RAM-диетчик
- **Безопасный режим (`--safe`)**: работает без прав администратора, не отключает `explorer.exe` и ничего не меняет в Windows.
- **Боевой режим**: сначала запускает `vibe-watchdog.exe`, сохраняет состояние в `restore_state.json`, временно убирает `explorer.exe` и некритичные службы, а неактивные браузер/ИИ-чат через 60 сек переводит в `EcoQoS`.
- При любом выходе или `Ctrl+Alt+Shift+Backspace` возвращает обычный non-elevated `explorer.exe`, снимает `EcoQoS` и запускает службы обратно.

---

## Горячие клавиши

| Хоткей | Действие |
|---|---|
| `Win` (короткое нажатие) / верхний левый угол | Вернуть VibeOS поверх окон |
| `Alt+1` .. `Alt+5` | Фокус / запуск: ИИ-агент, Редактор кода, Десктоп ИИ, Браузер, VPN |
| `Alt+Space` | Палитра команд и микро-терминал (`git`, `cargo`, `npm`, `cd`, поиск на `V:\`) |
| `Ctrl+Alt+Shift+Backspace` | Аварийный выход и полный возврат Windows |

---

## Запуск и сборка

### Готовые бинарники
Скачай актуальный релиз из [GitHub Releases](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest):

```powershell
# Безопасный режим (без прав админа, Explorer остаётся)
.\vibe-os.exe --safe

# Полный боевой режим (диск V:\ 50 ГБ + оптимизация Windows + watchdog)
.\vibe-os.exe
```

### Сборка из исходников
Требования: Windows 10/11 x64, Rust (edition 2024).

```powershell
cargo clippy --all-targets -- -W clippy::all
cargo test
cargo build --release --bins
powershell -ExecutionPolicy Bypass -File .\scripts\install-vibeos.ps1
```

### Аварийное восстановление Windows вручную
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\restore-windows.ps1
```

---

## Лицензия

MIT — см. [LICENSE](LICENSE).
