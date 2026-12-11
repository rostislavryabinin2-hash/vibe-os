use crate::config::{AppId, AppSpec};
use std::path::PathBuf;
use std::process::{Command, Stdio};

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
        key: "cursor",
        slot: AppId::Antigravity,
        title: "Cursor",
        description: "ИИ-редактор кода с агентами и Composer",
        winget_id: "aur:cursor-bin",
        official_host: "cursor.com",
        direct_installer_url: None,
        official_page_url: "https://cursor.com",
        exe_name: "cursor",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "claude_code",
        slot: AppId::Antigravity,
        title: "Claude Code",
        description: "Терминальный ИИ-агент от Anthropic",
        winget_id: "npm:@anthropic-ai/claude-code",
        official_host: "claude.ai",
        direct_installer_url: None,
        official_page_url: "https://docs.anthropic.com/en/docs/claude-code",
        exe_name: "claude",
        is_cli: true,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "codex",
        slot: AppId::Antigravity,
        title: "Codex",
        description: "Терминальный ИИ-агент от OpenAI",
        winget_id: "npm:@openai/codex",
        official_host: "openai.com",
        direct_installer_url: None,
        official_page_url: "https://github.com/openai/codex",
        exe_name: "codex",
        is_cli: true,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "windsurf",
        slot: AppId::Antigravity,
        title: "Windsurf",
        description: "Агентная IDE Cascade",
        winget_id: "aur:windsurf",
        official_host: "windsurf.com",
        direct_installer_url: None,
        official_page_url: "https://windsurf.com",
        exe_name: "windsurf",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "antigravity",
        slot: AppId::Antigravity,
        title: "Antigravity",
        description: "Среда разработки с ИИ и агентами от Google",
        winget_id: "aur:antigravity-bin",
        official_host: "antigravity.google",
        direct_installer_url: None,
        official_page_url: "https://antigravity.google/download",
        exe_name: "antigravity",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const EDITOR_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "zed",
        slot: AppId::Editor,
        title: "Zed",
        description: "Молниеносный GPU-редактор на Rust (Arch Extra)",
        winget_id: "pacman:zed",
        official_host: "zed.dev",
        direct_installer_url: None,
        official_page_url: "https://zed.dev",
        exe_name: "zeditor",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "vscode",
        slot: AppId::Editor,
        title: "VS Code",
        description: "Классический редактор кода (Code - OSS)",
        winget_id: "pacman:code",
        official_host: "code.visualstudio.com",
        direct_installer_url: None,
        official_page_url: "https://code.visualstudio.com",
        exe_name: "code",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "neovim",
        slot: AppId::Editor,
        title: "Neovim",
        description: "Ультралёгкий терминальный редактор",
        winget_id: "pacman:neovim",
        official_host: "neovim.io",
        direct_installer_url: None,
        official_page_url: "https://neovim.io",
        exe_name: "nvim",
        is_cli: true,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "cursor_ed",
        slot: AppId::Editor,
        title: "Cursor",
        description: "ИИ-редактор кода на базе VS Code",
        winget_id: "aur:cursor-bin",
        official_host: "cursor.com",
        direct_installer_url: None,
        official_page_url: "https://cursor.com",
        exe_name: "cursor",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "pycharm",
        slot: AppId::Editor,
        title: "PyCharm",
        description: "Профессиональная Python IDE от JetBrains",
        winget_id: "pacman:pycharm-community-edition",
        official_host: "jetbrains.com",
        direct_installer_url: None,
        official_page_url: "https://jetbrains.com/pycharm",
        exe_name: "pycharm",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const AI_CHAT_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "gemini",
        slot: AppId::Gemini,
        title: "Gemini",
        description: "Веб-приложение Google Gemini (отдельное окно)",
        winget_id: "pacman:chromium",
        official_host: "gemini.google.com",
        direct_installer_url: None,
        official_page_url: "https://gemini.google.com",
        exe_name: "chromium",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "claude",
        slot: AppId::Gemini,
        title: "Claude",
        description: "Веб-приложение Anthropic Claude",
        winget_id: "pacman:chromium",
        official_host: "claude.ai",
        direct_installer_url: None,
        official_page_url: "https://claude.ai",
        exe_name: "chromium",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "chatgpt",
        slot: AppId::Gemini,
        title: "ChatGPT",
        description: "Веб-приложение OpenAI ChatGPT",
        winget_id: "pacman:chromium",
        official_host: "chatgpt.com",
        direct_installer_url: None,
        official_page_url: "https://chatgpt.com",
        exe_name: "chromium",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "lmstudio",
        slot: AppId::Gemini,
        title: "LM Studio",
        description: "Локальные LLM-модели на ноутбуке",
        winget_id: "aur:lmstudio",
        official_host: "lmstudio.ai",
        direct_installer_url: None,
        official_page_url: "https://lmstudio.ai",
        exe_name: "lmstudio",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "cherrystudio",
        slot: AppId::Gemini,
        title: "Cherry Studio",
        description: "Универсальный клиент OpenAI / Claude / Ollama",
        winget_id: "aur:cherry-studio-bin",
        official_host: "cherry-ai.com",
        direct_installer_url: None,
        official_page_url: "https://cherry-ai.com",
        exe_name: "cherry-studio",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const BROWSER_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "chrome",
        slot: AppId::Chrome,
        title: "Chromium",
        description: "Лёгкий браузер с изолированным профилем",
        winget_id: "pacman:chromium",
        official_host: "chromium.org",
        direct_installer_url: None,
        official_page_url: "https://chromium.org",
        exe_name: "chromium",
        is_cli: false,
        supports_chromium_profile: true,
    },
    AppVariant {
        key: "brave",
        slot: AppId::Chrome,
        title: "Brave",
        description: "Быстрый приватный браузер без рекламы",
        winget_id: "aur:brave-bin",
        official_host: "brave.com",
        direct_installer_url: None,
        official_page_url: "https://brave.com",
        exe_name: "brave",
        is_cli: false,
        supports_chromium_profile: true,
    },
    AppVariant {
        key: "zen",
        slot: AppId::Chrome,
        title: "Zen Browser",
        description: "Минималистичный браузер на базе Firefox",
        winget_id: "aur:zen-browser-bin",
        official_host: "zen-browser.app",
        direct_installer_url: None,
        official_page_url: "https://zen-browser.app",
        exe_name: "zen-browser",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "firefox",
        slot: AppId::Chrome,
        title: "Firefox",
        description: "Классический открытый браузер (Arch Extra)",
        winget_id: "pacman:firefox",
        official_host: "mozilla.org",
        direct_installer_url: None,
        official_page_url: "https://firefox.com",
        exe_name: "firefox",
        is_cli: false,
        supports_chromium_profile: false,
    },
];

