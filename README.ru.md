# VibeOS

[English](README.md) | **Русский** | [Безопасность и прозрачность](SECURITY.md)

[![CI](https://img.shields.io/github/actions/workflow/status/rostislavryabinin2-hash/vibe-os/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/rostislavryabinin2-hash/vibe-os/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/rostislavryabinin2-hash/vibe-os?style=flat-square&color=4ce0b3)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-4ce0b3?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Arch%20Linux%20ISO%20%7C%20Windows%2010%2F11-4d94ff?style=flat-square)](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest)

**VibeOS** — ультралёгкая операционная среда для вайбкодинга на **Rust** с собственным событийным GPU-движком (`wgpu` Vulkan/GLES/DX12 + честные sRGB WGSL SDF-шейдеры + `glyphon`).

Доступна **в двух форматах**: как **настоящая самостоятельная 2-я ОС (загрузочный Arch Linux ISO для флешки и Dual-Boot рядом с Windows)** (~300 МБ ОЗУ на всю ОС!) и как **оболочка поверх Windows 10/11**.

![VibeOS Демо](assets/demo.gif)

<p align="center">
  <img src="assets/desktop-ru.png" width="100%" alt="VibeOS OLED рабочий стол" />
</p>
<p align="center">
  <img src="assets/settings-appearance-ru.png" width="49%" alt="VibeOS Внешний вид: 6 палитр, 3 материала, Русский / English" />
  <img src="assets/settings-apps-ru.png" width="49%" alt="VibeOS Приложения: 5 ролей и установка в 1 клик" />
</p>

---

## Вариант 1: Настоящая 2-я ОС на Arch Linux (Live USB / Dual-Boot)

1. Скачай загрузочный образ **`VibeOS-v0.6.0-arch-x86_64.iso`** из [**GitHub Releases**](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest).
2. Запиши на флешку через **Ventoy**, **Rufus** или **BalenaEtcher** и загрузись с флешки (UEFI или BIOS).
3. Через ~5 секунд загрузится чистый **OLED-рабочий стол VibeOS** без GNOME/KDE (~300 МБ ОЗУ на всю систему, `zram`-своп, Intel/AMD Vulkan + GLES, PipeWire звук, кнопка **Wi-Fi** через `nmtui`, шрифты Inter + JetBrains Mono, Chromium и Alacritty из коробки).
4. **Поставить 2-й ОС рядом с Windows (Dual-Boot):** нажми **`Alt+Space`** и выполни `alacritty -e sudo vibe-install` — отформатирует только выбранный тобой Linux-раздел, не тронет Windows и EFI, и настроит меню **`GRUB + os-prober`** (при включении ПК выбираешь **VibeOS** или **Windows**).
5. Уже стоит чистый Arch Linux? Запусти `./linux/install-vibeos-arch.sh`.

---

## Вариант 2: Запуск поверх Windows 10/11 за 10 секунд (без риска)

1. Скачай архив **`VibeOS-v0.6.0-win64.zip`** (и при желании `SHA256SUMS.txt`) из [**GitHub Releases**](https://github.com/rostislavryabinin2-hash/vibe-os/releases/latest) и распакуй в любую папку.
2. Запусти **`Start-SafeMode.bat`** — полная проверка интерфейса, 6 тем, палитры команд и 1-клик установщика **без прав админа и без отключения `explorer.exe`**.
3. Для максимальной экономии ОЗУ запусти **`Start-VibeOS.bat`** — смонтирует отдельный **50 ГБ диск `V:` (VHDX)**, поднимет сторожевой процесс `vibe-watchdog.exe`, поставит на паузу 6 лишних фоновых служб Windows и включит **EcoQoS RAM-диетчик**.
4. Кнопка **«В Windows»** или хоткей **`Ctrl+Alt+Shift+Backspace`** в любой момент вернут обычный рабочий стол. На крайний случай в архиве лежит **`Restore-Windows.bat`**.

---

## Прозрачность, SmartScreen и безопасность

VibeOS — независимый open-source проект без платного EV-сертификата подписи, поэтому Windows SmartScreen может показать предупреждение при первом запуске.

- **Прозрачная сборка в CI:** начиная с `v0.5.2`, каждый релиз собирается напрямую из открытых исходников в [GitHub Actions](.github/workflows/release.yml) и сопровождается файлом контрольных сумм **`SHA256SUMS.txt`**.
- **Какие службы ставятся на паузу в Live Mode:** только `WSearch`, `SysMain`, `DiagTrack`, `MapsBroker`, `WerSvc`, `TabletInputService`. Печать (`Spooler`), сеть, звук и Windows Defender **не трогаются**, а исходное состояние служб сохраняется в `restore_state.json` и восстанавливается при выходе или сбое.
- **Зачем нужен `WH_KEYBOARD_LL`:** исключительно для глобальных хоткеев (`Win`, `Alt+1..5`, `Alt+Space`, `Ctrl+Alt+Shift+Backspace`). Ноль логирования нажатий, ноль телеметрии, ноль фоновых запросов.
- Подробности и гарантии восстановления: [**SECURITY.md**](SECURITY.md).

---

## Главные цифры и фичи

- **~4–25 МБ активного Working Set в простое** и **0% ЦП / 0% ГП** (`ControlFlow::Wait`, без Electron и WebView2; коммит драйвера DX12 резервируется Windows отдельно)
- **~5.4 МБ** нативный бинарник на Rust — собирается за секунды, без тяжёлых рантаймов
- **31 из 31 проверенных `winget`-пакетов** — замена ИИ-агента, редактора, чата, браузера, VPN и dev-инструментов в 1 клик без браузера:
  - **ИИ-агент (`Alt+1`)**: Antigravity, Claude Code, Codex, Cursor, Windsurf
  - **Редактор кода (`Alt+2`)**: VS Code, PyCharm, Zed, Cursor, Windsurf
  - **Десктоп ИИ (`Alt+3`)**: Gemini, Claude, ChatGPT, LM Studio, Cherry Studio
  - **Браузер (`Alt+4`)**: Chrome, Brave, Zen Browser, Comet
  - **VPN и прокси (`Alt+5`)**: Happ, Hiddify, v2rayN, AmneziaVPN
  - **Инструменты (`Настройки → Инструменты`)**: Git, GitHub CLI, Node.js LTS, Bun, uv (Python), Rust, Ollama, Windows Terminal, Figma, Bruno API
- **6 цветовых палитр** (*Шалфей, Янтарь, Кобальт, Коралл, Монохром, Лайм*), **3 вида поверхностей** (*Стекло, Сплошной, Мягкий цвет*) и **переключатель языка Русский / English** с автодетектом локали Windows.
- **Всё под рукой на ноутбуке:** индикатор **батареи**, кнопка **Wi-Fi** в 1 клик, скролл сетки проектов колёсиком, **Win32-тайлинг** (`Focus 100%`, `Split 65/35`, `Split 50/50`), **палитра команд (`Alt+Space`)** с асинхронным микро-терминалом (`git`, `cargo`, `npm`, `cd`, таймаут 12с) и **4-шаговое обучение**.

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
