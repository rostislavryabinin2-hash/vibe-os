use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppId {
    Antigravity,
    Gemini,
    Chrome,
    Happ,
}

impl AppId {
    pub const ALL: [AppId; 4] = [
        AppId::Antigravity,
        AppId::Gemini,
        AppId::Chrome,
        AppId::Happ,
    ];

    pub fn index(self) -> usize {
        match self {
            AppId::Antigravity => 0,
            AppId::Gemini => 1,
            AppId::Chrome => 2,
            AppId::Happ => 3,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub fn short_code(self) -> &'static str {
        match self {
            AppId::Antigravity => "AGY",
            AppId::Gemini => "GEM",
            AppId::Chrome => "CHR",
            AppId::Happ => "HPP",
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
}

impl VibeConfig {
    pub fn default_for_current_machine() -> Self {
        let user_profile = std::env::var("USERPROFILE")
            .unwrap_or_else(|_| r"C:\Users\Public".to_string());
        let local_app_data = std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| format!(r"{}\AppData\Local", user_profile));

        Self {
            vhdx_path: PathBuf::from(format!(r"{}\VibeOS\vibe-disk.vhdx", user_profile)),
            drive_letter: 'V',
            size_gb: 50,
            idle_diet_secs: 60,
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
                    exe_path: PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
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
                "Spooler".to_string(),
                "MapsBroker".to_string(),
                "WerSvc".to_string(),
                "TabletInputService".to_string(),
            ],
        }
    }

    pub fn app(&self, id: AppId) -> Option<&AppSpec> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn app_mut(&mut self, id: AppId) -> Option<&mut AppSpec> {
        self.apps.iter_mut().find(|a| a.id == id)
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

    pub fn projects_dir(&self) -> PathBuf {
        PathBuf::from(format!(r"{}:\projects", self.drive_letter))
    }

    pub fn restore_state_path() -> PathBuf {
        let local_app_data = std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| r"C:\Users\Public\AppData\Local".to_string());
        PathBuf::from(format!(r"{}\VibeOS\restore_state.json", local_app_data))
    }

    pub fn load_or_create(path: &Path) -> io::Result<Self> {
        if path.exists() {
            let raw = fs::read_to_string(path)?;
            toml::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        } else {
            let cfg = Self::default_for_current_machine();
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            let encoded = toml::to_string_pretty(&cfg)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            fs::write(path, encoded)?;
            Ok(cfg)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_contains_exact_four_apps_and_chrome_vhdx_profile() {
        let cfg = VibeConfig::default_for_current_machine();
        assert_eq!(cfg.drive_letter, 'V');
        assert_eq!(cfg.size_gb, 50);
        assert_eq!(cfg.idle_diet_secs, 60);
        assert_eq!(cfg.apps.len(), 4);

        let ids: Vec<AppId> = cfg.apps.iter().map(|a| a.id).collect();
        assert_eq!(
            ids,
            vec![AppId::Antigravity, AppId::Gemini, AppId::Chrome, AppId::Happ]
        );

        let chrome = cfg.apps.iter().find(|a| a.id == AppId::Chrome).unwrap();
        assert!(
            chrome
                .args
                .iter()
                .any(|arg| arg == "--user-data-dir=V:\\chrome-profile"),
            "Chrome must use isolated profile on V:\\"
        );
        assert!(!chrome.protected);

        let antigravity = cfg.apps.iter().find(|a| a.id == AppId::Antigravity).unwrap();
        assert!(antigravity.protected);

        let happ = cfg.apps.iter().find(|a| a.id == AppId::Happ).unwrap();
        assert!(happ.protected);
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
