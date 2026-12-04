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
}

const IDE_VARIANTS: &[AppVariant] = &[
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
    },
    AppVariant {
        key: "cursor",
        slot: AppId::Antigravity,
        title: "Cursor",
        description: "ИИ-редактор кода с автокомплитом и агентом",
        winget_id: "Anysphere.Cursor",
        official_host: "cursor.com",
        direct_installer_url: None,
        official_page_url: "https://cursor.com/downloads",
        exe_name: "Cursor.exe",
        is_cli: false,
    },
    AppVariant {
        key: "windsurf",
        slot: AppId::Antigravity,
        title: "Windsurf",
        description: "Агентная среда разработки с Cascade",
        winget_id: "Codeium.Windsurf",
        official_host: "windsurf.com",
        direct_installer_url: None,
        official_page_url: "https://windsurf.com/download",
        exe_name: "Windsurf.exe",
        is_cli: false,
    },
    AppVariant {
        key: "vscode",
        slot: AppId::Antigravity,
        title: "VS Code",
        description: "Классический лёгкий редактор кода от Microsoft",
        winget_id: "Microsoft.VisualStudioCode",
        official_host: "code.visualstudio.com",
        direct_installer_url: None,
        official_page_url: "https://code.visualstudio.com/",
        exe_name: "Code.exe",
        is_cli: false,
    },
    AppVariant {
        key: "zed",
        slot: AppId::Antigravity,
        title: "Zed",
        description: "Сверхбыстрый редактор кода на Rust с минимальным потреблением ОЗУ",
        winget_id: "ZedIndustries.Zed",
        official_host: "zed.dev",
        direct_installer_url: None,
        official_page_url: "https://zed.dev/download",
        exe_name: "Zed.exe",
        is_cli: false,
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
    },
    AppVariant {
        key: "cherry",
        slot: AppId::Gemini,
        title: "Cherry Studio",
        description: "Мультимодельный десктоп-клиент (OpenAI, Claude, DeepSeek, Ollama)",
        winget_id: "kangfenmao.CherryStudio",
        official_host: "cherry-ai.com",
        direct_installer_url: None,
        official_page_url: "https://cherry-ai.com/",
        exe_name: "Cherry Studio.exe",
        is_cli: false,
    },
];

const CHROME_VARIANTS: &[AppVariant] = &[AppVariant {
    key: "chrome",
    slot: AppId::Chrome,
    title: "Chrome",
    description: "Чистый браузер с изолированным профилем на диске V:",
    winget_id: "Google.Chrome",
    official_host: "google.com/chrome",
    direct_installer_url: Some("https://dl.google.com/chrome/install/ChromeStandaloneSetup64.exe"),
    official_page_url: "https://www.google.com/chrome/",
    exe_name: "chrome.exe",
    is_cli: false,
}];

const HAPP_VARIANTS: &[AppVariant] = &[AppVariant {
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
}];

pub fn variants_for_slot(slot: AppId) -> &'static [AppVariant] {
    match slot {
        AppId::Antigravity => IDE_VARIANTS,
        AppId::Gemini => ASSISTANT_VARIANTS,
        AppId::Chrome => CHROME_VARIANTS,
        AppId::Happ => HAPP_VARIANTS,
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
        "cursor" => vec![
            PathBuf::from(format!(r"{}\Programs\cursor\Cursor.exe", local)),
            PathBuf::from(format!(r"{}\cursor\Cursor.exe", pf)),
        ],
        "windsurf" => vec![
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
            PathBuf::from(format!(r"{}\Programs\Cherry Studio\Cherry Studio.exe", local)),
            PathBuf::from(format!(r"{}\Cherry Studio\Cherry Studio.exe", pf)),
        ],
        "chrome" => vec![
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", pf)),
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", pf86)),
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", local)),
        ],
        "happ" => vec![
            PathBuf::from(format!(r"{}\FlyFrogLLC\Happ\Happ.exe", pf)),
            PathBuf::from(format!(r"{}\Happ\Happ.exe", pf)),
            PathBuf::from(format!(r"{}\Programs\Happ\Happ.exe", local)),
            PathBuf::from(format!(r"{}\Happ\Happ.exe", local)),
        ],
        _ => vec![],
    }
}

