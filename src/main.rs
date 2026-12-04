#![windows_subsystem = "windows"]

use std::sync::Arc;
use std::time::Instant;
use vibe_os::config::AppId;
use vibe_os::engine::renderer::VibeRenderer;
use vibe_os::engine::spring::{FrameScheduler, RenderMode};
use vibe_os::ui::prototypes::{ConceptKind, OsViewState, PrototypeShell, UiAction};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

struct VibeApp {
    renderer: Option<VibeRenderer>,
    shell: PrototypeShell,
    state: OsViewState,
    scheduler: FrameScheduler,
    pointer: [f32; 2],
    pointer_moved: bool,
    dirty: bool,
    modifiers: ModifiersState,
    last_frame: Instant,
    borderless_fullscreen: bool,
}

impl VibeApp {
    fn new(borderless_fullscreen: bool) -> Self {
        Self {
            renderer: None,
            shell: PrototypeShell::new(),
            state: OsViewState::demo_default(),
            scheduler: FrameScheduler,
            pointer: [960.0, 540.0],
            pointer_moved: false,
            dirty: true,
            modifiers: ModifiersState::empty(),
            last_frame: Instant::now(),
            borderless_fullscreen,
        }
    }

    fn handle_action(&mut self, action: UiAction, event_loop: &ActiveEventLoop) {
        match action {
            UiAction::SwitchConcept(kind) => {
                self.state.active_concept = kind;
                self.state.status_toast = Some(format!(
                    "ACTIVE CONCEPT: {}  |  F1: Orbit · F2: Monolith · F3: Spine · ESC: Exit",
                    kind.name()
                ));
                self.dirty = true;
            }
            UiAction::LaunchApp(id) => {
                self.state.selected_app = id;
                let idx = id.index();
                self.state.apps[idx].running = true;
                if self.state.apps[idx].ram_mb == 0 {
                    self.state.apps[idx].ram_mb = 310;
                }
                self.state.apps[idx].throttled_eco = false;
                self.state.status_toast = Some(format!(
                    "[DEMO] Focused {} (in live OS this snaps Win32 HWND)",
                    self.state.apps[idx].label
                ));
                self.dirty = true;
            }
            UiAction::PresetSplitAgyChrome => {
                self.state.status_toast =
                    Some("[DEMO] Preset: ANTIGRAVITY 65% + CHROME (V:\\ profile) 35%".into());
                self.dirty = true;
            }
            UiAction::PresetSplitAgyGemini => {
                self.state.status_toast =
                    Some("[DEMO] Preset: ANTIGRAVITY 50% + GEMINI DESKTOP 50%".into());
                self.dirty = true;
            }
            UiAction::OpenProject(idx) => {
                if let Some(name) = self.state.projects.get(idx) {
                    self.state.status_toast = Some(format!(
                        "[DEMO] Opening V:\\projects\\{} in Antigravity...",
                        name
                    ));
                    self.dirty = true;
                }
            }
            UiAction::CreateProject => {
                let n = self.state.projects.len() + 1;
                let name = format!("vibe-app-0{}", n);
                self.state.projects.push(name.clone());
                self.state.status_toast =
                    Some(format!("[DEMO] Created V:\\projects\\{}", name));
                self.dirty = true;
            }
            UiAction::OpenPalette => {
                self.state.palette_open = !self.state.palette_open;
                self.dirty = true;
            }
            UiAction::ToggleMute => {
                self.state.muted = !self.state.muted;
                self.dirty = true;
            }
            UiAction::ExitToWindows => {
                event_loop.exit();
            }
        }
    }
}

impl ApplicationHandler for VibeApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("VibeOS — Interactive Concept Preview (F1 / F2 / F3)")
            .with_decorations(!self.borderless_fullscreen)
            .with_inner_size(LogicalSize::new(1600.0, 920.0));
        if self.borderless_fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let renderer = VibeRenderer::new(window.clone(), event_loop);
        self.renderer = Some(renderer);
        self.last_frame = Instant::now();
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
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
                self.pointer_moved = true;
                if let Some(r) = &self.renderer {
                    r.window().request_redraw();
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
                            let cmd = self.state.palette_query.trim().to_string();
                            if !cmd.is_empty() {
                                self.state
                                    .palette_output
                                    .insert(0, format!("$ {}  -> [demo preview]", cmd));
                                self.state.palette_query.clear();
                            }
                            self.dirty = true;
                        }
                        Key::Character(ref s) if !self.modifiers.alt_key() && !self.modifiers.control_key() => {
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

                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => event_loop.exit(),
                    PhysicalKey::Code(KeyCode::F1) => {
                        self.handle_action(UiAction::SwitchConcept(ConceptKind::OrbitCockpit), event_loop);
                    }
                    PhysicalKey::Code(KeyCode::F2) => {
                        self.handle_action(UiAction::SwitchConcept(ConceptKind::MonolithDeck), event_loop);
                    }
                    PhysicalKey::Code(KeyCode::F3) => {
                        self.handle_action(UiAction::SwitchConcept(ConceptKind::KineticSpine), event_loop);
                    }
                    PhysicalKey::Code(KeyCode::Space) if self.modifiers.alt_key() => {
                        self.handle_action(UiAction::OpenPalette, event_loop);
                    }
                    PhysicalKey::Code(KeyCode::Digit1) if self.modifiers.alt_key() => {
                        self.handle_action(UiAction::LaunchApp(AppId::Antigravity), event_loop);
                    }
                    PhysicalKey::Code(KeyCode::Digit2) if self.modifiers.alt_key() => {
                        self.handle_action(UiAction::LaunchApp(AppId::Gemini), event_loop);
                    }
                    PhysicalKey::Code(KeyCode::Digit3) if self.modifiers.alt_key() => {
                        self.handle_action(UiAction::LaunchApp(AppId::Chrome), event_loop);
                    }
                    PhysicalKey::Code(KeyCode::Digit4) if self.modifiers.alt_key() => {
                        self.handle_action(UiAction::LaunchApp(AppId::Happ), event_loop);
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

                    let mode = self
                        .scheduler
                        .next_mode(animating, self.pointer_moved, self.dirty);
                    self.pointer_moved = false;
                    self.dirty = false;

                    match mode {
                        RenderMode::ActiveAnimation => {
                            event_loop.set_control_flow(ControlFlow::Poll);
                            r.window().request_redraw();
                        }
                        RenderMode::Idle => {
                            // 0% CPU and 0% GPU while resting!
                            event_loop.set_control_flow(ControlFlow::Wait);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let windowed = args.iter().any(|a| a == "--windowed");
    let event_loop = EventLoop::new().expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = VibeApp::new(!windowed);
    let _ = event_loop.run_app(&mut app);
}
