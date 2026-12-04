use crate::config::{AppId, AppSpec};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallState {
    NotInstalled,
    Installing,
    Installed,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppInstallSource {
    pub id: AppId,
    pub winget_id: &'static str,
    pub official_host: &'static str,
    pub direct_installer_url: Option<&'static str>,
    pub official_page_url: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppVariant {
    pub key: &'static str,
    pub slot: AppId,
    pub title: &'static str,
    pub description: &'static str,
    pub winget_id: &'static str,
    pub official_host: &'static str,
    pub direct_installer_url: Option<&'static str>,
    pub official_page_url: &'static str,
    pub exe_name: &'static str,
    pub is_cli: bool,
    pub supports_chromium_profile: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevToolSpec {
    pub key: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub subtitle_en: &'static str,
    pub winget_id: &'static str,
    pub official_host: &'static str,
    pub check_binaries: &'static [&'static str],
}

const AGENT_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "antigravity",
        slot: AppId::Antigravity,
        title: "Antigravity",
        description: "Среда разработки с ИИ и агентами от Google",
        winget_id: "Google.Antigravity",
        official_host: "antigravity.google",
        direct_installer_url: None,
        official_page_url: "https://antigravity.google/download",
        exe_name: "Antigravity.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "claude-code",
        slot: AppId::Antigravity,
        title: "Claude Code",
        description: "Терминальный ИИ-агент для разработки от Anthropic",
        winget_id: "Anthropic.ClaudeCode",
        official_host: "claude.ai/code",
        direct_installer_url: None,
        official_page_url: "https://claude.ai/code",
        exe_name: "claude.exe",
        is_cli: true,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "codex",
        slot: AppId::Antigravity,
        title: "Codex",
        description: "Агентный CLI-инструмент для кода от OpenAI",
        winget_id: "OpenAI.Codex",
        official_host: "openai.com/codex",
        direct_installer_url: None,
        official_page_url: "https://openai.com/codex",
        exe_name: "codex.exe",
        is_cli: true,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "cursor-agent",
        slot: AppId::Antigravity,
        title: "Cursor",
        description: "ИИ-редактор кода с автокомплитом и агентом",
        winget_id: "Anysphere.Cursor",
        official_host: "cursor.com",
        direct_installer_url: None,
        official_page_url: "https://cursor.com/downloads",
        exe_name: "Cursor.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "windsurf-agent",
        slot: AppId::Antigravity,
        title: "Windsurf",
        description: "Агентная среда разработки с Cascade",
        winget_id: "Codeium.Windsurf",
        official_host: "windsurf.com",
        direct_installer_url: None,
        official_page_url: "https://windsurf.com/download",
        exe_name: "Windsurf.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const EDITOR_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "vscode",
        slot: AppId::Editor,
        title: "VS Code",
        description: "Универсальный редактор кода от Microsoft",
        winget_id: "Microsoft.VisualStudioCode",
        official_host: "code.visualstudio.com",
        direct_installer_url: None,
        official_page_url: "https://code.visualstudio.com/",
        exe_name: "Code.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "pycharm",
        slot: AppId::Editor,
        title: "PyCharm",
        description: "Профессиональная IDE для Python от JetBrains",
        winget_id: "JetBrains.PyCharm.Community",
        official_host: "jetbrains.com/pycharm",
        direct_installer_url: None,
        official_page_url: "https://www.jetbrains.com/pycharm/download/",
        exe_name: "pycharm64.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "zed",
        slot: AppId::Editor,
        title: "Zed",
        description: "Сверхбыстрый редактор на Rust с минимальным расходом ОЗУ",
        winget_id: "ZedIndustries.Zed",
        official_host: "zed.dev",
        direct_installer_url: None,
        official_page_url: "https://zed.dev/download",
        exe_name: "Zed.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "cursor",
        slot: AppId::Editor,
        title: "Cursor",
        description: "ИИ-редактор кода на базе VS Code",
        winget_id: "Anysphere.Cursor",
        official_host: "cursor.com",
        direct_installer_url: None,
        official_page_url: "https://cursor.com/downloads",
        exe_name: "Cursor.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "windsurf",
        slot: AppId::Editor,
        title: "Windsurf",
        description: "Редактор кода со встроенным агентом Cascade",
        winget_id: "Codeium.Windsurf",
        official_host: "windsurf.com",
        direct_installer_url: None,
        official_page_url: "https://windsurf.com/download",
        exe_name: "Windsurf.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const ASSISTANT_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "gemini",
        slot: AppId::Gemini,
        title: "Gemini",
        description: "Настольный ИИ-ассистент Google Gemini",
        winget_id: "Google.GeminiDesktop",
        official_host: "gemini.google/desktop",
        direct_installer_url: None,
        official_page_url: "https://gemini.google/desktop",
        exe_name: "Gemini.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "claude",
        slot: AppId::Gemini,
        title: "Claude",
        description: "Настольное приложение Claude от Anthropic",
        winget_id: "Anthropic.Claude",
        official_host: "claude.ai/download",
        direct_installer_url: None,
        official_page_url: "https://claude.ai/download",
        exe_name: "Claude.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "chatgpt",
        slot: AppId::Gemini,
        title: "ChatGPT",
        description: "Настольное приложение ChatGPT от OpenAI",
        winget_id: "OpenAI.ChatGPT",
        official_host: "openai.com/chatgpt",
        direct_installer_url: None,
        official_page_url: "https://openai.com/chatgpt/download/",
        exe_name: "ChatGPT.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "lmstudio",
        slot: AppId::Gemini,
        title: "LM Studio",
        description: "Локальные ИИ-модели прямо на твоём ПК без облака",
        winget_id: "ElementLabs.LMStudio",
        official_host: "lmstudio.ai",
        direct_installer_url: None,
        official_page_url: "https://lmstudio.ai/",
        exe_name: "LM Studio.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "cherry",
        slot: AppId::Gemini,
        title: "Cherry Studio",
        description: "Мультимодельный клиент (OpenAI, Claude, DeepSeek, Ollama)",
        winget_id: "kangfenmao.CherryStudio",
        official_host: "cherry-ai.com",
        direct_installer_url: None,
        official_page_url: "https://cherry-ai.com/",
        exe_name: "Cherry Studio.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const BROWSER_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "chrome",
        slot: AppId::Chrome,
        title: "Chrome",
        description: "Чистый браузер с изолированным профилем на диске V:",
        winget_id: "Google.Chrome",
        official_host: "google.com/chrome",
        direct_installer_url: Some(
            "https://dl.google.com/chrome/install/ChromeStandaloneSetup64.exe",
        ),
        official_page_url: "https://www.google.com/chrome/",
        exe_name: "chrome.exe",
        is_cli: false,
        supports_chromium_profile: true,
    },
    AppVariant {
        key: "brave",
        slot: AppId::Chrome,
        title: "Brave",
        description: "Лёгкий Chromium-браузер со встроенным блокировщиком рекламы",
        winget_id: "Brave.Brave",
        official_host: "brave.com",
        direct_installer_url: None,
        official_page_url: "https://brave.com/download/",
        exe_name: "brave.exe",
        is_cli: false,
        supports_chromium_profile: true,
    },
    AppVariant {
        key: "zen",
        slot: AppId::Chrome,
        title: "Zen Browser",
        description: "Минималистичный вертикальный браузер для спокойной работы",
        winget_id: "Zen-Team.Zen-Browser",
        official_host: "zen-browser.app",
        direct_installer_url: None,
        official_page_url: "https://zen-browser.app/download/",
        exe_name: "zen.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "comet",
        slot: AppId::Chrome,
        title: "Comet",
        description: "ИИ-браузер от Perplexity с изолированным профилем",
        winget_id: "Perplexity.Comet",
        official_host: "perplexity.ai",
        direct_installer_url: None,
        official_page_url: "https://www.perplexity.ai/",
        exe_name: "comet.exe",
        is_cli: false,
        supports_chromium_profile: true,
    },
];

