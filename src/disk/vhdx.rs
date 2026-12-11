use crate::config::VibeConfig;
use std::fs;
use std::io;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use windows::Win32::Globalization::{CP_OEMCP, MultiByteToWideChar, WideCharToMultiByte};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetShortPathNameW};
#[cfg(windows)]
use windows::core::PCWSTR;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
    #[cfg(windows)]
    {
        let root = format!("{}:\\", drive_letter.to_ascii_uppercase());
        for sub in ["projects", "chrome-profile", "vibe-os"] {
            fs::create_dir_all(PathBuf::from(&root).join(sub))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = drive_letter;
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home/vibe".to_string());
        let root = PathBuf::from(home).join("VibeOS");
        for sub in ["projects", "chrome-profile", "vibe-os"] {
            fs::create_dir_all(root.join(sub))?;
        }
        Ok(())
    }
}

pub fn query_disk_stats(drive_letter: char) -> io::Result<DiskStats> {
    #[cfg(windows)]
    {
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
            .map_err(|e| io::Error::other(format!("GetDiskFreeSpaceExW failed: {}", e)))?;
        }

        Ok(DiskStats {
            total_bytes: total,
            free_bytes: total_free,
            used_bytes: total.saturating_sub(total_free),
        })
    }
    #[cfg(target_os = "linux")]
    {
        let _ = drive_letter;
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
        let path_c = std::ffi::CString::new(home)
            .unwrap_or_else(|_| std::ffi::CString::new("/").unwrap());
        let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::statvfs(path_c.as_ptr(), &mut vfs) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        let frsize = vfs.f_frsize as u64;
        let total = (vfs.f_blocks as u64).saturating_mul(frsize);
        let free = (vfs.f_bavail as u64).saturating_mul(frsize);
        Ok(DiskStats {
            total_bytes: total,
            free_bytes: free,
            used_bytes: total.saturating_sub(free),
        })
    }
}

