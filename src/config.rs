use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppId {
    Antigravity,
    Editor,
    Gemini,
    Chrome,
    Happ,
}

impl AppId {
    pub const COUNT: usize = 5;

    pub const ALL: [AppId; Self::COUNT] = [
        AppId::Antigravity,
        AppId::Editor,
        AppId::Gemini,
        AppId::Chrome,
        AppId::Happ,
    ];

    pub fn index(self) -> usize {
        match self {
            AppId::Antigravity => 0,
            AppId::Editor => 1,
            AppId::Gemini => 2,
            AppId::Chrome => 3,
            AppId::Happ => 4,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub fn short_code(self) -> &'static str {
        match self {
            AppId::Antigravity => "AGY",
            AppId::Editor => "IDE",
            AppId::Gemini => "AI",
            AppId::Chrome => "WEB",
            AppId::Happ => "VPN",
        }
    }

    pub fn role_title(self) -> &'static str {
        match self {
            AppId::Antigravity => "ИИ-агент",
            AppId::Editor => "Редактор кода",
            AppId::Gemini => "Десктоп ИИ",
            AppId::Chrome => "Браузер",
            AppId::Happ => "VPN и прокси",
        }
    }

    pub fn role_title_en(self) -> &'static str {
        match self {
            AppId::Antigravity => "AI Agent",
            AppId::Editor => "Code Editor",
            AppId::Gemini => "Desktop AI",
            AppId::Chrome => "Browser",
            AppId::Happ => "VPN & Proxy",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSpec {
    pub id: AppId,
    pub label: String,
    #[serde(default)]
    pub variant_key: String,
    pub exe_path: PathBuf,
    pub args: Vec<String>,
    pub protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VibeConfig {
    pub vhdx_path: PathBuf,
    pub drive_letter: char,
    pub size_gb: u64,
    pub apps: Vec<AppSpec>,
    pub stop_services: Vec<String>,
    pub idle_diet_secs: u64,
    #[serde(default = "default_theme_accent")]
    pub theme_accent: String,
    #[serde(default = "default_surface_style")]
    pub surface_style: String,
    #[serde(default = "default_ui_lang")]
    pub ui_lang: String,
    #[serde(default)]
    pub tutorial_seen: bool,
}

fn default_theme_accent() -> String {
    "mint".to_string()
}

fn default_surface_style() -> String {
    "glass".to_string()
}

/// Auto-detects Russian vs English from the current OS UI language so international
/// GitHub users launch straight into English while Russian systems default to Russian.
pub fn default_ui_lang() -> String {
    #[cfg(windows)]
    {
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        if (lang_id & 0x03FF) == 0x19 {
            "ru".to_string()
        } else {
            "en".to_string()
        }
    }
    #[cfg(not(windows))]
    {
        let env_lang = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if env_lang.starts_with("ru") {
            "ru".to_string()
        } else {
            "en".to_string()
        }
    }
}

impl VibeConfig {
    pub fn default_for_current_machine() -> Self {
        #[cfg(windows)]
        {
            let user_profile = std::env::var("USERPROFILE")
                .unwrap_or_else(|_| r"C:\Users\Public".to_string());
            let local_app_data = std::env::var("LOCALAPPDATA")
                .unwrap_or_else(|_| format!(r"{}\AppData\Local", user_profile));

            Self {
                vhdx_path: PathBuf::from(format!(r"{}\VibeOS\vibe-disk.vhdx", user_profile)),
                drive_letter: 'V',
                size_gb: 50,
                idle_diet_secs: 60,
                theme_accent: default_theme_accent(),
                surface_style: default_surface_style(),
                ui_lang: default_ui_lang(),
                tutorial_seen: false,
                apps: vec![
                    AppSpec {
                        id: AppId::Antigravity,
                        label: "Antigravity".to_string(),
                        variant_key: "antigravity".to_string(),
                        exe_path: PathBuf::from(format!(
                            r"{}\Programs\antigravity\Antigravity.exe",
                            local_app_data
                        )),
                        args: vec![],
                        protected: true,
                    },
                    AppSpec {
                        id: AppId::Editor,
                        label: "VS Code".to_string(),
                        variant_key: "vscode".to_string(),
                        exe_path: PathBuf::from(format!(
                            r"{}\Programs\Microsoft VS Code\Code.exe",
                            local_app_data
                        )),
                        args: vec![],
                        protected: true,
                    },
                    AppSpec {
                        id: AppId::Gemini,
                        label: "Gemini".to_string(),
                        variant_key: "gemini".to_string(),
                        exe_path: PathBuf::from(format!(
                            r"{}\Google\Gemini\Gemini.exe",
                            local_app_data
                        )),
                        args: vec![],
                        protected: false,
                    },
                    AppSpec {
                        id: AppId::Chrome,
                        label: "Chrome".to_string(),
                        variant_key: "chrome".to_string(),
                        exe_path: PathBuf::from(
                            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                        ),
                        args: vec![
                            "--user-data-dir=V:\\chrome-profile".to_string(),
                            "--no-first-run".to_string(),
                            "--disable-background-mode".to_string(),
                        ],
                        protected: false,
                    },
                    AppSpec {
                        id: AppId::Happ,
                        label: "Happ".to_string(),
                        variant_key: "happ".to_string(),
                        exe_path: PathBuf::from(r"C:\Program Files\FlyFrogLLC\Happ\Happ.exe"),
                        args: vec![],
                        protected: true,
                    },
                ],
                stop_services: vec![
                    "WSearch".to_string(),
                    "SysMain".to_string(),
                    "DiagTrack".to_string(),
                    "MapsBroker".to_string(),
                    "WerSvc".to_string(),
                    "TabletInputService".to_string(),
                ],
            }
        }
        #[cfg(not(windows))]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home/vibe".to_string());
            let profile_arg = format!("--user-data-dir={}/VibeOS/chrome-profile", home);
            Self {
                vhdx_path: PathBuf::from(format!("{}/VibeOS", home)),
                drive_letter: 'V',
                size_gb: 50,
                idle_diet_secs: 60,
                theme_accent: default_theme_accent(),
                surface_style: default_surface_style(),
                ui_lang: default_ui_lang(),
                tutorial_seen: false,
                apps: vec![
                    AppSpec {
                        id: AppId::Antigravity,
                        label: "Cursor".to_string(),
                        variant_key: "cursor".to_string(),
                        exe_path: PathBuf::from("/usr/bin/cursor"),
                        args: vec![],
                        protected: true,
                    },
                    AppSpec {
                        id: AppId::Editor,
                        label: "Zed".to_string(),
                        variant_key: "zed".to_string(),
                        exe_path: PathBuf::from("/usr/bin/zeditor"),
                        args: vec![],
                        protected: true,
                    },
                    AppSpec {
                        id: AppId::Gemini,
                        label: "Gemini".to_string(),
                        variant_key: "gemini".to_string(),
                        exe_path: PathBuf::from("/usr/bin/chromium"),
                        args: vec!["--app=https://gemini.google.com".to_string()],
                        protected: false,
                    },
                    AppSpec {
                        id: AppId::Chrome,
                        label: "Chromium".to_string(),
                        variant_key: "chrome".to_string(),
                        exe_path: PathBuf::from("/usr/bin/chromium"),
                        args: vec![profile_arg, "--no-first-run".to_string()],
                        protected: false,
                    },
                    AppSpec {
                        id: AppId::Happ,
                        label: "Hiddify".to_string(),
                        variant_key: "hiddify".to_string(),
                        exe_path: PathBuf::from("/usr/bin/hiddify"),
                        args: vec![],
                        protected: true,
                    },
                ],
                stop_services: Vec::new(),
            }
        }
    }

    pub fn app(&self, id: AppId) -> Option<&AppSpec> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn app_mut(&mut self, id: AppId) -> Option<&mut AppSpec> {
        self.apps.iter_mut().find(|a| a.id == id)
    }

    pub fn projects_dir(&self) -> PathBuf {
        #[cfg(windows)]
        {
            PathBuf::from(format!(r"{}:\projects", self.drive_letter.to_ascii_uppercase()))
        }
        #[cfg(not(windows))]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home/vibe".to_string());
            PathBuf::from(format!("{}/VibeOS/projects", home))
        }
    }

    /// Returns `V:\projects` when the VHDX drive is mounted, or `%USERPROFILE%\VibeOS\projects`
    /// in Safe Mode on Windows; on Linux always uses `~/VibeOS/projects`.
    pub fn effective_projects_dir(&self) -> PathBuf {
        #[cfg(windows)]
        {
            let drive_root = PathBuf::from(format!(r"{}:\", self.drive_letter.to_ascii_uppercase()));
            if drive_root.exists() {
                self.projects_dir()
            } else {
                let user_profile = std::env::var("USERPROFILE")
                    .unwrap_or_else(|_| r"C:\Users\Public".to_string());
                PathBuf::from(format!(r"{}\VibeOS\projects", user_profile))
            }
        }
        #[cfg(not(windows))]
        {
            self.projects_dir()
        }
    }

    pub fn chrome_profile_dir(&self) -> PathBuf {
        #[cfg(windows)]
        {
            PathBuf::from(format!(
                r"{}:\chrome-profile",
                self.drive_letter.to_ascii_uppercase()
            ))
        }
        #[cfg(not(windows))]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home/vibe".to_string());
            PathBuf::from(format!("{}/VibeOS/chrome-profile", home))
        }
    }

    pub fn restore_state_path() -> PathBuf {
        #[cfg(windows)]
        {
            let local_app_data = std::env::var("LOCALAPPDATA")
                .unwrap_or_else(|_| r"C:\Users\Public\AppData\Local".to_string());
            PathBuf::from(format!(r"{}\VibeOS\restore_state.json", local_app_data))
        }
        #[cfg(not(windows))]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home/vibe".to_string());
            PathBuf::from(format!("{}/.config/vibe-os/restore_state.json", home))
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        fs::write(path, encoded)
    }

    /// Backfills any newly introduced default slots (e.g. `Editor`) when loading an older config.
    fn ensure_all_slots(&mut self) {
        let defaults = Self::default_for_current_machine();
        for def_app in defaults.apps {
            if !self.apps.iter().any(|a| a.id == def_app.id) {
                let pos = def_app.id.index().min(self.apps.len());
                self.apps.insert(pos, def_app);
            }
        }
    }

    pub fn load_or_create(path: &Path) -> io::Result<Self> {
        if path.exists() {
            let raw = fs::read_to_string(path)?;
            let mut cfg: Self = toml::from_str(&raw)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            cfg.ensure_all_slots();
            Ok(cfg)
        } else {
            let cfg = Self::default_for_current_machine();
            cfg.save(path)?;
            Ok(cfg)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_contains_five_roles_and_chrome_vhdx_profile() {
        let cfg = VibeConfig::default_for_current_machine();
        assert_eq!(cfg.drive_letter, 'V');
        assert_eq!(cfg.size_gb, 50);
        assert_eq!(cfg.idle_diet_secs, 60);
        assert_eq!(cfg.apps.len(), 5);

        let ids: Vec<AppId> = cfg.apps.iter().map(|a| a.id).collect();
        assert_eq!(
            ids,
            vec![
                AppId::Antigravity,
                AppId::Editor,
                AppId::Gemini,
                AppId::Chrome,
                AppId::Happ
            ]
        );

        let chrome = cfg.apps.iter().find(|a| a.id == AppId::Chrome).unwrap();
        assert!(
            chrome
                .args
                .iter()
                .any(|arg| arg.starts_with("--user-data-dir=")),
            "Browser must use isolated profile directory"
        );
        assert!(!chrome.protected);

        assert!(cfg.app(AppId::Antigravity).unwrap().protected);
        assert!(cfg.app(AppId::Editor).unwrap().protected);
        assert!(cfg.app(AppId::Happ).unwrap().protected);
    }

    #[test]
    fn test_config_toml_roundtrip() {
        let tmp = std::env::temp_dir().join("vibe_os_test_config.toml");
        let _ = std::fs::remove_file(&tmp);

        let created = VibeConfig::load_or_create(&tmp).expect("must create default config");
        assert!(tmp.exists());

        let loaded = VibeConfig::load_or_create(&tmp).expect("must load existing config");
        assert_eq!(created, loaded);

        let _ = std::fs::remove_file(&tmp);
    }
}