const VPN_VARIANTS: &[AppVariant] = &[
    AppVariant {
        key: "hiddify",
        slot: AppId::Happ,
        title: "Hiddify",
        description: "Кроссплатформенный VPN и прокси клиент",
        winget_id: "aur:hiddify-next-bin",
        official_host: "hiddify.com",
        direct_installer_url: None,
        official_page_url: "https://github.com/hiddify/hiddify-app",
        exe_name: "hiddify",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "singbox",
        slot: AppId::Happ,
        title: "sing-box",
        description: "Нативный системный TUN-прокси (Arch Extra)",
        winget_id: "pacman:sing-box",
        official_host: "sing-box.sagernet.org",
        direct_installer_url: None,
        official_page_url: "https://sing-box.sagernet.org",
        exe_name: "sing-box",
        is_cli: true,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "amnezia",
        slot: AppId::Happ,
        title: "AmneziaVPN",
        description: "Защищённый VPN-клиент с обфускацией",
        winget_id: "aur:amneziavpn-bin",
        official_host: "amnezia.org",
        direct_installer_url: None,
        official_page_url: "https://amnezia.org",
        exe_name: "AmneziaVPN",
        is_cli: false,
        supports_chromium_profile: false,
    },
    AppVariant {
        key: "v2rayn",
        slot: AppId::Happ,
        title: "Nekoray",
        description: "Гибкий прокси-клиент с поддержкой gRPC/REALITY",
        winget_id: "aur:nekoray-bin",
        official_host: "github.com",
        direct_installer_url: None,
        official_page_url: "https://github.com/MatsuriDayo/nekoray",
        exe_name: "nekoray",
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
        winget_id: "pacman:git",
        official_host: "git-scm.com",
        check_binaries: &["git"],
    },
    DevToolSpec {
        key: "gh",
        title: "GitHub CLI",
        subtitle: "Репозитории, PR и релизы из терминала",
        subtitle_en: "Repos, PRs & releases from terminal",
        winget_id: "pacman:github-cli",
        official_host: "cli.github.com",
        check_binaries: &["gh"],
    },
    DevToolSpec {
        key: "nodejs",
        title: "Node.js + npm",
        subtitle: "Среда JS/TS и менеджер пакетов",
        subtitle_en: "JavaScript / TypeScript runtime & npm",
        winget_id: "pacman:nodejs npm",
        official_host: "nodejs.org",
        check_binaries: &["node"],
    },
    DevToolSpec {
        key: "bun",
        title: "Bun",
        subtitle: "Быстрый JS-рантайм и бандлер",
        subtitle_en: "All-in-one fast JS runtime & bundler",
        winget_id: "script:curl -fsSL https://bun.sh/install | bash",
        official_host: "bun.sh",
        check_binaries: &["bun"],
    },
    DevToolSpec {
        key: "uv",
        title: "uv (Python)",
        subtitle: "Сверхбыстрый менеджер Python и venv",
        subtitle_en: "Ultra-fast Python package & venv manager",
        winget_id: "pacman:uv",
        official_host: "astral.sh",
        check_binaries: &["uv"],
    },
    DevToolSpec {
        key: "rust",
        title: "Rust",
        subtitle: "Компилятор rustc и тулчейн cargo",
        subtitle_en: "rustc compiler & cargo toolchain",
        winget_id: "pacman:rustup",
        official_host: "rust-lang.org",
        check_binaries: &["rustc", "cargo"],
    },
    DevToolSpec {
        key: "ollama",
        title: "Ollama",
        subtitle: "Запуск локальных ИИ-моделей в фоне",
        subtitle_en: "Run local LLMs in the background",
        winget_id: "pacman:ollama",
        official_host: "ollama.com",
        check_binaries: &["ollama"],
    },
    DevToolSpec {
        key: "terminal",
        title: "Alacritty",
        subtitle: "GPU-ускоренный минимальный терминал",
        subtitle_en: "GPU-accelerated minimal terminal",
        winget_id: "pacman:alacritty",
        official_host: "alacritty.org",
        check_binaries: &["alacritty"],
    },
    DevToolSpec {
        key: "docker",
        title: "Docker",
        subtitle: "Контейнеры для локальной разработки",
        subtitle_en: "Containers for local dev",
        winget_id: "pacman:docker",
        official_host: "docker.com",
        check_binaries: &["docker"],
    },
    DevToolSpec {
        key: "bruno",
        title: "Bruno API",
        subtitle: "Быстрый локальный API-клиент",
        subtitle_en: "Fast local API client (Postman alt)",
        winget_id: "aur:bruno-bin",
        official_host: "usebruno.com",
        check_binaries: &["bruno"],
    },
];