const VPN_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "happ",
        slot: AppId::Happ,
        title: "Happ",
        description: "Прокси-туннель и маршрутизация сети",
        winget_id: "Happ.Happ",
        official_host: "github.com/Happ-proxy",
        direct_installer_url: Some(
            "https://github.com/Happ-proxy/happ-desktop/releases/latest/download/setup-Happ.x64.exe",
        ),
        official_page_url: "https://github.com/Happ-proxy/happ-desktop/releases",
        exe_name: "Happ.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "hiddify",
        slot: AppId::Happ,
        title: "Hiddify",
        description: "Универсальный кроссплатформенный прокси-клиент",
        winget_id: "Hiddify.HiddifyNext",
        official_host: "hiddify.com",
        direct_installer_url: None,
        official_page_url: "https://hiddify.com/",
        exe_name: "Hiddify.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "v2rayn",
        slot: AppId::Happ,
        title: "v2rayN",
        description: "Классический лёгкий V2Ray/Xray-клиент для Windows",
        winget_id: "2dust.v2rayN",
        official_host: "github.com/2dust",
        direct_installer_url: None,
        official_page_url: "https://github.com/2dust/v2rayN/releases",
        exe_name: "v2rayN.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "amnezia",
        slot: AppId::Happ,
        title: "AmneziaVPN",
        description: "Открытый VPN-клиент с поддержкой AmneziaWG и XRay",
        winget_id: "AmneziaVPN.AmneziaVPN",
        official_host: "amnezia.org",
        direct_installer_url: None,
        official_page_url: "https://amnezia.org/downloads",
        exe_name: "AmneziaVPN.exe",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

