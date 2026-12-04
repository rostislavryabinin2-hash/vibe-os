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

pub fn install_source_for(id: AppId) -> AppInstallSource {
    match id {
        AppId::Antigravity => AppInstallSource {
            id,
            winget_id: "Google.Antigravity",
            official_host: "antigravity.google",
            direct_installer_url: None,
            official_page_url: "https://antigravity.google/download",
        },
        AppId::Gemini => AppInstallSource {
            id,
            winget_id: "Google.GeminiDesktop",
            official_host: "gemini.google/desktop",
            direct_installer_url: None,
            official_page_url: "https://gemini.google/desktop",
        },
        AppId::Chrome => AppInstallSource {
            id,
            winget_id: "Google.Chrome",
            official_host: "google.com/chrome",
            direct_installer_url: Some(
                "https://dl.google.com/chrome/install/ChromeStandaloneSetup64.exe",
            ),
            official_page_url: "https://www.google.com/chrome/",
        },
        AppId::Happ => AppInstallSource {
            id,
            winget_id: "Happ.Happ",
            official_host: "github.com/Happ-proxy",
            direct_installer_url: Some(
                "https://github.com/Happ-proxy/happ-desktop/releases/latest/download/setup-Happ.x64.exe",
            ),
            official_page_url: "https://github.com/Happ-proxy/happ-desktop/releases",
        },
    }
}

pub fn build_winget_install_args(id: AppId) -> Vec<String> {
    let src = install_source_for(id);
    vec![
        "install".into(),
        "--id".into(),
        src.winget_id.into(),
        "-e".into(),
        "--source".into(),
        "winget".into(),
        "--accept-package-agreements".into(),
        "--accept-source-agreements".into(),
        "--silent".into(),
    ]
}

fn candidate_paths_for(id: AppId) -> Vec<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let pf86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());

    match id {
        AppId::Antigravity => vec![
            PathBuf::from(format!(r"{}\Programs\antigravity\Antigravity.exe", local)),
            PathBuf::from(format!(r"{}\Antigravity\Antigravity.exe", pf)),
        ],
        AppId::Gemini => vec![
            PathBuf::from(format!(r"{}\Google\Gemini\Gemini.exe", local)),
            PathBuf::from(format!(r"{}\Programs\Gemini\Gemini.exe", local)),
            PathBuf::from(format!(r"{}\Google\Gemini\Gemini.exe", pf)),
        ],
        AppId::Chrome => vec![
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", pf)),
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", pf86)),
            PathBuf::from(format!(r"{}\Google\Chrome\Application\chrome.exe", local)),
        ],
        AppId::Happ => vec![
            PathBuf::from(format!(r"{}\FlyFrogLLC\Happ\Happ.exe", pf)),
            PathBuf::from(format!(r"{}\Happ\Happ.exe", pf)),
            PathBuf::from(format!(r"{}\Programs\Happ\Happ.exe", local)),
            PathBuf::from(format!(r"{}\Happ\Happ.exe", local)),
        ],
    }
}

/// Checks `spec.exe_path` first, then standard Windows install locations for that app.
pub fn resolve_installed_exe(spec: &AppSpec) -> Option<PathBuf> {
    if spec.exe_path.is_file() {
        return Some(spec.exe_path.clone());
    }
    candidate_paths_for(spec.id)
        .into_iter()
        .find(|p| p.is_file())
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

/// Silently downloads and installs an app from its official source without opening a browser:
/// 1) Official Windows `winget` package (`Google.Antigravity`, `Google.GeminiDesktop`, `Google.Chrome`, `Happ.Happ`).
/// 2) Direct official HTTPS installer fallback if `winget` fails and a direct installer URL exists.
pub fn install_app_silently(id: AppId) -> Result<String, String> {
    let src = install_source_for(id);
    let args = build_winget_install_args(id);

    let winget_result = Command::new("winget")
        .args(&args)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Ok(out) = winget_result {
        if out.status.success() {
            return Ok(format!("Установлено через winget ({})", src.winget_id));
        }
    }

    if let Some(url) = src.direct_installer_url {
        let fname = format!("vibe_setup_{}.exe", id.short_code().to_ascii_lowercase());
        return download_and_run_direct_installer(url, &fname);
    }

    Err(format!(
        "Не удалось установить {} через winget (проверь интернет или winget)",
        src.winget_id
    ))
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
}
