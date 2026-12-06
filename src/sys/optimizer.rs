use crate::config::VibeConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::mem::size_of;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetWindowThreadProcessId, IsWindowVisible, SW_HIDE, SW_MINIMIZE,
    SW_SHOW, ShowWindow,
};
use windows::core::BOOL;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
    SC_MANAGER_CONNECT, SERVICE_CONTROL_STOP, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START, SERVICE_STATUS, SERVICE_STOP, StartServiceW,
};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, OpenProcess, OpenProcessToken,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE, ProcessPowerThrottling,
    SetProcessInformation, TerminateProcess,
};
use windows::core::{PCWSTR, w};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PROTECTED_IMAGES: &[&str] = &[
    "antigravity.exe",
    "cursor.exe",
    "windsurf.exe",
    "code.exe",
    "pycharm64.exe",
    "zed.exe",
    "claude.exe",
    "codex.exe",
    "gemini.exe",
    "geminiapplauncher.exe",
    "chatgpt.exe",
    "lm studio.exe",
    "cherry studio.exe",
    "chrome.exe",
    "brave.exe",
    "zen.exe",
    "comet.exe",
    "happ.exe",
    "happd.exe",
    "hiddify.exe",
    "v2rayn.exe",
    "amneziavpn.exe",
    "vibe-os.exe",
    "vibe-watchdog.exe",
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "audiodg.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "conhost.exe",
    "runtimebroker.exe",
    "taskhostw.exe",
    "dllhost.exe",
    "wudfhost.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
];

const KNOWN_BLOAT_IMAGES: &[&str] = &[
    "widgets.exe",
    "widgetservice.exe",
    "searchhost.exe",
    "searchapp.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "gamebar.exe",
    "gamebarftserver.exe",
    "phoneexperiencehost.exe",
    "yourphone.exe",
    "microsoftedgeupdate.exe",
    "copilot.exe",
];

pub struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Acquires a named mutex so two instances of VibeOS never race on `restore_state.json`.
/// Tries `Global\` first (elevated/live), falling back to `Local\` when running without
/// `SeCreateGlobalPrivilege` (non-elevated `--safe` mode).
pub fn acquire_single_instance_mutex() -> Option<SingleInstanceGuard> {
    unsafe {
        let handle = match CreateMutexW(None, true, w!(r"Global\VibeOS_SingleInstance_Mutex")) {
            Ok(h) => h,
            Err(_) => CreateMutexW(None, true, w!(r"Local\VibeOS_SingleInstance_Mutex")).ok()?,
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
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
    PROTECTED_IMAGES.iter().any(|&p| p == lower)
}

/// Preserves original Windows state when a prior session exited uncleanly so a second
/// launch can never overwrite `AutoRestartShell = 1` or `explorer_was_running = true` with zeros.
pub fn merge_existing_unclean_state(
    existing: Option<RestoreState>,
    live_explorer_running: bool,
    live_auto_restart_shell: u32,
) -> RestoreState {
    if let Some(prev) = existing
        && !prev.clean_exit
    {
        return RestoreState {
            stopped_services: prev.stopped_services,
            suspended_pids: prev.suspended_pids,
            explorer_was_running: prev.explorer_was_running || live_explorer_running,
            prev_auto_restart_shell: if prev.prev_auto_restart_shell != 0 {
                prev.prev_auto_restart_shell
            } else {
                1
            },
            clean_exit: false,
        };
    }

    RestoreState {
        stopped_services: Vec::new(),
        suspended_pids: Vec::new(),
        explorer_was_running: live_explorer_running,
        prev_auto_restart_shell: if live_auto_restart_shell == 0 {
            1
        } else {
            live_auto_restart_shell
        },
        clean_exit: false,
    }
}

pub fn save_restore_state(path: &Path, state: &RestoreState) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // Atomic write: write to temp sibling file then rename
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json)?;
    if fs::rename(&tmp, path).is_err() {
        fs::write(path, &json)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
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

pub fn build_restore_actions(state: &RestoreState) -> Vec<String> {
    let mut actions = Vec::new();
    actions.push(format!(
        "restore_auto_restart_shell:{}",
        state.prev_auto_restart_shell
    ));
    for svc in &state.stopped_services {
        actions.push(format!("start_service:{}", svc));
    }
    if state.explorer_was_running {
        actions.push("start_explorer".to_string());
    }
    actions
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

fn read_auto_restart_shell() -> u32 {
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon"),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return 1;
        }
        let mut val: u32 = 1;
        let mut size = size_of::<u32>() as u32;
        let _ = RegQueryValueExW(
            hkey,
            w!("AutoRestartShell"),
            None,
            None,
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        val
    }
}

fn write_auto_restart_shell(value: u32) {
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon"),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            let bytes = value.to_le_bytes();
            let _ = RegSetValueExW(
                hkey,
                w!("AutoRestartShell"),
                Some(0),
                REG_DWORD,
                Some(&bytes),
            );
            let _ = RegCloseKey(hkey);
        }
    }
}