#[cfg(windows)]
/// Checks via PowerShell storage cmdlets if `vhdx_path` is already attached (and on which letter, or '?' if mounted without a letter).
fn query_attached_vhdx_letter(vhdx_path: &Path) -> Option<char> {
    let escaped = vhdx_path.to_string_lossy().replace('\'', "''");
    let ps = format!(
        "$img = Get-DiskImage -ImagePath '{}' -ErrorAction SilentlyContinue; \
         if ($img -and $img.Attached) {{ \
           $p = Get-Disk -Number $img.Number -ErrorAction SilentlyContinue | Get-Partition -ErrorAction SilentlyContinue | Where-Object {{ $_.DriveLetter }} | Select-Object -First 1; \
           if ($p) {{ $p.DriveLetter }} else {{ '?' }} \
         }}",
        escaped
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
    txt.chars().next().filter(|c| c.is_ascii_alphabetic() || *c == '?')
}

#[cfg(windows)]
pub fn detect_disk_state(vhdx_path: &Path, target_letter: char) -> DiskState {
    if !vhdx_path.exists() {
        return DiskState::Missing;
    }
    if let Some(letter) = query_attached_vhdx_letter(vhdx_path) {
        return DiskState::MountedAt(letter.to_ascii_uppercase());
    }
    let root = PathBuf::from(format!("{}:\\", target_letter.to_ascii_uppercase()));
    if root.exists() && root.join("vibe-os").exists() {
        return DiskState::MountedAt(target_letter.to_ascii_uppercase());
    }
    DiskState::Detached
}

#[cfg(windows)]
/// Resolves an ASCII-safe 8.3 short path for an existing parent directory when the
/// VHDX path contains non-ASCII characters (e.g. Cyrillic usernames), so `diskpart /s`
/// never trips over codepage mismatches.
fn diskpart_safe_path(vhdx_path: &Path) -> PathBuf {
    let raw = vhdx_path.to_string_lossy();
    if raw.is_ascii() {
        return vhdx_path.to_path_buf();
    }
    let Some(parent) = vhdx_path.parent() else {
        return vhdx_path.to_path_buf();
    };
    let Some(file_name) = vhdx_path.file_name() else {
        return vhdx_path.to_path_buf();
    };
    let wide: Vec<u16> = parent
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut buf = vec![0u16; 1024];
    let len = unsafe { GetShortPathNameW(PCWSTR(wide.as_ptr()), Some(&mut buf)) } as usize;
    if len > 0 && len < buf.len() {
        let short_parent = String::from_utf16_lossy(&buf[..len]);
        return PathBuf::from(short_parent).join(file_name);
    }
    vhdx_path.to_path_buf()
}

/// Encodes a `diskpart /s` script into Windows OEM codepage bytes WITHOUT any UTF-16 BOM
/// (`diskpart /s` rejects UTF-16LE BOM `FF FE` as a syntax error).
pub fn encode_diskpart_script_bytes(script: &str) -> Vec<u8> {
    if script.is_ascii() {
        return script.as_bytes().to_vec();
    }
    #[cfg(windows)]
    {
        let wide: Vec<u16> = script.encode_utf16().collect();
        unsafe {
            let needed = WideCharToMultiByte(CP_OEMCP, 0, &wide, None, None, None);
            if needed > 0 {
                let mut out = vec![0u8; needed as usize];
                let written = WideCharToMultiByte(CP_OEMCP, 0, &wide, Some(&mut out), None, None);
                if written > 0 {
                    out.truncate(written as usize);
                    return out;
                }
            }
        }
    }
    script.as_bytes().to_vec()
}

#[cfg(windows)]
fn decode_oem_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    unsafe {
        let needed = MultiByteToWideChar(CP_OEMCP, Default::default(), bytes, None);
        if needed > 0 {
            let mut wide = vec![0u16; needed as usize];
            let written =
                MultiByteToWideChar(CP_OEMCP, Default::default(), bytes, Some(&mut wide));
            if written > 0 {
                wide.truncate(written as usize);
                return String::from_utf16_lossy(&wide);
            }
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Strips the verbose `Microsoft DiskPart` banner and collapses newlines into a single
/// concise, user-readable error line.
pub fn summarize_diskpart_error(exit_code: Option<i32>, stdout: &str, stderr: &str) -> String {
    let combined = format!("{}\n{}", stderr, stdout);
    let meaningful: Vec<&str> = combined
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with("Microsoft DiskPart")
                && !l.starts_with("Copyright ")
                && !l.starts_with("On computer:")
                && !l.starts_with("На компьютере:")
                && !l.starts_with("DISKPART>")
                && !l.starts_with("Корпорация Майкрософт")
                && !l.starts_with("(C)")
        })
        .collect();
    let msg = if meaningful.is_empty() {
        format!("exit code {:?}", exit_code)
    } else {
        meaningful.join(" · ")
    };
    let clipped: String = msg.chars().take(140).collect();
    if msg.chars().count() > 140 {
        format!("{}...", clipped.trim_end())
    } else {
        clipped
    }
}

#[cfg(windows)]
fn run_diskpart(script: &str) -> io::Result<()> {
    if script.trim().is_empty() {
        return Ok(());
    }
    let tmp_script = std::env::temp_dir().join(format!("vibe_diskpart_{}.txt", std::process::id()));
    let encoded = encode_diskpart_script_bytes(script);
    fs::write(&tmp_script, &encoded)?;

    let output = Command::new("diskpart")
        .arg("/s")
        .arg(&tmp_script)
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let _ = fs::remove_file(&tmp_script);

    let output = output?;
    if !output.status.success() {
        let stdout = decode_oem_output(&output.stdout);
        let stderr = decode_oem_output(&output.stderr);
        let summary = summarize_diskpart_error(output.status.code(), &stdout, &stderr);
        return Err(io::Error::other(format!("diskpart: {}", summary)));
    }
    Ok(())
}

#[cfg(windows)]
/// Idempotently mounts an existing VHDX and ensures its partition has `target_letter`,
/// waiting up to 5s for Windows PnP to expose the partition after attach.
fn attach_and_ensure_letter_ps(vhdx_path: &Path, target_letter: char) -> io::Result<()> {
    let escaped = vhdx_path.to_string_lossy().replace('\'', "''");
    let letter = target_letter.to_ascii_uppercase();
    let ps = format!(
        "$ErrorActionPreference='Stop'; \
         $img = Get-DiskImage -ImagePath '{p}'; \
         if (-not $img.Attached) {{ Mount-DiskImage -ImagePath '{p}' | Out-Null; }} \
         $part = $null; \
         for ($i = 0; $i -lt 20; $i++) {{ \
           $img = Get-DiskImage -ImagePath '{p}'; \
           if ($img.Attached -and $null -ne $img.Number) {{ \
             $part = Get-Disk -Number $img.Number -ErrorAction SilentlyContinue | Get-Partition -ErrorAction SilentlyContinue | Where-Object {{ $_.Type -ne 'Reserved' }} | Select-Object -First 1; \
             if ($part) {{ break; }} \
           }} \
           Start-Sleep -Milliseconds 250; \
         }} \
         if (-not $part) {{ throw 'VHDX partition did not appear after attach'; }} \
         if ($part.DriveLetter -ne '{l}') {{ Set-Partition -DiskNumber $img.Number -PartitionNumber $part.PartitionNumber -NewDriveLetter '{l}'; }}",
        p = escaped,
        l = letter
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(io::Error::other(format!(
            "Mount-DiskImage failed: {}",
            err.trim()
        )));
    }
    Ok(())
}

pub fn ensure_vibe_disk_mounted(cfg: &VibeConfig) -> io::Result<DiskStats> {
    #[cfg(windows)]
    {
        if let Some(parent) = cfg.vhdx_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let safe_vhdx = diskpart_safe_path(&cfg.vhdx_path);
        let state = detect_disk_state(&cfg.vhdx_path, cfg.drive_letter);
        match state {
            DiskState::Missing => {
                let actions = plan_vhdx_actions(DiskState::Missing, cfg.drive_letter, cfg.size_gb);
                let script = build_diskpart_script(&safe_vhdx, &actions);
                run_diskpart(&script)?;
            }
            DiskState::Detached | DiskState::MountedAt(_) => {
                if state != DiskState::MountedAt(cfg.drive_letter.to_ascii_uppercase())
                    && attach_and_ensure_letter_ps(&cfg.vhdx_path, cfg.drive_letter).is_err()
                {
                    let actions = plan_vhdx_actions(state, cfg.drive_letter, cfg.size_gb);
                    let script = build_diskpart_script(&safe_vhdx, &actions);
                    run_diskpart(&script)?;
                }
            }
        }

        init_vibe_disk_layout(cfg.drive_letter)?;
        query_disk_stats(cfg.drive_letter)
    }
    #[cfg(not(windows))]
    {
        init_vibe_disk_layout(cfg.drive_letter)?;
        query_disk_stats(cfg.drive_letter)
    }
}

pub fn detach_vibe_disk(vhdx_path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        if !vhdx_path.exists() {
            return Ok(());
        }
        let script = format!(
            "select vdisk file=\"{}\"\r\ndetach vdisk",
            vhdx_path.to_string_lossy()
        );
        run_diskpart(&script)
    }
    #[cfg(not(windows))]
    {
        let _ = vhdx_path;
        Ok(())
    }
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

        assert_eq!(
            plan_vhdx_actions(DiskState::MountedAt('Z'), 'V', 50),
            vec![VhdxAction::AssignLetter('V'), VhdxAction::InitDirs('V')]
        );
    }

    #[test]
    fn test_diskpart_script_uses_expandable_50gb_and_never_formats_on_attach() {
        let p = Path::new(r"C:\Users\User\VibeOS\vibe-disk.vhdx");

        let create_script =
            build_diskpart_script(p, &plan_vhdx_actions(DiskState::Missing, 'V', 50));
        assert!(create_script.contains(
            "create vdisk file=\"C:\\Users\\User\\VibeOS\\vibe-disk.vhdx\" maximum=51200 type=expandable"
        ));
        assert!(create_script.contains("attach vdisk"));
        assert!(create_script.contains("format fs=ntfs label=\"VibeOS\" quick"));
        assert!(create_script.contains("assign letter=V"));

        let attach_script =
            build_diskpart_script(p, &plan_vhdx_actions(DiskState::Detached, 'V', 50));
        assert!(attach_script
            .contains("select vdisk file=\"C:\\Users\\User\\VibeOS\\vibe-disk.vhdx\""));
        assert!(attach_script.contains("attach vdisk"));
        assert!(!attach_script.contains("format "));
    }

    #[test]
    fn test_query_disk_stats_reads_c_drive() {
        let stats = query_disk_stats('C').expect("C: drive stats must be readable");
        assert!(stats.total_bytes > 0);
        assert!(stats.used_bytes <= stats.total_bytes);
    }

    #[test]
    fn test_encode_diskpart_script_has_no_utf16_bom_and_preserves_ascii() {
        let script = "create vdisk file=\"C:\\Users\\User\\VibeOS\\vibe-disk.vhdx\" maximum=51200 type=expandable\r\nattach vdisk";
        let bytes = encode_diskpart_script_bytes(script);
        assert!(
            !(bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE),
            "diskpart /s rejects UTF-16LE BOM!"
        );
        assert_eq!(bytes, script.as_bytes());
    }

    #[test]
    fn test_summarize_diskpart_error_strips_banner_and_newlines() {
        let raw = "\r\nMicrosoft DiskPart version 10.0.22621.1\r\n\r\nCopyright (C) Microsoft Corporation.\r\nOn computer: LAPTOP\r\n\r\nVirtual Disk Service error:\r\nThe file already exists.\r\n";
        let summary = summarize_diskpart_error(Some(1), raw, "");
        assert!(!summary.contains('\n'));
        assert!(!summary.contains("Microsoft DiskPart"));
        assert!(summary.contains("Virtual Disk Service error:"));
        assert!(summary.contains("The file already exists."));
    }
}
