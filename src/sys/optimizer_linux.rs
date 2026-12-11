use crate::config::VibeConfig;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Child;

pub struct SingleInstanceGuard(File);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

pub fn acquire_single_instance_mutex() -> Option<SingleInstanceGuard> {
    let lock_path = std::env::temp_dir().join("vibe-os.lock");
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)
        .ok()?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return None;
    }
    Some(SingleInstanceGuard(file))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreState {
    pub stopped_services: Vec<String>,
    pub suspended_pids: Vec<u32>,
    pub explorer_was_running: bool,
    pub prev_auto_restart_shell: u32,
    pub clean_exit: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrimReport {
    pub processes_trimmed: usize,
    pub processes_skipped: usize,
}

pub fn is_protected_process(image_name: &str) -> bool {
    let lower = image_name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "vibe-os"
            | "xorg"
            | "openbox"
            | "systemd"
            | "pipewire"
            | "wireplumber"
            | "networkmanager"
            | "sing-box"
            | "hiddify"
            | "code"
            | "cursor"
            | "windsurf"
            | "zed"
            | "zed-editor"
            | "antigravity"
    )
}

pub fn save_restore_state(path: &Path, state: &RestoreState) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, json)
}

pub fn load_restore_state(path: &Path) -> io::Result<RestoreState> {
    let raw = fs::read_to_string(path)?;
    serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn mark_clean_exit(path: &Path) -> io::Result<()> {
    if let Ok(mut state) = load_restore_state(path) {
        state.clean_exit = true;
        save_restore_state(path, &state)?;
    }
    Ok(())
}

pub fn is_elevated() -> bool {
    true
}

/// Applies Linux CPU niceness (+15 when idle, 0 when active) to throttle idle background apps.
pub fn set_process_eco_qos(pid: u32, enable: bool) -> bool {
    let nice_val = if enable { 15 } else { 0 };
    unsafe { libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, nice_val) == 0 }
}

pub fn trim_single_process(_pid: u32) -> bool {
    false
}

pub fn trim_working_sets(_exclude_pids: &[u32]) -> TrimReport {
    TrimReport::default()
}

pub fn enforce_windows_shell_hidden() {}

pub fn enter_vibe_mode(_cfg: &VibeConfig, state_path: &Path) -> io::Result<RestoreState> {
    let state = RestoreState {
        stopped_services: Vec::new(),
        suspended_pids: Vec::new(),
        explorer_was_running: false,
        prev_auto_restart_shell: 1,
        clean_exit: false,
    };
    let _ = save_restore_state(state_path, &state);
    Ok(state)
}

pub fn restore_windows_from_state(state_path: &Path) -> io::Result<()> {
    let _ = mark_clean_exit(state_path);
    Ok(())
}

pub fn spawn_watchdog(_parent_pid: u32, _state_path: &Path) -> io::Result<Child> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "systemd supervises vibe-os on Linux",
    ))
}

pub fn is_pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{}", pid)).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protected_linux_processes() {
        assert!(is_protected_process("vibe-os"));
        assert!(is_protected_process("sing-box"));
        assert!(!is_protected_process("chromium"));
    }
}