pub const DEV_TOOLS: &[DevToolSpec] = &[
    DevToolSpec {
        key: "git",
        title: "Git",
        subtitle: "Система контроля версий",
        subtitle_en: "Distributed version control",
        winget_id: "Git.Git",
        official_host: "git-scm.com",
        check_binaries: &["git.exe"],
    },
    DevToolSpec {
        key: "gh",
        title: "GitHub CLI",
        subtitle: "Репозитории и релизы из консоли",
        subtitle_en: "Repos, PRs & releases from terminal",
        winget_id: "GitHub.cli",
        official_host: "cli.github.com",
        check_binaries: &["gh.exe"],
    },
    DevToolSpec {
        key: "node",
        title: "Node.js LTS",
        subtitle: "JavaScript / TypeScript среда и npm",
        subtitle_en: "JavaScript / TypeScript runtime & npm",
        winget_id: "OpenJS.NodeJS.LTS",
        official_host: "nodejs.org",
        check_binaries: &["node.exe"],
    },
    DevToolSpec {
        key: "bun",
        title: "Bun",
        subtitle: "Сверхбыстрый JS-рантайм и пакетник",
        subtitle_en: "All-in-one fast JS runtime & bundler",
        winget_id: "Oven-sh.Bun",
        official_host: "bun.sh",
        check_binaries: &["bun.exe"],
    },
    DevToolSpec {
        key: "uv",
        title: "uv (Python)",
        subtitle: "Мгновенный менеджер Python и venv",
        subtitle_en: "Ultra-fast Python package & venv manager",
        winget_id: "astral-sh.uv",
        official_host: "docs.astral.sh/uv",
        check_binaries: &["uv.exe"],
    },
    DevToolSpec {
        key: "rustup",
        title: "Rust",
        subtitle: "Компилятор rustc и cargo",
        subtitle_en: "rustc compiler & cargo toolchain",
        winget_id: "Rustlang.Rustup",
        official_host: "rustup.rs",
        check_binaries: &["rustc.exe", "rustup.exe"],
    },
    DevToolSpec {
        key: "ollama",
        title: "Ollama",
        subtitle: "Запуск локальных ИИ-моделей в фоне",
        subtitle_en: "Run local LLMs in the background",
        winget_id: "Ollama.Ollama",
        official_host: "ollama.com",
        check_binaries: &["ollama.exe"],
    },
    DevToolSpec {
        key: "terminal",
        title: "Windows Terminal",
        subtitle: "Быстрый GPU-терминал с вкладками",
        subtitle_en: "GPU-accelerated tabbed terminal",
        winget_id: "Microsoft.WindowsTerminal",
        official_host: "github.com/microsoft/terminal",
        check_binaries: &["wt.exe"],
    },
    DevToolSpec {
        key: "figma",
        title: "Figma",
        subtitle: "Интерфейсы и макеты дизайна",
        subtitle_en: "Interface & product design app",
        winget_id: "Figma.Figma",
        official_host: "figma.com",
        check_binaries: &["Figma.exe"],
    },
    DevToolSpec {
        key: "bruno",
        title: "Bruno API",
        subtitle: "Лёгкий локальный клиент вместо Postman",
        subtitle_en: "Fast local API client (Postman alt)",
        winget_id: "Bruno.Bruno",
        official_host: "usebruno.com",
        check_binaries: &["Bruno.exe"],
    },
];

