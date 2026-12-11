use crate::config::AppId;
use crate::engine::renderer::{QuadInstance, SceneFrame, TextAlign, TextItem};
use crate::engine::spring::Spring;
use crate::sys::installer::{
    DEV_TOOLS, InstallState, default_variant_for_slot, variant_by_key, variants_for_slot,
};
use crate::ui::Hitbox;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLang {
    Ru,
    En,
}

impl UiLang {
    pub const ALL: [UiLang; 2] = [UiLang::En, UiLang::Ru];

    pub fn from_key(key: &str) -> Self {
        if key.eq_ignore_ascii_case("en") {
            UiLang::En
        } else {
            UiLang::Ru
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            UiLang::Ru => "ru",
            UiLang::En => "en",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UiLang::Ru => "Русский",
            UiLang::En => "English",
        }
    }

    pub fn is_en(self) -> bool {
        self == UiLang::En
    }
}

#[inline]
fn tr<'a>(lang: UiLang, ru: &'a str, en: &'a str) -> &'a str {
    if lang.is_en() { en } else { ru }
}

#[inline]
fn role_title(slot: AppId, lang: UiLang) -> &'static str {
    if lang.is_en() {
        slot.role_title_en()
    } else {
        slot.role_title()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Apps,
    DevTools,
    Appearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceStyle {
    Glass,
    Solid,
    Soft,
}

impl SurfaceStyle {
    pub const ALL: [SurfaceStyle; 3] = [SurfaceStyle::Glass, SurfaceStyle::Solid, SurfaceStyle::Soft];

    pub fn key(self) -> &'static str {
        match self {
            SurfaceStyle::Glass => "glass",
            SurfaceStyle::Solid => "solid",
            SurfaceStyle::Soft => "soft",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "solid" => SurfaceStyle::Solid,
            "soft" => SurfaceStyle::Soft,
            _ => SurfaceStyle::Glass,
        }
    }

    pub fn id(self) -> u32 {
        match self {
            SurfaceStyle::Glass => 0,
            SurfaceStyle::Solid => 1,
            SurfaceStyle::Soft => 2,
        }
    }

    pub fn title_for(self, lang: UiLang) -> &'static str {
        match (self, lang) {
            (SurfaceStyle::Glass, UiLang::Ru) => "Стекло",
            (SurfaceStyle::Solid, UiLang::Ru) => "Сплошной",
            (SurfaceStyle::Soft, UiLang::Ru) => "Мягкий цвет",
            (SurfaceStyle::Glass, UiLang::En) => "Glass",
            (SurfaceStyle::Solid, UiLang::En) => "Solid",
            (SurfaceStyle::Soft, UiLang::En) => "Soft Tint",
        }
    }

    pub fn subtitle_for(self, lang: UiLang) -> &'static str {
        match (self, lang) {
            (SurfaceStyle::Glass, UiLang::Ru) => "Дымчатые слои с тонкой световой кромкой",
            (SurfaceStyle::Solid, UiLang::Ru) => "Плотные матовые карточки с чёткими гранями",
            (SurfaceStyle::Soft, UiLang::Ru) => "Деликатная тонировка в цвет палитры",
            (SurfaceStyle::Glass, UiLang::En) => "Smoked translucent layers with crisp top rim",
            (SurfaceStyle::Solid, UiLang::En) => "Matte high-contrast cards with clean borders",
            (SurfaceStyle::Soft, UiLang::En) => "Subtle palette-tinted ambient surfaces",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub key: &'static str,
    pub title: &'static str,
    pub title_en: &'static str,
    pub base_rgb: [f32; 3],
    pub accent_rgb: [f32; 3],
}

impl ThemePreset {
    pub fn title_for(&self, lang: UiLang) -> &'static str {
        if lang.is_en() {
            self.title_en
        } else {
            self.title
        }
    }
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset {
        key: "mint",
        title: "Шалфей",
        title_en: "Sage",
        base_rgb: [0.042, 0.050, 0.056],
        accent_rgb: [0.30, 0.88, 0.70],
    },
    ThemePreset {
        key: "amber",
        title: "Янтарь",
        title_en: "Amber",
        base_rgb: [0.054, 0.045, 0.042],
        accent_rgb: [1.00, 0.42, 0.17],
    },
    ThemePreset {
        key: "ice",
        title: "Кобальт",
        title_en: "Cobalt",
        base_rgb: [0.040, 0.046, 0.064],
        accent_rgb: [0.30, 0.58, 1.00],
    },
    ThemePreset {
        key: "copper",
        title: "Коралл",
        title_en: "Coral",
        base_rgb: [0.056, 0.043, 0.047],
        accent_rgb: [1.00, 0.34, 0.42],
    },
    ThemePreset {
        key: "mono",
        title: "Монохром",
        title_en: "Monochrome",
        base_rgb: [0.044, 0.044, 0.047],
        accent_rgb: [0.92, 0.94, 0.96],
    },
    ThemePreset {
        key: "olive",
        title: "Лайм",
        title_en: "Lime",
        base_rgb: [0.044, 0.052, 0.044],
        accent_rgb: [0.77, 0.95, 0.21],
    },
];

pub fn theme_by_key(key: &str) -> &'static ThemePreset {
    THEME_PRESETS
        .iter()
        .find(|t| t.key.eq_ignore_ascii_case(key))
        .unwrap_or(&THEME_PRESETS[0])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpineAction {
    SelectApp(AppId),
    LaunchApp(AppId),
    InstallApp(AppId),
    SplitAgyChrome,
    SplitAgyGemini,
    OpenPalette,
    OpenProject(usize),
    CreateProject,
    ToggleSettings,
    CloseSettings,
    SwitchSettingsTab(SettingsTab),
    PickSettingsVariant(AppId, usize),
    InstallDevTool(usize),
    PickThemeAccent(usize),
    PickSurfaceStyle(SurfaceStyle),
    PickUiLang(UiLang),
    OpenTutorial,
    TutorialPrev,
    TutorialNext,
    SkipTutorial,
    CloseTutorial,
    OpenWifiSettings,
    ToggleMute,
    SleepPc,
    ExitToWindows,
}

#[derive(Debug, Clone)]
pub struct VariantPill {
    pub key: String,
    pub title: String,
    pub installed: bool,
    pub installing: bool,
}

#[derive(Debug, Clone)]
pub struct DevToolCard {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub subtitle_en: String,
    pub official_host: String,
    pub state: InstallState,
}

#[derive(Debug, Clone)]
pub struct SpineAppCard {
    pub id: AppId,
    pub variant_key: String,
    pub title: String,
    pub description: String,
    pub official_host: String,
    pub install_state: InstallState,
    pub variants: Vec<VariantPill>,
    pub running: bool,
    pub eco_diet: bool,
    pub ram_mb: u64,
}

impl SpineAppCard {
    fn from_slot(slot: AppId) -> Self {
        let def = default_variant_for_slot(slot);
        let variants = variants_for_slot(slot)
            .iter()
            .map(|v| VariantPill {
                key: v.key.to_string(),
                title: v.title.to_string(),
                installed: false,
                installing: false,
            })
            .collect();
        Self {
            id: slot,
            variant_key: def.key.to_string(),
            title: def.title.to_string(),
            description: def.description.to_string(),
            official_host: def.official_host.to_string(),
            install_state: InstallState::Installed,
            variants,
            running: false,
            eco_diet: false,
            ram_mb: 0,
        }
    }

    pub fn apply_variant(&mut self, key: &str) {
        if let Some(v) = variant_by_key(key) {
            self.variant_key = v.key.to_string();
            self.title = v.title.to_string();
            self.description = v.description.to_string();
            self.official_host = v.official_host.to_string();
        }
    }
}

#[derive(Debug, Clone)]
pub struct CleanOsState {
    pub live_mode: bool,
    pub ui_lang: UiLang,
    pub theme_key: String,
    pub surface_style: SurfaceStyle,
    pub apps: [SpineAppCard; AppId::COUNT],
    pub dev_tools: Vec<DevToolCard>,
    pub selected_app: AppId,
    pub cpu_pct: f32,
    pub total_ram_mb: u64,
    pub windows_bg_ram_mb: u64,
    pub vibe_os_ram_mb: u64,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_mounted: bool,
    pub volume_pct: Option<u8>,
    pub muted: bool,
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
    pub net_online: bool,
    pub happ_connected: bool,
    pub lang: String,
    pub time_str: String,
    pub projects: Vec<String>,
    pub project_scroll_row: usize,
    pub notice: Option<String>,
    pub exit_confirm: bool,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_lines: Vec<String>,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub tutorial_open: bool,
    pub tutorial_step: usize,
}

impl CleanOsState {
    pub fn initial(live_mode: bool) -> Self {
        let dev_tools = DEV_TOOLS
            .iter()
            .map(|t| DevToolCard {
                key: t.key.to_string(),
                title: t.title.to_string(),
                subtitle: t.subtitle.to_string(),
                subtitle_en: t.subtitle_en.to_string(),
                official_host: t.official_host.to_string(),
                state: InstallState::NotInstalled,
            })
            .collect();

        Self {
            live_mode,
            ui_lang: UiLang::Ru,
            theme_key: "mint".to_string(),
            surface_style: SurfaceStyle::Glass,
            apps: [
                SpineAppCard::from_slot(AppId::Antigravity),
                SpineAppCard::from_slot(AppId::Editor),
                SpineAppCard::from_slot(AppId::Gemini),
                SpineAppCard::from_slot(AppId::Chrome),
                SpineAppCard::from_slot(AppId::Happ),
            ],
            dev_tools,
            selected_app: AppId::Antigravity,
            cpu_pct: 0.0,
            total_ram_mb: 0,
            windows_bg_ram_mb: 0,
            vibe_os_ram_mb: 0,
            disk_used_gb: 0.0,
            disk_total_gb: 50.0,
            disk_mounted: false,
            volume_pct: None,
            muted: false,
            battery_pct: None,
            battery_charging: false,
            net_online: false,
            happ_connected: false,
            lang: String::new(),
            time_str: "--:--".into(),
            projects: Vec::new(),
            project_scroll_row: 0,
            notice: None,
            exit_confirm: false,
            palette_open: false,
            palette_query: String::new(),
            palette_lines: vec!["Поиск на V: или команды (git, cargo, npm)".into()],
            settings_open: false,
            settings_tab: SettingsTab::Apps,
            tutorial_open: false,
            tutorial_step: 0,
        }
    }

    pub fn apps_total_ram_mb(&self) -> u64 {
        self.apps.iter().map(|a| a.ram_mb).sum()
    }

    pub fn active_theme(&self) -> &'static ThemePreset {
        theme_by_key(&self.theme_key)
    }
}

pub struct CleanSpineShell {
    pub hovered: Option<SpineAction>,
    rail_springs: [Spring; AppId::COUNT],
    palette_spring: Spring,
    settings_spring: Spring,
    tutorial_spring: Spring,
}

impl Default for CleanSpineShell {
    fn default() -> Self {
        Self::new()
    }
}

