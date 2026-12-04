use crate::config::{AppId, VibeConfig};
use crate::sys::installer::{active_variant_for_spec, resolve_installed_exe};
use std::collections::HashMap;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, HWND_TOP, IsIconic, IsWindow, IsWindowVisible, SW_MINIMIZE,
    SW_RESTORE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    DesktopHome,
    Focus(AppId),
    Split6535(AppId, AppId),
    Split5050(AppId, AppId),
    HappFloat,
}

#[derive(Debug, Clone)]
pub struct WindowCandidate {
    pub hwnd: isize,
    pub pid: u32,
    pub image_name: String,
    pub visible: bool,
    pub width: i32,
    pub height: i32,
    pub is_tool_window: bool,
    pub is_minimized: bool,
}

pub fn compute_layout_rects(
    preset: LayoutPreset,
    screen: Rect,
    hud_inset_top: i32,
    gap_px: i32,
) -> Vec<(AppId, Rect)> {
    let usable_x = screen.x + gap_px;
    let usable_y = screen.y + hud_inset_top + gap_px;
    let usable_w = (screen.w - gap_px * 2).max(320);
    let usable_h = (screen.h - hud_inset_top - gap_px * 2).max(240);

    match preset {
        LayoutPreset::DesktopHome => vec![],
        LayoutPreset::Focus(app) => vec![(
            app,
            Rect {
                x: usable_x,
                y: usable_y,
                w: usable_w,
                h: usable_h,
            },
        )],
        LayoutPreset::Split6535(left, right) => {
            let left_w = ((usable_w - gap_px) as f32 * 0.65).round() as i32;
            let right_w = usable_w - gap_px - left_w;
            vec![
                (
                    left,
                    Rect {
                        x: usable_x,
                        y: usable_y,
                        w: left_w,
                        h: usable_h,
                    },
                ),
                (
                    right,
                    Rect {
                        x: usable_x + left_w + gap_px,
                        y: usable_y,
                        w: right_w,
                        h: usable_h,
                    },
                ),
            ]
        }
        LayoutPreset::Split5050(left, right) => {
            let left_w = (usable_w - gap_px) / 2;
            let right_w = usable_w - gap_px - left_w;
            vec![
                (
                    left,
                    Rect {
                        x: usable_x,
                        y: usable_y,
                        w: left_w,
                        h: usable_h,
                    },
                ),
                (
                    right,
                    Rect {
                        x: usable_x + left_w + gap_px,
                        y: usable_y,
                        w: right_w,
                        h: usable_h,
                    },
                ),
            ]
        }
        LayoutPreset::HappFloat => {
            let w = 440.min(usable_w);
            let h = 680.min(usable_h);
            vec![(
                AppId::Happ,
                Rect {
                    x: screen.x + screen.w - w - gap_px.max(16),
                    y: usable_y + gap_px.max(16),
                    w,
                    h,
                },
            )]
        }
    }
}

pub fn filter_main_window_hwnd(
    candidates: &[WindowCandidate],
    target_exe_name: &str,
) -> Option<isize> {
    let target = target_exe_name.to_ascii_lowercase();
    candidates
        .iter()
        .filter(|c| {
            c.visible
                && !c.is_tool_window
                && (c.is_minimized || (c.width >= 200 && c.height >= 120))
                && c.image_name.to_ascii_lowercase() == target
        })
        .max_by_key(|c| {
            if c.is_minimized {
                1_000_000_i64
            } else {
                (c.width as i64) * (c.height as i64)
            }
        })
        .map(|c| c.hwnd)
}

fn query_pid_image_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
    }
}

