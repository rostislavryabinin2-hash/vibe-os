#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vibe_os::config::{AppId, VibeConfig};
use vibe_os::disk::vhdx::{ensure_vibe_disk_mounted, query_disk_stats};
use vibe_os::engine::renderer::VibeRenderer;
use vibe_os::engine::spring::{FrameScheduler, RenderMode};
use vibe_os::input::hooks::{HotkeyEvent, spawn_global_hooks};
use vibe_os::sys::installer::{
    DEV_TOOLS, InstallState, active_variant_for_spec, install_dev_tool_silently,
    install_variant_silently, is_dev_tool_installed, resolve_installed_exe, resolve_variant_exe,
    variants_for_slot,
};
use vibe_os::sys::optimizer::{
    acquire_single_instance_mutex, enter_vibe_mode, is_elevated, mark_clean_exit,
    restore_windows_from_state, spawn_watchdog, trim_single_process,
};
use vibe_os::sys::ram_diet::{RamDietTracker, apply_diet_actions};
use vibe_os::sys::telemetry::{
    SystemSnapshot, TelemetrySampler, set_master_volume, toggle_mute,
};
use vibe_os::ui::palette::{
    PaletteIntent, parse_palette_input, run_micro_terminal_command, search_vibe_files,
};
use vibe_os::ui::projects::{
    ProjectEntry, create_vibe_project, next_auto_project_name, scan_vibe_projects,
};
use vibe_os::ui::spine::{CleanOsState, CleanSpineShell, SettingsTab, SpineAction};
use vibe_os::wm::tiling::{LayoutPreset, Rect, apply_layout, launch_app};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL,
};
use windows::core::{PCWSTR, w};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

#[derive(Debug)]
enum UserEvent {
    Hotkey(HotkeyEvent),
    Telemetry(SystemSnapshot),
    PaletteResult(Vec<String>),
    InstallFinished(AppId, String, Result<String, String>),
    DevToolInstallFinished(usize, Result<String, String>),
}

fn primary_screen_rect() -> Rect {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN).max(1280);
        let h = GetSystemMetrics(SM_CYSCREEN).max(720);
        Rect { x: 0, y: 0, w, h }
    }
}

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

struct VibeOsApp {
    cfg: VibeConfig,
    live_mode: bool,
    windowed: bool,
    state_path: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
    renderer: Option<VibeRenderer>,
    shell: CleanSpineShell,
    state: CleanOsState,
    projects: Vec<ProjectEntry>,
    diet: RamDietTracker,
    scheduler: FrameScheduler,
    active_layout_apps: Vec<AppId>,
    pointer: [f32; 2],
    dirty: bool,
    trimmed_self_once: bool,
    modifiers: ModifiersState,
    started_at: Instant,
    last_frame: Instant,
    shell_visible: bool,
    restored: bool,
}

impl VibeOsApp {
    fn new(
        cfg: VibeConfig,
        live_mode: bool,
        windowed: bool,
        state_path: PathBuf,
        proxy: EventLoopProxy<UserEvent>,
        startup_notice: Option<String>,
    ) -> Self {
        let idle_secs = cfg.idle_diet_secs;
        let mut state = CleanOsState::initial(live_mode);
        state.notice = startup_notice;
        let mut app = Self {
            cfg,
            live_mode,
            windowed,
            state_path,
            proxy,
            renderer: None,
            shell: CleanSpineShell::new(),
            state,
            projects: Vec::new(),
            diet: RamDietTracker::new(idle_secs),
            scheduler: FrameScheduler,
            active_layout_apps: Vec::new(),
            pointer: [960.0, 540.0],
            dirty: true,
            trimmed_self_once: false,
            modifiers: ModifiersState::empty(),
            started_at: Instant::now(),
            last_frame: Instant::now(),
            shell_visible: true,
            restored: false,
        };
        app.refresh_disk_and_projects();
        app.refresh_installed_apps();
        app.refresh_dev_tools();
        app
    }

