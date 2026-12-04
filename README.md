# VibeOS

Ультралёгкая операционная оболочка поверх Windows 10/11 на **Rust**, написанная на собственном событийном GPU-движке (`wgpu` + WGSL SDF-шейдеры + `glyphon`). Создана специально под чистый вайбкодинг на машинах с ограниченной ОЗУ (8 ГБ).

## Главные фишки

- **Свой событийный GPU-движок (`wgpu` DX12 + `winit` + `glyphon`)**:
  - 120 FPS при пружинных анимациях и **0% CPU / 0% GPU** в покое (`ControlFlow::Wait`).
  - Резидентная память в простое — **~17–30 МБ Working Set**, вес бинарника **~5 МБ** (грузит строго `Segoe UI` и `Consolas` вместо всех системных шрифтов Windows).
- **Чистый интерфейс Kinetic Spine (5 ролей по умолчанию)**:
  - Боковой выезжающий «позвоночник» на 5 чистых ролей (**ИИ-агент** · **Редактор кода** · **Десктоп ИИ** · **Браузер** · **VPN и прокси**; по умолчанию: Antigravity, VS Code, Gemini, Chrome, Happ) и просторная рабочая область без таскбара, иконок и визуального шума.
  - **Отдельная панель «Настройки» — выбор и 1-клик установка без браузера**:
    - **ИИ-агент (`Alt+1`)**: `Antigravity`, `Claude Code`, `Codex`, `Cursor`, `Windsurf`.
    - **Редактор кода (`Alt+2`)**: `VS Code`, `PyCharm`, `Zed`, `Cursor`, `Windsurf`.
    - **Десктоп ИИ (`Alt+3`)**: `Gemini`, `Claude`, `ChatGPT`, `LM Studio`, `Cherry Studio`.
    - **Браузер (`Alt+4`)**: `Chrome`, `Brave`, `Zen Browser`, `Comet`.
    - **VPN и прокси (`Alt+5`)**: `Happ`, `Hiddify`, `v2rayN`, `AmneziaVPN`.
    - **Инструменты разработчика (вкладка в Настройках)**: `Git`, `GitHub CLI`, `Node.js LTS`, `Bun`, `uv (Python)`, `Rust`, `Ollama`, `Windows Terminal`, `Figma`, `Bruno API` — все ставятся тихо в 1 клик через официальный `winget`.
- **Отдельный динамический диск `V:\` на 50 ГБ (VHDX)**:
  - Идемпотентно создаётся и монтируется как `V:\` (`V:\projects`, `V:\chrome-profile`, `V:\vibe-os`).
  - Chrome запускается с изолированным чистым профилем `--user-data-dir=V:\chrome-profile`, не таща лишние вкладки и расширения из основной Windows.
- **Агрессивная разгрузка Windows с железным откатом**:
  - При входе в боевой режим поднимает независимый сторожевой процесс `vibe-watchdog.exe` (0.43 МБ), сохраняет исходное состояние в `restore_state.json`, временно отключает `explorer.exe`, некритичные фоновые службы (`WSearch`, `SysMain`, `DiagTrack`, `Spooler`, `MapsBroker`, `WerSvc`, `TabletInputService`) и сбрасывает фоновые Working Set.
  - При любом выходе, падении или аварийном хоткее `Ctrl+Alt+Shift+Backspace` автоматически возвращает `explorer.exe` (с обычными non-elevated правами) и все остановленные службы.
- **Умный RAM-диетчик (`EcoQoS`)**:
  - Неактивные `Chrome` и `Gemini` через 60 сек в фоне переводятся в Windows Efficiency Mode (`ProcessPowerThrottling`) + мягкий тримминг памяти. `Antigravity`, `Happ` и оба окна активного сплита защищены всегда.
- **Win32-тайлинг и встроенные модули**:
  - Режимы `Focus 100%`, `Split 65/35` (Antigravity + Chrome), `Split 50/50` (Antigravity + Gemini), компактная карточка для `Happ`.
  - Встроенный менеджер проектов на `V:\projects`, выпадающая палитра команд с асинхронным микро-терминалом (`Alt+Space`), нативная Win32-телеметрия и управление громкостью через WASAPI.

## Горячие клавиши

| Хоткей | Действие |
|---|---|
| `Win` (короткое нажатие) / верхний левый угол | Вернуть VibeOS поверх окон |
| `Alt+1` .. `Alt+5` | Фокус / запуск: ИИ-агент, Редактор кода, Десктоп ИИ, Браузер, VPN |
| `Alt+Space` | Палитра команд и микро-терминал (`git`, `cargo`, `npm`, поиск на `V:\`) |
| `Ctrl+Alt+Shift+Backspace` | Аварийный выход и полный возврат Windows |

## Сборка и установка

Требования: Windows 10/11 x64, Rust (edition 2024).

```powershell
# Прогон тестов
cargo test

# Релизная сборка vibe-os.exe и vibe-watchdog.exe
cargo build --release --bins

# Установка в %USERPROFILE%\VibeOS\bin и создание ярлыков на Рабочем столе
powershell -ExecutionPolicy Bypass -File .\scripts\install-vibeos.ps1
```

### Безопасный режим (без отключения `explorer.exe`)

```powershell
.\target\release\vibe-os.exe --safe
```

### Аварийное восстановление Windows вручную

Если когда-либо потребуется вернуть `explorer.exe` и службы вручную:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\restore-windows.ps1
```

## Лицензия

MIT — см. [LICENSE](LICENSE).
