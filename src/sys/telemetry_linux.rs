use crate::config::AppId;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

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

pub fn compute_windows_bg_ram_mb(used_ram_mb: u64, apps_sum_mb: u64, vibe_os_mb: u64) -> u64 {
    used_ram_mb
        .saturating_sub(apps_sum_mb)
        .saturating_sub(vibe_os_mb)
}

pub fn default_slot_exes() -> [String; AppId::COUNT] {
    [
        "cursor".to_string(),
        "zed-editor".to_string(),
        "gemini".to_string(),
        "chromium".to_string(),
        "hiddify".to_string(),
    ]
}

pub fn match_process_to_slot(
    name_lower: &str,
    slot_exes: &[String; AppId::COUNT],
) -> Option<AppId> {
    let base = name_lower.trim_end_matches(".exe");
    for (idx, exe) in slot_exes.iter().enumerate() {
        let target = exe.trim_end_matches(".exe");
        if !target.is_empty() && (base == target || base.starts_with(target)) {
            return AppId::from_index(idx);
        }
    }
    match base {
        "antigravity" | "cursor" | "windsurf" | "claude" | "codex" => Some(AppId::Antigravity),
        "code" | "zed" | "zed-editor" | "zeditor" | "pycharm" => Some(AppId::Editor),
        "lm-studio" | "cherrystudio" => Some(AppId::Gemini),
        "chromium" | "chrome" | "google-chrome" | "brave" | "zen-bin" | "zen" => {
            Some(AppId::Chrome)
        }
        "hiddify" | "sing-box" | "amneziavpn" | "v2rayn" | "nekoray" | "happ" => Some(AppId::Happ),
        _ => None,
    }
}

pub struct TelemetrySampler {
    prev_total: u64,
    prev_idle: u64,
    has_prev_cpu: bool,
    slot_exes: Arc<Mutex<[String; AppId::COUNT]>>,
}

impl Default for TelemetrySampler {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetrySampler {
    pub fn new() -> Self {
        Self::new_with_slots(Arc::new(Mutex::new(default_slot_exes())))
    }

    pub fn new_with_slots(slot_exes: Arc<Mutex<[String; AppId::COUNT]>>) -> Self {
        let mut s = Self {
            prev_total: 0,
            prev_idle: 0,
            has_prev_cpu: false,
            slot_exes,
        };
        let _ = s.sample_cpu_pct();
        s
    }

    fn sample_cpu_pct(&mut self) -> f32 {
        let Ok(stat) = fs::read_to_string("/proc/stat") else {
            return 0.0;
        };
        let Some(first) = stat.lines().next() else {
            return 0.0;
        };
        let nums: Vec<u64> = first
            .split_whitespace()
            .skip(1)
            .filter_map(|v| v.parse::<u64>().ok())
            .collect();
        if nums.len() < 4 {
            return 0.0;
        }
        let idle = nums[3].saturating_add(nums.get(4).copied().unwrap_or(0));
        let total: u64 = nums.iter().sum();

        let pct = if self.has_prev_cpu {
            let dt = total.saturating_sub(self.prev_total);
            let di = idle.saturating_sub(self.prev_idle);
            if dt > 0 {
                ((dt.saturating_sub(di)) as f32 / dt as f32 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.prev_total = total;
        self.prev_idle = idle;
        self.has_prev_cpu = true;
        pct
    }

    fn sample_mem_mb() -> (u64, u64) {
        let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
            return (0, 0);
        };
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            }
        }
        let total_mb = total_kb / 1024;
        let used_mb = total_kb.saturating_sub(avail_kb) / 1024;
        (total_mb, used_mb)
    }

    pub fn sample(&mut self) -> SystemSnapshot {
        let cpu_pct = self.sample_cpu_pct();
        let (total_ram_mb, used_ram_mb) = Self::sample_mem_mb();
        let slot_exes = self
            .slot_exes
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| default_slot_exes());

        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
        let self_pid = std::process::id();

        let mut apps_ram_bytes = [0u64; AppId::COUNT];
        let mut apps_running = [false; AppId::COUNT];
        let mut app_pids = Vec::new();
        let mut vibe_os_ram_bytes = 0u64;
        let mut happ_active = false;

        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(pid) = name.to_string_lossy().parse::<u32>().ok() else {
                    continue;
                };
                let pdir = entry.path();
                let Ok(comm) = fs::read_to_string(pdir.join("comm")) else {
                    continue;
                };
                let lower = comm.trim().to_ascii_lowercase();
                let rss_bytes = fs::read_to_string(pdir.join("statm"))
                    .ok()
                    .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
                    .map(|pages| pages.saturating_mul(page_size))
                    .unwrap_or(0);

                if pid == self_pid || lower == "vibe-os" {
                    vibe_os_ram_bytes = vibe_os_ram_bytes.saturating_add(rss_bytes);
                    continue;
                }