pub fn enumerate_top_windows() -> Vec<WindowCandidate> {
    let mut list: Vec<WindowCandidate> = Vec::new();
    let mut pid_cache: HashMap<u32, String> = HashMap::new();

    struct Ctx<'a> {
        list: &'a mut Vec<WindowCandidate>,
        pid_cache: &'a mut HashMap<u32, String>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx<'_>) };
        let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        if !visible {
            return BOOL(1);
        }
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 {
            return BOOL(1);
        }

        let is_minimized = unsafe { IsIconic(hwnd).as_bool() };
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() && !is_minimized {
            return BOOL(1);
        }
        let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        let is_tool = (ex_style & WS_EX_TOOLWINDOW.0) != 0;

        let image_name = ctx
            .pid_cache
            .entry(pid)
            .or_insert_with(|| query_pid_image_name(pid).unwrap_or_default())
            .clone();

        if !image_name.is_empty() {
            ctx.list.push(WindowCandidate {
                hwnd: hwnd.0 as isize,
                pid,
                image_name,
                visible,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
                is_tool_window: is_tool,
                is_minimized,
            });
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        list: &mut list,
        pid_cache: &mut pid_cache,
    };

    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }

    list
}

pub fn find_app_hwnd(cfg: &VibeConfig, id: AppId) -> Option<isize> {
    let spec = cfg.app(id)?;
    let variant = active_variant_for_spec(spec);
    let candidates = enumerate_top_windows();
    filter_main_window_hwnd(&candidates, variant.exe_name)
}

pub fn launch_app(cfg: &VibeConfig, id: AppId, extra_arg: Option<&str>) -> io::Result<()> {
    let spec = cfg
        .app(id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "App spec missing"))?;
    let variant = active_variant_for_spec(spec);
    let exe_path = resolve_installed_exe(spec).unwrap_or_else(|| spec.exe_path.clone());

    if variant.is_cli {
        let cwd = extra_arg
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| {
                let p = cfg.projects_dir();
                if p.is_dir() {
                    p
                } else {
                    std::path::PathBuf::from("C:\\")
                }
            });
        let exe_str = exe_path.to_string_lossy().to_string();
        let quoted = format!("/K \"{}\"", exe_str.replace('"', ""));
        Command::new("cmd")
            .raw_arg(quoted)
            .current_dir(cwd)
            .spawn()?;
        return Ok(());
    }

    let mut cmd = Command::new(&exe_path);
    let drive_root = Path::new(&format!("{}:\\", cfg.drive_letter.to_ascii_uppercase())).exists();
    if id != AppId::Chrome || variant.supports_chromium_profile {
        for arg in &spec.args {
            // Only pass `--user-data-dir=V:\...` when the target VHDX drive is actually mounted!
            if arg.to_ascii_lowercase().starts_with("--user-data-dir=") {
                if drive_root {
                    let profile_dir = cfg.chrome_profile_dir();
                    let _ = std::fs::create_dir_all(&profile_dir);
                    cmd.arg(format!("--user-data-dir={}", profile_dir.display()));
                }
            } else {
                cmd.arg(arg);
            }
        }
    }
    if let Some(extra) = extra_arg {
        cmd.arg(extra);
    }
    cmd.spawn()?;
    Ok(())
}

pub fn snap_hwnd_to_rect(hwnd_raw: isize, rect: Rect) -> bool {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let ok = SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            SWP_SHOWWINDOW,
        )
        .is_ok();

        let fg = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        ok
    }
}

