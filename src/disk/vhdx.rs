use crate::config::VibeConfig;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::PCWSTR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskState {
    Missing,
    Detached,
    MountedAt(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VhdxAction {
    CreateDynamicGb(u64),
    Attach,
    FormatNtfs,
    AssignLetter(char),
    InitDirs(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiskStats {
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
}

impl DiskStats {
    pub fn total_gb(&self) -> f64 {
        self.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    pub fn used_gb(&self) -> f64 {
        self.used_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    pub fn free_gb(&self) -> f64 {
        self.free_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
    }
}

pub fn plan_vhdx_actions(state: DiskState, target_letter: char, size_gb: u64) -> Vec<VhdxAction> {
    let letter = target_letter.to_ascii_uppercase();
    match state {
        DiskState::Missing => vec![
            VhdxAction::CreateDynamicGb(size_gb),
            VhdxAction::Attach,
            VhdxAction::FormatNtfs,
            VhdxAction::AssignLetter(letter),
            VhdxAction::InitDirs(letter),
        ],
        DiskState::Detached => vec![
            VhdxAction::Attach,
            VhdxAction::AssignLetter(letter),
            VhdxAction::InitDirs(letter),
        ],
        DiskState::MountedAt(current) if current.to_ascii_uppercase() == letter => {
            vec![VhdxAction::InitDirs(letter)]
        }
        DiskState::MountedAt(_) => vec![
            VhdxAction::AssignLetter(letter),
            VhdxAction::InitDirs(letter),
        ],
    }
}

pub fn build_diskpart_script(vhdx_path: &Path, actions: &[VhdxAction]) -> String {
    let path_str = vhdx_path.to_string_lossy();
    let mut lines = Vec::new();
    let mut selected = false;
    let mut created_fresh = false;

    for action in actions {
        match *action {
            VhdxAction::CreateDynamicGb(gb) => {
                let mb = gb.saturating_mul(1024);
                lines.push(format!(
                    "create vdisk file=\"{}\" maximum={} type=expandable",
                    path_str, mb
                ));
                selected = true;
                created_fresh = true;
            }
            VhdxAction::Attach => {
                if !selected {
                    lines.push(format!("select vdisk file=\"{}\"", path_str));
                    selected = true;
                }
                lines.push("attach vdisk".to_string());
            }
            VhdxAction::FormatNtfs => {
                lines.push("convert mbr".to_string());
                lines.push("create partition primary".to_string());
                lines.push("format fs=ntfs label=\"VibeOS\" quick".to_string());
            }
            VhdxAction::AssignLetter(letter) => {
                if !created_fresh {
                    if !selected {
                        lines.push(format!("select vdisk file=\"{}\"", path_str));
                        selected = true;
                    }
                    lines.push("select partition 1".to_string());
                }
                lines.push(format!("assign letter={}", letter.to_ascii_uppercase()));
            }
            VhdxAction::InitDirs(_) => {}
        }
    }

    lines.join("\r\n")
}

pub fn init_vibe_disk_layout(drive_letter: char) -> io::Result<()> {
    let root = format!("{}:\\", drive_letter.to_ascii_uppercase());
    for sub in ["projects", "chrome-profile", "vibe-os"] {
        fs::create_dir_all(PathBuf::from(&root).join(sub))?;
    }
    Ok(())
}

pub fn query_disk_stats(drive_letter: char) -> io::Result<DiskStats> {
    let root = format!("{}:\\\0", drive_letter.to_ascii_uppercase());
    let wide: Vec<u16> = root.encode_utf16().collect();
    let mut free_available: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;

    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free_available),
            Some(&mut total),
            Some(&mut total_free),
        )
        .map_err(|e| io::Error::new(io::ErrorKind::Other, format!("GetDiskFreeSpaceExW failed: {}", e)))?;
    }

    Ok(DiskStats {
        total_bytes: total,
        free_bytes: total_free,
        used_bytes: total.saturating_sub(total_free),
    })
}

pub fn detect_disk_state(vhdx_path: &Path, target_letter: char) -> DiskState {
    let root = PathBuf::from(format!("{}:\\", target_letter.to_ascii_uppercase()));
    if root.exists() {
        return DiskState::MountedAt(target_letter.to_ascii_uppercase());
    }
    if vhdx_path.exists() {
        DiskState::Detached
    } else {
        DiskState::Missing
    }
}

fn run_diskpart(script: &str) -> io::Result<()> {
    if script.trim().is_empty() {
        return Ok(());
    }
    let tmp_script = std::env::temp_dir().join(format!("vibe_diskpart_{}.txt", std::process::id()));
    fs::write(&tmp_script, script)?;

    let output = Command::new("diskpart")
        .arg("/s")
        .arg(&tmp_script)
        .output();

    let _ = fs::remove_file(&tmp_script);

    let output = output?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("diskpart failed ({}): {} {}", output.status, stdout, stderr),
        ));
    }
    Ok(())
}