    fn refresh_disk_and_projects(&mut self) {
        if let Ok(stats) = query_disk_stats(self.cfg.drive_letter) {
            self.state.disk_mounted = true;
            self.state.disk_used_gb = stats.used_gb() as f32;
            self.state.disk_total_gb = stats.total_gb().max(1.0) as f32;
        }
        let proj_dir = self.cfg.projects_dir();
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

    fn select_and_maybe_install_variant(&mut self, slot: AppId, variant_idx: usize) {
        let variants = variants_for_slot(slot);
        let Some(chosen) = variants.get(variant_idx) else {
            return;
        };
        if let Some(spec) = self.cfg.app_mut(slot) {
            spec.variant_key = chosen.key.to_string();
            spec.label = chosen.title.to_string();
        }
        let idx = slot.index();
        self.state.apps[idx].apply_variant(chosen.key);
        let is_installed = resolve_variant_exe(chosen).is_some();

        if self.state.disk_mounted {
            let cfg_path =
                PathBuf::from(format!(r"{}:\vibe-os\config.toml", self.cfg.drive_letter));
            let _ = self.cfg.save(&cfg_path);
        }

        if is_installed {
            self.state.apps[idx].install_state = InstallState::Installed;
            self.state.notice = Some(format!(
                "В слот «{}» назначен {}",
                slot.role_title(),
                chosen.title
            ));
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
        self.state.notice = Some(format!(
            "Скачиваем и устанавливаем {} с официального источника...",
            title
        ));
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
        self.state.notice = Some(format!(
            "Скачиваем и устанавливаем {} с официального источника...",
            title
        ));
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

    fn show_shell_front(&mut self) {
        self.shell_visible = true;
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
        if let Some(r) = &self.renderer {
            r.window().set_minimized(true);
        }
    }

    fn restore_and_exit(&mut self, event_loop: &ActiveEventLoop) {
        if !self.restored {
            self.restored = true;
            if self.live_mode {
                let _ = restore_windows_from_state(&self.state_path);
                let _ = mark_clean_exit(&self.state_path);
            }
        }
        event_loop.exit();
    }

    fn focus_or_launch_app(&mut self, id: AppId) {
        self.state.selected_app = id;
        if self.state.apps[id.index()].install_state != InstallState::Installed {
            self.show_shell_front();
            self.start_app_install(id);
            return;
        }
        self.active_layout_apps = vec![id];
        let screen = primary_screen_rect();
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
        self.active_layout_apps = match preset {
            LayoutPreset::Split6535(a, b) | LayoutPreset::Split5050(a, b) => vec![a, b],
            LayoutPreset::Focus(a) => vec![a],
            _ => vec![],
        };
        let screen = primary_screen_rect();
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
                let cwd = self.cfg.projects_dir();
                let proxy = self.proxy.clone();
                self.state.palette_lines = vec![format!("> {}  (выполняется...)", cmd)];
                self.state.palette_query.clear();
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
                let root = self.cfg.projects_dir();
                let hits = search_vibe_files(&root, &q, 12);
                if hits.is_empty() {
                    self.state.palette_lines =
                        vec![format!("Ничего не найдено на V:\\ по запросу «{}»", q)];
                } else {
                    let mut lines = vec![format!("Найдено на V:\\projects ({}):", hits.len())];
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
                self.state.settings_open = !self.state.settings_open;
                if self.state.settings_open {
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
            SpineAction::SplitAgyChrome => {
                self.apply_split(LayoutPreset::Split6535(AppId::Antigravity, AppId::Chrome));
            }
            SpineAction::SplitAgyGemini => {
                self.apply_split(LayoutPreset::Split5050(AppId::Antigravity, AppId::Gemini));
            }
            SpineAction::OpenPalette => {
                self.state.settings_open = false;
                self.state.palette_open = !self.state.palette_open;
                self.dirty = true;
            }
            SpineAction::OpenProject(idx) => {
                if let Some(proj) = self.projects.get(idx).cloned() {
                    let path_str = proj.path.to_string_lossy().to_string();
                    self.active_layout_apps = vec![AppId::Antigravity];
                    match launch_app(&self.cfg, AppId::Antigravity, Some(&path_str)) {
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
                let root = self.cfg.projects_dir();
                let name = next_auto_project_name(&self.projects);
                match create_vibe_project(&root, &name) {
                    Ok(path) => {
                        self.refresh_disk_and_projects();
                        self.state.notice = Some(format!("Создан проект {}", path.display()));
                        self.dirty = true;
                    }
                    Err(e) => {
                        self.state.notice = Some(format!(
                            "Не удалось создать проект на {}:\\ ({})",
                            self.cfg.drive_letter, e
                        ));
                        self.dirty = true;
                    }
                }
            }
            SpineAction::ToggleMute => {
                if let Some(muted) = toggle_mute() {
                    self.state.muted = muted;
                    self.dirty = true;
                }
            }
            SpineAction::SleepPc => unsafe {
                let _ = SetSuspendState(0, 0, 0);
            },
            SpineAction::RebootPc => {
                if self.live_mode {
                    let _ = restore_windows_from_state(&self.state_path);
                    let _ = mark_clean_exit(&self.state_path);
                    self.restored = true;
                }
                let _ = Command::new("shutdown").args(["/r", "/t", "0"]).spawn();
                event_loop.exit();
            }
            SpineAction::ExitToWindows => {
                self.restore_and_exit(event_loop);
            }
        }
    }

    fn apply_telemetry(&mut self, snap: SystemSnapshot) {
        self.state.cpu_pct = snap.cpu_pct;
        self.state.total_ram_mb = snap.total_ram_mb;
        self.state.windows_bg_ram_mb = snap.windows_bg_ram_mb;
        self.state.vibe_os_ram_mb = snap.vibe_os_ram_mb;
        self.state.volume_pct = snap.volume_pct;
        self.state.muted = snap.muted;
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

        self.refresh_disk_and_projects();
        self.refresh_installed_apps();
        self.dirty = true;
    }
}

impl Drop for VibeOsApp {
    fn drop(&mut self) {
        if self.live_mode && !self.restored {
            let _ = restore_windows_from_state(&self.state_path);
            let _ = mark_clean_exit(&self.state_path);
        }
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
                self.apply_telemetry(snap);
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
                let found = self.cfg.app(id).and_then(resolve_installed_exe).is_some();
                match res {
                    Ok(msg) => {
                        self.state.apps[idx].install_state = InstallState::Installed;
                        self.state.notice = Some(format!("{} готов к работе ({})", title, msg));
                    }
                    Err(e) => {
                        if found {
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
            WindowEvent::CloseRequested => self.restore_and_exit(event_loop),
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
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if !self.state.palette_open
                    && !self.state.settings_open
                    && self.shell.hovered == Some(SpineAction::ToggleMute)
                {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 24.0,
                    };
                    let next = (self.state.volume_pct as i32 + if dy > 0.0 { 5 } else { -5 })
                        .clamp(0, 100) as u8;
                    if set_master_volume(next) {
                        self.state.volume_pct = next;
                        self.dirty = true;
                        if let Some(r) = &self.renderer {
                            r.window().request_redraw();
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
                    let pw = 740.0_f32.min(vp[0] - 80.0);
                    let ph = 400.0;
                    let px = (vp[0] - pw) * 0.5;
                    let py = vp[1] * 0.20;
                    let inside = self.pointer[0] >= px
                        && self.pointer[0] <= px + pw
                        && self.pointer[1] >= py
                        && self.pointer[1] <= py + ph;
                    if !inside {
                        self.state.palette_open = false;
                        self.dirty = true;
                        if let Some(r) = &self.renderer {
                            r.window().request_redraw();
                        }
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
                        Key::Character(ref s)
                            if !self.modifiers.alt_key() && !self.modifiers.control_key() =>
                        {
                            self.state.palette_query.push_str(s);
                            self.dirty = true;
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
                        let next = (self.state.selected_app.index() + AppId::COUNT - 1) % AppId::COUNT;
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
                    let scene = self.shell.build_scene(vp, self.pointer, &self.state);
                    r.render(&scene);

                    if !self.trimmed_self_once {
                        self.trimmed_self_once = true;
                        let _ = trim_single_process(std::process::id());
                    }

                    self.dirty = false;
                    match self.scheduler.next_mode(animating, false, false) {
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

fn spawn_telemetry_thread(proxy: EventLoopProxy<UserEvent>) {
    std::thread::Builder::new()
        .name("vibe-telemetry".into())
        .spawn(move || {
            let mut sampler = TelemetrySampler::new();
            loop {
                let snap = sampler.sample();
                if proxy.send_event(UserEvent::Telemetry(snap)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1500));
            }
        })
        .ok();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let safe_mode = args.iter().any(|a| a == "--safe" || a == "--demo");
    let windowed = args.iter().any(|a| a == "--windowed");
    let want_live = !safe_mode;

    if want_live && !is_elevated() && relaunch_elevated() {
        return;
    }

    let Some(_instance_guard) = acquire_single_instance_mutex() else {
        return;
    };

    let state_path = VibeConfig::restore_state_path();
    let default_cfg = VibeConfig::default_for_current_machine();
    let mut startup_notice: Option<String> = None;

    let cfg = if want_live && is_elevated() {
        match ensure_vibe_disk_mounted(&default_cfg) {
            Ok(_) => {
                let cfg_path =
                    PathBuf::from(format!(r"{}:\vibe-os\config.toml", default_cfg.drive_letter));
                VibeConfig::load_or_create(&cfg_path).unwrap_or(default_cfg)
            }
            Err(e) => {
                startup_notice = Some(format!("Диск V: не смонтирован: {}", e));
                default_cfg
            }
        }
    } else {
        default_cfg
    };

    let (live_mode, _watchdog) = if want_live && is_elevated() {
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
    } else {
        (false, None)
    };

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let hook_proxy = event_loop.create_proxy();
    let emergency_state_path = state_path.clone();
    spawn_global_hooks(move |ev| {
        if ev == HotkeyEvent::EmergencyExit && live_mode {
            let p = emergency_state_path.clone();
            std::thread::spawn(move || {
                let _ = restore_windows_from_state(&p);
                let _ = mark_clean_exit(&p);
                std::process::exit(0);
            });
        }
        let _ = hook_proxy.send_event(UserEvent::Hotkey(ev));
    });

    let main_proxy = event_loop.create_proxy();
    spawn_telemetry_thread(main_proxy.clone());

    let mut app = VibeOsApp::new(
        cfg,
        live_mode,
        windowed,
        state_path,
        main_proxy,
        startup_notice,
    );
    let _ = event_loop.run_app(&mut app);
}
