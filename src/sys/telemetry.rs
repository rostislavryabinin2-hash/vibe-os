use crate::config::AppId;
use std::mem::size_of;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{CloseHandle, FILETIME, SYSTEMTIME};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const ERROR_BUFFER_OVERFLOW: u32 = 111;

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub cpu_pct: f32,
    pub total_ram_mb: u64,
    pub used_ram_mb: u64,
    pub apps_ram_mb: [u64; AppId::COUNT],
    pub apps_running: [bool; AppId::COUNT],
    pub app_pids: Vec<(AppId, u32)>,
    pub vibe_os_ram_mb: u64,
    pub windows_bg_ram_mb: u64,
    pub volume_pct: Option<u8>,
    pub muted: bool,
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
    pub layout_lang: String,
    pub net_online: bool,
    pub happ_active: bool,
    pub foreground_app: Option<AppId>,
    pub time_str: String,
}

struct ProcessMemoryBreakdown {
    apps_ram_mb: [u64; AppId::COUNT],
    apps_running: [bool; AppId::COUNT],
    app_pids: Vec<(AppId, u32)>,
    vibe_os_ram_mb: u64,
    happ_active: bool,
}

pub fn compute_windows_bg_ram_mb(used_ram_mb: u64, apps_sum_mb: u64, vibe_os_mb: u64) -> u64 {
    used_ram_mb
        .saturating_sub(apps_sum_mb)
        .saturating_sub(vibe_os_mb)
}

pub fn default_slot_exes() -> [String; AppId::COUNT] {
    [
        "antigravity.exe".to_string(),
        "code.exe".to_string(),
        "gemini.exe".to_string(),
        "chrome.exe".to_string(),
        "happ.exe".to_string(),
    ]
}

/// Maps a running process image name (lowercase) to one of the 5 slots using the user's
/// currently configured slot executables first, then falling back to unambiguous known binaries.
pub fn match_process_to_slot(name_lower: &str, slot_exes: &[String; AppId::COUNT]) -> Option<AppId> {
    // 1. Exact match against active slot variants (prevents Claude Code / Cursor / Windsurf slot collision!)
    for (idx, configured) in slot_exes.iter().enumerate() {
        if !configured.is_empty() && name_lower == configured.as_str() {
            return AppId::from_index(idx);
        }
        // Happ daemon helper belongs to the VPN slot whenever Happ is active
        if idx == AppId::Happ.index() && configured == "happ.exe" && name_lower == "happd.exe" {
            return Some(AppId::Happ);
        }
    }

    // 2. Fallback for companion / alternative processes not explicitly colliding with another slot
    match name_lower {
        "antigravity.exe" | "codex.exe" => Some(AppId::Antigravity),
        "code.exe" | "pycharm64.exe" | "zed.exe" | "cursor.exe" | "windsurf.exe" => {
            Some(AppId::Editor)
        }
        "gemini.exe" | "claude.exe" | "chatgpt.exe" | "lm studio.exe" | "cherry studio.exe" => {
            Some(AppId::Gemini)
        }
        "chrome.exe" | "brave.exe" | "zen.exe" | "comet.exe" => Some(AppId::Chrome),
        "happ.exe" | "happd.exe" | "hiddify.exe" | "v2rayn.exe" | "amneziavpn.exe" => {
            Some(AppId::Happ)
        }
        _ => None,
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub struct TelemetrySampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,
    slot_exes: Arc<Mutex<[String; AppId::COUNT]>>,
    com_initialized: bool,
}

impl Default for TelemetrySampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TelemetrySampler {
    fn drop(&mut self) {
        if self.com_initialized {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

impl TelemetrySampler {
    pub fn new() -> Self {
        Self::new_with_slots(Arc::new(Mutex::new(default_slot_exes())))
    }

    pub fn new_with_slots(slot_exes: Arc<Mutex<[String; AppId::COUNT]>>) -> Self {
        let com_initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
            slot_exes,
            com_initialized,
        };
        // Prime baseline CPU counters so the first real sample has a baseline delta
        let _ = s.sample_cpu();
        s
    }

    fn sample_cpu(&mut self) -> f32 {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0.0;
            }
        }
        let i = filetime_to_u64(idle);
        let k = filetime_to_u64(kernel);
        let u = filetime_to_u64(user);

        if !self.has_prev_cpu {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.has_prev_cpu = true;
            return 0.0;
        }

        let di = i.saturating_sub(self.prev_idle);
        let dk = k.saturating_sub(self.prev_kernel);
        let du = u.saturating_sub(self.prev_user);
        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        let total = dk.saturating_add(du);
        if total == 0 {
            0.0
        } else {
            (((total.saturating_sub(di)) as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
        }
    }

    pub fn sample(&mut self) -> SystemSnapshot {
        let cpu_pct = self.sample_cpu();
        let (total_ram_mb, used_ram_mb) = query_global_ram_mb();
        let slots = self
            .slot_exes
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| default_slot_exes());
        let breakdown = query_process_memory_breakdown(&slots);
        let apps_sum: u64 = breakdown.apps_ram_mb.iter().sum();
        let windows_bg_ram_mb =
            compute_windows_bg_ram_mb(used_ram_mb, apps_sum, breakdown.vibe_os_ram_mb);
        let (volume_pct, muted) = match query_audio_state() {
            Some((v, m)) => (Some(v), m),
            None => (None, false),
        };
        let (battery_pct, battery_charging) = query_battery_status();
        let layout_lang = query_keyboard_lang();
        let net_online = query_network_online();
        let foreground_app = query_foreground_app(&breakdown.app_pids);
        let time_str = query_local_time_hm();

        SystemSnapshot {
            cpu_pct,
            total_ram_mb,
            used_ram_mb,
            apps_ram_mb: breakdown.apps_ram_mb,
            apps_running: breakdown.apps_running,
            app_pids: breakdown.app_pids,
            vibe_os_ram_mb: breakdown.vibe_os_ram_mb,
            windows_bg_ram_mb,
            volume_pct,
            muted,
            battery_pct,
            battery_charging,
            layout_lang,
            net_online,
            happ_active: breakdown.happ_active,
            foreground_app,
            time_str,
        }
    }
}

fn query_global_ram_mb() -> (u64, u64) {
    let mut ms = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut ms).is_ok() {
            let total = ms.ullTotalPhys / (1024 * 1024);
            let avail = ms.ullAvailPhys / (1024 * 1024);
            return (total, total.saturating_sub(avail));
        }
    }
    (0, 0)
}