fn enumerate_processes() -> Vec<(u32, String)> {
    let mut result = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return result;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                result.push((entry.th32ProcessID, name));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    result
}

fn terminate_by_name(target_lower: &str) -> bool {
    let mut terminated_any = false;
    for (pid, name) in enumerate_processes() {
        if name.to_ascii_lowercase() == target_lower {
            unsafe {
                if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                    if TerminateProcess(handle, 0).is_ok() {
                        terminated_any = true;
                    }
                    let _ = CloseHandle(handle);
                }
            }
        }
    }
    terminated_any
}

fn stop_service_if_running(service_name: &str) -> bool {
    let wide: Vec<u16> = service_name.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) else {
            return false;
        };
        let Ok(svc) = OpenServiceW(
            scm,
            PCWSTR(wide.as_ptr()),
            SERVICE_QUERY_STATUS | SERVICE_STOP,
        ) else {
            let _ = CloseServiceHandle(scm);
            return false;
        };

        let mut status = SERVICE_STATUS::default();
        let was_running = QueryServiceStatus(svc, &mut status).is_ok()
            && status.dwCurrentState == SERVICE_RUNNING;

        let stopped = if was_running {
            ControlService(svc, SERVICE_CONTROL_STOP, &mut status).is_ok()
        } else {
            false
        };

        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);
        stopped
    }
}

fn start_service_safe(service_name: &str) {
    let wide: Vec<u16> = service_name.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) else {
            return;
        };
        if let Ok(svc) = OpenServiceW(scm, PCWSTR(wide.as_ptr()), SERVICE_START) {
            let _ = StartServiceW(svc, None);
            let _ = CloseServiceHandle(svc);
        }
        let _ = CloseServiceHandle(scm);
    }
}

pub fn set_process_eco_qos(pid: u32, enable: bool) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) else {
            return false;
        };
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        let ok = SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            &state as *const _ as *const _,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        ok
    }
}

pub fn trim_single_process(pid: u32) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, false, pid)
        else {
            return false;
        };
        let ok = EmptyWorkingSet(handle).is_ok();
        let _ = CloseHandle(handle);
        ok
    }
}

pub fn trim_working_sets(exclude_pids: &[u32]) -> TrimReport {
    let excluded: HashSet<u32> = exclude_pids.iter().copied().collect();
    let self_pid = std::process::id();
    let mut report = TrimReport::default();

    for (pid, name) in enumerate_processes() {
        if pid <= 4 || pid == self_pid || excluded.contains(&pid) || is_protected_process(&name) {
            report.processes_skipped += 1;
            continue;
        }
        if trim_single_process(pid) {
            report.processes_trimmed += 1;
        } else {
            report.processes_skipped += 1;
        }
    }

    report
}

