# VibeOS

Ультралёгкая операционная оболочка поверх Windows 10/11 на **Rust**, написанная на собственном событийном GPU-движке (`wgpu` + WGSL SDF-шейдеры + `glyphon`). Создана специально под чистый вайбкодинг на машинах с ограниченной ОЗУ (8 ГБ).

## Главные фишки

- **Свой событийный GPU-движок (`wgpu` DX12 + `winit` + `glyphon`)**:
  - 120 FPS при пружинных анимациях и **0% CPU / 0% GPU** в покое (`ControlFlow::Wait`).
  - Резидентная память в простое — **~17–30 МБ Working Set**, вес бинарника **~5 МБ** (грузит строго `Segoe UI` и `Consolas` вместо всех системных шрифтов Windows).
- **Чистый интерфейс Kinetic Spine**:
  - Боковой выезжающий «позвоночник» с 4 приложениями (**Antigravity**, **Gemini Desktop**, **Google Chrome**, **Happ**) и просторная рабочая область без таскбара, иконок и визуального шума.
  - **Выбор ИИ и установка в 1 клик (без браузера)**: прямо в интерфейсе можно переключить и тихо скачать с официальных источников альтернативы для обоих ИИ-слотов:
    - **Слот 1 (AI IDE / Код-агент)**: `Antigravity` (`Google.Antigravity`), `Claude Code` (`Anthropic.ClaudeCode`), `Codex` (`OpenAI.Codex`), `Cursor` (`Anysphere.Cursor`), `Windsurf` (`Codeium.Windsurf`), `VS Code` (`Microsoft.VisualStudioCode`), `Zed` (`ZedIndustries.Zed`).
    - **Слот 2 (ИИ-ассистент)**: `Gemini` (`Google.GeminiDesktop`), `Claude` (`Anthropic.Claude`), `ChatGPT` (`OpenAI.ChatGPT`), `LM Studio` (`ElementLabs.LMStudio`), `Cherry Studio` (`kangfenmao.CherryStudio`).
    - **Слоты 3–4**: `Chrome` (`Google.Chrome`) и `Happ` (`Happ.Happ`) — с прямым официальным `.exe` fallback.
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
| `Alt+1` / `Alt+2` / `Alt+3` / `Alt+4` | Фокус / запуск Antigravity, Gemini, Chrome, Happ |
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