                if matches!(
                    lower.as_str(),
                    "sing-box" | "hiddify" | "amneziavpn" | "v2rayn" | "nekoray" | "happ"
                ) {
                    happ_active = true;
                }

                if let Some(slot) = match_process_to_slot(&lower, &slot_exes) {
                    let idx = slot.index();
                    apps_running[idx] = true;
                    apps_ram_bytes[idx] = apps_ram_bytes[idx].saturating_add(rss_bytes);
                    app_pids.push((slot, pid));
                }
            }
        }

        let mut apps_ram_mb = [0u64; AppId::COUNT];
        for i in 0..AppId::COUNT {
            apps_ram_mb[i] = apps_ram_bytes[i] / (1024 * 1024);
        }
        let vibe_os_ram_mb = vibe_os_ram_bytes / (1024 * 1024);
        let apps_sum_mb: u64 = apps_ram_mb.iter().sum();
        let windows_bg_ram_mb = compute_windows_bg_ram_mb(used_ram_mb, apps_sum_mb, vibe_os_ram_mb);

        let (volume_pct, muted) = match query_audio_state() {
            Some((v, m)) => (Some(v), m),
            None => (None, false),
        };
        let (battery_pct, battery_charging) = query_battery_status();
        let foreground_app = query_foreground_app(&app_pids);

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
            battery_pct,
            battery_charging,
            layout_lang: query_keyboard_lang(),
            net_online: query_network_online(),
            happ_active,
            foreground_app,
            time_str: query_local_time_hm(),
        }
    }
}

pub fn query_audio_state() -> Option<(u8, bool)> {
    // Prefer PipeWire wpctl (standard in Arch Linux), fall back to pactl
    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        // Example: "Volume: 0.75" or "Volume: 0.75 [MUTED]"
        let muted = txt.contains("MUTED");
        if let Some(num) = txt.split_whitespace().nth(1).and_then(|s| s.parse::<f32>().ok()) {
            return Some(((num * 100.0).round().clamp(0.0, 100.0) as u8, muted));
        }
    }
    None
}

pub fn set_master_volume(pct: u8) -> bool {
    let clamped = pct.min(100);
    let arg = format!("{}%", clamped);
    Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &arg])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn toggle_mute() -> Option<bool> {
    let ok = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        query_audio_state().map(|(_, m)| m)
    } else {
        None
    }
}

pub fn query_keyboard_lang() -> String {
    if let Ok(out) = Command::new("setxkbmap").arg("-query").output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("layout:") {
                let first = rest.trim().split(',').next().unwrap_or("us");
                return match first.to_ascii_lowercase().as_str() {
                    "ru" => "RU".to_string(),
                    "us" | "gb" | "en" => "EN".to_string(),
                    other => other.to_ascii_uppercase(),
                };
            }
        }
    }
    "EN".to_string()
}

pub fn query_network_online() -> bool {
    let Ok(entries) = fs::read_dir("/sys/class/net") else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo" || name.starts_with("docker") || name.starts_with("veth") {
            continue;
        }
        if let Ok(state) = fs::read_to_string(entry.path().join("operstate"))
            && state.trim().eq_ignore_ascii_case("up")
        {
            return true;
        }
    }
    false
}

pub fn query_foreground_app(app_pids: &[(AppId, u32)]) -> Option<AppId> {
    let out = Command::new("xdotool")
        .args(["getwindowfocus", "getwindowpid"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let pid: u32 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    app_pids
        .iter()
        .find(|(_, p)| *p == pid)
        .map(|(id, _)| *id)
}

pub fn query_battery_status() -> (Option<u8>, bool) {
    let ps_dir = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(ps_dir) else {
        return (None, false);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = entry.path();
        if let Ok(cap_raw) = fs::read_to_string(dir.join("capacity"))
            && let Ok(pct) = cap_raw.trim().parse::<u8>()
        {
            let status = fs::read_to_string(dir.join("status")).unwrap_or_default();
            let charging = matches!(status.trim(), "Charging" | "Full");
            return (Some(pct.min(100)), charging);
        }
    }
    (None, false)
}

pub fn query_local_time_hm() -> String {
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&t, &mut tm).is_null() {
            return format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
        }
    }
    "--:--".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_live_telemetry_sampler_returns_valid_snapshot() {
        let mut sampler = TelemetrySampler::new();
        let snap = sampler.sample();
        assert!(snap.total_ram_mb > 0);
        assert!(snap.time_str.contains(':'));
    }

    #[test]
    fn test_ram_split_never_underflows() {
        assert_eq!(compute_windows_bg_ram_mb(2000, 3000, 100), 0);
        assert_eq!(compute_windows_bg_ram_mb(2000, 500, 25), 1475);
    }
}
