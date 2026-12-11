#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vibe_os::config::{AppId, VibeConfig};
use vibe_os::disk::vhdx::{ensure_vibe_disk_mounted, query_disk_stats};
use vibe_os::engine::renderer::VibeRenderer;
use vibe_os::engine::spring::{FrameScheduler, RenderMode};
use vibe_os::input::hooks::{HotkeyEvent, spawn_global_hooks, stop_global_hooks};
use vibe_os::sys::installer::{
    DEV_TOOLS, InstallState, active_variant_for_spec, install_dev_tool_silently,
    install_variant_silently, is_dev_tool_installed, resolve_installed_exe, resolve_variant_exe,
    variants_for_slot,
};
use vibe_os::sys::optimizer::{
    acquire_single_instance_mutex, enforce_windows_shell_hidden, enter_vibe_mode, is_elevated,
    mark_clean_exit, restore_windows_from_state, spawn_watchdog, trim_single_process,
};
use vibe_os::sys::ram_diet::{RamDietTracker, apply_diet_actions};
use vibe_os::sys::telemetry::{
    SystemSnapshot, TelemetrySampler, default_slot_exes, set_master_volume, toggle_mute,
};
use vibe_os::ui::palette::{
    PaletteIntent, parse_palette_input, run_micro_terminal_command, search_vibe_files,
};
use vibe_os::ui::projects::{
    ProjectEntry, create_vibe_project, next_auto_project_name, scan_vibe_projects,
};
use vibe_os::ui::spine::{
    CleanOsState, CleanSpineShell, SettingsTab, SpineAction, SurfaceStyle, THEME_PRESETS, UiLang,
};
use vibe_os::wm::tiling::{LayoutPreset, Rect, apply_layout, launch_app};
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, RECT};
#[cfg(windows)]
use windows::Win32::System::Power::SetSuspendState;
#[cfg(windows)]
use windows::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, HWND_BOTTOM, HWND_TOP, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
    SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SetWindowPos, SystemParametersInfoW,
};
#[cfg(windows)]
use windows::core::{PCWSTR, w};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Fullscreen, Window, WindowId};

/// Prevents concurrent restore races between hook EmergencyExit and main event loop exit.
static RESTORE_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
enum UserEvent {
    Hotkey(HotkeyEvent),
    Telemetry(SystemSnapshot),
    PaletteResult(Vec<String>),
    InstallFinished(AppId, String, Result<String, String>),
    DevToolInstallFinished(usize, Result<String, String>),
}

fn primary_screen_rect(live_mode: bool) -> Rect {
    #[cfg(windows)]
    unsafe {
        if !live_mode {
            let mut work = RECT::default();
            if SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut work as *mut RECT as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
                && work.right > work.left
                && work.bottom > work.top
            {
                return Rect {
                    x: work.left,
                    y: work.top,
                    w: work.right - work.left,
                    h: work.bottom - work.top,
                };
            }
        }
        let w = GetSystemMetrics(SM_CXSCREEN).max(1280);
        let h = GetSystemMetrics(SM_CYSCREEN).max(720);
        Rect { x: 0, y: 0, w, h }
    }
    #[cfg(target_os = "linux")]
    {
        let _ = live_mode;
        use x11rb::connection::Connection;
        if let Ok((conn, screen_num)) = x11rb::connect(None) {
            let screen = &conn.setup().roots[screen_num];
            return Rect {
                x: 0,
                y: 0,
                w: (screen.width_in_pixels as i32).max(1280),
                h: (screen.height_in_pixels as i32).max(720),
            };
        }
        Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        }
    }
}

#[cfg(windows)]
fn relaunch_elevated() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let exe_w: Vec<u16> = exe.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let args: String = std::env::args()
        .skip(1)
        .map(|a| format!("\"{}\"", a.replace('"', "\\\"")))
        .collect::<Vec<_>>()
        .join(" ");
    let args_w: Vec<u16> = args.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let res = ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(exe_w.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(args_w.as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        (res.0 as isize) > 32
    }
}

#[cfg(not(windows))]
fn relaunch_elevated() -> bool {
    false
}

fn slot_exes_from_config(cfg: &VibeConfig) -> [String; AppId::COUNT] {
    let mut out = default_slot_exes();
    for id in AppId::ALL {
        if let Some(spec) = cfg.app(id) {
            let v = active_variant_for_spec(spec);
            out[id.index()] = v.exe_name.to_ascii_lowercase();
        }
    }
    out
}

fn run_restore_once(live_mode: bool, state_path: &std::path::Path) {
    stop_global_hooks();
    if live_mode && !RESTORE_STARTED.swap(true, Ordering::SeqCst) {
        let _ = restore_windows_from_state(state_path);
        let _ = mark_clean_exit(state_path);
    }
}

struct VibeOsApp {
    cfg: VibeConfig,
    live_mode: bool,
    windowed: bool,
    state_path: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
    slot_exes: Arc<Mutex<[String; AppId::COUNT]>>,
    renderer: Option<VibeRenderer>,
    shell: CleanSpineShell,
    state: CleanOsState,
    projects: Vec<ProjectEntry>,
    palette_cwd: PathBuf,
    diet: RamDietTracker,
    scheduler: FrameScheduler,
    active_layout_apps: Vec<AppId>,
    pointer: [f32; 2],
    dirty: bool,
    trimmed_self_once: bool,
    modifiers: ModifiersState,
    started_at: Instant,
    last_frame: Instant,
    last_fs_scan: Instant,
    exit_confirm_until: Option<Instant>,
    shell_visible: bool,
}

