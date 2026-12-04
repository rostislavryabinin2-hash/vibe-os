# VibeOS

[English](README.md) | **Русский**

[![Release](https://img.shields.io/github/v/release/rostislavryabinin2-hash/vibe-os?style=flat-square&color=4ce0b3)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-4ce0b3?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-4d94ff?style=flat-square)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)

**VibeOS** — ультралёгкая операционная оболочка поверх Windows 10/11 для вайбкодинга на **Rust** с собственным событийным GPU-движком (`wgpu` DX12 + честные sRGB WGSL SDF-шейдеры + `glyphon`).

Создана для разработчиков на ноутбуках с **8 ГБ ОЗУ**, которым нужна чистая, быстрая среда под ИИ-разработку без фонового мусора Windows.

![VibeOS OLED Desktop](assets/desktop-ru.png)

<p align="center">
  <img src="assets/settings-appearance-en.png" width="49%" alt="VibeOS Внешний вид: 6 палитр, 3 материала, EN/RU" />
  <img src="assets/settings-apps-en.png" width="49%" alt="VibeOS Приложения: 5 ролей и установка в 1 клик" />
</p>

---

## Быстрый старт за 10 секунд (без риска для Windows)

1. Скачай архив **`VibeOS-v0.5.1-win64.zip`** из [**GitHub Releases**](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest) и распакуй в любую папку.
2. Запусти **`Start-SafeMode.bat`** — полная проверка интерфейса, тем, палитры команд и 1-клик установщика **без прав админа и без отключения `explorer.exe`**.
3. Для максимальной экономии ОЗУ запусти **`Start-VibeOS.bat`** — смонтирует отдельный **50 ГБ диск `V:` (VHDX)**, поднимет сторожевой процесс `vibe-watchdog.exe`, уберёт фоновый мусор Windows и включит **EcoQoS RAM-диетчик**.
4. Кнопка **«В Windows»** или хоткей **`Ctrl+Alt+Shift+Backspace`** в любой момент вернут обычный рабочий стол. На крайний случай в архиве лежит **`Restore-Windows.bat`**.

---

## Главные цифры и фичи

- **~18–25 МБ ОЗУ** (`WorkingSet`) и **0% ЦП / 0% ГП** в простое (`ControlFlow::Wait`)
- **~5.4 МБ** нативный бинарник — без Electron, без WebView2 и тяжёлых фреймворков
- **31 из 31 проверенных `winget`-пакетов** — замена ИИ-агента, редактора, чата, браузера, VPN и dev-инструментов в 1 клик без браузера:
  - **ИИ-агент (`Alt+1`)**: Antigravity, Claude Code, Codex, Cursor, Windsurf
  - **Редактор кода (`Alt+2`)**: VS Code, PyCharm, Zed, Cursor, Windsurf
  - **Десктоп ИИ (`Alt+3`)**: Gemini, Claude, ChatGPT, LM Studio, Cherry Studio
  - **Браузер (`Alt+4`)**: Chrome, Brave, Zen Browser, Comet
  - **VPN и прокси (`Alt+5`)**: Happ, Hiddify, v2rayN, AmneziaVPN
  - **Инструменты (`Настройки → Инструменты`)**: Git, GitHub CLI, Node.js LTS, Bun, uv (Python), Rust, Ollama, Windows Terminal, Figma, Bruno API
- **6 цветовых палитр** (*Шалфей, Янтарь, Кобальт, Коралл, Монохром, Лайм*), **3 вида поверхностей** (*Стекло, Сплошной, Мягкий цвет*) и **переключатель языка Русский / English** с автодетектом локали Windows.
- **Win32-тайлинг** (`Focus 100%`, `Split 65/35`, `Split 50/50`), **палитра команд (`Alt+Space`)** с асинхронным микро-терминалом (`git`, `cargo`, `npm`, `cd`, таймаут 12с) и **4-шаговое обучение**.

---

## Горячие клавиши

| Хоткей | Действие |
|---|---|
| `Win` (короткое нажатие) / верхний левый угол | Вернуть VibeOS поверх окон |
| `Alt+1` .. `Alt+5` | Фокус / запуск: ИИ-агент, Редактор кода, Десктоп ИИ, Браузер, VPN |
| `Alt+Space` | Палитра команд и микро-терминал |
| `Ctrl+Alt+Shift+Backspace` | Аварийный выход и полный возврат Windows |

---

## Сборка из исходников

Требования: Windows 10/11 x64, Rust (edition 2024).

```powershell
cargo clippy --all-targets -- -W clippy::all
cargo test
cargo build --release --bins
powershell -ExecutionPolicy Bypass -File .\scripts\install-vibeos.ps1
```

---

## Лицензия

MIT — см. [LICENSE](LICENSE).