pub fn minimize_app_window(cfg: &VibeConfig, id: AppId) {
    if let Some(hwnd_raw) = find_app_hwnd(cfg, id) {
        let hwnd = HWND(hwnd_raw as *mut _);
        unsafe {
            if IsWindow(Some(hwnd)).as_bool() {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
    }
}

pub fn apply_layout(cfg: &VibeConfig, preset: LayoutPreset, screen: Rect) -> io::Result<()> {
    let (inset_top, gap) = match preset {
        LayoutPreset::Focus(_) => (0, 0),
        LayoutPreset::Split6535(_, _) | LayoutPreset::Split5050(_, _) => (0, 6),
        LayoutPreset::HappFloat => (12, 12),
        LayoutPreset::DesktopHome => (0, 0),
    };
    let slots = compute_layout_rects(preset, screen, inset_top, gap);
    let mut pending_snap: Vec<(AppId, Rect)> = Vec::new();
    for (app_id, rect) in slots {
        if let Some(hwnd) = find_app_hwnd(cfg, app_id) {
            snap_hwnd_to_rect(hwnd, rect);
        } else {
            launch_app(cfg, app_id, None)?;
            pending_snap.push((app_id, rect));
        }
    }
    if !pending_snap.is_empty() {
        let cfg_clone = cfg.clone();
        std::thread::Builder::new()
            .name("vibe-tile-wait".into())
            .spawn(move || {
                let mut remaining = pending_snap;
                for _ in 0..20 {
                    std::thread::sleep(Duration::from_millis(200));
                    remaining.retain(|(id, rect)| {
                        if let Some(hwnd) = find_app_hwnd(&cfg_clone, *id) {
                            snap_hwnd_to_rect(hwnd, *rect);
                            false
                        } else {
                            true
                        }
                    });
                    if remaining.is_empty() {
                        break;
                    }
                }
            })
            .ok();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tiling_layout_rects_and_hwnd_filtering() {
        let screen = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };

        let focus = compute_layout_rects(LayoutPreset::Focus(AppId::Antigravity), screen, 44, 8);
        assert_eq!(focus.len(), 1);
        assert_eq!(focus[0].0, AppId::Antigravity);
        assert_eq!(
            focus[0].1,
            Rect {
                x: 8,
                y: 52,
                w: 1904,
                h: 1020
            }
        );

        let split = compute_layout_rects(
            LayoutPreset::Split6535(AppId::Antigravity, AppId::Chrome),
            screen,
            44,
            8,
        );
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].0, AppId::Antigravity);
        assert_eq!(split[1].0, AppId::Chrome);
        assert!(split[0].1.w > split[1].1.w);
        assert_eq!(split[0].1.x + split[0].1.w + 8, split[1].1.x);
        assert_eq!(split[1].1.x + split[1].1.w + 8, 1920);

        let half = compute_layout_rects(
            LayoutPreset::Split5050(AppId::Antigravity, AppId::Gemini),
            screen,
            44,
            8,
        );
        assert_eq!(half.len(), 2);
        assert_eq!(half[0].1.w, half[1].1.w);

        let candidates = vec![
            WindowCandidate {
                hwnd: 10,
                pid: 1,
                image_name: "chrome.exe".into(),
                visible: false,
                width: 1200,
                height: 800,
                is_tool_window: false,
                is_minimized: false,
            },
            WindowCandidate {
                hwnd: 11,
                pid: 2,
                image_name: "chrome.exe".into(),
                visible: true,
                width: 40,
                height: 40,
                is_tool_window: false,
                is_minimized: false,
            },
            WindowCandidate {
                hwnd: 12,
                pid: 3,
                image_name: "chrome.exe".into(),
                visible: true,
                width: 1400,
                height: 900,
                is_tool_window: true,
                is_minimized: false,
            },
            WindowCandidate {
                hwnd: 13,
                pid: 4,
                image_name: "chrome.exe".into(),
                visible: true,
                width: 1400,
                height: 900,
                is_tool_window: false,
                is_minimized: false,
            },
        ];
        assert_eq!(filter_main_window_hwnd(&candidates, "chrome.exe"), Some(13));
    }

    #[test]
    fn test_minimized_iconic_window_is_not_filtered_out_by_small_rect() {
        let candidates = vec![WindowCandidate {
            hwnd: 77,
            pid: 9,
            image_name: "chrome.exe".into(),
            visible: true,
            width: 160,
            height: 28,
            is_tool_window: false,
            is_minimized: true,
        }];
        assert_eq!(filter_main_window_hwnd(&candidates, "chrome.exe"), Some(77));
    }
}