impl VibeOsApp {
    #[allow(clippy::too_many_arguments)]
    fn new(
        cfg: VibeConfig,
        live_mode: bool,
        windowed: bool,
        state_path: PathBuf,
        proxy: EventLoopProxy<UserEvent>,
        slot_exes: Arc<Mutex<[String; AppId::COUNT]>>,
        initial_snap: SystemSnapshot,
        startup_notice: Option<String>,
    ) -> Self {
        let idle_secs = cfg.idle_diet_secs;
        let mut state = CleanOsState::initial(live_mode);
        state.ui_lang = UiLang::from_key(&cfg.ui_lang);
        state.theme_key = cfg.theme_accent.clone();
        state.surface_style = SurfaceStyle::from_key(&cfg.surface_style);
        state.tutorial_open = !cfg.tutorial_seen;
        if state.ui_lang.is_en() {
            state.palette_lines = vec!["Search V: files or run shell commands (git, cargo, npm)".into()];
        }
        state.notice = startup_notice;
        let proj_dir = cfg.effective_projects_dir();
        let _ = std::fs::create_dir_all(&proj_dir);
        let palette_cwd = if proj_dir.is_dir() {
            proj_dir
        } else {
            PathBuf::from(r"C:\")
        };

        let mut app = Self {
            cfg,
            live_mode,
            windowed,
            state_path,
            proxy,
            slot_exes,
            renderer: None,
            shell: CleanSpineShell::new(),
            state,
            projects: Vec::new(),
            palette_cwd,
            diet: RamDietTracker::new(idle_secs),
            scheduler: FrameScheduler,
            active_layout_apps: Vec::new(),
            pointer: [-1000.0, -1000.0],
            dirty: true,
            trimmed_self_once: false,
            modifiers: ModifiersState::empty(),
            started_at: Instant::now(),
            last_frame: Instant::now(),
            last_fs_scan: Instant::now(),
            exit_confirm_until: None,
            shell_visible: true,
        };
        app.sync_telemetry_slots();
        app.refresh_disk_and_projects();
        app.refresh_installed_apps();
        app.refresh_dev_tools();
        app.apply_telemetry(initial_snap, false);
        app
    }

    fn sync_telemetry_slots(&self) {
        if let Ok(mut guard) = self.slot_exes.lock() {
            *guard = slot_exes_from_config(&self.cfg);
        }
    }

    fn refresh_disk_and_projects(&mut self) {
        if let Ok(stats) = query_disk_stats(self.cfg.drive_letter) {
            self.state.disk_mounted = true;
            self.state.disk_used_gb = stats.used_gb() as f32;
            self.state.disk_total_gb = stats.total_gb().max(1.0) as f32;
        } else {
            self.state.disk_mounted = false;
        }
        let proj_dir = self.cfg.effective_projects_dir();
        if proj_dir.is_dir() && !self.palette_cwd.is_dir() {
            self.palette_cwd = proj_dir.clone();
        }
        if let Ok(list) = scan_vibe_projects(&proj_dir) {
            self.state.projects = list.iter().map(|p| p.name.clone()).collect();
            self.projects = list;
        }
    }

    fn refresh_installed_apps(&mut self) {
        for id in AppId::ALL {
            let idx = id.index();
            if let Some(spec) = self.cfg.app(id) {
                let active_v = active_variant_for_spec(spec);
                self.state.apps[idx].apply_variant(active_v.key);
            }
            for (v_idx, variant) in variants_for_slot(id).iter().enumerate() {
                if let Some(pill) = self.state.apps[idx].variants.get_mut(v_idx) {
                    pill.installed = resolve_variant_exe(variant).is_some();
                }
            }
            if self.state.apps[idx].install_state == InstallState::Installing {
                continue;
            }
            let installed = self
                .cfg
                .app(id)
                .and_then(resolve_installed_exe)
                .is_some();
            if installed {
                self.state.apps[idx].install_state = InstallState::Installed;
            } else if !matches!(self.state.apps[idx].install_state, InstallState::Failed(_)) {
                self.state.apps[idx].install_state = InstallState::NotInstalled;
            }
        }
    }

    fn refresh_dev_tools(&mut self) {
        for (idx, tool) in DEV_TOOLS.iter().enumerate() {
            if let Some(card) = self.state.dev_tools.get_mut(idx) {
                if card.state == InstallState::Installing {
                    continue;
                }
                if is_dev_tool_installed(tool) {
                    card.state = InstallState::Installed;
                } else if !matches!(card.state, InstallState::Failed(_)) {
                    card.state = InstallState::NotInstalled;
                }
            }
        }
    }

    fn persist_config(&self) {
        let local_path = self
            .state_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("config.toml");
        let _ = self.cfg.save(&local_path);
        if self.state.disk_mounted {
            let vhdx_path =
                PathBuf::from(format!(r"{}:\vibe-os\config.toml", self.cfg.drive_letter));
            let _ = self.cfg.save(&vhdx_path);
        }
    }

    fn select_and_maybe_install_variant(&mut self, slot: AppId, variant_idx: usize) {
        let variants = variants_for_slot(slot);
        let Some(chosen) = variants.get(variant_idx) else {
            return;
        };
        let resolved_exe = resolve_variant_exe(chosen);
        if let Some(spec) = self.cfg.app_mut(slot) {
            spec.variant_key = chosen.key.to_string();
            spec.label = chosen.title.to_string();
            if let Some(path) = &resolved_exe {
                spec.exe_path = path.clone();
            } else {
                spec.exe_path = PathBuf::from(chosen.exe_name);
            }
        }
        self.sync_telemetry_slots();
        let idx = slot.index();
        self.state.apps[idx].apply_variant(chosen.key);
        self.persist_config();

        if resolved_exe.is_some() {
            self.state.apps[idx].install_state = InstallState::Installed;
            self.state.notice = Some(if self.state.ui_lang.is_en() {
                format!("Assigned {} to {}", chosen.title, slot.role_title_en())
            } else {
                format!("В слот «{}» назначен {}", slot.role_title(), chosen.title)
            });
            self.dirty = true;
        } else {
            self.state.apps[idx].install_state = InstallState::NotInstalled;
            self.start_app_install(slot);
        }
    }

    fn start_app_install(&mut self, id: AppId) {
        let idx = id.index();
        if self.state.apps[idx].install_state == InstallState::Installing {
            return;
        }
        let variant_key = self.state.apps[idx].variant_key.clone();
        let title = self.state.apps[idx].title.clone();
        self.state.apps[idx].install_state = InstallState::Installing;
        for pill in &mut self.state.apps[idx].variants {
            if pill.key == variant_key {
                pill.installing = true;
            }
        }
        self.state.notice = Some(if self.state.ui_lang.is_en() {
            format!("Downloading & installing {} from official source...", title)
        } else {
            format!(
                "Скачиваем и устанавливаем {} с официального источника...",
                title
            )
        });
        self.dirty = true;

        let proxy = self.proxy.clone();
        let key_for_thread = variant_key.clone();
        std::thread::Builder::new()
            .name(format!("vibe-install-{}", variant_key))
            .spawn(move || {
                let res = install_variant_silently(&key_for_thread);
                let _ = proxy.send_event(UserEvent::InstallFinished(id, key_for_thread, res));
            })
            .ok();
    }

    fn start_dev_tool_install(&mut self, tool_idx: usize) {
        let Some(card) = self.state.dev_tools.get_mut(tool_idx) else {
            return;
        };
        if matches!(card.state, InstallState::Installed | InstallState::Installing) {
            return;
        }
        let title = card.title.clone();
        card.state = InstallState::Installing;
        self.state.notice = Some(if self.state.ui_lang.is_en() {
            format!("Downloading & installing {} from official source...", title)
        } else {
            format!(
                "Скачиваем и устанавливаем {} с официального источника...",
                title
            )
        });
        self.dirty = true;

        let proxy = self.proxy.clone();
        std::thread::Builder::new()
            .name(format!("vibe-devtool-{}", tool_idx))
            .spawn(move || {
                let res = install_dev_tool_silently(tool_idx);
                let _ = proxy.send_event(UserEvent::DevToolInstallFinished(tool_idx, res));
            })
            .ok();
    }

    #[cfg(windows)]
    fn window_hwnd(&self) -> Option<HWND> {
        let r = self.renderer.as_ref()?;
        let Ok(handle) = r.window().window_handle() else {
            return None;
        };
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
            _ => None,
        }
    }