/// Returns physical WorkingSetSize bytes (matches Windows Task Manager "Memory" column).
fn query_pid_working_set_bytes(pid: u32) -> u64 {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        let bytes = if GetProcessMemoryInfo(
            handle,
            &mut pmc,
            size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .is_ok()
        {
            pmc.WorkingSetSize as u64
        } else {
            0
        };
        let _ = CloseHandle(handle);
        bytes
    }
}

/// Returns PrivateUsage bytes (private committed memory without double-counting shared
/// DLL/GPU pages across multi-process browsers/Electron), falling back to WorkingSetSize.
fn query_pid_private_bytes(pid: u32) -> u64 {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        let bytes = if GetProcessMemoryInfo(
            handle,
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
        .is_ok()
        {
            if pmc.PrivateUsage > 0 {
                pmc.PrivateUsage as u64
            } else {
                pmc.WorkingSetSize as u64
            }
        } else {
            0
        };
        let _ = CloseHandle(handle);
        bytes
    }
}

fn query_process_memory_breakdown(slot_exes: &[String; AppId::COUNT]) -> ProcessMemoryBreakdown {
    let mut app_bytes = [0u64; AppId::COUNT];
    let mut apps_running = [false; AppId::COUNT];
    let mut app_pids = Vec::new();
    let mut vibe_bytes = 0u64;
    let mut happ_active = false;
    let self_pid = std::process::id();

    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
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
                    let name =
                        String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                    let pid = entry.th32ProcessID;

                    if let Some(id) = match_process_to_slot(&name, slot_exes) {
                        if id == AppId::Happ {
                            happ_active = true;
                        }
                        let idx = id.index();
                        apps_running[idx] = true;
                        app_bytes[idx] =
                            app_bytes[idx].saturating_add(query_pid_private_bytes(pid));
                        app_pids.push((id, pid));
                    } else if pid == self_pid || name == "vibe-watchdog.exe" {
                        // Use physical WorkingSet for VibeOS itself so the HUD matches Task Manager (~18-25 MB)
                        vibe_bytes = vibe_bytes.saturating_add(query_pid_working_set_bytes(pid));
                    }

                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }

    ProcessMemoryBreakdown {
        apps_ram_mb: [
            app_bytes[0] / (1024 * 1024),
            app_bytes[1] / (1024 * 1024),
            app_bytes[2] / (1024 * 1024),
            app_bytes[3] / (1024 * 1024),
            app_bytes[4] / (1024 * 1024),
        ],
        apps_running,
        app_pids,
        vibe_os_ram_mb: vibe_bytes / (1024 * 1024),
        happ_active,
    }
}