pub fn variants_for_slot(slot: AppId) -> &'static [AppVariant] {
    match slot {
        AppId::Antigravity => AGENT_VARIANTS,
        AppId::Editor => EDITOR_VARIANTS,
        AppId::Gemini => AI_CHAT_VARIANTS,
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
        .flat_map(|s| variants_for_slot(*s).iter())
        .find(|v| v.key == key)
}

pub fn active_variant_for_spec(spec: &AppSpec) -> &'static AppVariant {
    if !spec.variant_key.is_empty()
        && let Some(v) = variant_by_key(&spec.variant_key)
        && v.slot == spec.id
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

fn find_in_path(bin: &str) -> Option<PathBuf> {
    if bin.is_empty() {
        return None;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/vibe".to_string());
    let extra_dirs = [
        PathBuf::from("/usr/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from(format!("{}/.local/bin", home)),
        PathBuf::from(format!("{}/.cargo/bin", home)),
        PathBuf::from(format!("{}/.bun/bin", home)),
        PathBuf::from(format!("{}/.npm-global/bin", home)),
    ];
    for dir in &extra_dirs {
        let cand = dir.join(bin);
        if cand.is_file() {
            return Some(cand);
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let cand = dir.join(bin);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

pub fn resolve_variant_exe(variant: &AppVariant) -> Option<PathBuf> {
    find_in_path(variant.exe_name)
}

pub fn resolve_installed_exe(spec: &AppSpec) -> Option<PathBuf> {
    if spec.exe_path.is_file() {
        return Some(spec.exe_path.clone());
    }
    let variant = active_variant_for_spec(spec);
    resolve_variant_exe(variant)
}

pub fn is_dev_tool_installed(tool: &DevToolSpec) -> bool {
    tool.check_binaries.iter().any(|b| find_in_path(b).is_some())
}

fn run_linux_install_spec(spec: &str) -> Result<String, String> {
    if let Some(pkgs) = spec.strip_prefix("pacman:") {
        let mut cmd = Command::new("sudo");
        cmd.args(["-n", "pacman", "-S", "--noconfirm", "--needed"]);
        for p in pkgs.split_whitespace() {
            cmd.arg(p);
        }
        let out = cmd
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("pacman error: {}", e))?;
        if out.status.success() {
            return Ok("pacman".into());
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if let Some(pkg) = spec.strip_prefix("npm:") {
        let out = Command::new("npm")
            .args(["install", "-g", pkg])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("npm error (install Node.js first): {}", e))?;
        if out.status.success() {
            return Ok("npm".into());
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if let Some(sh) = spec.strip_prefix("script:") {
        let out = Command::new("sh")
            .args(["-c", sh])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("installer script error: {}", e))?;
        if out.status.success() {
            return Ok("installer".into());
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if let Some(aur_pkg) = spec.strip_prefix("aur:") {
        let helper = find_in_path("yay").or_else(|| find_in_path("paru"));
        let Some(helper_bin) = helper else {
            return Err(format!("AUR helper (yay/paru) not found for {}", aur_pkg));
        };
        let out = Command::new(helper_bin)
            .args(["-S", "--noconfirm", "--needed", aur_pkg])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("AUR install error: {}", e))?;
        if out.status.success() {
            return Ok("AUR".into());
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Err(format!("Unsupported install spec: {}", spec))
}

pub fn install_variant_silently(variant_key: &str) -> Result<String, String> {
    let v = variant_by_key(variant_key).ok_or_else(|| format!("Unknown app: {}", variant_key))?;
    run_linux_install_spec(v.winget_id)
}

pub fn install_dev_tool_silently(tool_idx: usize) -> Result<String, String> {
    let tool = DEV_TOOLS
        .get(tool_idx)
        .ok_or_else(|| "Unknown dev tool".to_string())?;
    run_linux_install_spec(tool.winget_id)
}

pub fn install_app_silently(id: AppId) -> Result<String, String> {
    let v = default_variant_for_slot(id);
    run_linux_install_spec(v.winget_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_five_linux_slots_and_dev_tools_have_valid_specs() {
        for slot in AppId::ALL {
            let vars = variants_for_slot(slot);
            assert!(!vars.is_empty());
            for v in vars {
                assert!(
                    v.winget_id.starts_with("pacman:")
                        || v.winget_id.starts_with("aur:")
                        || v.winget_id.starts_with("npm:")
                        || v.winget_id.starts_with("script:"),
                    "invalid Linux install spec for {}: {}",
                    v.key,
                    v.winget_id
                );
            }
        }
        assert_eq!(DEV_TOOLS.len(), 10);
    }
}