/// Starts `C:\Windows\explorer.exe` with medium integrity (non-elevated) via a one-shot
/// limited scheduled task, waiting up to 4s for `explorer.exe` to actually spawn before
/// deleting the temporary task.
fn spawn_explorer_non_elevated() {
    let task_name = "VibeOS_RestoreExplorer";
    // `/SC ONLOGON` is locale-independent (no 12h/24h time format pitfalls).
    let created = Command::new("schtasks")
        .args([
            "/Create",
            "/TN",
            task_name,
            "/TR",
            r"C:\Windows\explorer.exe",
            "/SC",
            "ONLOGON",
            "/RL",
            "LIMITED",
            "/F",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    let mut spawned_ok = false;
    if created {
        let ran = Command::new("schtasks")
            .args(["/Run", "/TN", task_name])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ran {
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(200));
                if enumerate_processes()
                    .iter()
                    .any(|(_, n)| n.eq_ignore_ascii_case("explorer.exe"))
                {
                    spawned_ok = true;
                    break;
                }
            }
        }
        let _ = Command::new("schtasks")
            .args(["/Delete", "/TN", task_name, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }

    if !spawned_ok {
        let _ = Command::new(r"C:\Windows\explorer.exe").spawn();
    }
}

/// Shows or hides core Windows shell windows (`Shell_TrayWnd`, secondary taskbar, `Progman`).
pub fn set_windows_shell_visibility(visible: bool) {
    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    unsafe {
        for cls in [
            w!("Shell_TrayWnd"),
            w!("Shell_SecondaryTrayWnd"),
            w!("Progman"),
        ] {
            if let Ok(hwnd) = FindWindowW(cls, PCWSTR::null())
                && !hwnd.is_invalid()
            {
                let _ = ShowWindow(hwnd, cmd);
            }
        }
    }
}

unsafe extern "system" fn minimize_other_window_proc(hwnd: HWND, self_pid_param: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let self_pid = self_pid_param.0 as u32;
            if pid != 0 && pid != self_pid {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
        BOOL(1)
    }
}

/// Minimizes any pre-existing Windows app windows when entering Live Mode so the
/// VibeOS OLED desktop takes over cleanly with zero lingering Windows clutter.
pub fn minimize_preexisting_windows() {
    let self_pid = std::process::id();
    unsafe {
        let _ = EnumWindows(Some(minimize_other_window_proc), LPARAM(self_pid as isize));
    }
}

/// Periodic Live Mode guard: if Windows restarts `explorer.exe` or resurfaces the taskbar
/// mid-session, suppress it again immediately until the user explicitly exits VibeOS.
pub fn enforce_windows_shell_hidden() {
    let taskbar_visible = unsafe {
        let primary = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
            .ok()
            .is_some_and(|h| !h.is_invalid() && IsWindowVisible(h).as_bool());
        let secondary = FindWindowW(w!("Shell_SecondaryTrayWnd"), PCWSTR::null())
            .ok()
            .is_some_and(|h| !h.is_invalid() && IsWindowVisible(h).as_bool());
        primary || secondary
    };
    if taskbar_visible {
        write_auto_restart_shell(0);
        set_windows_shell_visibility(false);
        let _ = terminate_by_name("explorer.exe");
    }
}

pub fn enter_vibe_mode(cfg: &VibeConfig, state_path: &Path) -> io::Result<RestoreState> {
    let prev_auto = read_auto_restart_shell();
    let procs = enumerate_processes();
    let explorer_running = procs
        .iter()
        .any(|(_, n)| n.eq_ignore_ascii_case("explorer.exe"));

    let existing = load_restore_state(state_path).ok();
    let mut state = merge_existing_unclean_state(existing, explorer_running, prev_auto);

    // Persist state atomically BEFORE modifying Windows
    save_restore_state(state_path, &state)?;

    // 1. Disable Explorer auto-restart, hide Windows shell surfaces, and terminate explorer.exe
    write_auto_restart_shell(0);
    set_windows_shell_visibility(false);
    if explorer_running {
        let _ = terminate_by_name("explorer.exe");
        // Short double-check in case Winlogon raced before reading AutoRestartShell = 0
        std::thread::sleep(std::time::Duration::from_millis(300));
        if enumerate_processes()
            .iter()
            .any(|(_, n)| n.eq_ignore_ascii_case("explorer.exe"))
        {
            write_auto_restart_shell(0);
            let _ = terminate_by_name("explorer.exe");
        }
    }
    set_windows_shell_visibility(false);
    minimize_preexisting_windows();

    // 2. Stop non-critical background services and persist after each stop
    for svc in &cfg.stop_services {
        if stop_service_if_running(svc) && !state.stopped_services.contains(svc) {
            state.stopped_services.push(svc.clone());
            let _ = save_restore_state(state_path, &state);
        }
    }

    // 3. Close known UI bloatware processes (never touching protected apps)
    for (pid, name) in enumerate_processes() {
        if is_protected_process(&name) {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if KNOWN_BLOAT_IMAGES.iter().any(|&b| b == lower) {
            unsafe {
                if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                    let _ = TerminateProcess(handle, 0);
                    let _ = CloseHandle(handle);
                }
            }
        }
    }

    // 4. Trim working sets across background processes
    let _ = trim_working_sets(&[std::process::id()]);

    Ok(state)
}

pub fn restore_windows_from_state(state_path: &Path) -> io::Result<()> {
    let default_svcs = VibeConfig::default_for_current_machine().stop_services;
    let state = load_restore_state(state_path).unwrap_or(RestoreState {
        stopped_services: default_svcs,
        suspended_pids: vec![],
        explorer_was_running: true,
        prev_auto_restart_shell: 1,
        clean_exit: true,
    });

    let restore_shell_val = if state.prev_auto_restart_shell == 0 {
        1
    } else {
        state.prev_auto_restart_shell
    };
    write_auto_restart_shell(restore_shell_val);

    for svc in &state.stopped_services {
        start_service_safe(svc);
    }

    for (pid, name) in enumerate_processes() {
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "chrome.exe"
                | "brave.exe"
                | "zen.exe"
                | "comet.exe"
                | "gemini.exe"
                | "claude.exe"
                | "chatgpt.exe"
                | "lm studio.exe"
                | "cherry studio.exe"
                | "antigravity.exe"
                | "code.exe"
                | "cursor.exe"
                | "windsurf.exe"
                | "pycharm64.exe"
                | "zed.exe"
                | "happ.exe"
                | "happd.exe"
                | "hiddify.exe"
                | "v2rayn.exe"
                | "amneziavpn.exe"
        ) {
            let _ = set_process_eco_qos(pid, false);
        }
    }

    let explorer_running = enumerate_processes()
        .iter()
        .any(|(_, n)| n.eq_ignore_ascii_case("explorer.exe"));
    if state.explorer_was_running && !explorer_running {
        spawn_explorer_non_elevated();
    }
    set_windows_shell_visibility(true);

    let mut clean = state;
    clean.clean_exit = true;
    let _ = save_restore_state(state_path, &clean);
    Ok(())
}

pub fn spawn_watchdog(parent_pid: u32, state_path: &Path) -> io::Result<Child> {
    let current_exe = std::env::current_exe()?;
    let watchdog_exe = current_exe
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("vibe-watchdog.exe");

    Command::new(watchdog_exe)
        .arg("--pid")
        .arg(parent_pid.to_string())
        .arg("--state")
        .arg(state_path)
        .spawn()
}

pub fn is_pid_alive(pid: u32) -> bool {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let _ = CloseHandle(handle);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protected_processes_never_terminated_or_suspended() {
        for must_protect in [
            "Antigravity.exe",
            "antigravity.exe",
            "Gemini.exe",
            "chrome.exe",
            "Happ.exe",
            "happd.exe",
            "vibe-os.exe",
            "vibe-watchdog.exe",
            "dwm.exe",
            "csrss.exe",
            "lsass.exe",
            "svchost.exe",
            "audiodg.exe",
        ] {
            assert!(
                is_protected_process(must_protect),
                "{} must be protected",
                must_protect
            );
        }

        for can_trim_or_stop in [
            "Widgets.exe",
            "OneDrive.exe",
            "ms-teams.exe",
            "SearchHost.exe",
            "GameBar.exe",
        ] {
            assert!(
                !is_protected_process(can_trim_or_stop),
                "{} should not be protected",
                can_trim_or_stop
            );
        }
    }

    #[test]
    fn test_restore_plan_recovers_services_and_explorer_from_state_file() {
        let tmp = std::env::temp_dir().join("vibe_os_test_restore_state.json");
        let _ = std::fs::remove_file(&tmp);

        let state = RestoreState {
            stopped_services: vec!["WSearch".into(), "SysMain".into()],
            suspended_pids: vec![4242],
            explorer_was_running: true,
            prev_auto_restart_shell: 1,
            clean_exit: false,
        };

        save_restore_state(&tmp, &state).expect("save restore state");
        let loaded = load_restore_state(&tmp).expect("load restore state");
        assert_eq!(loaded, state);

        let actions = build_restore_actions(&loaded);
        assert!(actions.contains(&"restore_auto_restart_shell:1".to_string()));
        assert!(actions.contains(&"start_service:WSearch".to_string()));
        assert!(actions.contains(&"start_service:SysMain".to_string()));
        assert!(actions.contains(&"start_explorer".to_string()));

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn test_merge_preserves_original_state_when_previous_session_did_not_exit_cleanly() {
        let prev = RestoreState {
            stopped_services: vec!["WSearch".into()],
            suspended_pids: vec![],
            explorer_was_running: true,
            prev_auto_restart_shell: 1,
            clean_exit: false,
        };
        let merged = merge_existing_unclean_state(Some(prev), false, 0);
        assert!(merged.explorer_was_running);
        assert_eq!(merged.prev_auto_restart_shell, 1);
        assert_eq!(merged.stopped_services, vec!["WSearch".to_string()]);
        assert!(!merged.clean_exit);
    }
}