    #[cfg(target_os = "linux")]
    fn window_x11_id(&self) -> Option<u32> {
        let r = self.renderer.as_ref()?;
        let Ok(handle) = r.window().window_handle() else {
            return None;
        };
        match handle.as_raw() {
            RawWindowHandle::Xlib(h) => Some(h.window as u32),
            RawWindowHandle::Xcb(h) => Some(h.window.get()),
            _ => None,
        }
    }

    fn show_shell_front(&mut self) {
        self.shell_visible = true;
        #[cfg(windows)]
        if let Some(hwnd) = self.window_hwnd() {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(xid) = self.window_x11_id() {
            use x11rb::connection::Connection;
            use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, StackMode};
            if let Ok((conn, _)) = x11rb::connect(None) {
                let _ = conn.configure_window(
                    xid,
                    &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                );
                let _ = conn.flush();
            }
        }
        if let Some(r) = &self.renderer {
            let win = r.window();
            win.set_minimized(false);
            win.set_visible(true);
            win.focus_window();
            self.dirty = true;
            win.request_redraw();
        }
    }

    fn send_shell_behind(&mut self) {
        self.shell_visible = false;
        if self.live_mode {
            // Keep VibeOS alive as the permanent OLED desktop layer underneath all apps
            // so closing/floating any app NEVER reveals an empty black void!
            #[cfg(windows)]
            if let Some(hwnd) = self.window_hwnd() {
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_BOTTOM),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            #[cfg(target_os = "linux")]
            if let Some(xid) = self.window_x11_id() {
                use x11rb::connection::Connection;
                use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, StackMode};
                if let Ok((conn, _)) = x11rb::connect(None) {
                    let _ = conn.configure_window(
                        xid,
                        &ConfigureWindowAux::new().stack_mode(StackMode::BELOW),
                    );
                    let _ = conn.flush();
                }
            }
        } else if let Some(r) = &self.renderer {
            r.window().set_minimized(true);
        }
    }

    fn restore_and_exit(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(windows)]
        {
            run_restore_once(self.live_mode, &self.state_path);
            event_loop.exit();
        }
        #[cfg(not(windows))]
        {
            run_restore_once(self.live_mode, &self.state_path);
            if self.live_mode && !self.windowed {
                let _ = std::process::Command::new("systemctl")
                    .arg("reboot")
                    .spawn();
            }
            event_loop.exit();
        }
    }

    fn focus_or_launch_app(&mut self, id: AppId) {
        self.state.selected_app = id;
        if self.state.apps[id.index()].install_state != InstallState::Installed {
            self.show_shell_front();
            self.start_app_install(id);
            return;
        }
        self.active_layout_apps = vec![id];
        let screen = primary_screen_rect(self.live_mode);
        let preset = if id == AppId::Happ {
            LayoutPreset::HappFloat
        } else {
            LayoutPreset::Focus(id)
        };
        match apply_layout(&self.cfg, preset, screen) {
            Ok(()) => self.send_shell_behind(),
            Err(e) => {
                self.show_shell_front();
                self.state.notice = Some(format!("Не удалось открыть приложение: {}", e));
                self.dirty = true;
            }
        }
    }

    fn apply_split(&mut self, preset: LayoutPreset) {
        let targets: Vec<AppId> = match preset {
            LayoutPreset::Split6535(a, b) | LayoutPreset::Split5050(a, b) => vec![a, b],
            LayoutPreset::Focus(a) => vec![a],
            _ => vec![],
        };
        for &id in &targets {
            if self.state.apps[id.index()].install_state != InstallState::Installed {
                self.show_shell_front();
                self.start_app_install(id);
                return;
            }
        }
        self.active_layout_apps = targets;
        let screen = primary_screen_rect(self.live_mode);
        match apply_layout(&self.cfg, preset, screen) {
            Ok(()) => self.send_shell_behind(),
            Err(e) => {
                self.show_shell_front();
                self.state.notice = Some(format!("Ошибка сплит-режима: {}", e));
                self.dirty = true;
            }
        }
    }

    fn execute_palette_query(&mut self) {
        let raw = self.state.palette_query.clone();
        match parse_palette_input(&raw) {
            PaletteIntent::Empty => {}
            PaletteIntent::ShellCommand(cmd) => {
                self.state.palette_query.clear();
                // Real stateful `cd <dir>` inside micro-terminal
                let lower = cmd.to_ascii_lowercase();
                if lower == "cd" || lower.starts_with("cd ") {
                    let arg = cmd[2..].trim().trim_matches('"');
                    let next_dir = if arg.is_empty() {
                        let p = self.cfg.effective_projects_dir();
                        if p.is_dir() { p } else { PathBuf::from(r"C:\") }
                    } else if arg == ".." {
                        self.palette_cwd
                            .parent()
                            .map(PathBuf::from)
                            .unwrap_or_else(|| self.palette_cwd.clone())
                    } else {
                        let p = PathBuf::from(arg);
                        if p.is_absolute() {
                            p
                        } else {
                            self.palette_cwd.join(p)
                        }
                    };
                    if next_dir.is_dir() {
                        self.palette_cwd = next_dir;
                        self.state.palette_lines = vec![if self.state.ui_lang.is_en() {
                            format!("Working directory: {}", self.palette_cwd.display())
                        } else {
                            format!("Текущая папка: {}", self.palette_cwd.display())
                        }];
                    } else {
                        self.state.palette_lines = vec![if self.state.ui_lang.is_en() {
                            format!("Directory not found: {}", next_dir.display())
                        } else {
                            format!("Папка не найдена: {}", next_dir.display())
                        }];
                    }
                    self.dirty = true;
                    return;
                }

                let cwd = self.palette_cwd.clone();
                let proxy = self.proxy.clone();
                self.state.palette_lines = vec![if self.state.ui_lang.is_en() {
                    format!("> {}  (running...)", cmd)
                } else {
                    format!("> {}  (выполняется...)", cmd)
                }];
                std::thread::Builder::new()
                    .name("vibe-palette-cmd".into())
                    .spawn(move || {
                        let mut lines = vec![format!("> {}", cmd)];
                        lines.extend(run_micro_terminal_command(&cmd, &cwd));
                        let _ = proxy.send_event(UserEvent::PaletteResult(lines));
                    })
                    .ok();
            }
            PaletteIntent::SearchQuery(q) => {
                let root = self.cfg.effective_projects_dir();
                let hits = search_vibe_files(&root, &q, 12);
                if hits.is_empty() {
                    self.state.palette_lines = vec![if self.state.ui_lang.is_en() {
                        format!("No matches for \"{}\"", q)
                    } else {
                        format!("Ничего не найдено по запросу «{}»", q)
                    }];
                } else {
                    let mut lines = vec![if self.state.ui_lang.is_en() {
                        format!("Matches ({}):", hits.len())
                    } else {
                        format!("Найдено ({}):", hits.len())
                    }];
                    lines.extend(hits);
                    self.state.palette_lines = lines;
                }
            }
        }
        self.dirty = true;
    }

    fn handle_action(&mut self, action: SpineAction, event_loop: &ActiveEventLoop) {
        match action {
            SpineAction::SelectApp(id) => {
                if self.state.selected_app == id {
                    if self.state.apps[id.index()].install_state == InstallState::Installed {
                        self.focus_or_launch_app(id);
                    } else {
                        self.start_app_install(id);
                    }
                } else {
                    self.state.selected_app = id;
                    self.dirty = true;
                }
            }
            SpineAction::LaunchApp(id) => {
                self.focus_or_launch_app(id);
            }
            SpineAction::InstallApp(id) => {
                self.start_app_install(id);
            }
            SpineAction::ToggleSettings => {
                let next = !self.state.settings_open;
                self.state.tutorial_open = false;
                self.state.palette_open = false;
                self.state.settings_open = next;
                if next {
                    self.refresh_installed_apps();
                    self.refresh_dev_tools();
                }
                self.dirty = true;
            }
            SpineAction::CloseSettings => {
                self.state.settings_open = false;
                self.dirty = true;
            }
            SpineAction::SwitchSettingsTab(tab) => {
                self.state.settings_tab = tab;
                if tab == SettingsTab::DevTools {
                    self.refresh_dev_tools();
                }
                self.dirty = true;
            }
            SpineAction::PickSettingsVariant(slot, variant_idx) => {
                self.select_and_maybe_install_variant(slot, variant_idx);
            }
            SpineAction::InstallDevTool(idx) => {
                self.start_dev_tool_install(idx);
            }
            SpineAction::PickThemeAccent(idx) => {
                if let Some(preset) = THEME_PRESETS.get(idx) {
                    self.state.theme_key = preset.key.to_string();
                    self.cfg.theme_accent = preset.key.to_string();
                    self.persist_config();
                    self.dirty = true;
                }
            }
            SpineAction::PickSurfaceStyle(st) => {
                self.state.surface_style = st;
                self.cfg.surface_style = st.key().to_string();
                self.persist_config();
                self.dirty = true;
            }
            SpineAction::PickUiLang(lang) => {
                self.state.ui_lang = lang;
                self.cfg.ui_lang = lang.key().to_string();
                self.state.palette_lines = vec![if lang.is_en() {
                    "Search V: files or run shell commands (git, cargo, npm)".into()
                } else {
                    "Поиск на V: или команды (git, cargo, npm)".into()
                }];
                self.persist_config();
                self.dirty = true;
            }
            SpineAction::OpenTutorial => {
                self.state.settings_open = false;
                self.state.palette_open = false;
                self.state.tutorial_step = 0;
                self.state.tutorial_open = true;
                self.dirty = true;
            }
            SpineAction::TutorialPrev => {
                self.state.tutorial_step = self.state.tutorial_step.saturating_sub(1);
                self.dirty = true;
            }
            SpineAction::TutorialNext => {
                self.state.tutorial_step = (self.state.tutorial_step + 1).min(3);
                self.dirty = true;
            }
            SpineAction::SkipTutorial | SpineAction::CloseTutorial => {
                self.state.tutorial_open = false;
                self.cfg.tutorial_seen = true;
                self.persist_config();
                self.dirty = true;
            }
            SpineAction::OpenWifiSettings => {
                #[cfg(windows)]
                unsafe {
                    let _ = ShellExecuteW(
                        None,
                        w!("open"),
                        w!("ms-settings:network-wifi"),
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    );
                }
                #[cfg(not(windows))]
                {
                    let _ = std::process::Command::new("alacritty")
                        .args(["--title", "Wi-Fi Network", "-e", "nmtui"])
                        .spawn();
                }
            }
            SpineAction::SplitAgyChrome => {
                self.apply_split(LayoutPreset::Split6535(AppId::Antigravity, AppId::Chrome));
            }
            SpineAction::SplitAgyGemini => {
                self.apply_split(LayoutPreset::Split5050(AppId::Antigravity, AppId::Gemini));
            }
            SpineAction::OpenPalette => {
                self.state.settings_open = false;
                self.state.tutorial_open = false;
                self.state.palette_open = !self.state.palette_open;
                self.dirty = true;
            }
            SpineAction::OpenProject(idx) => {
                if let Some(proj) = self.projects.get(idx).cloned() {
                    let target_slot = if self.state.selected_app == AppId::Editor
                        && self.state.apps[AppId::Editor.index()].install_state
                            == InstallState::Installed
                    {
                        AppId::Editor
                    } else {
                        AppId::Antigravity
                    };
                    if self.state.apps[target_slot.index()].install_state != InstallState::Installed
                    {
                        self.start_app_install(target_slot);
                        return;
                    }
                    let path_str = proj.path.to_string_lossy().to_string();
                    self.active_layout_apps = vec![target_slot];
                    match launch_app(&self.cfg, target_slot, Some(&path_str)) {
                        Ok(()) => self.send_shell_behind(),
                        Err(e) => {
                            self.show_shell_front();
                            self.state.notice = Some(format!("Ошибка открытия проекта: {}", e));
                            self.dirty = true;
                        }
                    }
                }
            }
            SpineAction::CreateProject => {
                let root = self.cfg.effective_projects_dir();
                let name = next_auto_project_name(&self.projects);
                match create_vibe_project(&root, &name) {
                    Ok(path) => {
                        self.refresh_disk_and_projects();
                        self.state.notice = Some(if self.state.ui_lang.is_en() {
                            format!("Created project {}", path.display())
                        } else {
                            format!("Создан проект {}", path.display())
                        });
                        self.dirty = true;
                    }
                    Err(e) => {
                        self.state.notice = Some(if self.state.ui_lang.is_en() {
                            format!("Failed to create project ({})", e)
                        } else {
                            format!("Не удалось создать проект ({})", e)
                        });
                        self.dirty = true;
                    }
                }
            }
            SpineAction::ToggleMute => {
                if let Some(muted) = toggle_mute() {
                    self.state.muted = muted;
                    self.dirty = true;
                } else {
                    self.state.notice = Some(if self.state.ui_lang.is_en() {
                        "Audio device not found".into()
                    } else {
                        "Аудиоустройство не найдено".into()
                    });
                    self.dirty = true;
                }
            }
            SpineAction::SleepPc => {
                #[cfg(windows)]
                let ok = unsafe { SetSuspendState(0, 0, 0) != 0 };
                #[cfg(not(windows))]
                let ok = std::process::Command::new("systemctl")
                    .arg("suspend")
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if !ok {
                    self.state.notice = Some(if self.state.ui_lang.is_en() {
                        "Could not put PC to sleep".into()
                    } else {
                        "Не удалось перевести ПК в сон".into()
                    });
                    self.dirty = true;
                }
            }
            SpineAction::ExitToWindows => {
                if self.live_mode {
                    if self.exit_confirm_until.is_some_and(|t| Instant::now() < t) {
                        self.restore_and_exit(event_loop);
                    } else {
                        self.exit_confirm_until = Some(Instant::now() + Duration::from_secs(4));
                        self.state.exit_confirm = true;
                        self.state.notice = Some(if self.state.ui_lang.is_en() {
                            "Click \"Confirm?\" again within 4s to return to Windows (or press Ctrl+Alt+Shift+Backspace)"
                                .into()
                        } else {
                            "Нажми «Точно выйти?» ещё раз в течение 4с для возврата в Windows (или Ctrl+Alt+Shift+Backspace)"
                                .into()
                        });
                        self.dirty = true;
                    }
                } else {
                    self.restore_and_exit(event_loop);
                }
            }
        }
    }

    fn apply_telemetry(&mut self, snap: SystemSnapshot, allow_periodic_fs_scan: bool) {
        if self.state.exit_confirm
            && self
                .exit_confirm_until
                .is_none_or(|t| Instant::now() >= t)
        {
            self.state.exit_confirm = false;
            self.exit_confirm_until = None;
            self.dirty = true;
        }
        self.state.cpu_pct = snap.cpu_pct;
        self.state.total_ram_mb = snap.total_ram_mb;
        self.state.windows_bg_ram_mb = snap.windows_bg_ram_mb;
        self.state.vibe_os_ram_mb = snap.vibe_os_ram_mb;
        self.state.volume_pct = snap.volume_pct;
        self.state.muted = snap.muted;
        self.state.battery_pct = snap.battery_pct;
        self.state.battery_charging = snap.battery_charging;
        self.state.lang = snap.layout_lang;
        self.state.net_online = snap.net_online;
        self.state.happ_connected = snap.happ_active;
        self.state.time_str = snap.time_str;

        let mut active_now = Vec::new();
        if let Some(fg) = snap.foreground_app {
            active_now.push(fg);
        }
        if !self.shell_visible {
            for &id in &self.active_layout_apps {
                if !active_now.contains(&id) {
                    active_now.push(id);
                }
            }
        }

        let elapsed = self.started_at.elapsed().as_secs();
        let actions = self
            .diet
            .evaluate_multi(elapsed, &active_now, &snap.app_pids);
        if !actions.is_empty() && self.live_mode {
            apply_diet_actions(&actions);
        }

        for id in AppId::ALL {
            let idx = id.index();
            self.state.apps[idx].running = snap.apps_running[idx];
            self.state.apps[idx].ram_mb = snap.apps_ram_mb[idx];
            self.state.apps[idx].eco_diet = self.diet.is_app_throttled(id);
        }

        // Throttle disk/PATH scanning to once every 15s instead of blocking UI thread every 1.5s
        if allow_periodic_fs_scan && self.last_fs_scan.elapsed() >= Duration::from_secs(15) {
            self.last_fs_scan = Instant::now();
            self.refresh_disk_and_projects();
            self.refresh_installed_apps();
        }
        self.dirty = true;
    }
}

impl Drop for VibeOsApp {
    fn drop(&mut self) {
        run_restore_once(self.live_mode, &self.state_path);
    }
}

impl ApplicationHandler<UserEvent> for VibeOsApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("VibeOS")
            .with_decorations(self.windowed)
            .with_inner_size(LogicalSize::new(1600.0, 920.0));
        if !self.windowed {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let renderer = VibeRenderer::new(window.clone(), event_loop);
        self.renderer = Some(renderer);
        self.last_frame = Instant::now();
        window.request_redraw();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Telemetry(snap) => {
                self.apply_telemetry(snap, true);
                if self.shell_visible
                    && let Some(r) = &self.renderer
                {
                    r.window().request_redraw();
                }
            }
            UserEvent::PaletteResult(lines) => {
                self.state.palette_lines = lines;
                self.dirty = true;
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            UserEvent::InstallFinished(id, key, res) => {
                let idx = id.index();
                for pill in &mut self.state.apps[idx].variants {
                    if pill.key == key {
                        pill.installing = false;
                    }
                }
                let title = self.state.apps[idx].title.clone();
                let found = self.cfg.app(id).and_then(resolve_installed_exe);
                match res {
                    Ok(msg) => {
                        if let Some(path) = found
                            && let Some(spec) = self.cfg.app_mut(id)
                        {
                            spec.exe_path = path;
                            self.persist_config();
                        }
                        self.state.apps[idx].install_state = InstallState::Installed;
                        self.state.notice = Some(format!("{} готов к работе ({})", title, msg));
                    }
                    Err(e) => {
                        if let Some(path) = found {
                            if let Some(spec) = self.cfg.app_mut(id) {
                                spec.exe_path = path;
                                self.persist_config();
                            }
                            self.state.apps[idx].install_state = InstallState::Installed;
                            self.state.notice = Some(format!("{} найден и готов к запуску", title));
                        } else {
                            self.state.apps[idx].install_state = InstallState::Failed(e.clone());
                            self.state.notice = Some(format!("Ошибка установки {}: {}", title, e));
                        }
                    }
                }
                self.refresh_installed_apps();
                self.dirty = true;
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            UserEvent::DevToolInstallFinished(tool_idx, res) => {
                if let Some(card) = self.state.dev_tools.get_mut(tool_idx) {
                    let title = card.title.clone();
                    match res {
                        Ok(msg) => {
                            card.state = InstallState::Installed;
                            self.state.notice = Some(format!("{} установлен ({})", title, msg));
                        }
                        Err(e) => {
                            card.state = InstallState::Failed(e.clone());
                            self.state.notice = Some(format!("Ошибка установки {}: {}", title, e));
                        }
                    }
                }
                self.refresh_dev_tools();
                self.dirty = true;
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            UserEvent::Hotkey(hk) => match hk {
                HotkeyEvent::EmergencyExit => self.restore_and_exit(event_loop),
                HotkeyEvent::ToggleShell | HotkeyEvent::HotCornerTopLeft => {
                    if self.shell_visible && hk == HotkeyEvent::ToggleShell {
                        if let Some(&prev) = self.active_layout_apps.first() {
                            self.focus_or_launch_app(prev);
                        } else {
                            self.show_shell_front();
                        }
                    } else {
                        self.show_shell_front();
                    }
                }
                HotkeyEvent::OpenPalette => {
                    self.show_shell_front();
                    self.state.settings_open = false;
                    self.state.tutorial_open = false;
                    self.state.palette_open = !self.state.palette_open;
                    self.dirty = true;
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                }
                HotkeyEvent::FocusApp(id) => {
                    self.focus_or_launch_app(id);
                }
            },
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                if self.live_mode {
                    // Never allow accidental Alt+F4 to kill the Live Mode OS shell
                    self.state.notice = Some(if self.state.ui_lang.is_en() {
                        "Live Mode active — use \"Exit to Win\" button or Ctrl+Alt+Shift+Backspace to return to Windows"
                            .into()
                    } else {
                        "Боевой режим активен — для выхода в Windows нажми «В Windows» или Ctrl+Alt+Shift+Backspace"
                            .into()
                    });
                    self.dirty = true;
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                } else {
                    self.restore_and_exit(event_loop);
                }
            }
            WindowEvent::Focused(focused) => {
                self.shell_visible = focused;
                if focused {
                    self.dirty = true;
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(size.width, size.height);
                    self.dirty = true;
                    r.window().request_redraw();
                }
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = [position.x as f32, position.y as f32];
                self.dirty = true;
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if !self.state.palette_open
                    && !self.state.settings_open
                    && !self.state.tutorial_open
                {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 24.0,
                    };
                    if dy.abs() > 0.01 {
                        if self.shell.hovered == Some(SpineAction::ToggleMute) {
                            let cur = self.state.volume_pct.unwrap_or(50) as i32;
                            let next = (cur + if dy > 0.0 { 5 } else { -5 }).clamp(0, 100) as u8;
                            if set_master_volume(next) {
                                self.state.volume_pct = Some(next);
                                self.dirty = true;
                                if let Some(r) = &self.renderer {
                                    r.window().request_redraw();
                                }
                            }
                        } else if let Some(r) = &self.renderer {
                            let vp = r.viewport_size();
                            let proj_rect = CleanSpineShell::projects_panel_rect(vp);
                            if proj_rect.contains(self.pointer[0], self.pointer[1]) {
                                let (cols, max_rows) = CleanSpineShell::projects_grid_metrics(vp);
                                let total_rows = self.state.projects.len().div_ceil(cols);
                                let max_scroll = total_rows.saturating_sub(max_rows);
                                let next_row = if dy < 0.0 {
                                    (self.state.project_scroll_row + 1).min(max_scroll)
                                } else {
                                    self.state.project_scroll_row.saturating_sub(1)
                                };
                                if next_row != self.state.project_scroll_row {
                                    self.state.project_scroll_row = next_row;
                                    self.dirty = true;
                                    r.window().request_redraw();
                                }
                            }
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let vp = self
                    .renderer
                    .as_ref()
                    .map(|r| r.viewport_size())
                    .unwrap_or([1920.0, 1080.0]);

                if self.state.palette_open {
                    let panel = CleanSpineShell::palette_panel_rect(vp);
                    if !panel.contains(self.pointer[0], self.pointer[1]) {
                        self.state.palette_open = false;
                        self.dirty = true;
                        if let Some(r) = &self.renderer {
                            r.window().request_redraw();
                        }
                    }
                    return;
                }

                if self.state.tutorial_open {
                    if let Some(act) = self.shell.action_at(self.pointer, vp, &self.state) {
                        self.handle_action(act, event_loop);
                    } else {
                        let panel = CleanSpineShell::tutorial_panel_rect(vp);
                        if !panel.contains(self.pointer[0], self.pointer[1]) {
                            self.handle_action(SpineAction::CloseTutorial, event_loop);
                        }
                    }
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                    return;
                }

                if self.state.settings_open {
                    if let Some(act) = self.shell.action_at(self.pointer, vp, &self.state) {
                        self.handle_action(act, event_loop);
                    } else {
                        let panel = CleanSpineShell::settings_panel_rect(vp);
                        if !panel.contains(self.pointer[0], self.pointer[1]) {
                            self.state.settings_open = false;
                            self.dirty = true;
                        }
                    }
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                    return;
                }

                if let Some(act) = self.shell.action_at(self.pointer, vp, &self.state) {
                    self.handle_action(act, event_loop);
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if self.state.palette_open {
                    match event.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            self.state.palette_open = false;
                            self.dirty = true;
                        }
                        Key::Named(NamedKey::Backspace) => {
                            self.state.palette_query.pop();
                            self.dirty = true;
                        }
                        Key::Named(NamedKey::Enter) => {
                            self.execute_palette_query();
                        }
                        Key::Named(NamedKey::Space)
                            if !self.modifiers.alt_key() && !self.modifiers.control_key() =>
                        {
                            self.state.palette_query.push(' ');
                            self.dirty = true;
                        }
                        _ if !self.modifiers.alt_key() && !self.modifiers.control_key() => {
                            if let Some(txt) = &event.text {
                                let clean: String =
                                    txt.chars().filter(|c| !c.is_control()).collect();
                                if !clean.is_empty() {
                                    self.state.palette_query.push_str(&clean);
                                    self.dirty = true;
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                    return;
                }

                if self.state.tutorial_open {
                    match event.physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {
                            self.handle_action(SpineAction::CloseTutorial, event_loop);
                        }
                        PhysicalKey::Code(KeyCode::ArrowRight)
                        | PhysicalKey::Code(KeyCode::Enter) => {
                            if self.state.tutorial_step >= 3 {
                                self.handle_action(SpineAction::CloseTutorial, event_loop);
                            } else {
                                self.handle_action(SpineAction::TutorialNext, event_loop);
                            }
                        }
                        PhysicalKey::Code(KeyCode::ArrowLeft) => {
                            self.handle_action(SpineAction::TutorialPrev, event_loop);
                        }
                        _ => {}
                    }
                    if let Some(r) = &self.renderer {
                        r.window().request_redraw();
                    }
                    return;
                }

                if self.state.settings_open {
                    if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                        self.state.settings_open = false;
                        self.dirty = true;
                        if let Some(r) = &self.renderer {
                            r.window().request_redraw();
                        }
                    }
                    return;
                }

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) if !self.live_mode => {
                        self.restore_and_exit(event_loop);
                    }
                    PhysicalKey::Code(KeyCode::Enter) => {
                        self.focus_or_launch_app(self.state.selected_app);
                    }
                    PhysicalKey::Code(KeyCode::ArrowDown) => {
                        let next = (self.state.selected_app.index() + 1) % AppId::COUNT;
                        self.state.selected_app =
                            AppId::from_index(next).unwrap_or(AppId::Antigravity);
                        self.dirty = true;
                    }
                    PhysicalKey::Code(KeyCode::ArrowUp) => {
                        let next =
                            (self.state.selected_app.index() + AppId::COUNT - 1) % AppId::COUNT;
                        self.state.selected_app =
                            AppId::from_index(next).unwrap_or(AppId::Antigravity);
                        self.dirty = true;
                    }
                    _ => {}
                }
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
                self.last_frame = now;

                if let Some(r) = &mut self.renderer {
                    let vp = r.viewport_size();
                    let animating = self.shell.update(dt, self.pointer, vp, &self.state);
                    let was_dirty = self.dirty;
                    if animating || was_dirty {
                        let scene = self.shell.build_scene(vp, self.pointer, &self.state);
                        r.render(&scene);
                    }

                    if !self.trimmed_self_once {
                        self.trimmed_self_once = true;
                        let _ = trim_single_process(std::process::id());
                    }

                    self.dirty = false;
                    match self.scheduler.next_mode(animating, was_dirty, false) {
                        RenderMode::ActiveAnimation => {
                            event_loop.set_control_flow(ControlFlow::Poll);
                            r.window().request_redraw();
                        }
                        RenderMode::Idle => {
                            event_loop.set_control_flow(ControlFlow::Wait);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn spawn_telemetry_thread(
    live_mode: bool,
    proxy: EventLoopProxy<UserEvent>,
    slot_exes: Arc<Mutex<[String; AppId::COUNT]>>,
) {
    std::thread::Builder::new()
        .name("vibe-telemetry".into())
        .spawn(move || {
            let mut sampler = TelemetrySampler::new_with_slots(slot_exes);
            loop {
                std::thread::sleep(Duration::from_millis(1500));
                if live_mode && !RESTORE_STARTED.load(Ordering::SeqCst) {
                    enforce_windows_shell_hidden();
                }
                let snap = sampler.sample();
                if proxy.send_event(UserEvent::Telemetry(snap)).is_err() {
                    break;
                }
            }
        })
        .ok();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let safe_mode = args.iter().any(|a| a == "--safe" || a == "--demo");
    let windowed = args.iter().any(|a| a == "--windowed");
    #[cfg(windows)]
    let has_watchdog = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("vibe-watchdog.exe").is_file()))
        .unwrap_or(false);
    #[cfg(not(windows))]
    let has_watchdog = true;
    let want_live = !safe_mode && has_watchdog;

    let mut startup_notice: Option<String> = None;
    if !safe_mode && !has_watchdog {
        startup_notice = Some(
            "Safe Mode: vibe-watchdog.exe not found next to vibe-os.exe — extract the full zip for Live Mode"
                .into(),
        );
    } else if want_live && !is_elevated() {
        if relaunch_elevated() {
            return;
        }
        startup_notice = Some("Safe Mode: UAC elevation declined (Explorer kept running)".into());
    }

    let Some(_instance_guard) = acquire_single_instance_mutex() else {
        return;
    };

    let state_path = VibeConfig::restore_state_path();
    let local_cfg_path = state_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("config.toml");
    let default_cfg = VibeConfig::default_for_current_machine();

    #[cfg(windows)]
    let vhdx_cfg_path =
        PathBuf::from(format!(r"{}:\vibe-os\config.toml", default_cfg.drive_letter));
    #[cfg(not(windows))]
    let vhdx_cfg_path = local_cfg_path.clone();

    let cfg = if want_live && is_elevated() {
        match ensure_vibe_disk_mounted(&default_cfg) {
            Ok(_) => VibeConfig::load_or_create(&vhdx_cfg_path)
                .or_else(|_| VibeConfig::load_or_create(&local_cfg_path))
                .unwrap_or(default_cfg),
            Err(e) => {
                startup_notice = Some(format!("Диск V: не смонтирован: {}", e));
                VibeConfig::load_or_create(&local_cfg_path).unwrap_or(default_cfg)
            }
        }
    } else if vhdx_cfg_path.is_file() {
        VibeConfig::load_or_create(&vhdx_cfg_path)
            .or_else(|_| VibeConfig::load_or_create(&local_cfg_path))
            .unwrap_or(default_cfg)
    } else {
        VibeConfig::load_or_create(&local_cfg_path).unwrap_or(default_cfg)
    };

    let (live_mode, _watchdog) = if want_live && is_elevated() {
        #[cfg(windows)]
        {
            match spawn_watchdog(std::process::id(), &state_path) {
                Ok(wd) => {
                    if let Err(e) = enter_vibe_mode(&cfg, &state_path) {
                        startup_notice = Some(format!("Оптимизация Windows неполная: {}", e));
                    }
                    (true, Some(wd))
                }
                Err(e) => {
                    startup_notice = Some(format!(
                        "Безопасный режим: watchdog не запустился ({}), Explorer оставлен",
                        e
                    ));
                    (false, None)
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = enter_vibe_mode(&cfg, &state_path);
            let _ = spawn_watchdog;
            (true, None::<std::process::Child>)
        }
    } else {
        (false, None)
    };

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let hook_proxy = event_loop.create_proxy();
    let emergency_state_path = state_path.clone();
    spawn_global_hooks(live_mode, move |ev| {
        if ev == HotkeyEvent::EmergencyExit && live_mode {
            let p = emergency_state_path.clone();
            std::thread::spawn(move || {
                run_restore_once(true, &p);
                std::process::exit(0);
            });
            return;
        }
        let _ = hook_proxy.send_event(UserEvent::Hotkey(ev));
    });

    let slot_exes = Arc::new(Mutex::new(slot_exes_from_config(&cfg)));
    // Capture an immediate real telemetry snapshot BEFORE first frame so zero placeholder numbers ever render!
    let initial_snap = {
        let mut boot_sampler = TelemetrySampler::new_with_slots(slot_exes.clone());
        boot_sampler.sample()
    };

    let main_proxy = event_loop.create_proxy();
    spawn_telemetry_thread(live_mode, main_proxy.clone(), slot_exes.clone());

    let mut app = VibeOsApp::new(
        cfg,
        live_mode,
        windowed,
        state_path,
        main_proxy,
        slot_exes,
        initial_snap,
        startup_notice,
    );
    let _ = event_loop.run_app(&mut app);
}
