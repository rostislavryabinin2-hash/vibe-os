use crate::config::AppId;
use std::mem::size_of;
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
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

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
    pub volume_pct: u8,
    pub muted: bool,
    pub layout_lang: String,
    pub net_online: bool,
    pub happ_active: bool,
    pub foreground_app: Option<AppId>,
    pub time_str: String,
}

pub fn compute_windows_bg_ram_mb(used_ram_mb: u64, apps_sum_mb: u64, vibe_os_mb: u64) -> u64 {
    used_ram_mb
        .saturating_sub(apps_sum_mb)
        .saturating_sub(vibe_os_mb)
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub struct TelemetrySampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,
}

impl Default for TelemetrySampler {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetrySampler {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
        }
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
        let (apps_ram_mb, apps_running, app_pids, vibe_os_ram_mb, happ_active) =
            query_process_memory_breakdown();
        let apps_sum: u64 = apps_ram_mb.iter().sum();
        let windows_bg_ram_mb = compute_windows_bg_ram_mb(used_ram_mb, apps_sum, vibe_os_ram_mb);
        let (volume_pct, muted) = query_audio_state();
        let layout_lang = query_keyboard_lang();
        let net_online = query_network_online();
        let foreground_app = query_foreground_app(&app_pids);
        let time_str = query_local_time_hm();

        SystemSnapshot {
            cpu_pct,
            total_ram_mb,
            used_ram_mb,
            apps_ram_mb,
            apps_running,
            app_pids,
            vibe_os_ram_mb,
            windows_bg_ram_mb,
            volume_pct,
            muted,
            layout_lang,
            net_online,
            happ_active,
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
    (8192, 0)
}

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

fn query_process_memory_breakdown() -> (
    [u64; AppId::COUNT],
    [bool; AppId::COUNT],
    Vec<(AppId, u32)>,
    u64,
    bool,
) {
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

                    let matched = match name.as_str() {
                        "antigravity.exe" | "codex.exe" => Some(AppId::Antigravity),
                        "code.exe" | "pycharm64.exe" | "zed.exe" | "cursor.exe"
                        | "windsurf.exe" => Some(AppId::Editor),
                        "gemini.exe"
                        | "claude.exe"
                        | "chatgpt.exe"
                        | "lm studio.exe"
                        | "cherry studio.exe" => Some(AppId::Gemini),
                        "chrome.exe" | "brave.exe" | "zen.exe" | "comet.exe" => Some(AppId::Chrome),
                        "happ.exe" | "happd.exe" | "hiddify.exe" | "v2rayn.exe"
                        | "amneziavpn.exe" => {
                            happ_active = true;
                            Some(AppId::Happ)
                        }
                        _ => None,
                    };

                    if let Some(id) = matched {
                        let idx = id.index();
                        apps_running[idx] = true;
                        app_bytes[idx] =
                            app_bytes[idx].saturating_add(query_pid_working_set_bytes(pid));
                        app_pids.push((id, pid));
                    } else if pid == self_pid || name == "vibe-watchdog.exe" {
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

    let app_mb = [
        app_bytes[0] / (1024 * 1024),
        app_bytes[1] / (1024 * 1024),
        app_bytes[2] / (1024 * 1024),
        app_bytes[3] / (1024 * 1024),
        app_bytes[4] / (1024 * 1024),
    ];
    let vibe_mb = vibe_bytes / (1024 * 1024);
    (app_mb, apps_running, app_pids, vibe_mb, happ_active)
}

fn with_audio_endpoint<T>(f: impl FnOnce(&IAudioEndpointVolume) -> Option<T>) -> Option<T> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        f(&volume)
    }
}

pub fn query_audio_state() -> (u8, bool) {
    with_audio_endpoint(|vol| unsafe {
        let level = vol.GetMasterVolumeLevelScalar().ok()?;
        let muted = vol.GetMute().ok()?.as_bool();
        Some(((level * 100.0).round().clamp(0.0, 100.0) as u8, muted))
    })
    .unwrap_or((50, false))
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
        let tid = GetWindowThreadProcessId(fg, None);
        let hkl = GetKeyboardLayout(tid);
        let lang_id = (hkl.0 as usize) & 0xFFFF;
        match lang_id & 0x03FF {
            0x19 => "RU".to_string(),
            0x09 => "EN".to_string(),
            _ => "EN".to_string(),
        }
    }
}

pub fn query_network_online() -> bool {
    unsafe {
        let mut buf_len = 16384u32;
        let mut buf = vec![0u8; buf_len as usize];
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let ret = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut buf_len,
        );
        if ret != 0 {
            return true;
        }
        let mut ptr = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !ptr.is_null() {
            let adapter = &*ptr;
            // IfOperStatusUp == 1, IfType != software loopback (24)
            if adapter.OperStatus.0 == 1 && adapter.IfType != 24 {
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
    fn test_live_telemetry_sampler_returns_valid_snapshot() {
        let mut sampler = TelemetrySampler::new();
        let snap = sampler.sample();
        assert!(snap.total_ram_mb > 1000);
        assert_eq!(snap.time_str.len(), 5);
        assert!(snap.layout_lang == "RU" || snap.layout_lang == "EN");
    }
}