pub fn resolve_variant_exe(variant: &AppVariant) -> Option<PathBuf> {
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

/// Checks the active variant's standard paths first, then `spec.exe_path` as fallback.
pub fn resolve_installed_exe(spec: &AppSpec) -> Option<PathBuf> {
    let variant = active_variant_for_spec(spec);
    if let Some(found) = resolve_variant_exe(variant) {
        return Some(found);
    }
    // Only fall back to spec.exe_path if it matches the active variant's exe_name
    if spec.exe_path.is_file()
        && spec
            .exe_path
            .file_name()
            .map(|f| f.to_string_lossy().eq_ignore_ascii_case(variant.exe_name))
            .unwrap_or(false)
    {
        return Some(spec.exe_path.clone());
    }
    None
}

fn download_and_run_direct_installer(url: &str, file_name: &str) -> Result<String, String> {
    let dest = std::env::temp_dir().join(file_name);
    let dest_str = dest.to_string_lossy().replace('\'', "''");
    let url_esc = url.replace('\'', "''");

    let ps = format!(
        "$ErrorActionPreference='Stop'; \
         [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing; \
         $p = Start-Process -FilePath '{}' -ArgumentList '/silent','/install','/S' -Wait -PassThru; \
         exit $p.ExitCode",
        url_esc, dest_str, dest_str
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

/// Silently downloads and installs a specific app variant from its official source without opening a browser.
pub fn install_variant_silently(variant_key: &str) -> Result<String, String> {
    let variant = variant_by_key(variant_key)
        .ok_or_else(|| format!("Неизвестный пакет: {}", variant_key))?;
    let args = build_winget_install_args_for_id(variant.winget_id);

    let winget_result = Command::new("winget")
        .args(&args)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Ok(out) = winget_result
        && out.status.success()
    {
        return Ok(format!("Установлено через winget ({})", variant.winget_id));
    }

    if let Some(url) = variant.direct_installer_url {
        let fname = format!("vibe_setup_{}.exe", variant.key);
        return download_and_run_direct_installer(url, &fname);
    }

    Err(format!(
        "Не удалось установить {} через winget (проверь интернет или winget)",
        variant.winget_id
    ))
}

pub fn install_app_silently(id: AppId) -> Result<String, String> {
    install_variant_silently(default_variant_for_slot(id).key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_four_apps_have_official_winget_id_and_https_source() {
        let expected = [
            (AppId::Antigravity, "Google.Antigravity"),
            (AppId::Gemini, "Google.GeminiDesktop"),
            (AppId::Chrome, "Google.Chrome"),
            (AppId::Happ, "Happ.Happ"),
        ];

        for (id, expected_winget) in expected {
            let src = install_source_for(id);
            assert_eq!(src.id, id);
            assert_eq!(src.winget_id, expected_winget);
            assert!(src.official_page_url.starts_with("https://"));
            if let Some(direct) = src.direct_installer_url {
                assert!(direct.starts_with("https://"));
            }

            let args = build_winget_install_args(id);
            assert!(args.contains(&"install".to_string()));
            assert!(args.contains(&expected_winget.to_string()));
            assert!(args.contains(&"--accept-package-agreements".to_string()));
            assert!(args.contains(&"--accept-source-agreements".to_string()));
            assert!(args.contains(&"--silent".to_string()));
        }
    }

    #[test]
    fn test_slot_variants_include_claude_codex_cursor_windsurf_chatgpt_with_official_winget_ids() {
        let ide_variants = variants_for_slot(AppId::Antigravity);
        let ide_ids: Vec<&str> = ide_variants.iter().map(|v| v.winget_id).collect();
        assert!(ide_ids.contains(&"Google.Antigravity"));
        assert!(ide_ids.contains(&"Anthropic.ClaudeCode"));
        assert!(ide_ids.contains(&"OpenAI.Codex"));
        assert!(ide_ids.contains(&"Anysphere.Cursor"));
        assert!(ide_ids.contains(&"Codeium.Windsurf"));
        assert!(ide_ids.contains(&"Microsoft.VisualStudioCode"));

        let ai_variants = variants_for_slot(AppId::Gemini);
        let ai_ids: Vec<&str> = ai_variants.iter().map(|v| v.winget_id).collect();
        assert!(ai_ids.contains(&"Google.GeminiDesktop"));
        assert!(ai_ids.contains(&"Anthropic.Claude"));
        assert!(ai_ids.contains(&"OpenAI.ChatGPT"));
        assert!(ai_ids.contains(&"ElementLabs.LMStudio"));
        assert!(ai_ids.contains(&"kangfenmao.CherryStudio"));

        for v in ide_variants.iter().chain(ai_variants.iter()) {
            assert!(v.official_page_url.starts_with("https://"));
            assert!(!v.exe_name.is_empty());
        }
    }
}