pub fn variants_for_slot(slot: AppId) -> &'static [AppVariant] {
    match slot {
        AppId::Antigravity => AGENT_VARIANTS,
        AppId::Editor => EDITOR_VARIANTS,
        AppId::Gemini => ASSISTANT_VARIANTS,
        AppId::Chrome => BROWSER_VARIANTS,
        AppId::Happ => VPN_VARIANTS,
    }
}

pub fn default_variant_for_slot(slot: AppId) -> &'static AppVariant {
    &variants_for_slot(slot)[0]
}

pub fn variant_by_key(key: &str) -> Option<&'static AppVariant> {
    AppId::ALL
        .iter()
        .flat_map(|&slot| variants_for_slot(slot).iter())
        .find(|v| v.key.eq_ignore_ascii_case(key))
}

pub fn active_variant_for_spec(spec: &AppSpec) -> &'static AppVariant {
    if !spec.variant_key.is_empty()
        && let Some(v) = variant_by_key(&spec.variant_key)
    {
        return v;
    }
    default_variant_for_slot(spec.id)
}

pub fn install_source_for(id: AppId) -> AppInstallSource {
    let v = default_variant_for_slot(id);
    AppInstallSource {
        id,
        winget_id: v.winget_id,
        official_host: v.official_host,
        direct_installer_url: v.direct_installer_url,
        official_page_url: v.official_page_url,
    }
}

pub fn build_winget_install_args_for_id(winget_id: &str) -> Vec<String> {
    vec![
        "install".into(),
        "--id".into(),
        winget_id.into(),
        "-e".into(),
        "--source".into(),
        "winget".into(),
        "--accept-package-agreements".into(),
        "--accept-source-agreements".into(),
        "--silent".into(),
    ]
}

pub fn build_winget_install_args(id: AppId) -> Vec<String> {
    build_winget_install_args_for_id(default_variant_for_slot(id).winget_id)
}

