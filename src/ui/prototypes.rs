use crate::config::AppId;
use crate::engine::renderer::{QuadInstance, SceneFrame, TextItem};
use crate::engine::spring::Spring;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConceptKind {
    OrbitCockpit,
    MonolithDeck,
    KineticSpine,
}

impl ConceptKind {
    pub fn style_id(self) -> u32 {
        match self {
            ConceptKind::OrbitCockpit => 0,
            ConceptKind::MonolithDeck => 1,
            ConceptKind::KineticSpine => 2,
        }
    }

    pub fn accent_rgb(self) -> [f32; 3] {
        match self {
            ConceptKind::OrbitCockpit => [0.32, 0.72, 1.0],
            ConceptKind::MonolithDeck => [1.0, 0.35, 0.12],
            ConceptKind::KineticSpine => [0.48, 0.90, 0.76],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ConceptKind::OrbitCockpit => "F1 · ORBIT COCKPIT",
            ConceptKind::MonolithDeck => "F2 · MONOLITH DECK",
            ConceptKind::KineticSpine => "F3 · KINETIC SPINE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hitbox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Hitbox {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn intersects(&self, other: &Hitbox) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    LaunchApp(AppId),
    PresetSplitAgyChrome,
    PresetSplitAgyGemini,
    SwitchConcept(ConceptKind),
    OpenProject(usize),
    CreateProject,
    OpenPalette,
    ToggleMute,
    ExitToWindows,
}

#[derive(Debug, Clone)]
pub struct AppViewInfo {
    pub id: AppId,
    pub label: String,
    pub subtitle: String,
    pub running: bool,
    pub throttled_eco: bool,
    pub ram_mb: u64,
}

#[derive(Debug, Clone)]
pub struct OsViewState {
    pub demo_mode: bool,
    pub active_concept: ConceptKind,
    pub apps: [AppViewInfo; 4],
    pub selected_app: AppId,
    pub cpu_pct: f32,
    pub total_ram_mb: u64,
    pub windows_bg_ram_mb: u64,
    pub vibe_os_ram_mb: u64,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub volume_pct: u8,
    pub muted: bool,
    pub net_online: bool,
    pub happ_connected: bool,
    pub lang: String,
    pub time_str: String,
    pub projects: Vec<String>,
    pub status_toast: Option<String>,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_output: Vec<String>,
}

impl OsViewState {
    pub fn demo_default() -> Self {
        Self {
            demo_mode: true,
            active_concept: ConceptKind::OrbitCockpit,
            apps: [
                AppViewInfo {
                    id: AppId::Antigravity,
                    label: "ANTIGRAVITY".into(),
                    subtitle: "AI IDE // PRIORITY".into(),
                    running: true,
                    throttled_eco: false,
                    ram_mb: 740,
                },
                AppViewInfo {
                    id: AppId::Gemini,
                    label: "GEMINI".into(),
                    subtitle: "DESKTOP AGENT".into(),
                    running: true,
                    throttled_eco: true,
                    ram_mb: 290,
                },
                AppViewInfo {
                    id: AppId::Chrome,
                    label: "CHROME".into(),
                    subtitle: "ISOLATED V:\\ PROFILE".into(),
                    running: false,
                    throttled_eco: false,
                    ram_mb: 0,
                },
                AppViewInfo {
                    id: AppId::Happ,
                    label: "HAPP".into(),
                    subtitle: "PROXY TUNNEL // ACTIVE".into(),
                    running: true,
                    throttled_eco: false,
                    ram_mb: 44,
                },
            ],
            selected_app: AppId::Antigravity,
            cpu_pct: 6.4,
            total_ram_mb: 7915,
            windows_bg_ram_mb: 1180,
            vibe_os_ram_mb: 24,
            disk_used_gb: 4.2,
            disk_total_gb: 50.0,
            volume_pct: 64,
            muted: false,
            net_online: true,
            happ_connected: true,
            lang: "RU".into(),
            time_str: "20:54".into(),
            projects: vec![
                "vibe-os".into(),
                "landing-rust".into(),
                "ai-agent-sandbox".into(),
                "shader-lab".into(),
            ],
            status_toast: Some(
                "DEMO PREVIEW — F1: Orbit | F2: Monolith | F3: Spine | Alt+Space: Palette | ESC: Exit"
                    .into(),
            ),
            palette_open: false,
            palette_query: String::new(),
            palette_output: vec![
                "V:\\projects> ready (type command or project name)".into(),
            ],
        }
    }

    pub fn apps_total_ram_mb(&self) -> u64 {
        self.apps.iter().map(|a| a.ram_mb).sum()
    }
}

pub struct PrototypeShell {
    pub hovered_action: Option<UiAction>,
    app_hover: [Spring; 4],
    palette_spring: Spring,
    concept_flash: Spring,
    last_concept: ConceptKind,
}

impl Default for PrototypeShell {
    fn default() -> Self {
        Self::new()
    }
}

impl PrototypeShell {
    pub fn new() -> Self {
        Self {
            hovered_action: None,
            app_hover: [
                Spring::new(0.0, 320.0, 26.0),
                Spring::new(0.0, 320.0, 26.0),
                Spring::new(0.0, 320.0, 26.0),
                Spring::new(0.0, 320.0, 26.0),
            ],
            palette_spring: Spring::new(0.0, 360.0, 30.0),
            concept_flash: Spring::new(1.0, 220.0, 24.0),
            last_concept: ConceptKind::OrbitCockpit,
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        pointer: [f32; 2],
        viewport: [f32; 2],
        state: &OsViewState,
    ) -> bool {
        if state.active_concept != self.last_concept {
            self.last_concept = state.active_concept;
            self.concept_flash.value = 0.0;
            self.concept_flash.target = 1.0;
        }

        let boxes = self.hitboxes(viewport, state);
        self.hovered_action = boxes
            .iter()
            .rev()
            .find(|(hb, _)| hb.contains(pointer[0], pointer[1]))
            .map(|(_, act)| *act);

        let mut any_active = false;
        for (idx, spring) in self.app_hover.iter_mut().enumerate() {
            let id = AppId::ALL[idx];
            let target = match self.hovered_action {
                Some(UiAction::LaunchApp(h)) if h == id => 1.0,
                _ if state.selected_app == id && state.active_concept == ConceptKind::KineticSpine => {
                    0.55
                }
                _ => 0.0,
            };
            spring.set_target(target);
            if spring.step(dt) {
                any_active = true;
            }
        }

        self.palette_spring
            .set_target(if state.palette_open { 1.0 } else { 0.0 });
        if self.palette_spring.step(dt) {
            any_active = true;
        }

        if self.concept_flash.step(dt) {
            any_active = true;
        }

        any_active
    }

    pub fn action_at(&self, pointer: [f32; 2], viewport: [f32; 2], state: &OsViewState) -> Option<UiAction> {
        self.hitboxes(viewport, state)
            .into_iter()
            .rev()
            .find(|(hb, _)| hb.contains(pointer[0], pointer[1]))
            .map(|(_, a)| a)
    }

    fn top_switcher_hitboxes(vp: [f32; 2]) -> Vec<(Hitbox, UiAction)> {
        let mut out = Vec::new();
        let tab_w = 178.0;
        let tab_h = 30.0;
        let gap = 8.0;
        let start_x = 28.0;
        let y = 16.0;
        for (i, kind) in [
            ConceptKind::OrbitCockpit,
            ConceptKind::MonolithDeck,
            ConceptKind::KineticSpine,
        ]
        .iter()
        .enumerate()
        {
            out.push((
                Hitbox::new(start_x + i as f32 * (tab_w + gap), y, tab_w, tab_h),
                UiAction::SwitchConcept(*kind),
            ));
        }

        // Volume toggle & Exit button on top right
        out.push((
            Hitbox::new(vp[0] - 252.0, y, 108.0, tab_h),
            UiAction::ToggleMute,
        ));
        out.push((
            Hitbox::new(vp[0] - 132.0, y, 104.0, tab_h),
            UiAction::ExitToWindows,
        ));
        out
    }

    fn orbit_app_boxes(&self, vp: [f32; 2]) -> [Hitbox; 4] {
        let cx = vp[0] * 0.38;
        let cy = vp[1] * 0.54;
        let rx = (vp[0] * 0.19).clamp(240.0, 345.0);
        let ry = (vp[1] * 0.24).clamp(190.0, 260.0);
        let card_w = 250.0;
        let card_h = 104.0;

        let angles_deg = [-142.0_f32, -38.0, 38.0, 142.0];
        let mut boxes = [Hitbox::new(0.0, 0.0, 0.0, 0.0); 4];
        for i in 0..4 {
            let rad = angles_deg[i].to_radians();
            let lift = self.app_hover[i].value * 10.0;
            let px = cx + (rx + lift) * rad.cos() - card_w * 0.5;
            let py = cy + (ry + lift) * rad.sin() - card_h * 0.5;
            boxes[i] = Hitbox::new(
                px.clamp(24.0, vp[0] - card_w - 24.0),
                py.clamp(76.0, vp[1] - card_h - 48.0),
                card_w,
                card_h,
            );
        }
        boxes
    }

    fn monolith_app_boxes(&self, vp: [f32; 2]) -> [Hitbox; 4] {
        let left_x = 36.0;
        let total_w = (vp[0] * 0.60).clamp(620.0, 1140.0);
        let gap = 16.0;
        let cell_w = (total_w - gap) * 0.5;
        let cell_h = 168.0;
        let start_y = (vp[1] - 42.0 - cell_h * 2.0 - gap).max(360.0);

        let mut boxes = [Hitbox::new(0.0, 0.0, 0.0, 0.0); 4];
        for i in 0..4 {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let lift = self.app_hover[i].value * 6.0;
            boxes[i] = Hitbox::new(
                left_x + col * (cell_w + gap),
                start_y + row * (cell_h + gap) - lift,
                cell_w,
                cell_h,
            );
        }
        boxes
    }

    fn spine_app_boxes(&self, vp: [f32; 2]) -> [Hitbox; 4] {
        let base_x = 32.0;
        let base_w = 276.0;
        let card_h = 132.0;
        let gap = 16.0;
        let total_h = card_h * 4.0 + gap * 3.0;
        let start_y = ((vp[1] - total_h) * 0.5 + 18.0).max(90.0);

        let mut boxes = [Hitbox::new(0.0, 0.0, 0.0, 0.0); 4];
        for i in 0..4 {
            let slide = self.app_hover[i].value * 24.0;
            boxes[i] = Hitbox::new(
                base_x + slide,
                start_y + i as f32 * (card_h + gap),
                base_w,
                card_h,
            );
        }
        boxes
    }

    pub fn hitboxes(&self, viewport: [f32; 2], state: &OsViewState) -> Vec<(Hitbox, UiAction)> {
        let mut list = Self::top_switcher_hitboxes(viewport);

        let app_boxes = match state.active_concept {
            ConceptKind::OrbitCockpit => self.orbit_app_boxes(viewport),
            ConceptKind::MonolithDeck => self.monolith_app_boxes(viewport),
            ConceptKind::KineticSpine => self.spine_app_boxes(viewport),
        };

        for (i, hb) in app_boxes.iter().enumerate() {
            list.push((*hb, UiAction::LaunchApp(AppId::ALL[i])));
        }

        // Right/workspace controls per concept
        match state.active_concept {
            ConceptKind::OrbitCockpit => {
                let panel_w = 430.0_f32.min(viewport[0] * 0.28);
                let px = viewport[0] - panel_w - 32.0;
                list.push((Hitbox::new(px + 20.0, 148.0, panel_w - 40.0, 46.0), UiAction::PresetSplitAgyChrome));
                list.push((Hitbox::new(px + 20.0, 204.0, panel_w - 40.0, 46.0), UiAction::PresetSplitAgyGemini));
                list.push((Hitbox::new(px + 20.0, 260.0, panel_w - 40.0, 46.0), UiAction::OpenPalette));

                for idx in 0..state.projects.len().min(5) {
                    list.push((
                        Hitbox::new(px + 20.0, 390.0 + idx as f32 * 52.0, panel_w - 40.0, 44.0),
                        UiAction::OpenProject(idx),
                    ));
                }
                list.push((
                    Hitbox::new(px + 20.0, 662.0, panel_w - 40.0, 44.0),
                    UiAction::CreateProject,
                ));
            }
            ConceptKind::MonolithDeck => {
                let left_w = (viewport[0] * 0.60).clamp(620.0, 1140.0);
                let btn_w = (left_w - 32.0) / 3.0;
                list.push((Hitbox::new(36.0, 268.0, btn_w, 52.0), UiAction::PresetSplitAgyChrome));
                list.push((
                    Hitbox::new(36.0 + btn_w + 16.0, 268.0, btn_w, 52.0),
                    UiAction::PresetSplitAgyGemini,
                ));
                list.push((
                    Hitbox::new(36.0 + (btn_w + 16.0) * 2.0, 268.0, btn_w, 52.0),
                    UiAction::OpenPalette,
                ));

                let rx = 36.0 + left_w + 24.0;
                let rw = (viewport[0] - rx - 36.0).max(260.0);
                for idx in 0..state.projects.len().min(6) {
                    list.push((
                        Hitbox::new(rx + 20.0, 184.0 + idx as f32 * 54.0, rw - 40.0, 46.0),
                        UiAction::OpenProject(idx),
                    ));
                }
                list.push((
                    Hitbox::new(rx + 20.0, 530.0, rw - 40.0, 48.0),
                    UiAction::CreateProject,
                ));
            }
            ConceptKind::KineticSpine => {
                let room_x = 388.0;
                let room_w = (viewport[0] - room_x - 44.0).max(480.0);
                list.push((Hitbox::new(room_x, 340.0, 236.0, 52.0), UiAction::PresetSplitAgyChrome));
                list.push((Hitbox::new(room_x + 252.0, 340.0, 236.0, 52.0), UiAction::PresetSplitAgyGemini));
                list.push((Hitbox::new(room_x + 504.0, 340.0, 236.0, 52.0), UiAction::OpenPalette));

                let card_w = ((room_w - 36.0) / 4.0).clamp(160.0, 320.0);
                for idx in 0..state.projects.len().min(4) {
                    list.push((
                        Hitbox::new(room_x + idx as f32 * (card_w + 12.0), 492.0, card_w, 120.0),
                        UiAction::OpenProject(idx),
                    ));
                }
                list.push((Hitbox::new(room_x, 636.0, 240.0, 44.0), UiAction::CreateProject));
            }
        }

        list
    }

    pub fn build_scene(
        &self,
        viewport: [f32; 2],
        pointer: [f32; 2],
        state: &OsViewState,
    ) -> SceneFrame {
        let mut quads = Vec::with_capacity(96);
        let mut texts = Vec::with_capacity(96);

        let accent = state.active_concept.accent_rgb();
        let accent_rgba = [accent[0], accent[1], accent[2], 1.0];

        // --- TOP HUD BAR ---
        self.build_top_hud(viewport, state, accent_rgba, &mut quads, &mut texts);

        // --- ACTIVE CONCEPT BODY ---
        match state.active_concept {
            ConceptKind::OrbitCockpit => {
                self.build_orbit(viewport, state, accent_rgba, &mut quads, &mut texts);
            }
            ConceptKind::MonolithDeck => {
                self.build_monolith(viewport, state, accent_rgba, &mut quads, &mut texts);
            }
            ConceptKind::KineticSpine => {
                self.build_spine(viewport, state, accent_rgba, &mut quads, &mut texts);
            }
        }

        // --- STATUS TOAST AT BOTTOM ---
        if let Some(toast) = &state.status_toast {
            let tw = (viewport[0] * 0.56).clamp(520.0, 960.0);
            let tx = (viewport[0] - tw) * 0.5;
            let ty = viewport[1] - 40.0;
            quads.push(QuadInstance::rounded_box(
                [tx, ty, tw, 28.0],
                [0.06, 0.07, 0.09, 0.88],
                [accent[0], accent[1], accent[2], 0.35],
                8.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(toast.clone(), tx + 16.0, ty + 6.0, 12.5, [215, 224, 236, 235])
                    .mono()
                    .bounds(tw - 32.0, 24.0),
            );
        }

        // --- COMMAND PALETTE OVERLAY (Alt+Space) ---
        if self.palette_spring.value > 0.02 {
            self.build_palette(viewport, state, accent_rgba, &mut quads, &mut texts);
        }

        SceneFrame {
            backdrop_style: state.active_concept.style_id(),
            accent_rgb: accent,
            pointer_norm: [
                (pointer[0] / viewport[0].max(1.0)).clamp(0.0, 1.0),
                (pointer[1] / viewport[1].max(1.0)).clamp(0.0, 1.0),
            ],
            pulse_phase: self.concept_flash.value,
            quads,
            texts,
        }
    }

    fn build_top_hud(
        &self,
        vp: [f32; 2],
        state: &OsViewState,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let is_mono = state.active_concept == ConceptKind::MonolithDeck;
        let bar_bg = if is_mono {
            [0.095, 0.10, 0.11, 0.96]
        } else {
            [0.045, 0.055, 0.072, 0.84]
        };
        let radius = if is_mono { 4.0 } else { 10.0 };

        // Full-width subtle top strip
        quads.push(QuadInstance::rounded_box(
            [12.0, 10.0, vp[0] - 24.0, 42.0],
            bar_bg,
            [1.0, 1.0, 1.0, 0.09],
            radius,
            1.0,
            0.0,
        ));

        // Concept switcher pills (F1 / F2 / F3)
        let tab_w = 178.0;
        let gap = 8.0;
        for (i, kind) in [
            ConceptKind::OrbitCockpit,
            ConceptKind::MonolithDeck,
            ConceptKind::KineticSpine,
        ]
        .iter()
        .enumerate()
        {
            let x = 28.0 + i as f32 * (tab_w + gap);
            let active = state.active_concept == *kind;
            let hovered = self.hovered_action == Some(UiAction::SwitchConcept(*kind));
            quads.push(QuadInstance::rounded_box(
                [x, 16.0, tab_w, 30.0],
                if active {
                    [accent[0], accent[1], accent[2], 0.22]
                } else if hovered {
                    [1.0, 1.0, 1.0, 0.08]
                } else {
                    [1.0, 1.0, 1.0, 0.025]
                },
                if active {
                    [accent[0], accent[1], accent[2], 0.85]
                } else {
                    [1.0, 1.0, 1.0, 0.10]
                },
                if is_mono { 3.0 } else { 8.0 },
                1.0,
                if active && !is_mono { 8.0 } else { 0.0 },
            ));
            texts.push(
                TextItem::new(
                    kind.name(),
                    x + 12.0,
                    23.0,
                    12.5,
                    if active {
                        [245, 248, 255, 255]
                    } else {
                        [150, 162, 178, 220]
                    },
                )
                .mono()
                .bold()
                .bounds(tab_w - 16.0, 22.0),
            );
        }

        // Center live RAM split telemetry
        let ram_text = format!(
            "WIN {}M · 4 APPS {}M · VIBE {}M  |  CPU {:.0}%  |  V:\\ {:.1}/50G  |  {}  |  {}",
            state.windows_bg_ram_mb,
            state.apps_total_ram_mb(),
            state.vibe_os_ram_mb,
            state.cpu_pct,
            state.disk_used_gb,
            if state.happ_connected { "HAPP ON" } else { "HAPP OFF" },
            state.lang
        );
        texts.push(
            TextItem::new(ram_text, 610.0, 23.0, 12.5, [196, 208, 224, 235])
                .mono()
                .bounds((vp[0] - 890.0).max(260.0), 22.0),
        );

        // Volume button
        let vol_label = if state.muted {
            "VOL MUTE".to_string()
        } else {
            format!("VOL {}%", state.volume_pct)
        };
        let vol_x = vp[0] - 252.0;
        quads.push(QuadInstance::rounded_box(
            [vol_x, 16.0, 108.0, 30.0],
            [1.0, 1.0, 1.0, 0.04],
            [1.0, 1.0, 1.0, 0.12],
            if is_mono { 3.0 } else { 8.0 },
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new(vol_label, vol_x + 14.0, 23.0, 12.5, [220, 228, 240, 240])
                .mono()
                .bounds(90.0, 22.0),
        );

        // Exit to Windows button
        let exit_x = vp[0] - 132.0;
        let exit_hover = self.hovered_action == Some(UiAction::ExitToWindows);
        quads.push(QuadInstance::rounded_box(
            [exit_x, 16.0, 104.0, 30.0],
            if exit_hover {
                [0.88, 0.24, 0.24, 0.35]
            } else {
                [0.88, 0.24, 0.24, 0.14]
            },
            [0.95, 0.35, 0.35, 0.65],
            if is_mono { 3.0 } else { 8.0 },
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new("EXIT WIN", exit_x + 18.0, 23.0, 12.5, [255, 212, 212, 255])
                .mono()
                .bold()
                .bounds(84.0, 22.0),
        );
    }

    fn build_orbit(
        &self,
        vp: [f32; 2],
        state: &OsViewState,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let cx = vp[0] * 0.38;
        let cy = vp[1] * 0.54;

        // Central telemetry core with dual GPU SDF progress rings
        let core_r = 148.0;
        quads.push(QuadInstance::rounded_box(
            [cx - core_r, cy - core_r, core_r * 2.0, core_r * 2.0],
            [0.04, 0.05, 0.075, 0.88],
            [accent[0], accent[1], accent[2], 0.38],
            core_r,
            1.2,
            18.0,
        ));

        let used_ram = state.windows_bg_ram_mb + state.apps_total_ram_mb() + state.vibe_os_ram_mb;
        let ram_frac = (used_ram as f32 / state.total_ram_mb.max(1) as f32).clamp(0.05, 1.0);
        let disk_frac = (state.disk_used_gb / state.disk_total_gb.max(1.0)).clamp(0.03, 1.0);

        // Outer ring: RAM usage
        quads.push(QuadInstance::ring_arc(
            [cx - 134.0, cy - 134.0, 268.0, 268.0],
            [accent[0], accent[1], accent[2], 0.92],
            [1.0, 1.0, 1.0, 0.08],
            ram_frac,
            6.0,
        ));
        // Inner ring: V:\ 50 GB usage
        quads.push(QuadInstance::ring_arc(
            [cx - 116.0, cy - 116.0, 232.0, 232.0],
            [0.18, 0.90, 0.62, 0.92],
            [1.0, 1.0, 1.0, 0.06],
            disk_frac,
            4.5,
        ));

        texts.push(
            TextItem::new("VIBE // ORBIT OS", cx - 68.0, cy - 66.0, 13.0, [140, 198, 255, 220])
                .mono()
                .bold()
                .bounds(150.0, 22.0),
        );
        texts.push(
            TextItem::new(state.time_str.clone(), cx - 64.0, cy - 36.0, 48.0, [244, 248, 255, 255])
                .bold()
                .bounds(160.0, 62.0),
        );
        texts.push(
            TextItem::new(
                format!("RAM {:.0}% · {:.1} GB", ram_frac * 100.0, used_ram as f32 / 1024.0),
                cx - 72.0,
                cy + 30.0,
                13.0,
                [190, 210, 232, 235],
            )
            .mono()
            .bounds(160.0, 24.0),
        );
        texts.push(
            TextItem::new(
                if state.happ_connected {
                    "HAPP TUNNEL: LIVE"
                } else {
                    "HAPP TUNNEL: IDLE"
                },
                cx - 66.0,
                cy + 54.0,
                12.0,
                [66, 232, 166, 240],
            )
            .mono()
            .bounds(150.0, 20.0),
        );

        // 4 Orbital App Capsules
        let app_boxes = self.orbit_app_boxes(vp);
        for (i, hb) in app_boxes.iter().enumerate() {
            let app = &state.apps[i];
            let h = self.app_hover[i].value;
            let fill = [
                0.055 + h * 0.04,
                0.070 + h * 0.05,
                0.100 + h * 0.06,
                0.90,
            ];
            let border = if h > 0.1 {
                [accent[0], accent[1], accent[2], 0.90]
            } else if app.running {
                [0.24, 0.85, 0.62, 0.50]
            } else {
                [1.0, 1.0, 1.0, 0.14]
            };

            quads.push(QuadInstance::rounded_box(
                [hb.x, hb.y, hb.w, hb.h],
                fill,
                border,
                20.0,
                1.2 + h * 0.6,
                6.0 + h * 18.0,
            ));

            // Status LED dot
            let dot_col = if app.throttled_eco {
                [1.0, 0.72, 0.30, 1.0]
            } else if app.running {
                [0.20, 0.92, 0.64, 1.0]
            } else {
                [0.45, 0.50, 0.58, 0.65]
            };
            quads.push(QuadInstance::rounded_box(
                [hb.x + 18.0, hb.y + 22.0, 10.0, 10.0],
                dot_col,
                dot_col,
                5.0,
                0.0,
                6.0,
            ));

            texts.push(
                TextItem::new(
                    format!("0{}  {}", i + 1, app.label),
                    hb.x + 38.0,
                    hb.y + 16.0,
                    18.0,
                    [242, 247, 255, 255],
                )
                .bold()
                .bounds(hb.w - 50.0, 26.0),
            );
            texts.push(
                TextItem::new(app.subtitle.clone(), hb.x + 38.0, hb.y + 44.0, 12.0, [145, 165, 190, 220])
                    .mono()
                    .bounds(hb.w - 50.0, 20.0),
            );
            let meta = if app.running {
                if app.throttled_eco {
                    format!("{} MB · ECO DIET · ALT+{}", app.ram_mb, i + 1)
                } else {
                    format!("{} MB · ACTIVE · ALT+{}", app.ram_mb, i + 1)
                }
            } else {
                format!("STANDBY · CLICK OR ALT+{}", i + 1)
            };
            texts.push(
                TextItem::new(meta, hb.x + 38.0, hb.y + 70.0, 11.5, [118, 196, 255, 220])
                    .mono()
                    .bounds(hb.w - 50.0, 20.0),
            );
        }

        // Right floating Vibe Panel (Split presets + V:\ projects)
        let panel_w = 430.0_f32.min(vp[0] * 0.28);
        let px = vp[0] - panel_w - 32.0;
        quads.push(QuadInstance::rounded_box(
            [px, 92.0, panel_w, 640.0],
            [0.045, 0.056, 0.078, 0.86],
            [1.0, 1.0, 1.0, 0.11],
            22.0,
            1.0,
            0.0,
        ));

        texts.push(
            TextItem::new("TILING SCENES", px + 22.0, 114.0, 13.0, [130, 185, 240, 235])
                .mono()
                .bold()
                .bounds(panel_w - 40.0, 22.0),
        );

        let presets = [
            (148.0, "SPLIT 65/35 · ANTIGRAVITY + CHROME", UiAction::PresetSplitAgyChrome),
            (204.0, "SPLIT 50/50 · ANTIGRAVITY + GEMINI", UiAction::PresetSplitAgyGemini),
            (260.0, "COMMAND PALETTE · ALT+SPACE", UiAction::OpenPalette),
        ];
        for (y, title, act) in presets {
            let hov = self.hovered_action == Some(act);
            quads.push(QuadInstance::rounded_box(
                [px + 20.0, y, panel_w - 40.0, 46.0],
                if hov {
                    [accent[0], accent[1], accent[2], 0.20]
                } else {
                    [1.0, 1.0, 1.0, 0.04]
                },
                if hov { accent } else { [1.0, 1.0, 1.0, 0.11] },
                12.0,
                1.0,
                if hov { 8.0 } else { 0.0 },
            ));
            texts.push(
                TextItem::new(title, px + 36.0, y + 14.0, 13.0, [232, 240, 252, 245])
                    .mono()
                    .bounds(panel_w - 72.0, 22.0),
            );
        }

        texts.push(
            TextItem::new(
                format!("V:\\ PROJECTS ({:.1} / {:.0} GB)", state.disk_used_gb, state.disk_total_gb),
                px + 22.0,
                348.0,
                13.0,
                [76, 226, 168, 240],
            )
            .mono()
            .bold()
            .bounds(panel_w - 40.0, 22.0),
        );

        for (idx, proj) in state.projects.iter().take(5).enumerate() {
            let y = 390.0 + idx as f32 * 52.0;
            let hov = self.hovered_action == Some(UiAction::OpenProject(idx));
            quads.push(QuadInstance::rounded_box(
                [px + 20.0, y, panel_w - 40.0, 44.0],
                if hov {
                    [0.18, 0.88, 0.62, 0.16]
                } else {
                    [1.0, 1.0, 1.0, 0.03]
                },
                if hov {
                    [0.24, 0.90, 0.66, 0.65]
                } else {
                    [1.0, 1.0, 1.0, 0.08]
                },
                10.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(
                    format!("V:\\projects\\{}", proj),
                    px + 36.0,
                    y + 13.0,
                    13.5,
                    [228, 236, 246, 245],
                )
                .mono()
                .bounds(panel_w - 72.0, 22.0),
            );
        }

        let new_hov = self.hovered_action == Some(UiAction::CreateProject);
        quads.push(QuadInstance::rounded_box(
            [px + 20.0, 662.0, panel_w - 40.0, 44.0],
            if new_hov {
                [accent[0], accent[1], accent[2], 0.28]
            } else {
                [accent[0], accent[1], accent[2], 0.14]
            },
            [accent[0], accent[1], accent[2], 0.70],
            12.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new("+ NEW VIBE PROJECT ON V:\\", px + 38.0, 675.0, 13.0, [242, 248, 255, 255])
                .mono()
                .bold()
                .bounds(panel_w - 72.0, 22.0),
        );
    }

    fn build_monolith(
        &self,
        vp: [f32; 2],
        state: &OsViewState,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let left_w = (vp[0] * 0.60).clamp(620.0, 1140.0);

        // Tactical Telemetry Instrument Header
        quads.push(QuadInstance::rounded_box(
            [36.0, 74.0, left_w, 174.0],
            [0.10, 0.105, 0.115, 0.96],
            [1.0, 1.0, 1.0, 0.14],
            6.0,
            1.0,
            0.0,
        ));

        texts.push(
            TextItem::new("SYS.INSTRUMENT // VIBE-01", 56.0, 90.0, 12.5, [255, 112, 54, 255])
                .mono()
                .bold()
                .bounds(320.0, 20.0),
        );
        texts.push(
            TextItem::new(state.time_str.clone(), left_w - 118.0, 88.0, 38.0, [240, 242, 246, 255])
                .mono()
                .bold()
                .bounds(140.0, 48.0),
        );

        // 3 Crisp horizontal hardware meter bars (Windows BG / 4 Apps / V:\ Disk)
        let bar_w = left_w - 260.0;
        let meters = [
            (
                132.0,
                format!("WIN BG   {:4} MB", state.windows_bg_ram_mb),
                (state.windows_bg_ram_mb as f32 / state.total_ram_mb.max(1) as f32).clamp(0.02, 1.0),
                [0.58, 0.62, 0.68, 1.0],
            ),
            (
                168.0,
                format!("4 APPS   {:4} MB", state.apps_total_ram_mb()),
                (state.apps_total_ram_mb() as f32 / state.total_ram_mb.max(1) as f32).clamp(0.02, 1.0),
                accent,
            ),
            (
                204.0,
                format!("DISK V:\\ {:4.1} GB", state.disk_used_gb),
                (state.disk_used_gb / state.disk_total_gb.max(1.0)).clamp(0.02, 1.0),
                [0.88, 0.90, 0.92, 1.0],
            ),
        ];

        for (y, label, frac, col) in meters {
            texts.push(
                TextItem::new(label, 56.0, y, 13.0, [206, 210, 218, 240])
                    .mono()
                    .bounds(175.0, 20.0),
            );
            quads.push(QuadInstance::rounded_box(
                [238.0, y + 3.0, bar_w, 12.0],
                [0.055, 0.058, 0.064, 1.0],
                [1.0, 1.0, 1.0, 0.10],
                2.0,
                1.0,
                0.0,
            ));
            quads.push(QuadInstance::rounded_box(
                [238.0, y + 3.0, (bar_w * frac).max(8.0), 12.0],
                col,
                col,
                2.0,
                0.0,
                0.0,
            ));
        }

        // Tactile layout buttons row
        let btn_w = (left_w - 32.0) / 3.0;
        let buttons = [
            (0, "[A] SPLIT 65/35 · AGY+CHR", UiAction::PresetSplitAgyChrome),
            (1, "[B] SPLIT 50/50 · AGY+GEM", UiAction::PresetSplitAgyGemini),
            (2, "[K] COMMAND BLADE · ALT+SPC", UiAction::OpenPalette),
        ];
        for (i, label, act) in buttons {
            let bx = 36.0 + i as f32 * (btn_w + 16.0);
            let hov = self.hovered_action == Some(act);
            quads.push(QuadInstance::rounded_box(
                [bx, 268.0, btn_w, 52.0],
                if hov {
                    [accent[0], accent[1], accent[2], 0.92]
                } else {
                    [0.125, 0.132, 0.145, 0.96]
                },
                if hov { accent } else { [1.0, 1.0, 1.0, 0.16] },
                4.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(
                    label,
                    bx + 16.0,
                    285.0,
                    13.0,
                    if hov {
                        [14, 14, 16, 255]
                    } else {
                        [226, 230, 236, 245]
                    },
                )
                .mono()
                .bold()
                .bounds(btn_w - 28.0, 24.0),
            );
        }

        // 4 Hardware Key Modules (2x2)
        let app_boxes = self.monolith_app_boxes(vp);
        for (i, hb) in app_boxes.iter().enumerate() {
            let app = &state.apps[i];
            let h = self.app_hover[i].value;
            let fill = [
                0.105 + h * 0.045,
                0.110 + h * 0.045,
                0.120 + h * 0.045,
                0.98,
            ];
            let border = if h > 0.1 {
                accent
            } else {
                [1.0, 1.0, 1.0, 0.16]
            };

            quads.push(QuadInstance::rounded_box(
                [hb.x, hb.y, hb.w, hb.h],
                fill,
                border,
                6.0,
                1.2 + h * 0.8,
                0.0,
            ));

            // Top hardware index strip
            quads.push(QuadInstance::rounded_box(
                [hb.x + 16.0, hb.y + 16.0, 38.0, 24.0],
                if app.running { accent } else { [0.22, 0.24, 0.27, 1.0] },
                [0.0; 4],
                3.0,
                0.0,
                0.0,
            ));
            texts.push(
                TextItem::new(
                    format!("0{}", i + 1),
                    hb.x + 25.0,
                    hb.y + 20.0,
                    13.0,
                    if app.running {
                        [16, 16, 18, 255]
                    } else {
                        [190, 194, 202, 240]
                    },
                )
                .mono()
                .bold()
                .bounds(32.0, 20.0),
            );

            // Eco or Priority badge
            let badge = if app.throttled_eco {
                "ECO-QOS"
            } else if app.running {
                "ACTIVE"
            } else {
                "OFFLINE"
            };
            texts.push(
                TextItem::new(badge, hb.x + hb.w - 92.0, hb.y + 20.0, 12.0, [160, 166, 176, 230])
                    .mono()
                    .bounds(80.0, 20.0),
            );

            texts.push(
                TextItem::new(app.label.clone(), hb.x + 18.0, hb.y + 58.0, 26.0, [242, 244, 248, 255])
                    .mono()
                    .bold()
                    .bounds(hb.w - 36.0, 34.0),
            );
            texts.push(
                TextItem::new(app.subtitle.clone(), hb.x + 18.0, hb.y + 96.0, 12.5, [148, 154, 164, 230])
                    .mono()
                    .bounds(hb.w - 36.0, 20.0),
            );
            texts.push(
                TextItem::new(
                    format!("MEM: {:4} MB   //   KEY: ALT+{}", app.ram_mb, i + 1),
                    hb.x + 18.0,
                    hb.y + 132.0,
                    12.5,
                    [255, 134, 82, 245],
                )
                .mono()
                .bounds(hb.w - 36.0, 20.0),
            );
        }

        // Right column: V:\ Storage Matrix
        let rx = 36.0 + left_w + 24.0;
        let rw = (vp[0] - rx - 36.0).max(260.0);
        quads.push(QuadInstance::rounded_box(
            [rx, 74.0, rw, vp[1] - 126.0],
            [0.095, 0.10, 0.11, 0.96],
            [1.0, 1.0, 1.0, 0.14],
            6.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new("V:\\ STORAGE MATRIX", rx + 20.0, 96.0, 14.0, [240, 242, 246, 255])
                .mono()
                .bold()
                .bounds(rw - 40.0, 22.0),
        );
        texts.push(
            TextItem::new(
                format!("VHDX 50 GB DYNAMIC · {:.1} GB USED", state.disk_used_gb),
                rx + 20.0,
                122.0,
                12.0,
                [148, 154, 164, 230],
            )
            .mono()
            .bounds(rw - 40.0, 20.0),
        );

        for (idx, proj) in state.projects.iter().take(6).enumerate() {
            let y = 184.0 + idx as f32 * 54.0;
            let hov = self.hovered_action == Some(UiAction::OpenProject(idx));
            quads.push(QuadInstance::rounded_box(
                [rx + 20.0, y, rw - 40.0, 46.0],
                if hov {
                    [0.18, 0.19, 0.21, 1.0]
                } else {
                    [0.068, 0.072, 0.080, 1.0]
                },
                if hov { accent } else { [1.0, 1.0, 1.0, 0.10] },
                4.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(
                    format!("PRJ-0{}  {}", idx + 1, proj),
                    rx + 34.0,
                    y + 14.0,
                    13.5,
                    [232, 235, 240, 250],
                )
                .mono()
                .bounds(rw - 68.0, 22.0),
            );
        }

        let new_hov = self.hovered_action == Some(UiAction::CreateProject);
        quads.push(QuadInstance::rounded_box(
            [rx + 20.0, 530.0, rw - 40.0, 48.0],
            if new_hov {
                accent
            } else {
                [accent[0], accent[1], accent[2], 0.18]
            },
            accent,
            4.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new(
                "+ INIT PROJECT ON V:\\",
                rx + 36.0,
                546.0,
                13.5,
                if new_hov {
                    [14, 14, 16, 255]
                } else {
                    [255, 232, 224, 255]
                },
            )
            .mono()
            .bold()
            .bounds(rw - 72.0, 22.0),
        );
    }

    fn build_spine(
        &self,
        vp: [f32; 2],
        state: &OsViewState,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        // Left architectural rail line
        quads.push(QuadInstance::rounded_box(
            [18.0, 74.0, 3.0, vp[1] - 124.0],
            [accent[0], accent[1], accent[2], 0.35],
            [0.0; 4],
            1.5,
            0.0,
            0.0,
        ));

        // 4 Sliding Spine Layers
        let app_boxes = self.spine_app_boxes(vp);
        for (i, hb) in app_boxes.iter().enumerate() {
            let app = &state.apps[i];
            let h = self.app_hover[i].value;
            let selected = state.selected_app == app.id;
            quads.push(QuadInstance::rounded_box(
                [hb.x, hb.y, hb.w, hb.h],
                if selected {
                    [0.085, 0.115, 0.125, 0.94]
                } else {
                    [0.060 + h * 0.03, 0.072 + h * 0.03, 0.088 + h * 0.03, 0.88]
                },
                if selected || h > 0.2 {
                    [accent[0], accent[1], accent[2], 0.80]
                } else {
                    [1.0, 1.0, 1.0, 0.11]
                },
                14.0,
                1.2,
                if selected { 10.0 } else { 0.0 },
            ));

            // Left accent indicator bar
            quads.push(QuadInstance::rounded_box(
                [hb.x + 12.0, hb.y + 18.0, 4.0, hb.h - 36.0],
                if selected {
                    accent
                } else if app.running {
                    [accent[0], accent[1], accent[2], 0.45]
                } else {
                    [1.0, 1.0, 1.0, 0.12]
                },
                [0.0; 4],
                2.0,
                0.0,
                0.0,
            ));

            texts.push(
                TextItem::new(
                    format!("LAYER 0{}", i + 1),
                    hb.x + 28.0,
                    hb.y + 18.0,
                    11.5,
                    [136, 224, 196, 220],
                )
                .mono()
                .bounds(180.0, 18.0),
            );
            texts.push(
                TextItem::new(app.label.clone(), hb.x + 28.0, hb.y + 42.0, 22.0, [242, 248, 250, 255])
                    .bold()
                    .bounds(hb.w - 42.0, 30.0),
            );
            texts.push(
                TextItem::new(
                    format!("{} MB · {}", app.ram_mb, if app.running { "LIVE" } else { "READY" }),
                    hb.x + 28.0,
                    hb.y + 84.0,
                    12.5,
                    [154, 174, 186, 230],
                )
                .mono()
                .bounds(hb.w - 42.0, 20.0),
            );
        }

        // Right Editorial Room Canvas
        let room_x = 388.0;
        let room_w = (vp[0] - room_x - 44.0).max(480.0);
        let active_app = &state.apps[state.selected_app.index()];

        texts.push(
            TextItem::new(
                format!("ACTIVE ROOM  //  {}  //  VIBE OS", state.time_str),
                room_x,
                114.0,
                13.5,
                [128, 226, 194, 230],
            )
            .mono()
            .bold()
            .bounds(room_w, 22.0),
        );
        texts.push(
            TextItem::new(active_app.label.clone(), room_x, 150.0, 64.0, [244, 248, 252, 255])
                .bold()
                .bounds(room_w, 82.0),
        );
        texts.push(
            TextItem::new(
                format!(
                    "{}  ·  MEMORY {} MB  ·  HAPP {}  ·  WIN BACKGROUND {} MB",
                    active_app.subtitle,
                    active_app.ram_mb,
                    if state.happ_connected { "CONNECTED" } else { "OFF" },
                    state.windows_bg_ram_mb
                ),
                room_x,
                244.0,
                15.0,
                [168, 184, 198, 235],
            )
            .mono()
            .bounds(room_w, 28.0),
        );

        // Quick Room Actions
        let actions = [
            (room_x, "SPLIT 65/35 · AGY + CHR", UiAction::PresetSplitAgyChrome),
            (room_x + 252.0, "SPLIT 50/50 · AGY + GEM", UiAction::PresetSplitAgyGemini),
            (room_x + 504.0, "PALETTE · ALT+SPACE", UiAction::OpenPalette),
        ];
        for (ax, label, act) in actions {
            let hov = self.hovered_action == Some(act);
            quads.push(QuadInstance::rounded_box(
                [ax, 340.0, 236.0, 52.0],
                if hov {
                    [accent[0], accent[1], accent[2], 0.22]
                } else {
                    [0.08, 0.095, 0.115, 0.90]
                },
                if hov { accent } else { [1.0, 1.0, 1.0, 0.14] },
                12.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(label, ax + 18.0, 358.0, 12.5, [232, 242, 248, 245])
                    .mono()
                    .bold()
                    .bounds(208.0, 22.0),
            );
        }

        // Projects row on V:\
        texts.push(
            TextItem::new(
                format!("V:\\ WORKSPACES  ({:.1} / {:.0} GB)", state.disk_used_gb, state.disk_total_gb),
                room_x,
                448.0,
                13.5,
                [150, 174, 190, 230],
            )
            .mono()
            .bold()
            .bounds(400.0, 22.0),
        );

        let card_w = ((room_w - 36.0) / 4.0).clamp(160.0, 320.0);
        for (idx, proj) in state.projects.iter().take(4).enumerate() {
            let cx = room_x + idx as f32 * (card_w + 12.0);
            let hov = self.hovered_action == Some(UiAction::OpenProject(idx));
            quads.push(QuadInstance::rounded_box(
                [cx, 492.0, card_w, 120.0],
                if hov {
                    [0.09, 0.13, 0.14, 0.95]
                } else {
                    [0.065, 0.078, 0.095, 0.88]
                },
                if hov { accent } else { [1.0, 1.0, 1.0, 0.10] },
                14.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(format!("0{}", idx + 1), cx + 18.0, 510.0, 12.0, [122, 226, 194, 210])
                    .mono()
                    .bounds(60.0, 18.0),
            );
            texts.push(
                TextItem::new(proj.clone(), cx + 18.0, 540.0, 18.0, [240, 246, 252, 255])
                    .bold()
                    .bounds(card_w - 32.0, 28.0),
            );
            texts.push(
                TextItem::new("OPEN IN ANTIGRAVITY", cx + 18.0, 578.0, 11.0, [142, 162, 178, 210])
                    .mono()
                    .bounds(card_w - 32.0, 18.0),
            );
        }

        let new_hov = self.hovered_action == Some(UiAction::CreateProject);
        quads.push(QuadInstance::rounded_box(
            [room_x, 636.0, 240.0, 44.0],
            if new_hov {
                [accent[0], accent[1], accent[2], 0.28]
            } else {
                [accent[0], accent[1], accent[2], 0.14]
            },
            accent,
            10.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new("+ NEW PROJECT ON V:\\", room_x + 24.0, 649.0, 13.0, [238, 250, 246, 255])
                .mono()
                .bold()
                .bounds(200.0, 22.0),
        );
    }

    fn build_palette(
        &self,
        vp: [f32; 2],
        state: &OsViewState,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let p = self.palette_spring.value;
        // Dim scrim
        quads.push(QuadInstance::rounded_box(
            [0.0, 0.0, vp[0], vp[1]],
            [0.01, 0.015, 0.02, 0.58 * p],
            [0.0; 4],
            0.0,
            0.0,
            0.0,
        ));

        let pw = 720.0_f32.min(vp[0] - 80.0);
        let ph = 380.0;
        let px = (vp[0] - pw) * 0.5;
        let py = (vp[1] * 0.22) - (1.0 - p) * 24.0;

        quads.push(QuadInstance::rounded_box(
            [px, py, pw, ph],
            [0.06, 0.07, 0.09, 0.97 * p],
            [accent[0], accent[1], accent[2], 0.75 * p],
            16.0,
            1.5,
            24.0,
        ));

        // Input box
        quads.push(QuadInstance::rounded_box(
            [px + 18.0, py + 18.0, pw - 36.0, 48.0],
            [0.03, 0.038, 0.052, 0.96 * p],
            [1.0, 1.0, 1.0, 0.14 * p],
            10.0,
            1.0,
            0.0,
        ));

        let prompt = if state.palette_query.is_empty() {
            "> type `git status`, `cargo --version`, or project name (ESC to close)".to_string()
        } else {
            format!("> {}_", state.palette_query)
        };
        texts.push(
            TextItem::new(
                prompt,
                px + 34.0,
                py + 32.0,
                16.0,
                if state.palette_query.is_empty() {
                    [130, 146, 166, (220.0 * p) as u8]
                } else {
                    [242, 248, 255, (255.0 * p) as u8]
                },
            )
            .mono()
            .bounds(pw - 68.0, 26.0),
        );

        for (i, line) in state.palette_output.iter().take(12).enumerate() {
            texts.push(
                TextItem::new(
                    line.clone(),
                    px + 28.0,
                    py + 84.0 + i as f32 * 22.0,
                    13.0,
                    [188, 212, 232, (240.0 * p) as u8],
                )
                .mono()
                .bounds(pw - 56.0, 22.0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_three_concepts_produce_four_app_hitboxes_within_viewport() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = PrototypeShell::new();

        for concept in [
            ConceptKind::OrbitCockpit,
            ConceptKind::MonolithDeck,
            ConceptKind::KineticSpine,
        ] {
            let mut state = OsViewState::demo_default();
            state.active_concept = concept;
            let boxes = shell.hitboxes(vp, &state);

            let mut app_boxes = Vec::new();
            for (hb, action) in &boxes {
                assert!(
                    hb.x >= 0.0 && hb.y >= 0.0,
                    "{:?} out of bounds: {:?}",
                    concept,
                    hb
                );
                assert!(
                    hb.x + hb.w <= vp[0] && hb.y + hb.h <= vp[1],
                    "{:?} overflows viewport: {:?}",
                    concept,
                    hb
                );
                if let UiAction::LaunchApp(id) = action {
                    app_boxes.push((*id, *hb));
                }
            }

            assert_eq!(
                app_boxes.len(),
                4,
                "{:?} must expose all 4 app hitboxes",
                concept
            );
            for i in 0..app_boxes.len() {
                for j in (i + 1)..app_boxes.len() {
                    assert!(
                        !app_boxes[i].1.intersects(&app_boxes[j].1),
                        "{:?} overlapping app hitboxes: {:?} vs {:?}",
                        concept,
                        app_boxes[i].0,
                        app_boxes[j].0
                    );
                }
            }
        }
    }
}