impl CleanSpineShell {
    pub fn new() -> Self {
        Self {
            hovered: None,
            // Start all springs at 0.0 so the 1st block is NEVER stuck highlighted/shifted!
            rail_springs: [
                Spring::new(0.0, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
            ],
            palette_spring: Spring::new(0.0, 360.0, 30.0),
            settings_spring: Spring::new(0.0, 360.0, 30.0),
            tutorial_spring: Spring::new(0.0, 360.0, 30.0),
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        pointer: [f32; 2],
        viewport: [f32; 2],
        state: &CleanOsState,
    ) -> bool {
        let boxes = self.hitboxes(viewport, state);
        self.hovered = boxes
            .iter()
            .rev()
            .find(|(hb, _)| hb.contains(pointer[0], pointer[1]))
            .map(|(_, a)| *a);

        let mut active = false;
        for (i, sp) in self.rail_springs.iter_mut().enumerate() {
            let id = AppId::ALL[i];
            let hovered_this = self.hovered == Some(SpineAction::SelectApp(id));
            // Only slide on active hover — never stick highlighted on resting selection!
            let target = if hovered_this { 1.0 } else { 0.0 };
            sp.set_target(target);
            if sp.step(dt) {
                active = true;
            }
        }

        self.palette_spring
            .set_target(if state.palette_open { 1.0 } else { 0.0 });
        if self.palette_spring.step(dt) {
            active = true;
        }

        self.settings_spring
            .set_target(if state.settings_open { 1.0 } else { 0.0 });
        if self.settings_spring.step(dt) {
            active = true;
        }

        self.tutorial_spring
            .set_target(if state.tutorial_open { 1.0 } else { 0.0 });
        if self.tutorial_spring.step(dt) {
            active = true;
        }

        active
    }

    pub fn action_at(
        &self,
        pointer: [f32; 2],
        viewport: [f32; 2],
        state: &CleanOsState,
    ) -> Option<SpineAction> {
        self.hitboxes(viewport, state)
            .into_iter()
            .rev()
            .find(|(hb, _)| hb.contains(pointer[0], pointer[1]))
            .map(|(_, a)| a)
    }

    pub fn projects_panel_rect(vp: [f32; 2]) -> Hitbox {
        let (room_x, room_w) = Self::room_bounds(vp);
        let panel_h = (vp[1] - 342.0 - 54.0).clamp(240.0, 380.0);
        Hitbox::new(room_x, 342.0, room_w, panel_h)
    }

    pub fn projects_grid_metrics(vp: [f32; 2]) -> (usize, usize) {
        let (_, room_w) = Self::room_bounds(vp);
        let panel_h = (vp[1] - 342.0 - 54.0).clamp(240.0, 380.0);
        let box_w = room_w - 40.0;
        let cols = if box_w >= 820.0 { 4usize } else { 3usize };
        let max_rows = ((panel_h - 84.0) / (84.0 + 12.0)).floor().max(1.0) as usize;
        (cols, max_rows)
    }

    pub fn settings_panel_rect(vp: [f32; 2]) -> Hitbox {
        let pw = 1460.0_f32.min(vp[0] - 48.0);
        let ph = 860.0_f32.min(vp[1] - 56.0);
        Hitbox::new((vp[0] - pw) * 0.5, (vp[1] - ph) * 0.5, pw, ph)
    }

    pub fn tutorial_panel_rect(vp: [f32; 2]) -> Hitbox {
        let pw = 700.0_f32.min(vp[0] - 80.0);
        let ph = 390.0_f32.min(vp[1] - 80.0);
        Hitbox::new((vp[0] - pw) * 0.5, (vp[1] - ph) * 0.5, pw, ph)
    }

    pub fn palette_panel_rect(vp: [f32; 2]) -> Hitbox {
        let pw = 760.0_f32.min(vp[0] - 80.0);
        let ph = 420.0_f32.min(vp[1] - 80.0);
        Hitbox::new((vp[0] - pw) * 0.5, vp[1] * 0.18, pw, ph)
    }

    fn surface_quad(
        rect: [f32; 4],
        radius: f32,
        hovered: bool,
        selected_border: bool,
        theme: &ThemePreset,
        style: SurfaceStyle,
        alpha_mul: f32,
    ) -> QuadInstance {
        let b = theme.base_rgb;
        let a = theme.accent_rgb;

        let (fill, border, sheen) = match style {
            SurfaceStyle::Glass => {
                let bump = if hovered { 0.036 } else { 0.0 };
                let fill = [
                    (b[0] + 0.044 + bump).min(1.0),
                    (b[1] + 0.048 + bump).min(1.0),
                    (b[2] + 0.056 + bump).min(1.0),
                    0.76 * alpha_mul,
                ];
                let border = if selected_border {
                    [a[0], a[1], a[2], 0.70 * alpha_mul]
                } else if hovered {
                    [1.0, 1.0, 1.0, 0.24 * alpha_mul]
                } else {
                    [1.0, 1.0, 1.0, 0.10 * alpha_mul]
                };
                (fill, border, 0.85)
            }
            SurfaceStyle::Solid => {
                let bump = if hovered { 0.034 } else { 0.0 };
                let fill = [
                    (b[0] + 0.052 + bump).min(1.0),
                    (b[1] + 0.054 + bump).min(1.0),
                    (b[2] + 0.058 + bump).min(1.0),
                    0.98 * alpha_mul,
                ];
                let border = if selected_border {
                    [a[0], a[1], a[2], 0.82 * alpha_mul]
                } else if hovered {
                    [1.0, 1.0, 1.0, 0.22 * alpha_mul]
                } else {
                    [1.0, 1.0, 1.0, 0.11 * alpha_mul]
                };
                (fill, border, 0.0)
            }
            SurfaceStyle::Soft => {
                let mix_k = if hovered { 0.15 } else { 0.09 };
                let base_lift = [b[0] + 0.042, b[1] + 0.045, b[2] + 0.048];
                let fill = [
                    base_lift[0] + (a[0] - base_lift[0]) * mix_k,
                    base_lift[1] + (a[1] - base_lift[1]) * mix_k,
                    base_lift[2] + (a[2] - base_lift[2]) * mix_k,
                    0.86 * alpha_mul,
                ];
                let border = if selected_border {
                    [a[0], a[1], a[2], 0.68 * alpha_mul]
                } else if hovered {
                    [a[0], a[1], a[2], 0.30 * alpha_mul]
                } else {
                    [a[0], a[1], a[2], 0.13 * alpha_mul]
                };
                (fill, border, 0.22)
            }
        };

        QuadInstance::rounded_box(rect, fill, border, radius, 1.0, 0.0).with_glass(sheen)
    }

    fn has_right_rail(vp: [f32; 2]) -> bool {
        vp[0] >= 1380.0
    }

    fn room_bounds(vp: [f32; 2]) -> (f32, f32) {
        let room_x = 328.0;
        let right_reserve = if Self::has_right_rail(vp) { 372.0 } else { 32.0 };
        let room_w = (vp[0] - room_x - right_reserve).max(480.0);
        (room_x, room_w)
    }

    fn rail_hitboxes(_vp: [f32; 2]) -> [Hitbox; AppId::COUNT] {
        let base_x = 24.0;
        let card_w = 272.0 + 10.0;
        let card_h = 88.0;
        let gap = 10.0;
        let start_y = 86.0;

        let mut out = [Hitbox::new(0.0, 0.0, 0.0, 0.0); AppId::COUNT];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = Hitbox::new(base_x, start_y + i as f32 * (card_h + gap), card_w, card_h);
        }
        out
    }

    fn rail_boxes(&self, _vp: [f32; 2]) -> [Hitbox; AppId::COUNT] {
        let base_x = 24.0;
        let card_w = 272.0;
        let card_h = 88.0;
        let gap = 10.0;
        let start_y = 86.0;

        let mut out = [Hitbox::new(0.0, 0.0, 0.0, 0.0); AppId::COUNT];
        for (i, slot) in out.iter_mut().enumerate() {
            let slide = self.rail_springs[i].value * 10.0;
            *slot = Hitbox::new(
                base_x + slide,
                start_y + i as f32 * (card_h + gap),
                card_w,
                card_h,
            );
        }
        out
    }

    fn settings_hitboxes(vp: [f32; 2], state: &CleanOsState) -> Vec<(Hitbox, SpineAction)> {
        let mut list = Vec::new();
        let panel = Self::settings_panel_rect(vp);

        // Generous non-truncating tabs + Close button
        list.push((
            Hitbox::new(panel.x + 32.0, panel.y + 72.0, 176.0, 38.0),
            SpineAction::SwitchSettingsTab(SettingsTab::Apps),
        ));
        list.push((
            Hitbox::new(panel.x + 220.0, panel.y + 72.0, 196.0, 38.0),
            SpineAction::SwitchSettingsTab(SettingsTab::DevTools),
        ));
        list.push((
            Hitbox::new(panel.x + 428.0, panel.y + 72.0, 186.0, 38.0),
            SpineAction::SwitchSettingsTab(SettingsTab::Appearance),
        ));
        list.push((
            Hitbox::new(panel.x + panel.w - 130.0, panel.y + 24.0, 98.0, 36.0),
            SpineAction::CloseSettings,
        ));

        let content_x = panel.x + 32.0;
        let content_w = panel.w - 64.0;
        let content_y = panel.y + 134.0;

        match state.settings_tab {
            SettingsTab::Apps => {
                let row_step = ((panel.h - 156.0) / AppId::COUNT as f32).clamp(88.0, 136.0);
                let card_h = (row_step - 34.0).clamp(52.0, 70.0);
                for (slot_idx, slot) in AppId::ALL.iter().enumerate() {
                    let row_y = content_y + slot_idx as f32 * row_step;
                    let variants = &state.apps[slot.index()].variants;
                    if variants.is_empty() {
                        continue;
                    }
                    let gap = 12.0;
                    let card_w = ((content_w - gap * (variants.len() as f32 - 1.0))
                        / variants.len() as f32)
                        .clamp(112.0, 270.0);
                    for v_idx in 0..variants.len() {
                        list.push((
                            Hitbox::new(
                                content_x + v_idx as f32 * (card_w + gap),
                                row_y + 26.0,
                                card_w,
                                card_h,
                            ),
                            SpineAction::PickSettingsVariant(*slot, v_idx),
                        ));
                    }
                }
            }
            SettingsTab::DevTools => {
                let cols = 2usize;
                let gap_x = 18.0;
                let gap_y = 16.0;
                let card_w = (content_w - gap_x) / cols as f32;
                let card_h = ((panel.h - 220.0) / 5.0).clamp(88.0, 118.0);
                for idx in 0..state.dev_tools.len().min(10) {
                    let col = (idx % cols) as f32;
                    let row = (idx / cols) as f32;
                    list.push((
                        Hitbox::new(
                            content_x + col * (card_w + gap_x),
                            content_y + row * (card_h + gap_y),
                            card_w,
                            card_h,
                        ),
                        SpineAction::InstallDevTool(idx),
                    ));
                }
            }
            SettingsTab::Appearance => {
                // 6 Theme accent swatches (3x2)
                let cols = 3usize;
                let gap = 16.0;
                let sw_w = ((content_w - gap * 2.0) / 3.0).clamp(200.0, 340.0);
                let sw_h = 84.0;
                for idx in 0..THEME_PRESETS.len() {
                    let col = (idx % cols) as f32;
                    let row = (idx / cols) as f32;
                    list.push((
                        Hitbox::new(
                            content_x + col * (sw_w + gap),
                            content_y + 34.0 + row * (sw_h + gap),
                            sw_w,
                            sw_h,
                        ),
                        SpineAction::PickThemeAccent(idx),
                    ));
                }

                // 3 Surface styles (1x3)
                let style_y = content_y + 276.0;
                let st_w = ((content_w - gap * 2.0) / 3.0).clamp(220.0, 420.0);
                for (i, st) in SurfaceStyle::ALL.iter().enumerate() {
                    list.push((
                        Hitbox::new(content_x + i as f32 * (st_w + gap), style_y, st_w, 126.0),
                        SpineAction::PickSurfaceStyle(*st),
                    ));
                }

                // 2 Interface Languages (EN / RU)
                let lang_y = content_y + 458.0;
                for (i, lang) in UiLang::ALL.iter().enumerate() {
                    list.push((
                        Hitbox::new(content_x + i as f32 * 204.0, lang_y, 188.0, 46.0),
                        SpineAction::PickUiLang(*lang),
                    ));
                }
            }
        }

        list
    }

    fn tutorial_hitboxes(vp: [f32; 2], state: &CleanOsState) -> Vec<(Hitbox, SpineAction)> {
        let panel = Self::tutorial_panel_rect(vp);
        let mut list = Vec::new();
        let btn_y = panel.y + panel.h - 66.0;
        if state.tutorial_step > 0 {
            list.push((
                Hitbox::new(panel.x + 32.0, btn_y, 120.0, 40.0),
                SpineAction::TutorialPrev,
            ));
        }
        list.push((
            Hitbox::new(panel.x + panel.w - 172.0, btn_y, 140.0, 40.0),
            if state.tutorial_step >= 3 {
                SpineAction::CloseTutorial
            } else {
                SpineAction::TutorialNext
            },
        ));
        list.push((
            Hitbox::new(panel.x + panel.w - 116.0, panel.y + 22.0, 84.0, 30.0),
            SpineAction::SkipTutorial,
        ));
        list
    }

    pub fn hitboxes(&self, vp: [f32; 2], state: &CleanOsState) -> Vec<(Hitbox, SpineAction)> {
        if state.palette_open {
            return Vec::new();
        }
        if state.tutorial_open {
            return Self::tutorial_hitboxes(vp, state);
        }
        if state.settings_open {
            return Self::settings_hitboxes(vp, state);
        }

        let mut list = Vec::new();

        // Compact top bar controls (right side)
        let y = 22.0;
        let h = 28.0;
        list.push((Hitbox::new(vp[0] - 506.0, y, 86.0, h), SpineAction::OpenTutorial));
        list.push((Hitbox::new(vp[0] - 412.0, y, 98.0, h), SpineAction::ToggleSettings));
        list.push((Hitbox::new(vp[0] - 306.0, y, 86.0, h), SpineAction::ToggleMute));
        list.push((Hitbox::new(vp[0] - 212.0, y, 64.0, h), SpineAction::SleepPc));
        list.push((Hitbox::new(vp[0] - 140.0, y, 112.0, h), SpineAction::ExitToWindows));

        // Left spine 5 apps
        for (i, hb) in Self::rail_hitboxes(vp).iter().enumerate() {
            list.push((*hb, SpineAction::SelectApp(AppId::ALL[i])));
        }

        let (room_x, room_w) = Self::room_bounds(vp);
        let selected_card = &state.apps[state.selected_app.index()];
        let btn_y = 264.0;
        let primary_action = match selected_card.install_state {
            InstallState::Installed => SpineAction::LaunchApp(state.selected_app),
            InstallState::NotInstalled | InstallState::Failed(_) | InstallState::Installing => {
                SpineAction::InstallApp(state.selected_app)
            }
        };
        let primary_w = match selected_card.install_state {
            InstallState::Installed => 152.0,
            _ => 204.0,
        };
        list.push((Hitbox::new(room_x, btn_y, primary_w, 46.0), primary_action));
        let split_w = ((room_w - primary_w - 140.0) * 0.5).clamp(150.0, 200.0);
        let off = primary_w + 10.0;
        list.push((
            Hitbox::new(room_x + off, btn_y, split_w, 46.0),
            SpineAction::SplitAgyChrome,
        ));
        list.push((
            Hitbox::new(room_x + off + split_w + 10.0, btn_y, split_w, 46.0),
            SpineAction::SplitAgyGemini,
        ));
        list.push((
            Hitbox::new(room_x + off + (split_w + 10.0) * 2.0, btn_y, 116.0, 46.0),
            SpineAction::OpenPalette,
        ));

        let panel_h = (vp[1] - 342.0 - 54.0).clamp(240.0, 380.0);
        let box_x = room_x + 20.0;
        let box_w = room_w - 40.0;
        let (cols, max_rows) = Self::projects_grid_metrics(vp);
        let gap = 12.0;
        let card_w = ((box_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(150.0, 280.0);
        let card_h = 84.0;
        let grid_y = 412.0;
        let max_items = cols * max_rows;
        let total_rows = state.projects.len().div_ceil(cols);
        let max_scroll = total_rows.saturating_sub(max_rows);
        let start_idx = state.project_scroll_row.min(max_scroll) * cols;
        let end_idx = (start_idx + max_items).min(state.projects.len());
        for (vis_idx, proj_idx) in (start_idx..end_idx).enumerate() {
            let col = (vis_idx % cols) as f32;
            let row = (vis_idx / cols) as f32;
            list.push((
                Hitbox::new(
                    box_x + col * (card_w + gap),
                    grid_y + row * (card_h + gap),
                    card_w,
                    card_h,
                ),
                SpineAction::OpenProject(proj_idx),
            ));
        }
        // "+ Новый проект" lives cleanly in the Projects card header on the right
        list.push((
            Hitbox::new(room_x + room_w - 176.0, 356.0, 156.0, 34.0),
            SpineAction::CreateProject,
        ));

        // Wi-Fi settings shortcut button inside the right Network card
        if Self::has_right_rail(vp) {
            let rx = vp[0] - 344.0;
            let rw = 320.0;
            // mem_h (152) + gap (12) + disk_h (104) + gap (12) = 280 -> net card starts at 86 + 280 = 366
            let net_y = 86.0 + 152.0 + 12.0 + 104.0 + 12.0;
            list.push((
                Hitbox::new(rx + rw - 82.0, net_y + 56.0, 62.0, 26.0),
                SpineAction::OpenWifiSettings,
            ));
        }
        let _ = panel_h;

        list
    }

    pub fn build_scene(
        &self,
        vp: [f32; 2],
        pointer: [f32; 2],
        state: &CleanOsState,
    ) -> SceneFrame {
        let mut quads = Vec::with_capacity(96);
        let mut texts = Vec::with_capacity(96);
        let mut overlay_quads = Vec::with_capacity(140);
        let mut overlay_texts = Vec::with_capacity(140);

        let theme = state.active_theme();
        let style = state.surface_style;
        let l = state.ui_lang;
        let a = theme.accent_rgb;
        let accent = [a[0], a[1], a[2], 1.0];
        let accent_u8 = [
            (a[0] * 255.0) as u8,
            (a[1] * 255.0) as u8,
            (a[2] * 255.0) as u8,
            255,
        ];

        // 1. Floating Top Studio Bar (clean breathing room from top edge)
        let bar_rect = [18.0, 14.0, vp[0] - 36.0, 44.0];
        quads.push(Self::surface_quad(
            bar_rect,
            12.0,
            false,
            false,
            theme,
            style,
            1.0,
        ));

        // Accent live dot + VibeOS wordmark
        quads.push(QuadInstance::rounded_box(
            [34.0, bar_rect[1] + (bar_rect[3] - 8.0) * 0.5, 8.0, 8.0],
            accent,
            [0.0; 4],
            4.0,
            0.0,
            0.0,
        ));
        texts.push(
            TextItem::new("VibeOS", 50.0, bar_rect[1], 15.0, [244, 248, 252, 255])
                .bold()
                .v_center()
                .bounds(72.0, bar_rect[3]),
        );
        // Live / Safe mode pill
        let mode_rect = [120.0, bar_rect[1] + 11.0, 46.0, 22.0];
        quads.push(QuadInstance::rounded_box(
            mode_rect,
            if state.live_mode {
                [a[0], a[1], a[2], 0.16]
            } else {
                [1.0, 1.0, 1.0, 0.06]
            },
            if state.live_mode {
                [a[0], a[1], a[2], 0.44]
            } else {
                [1.0, 1.0, 1.0, 0.14]
            },
            6.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::centered_in(
                if state.live_mode { "LIVE" } else { "SAFE" },
                mode_rect,
                10.5,
                if state.live_mode {
                    accent_u8
                } else {
                    [172, 184, 198, 230]
                },
            )
            .mono()
            .bold(),
        );
        // Subtle vertical divider
        quads.push(QuadInstance::rounded_box(
            [176.0, bar_rect[1] + 12.0, 1.0, bar_rect[3] - 24.0],
            [1.0, 1.0, 1.0, 0.14],
            [0.0; 4],
            0.5,
            0.0,
            0.0,
        ));
        texts.push(
            TextItem::new(
                state.time_str.clone(),
                188.0,
                bar_rect[1],
                14.0,
                [230, 236, 244, 245],
            )
            .mono()
            .v_center()
            .bounds(60.0, bar_rect[3]),
        );

        let win_gb = state.windows_bg_ram_mb as f32 / 1024.0;
        let apps_gb = state.apps_total_ram_mb() as f32 / 1024.0;
        if vp[0] >= 1120.0 {
            let bat_part = match state.battery_pct {
                Some(pct) => {
                    let chg = if state.battery_charging { "+" } else { "" };
                    if l.is_en() {
                        format!("  ·  BAT {}%{}", pct, chg)
                    } else {
                        format!("  ·  БАТ {}%{}", pct, chg)
                    }
                }
                None => String::new(),
            };
            let lang_part = if state.lang.is_empty() {
                String::new()
            } else {
                format!("  ·  {}", state.lang)
            };
            let summary = if l.is_en() {
                format!(
                    "BG {:.1}G  ·  Apps {:.1}G  ·  CPU {:.0}%  ·  V: {:.1}G{}{}",
                    win_gb, apps_gb, state.cpu_pct, state.disk_used_gb, bat_part, lang_part,
                )
            } else {
                format!(
                    "Фон {:.1}Г  ·  Проги {:.1}Г  ·  ЦП {:.0}%  ·  V: {:.1}Г{}{}",
                    win_gb, apps_gb, state.cpu_pct, state.disk_used_gb, bat_part, lang_part,
                )
            };
            let avail_w = (vp[0] - 506.0 - 266.0).max(120.0);
            texts.push(
                TextItem::new(summary, 256.0, bar_rect[1], 12.0, [156, 168, 182, 235])
                    .mono()
                    .v_center()
                    .bounds(avail_w, bar_rect[3]),
            );
        }

        // Top right pills
        self.draw_top_pill(
            vp[0] - 506.0,
            86.0,
            tr(l, "Обучение", "Guide"),
            self.hovered == Some(SpineAction::OpenTutorial) || state.tutorial_open,
            false,
            false,
            accent,
            &mut quads,
            &mut texts,
        );
        self.draw_top_pill(
            vp[0] - 412.0,
            98.0,
            tr(l, "Настройки", "Settings"),
            self.hovered == Some(SpineAction::ToggleSettings) || state.settings_open,
            false,
            true,
            accent,
            &mut quads,
            &mut texts,
        );
        let vol_text = if state.muted {
            tr(l, "Без звука", "Muted").to_string()
        } else if let Some(v) = state.volume_pct {
            if l.is_en() {
                format!("Vol {}%", v)
            } else {
                format!("Звук {}%", v)
            }
        } else {
            tr(l, "Нет звука", "No audio").to_string()
        };
        self.draw_top_pill(
            vp[0] - 306.0,
            86.0,
            &vol_text,
            self.hovered == Some(SpineAction::ToggleMute),
            false,
            false,
            accent,
            &mut quads,
            &mut texts,
        );
        self.draw_top_pill(
            vp[0] - 212.0,
            64.0,
            tr(l, "Сон", "Sleep"),
            self.hovered == Some(SpineAction::SleepPc),
            false,
            false,
            accent,
            &mut quads,
            &mut texts,
        );
        #[cfg(windows)]
        let exit_label = if state.exit_confirm {
            tr(l, "Точно выйти?", "Confirm?")
        } else {
            tr(l, "В Windows", "Exit to Win")
        };
        #[cfg(not(windows))]
        let exit_label = if state.exit_confirm {
            tr(l, "Точно ребут?", "Reboot?")
        } else {
            tr(l, "Перезагрузка", "Reboot")
        };
        self.draw_top_pill(
            vp[0] - 140.0,
            112.0,
            exit_label,
            self.hovered == Some(SpineAction::ExitToWindows) || state.exit_confirm,
            true,
            false,
            accent,
            &mut quads,
            &mut texts,
        );

        // 2. Left Role Rail (5 crisp modular cards — NO stuck glow!)
        let rail_boxes = self.rail_boxes(vp);
        for (i, hb) in rail_boxes.iter().enumerate() {
            let app = &state.apps[i];
            let selected = state.selected_app == app.id;
            let hovered = self.hovered == Some(SpineAction::SelectApp(app.id));

            quads.push(Self::surface_quad(
                [hb.x, hb.y, hb.w, hb.h],
                12.0,
                hovered,
                selected,
                theme,
                style,
                1.0,
            ));

            // Crisp 3px accent bar on the left edge for the selected role
            if selected {
                quads.push(QuadInstance::rounded_box(
                    [hb.x + 1.0, hb.y + 18.0, 3.0, hb.h - 36.0],
                    accent,
                    [0.0; 4],
                    1.5,
                    0.0,
                    0.0,
                ));
            }

            let dot_col = match app.install_state {
                InstallState::NotInstalled | InstallState::Failed(_) => [0.38, 0.72, 1.0, 0.92],
                InstallState::Installing => [1.0, 0.74, 0.28, 1.0],
                InstallState::Installed => {
                    if app.eco_diet {
                        [1.0, 0.70, 0.30, 0.95]
                    } else if app.running {
                        accent
                    } else {
                        [0.44, 0.48, 0.54, 0.55]
                    }
                }
            };
            quads.push(QuadInstance::rounded_box(
                [hb.x + 18.0, hb.y + 23.5, 7.0, 7.0],
                dot_col,
                [0.0; 4],
                3.5,
                0.0,
                0.0,
            ));

            texts.push(
                TextItem::new(
                    app.title.clone(),
                    hb.x + 34.0,
                    hb.y + 14.0,
                    18.5,
                    if selected || hovered {
                        [248, 250, 253, 255]
                    } else {
                        [204, 212, 222, 240]
                    },
                )
                .bold()
                .v_center()
                .bounds(hb.w - 72.0, 26.0),
            );

            // Crisp monospace index 01..05 in top right
            texts.push(
                TextItem::new(
                    format!("0{}", i + 1),
                    hb.x + hb.w - 42.0,
                    hb.y + 14.0,
                    11.5,
                    if selected {
                        accent_u8
                    } else {
                        [118, 130, 144, 175]
                    },
                )
                .mono()
                .align(TextAlign::Right)
                .v_center()
                .bounds(26.0, 26.0),
            );

            let sub_line = match &app.install_state {
                InstallState::NotInstalled => tr(l, "Скачать", "Install").to_string(),
                InstallState::Installing => tr(l, "Установка...", "Installing...").to_string(),
                InstallState::Failed(_) => tr(l, "Повторить", "Retry").to_string(),
                InstallState::Installed => {
                    if app.running {
                        if app.eco_diet {
                            if l.is_en() {
                                format!("{} MB · Eco", app.ram_mb)
                            } else {
                                format!("{} МБ · Эко", app.ram_mb)
                            }
                        } else if l.is_en() {
                            format!("{} MB", app.ram_mb)
                        } else {
                            format!("{} МБ", app.ram_mb)
                        }
                    } else {
                        role_title(app.id, l).to_string()
                    }
                }
            };
            texts.push(
                TextItem::new(sub_line, hb.x + 34.0, hb.y + 50.0, 12.5, [138, 150, 166, 225])
                    .bounds(hb.w - 50.0, 20.0),
            );
        }

        // 3. Center Editorial Workspace Stage
        let (room_x, room_w) = Self::room_bounds(vp);
        let active_app = &state.apps[state.selected_app.index()];
        let agent_title = &state.apps[AppId::Antigravity.index()].title;
        let ai_title = &state.apps[AppId::Gemini.index()].title;
        let web_title = &state.apps[AppId::Chrome.index()].title;

        // Role badge pill
        let role_pill_rect = [room_x, 96.0, 128.0, 24.0];
        quads.push(QuadInstance::rounded_box(
            role_pill_rect,
            [a[0], a[1], a[2], 0.14],
            [a[0], a[1], a[2], 0.36],
            6.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::centered_in(role_title(active_app.id, l), role_pill_rect, 11.5, accent_u8)
                .bold(),
        );

        // Large bold studio display title
        texts.push(
            TextItem::new(
                active_app.title.clone(),
                room_x,
                132.0,
                58.0,
                [248, 250, 253, 255],
            )
            .bold()
            .bounds(room_w, 72.0),
        );

        let short_status = match &active_app.install_state {
            InstallState::NotInstalled => {
                if l.is_en() {
                    format!("Not installed · {}", active_app.official_host)
                } else {
                    format!("Не установлено · {}", active_app.official_host)
                }
            }
            InstallState::Installing => {
                tr(l, "Скачивание и установка...", "Downloading & installing...").to_string()
            }
            InstallState::Failed(err) => {
                if l.is_en() {
                    format!("Error: {}", err)
                } else {
                    format!("Ошибка: {}", err)
                }
            }
            InstallState::Installed => {
                if active_app.running {
                    if l.is_en() {
                        format!("Running · {} MB RAM", active_app.ram_mb)
                    } else {
                        format!("Активно · {} МБ ОЗУ", active_app.ram_mb)
                    }
                } else {
                    tr(l, "Готово к запуску", "Ready to launch").to_string()
                }
            }
        };
        texts.push(
            TextItem::new(short_status, room_x, 212.0, 14.5, [154, 168, 184, 235])
                .mono()
                .bounds(room_w, 24.0),
        );

        // Action Buttons Row (high contrast primary CTA + crisp secondary buttons)
        let btn_y = 264.0;
        let (primary_action, primary_label, primary_w, primary_col) =
            match active_app.install_state {
                InstallState::Installed => (
                    SpineAction::LaunchApp(state.selected_app),
                    tr(l, "Открыть", "Open"),
                    152.0,
                    accent,
                ),
                InstallState::NotInstalled => (
                    SpineAction::InstallApp(state.selected_app),
                    tr(l, "Скачать и установить", "Download & Install"),
                    204.0,
                    [0.34, 0.68, 1.0, 1.0],
                ),
                InstallState::Installing => (
                    SpineAction::InstallApp(state.selected_app),
                    tr(l, "Устанавливается...", "Installing..."),
                    204.0,
                    [1.0, 0.74, 0.28, 1.0],
                ),
                InstallState::Failed(_) => (
                    SpineAction::InstallApp(state.selected_app),
                    tr(l, "Повторить", "Retry"),
                    204.0,
                    [0.34, 0.68, 1.0, 1.0],
                ),
            };
        let p_hov = self.hovered == Some(primary_action);
        let primary_rect = [room_x, btn_y, primary_w, 46.0];
        quads.push(
            QuadInstance::rounded_box(
                primary_rect,
                if p_hov {
                    [
                        (primary_col[0] * 1.08).min(1.0),
                        (primary_col[1] * 1.08).min(1.0),
                        (primary_col[2] * 1.08).min(1.0),
                        1.0,
                    ]
                } else {
                    [primary_col[0], primary_col[1], primary_col[2], 0.94]
                },
                primary_col,
                10.0,
                1.0,
                0.0,
            )
            .with_glass(if style == SurfaceStyle::Glass { 0.35 } else { 0.0 }),
        );
        texts.push(
            TextItem::centered_in(primary_label, primary_rect, 15.0, [10, 12, 14, 255]).bold(),
        );

        let split_w = ((room_w - primary_w - 140.0) * 0.5).clamp(150.0, 200.0);
        let off = primary_w + 10.0;
        let s1 = format!("{} + {}", agent_title, web_title);
        let s2 = format!("{} + {}", agent_title, ai_title);
        for (bx, bw, label, act) in [
            (room_x + off, split_w, s1.as_str(), SpineAction::SplitAgyChrome),
            (
                room_x + off + split_w + 10.0,
                split_w,
                s2.as_str(),
                SpineAction::SplitAgyGemini,
            ),
            (
                room_x + off + (split_w + 10.0) * 2.0,
                116.0,
                tr(l, "Команды", "Commands"),
                SpineAction::OpenPalette,
            ),
        ] {
            let hov = self.hovered == Some(act);
            let btn_rect = [bx, btn_y, bw, 46.0];
            quads.push(Self::surface_quad(
                btn_rect,
                10.0,
                hov,
                hov,
                theme,
                style,
                1.0,
            ));
            texts.push(TextItem::centered_in(
                label,
                btn_rect,
                13.5,
                [230, 236, 244, 245],
            ));
        }

        // Bottom modular panel: Projects on V:\
        let panel_y = 342.0;
        let panel_h = (vp[1] - panel_y - 54.0).clamp(240.0, 380.0);
        quads.push(Self::surface_quad(
            [room_x, panel_y, room_w, panel_h],
            14.0,
            false,
            false,
            theme,
            style,
            1.0,
        ));

        {
            // Projects card header (never overlaps disk counter!)
            let proj_hdr = if state.disk_mounted {
                tr(l, "Проекты на диске V:", "Projects on V:")
            } else {
                tr(l, "Проекты (VibeOS\\projects)", "Projects (Local)")
            };
            texts.push(
                TextItem::new(
                    proj_hdr,
                    room_x + 20.0,
                    panel_y + 18.0,
                    15.5,
                    [236, 242, 248, 250],
                )
                .bold()
                .bounds((room_w - 320.0).max(200.0), 24.0),
            );
            // Show V: capacity counter ONLY when V: is mounted, right-aligned before "+ New Project"
            if state.disk_mounted {
                texts.push(
                    TextItem::new(
                        if l.is_en() {
                            format!("{:.1} / {:.0} GB", state.disk_used_gb, state.disk_total_gb)
                        } else {
                            format!("{:.1} / {:.0} ГБ", state.disk_used_gb, state.disk_total_gb)
                        },
                        room_x + room_w - 306.0,
                        panel_y + 20.0,
                        12.5,
                        [136, 150, 166, 225],
                    )
                    .mono()
                    .align(TextAlign::Right)
                    .bounds(118.0, 20.0),
                );
            }

            // "+ Новый проект" button inside header right
            let new_hov = self.hovered == Some(SpineAction::CreateProject);
            let new_rect = [room_x + room_w - 176.0, 356.0, 156.0, 34.0];
            quads.push(QuadInstance::rounded_box(
                new_rect,
                if new_hov {
                    [a[0], a[1], a[2], 0.24]
                } else {
                    [a[0], a[1], a[2], 0.13]
                },
                [a[0], a[1], a[2], if new_hov { 0.78 } else { 0.42 }],
                8.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::centered_in(
                    tr(l, "+ Новый проект", "+ New Project"),
                    new_rect,
                    13.0,
                    accent_u8,
                )
                .bold(),
            );

            // Hairline divider under header
            quads.push(QuadInstance::rounded_box(
                [room_x + 20.0, 398.0, room_w - 40.0, 1.0],
                [1.0, 1.0, 1.0, 0.08],
                [0.0; 4],
                0.0,
                0.0,
                0.0,
            ));

            let box_x = room_x + 20.0;
            let box_w = room_w - 40.0;
            let (cols, max_rows) = Self::projects_grid_metrics(vp);
            let gap = 12.0;
            let card_w = ((box_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(150.0, 280.0);
            let card_h = 84.0;
            let grid_y = 412.0;
            let max_items = cols * max_rows;
            let total_rows = state.projects.len().div_ceil(cols);
            let max_scroll = total_rows.saturating_sub(max_rows);
            let start_idx = state.project_scroll_row.min(max_scroll) * cols;
            let end_idx = (start_idx + max_items).min(state.projects.len());

            if state.projects.is_empty() {
                let empty_rect = [box_x, grid_y, box_w, 104.0];
                quads.push(QuadInstance::rounded_box(
                    empty_rect,
                    [theme.base_rgb[0] + 0.014, theme.base_rgb[1] + 0.016, theme.base_rgb[2] + 0.020, 0.72],
                    [1.0, 1.0, 1.0, 0.07],
                    10.0,
                    1.0,
                    0.0,
                ));
                let empty_msg = if state.disk_mounted {
                    tr(
                        l,
                        "Папка V:\\projects пуста — нажми «+ Новый проект» справа",
                        "V:\\projects is empty — click \"+ New Project\" above",
                    )
                } else {
                    tr(
                        l,
                        "Проектов пока нет — нажми «+ Новый проект» справа",
                        "No projects yet — click \"+ New Project\" above",
                    )
                };
                texts.push(TextItem::centered_in(
                    empty_msg,
                    empty_rect,
                    13.5,
                    [142, 156, 172, 225],
                ));
            } else {
                for (vis_idx, proj_idx) in (start_idx..end_idx).enumerate() {
                    let proj = &state.projects[proj_idx];
                    let col = (vis_idx % cols) as f32;
                    let row = (vis_idx / cols) as f32;
                    let cx = box_x + col * (card_w + gap);
                    let cy = grid_y + row * (card_h + gap);
                    let hov = self.hovered == Some(SpineAction::OpenProject(proj_idx));

                    quads.push(QuadInstance::rounded_box(
                        [cx, cy, card_w, card_h],
                        if hov {
                            [theme.base_rgb[0] + 0.08, theme.base_rgb[1] + 0.085, theme.base_rgb[2] + 0.095, 0.94]
                        } else {
                            [theme.base_rgb[0] + 0.02, theme.base_rgb[1] + 0.022, theme.base_rgb[2] + 0.026, 0.84]
                        },
                        if hov {
                            [a[0], a[1], a[2], 0.65]
                        } else {
                            [1.0, 1.0, 1.0, 0.09]
                        },
                        10.0,
                        1.0,
                        0.0,
                    ));
                    texts.push(
                        TextItem::new(
                            proj.clone(),
                            cx + 16.0,
                            cy + 20.0,
                            16.0,
                            [244, 248, 252, 255],
                        )
                        .bold()
                        .bounds(card_w - 32.0, 22.0),
                    );
                    texts.push(
                        TextItem::new(agent_title.clone(), cx + 16.0, cy + 48.0, 12.0, accent_u8)
                            .mono()
                            .bounds(card_w - 32.0, 18.0),
                    );
                }
                if state.projects.len() > max_items {
                    texts.push(
                        TextItem::new(
                            format!("{}-{} / {}", start_idx + 1, end_idx, state.projects.len()),
                            room_x + room_w - 130.0,
                            panel_y + panel_h - 24.0,
                            11.5,
                            [136, 150, 166, 210],
                        )
                        .mono()
                        .align(TextAlign::Right)
                        .bounds(110.0, 16.0),
                    );
                }
            }
        }

        // 3.5 Right Studio System Pulse Rail (eliminates empty space, gives live OS feel!)
        if Self::has_right_rail(vp) {
            self.draw_system_rail(vp, state, theme, style, accent, accent_u8, &mut quads, &mut texts);
        }

        // Full-width bottom status bar for notices (never clipped on 1280x720..4K)
        if let Some(msg) = &state.notice {
            let clean_msg: String = msg.split_whitespace().collect::<Vec<_>>().join(" ");
            if !clean_msg.is_empty() {
                let nx = 24.0_f32;
                let nw = (vp[0] - 48.0).max(320.0);
                let nh = 34.0_f32;
                let ny = (vp[1] - nh - 10.0).max(0.0);
                quads.push(QuadInstance::rounded_box(
                    [nx, ny, nw, nh],
                    [
                        theme.base_rgb[0] + 0.028,
                        theme.base_rgb[1] + 0.032,
                        theme.base_rgb[2] + 0.038,
                        0.88,
                    ],
                    [1.0, 1.0, 1.0, 0.10],
                    9.0,
                    1.0,
                    0.0,
                ));
                quads.push(QuadInstance::rounded_box(
                    [nx + 12.0, ny + (nh - 6.0) * 0.5, 6.0, 6.0],
                    accent,
                    [0.0; 4],
                    3.0,
                    0.0,
                    0.0,
                ));
                texts.push(
                    TextItem::new(clean_msg, nx + 26.0, ny + 2.0, 12.0, [196, 208, 222, 240])
                        .mono()
                        .v_center()
                        .bounds((nw - 38.0).max(200.0), nh - 4.0),
                );
            }
        }

        // 4. OVERLAY LAYER (drawn strictly ABOVE all base quads & texts!)
        if self.settings_spring.value > 0.02 {
            self.draw_settings(vp, state, theme, style, &mut overlay_quads, &mut overlay_texts);
        }
        if self.tutorial_spring.value > 0.02 {
            self.draw_tutorial(vp, state, theme, style, &mut overlay_quads, &mut overlay_texts);
        }
        if self.palette_spring.value > 0.02 {
            self.draw_palette(vp, state, theme, &mut overlay_quads, &mut overlay_texts);
        }

        SceneFrame {
            surface_style_id: style.id(),
            base_color_rgb: theme.base_rgb,
            accent_rgb: theme.accent_rgb,
            pointer_norm: [
                (pointer[0] / vp[0].max(1.0)).clamp(0.0, 1.0),
                (pointer[1] / vp[1].max(1.0)).clamp(0.0, 1.0),
            ],
            quads,
            texts,
            overlay_quads,
            overlay_texts,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_top_pill(
        &self,
        x: f32,
        w: f32,
        label: &str,
        hovered: bool,
        danger: bool,
        accent_tint: bool,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let fill = if danger {
            if hovered {
                [0.85, 0.26, 0.28, 0.34]
            } else {
                [0.85, 0.26, 0.28, 0.14]
            }
        } else if accent_tint {
            if hovered {
                [accent[0], accent[1], accent[2], 0.24]
            } else {
                [accent[0], accent[1], accent[2], 0.12]
            }
        } else if hovered {
            [1.0, 1.0, 1.0, 0.12]
        } else {
            [1.0, 1.0, 1.0, 0.04]
        };
        let border = if danger {
            [0.95, 0.38, 0.40, 0.55]
        } else if accent_tint {
            [accent[0], accent[1], accent[2], 0.48]
        } else {
            [1.0, 1.0, 1.0, 0.10]
        };
        let pill_rect = [x, 22.0, w, 28.0];
        quads.push(QuadInstance::rounded_box(
            pill_rect,
            fill,
            border,
            8.0,
            1.0,
            0.0,
        ));
        texts.push(TextItem::centered_in(
            label,
            pill_rect,
            12.0,
            if danger {
                [255, 218, 218, 250]
            } else {
                [224, 234, 244, 245]
            },
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_system_rail(
        &self,
        vp: [f32; 2],
        state: &CleanOsState,
        theme: &ThemePreset,
        style: SurfaceStyle,
        accent: [f32; 4],
        accent_u8: [u8; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let rx = vp[0] - 344.0;
        let rw = 320.0;
        let l = state.ui_lang;
        let mut cy = 86.0;

        // Card 1: Live Memory Ring & CPU
        let mem_h = 152.0;
        quads.push(Self::surface_quad(
            [rx, cy, rw, mem_h],
            14.0,
            false,
            false,
            theme,
            style,
            1.0,
        ));
        texts.push(
            TextItem::new(
                tr(l, "СИСТЕМА", "SYSTEM"),
                rx + 20.0,
                cy + 16.0,
                11.0,
                [132, 146, 162, 210],
            )
            .mono()
            .bold()
            .bounds(140.0, 16.0),
        );
        texts.push(
            TextItem::new(
                if l.is_en() {
                    format!("CPU {:.0}%", state.cpu_pct)
                } else {
                    format!("ЦП {:.0}%", state.cpu_pct)
                },
                rx + rw - 110.0,
                cy + 16.0,
                11.5,
                accent_u8,
            )
            .mono()
            .align(TextAlign::Right)
            .bounds(90.0, 16.0),
        );

        let total_mb = state.total_ram_mb.max(1) as f32;
        let used_mb =
            (state.windows_bg_ram_mb + state.apps_total_ram_mb() + state.vibe_os_ram_mb) as f32;
        let used_frac = if state.total_ram_mb == 0 {
            0.02
        } else {
            (used_mb / total_mb).clamp(0.02, 1.0)
        };
        let ring_rect = [rx + 20.0, cy + 46.0, 86.0, 86.0];
        quads.push(QuadInstance::ring_arc(
            ring_rect,
            accent,
            [1.0, 1.0, 1.0, 0.10],
            used_frac,
            7.0,
        ));
        texts.push(
            TextItem::centered_in(
                if state.total_ram_mb == 0 {
                    "--".to_string()
                } else {
                    format!("{:.0}%", used_frac * 100.0)
                },
                ring_rect,
                17.0,
                [244, 248, 252, 255],
            )
            .mono()
            .bold(),
        );

        let win_gb = state.windows_bg_ram_mb as f32 / 1024.0;
        let apps_gb = state.apps_total_ram_mb() as f32 / 1024.0;
        let total_gb = total_mb / 1024.0;
        texts.push(
            TextItem::new(
                if state.total_ram_mb == 0 {
                    tr(l, "ОЗУ: ...", "RAM: ...").to_string()
                } else if l.is_en() {
                    format!("{:.1} / {:.0} GB", used_mb / 1024.0, total_gb)
                } else {
                    format!("{:.1} / {:.0} ГБ", used_mb / 1024.0, total_gb)
                },
                rx + 124.0,
                cy + 46.0,
                17.5,
                [244, 248, 252, 255],
            )
            .bold()
            .bounds(176.0, 24.0),
        );
        texts.push(
            TextItem::new(
                if l.is_en() {
                    format!("Win BG: {:.1} GB", win_gb)
                } else {
                    format!("Фон Win: {:.1} ГБ", win_gb)
                },
                rx + 124.0,
                cy + 76.0,
                12.0,
                [152, 166, 182, 230],
            )
            .mono()
            .bounds(176.0, 18.0),
        );
        texts.push(
            TextItem::new(
                if l.is_en() {
                    format!("Apps:   {:.1} GB", apps_gb)
                } else {
                    format!("Проги:   {:.1} ГБ", apps_gb)
                },
                rx + 124.0,
                cy + 96.0,
                12.0,
                accent_u8,
            )
            .mono()
            .bounds(176.0, 18.0),
        );
        texts.push(
            TextItem::new(
                if l.is_en() {
                    format!("VibeOS: {} MB", state.vibe_os_ram_mb)
                } else {
                    format!("VibeOS:  {} МБ", state.vibe_os_ram_mb)
                },
                rx + 124.0,
                cy + 116.0,
                11.5,
                [132, 146, 162, 215],
            )
            .mono()
            .bounds(176.0, 16.0),
        );

        cy += mem_h + 12.0;

        // Card 2: 50 GB VHDX Disk V:
        let disk_h = 104.0;
        quads.push(Self::surface_quad(
            [rx, cy, rw, disk_h],
            14.0,
            false,
            false,
            theme,
            style,
            1.0,
        ));
        #[cfg(windows)]
        let disk_card_title = tr(l, "ДИСК V:", "DISK V:");
        #[cfg(not(windows))]
        let disk_card_title = tr(l, "ДИСК /", "DISK /");
        texts.push(
            TextItem::new(
                disk_card_title,
                rx + 20.0,
                cy + 16.0,
                11.0,
                [132, 146, 162, 210],
            )
            .mono()
            .bold()
            .bounds(120.0, 16.0),
        );
        texts.push(
            TextItem::new(
                if state.disk_mounted {
                    tr(l, "VHDX активен", "VHDX mounted")
                } else {
                    tr(l, "Не подключён", "Not mounted")
                },
                rx + rw - 140.0,
                cy + 16.0,
                11.5,
                if state.disk_mounted {
                    accent_u8
                } else {
                    [255, 198, 98, 240]
                },
            )
            .mono()
            .align(TextAlign::Right)
            .bounds(120.0, 16.0),
        );
        texts.push(
            TextItem::new(
                if l.is_en() {
                    format!("{:.1} / {:.0} GB", state.disk_used_gb, state.disk_total_gb)
                } else {
                    format!("{:.1} / {:.0} ГБ", state.disk_used_gb, state.disk_total_gb)
                },
                rx + 20.0,
                cy + 40.0,
                19.0,
                [244, 248, 252, 255],
            )
            .bold()
            .bounds(260.0, 24.0),
        );
        let bar_w = rw - 40.0;
        quads.push(QuadInstance::rounded_box(
            [rx + 20.0, cy + 78.0, bar_w, 6.0],
            [1.0, 1.0, 1.0, 0.09],
            [0.0; 4],
            3.0,
            0.0,
            0.0,
        ));
        // Only fill progress bar when V: is actually mounted and has used space
        if state.disk_mounted && state.disk_used_gb > 0.001 {
            let disk_frac = (state.disk_used_gb / state.disk_total_gb.max(1.0)).clamp(0.01, 1.0);
            quads.push(QuadInstance::rounded_box(
                [rx + 20.0, cy + 78.0, (bar_w * disk_frac).max(8.0), 6.0],
                accent,
                [0.0; 4],
                3.0,
                0.0,
                0.0,
            ));
        }

        cy += disk_h + 12.0;

        // Card 3: Network & VPN Shield Status
        let net_h = 96.0;
        quads.push(Self::surface_quad(
            [rx, cy, rw, net_h],
            14.0,
            false,
            false,
            theme,
            style,
            1.0,
        ));
        texts.push(
            TextItem::new(
                tr(l, "СЕТЬ И ЗАЩИТА", "NETWORK"),
                rx + 20.0,
                cy + 16.0,
                11.0,
                [132, 146, 162, 210],
            )
            .mono()
            .bold()
            .bounds(140.0, 16.0),
        );
        texts.push(
            TextItem::new(
                if state.net_online {
                    tr(l, "Онлайн", "Online")
                } else {
                    tr(l, "Офлайн", "Offline")
                },
                rx + rw - 110.0,
                cy + 16.0,
                11.5,
                if state.net_online {
                    accent_u8
                } else {
                    [255, 134, 144, 240]
                },
            )
            .mono()
            .align(TextAlign::Right)
            .bounds(90.0, 16.0),
        );
        let vpn_app = &state.apps[AppId::Happ.index()];
        let (net_title, net_sub, net_col) = (
            vpn_app.title.clone(),
            if vpn_app.running {
                tr(l, "Туннель запущен", "Tunnel running").to_string()
            } else {
                tr(l, "Готов к запуску", "Ready to launch").to_string()
            },
            if vpn_app.running {
                accent_u8
            } else {
                [164, 178, 192, 230]
            },
        );
        texts.push(
            TextItem::new(net_title, rx + 20.0, cy + 40.0, 15.5, net_col)
                .bold()
                .bounds(rw - 110.0, 22.0),
        );
        texts.push(
            TextItem::new(net_sub, rx + 20.0, cy + 66.0, 12.0, [142, 156, 172, 225])
                .mono()
                .bounds(rw - 110.0, 18.0),
        );
        // Quick Wi-Fi settings pill (crucial on laptops when Explorer is disabled)
        let wifi_hov = self.hovered == Some(SpineAction::OpenWifiSettings);
        let wifi_rect = [rx + rw - 82.0, cy + 56.0, 62.0, 26.0];
        quads.push(QuadInstance::rounded_box(
            wifi_rect,
            if wifi_hov {
                [1.0, 1.0, 1.0, 0.14]
            } else {
                [1.0, 1.0, 1.0, 0.05]
            },
            [1.0, 1.0, 1.0, if wifi_hov { 0.28 } else { 0.12 }],
            7.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::centered_in("Wi-Fi", wifi_rect, 11.5, [218, 228, 238, 240]).mono(),
        );

        cy += net_h + 12.0;

        // Card 4: Compact Pro Hotkeys Reference (if vertical space permits)
        let hk_h = 152.0;
        if cy + hk_h <= vp[1] - 24.0 {
            quads.push(Self::surface_quad(
                [rx, cy, rw, hk_h],
                14.0,
                false,
                false,
                theme,
                style,
                1.0,
            ));
            texts.push(
                TextItem::new(
                    tr(l, "УПРАВЛЕНИЕ", "SHORTCUTS"),
                    rx + 20.0,
                    cy + 16.0,
                    11.0,
                    [132, 146, 162, 210],
                )
                .mono()
                .bold()
                .bounds(140.0, 16.0),
            );
            let keys = [
                ("Alt+1..5", tr(l, "Переключить роль", "Switch role")),
                ("Alt+Space", tr(l, "Палитра и терминал", "Palette & shell")),
                ("Win", tr(l, "Вернуть VibeOS", "Toggle VibeOS")),
                ("Ctrl+Alt+Shift+Bksp", tr(l, "Выход в Windows", "Exit to Windows")),
            ];
            for (idx, (combo, desc)) in keys.iter().enumerate() {
                let row_y = cy + 44.0 + idx as f32 * 25.0;
                texts.push(
                    TextItem::new(*combo, rx + 20.0, row_y, 11.0, accent_u8)
                        .mono()
                        .bounds(148.0, 18.0),
                );
                texts.push(
                    TextItem::new(*desc, rx + 172.0, row_y, 12.0, [164, 176, 190, 230])
                        .bounds(132.0, 18.0),
                );
            }
        }
    }

    fn draw_settings(
        &self,
        vp: [f32; 2],
        state: &CleanOsState,
        theme: &ThemePreset,
        style: SurfaceStyle,
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let p = self.settings_spring.value;
        let l = state.ui_lang;
        let alpha = |a: u8| -> u8 { (a as f32 * p).clamp(0.0, 255.0) as u8 };
        let a = theme.accent_rgb;
        let accent = [a[0], a[1], a[2], 1.0];
        let accent_u8 = [
            (a[0] * 255.0) as u8,
            (a[1] * 255.0) as u8,
            (a[2] * 255.0) as u8,
            alpha(255),
        ];

        // Deep opaque scrim + fully opaque modal panel so desktop text NEVER bleeds through
        quads.push(QuadInstance::rounded_box(
            [0.0, 0.0, vp[0], vp[1]],
            [0.008, 0.010, 0.014, 0.90 * p],
            [0.0; 4],
            0.0,
            0.0,
            0.0,
        ));

        let panel = Self::settings_panel_rect(vp);
        let py = panel.y - (1.0 - p) * 14.0;

        quads.push(
            QuadInstance::rounded_box(
                [panel.x, py, panel.w, panel.h],
                [
                    theme.base_rgb[0] + 0.032,
                    theme.base_rgb[1] + 0.036,
                    theme.base_rgb[2] + 0.042,
                    1.0 * p,
                ],
                [1.0, 1.0, 1.0, 0.14 * p],
                20.0,
                1.0,
                0.0,
            )
            .with_glass(if style == SurfaceStyle::Glass { 0.35 } else { 0.0 }),
        );

        texts.push(
            TextItem::new(
                tr(l, "Настройки", "Settings"),
                panel.x + 32.0,
                py + 24.0,
                24.0,
                [244, 248, 252, alpha(255)],
            )
            .bold()
            .bounds(240.0, 32.0),
        );

        // Close button
        let close_hov = self.hovered == Some(SpineAction::CloseSettings);
        let close_rect = [panel.x + panel.w - 130.0, py + 24.0, 98.0, 36.0];
        quads.push(QuadInstance::rounded_box(
            close_rect,
            if close_hov {
                [1.0, 1.0, 1.0, 0.14 * p]
            } else {
                [1.0, 1.0, 1.0, 0.05 * p]
            },
            [1.0, 1.0, 1.0, 0.14 * p],
            10.0,
            1.0,
            0.0,
        ));
        texts.push(TextItem::centered_in(
            tr(l, "Закрыть", "Close"),
            close_rect,
            13.0,
            [228, 236, 244, alpha(245)],
        ));

        // 3 Generous tabs (no text clipping!)
        let tabs = [
            (panel.x + 32.0, 176.0, tr(l, "Приложения", "Apps"), SettingsTab::Apps),
            (panel.x + 220.0, 196.0, tr(l, "Инструменты", "Dev Tools"), SettingsTab::DevTools),
            (panel.x + 428.0, 186.0, tr(l, "Внешний вид", "Appearance"), SettingsTab::Appearance),
        ];
        for (tx, tw, label, tab) in tabs {
            let active = state.settings_tab == tab;
            let hov = self.hovered == Some(SpineAction::SwitchSettingsTab(tab));
            let tab_rect = [tx, py + 72.0, tw, 38.0];
            quads.push(QuadInstance::rounded_box(
                tab_rect,
                if active {
                    [accent[0], accent[1], accent[2], 0.20 * p]
                } else if hov {
                    [1.0, 1.0, 1.0, 0.08 * p]
                } else {
                    [1.0, 1.0, 1.0, 0.03 * p]
                },
                if active {
                    [accent[0], accent[1], accent[2], 0.80 * p]
                } else {
                    [1.0, 1.0, 1.0, 0.10 * p]
                },
                10.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::centered_in(
                    label,
                    tab_rect,
                    14.0,
                    if active {
                        [246, 250, 252, alpha(255)]
                    } else {
                        [180, 194, 208, alpha(235)]
                    },
                )
                .bold(),
            );
        }

        let content_x = panel.x + 32.0;
        let content_w = panel.w - 64.0;
        let content_y = py + 134.0;

        match state.settings_tab {
            SettingsTab::Apps => {
                let row_step = ((panel.h - 156.0) / AppId::COUNT as f32).clamp(88.0, 136.0);
                let card_h = (row_step - 34.0).clamp(52.0, 70.0);
                for (slot_idx, slot) in AppId::ALL.iter().enumerate() {
                    let row_y = content_y + slot_idx as f32 * row_step;
                    let card = &state.apps[slot.index()];

                    texts.push(
                        TextItem::new(
                            role_title(*slot, l),
                            content_x,
                            row_y,
                            14.0,
                            [184, 200, 214, alpha(235)],
                        )
                        .bold()
                        .bounds(240.0, 20.0),
                    );

                    let variants = &card.variants;
                    if variants.is_empty() {
                        continue;
                    }
                    let gap = 12.0;
                    let card_w = ((content_w - gap * (variants.len() as f32 - 1.0))
                        / variants.len() as f32)
                        .clamp(112.0, 270.0);

                    for (v_idx, pill) in variants.iter().enumerate() {
                        let cx = content_x + v_idx as f32 * (card_w + gap);
                        let cy = row_y + 26.0;
                        let is_selected = pill.key == card.variant_key;
                        let hov =
                            self.hovered == Some(SpineAction::PickSettingsVariant(*slot, v_idx));

                        // Clean restrained styling: NO harsh block fill on 1st item!
                        quads.push(Self::surface_quad(
                            [cx, cy, card_w, card_h],
                            12.0,
                            hov,
                            is_selected,
                            theme,
                            style,
                            p,
                        ));

                        let dot = if pill.installing {
                            [0.98, 0.78, 0.34, p]
                        } else if pill.installed {
                            [accent[0], accent[1], accent[2], p]
                        } else {
                            [0.44, 0.76, 1.0, p]
                        };
                        let title_y = cy + (card_h * 0.14).clamp(6.0, 12.0);
                        let sub_y = cy + (card_h * 0.56).clamp(30.0, 40.0);
                        quads.push(QuadInstance::rounded_box(
                            [cx + 16.0, title_y + 8.5, 7.0, 7.0],
                            dot,
                            [0.0; 4],
                            3.5,
                            0.0,
                            0.0,
                        ));

                        texts.push(
                            TextItem::new(
                                pill.title.clone(),
                                cx + 32.0,
                                title_y,
                                15.0,
                                [242, 248, 252, alpha(255)],
                            )
                            .bold()
                            .v_center()
                            .bounds(card_w - 44.0, 24.0),
                        );

                        let sub = if pill.installing {
                            tr(l, "Установка...", "Installing...")
                        } else if is_selected && pill.installed {
                            tr(l, "Выбрано", "Selected")
                        } else if pill.installed {
                            tr(l, "Установлено", "Installed")
                        } else {
                            tr(l, "Скачать", "Install")
                        };
                        texts.push(
                            TextItem::new(
                                sub,
                                cx + 32.0,
                                sub_y,
                                12.0,
                                if is_selected {
                                    accent_u8
                                } else if pill.installed {
                                    [158, 178, 194, alpha(220)]
                                } else {
                                    [134, 196, 246, alpha(225)]
                                },
                            )
                            .bounds(card_w - 42.0, 18.0),
                        );
                    }
                }
            }
            SettingsTab::DevTools => {
                let cols = 2usize;
                let gap_x = 18.0;
                let gap_y = 16.0;
                let card_w = (content_w - gap_x) / cols as f32;
                let card_h = ((panel.h - 220.0) / 5.0).clamp(88.0, 118.0);

                for (idx, tool) in state.dev_tools.iter().take(10).enumerate() {
                    let col = (idx % cols) as f32;
                    let row = (idx / cols) as f32;
                    let cx = content_x + col * (card_w + gap_x);
                    let cy = content_y + row * (card_h + gap_y);
                    let hov = self.hovered == Some(SpineAction::InstallDevTool(idx));

                    quads.push(Self::surface_quad(
                        [cx, cy, card_w, card_h],
                        13.0,
                        hov,
                        hov,
                        theme,
                        style,
                        p,
                    ));

                    texts.push(
                        TextItem::new(
                            tool.title.clone(),
                            cx + 20.0,
                            cy + 18.0,
                            17.0,
                            [244, 248, 252, alpha(255)],
                        )
                        .bold()
                        .bounds(card_w - 165.0, 24.0),
                    );
                    texts.push(
                        TextItem::new(
                            if l.is_en() {
                                tool.subtitle_en.clone()
                            } else {
                                tool.subtitle.clone()
                            },
                            cx + 20.0,
                            cy + 48.0,
                            13.0,
                            [164, 182, 196, alpha(230)],
                        )
                        .bounds(card_w - 165.0, 20.0),
                    );

                    let (badge_txt, badge_col, badge_bg) = match &tool.state {
                        InstallState::Installed => (
                            tr(l, "Установлено", "Installed"),
                            accent_u8,
                            [accent[0], accent[1], accent[2], 0.14 * p],
                        ),
                        InstallState::Installing => (
                            tr(l, "Установка...", "Installing..."),
                            [255, 218, 128, alpha(255)],
                            [0.98, 0.76, 0.30, 0.18 * p],
                        ),
                        InstallState::Failed(_) => (
                            tr(l, "Повторить", "Retry"),
                            [255, 188, 188, alpha(255)],
                            [0.90, 0.30, 0.30, 0.20 * p],
                        ),
                        InstallState::NotInstalled => (
                            tr(l, "Скачать", "Install"),
                            [162, 216, 255, alpha(255)],
                            [0.42, 0.76, 1.0, 0.18 * p],
                        ),
                    };
                    let bw = 122.0;
                    let bx = cx + card_w - bw - 18.0;
                    let by = cy + (card_h - 34.0) * 0.5;
                    let badge_rect = [bx, by, bw, 34.0];
                    quads.push(QuadInstance::rounded_box(
                        badge_rect,
                        badge_bg,
                        [
                            badge_col[0] as f32 / 255.0,
                            badge_col[1] as f32 / 255.0,
                            badge_col[2] as f32 / 255.0,
                            0.45 * p,
                        ],
                        9.0,
                        1.0,
                        0.0,
                    ));
                    texts.push(
                        TextItem::centered_in(badge_txt, badge_rect, 12.5, badge_col).bold(),
                    );
                }
            }
            SettingsTab::Appearance => {
                // Section 1: Accent & Base Color Palette
                texts.push(
                    TextItem::new(
                        tr(l, "Цветовая палитра", "Color Palette"),
                        content_x,
                        content_y,
                        15.0,
                        [206, 220, 232, alpha(245)],
                    )
                    .bold()
                    .bounds(300.0, 22.0),
                );

                let cols = 3usize;
                let gap = 16.0;
                let sw_w = ((content_w - gap * 2.0) / 3.0).clamp(200.0, 340.0);
                let sw_h = 84.0;
                for (idx, preset) in THEME_PRESETS.iter().enumerate() {
                    let col = (idx % cols) as f32;
                    let row = (idx / cols) as f32;
                    let cx = content_x + col * (sw_w + gap);
                    let cy = content_y + 34.0 + row * (sw_h + gap);
                    let is_active = state.theme_key.eq_ignore_ascii_case(preset.key);
                    let hov = self.hovered == Some(SpineAction::PickThemeAccent(idx));

                    quads.push(Self::surface_quad(
                        [cx, cy, sw_w, sw_h],
                        13.0,
                        hov,
                        is_active,
                        theme,
                        style,
                        p,
                    ));

                    // Color swatch circle
                    quads.push(QuadInstance::rounded_box(
                        [cx + 18.0, cy + 24.0, 36.0, 36.0],
                        [preset.accent_rgb[0], preset.accent_rgb[1], preset.accent_rgb[2], p],
                        [1.0, 1.0, 1.0, 0.25 * p],
                        18.0,
                        1.0,
                        0.0,
                    ));
                    texts.push(
                        TextItem::new(
                            preset.title_for(l),
                            cx + 68.0,
                            cy + 22.0,
                            16.0,
                            [244, 248, 252, alpha(255)],
                        )
                        .bold()
                        .bounds(sw_w - 82.0, 22.0),
                    );
                    texts.push(
                        TextItem::new(
                            if is_active {
                                tr(l, "Активна", "Active")
                            } else {
                                tr(l, "Применить", "Apply")
                            },
                            cx + 68.0,
                            cy + 48.0,
                            12.0,
                            if is_active {
                                accent_u8
                            } else {
                                [154, 170, 186, alpha(220)]
                            },
                        )
                        .bounds(sw_w - 82.0, 18.0),
                    );
                }

                // Section 2: Surface Material Style (Glass / Solid / Soft)
                let style_hdr_y = content_y + 242.0;
                texts.push(
                    TextItem::new(
                        tr(l, "Вид поверхностей", "Surface Style"),
                        content_x,
                        style_hdr_y,
                        15.0,
                        [206, 220, 232, alpha(245)],
                    )
                    .bold()
                    .bounds(300.0, 22.0),
                );

                let style_y = content_y + 276.0;
                let st_w = ((content_w - gap * 2.0) / 3.0).clamp(220.0, 420.0);
                for (i, st) in SurfaceStyle::ALL.iter().enumerate() {
                    let cx = content_x + i as f32 * (st_w + gap);
                    let is_active = state.surface_style == *st;
                    let hov = self.hovered == Some(SpineAction::PickSurfaceStyle(*st));

                    // Render each card using ITS OWN preview surface style!
                    quads.push(Self::surface_quad(
                        [cx, style_y, st_w, 126.0],
                        14.0,
                        hov,
                        is_active,
                        theme,
                        *st,
                        p,
                    ));

                    texts.push(
                        TextItem::new(
                            st.title_for(l),
                            cx + 22.0,
                            style_y + 22.0,
                            18.0,
                            [244, 248, 252, alpha(255)],
                        )
                        .bold()
                        .bounds(st_w - 44.0, 26.0),
                    );
                    texts.push(
                        TextItem::new(
                            st.subtitle_for(l),
                            cx + 22.0,
                            style_y + 56.0,
                            13.0,
                            [172, 188, 202, alpha(230)],
                        )
                        .bounds(st_w - 44.0, 42.0),
                    );
                    if is_active {
                        texts.push(
                            TextItem::new(
                                tr(l, "Выбран", "Active"),
                                cx + 22.0,
                                style_y + 96.0,
                                12.0,
                                accent_u8,
                            )
                            .bold()
                            .bounds(120.0, 18.0),
                        );
                    }
                }

                // Section 3: Interface Language (English / Русский)
                let lang_hdr_y = content_y + 424.0;
                texts.push(
                    TextItem::new(
                        tr(l, "Язык интерфейса", "Interface Language"),
                        content_x,
                        lang_hdr_y,
                        15.0,
                        [206, 220, 232, alpha(245)],
                    )
                    .bold()
                    .bounds(300.0, 22.0),
                );
                let lang_y = content_y + 458.0;
                for (i, lang_opt) in UiLang::ALL.iter().enumerate() {
                    let lr = [content_x + i as f32 * 204.0, lang_y, 188.0, 46.0];
                    let is_active = state.ui_lang == *lang_opt;
                    let hov = self.hovered == Some(SpineAction::PickUiLang(*lang_opt));
                    quads.push(Self::surface_quad(
                        lr,
                        11.0,
                        hov,
                        is_active,
                        theme,
                        style,
                        p,
                    ));
                    texts.push(
                        TextItem::centered_in(
                            lang_opt.label(),
                            lr,
                            14.5,
                            if is_active {
                                accent_u8
                            } else {
                                [224, 234, 244, alpha(240)]
                            },
                        )
                        .bold(),
                    );
                }
            }
        }
    }

    fn draw_tutorial(
        &self,
        vp: [f32; 2],
        state: &CleanOsState,
        theme: &ThemePreset,
        style: SurfaceStyle,
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let p = self.tutorial_spring.value;
        let l = state.ui_lang;
        let alpha = |a: u8| -> u8 { (a as f32 * p).clamp(0.0, 255.0) as u8 };
        let a = theme.accent_rgb;
        let accent = [a[0], a[1], a[2], 1.0];
        let accent_u8 = [
            (a[0] * 255.0) as u8,
            (a[1] * 255.0) as u8,
            (a[2] * 255.0) as u8,
            alpha(255),
        ];

        quads.push(QuadInstance::rounded_box(
            [0.0, 0.0, vp[0], vp[1]],
            [0.008, 0.010, 0.014, 0.88 * p],
            [0.0; 4],
            0.0,
            0.0,
            0.0,
        ));

        let panel = Self::tutorial_panel_rect(vp);
        let py = panel.y - (1.0 - p) * 14.0;

        quads.push(
            QuadInstance::rounded_box(
                [panel.x, py, panel.w, panel.h],
                [
                    theme.base_rgb[0] + 0.036,
                    theme.base_rgb[1] + 0.040,
                    theme.base_rgb[2] + 0.048,
                    1.0 * p,
                ],
                [accent[0], accent[1], accent[2], 0.55 * p],
                18.0,
                1.0,
                0.0,
            )
            .with_glass(if style == SurfaceStyle::Glass { 0.45 } else { 0.0 }),
        );

        let steps = if l.is_en() {
            [
                (
                    "Quick Start in VibeOS",
                    "On the left are 5 core roles: AI Agent, Code Editor, Desktop AI, Browser, and VPN.\n\n• Alt+1..5 — instantly focus or launch any role.\n• Short Win tap or top-left screen corner — summon VibeOS above any window.",
                ),
                (
                    "Split Screens, V: Drive & Palette",
                    "All your projects and isolated browser profile live on the dedicated 50 GB V: drive.\n\n• Split buttons tile two apps side-by-side (65/35 or 50/50).\n• Alt+Space opens the command palette with V: file search and a built-in micro-terminal (git, cargo, npm).",
                ),
                (
                    "Settings, AI Stack & Appearance",
                    "Open Settings in the top-right bar:\n\n• Apps — swap any slot (Cursor, PyCharm, Claude, Codex, Brave, Hiddify) and install silently in 1 click.\n• Dev Tools — 1-click install for Git, Node, uv, Rust, Ollama, Figma.\n• Appearance — pick your color palette, surface material (Glass / Solid / Soft Tint), and language (EN / RU).",
                ),
                (
                    "Low-RAM Diet & Safe Recovery",
                    "In Live Mode VibeOS trims Windows background bloat and puts idle Browser & AI chat into EcoQoS.\n\n• Click \"Exit to Win\" or press Ctrl+Alt+Shift+Backspace anytime to restore standard Windows.\n• The independent vibe-watchdog process guarantees recovery even on crash.",
                ),
            ]
        } else {
            [
                (
                    "Быстрый старт в VibeOS",
                    "Слева — 5 главных ролей: ИИ-агент, Редактор кода, Десктоп ИИ, Браузер и VPN.\n\n• Alt+1..5 — мгновенно открыть или переключить нужное приложение.\n• Короткое нажатие Win или верхний левый угол экрана — вернуть VibeOS поверх любых окон.",
                ),
                (
                    "Сплит-экраны, диск V: и палитра",
                    "Все проекты и лёгкий профиль браузера живут на отдельном 50 ГБ диске V:.\n\n• Кнопки сплита ставят два окна рядом (65/35 или 50/50).\n• Alt+Space открывает палитру поиска по V: и встроенный микро-терминал (git, cargo, npm).",
                ),
                (
                    "Настройки, ИИ и внешний вид",
                    "Открой «Настройки» вверху справа:\n\n• В «Приложениях» можно заменить любой слот (Cursor, PyCharm, Claude, Codex, Brave, Hiddify) и скачать его в 1 клик.\n• В «Инструментах» — установка Git, Node, Python, Rust, Ollama.\n• Во «Внешнем виде» — выбор палитры, стиля (Стекло / Сплошной / Мягкий цвет) и языка (EN / RU).",
                ),
                (
                    "Экономия ОЗУ и безопасный выход",
                    "В боевом режиме VibeOS убирает лишний фон Windows, а неактивный браузер и чат переводит в Eco-режим.\n\n• Кнопка «В Windows» или Ctrl+Alt+Shift+Backspace в любой момент вернут обычный рабочий стол.\n• Сторожевой процесс vibe-watchdog страхует систему даже при сбое.",
                ),
            ]
        };

        let step = state.tutorial_step.min(steps.len() - 1);
        let (title, body) = steps[step];

        // Step indicator dots
        for i in 0..steps.len() {
            let active = i == step;
            quads.push(QuadInstance::rounded_box(
                [panel.x + 32.0 + i as f32 * 22.0, py + 30.0, if active { 16.0 } else { 7.0 }, 7.0],
                if active {
                    [accent[0], accent[1], accent[2], p]
                } else {
                    [1.0, 1.0, 1.0, 0.18 * p]
                },
                [0.0; 4],
                3.5,
                0.0,
                0.0,
            ));
        }

        // Skip / Close
        let skip_hov = self.hovered == Some(SpineAction::SkipTutorial);
        let tut_close_rect = [panel.x + panel.w - 116.0, py + 22.0, 84.0, 30.0];
        quads.push(QuadInstance::rounded_box(
            tut_close_rect,
            if skip_hov {
                [1.0, 1.0, 1.0, 0.14 * p]
            } else {
                [1.0, 1.0, 1.0, 0.06 * p]
            },
            [1.0, 1.0, 1.0, if skip_hov { 0.24 * p } else { 0.12 * p }],
            8.0,
            1.0,
            0.0,
        ));
        texts.push(TextItem::centered_in(
            tr(l, "Закрыть", "Close"),
            tut_close_rect,
            12.5,
            [214, 224, 234, alpha(235)],
        ));

        texts.push(
            TextItem::new(
                if l.is_en() {
                    format!("Step {} of {}", step + 1, steps.len())
                } else {
                    format!("Шаг {} из {}", step + 1, steps.len())
                },
                panel.x + 32.0,
                py + 62.0,
                12.5,
                accent_u8,
            )
            .bounds(140.0, 20.0),
        );

        texts.push(
            TextItem::new(
                title,
                panel.x + 32.0,
                py + 88.0,
                26.0,
                [246, 250, 252, alpha(255)],
            )
            .bold()
            .bounds(panel.w - 64.0, 36.0),
        );

        texts.push(
            TextItem::new(
                body,
                panel.x + 32.0,
                py + 140.0,
                15.0,
                [196, 210, 224, alpha(240)],
            )
            .bounds(panel.w - 64.0, 175.0),
        );

        let btn_y = py + panel.h - 66.0;
        if step > 0 {
            let prev_hov = self.hovered == Some(SpineAction::TutorialPrev);
            let prev_rect = [panel.x + 32.0, btn_y, 120.0, 40.0];
            quads.push(QuadInstance::rounded_box(
                prev_rect,
                if prev_hov {
                    [1.0, 1.0, 1.0, 0.12 * p]
                } else {
                    [1.0, 1.0, 1.0, 0.05 * p]
                },
                [1.0, 1.0, 1.0, 0.14 * p],
                10.0,
                1.0,
                0.0,
            ));
            texts.push(TextItem::centered_in(
                tr(l, "Назад", "Back"),
                prev_rect,
                14.0,
                [228, 236, 244, alpha(245)],
            ));
        }

        let next_act = if step >= steps.len() - 1 {
            SpineAction::CloseTutorial
        } else {
            SpineAction::TutorialNext
        };
        let next_hov = self.hovered == Some(next_act);
        let next_rect = [panel.x + panel.w - 172.0, btn_y, 140.0, 40.0];
        quads.push(QuadInstance::rounded_box(
            next_rect,
            if next_hov {
                [accent[0], accent[1], accent[2], 0.96 * p]
            } else {
                [accent[0], accent[1], accent[2], 0.86 * p]
            },
            [accent[0], accent[1], accent[2], p],
            10.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::centered_in(
                if step >= steps.len() - 1 {
                    tr(l, "Понятно", "Got it")
                } else {
                    tr(l, "Далее", "Next")
                },
                next_rect,
                14.5,
                [14, 20, 22, alpha(255)],
            )
            .bold(),
        );
    }

    fn draw_palette(
        &self,
        vp: [f32; 2],
        state: &CleanOsState,
        theme: &ThemePreset,
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let p = self.palette_spring.value;
        let a = theme.accent_rgb;
        quads.push(QuadInstance::rounded_box(
            [0.0, 0.0, vp[0], vp[1]],
            [0.008, 0.010, 0.014, 0.86 * p],
            [0.0; 4],
            0.0,
            0.0,
            0.0,
        ));

        let panel = Self::palette_panel_rect(vp);
        let px = panel.x;
        let pw = panel.w;
        let ph = panel.h;
        let py = panel.y - (1.0 - p) * 16.0;

        quads.push(QuadInstance::rounded_box(
            [px, py, pw, ph],
            [
                theme.base_rgb[0] + 0.035,
                theme.base_rgb[1] + 0.040,
                theme.base_rgb[2] + 0.048,
                1.0 * p,
            ],
            [a[0], a[1], a[2], 0.60 * p],
            16.0,
            1.0,
            0.0,
        ));

        let input_rect = [px + 18.0, py + 18.0, pw - 36.0, 48.0];
        quads.push(QuadInstance::rounded_box(
            input_rect,
            [theme.base_rgb[0], theme.base_rgb[1], theme.base_rgb[2], 0.96 * p],
            [1.0, 1.0, 1.0, 0.12 * p],
            10.0,
            1.0,
            0.0,
        ));

        let prompt = if state.palette_query.is_empty() {
            tr(
                state.ui_lang,
                "Команда (git status, cargo check) или поиск по V:",
                "Run command (git status, cargo check) or search V:",
            )
            .to_string()
        } else {
            format!("{}_", state.palette_query)
        };
        texts.push(
            TextItem::left_in(
                prompt,
                input_rect,
                16.0,
                15.0,
                if state.palette_query.is_empty() {
                    [138, 154, 170, (220.0 * p) as u8]
                } else {
                    [244, 248, 252, (255.0 * p) as u8]
                },
            )
            .mono(),
        );

        for (i, line) in state.palette_lines.iter().take(13).enumerate() {
            texts.push(
                TextItem::new(
                    line.clone(),
                    px + 26.0,
                    py + 82.0 + i as f32 * 23.0,
                    13.0,
                    [198, 216, 228, (240.0 * p) as u8],
                )
                .mono()
                .bounds(pw - 52.0, 22.0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_spine_has_five_roles_no_slash_jargon_and_valid_hitboxes() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.projects = vec!["vibe-os".into(), "site".into()];

        let boxes = shell.hitboxes(vp, &state);
        let mut app_boxes = Vec::new();
        for (hb, act) in &boxes {
            assert!(hb.x >= 0.0 && hb.y >= 0.0);
            assert!(hb.x + hb.w <= vp[0] && hb.y + hb.h <= vp[1]);
            if let SpineAction::SelectApp(id) = act {
                app_boxes.push((*id, *hb));
            }
        }
        assert_eq!(app_boxes.len(), 5);
        assert!(boxes.iter().any(|(_, a)| *a == SpineAction::ToggleSettings));
        assert!(boxes.iter().any(|(_, a)| *a == SpineAction::OpenTutorial));

        let scene = shell.build_scene(vp, [960.0, 540.0], &state);
        for t in scene.texts.iter().chain(scene.overlay_texts.iter()) {
            assert!(!t.text.contains("//"));
            assert!(!t.text.contains("LAYER 0"));
        }
    }

    #[test]
    fn test_selected_spine_card_has_zero_glow_when_not_hovered() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = CleanSpineShell::new();
        let state = CleanOsState::initial(true);

        // Pointer is in empty space -> NO card should have glowing halo (style[2] == 0.0)
        let scene = shell.build_scene(vp, [1500.0, 900.0], &state);
        for q in &scene.quads {
            assert_eq!(q.style[2], 0.0, "resting cards must not glow");
        }
    }

    #[test]
    fn test_overlay_modals_emit_to_overlay_layer_not_base_layer() {
        let vp = [1920.0_f32, 1080.0_f32];
        let mut shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.settings_open = true;

        for _ in 0..40 {
            shell.update(1.0 / 60.0, [960.0, 540.0], vp, &state);
        }
        let scene = shell.build_scene(vp, [960.0, 540.0], &state);
        assert!(!scene.overlay_quads.is_empty());
        assert!(
            scene.overlay_texts.iter().any(|t| t.text == "Внешний вид"),
            "Settings tabs must be on overlay text layer"
        );
        assert!(
            scene.overlay_texts.iter().any(|t| t.text == "Закрыть"),
            "Settings close button must be on overlay text layer"
        );
        assert!(
            !scene.texts.iter().any(|t| t.text == "Внешний вид" || t.text == "Закрыть"),
            "Settings modal text must NOT live on base desktop layer"
        );
    }

    #[test]
    fn test_settings_modal_exposes_apps_devtools_appearance_and_tutorial_without_overlaps() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.settings_open = true;

        // Tab 1: Apps
        state.settings_tab = SettingsTab::Apps;
        let variant_boxes: Vec<Hitbox> = shell
            .hitboxes(vp, &state)
            .into_iter()
            .filter_map(|(hb, a)| match a {
                SpineAction::PickSettingsVariant(_, _) => Some(hb),
                _ => None,
            })
            .collect();
        assert!(variant_boxes.len() >= 22);

        // Tab 2: DevTools
        state.settings_tab = SettingsTab::DevTools;
        let dev_boxes: Vec<Hitbox> = shell
            .hitboxes(vp, &state)
            .into_iter()
            .filter_map(|(hb, a)| match a {
                SpineAction::InstallDevTool(_) => Some(hb),
                _ => None,
            })
            .collect();
        assert_eq!(dev_boxes.len(), 10);

        // Tab 3: Appearance (6 colors + 3 surface styles)
        state.settings_tab = SettingsTab::Appearance;
        let app_boxes = shell.hitboxes(vp, &state);
        let themes: Vec<Hitbox> = app_boxes
            .iter()
            .filter_map(|(hb, a)| match a {
                SpineAction::PickThemeAccent(_) => Some(*hb),
                _ => None,
            })
            .collect();
        let styles: Vec<Hitbox> = app_boxes
            .iter()
            .filter_map(|(hb, a)| match a {
                SpineAction::PickSurfaceStyle(_) => Some(*hb),
                _ => None,
            })
            .collect();
        assert_eq!(themes.len(), 6);
        assert_eq!(styles.len(), 3);
        for i in 0..themes.len() {
            for j in (i + 1)..themes.len() {
                assert!(!themes[i].intersects(&themes[j]));
            }
        }
        for i in 0..styles.len() {
            for j in (i + 1)..styles.len() {
                assert!(!styles[i].intersects(&styles[j]));
            }
        }

        // Tutorial modal
        state.settings_open = false;
        state.tutorial_open = true;
        let tut = shell.hitboxes(vp, &state);
        assert!(tut.iter().any(|(_, a)| *a == SpineAction::TutorialNext));
    }

    #[test]
    fn test_palette_blocks_background_hitboxes_and_rail_hitboxes_stay_static() {
        let vp = [1920.0_f32, 1080.0_f32];
        let mut shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);

        let initial_boxes = shell.hitboxes(vp, &state);
        let gemini_hb_before = initial_boxes
            .iter()
            .find(|(_, a)| *a == SpineAction::SelectApp(AppId::Gemini))
            .unwrap()
            .0;

        let edge_pt = [gemini_hb_before.x + 4.0, gemini_hb_before.y + 40.0];
        for _ in 0..40 {
            shell.update(1.0 / 60.0, edge_pt, vp, &state);
        }
        assert_eq!(
            shell.action_at(edge_pt, vp, &state),
            Some(SpineAction::SelectApp(AppId::Gemini))
        );

        state.palette_open = true;
        assert!(shell.hitboxes(vp, &state).is_empty());
    }

    #[test]
    fn test_uninstalled_app_shows_download_button_and_fires_install_action() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.selected_app = AppId::Happ;
        state.apps[AppId::Happ.index()].install_state = InstallState::NotInstalled;

        let boxes = shell.hitboxes(vp, &state);
        assert!(boxes.iter().any(|(_, a)| *a == SpineAction::InstallApp(AppId::Happ)));
        let scene = shell.build_scene(vp, [960.0, 540.0], &state);
        assert!(scene.texts.iter().any(|t| t.text.contains("Скачать и установить")));
    }

    #[test]
    fn test_all_buttons_and_pills_use_exact_centered_layout() {
        let vp = [1920.0_f32, 1080.0_f32];
        let mut shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);

        // Desktop pills & action buttons
        let desktop = shell.build_scene(vp, [960.0, 540.0], &state);
        #[cfg(windows)]
        let expected_exit_ru = "В Windows";
        #[cfg(not(windows))]
        let expected_exit_ru = "Перезагрузка";
        for label in [
            "Обучение",
            "Настройки",
            "Сон",
            expected_exit_ru,
            "Открыть",
            "Команды",
            "+ Новый проект",
        ] {
            let item = desktop
                .texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("missing desktop button: {label}"));
            assert_eq!(item.align, TextAlign::Center, "button {label} must be horizontally centered");
            assert!(item.v_center, "button {label} must be vertically centered");
        }

        // Tutorial modal buttons (step 1 has Закрыть, Назад, Далее)
        state.tutorial_open = true;
        state.tutorial_step = 1;
        for _ in 0..40 {
            shell.update(1.0 / 60.0, [960.0, 540.0], vp, &state);
        }
        let tut = shell.build_scene(vp, [960.0, 540.0], &state);
        for label in ["Закрыть", "Назад", "Далее"] {
            let item = tut
                .overlay_texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("missing tutorial button: {label}"));
            assert_eq!(item.align, TextAlign::Center, "tutorial button {label} must be centered");
            assert!(item.v_center, "tutorial button {label} must be vertically centered");
        }

        // Settings modal tabs & Close button
        state.tutorial_open = false;
        state.settings_open = true;
        for _ in 0..40 {
            shell.update(1.0 / 60.0, [960.0, 540.0], vp, &state);
        }
        let set = shell.build_scene(vp, [960.0, 540.0], &state);
        for label in ["Закрыть", "Приложения", "Инструменты", "Внешний вид"] {
            let item = set
                .overlay_texts
                .iter()
                .find(|t| t.text == label)
                .unwrap_or_else(|| panic!("missing settings control: {label}"));
            assert_eq!(item.align, TextAlign::Center, "settings control {label} must be centered");
            assert!(item.v_center, "settings control {label} must be vertically centered");
        }
    }

    #[test]
    fn test_responsive_layout_never_overflows_1280x720_or_1366x768() {
        let shell = CleanSpineShell::new();
        for vp in [[1280.0_f32, 720.0], [1366.0, 768.0], [1920.0, 1080.0]] {
            let mut state = CleanOsState::initial(true);
            state.projects = (0..8).map(|i| format!("proj-{i}")).collect();

            // Desktop projects view
            for (hb, act) in shell.hitboxes(vp, &state) {
                assert!(
                    hb.x >= 0.0 && hb.y >= 0.0 && hb.x + hb.w <= vp[0] + 1.0 && hb.y + hb.h <= vp[1] + 1.0,
                    "desktop hitbox {act:?} ({hb:?}) overflows viewport {vp:?}"
                );
            }

            // Settings modal Apps tab
            state.settings_open = true;
            state.settings_tab = SettingsTab::Apps;
            let panel = CleanSpineShell::settings_panel_rect(vp);
            for (hb, act) in shell.hitboxes(vp, &state) {
                assert!(
                    hb.x >= panel.x && hb.y >= panel.y && hb.x + hb.w <= panel.x + panel.w + 1.0 && hb.y + hb.h <= panel.y + panel.h + 1.0,
                    "settings hitbox {act:?} ({hb:?}) overflows settings panel {panel:?} at {vp:?}"
                );
            }

            // Settings modal Appearance tab (including EN/RU language toggle)
            state.settings_tab = SettingsTab::Appearance;
            for (hb, act) in shell.hitboxes(vp, &state) {
                assert!(
                    hb.x >= panel.x && hb.y >= panel.y && hb.x + hb.w <= panel.x + panel.w + 1.0 && hb.y + hb.h <= panel.y + panel.h + 1.0,
                    "appearance hitbox {act:?} ({hb:?}) overflows settings panel {panel:?} at {vp:?}"
                );
            }
        }
    }

    #[test]
    fn test_english_ui_mode_translates_desktop_and_settings() {
        let vp = [1920.0_f32, 1080.0_f32];
        let mut shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.ui_lang = UiLang::En;

        let desktop = shell.build_scene(vp, [-1000.0, -1000.0], &state);
        #[cfg(windows)]
        let expected_exit = "Exit to Win";
        #[cfg(not(windows))]
        let expected_exit = "Reboot";
        for label in ["Guide", "Settings", "Sleep", expected_exit, "Open", "Commands", "+ New Project"] {
            assert!(
                desktop.texts.iter().any(|t| t.text == label),
                "missing English desktop label: {label}"
            );
        }

        state.settings_open = true;
        state.settings_tab = SettingsTab::Appearance;
        for _ in 0..40 {
            shell.update(1.0 / 60.0, [-1000.0, -1000.0], vp, &state);
        }
        let settings = shell.build_scene(vp, [-1000.0, -1000.0], &state);
        for label in ["Settings", "Apps", "Dev Tools", "Appearance", "English", "Русский"] {
            assert!(
                settings.overlay_texts.iter().any(|t| t.text == label),
                "missing English settings label: {label}"
            );
        }
    }

    #[test]
    fn test_bottom_notice_never_clips_and_flattens_newlines() {
        let vp = [1280.0_f32, 720.0_f32];
        let shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.notice = Some("Диск V: не смонтирован:\r\nошибка diskpart (код 1)".into());
        let frame = shell.build_scene(vp, [-1000.0, -1000.0], &state);
        let item = frame
            .texts
            .iter()
            .find(|t| t.text.contains("Диск V:"))
            .expect("notice item must be rendered");
        assert!(!item.text.contains('\n') && !item.text.contains('\r'));
        assert!(item.max_width >= 1000.0, "notice width too narrow: {}", item.max_width);
        assert!(item.max_height >= 28.0, "notice height too small: {}", item.max_height);
        assert!(item.y + item.max_height <= vp[1]);
    }
}