/// Safely acquires the default WASAPI audio endpoint on ANY thread (both STA UI thread
/// and MTA telemetry thread), balancing `CoInitializeEx`/`CoUninitialize` properly.
fn with_audio_endpoint<T>(f: impl FnOnce(&IAudioEndpointVolume) -> Option<T>) -> Option<T> {
    unsafe {
        let did_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| -> Option<T> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
            f(&volume)
        })();
        if did_init {
            CoUninitialize();
        }
        res
    }
}

pub fn query_audio_state() -> Option<(u8, bool)> {
    with_audio_endpoint(|vol| unsafe {
        let level = vol.GetMasterVolumeLevelScalar().ok()?;
        let muted = vol.GetMute().ok()?.as_bool();
        Some(((level * 100.0).round().clamp(0.0, 100.0) as u8, muted))
    })
}

pub fn set_master_volume(pct: u8) -> bool {
    let scalar = (pct.min(100) as f32) / 100.0;
    with_audio_endpoint(|vol| unsafe {
        vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .ok()
            .map(|_| true)
    })
    .unwrap_or(false)
}

pub fn toggle_mute() -> Option<bool> {
    with_audio_endpoint(|vol| unsafe {
        let muted = vol.GetMute().ok()?.as_bool();
        let next = !muted;
        vol.SetMute(next, std::ptr::null()).ok()?;
        Some(next)
    })
}

pub fn query_keyboard_lang() -> String {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let hkl = GetKeyboardLayout(tid);
        let primary_lang = ((hkl.0 as usize) & 0xFFFF) & 0x03FF;
        match primary_lang {
            0x19 => "RU",
            0x09 => "EN",
            0x07 => "DE",
            0x0C => "FR",
            0x0A => "ES",
            0x22 => "UK",
            0x3F => "KK",
            0x04 => "ZH",
            0x11 => "JA",
            0x12 => "KO",
            _ => "EN",
        }
        .to_string()
    }
}

pub fn query_network_online() -> bool {
    unsafe {
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut buf_len = 16384u32;
        let mut buf = vec![0u8; buf_len as usize];
        let mut ret = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut buf_len,
        );
        if ret == ERROR_BUFFER_OVERFLOW && buf_len > 0 && buf_len <= 1024 * 1024 {
            buf.resize(buf_len as usize, 0);
            ret = GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut buf_len,
            );
        }
        if ret != 0 {
            return false;
        }
        let mut ptr = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !ptr.is_null() {
            let adapter = &*ptr;
            // IfOperStatusUp == 1; ignore Software Loopback (24)
            if adapter.OperStatus.0 == 1 && adapter.IfType != 24 && !adapter.FirstUnicastAddress.is_null() {
                return true;
            }
            ptr = adapter.Next;
        }
        false
    }
}

pub fn query_foreground_app(app_pids: &[(AppId, u32)]) -> Option<AppId> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        app_pids
            .iter()
            .find(|(_, p)| *p == pid)
            .map(|(id, _)| *id)
    }
}

pub fn query_battery_status() -> (Option<u8>, bool) {
    let mut sps = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut sps).is_err() {
            return (None, false);
        }
    }
    // BatteryFlag 128 = no system battery (desktop), 255 = unknown
    if sps.BatteryFlag == 128 || sps.BatteryFlag == 255 || sps.BatteryLifePercent > 100 {
        return (None, false);
    }
    let charging = sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0;
    (Some(sps.BatteryLifePercent), charging)
}

pub fn query_local_time_hm() -> String {
    unsafe {
        let st: SYSTEMTIME = GetLocalTime();
        format!("{:02}:{:02}", st.wHour, st.wMinute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ram_split_never_underflows_when_process_rss_exceeds_total() {
        assert_eq!(compute_windows_bg_ram_mb(2500, 1000, 40), 1460);
        assert_eq!(compute_windows_bg_ram_mb(1000, 1200, 50), 0);
    }

    #[test]
    fn test_dynamic_slot_mapping_respects_user_selected_variants() {
        let mut slots = default_slot_exes();
        slots[AppId::Antigravity.index()] = "claude.exe".to_string();
        assert_eq!(
            match_process_to_slot("claude.exe", &slots),
            Some(AppId::Antigravity)
        );
        slots[AppId::Antigravity.index()] = "cursor.exe".to_string();
        assert_eq!(
            match_process_to_slot("cursor.exe", &slots),
            Some(AppId::Antigravity)
        );
    }

    #[test]
    fn test_live_telemetry_sampler_returns_valid_snapshot() {
        let mut sampler = TelemetrySampler::new();
        let snap = sampler.sample();
        assert!(snap.total_ram_mb > 1000);
        assert_eq!(snap.time_str.len(), 5);
        assert!(!snap.layout_lang.is_empty());
    }
}