fn find_in_path(exe_names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in exe_names {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn find_pycharm_exe() -> Option<PathBuf> {
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let bases = [
        PathBuf::from(format!(r"{}\JetBrains", pf)),
        PathBuf::from(format!(r"{}\Programs", local)),
        PathBuf::from(format!(r"{}\JetBrains\Toolbox\apps", local)),
    ];
    for base in bases {
        let Ok(rd) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.contains("pycharm") {
                let candidate = entry.path().join("bin").join("pycharm64.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn candidate_paths_for_variant(key: &str) -> Vec<PathBuf> {
    let user = std::env::var("USERPROFILE").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let roaming = std::env::var("APPDATA").unwrap_or_default();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let pf86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());

    match key {
        "antigravity" => vec![
            PathBuf::from(format!(r"{}\Programs\antigravity\Antigravity.exe", local)),
            PathBuf::from(format!(r"{}\Antigravity\Antigravity.exe", pf)),
        ],
        "claude-code" => vec![
            PathBuf::from(format!(r"{}\.local\bin\claude.exe", user)),
            PathBuf::from(format!(r"{}\npm\claude.cmd", roaming)),
            PathBuf::from(format!(r"{}\Microsoft\WinGet\Links\claude.exe", local)),
        ],
        "codex" => vec![
            PathBuf::from(format!(r"{}\Microsoft\WinGet\Links\codex.exe", local)),
            PathBuf::from(format!(r"{}\npm\codex.cmd", roaming)),
            PathBuf::from(format!(r"{}\.local\bin\codex.exe", user)),
        ],
        "cursor" | "cursor-agent" => vec![
            PathBuf::from(format!(r"{}\Programs\cursor\Cursor.exe", local)),
            PathBuf::from(format!(r"{}\cursor\Cursor.exe", pf)),
        ],
        "windsurf" | "windsurf-agent" => vec![
            PathBuf::from(format!(r"{}\Programs\Windsurf\Windsurf.exe", local)),
            PathBuf::from(format!(r"{}\Windsurf\Windsurf.exe", pf)),
        ],
        "vscode" => vec![
            PathBuf::from(format!(r"{}\Programs\Microsoft VS Code\Code.exe", local)),
            PathBuf::from(format!(r"{}\Microsoft VS Code\Code.exe", pf)),
        ],
        "zed" => vec![
            PathBuf::from(format!(r"{}\Programs\Zed\Zed.exe", local)),
            PathBuf::from(format!(r"{}\Zed\Zed.exe", pf)),
        ],
        "gemini" => vec![
            PathBuf::from(format!(r"{}\Google\Gemini\Gemini.exe", local)),
            PathBuf::from(format!(r"{}\Programs\Gemini\Gemini.exe", local)),
            PathBuf::from(format!(r"{}\Google\Gemini\Gemini.exe", pf)),
        ],
        "claude" => vec![
            PathBuf::from(format!(r"{}\AnthropicClaude\claude.exe", local)),
            PathBuf::from(format!(r"{}\Programs\Claude\Claude.exe", local)),
            PathBuf::from(format!(r"{}\Microsoft\WindowsApps\claude.exe", local)),
        ],
        "chatgpt" => vec![
            PathBuf::from(format!(r"{}\Microsoft\WindowsApps\ChatGPT.exe", local)),
            PathBuf::from(format!(r"{}\Programs\ChatGPT\ChatGPT.exe", local)),
            PathBuf::from(format!(r"{}\OpenAI\ChatGPT\ChatGPT.exe", pf)),
        ],
        "lmstudio" => vec![
            PathBuf::from(format!(r"{}\Programs\LM Studio\LM Studio.exe", local)),
            PathBuf::from(format!(r"{}\LM Studio\LM Studio.exe", local)),
            PathBuf::from(format!(r"{}\LM Studio\LM Studio.exe", pf)),
        ],
        "cherry" => vec![
            PathBuf::from(format!(
                r"{}\Programs\Cherry Studio\Cherry Studio.exe",
                local
            )),
            PathBuf::from(format!(r"{}\Cherry Studio\Cherry Studio.exe", pf)),
        ],
        "chrome" => vec![
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", pf)),
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", pf86)),
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", local)),
        ],
        "brave" => vec![
            PathBuf::from(format!(
                r"{}\BraveSoftware\Brave-Browser\Application\brave.exe",
                pf
            )),
            PathBuf::from(format!(
                r"{}\BraveSoftware\Brave-Browser\Application\brave.exe",
                local
            )),
        ],
        "zen" => vec![
            PathBuf::from(format!(r"{}\Zen Browser\zen.exe", pf)),
            PathBuf::from(format!(r"{}\Programs\Zen Browser\zen.exe", local)),
        ],
        "comet" => vec![
            PathBuf::from(format!(r"{}\Perplexity\Comet\Application\comet.exe", local)),
            PathBuf::from(format!(r"{}\Perplexity\Comet\Application\comet.exe", pf)),
        ],
        "happ" => vec![
            PathBuf::from(format!(r"{}\FlyFrogLLC\Happ\Happ.exe", pf)),
            PathBuf::from(format!(r"{}\Happ\Happ.exe", pf)),
            PathBuf::from(format!(r"{}\Programs\Happ\Happ.exe", local)),
            PathBuf::from(format!(r"{}\Happ\Happ.exe", local)),
        ],
        "hiddify" => vec![
            PathBuf::from(format!(r"{}\Hiddify\Hiddify.exe", pf)),
            PathBuf::from(format!(r"{}\Programs\Hiddify\Hiddify.exe", local)),
        ],
        "v2rayn" => vec![
            PathBuf::from(format!(r"{}\v2rayN\v2rayN.exe", pf)),
            PathBuf::from(format!(r"{}\Programs\v2rayN\v2rayN.exe", local)),
            PathBuf::from(format!(r"{}\Microsoft\WinGet\Links\v2rayN.exe", local)),
        ],
        "amnezia" => vec![
            PathBuf::from(format!(r"{}\AmneziaVPN\AmneziaVPN.exe", pf)),
            PathBuf::from(format!(r"{}\AmneziaVPN\AmneziaVPN.exe", pf86)),
        ],
        _ => vec![],
    }
}

pub fn resolve_variant_exe(variant: &AppVariant) -> Option<PathBuf> {
    if variant.key == "pycharm"
        && let Some(found) = find_pycharm_exe()
    {
        return Some(found);
    }

    if let Some(found) = candidate_paths_for_variant(variant.key)
        .into_iter()
        .find(|p| p.is_file())
    {
        return Some(found);
    }

    if variant.is_cli {
        let stem = variant
            .exe_name
            .strip_suffix(".exe")
            .unwrap_or(variant.exe_name);
        let cmd_name = format!("{}.cmd", stem);
        if let Some(found) = find_in_path(&[variant.exe_name, &cmd_name]) {
            return Some(found);
        }
    }

    None
}

pub fn resolve_installed_exe(spec: &AppSpec) -> Option<PathBuf> {
    let variant = active_variant_for_spec(spec);
    if let Some(found) = resolve_variant_exe(variant) {
        return Some(found);
    }
    if spec.exe_path.is_file() {
        let stem = variant
            .exe_name
            .strip_suffix(".exe")
            .unwrap_or(variant.exe_name);
        let cmd_name = format!("{}.cmd", stem);
        if spec
            .exe_path
            .file_name()
            .map(|f| {
                let s = f.to_string_lossy();
                s.eq_ignore_ascii_case(variant.exe_name)
                    || (variant.is_cli && s.eq_ignore_ascii_case(&cmd_name))
            })
            .unwrap_or(false)
        {
            return Some(spec.exe_path.clone());
        }
    }
    None
}

pub fn is_dev_tool_installed(tool: &DevToolSpec) -> bool {
    if find_in_path(tool.check_binaries).is_some() {
        return true;
    }
    let user = std::env::var("USERPROFILE").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let winget_links = PathBuf::from(format!(r"{}\Microsoft\WinGet\Links", local));

    for bin in tool.check_binaries {
        if winget_links.join(bin).is_file() {
            return true;
        }
    }

    let extra: Vec<PathBuf> = match tool.key {
        "git" => vec![PathBuf::from(format!(r"{}\Git\cmd\git.exe", pf))],
        "gh" => vec![PathBuf::from(format!(r"{}\GitHub CLI\gh.exe", pf))],
        "node" => vec![PathBuf::from(format!(r"{}\nodejs\node.exe", pf))],
        "bun" => vec![PathBuf::from(format!(r"{}\.bun\bin\bun.exe", user))],
        "uv" => vec![
            PathBuf::from(format!(r"{}\.local\bin\uv.exe", user)),
            PathBuf::from(format!(r"{}\.cargo\bin\uv.exe", user)),
        ],
        "rustup" => vec![PathBuf::from(format!(r"{}\.cargo\bin\rustc.exe", user))],
        "ollama" => vec![PathBuf::from(format!(r"{}\Programs\Ollama\ollama.exe", local))],
        "terminal" => vec![PathBuf::from(format!(
            r"{}\Microsoft\WindowsApps\wt.exe",
            local
        ))],
        "figma" => vec![PathBuf::from(format!(r"{}\Figma\Figma.exe", local))],
        "bruno" => vec![
            PathBuf::from(format!(r"{}\Programs\bruno\Bruno.exe", local)),
            PathBuf::from(format!(r"{}\Bruno\Bruno.exe", pf)),
        ],
        _ => vec![],
    };

    extra.into_iter().any(|p| p.is_file())
}

fn download_and_run_direct_installer(
    variant_key: &str,
    url: &str,
    file_name: &str,
) -> Result<String, String> {
    let dest = std::env::temp_dir().join(file_name);
    let dest_str = dest.to_string_lossy().replace('\'', "''");
    let url_esc = url.replace('\'', "''");

    let arg_list = match variant_key {
        "chrome" => "'/silent','/install'",
        _ => "'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'",
    };

    let ps = format!(
        "$ErrorActionPreference='Stop'; \
         [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing; \
         $p = Start-Process -FilePath '{}' -ArgumentList {} -Wait -PassThru; \
         exit $p.ExitCode",
        url_esc, dest_str, dest_str, arg_list
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Не удалось скачать установщик: {}", e))?;

    let _ = std::fs::remove_file(&dest);

    if out.status.success() {
        Ok("Установлено напрямую с официального сайта".to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("Установщик завершился с кодом {:?}", out.status.code())
        } else {
            err.lines().next().unwrap_or("Ошибка установки").to_string()
        })
    }
}

pub fn install_winget_package(winget_id: &str) -> Result<String, String> {
    let args = build_winget_install_args_for_id(winget_id);
    let out = Command::new("winget")
        .args(&args)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Ошибка запуска winget: {}", e))?;

    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
    // 0x8A15002B (-1978335189) = PACKAGE_ALREADY_INSTALLED; 0x8A150014 (-1978335212) = NO_APPLICABLE_UPDATE
    let already_ok = code == -1978335189
        || code == -1978335212
        || stdout.contains("already installed");

    if out.status.success() || already_ok {
        Ok(format!("Установлено через winget ({})", winget_id))
    } else {
        Err(format!("Не удалось установить {} через winget", winget_id))
    }
}

pub fn install_variant_silently(variant_key: &str) -> Result<String, String> {
    let variant = variant_by_key(variant_key)
        .ok_or_else(|| format!("Неизвестный пакет: {}", variant_key))?;

    if let Ok(msg) = install_winget_package(variant.winget_id) {
        return Ok(msg);
    }

    if let Some(url) = variant.direct_installer_url {
        let fname = format!("vibe_setup_{}.exe", variant.key);
        return download_and_run_direct_installer(variant.key, url, &fname);
    }

    Err(format!(
        "Не удалось установить {} через winget (проверь интернет или winget)",
        variant.winget_id
    ))
}

pub fn install_dev_tool_silently(tool_idx: usize) -> Result<String, String> {
    let tool = DEV_TOOLS
        .get(tool_idx)
        .ok_or_else(|| "Неизвестный инструмент".to_string())?;
    install_winget_package(tool.winget_id)
}

pub fn install_app_silently(id: AppId) -> Result<String, String> {
    install_variant_silently(default_variant_for_slot(id).key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_five_slots_have_official_winget_id_and_https_source() {
        let expected = [
            (AppId::Antigravity, "Google.Antigravity"),
            (AppId::Editor, "Microsoft.VisualStudioCode"),
            (AppId::Gemini, "Google.GeminiDesktop"),
            (AppId::Chrome, "Google.Chrome"),
            (AppId::Happ, "Happ.Happ"),
        ];

        for (id, expected_winget) in expected {
            let src = install_source_for(id);
            assert_eq!(src.id, id);
            assert_eq!(src.winget_id, expected_winget);
            assert!(src.official_page_url.starts_with("https://"));

            let args = build_winget_install_args(id);
            assert!(args.contains(&expected_winget.to_string()));
            assert!(args.contains(&"--silent".to_string()));
        }
    }

    #[test]
    fn test_all_five_slots_and_dev_tools_have_verified_official_winget_ids() {
        let agent_ids: Vec<&str> = variants_for_slot(AppId::Antigravity)
            .iter()
            .map(|v| v.winget_id)
            .collect();
        assert!(agent_ids.contains(&"Google.Antigravity"));
        assert!(agent_ids.contains(&"Anthropic.ClaudeCode"));
        assert!(agent_ids.contains(&"OpenAI.Codex"));

        let editor_ids: Vec<&str> = variants_for_slot(AppId::Editor)
            .iter()
            .map(|v| v.winget_id)
            .collect();
        assert!(editor_ids.contains(&"Microsoft.VisualStudioCode"));
        assert!(editor_ids.contains(&"JetBrains.PyCharm.Community"));
        assert!(editor_ids.contains(&"ZedIndustries.Zed"));
        assert!(editor_ids.contains(&"Anysphere.Cursor"));
        assert!(editor_ids.contains(&"Codeium.Windsurf"));

        let browser_ids: Vec<&str> = variants_for_slot(AppId::Chrome)
            .iter()
            .map(|v| v.winget_id)
            .collect();
        assert!(browser_ids.contains(&"Google.Chrome"));
        assert!(browser_ids.contains(&"Brave.Brave"));
        assert!(browser_ids.contains(&"Zen-Team.Zen-Browser"));
        assert!(browser_ids.contains(&"Perplexity.Comet"));

        let vpn_ids: Vec<&str> = variants_for_slot(AppId::Happ)
            .iter()
            .map(|v| v.winget_id)
            .collect();
        assert!(vpn_ids.contains(&"Happ.Happ"));
        assert!(vpn_ids.contains(&"Hiddify.HiddifyNext"));
        assert!(vpn_ids.contains(&"2dust.v2rayN"));
        assert!(vpn_ids.contains(&"AmneziaVPN.AmneziaVPN"));

        assert_eq!(DEV_TOOLS.len(), 10);
        assert!(DEV_TOOLS.iter().any(|t| t.winget_id == "Git.Git"));
        assert!(DEV_TOOLS.iter().any(|t| t.winget_id == "OpenJS.NodeJS.LTS"));
        assert!(DEV_TOOLS.iter().any(|t| t.winget_id == "astral-sh.uv"));
        assert!(DEV_TOOLS.iter().any(|t| t.winget_id == "Ollama.Ollama"));
    }
}