pub fn ensure_vibe_disk_mounted(cfg: &VibeConfig) -> io::Result<DiskStats> {
    if let Some(parent) = cfg.vhdx_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let state = detect_disk_state(&cfg.vhdx_path, cfg.drive_letter);
    let actions = plan_vhdx_actions(state, cfg.drive_letter, cfg.size_gb);
    let script = build_diskpart_script(&cfg.vhdx_path, &actions);

    if !script.trim().is_empty() {
        run_diskpart(&script)?;
    }

    init_vibe_disk_layout(cfg.drive_letter)?;
    query_disk_stats(cfg.drive_letter)
}

pub fn detach_vibe_disk(vhdx_path: &Path) -> io::Result<()> {
    if !vhdx_path.exists() {
        return Ok(());
    }
    let script = format!(
        "select vdisk file=\"{}\"\r\ndetach vdisk",
        vhdx_path.to_string_lossy()
    );
    run_diskpart(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vhdx_mount_plan_is_idempotent_across_states() {
        assert_eq!(
            plan_vhdx_actions(DiskState::Missing, 'V', 50),
            vec![
                VhdxAction::CreateDynamicGb(50),
                VhdxAction::Attach,
                VhdxAction::FormatNtfs,
                VhdxAction::AssignLetter('V'),
                VhdxAction::InitDirs('V'),
            ]
        );

        assert_eq!(
            plan_vhdx_actions(DiskState::Detached, 'V', 50),
            vec![
                VhdxAction::Attach,
                VhdxAction::AssignLetter('V'),
                VhdxAction::InitDirs('V'),
            ]
        );

        assert_eq!(
            plan_vhdx_actions(DiskState::MountedAt('V'), 'V', 50),
            vec![VhdxAction::InitDirs('V')]
        );

        // If mounted on a different letter, reassign without formatting!
        assert_eq!(
            plan_vhdx_actions(DiskState::MountedAt('Z'), 'V', 50),
            vec![VhdxAction::AssignLetter('V'), VhdxAction::InitDirs('V')]
        );
    }

    #[test]
    fn test_diskpart_script_uses_expandable_50gb_and_never_formats_on_attach() {
        let p = Path::new(r"C:\Users\Patriot\VibeOS\vibe-disk.vhdx");

        let create_script =
            build_diskpart_script(p, &plan_vhdx_actions(DiskState::Missing, 'V', 50));
        assert!(create_script.contains(
            "create vdisk file=\"C:\\Users\\Patriot\\VibeOS\\vibe-disk.vhdx\" maximum=51200 type=expandable"
        ));
        assert!(create_script.contains("attach vdisk"));
        assert!(create_script.contains("format fs=ntfs label=\"VibeOS\" quick"));
        assert!(create_script.contains("assign letter=V"));

        let attach_script =
            build_diskpart_script(p, &plan_vhdx_actions(DiskState::Detached, 'V', 50));
        assert!(attach_script
            .contains("select vdisk file=\"C:\\Users\\Patriot\\VibeOS\\vibe-disk.vhdx\""));
        assert!(attach_script.contains("attach vdisk"));
        assert!(!attach_script.contains("format "));
    }

    #[test]
    fn test_query_disk_stats_reads_c_drive() {
        let stats = query_disk_stats('C').expect("C: drive stats must be readable");
        assert!(stats.total_bytes > 0);
        assert!(stats.used_bytes <= stats.total_bytes);
    }
}
