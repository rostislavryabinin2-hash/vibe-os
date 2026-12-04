use crate::config::AppId;
use crate::engine::renderer::{QuadInstance, SceneFrame, TextItem};
use crate::engine::spring::Spring;
use crate::sys::installer::{
    InstallState, default_variant_for_slot, variant_by_key, variants_for_slot,
};
use crate::ui::prototypes::Hitbox;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpineAction {
    SelectApp(AppId),
    SelectVariant(AppId, usize),
    LaunchApp(AppId),
    InstallApp(AppId),
    SplitAgyChrome,
    SplitAgyGemini,
    OpenPalette,
    OpenProject(usize),
    CreateProject,
    ToggleMute,
    SleepPc,
    RebootPc,
    ExitToWindows,
}

#[derive(Debug, Clone)]
pub struct VariantPill {
    pub key: String,
    pub title: String,
    pub installed: bool,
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
    pub apps: [SpineAppCard; 4],
    pub selected_app: AppId,
    pub cpu_pct: f32,
    pub total_ram_mb: u64,
    pub windows_bg_ram_mb: u64,
    pub vibe_os_ram_mb: u64,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_mounted: bool,
    pub volume_pct: u8,
    pub muted: bool,
    pub net_online: bool,
    pub happ_connected: bool,
    pub lang: String,
    pub time_str: String,
    pub projects: Vec<String>,
    pub notice: Option<String>,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_lines: Vec<String>,
}

impl CleanOsState {
    pub fn initial(live_mode: bool) -> Self {
        Self {
            live_mode,
            apps: [
                SpineAppCard::from_slot(AppId::Antigravity),
                SpineAppCard::from_slot(AppId::Gemini),
                SpineAppCard::from_slot(AppId::Chrome),
                SpineAppCard::from_slot(AppId::Happ),
            ],
            selected_app: AppId::Antigravity,
            cpu_pct: 0.0,
            total_ram_mb: 7915,
            windows_bg_ram_mb: 1100,
            vibe_os_ram_mb: 35,
            disk_used_gb: 0.1,
            disk_total_gb: 50.0,
            disk_mounted: false,
            volume_pct: 60,
            muted: false,
            net_online: true,
            happ_connected: false,
            lang: "RU".into(),
            time_str: "00:00".into(),
            projects: Vec::new(),
            notice: None,
            palette_open: false,
            palette_query: String::new(),
            palette_lines: vec!["Поиск проектов на V: или команды (git, cargo, npm)".into()],
        }
    }

    pub fn apps_total_ram_mb(&self) -> u64 {
        self.apps.iter().map(|a| a.ram_mb).sum()
    }
}

pub struct CleanSpineShell {
    pub hovered: Option<SpineAction>,
    rail_springs: [Spring; 4],
    palette_spring: Spring,
}

impl Default for CleanSpineShell {
    fn default() -> Self {
        Self::new()
    }
}

impl CleanSpineShell {
    const ACCENT_RGB: [f32; 3] = [0.48, 0.90, 0.76];
    const ACCENT_RGBA: [f32; 4] = [0.48, 0.90, 0.76, 1.0];

    pub fn new() -> Self {
        Self {
            hovered: None,
            rail_springs: [
                Spring::new(0.6, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
                Spring::new(0.0, 300.0, 28.0),
            ],
            palette_spring: Spring::new(0.0, 360.0, 30.0),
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
            let selected_this = state.selected_app == id;
            let target = if hovered_this {
                1.0
            } else if selected_this {
                0.6
            } else {
                0.0
            };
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

    /// Static hitboxes for left spine cards (never shifted by spring slide, preventing hover oscillation).
    fn rail_hitboxes(vp: [f32; 2]) -> [Hitbox; 4] {
        let base_x = 34.0;
        let card_w = 278.0 + 22.0;
        let card_h = 128.0;
        let gap = 16.0;
        let total_h = card_h * 4.0 + gap * 3.0;
        let start_y = ((vp[1] - total_h) * 0.5 + 20.0).max(88.0);

        let mut out = [Hitbox::new(0.0, 0.0, 0.0, 0.0); 4];
        for i in 0..4 {
            out[i] = Hitbox::new(base_x, start_y + i as f32 * (card_h + gap), card_w, card_h);
        }
        out
    }

    /// Visual boxes for rendering left spine cards with smooth spring slide.
    fn rail_boxes(&self, vp: [f32; 2]) -> [Hitbox; 4] {
        let base_x = 34.0;
        let card_w = 278.0;
        let card_h = 128.0;
        let gap = 16.0;
        let total_h = card_h * 4.0 + gap * 3.0;
        let start_y = ((vp[1] - total_h) * 0.5 + 20.0).max(88.0);

        let mut out = [Hitbox::new(0.0, 0.0, 0.0, 0.0); 4];
        for i in 0..4 {
            let slide = self.rail_springs[i].value * 22.0;
            out[i] = Hitbox::new(
                base_x + slide,
                start_y + i as f32 * (card_h + gap),
                card_w,
                card_h,
            );
        }
        out
    }

    fn variant_pill_boxes(room_x: f32, room_w: f32, count: usize) -> Vec<Hitbox> {
        if count <= 1 {
            return Vec::new();
        }
        let gap = 10.0;
        let max_w = ((room_w - gap * (count as f32 - 1.0)) / count as f32).clamp(112.0, 152.0);
        let y = 256.0;
        let h = 36.0;
        (0..count)
            .map(|i| Hitbox::new(room_x + i as f32 * (max_w + gap), y, max_w, h))
            .collect()
    }

    pub fn hitboxes(&self, vp: [f32; 2], state: &CleanOsState) -> Vec<(Hitbox, SpineAction)> {
        if state.palette_open {
            return Vec::new();
        }

        let mut list = Vec::new();

        // Top bar controls
        let y = 14.0;
        let h = 28.0;
        list.push((Hitbox::new(vp[0] - 416.0, y, 88.0, h), SpineAction::ToggleMute));
        list.push((Hitbox::new(vp[0] - 320.0, y, 66.0, h), SpineAction::SleepPc));
        list.push((Hitbox::new(vp[0] - 246.0, y, 108.0, h), SpineAction::RebootPc));
        list.push((
            Hitbox::new(vp[0] - 130.0, y, 110.0, h),
            SpineAction::ExitToWindows,
        ));

        // Left spine apps
        for (i, hb) in Self::rail_hitboxes(vp).iter().enumerate() {
            list.push((*hb, SpineAction::SelectApp(AppId::ALL[i])));
        }

        let room_x = 392.0;
        let room_w = (vp[0] - room_x - 48.0).max(480.0);
        let selected_card = &state.apps[state.selected_app.index()];

        // Variant switcher pills (for IDE slot & AI Assistant slot)
        for (idx, hb) in
            Self::variant_pill_boxes(room_x, room_w, selected_card.variants.len())
                .into_iter()
                .enumerate()
        {
            list.push((hb, SpineAction::SelectVariant(state.selected_app, idx)));
        }

        // Primary & split action buttons
        let btn_y = 316.0;
        let primary_action = match selected_card.install_state {
            InstallState::Installed => SpineAction::LaunchApp(state.selected_app),
            InstallState::NotInstalled | InstallState::Failed(_) | InstallState::Installing => {
                SpineAction::InstallApp(state.selected_app)
            }
        };
        let primary_w = match selected_card.install_state {
            InstallState::Installed => 176.0,
            _ => 228.0,
        };
        list.push((Hitbox::new(room_x, btn_y, primary_w, 50.0), primary_action));
        let off = primary_w + 14.0;
        list.push((
            Hitbox::new(room_x + off, btn_y, 224.0, 50.0),
            SpineAction::SplitAgyChrome,
        ));
        list.push((
            Hitbox::new(room_x + off + 238.0, btn_y, 224.0, 50.0),
            SpineAction::SplitAgyGemini,
        ));
        list.push((
            Hitbox::new(room_x + off + 476.0, btn_y, 194.0, 50.0),
            SpineAction::OpenPalette,
        ));

        // Projects grid
        let cols = 4usize;
        let gap = 14.0;
        let card_w = ((room_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(160.0, 320.0);
        let card_h = 104.0;
        let grid_y = 468.0;
        for idx in 0..state.projects.len().min(8) {
            let col = (idx % cols) as f32;
            let row = (idx / cols) as f32;
            list.push((
                Hitbox::new(
                    room_x + col * (card_w + gap),
                    grid_y + row * (card_h + gap),
                    card_w,
                    card_h,
                ),
                SpineAction::OpenProject(idx),
            ));
        }

        let rows_used = ((state.projects.len().min(8) + cols - 1) / cols).max(1) as f32;
        let new_y = grid_y + rows_used * (card_h + gap) + 10.0;
        list.push((
            Hitbox::new(room_x, new_y.min(vp[1] - 92.0), 210.0, 44.0),
            SpineAction::CreateProject,
        ));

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
        let accent = Self::ACCENT_RGBA;

        // 1. Clean Top Bar
        quads.push(QuadInstance::rounded_box(
            [14.0, 8.0, vp[0] - 28.0, 40.0],
            [0.055, 0.064, 0.078, 0.84],
            [1.0, 1.0, 1.0, 0.07],
            12.0,
            1.0,
            0.0,
        ));

        texts.push(
            TextItem::new("VibeOS", 32.0, 18.0, 15.0, [132, 232, 198, 255])
                .bold()
                .bounds(90.0, 24.0),
        );
        texts.push(
            TextItem::new(state.time_str.clone(), 114.0, 19.0, 14.0, [232, 240, 248, 245])
                .mono()
                .bounds(64.0, 22.0),
        );

        let win_gb = state.windows_bg_ram_mb as f32 / 1024.0;
        let apps_gb = state.apps_total_ram_mb() as f32 / 1024.0;
        let disk_label = if state.disk_mounted {
            format!(
                "Диск V: {:.1} / {:.0} ГБ",
                state.disk_used_gb, state.disk_total_gb
            )
        } else {
            "Диск V: 50 ГБ".to_string()
        };
        let summary = format!(
            "Фон {:.2} ГБ   Приложения {:.2} ГБ   ЦП {:.0}%   {}   {}   {}",
            win_gb,
            apps_gb,
            state.cpu_pct,
            disk_label,
            if state.happ_connected {
                "Happ активен"
            } else {
                "Happ выкл"
            },
            state.lang,
        );
        texts.push(
            TextItem::new(summary, 206.0, 20.0, 12.5, [176, 192, 208, 235])
                .bounds((vp[0] - 640.0).max(260.0), 22.0),
        );

        let vol_text = if state.muted {
            "Без звука".to_string()
        } else {
            format!("Звук {}%", state.volume_pct)
        };
        self.draw_top_pill(
            vp[0] - 416.0,
            88.0,
            &vol_text,
            self.hovered == Some(SpineAction::ToggleMute),
            false,
            &mut quads,
            &mut texts,
        );
        self.draw_top_pill(
            vp[0] - 320.0,
            66.0,
            "Сон",
            self.hovered == Some(SpineAction::SleepPc),
            false,
            &mut quads,
            &mut texts,
        );
        self.draw_top_pill(
            vp[0] - 246.0,
            108.0,
            "Перезагрузка",
            self.hovered == Some(SpineAction::RebootPc),
            false,
            &mut quads,
            &mut texts,
        );
        self.draw_top_pill(
            vp[0] - 130.0,
            110.0,
            "В Windows",
            self.hovered == Some(SpineAction::ExitToWindows),
            true,
            &mut quads,
            &mut texts,
        );

        // 2. Left Vertical Spine Rail
        quads.push(QuadInstance::rounded_box(
            [18.0, 72.0, 3.0, vp[1] - 116.0],
            [accent[0], accent[1], accent[2], 0.30],
            [0.0; 4],
            1.5,
            0.0,
            0.0,
        ));

        let rail_boxes = self.rail_boxes(vp);
        for (i, hb) in rail_boxes.iter().enumerate() {
            let app = &state.apps[i];
            let selected = state.selected_app == app.id;
            let h = self.rail_springs[i].value;

            quads.push(QuadInstance::rounded_box(
                [hb.x, hb.y, hb.w, hb.h],
                if selected {
                    [0.088, 0.118, 0.130, 0.94]
                } else {
                    [0.060 + h * 0.025, 0.072 + h * 0.028, 0.088 + h * 0.030, 0.88]
                },
                if selected || h > 0.25 {
                    [accent[0], accent[1], accent[2], 0.78]
                } else {
                    [1.0, 1.0, 1.0, 0.09]
                },
                16.0,
                1.1,
                if selected { 10.0 } else { 0.0 },
            ));

            let dot_col = match app.install_state {
                InstallState::NotInstalled | InstallState::Failed(_) => [0.42, 0.76, 1.0, 0.95],
                InstallState::Installing => [0.98, 0.80, 0.36, 1.0],
                InstallState::Installed => {
                    if app.eco_diet {
                        [0.98, 0.74, 0.36, 1.0]
                    } else if app.running {
                        accent
                    } else {
                        [0.42, 0.48, 0.56, 0.55]
                    }
                }
            };
            quads.push(QuadInstance::rounded_box(
                [hb.x + 20.0, hb.y + 24.0, 9.0, 9.0],
                dot_col,
                dot_col,
                4.5,
                0.0,
                if app.running
                    || matches!(
                        app.install_state,
                        InstallState::NotInstalled | InstallState::Installing
                    )
                {
                    5.0
                } else {
                    0.0
                },
            ));

            texts.push(
                TextItem::new(
                    app.title.clone(),
                    hb.x + 38.0,
                    hb.y + 18.0,
                    21.0,
                    [242, 248, 252, 255],
                )
                .bold()
                .bounds(hb.w - 52.0, 28.0),
            );

            let status_line = match &app.install_state {
                InstallState::NotInstalled => "Не установлено · Скачать".to_string(),
                InstallState::Installing => "Скачивание и установка...".to_string(),
                InstallState::Failed(_) => "Ошибка · Повторить".to_string(),
                InstallState::Installed => {
                    if app.running {
                        if app.eco_diet {
                            format!("{} МБ · Эконом-режим", app.ram_mb)
                        } else {
                            format!("{} МБ · Запущено", app.ram_mb)
                        }
                    } else {
                        "Готово к запуску".to_string()
                    }
                }
            };
            texts.push(
                TextItem::new(status_line, hb.x + 38.0, hb.y + 56.0, 13.0, [158, 178, 192, 230])
                    .bounds(hb.w - 52.0, 22.0),
            );

            let footer_tag = match app.install_state {
                InstallState::NotInstalled | InstallState::Failed(_) => app.official_host.clone(),
                InstallState::Installing => "Официальный пакет".to_string(),
                InstallState::Installed => {
                    if app.variants.len() > 1 {
                        format!("Alt+{} · {} вариантов", i + 1, app.variants.len())
                    } else {
                        format!("Alt+{}", i + 1)
                    }
                }
            };
            texts.push(
                TextItem::new(footer_tag, hb.x + 38.0, hb.y + 88.0, 11.5, [122, 218, 186, 190])
                    .mono()
                    .bounds(hb.w - 52.0, 18.0),
            );
        }

        // 3. Clean Editorial Right Room
        let room_x = 392.0;
        let room_w = (vp[0] - room_x - 48.0).max(480.0);
        let active_app = &state.apps[state.selected_app.index()];
        let ide_title = &state.apps[AppId::Antigravity.index()].title;
        let ai_title = &state.apps[AppId::Gemini.index()].title;

        texts.push(
            TextItem::new(
                active_app.title.clone(),
                room_x,
                104.0,
                56.0,
                [244, 249, 252, 255],
            )
            .bold()
            .bounds(room_w, 72.0),
        );
        texts.push(
            TextItem::new(
                active_app.description.clone(),
                room_x,
                178.0,
                17.0,
                [172, 190, 204, 240],
            )
            .bounds(room_w, 28.0),
        );

        let app_meta = match &active_app.install_state {
            InstallState::NotInstalled => format!(
                "Не установлено на этом ПК · Официальный источник: {}",
                active_app.official_host
            ),
            InstallState::Installing => format!(
                "Скачиваем и устанавливаем {} с официального источника...",
                active_app.title
            ),
            InstallState::Failed(err) => format!("Ошибка установки: {}", err),
            InstallState::Installed => {
                if active_app.running {
                    format!(
                        "Активно · {} МБ ОЗУ{}",
                        active_app.ram_mb,
                        if active_app.eco_diet {
                            " · В фоновой экономии"
                        } else {
                            ""
                        }
                    )
                } else {
                    "Установлено — нажмите «Открыть» или выберите другой инструмент ниже"
                        .to_string()
                }
            }
        };
        texts.push(
            TextItem::new(app_meta, room_x, 212.0, 13.5, [130, 224, 194, 225])
                .bounds(room_w, 22.0),
        );

        // Alternative AI / IDE Switcher Pills (for Slot 1 and Slot 2)
        if active_app.variants.len() > 1 {
            let pill_boxes = Self::variant_pill_boxes(room_x, room_w, active_app.variants.len());
            for (idx, (pill, hb)) in active_app.variants.iter().zip(pill_boxes.iter()).enumerate() {
                let is_current = pill.key == active_app.variant_key;
                let is_hovered =
                    self.hovered == Some(SpineAction::SelectVariant(state.selected_app, idx));
                quads.push(QuadInstance::rounded_box(
                    [hb.x, hb.y, hb.w, hb.h],
                    if is_current {
                        [accent[0], accent[1], accent[2], 0.18]
                    } else if is_hovered {
                        [1.0, 1.0, 1.0, 0.08]
                    } else {
                        [0.065, 0.078, 0.095, 0.85]
                    },
                    if is_current {
                        accent
                    } else if is_hovered {
                        [1.0, 1.0, 1.0, 0.24]
                    } else {
                        [1.0, 1.0, 1.0, 0.09]
                    },
                    10.0,
                    1.0,
                    0.0,
                ));

                // Status dot: mint = installed on this PC, sky-blue = available to 1-click download
                let dot = if pill.installed {
                    accent
                } else {
                    [0.42, 0.76, 1.0, 0.85]
                };
                quads.push(QuadInstance::rounded_box(
                    [hb.x + 12.0, hb.y + 14.0, 7.0, 7.0],
                    dot,
                    dot,
                    3.5,
                    0.0,
                    0.0,
                ));

                texts.push(
                    TextItem::new(
                        pill.title.clone(),
                        hb.x + 26.0,
                        hb.y + 9.0,
                        13.0,
                        if is_current {
                            [244, 250, 252, 255]
                        } else {
                            [184, 200, 214, 235]
                        },
                    )
                    .bounds(hb.w - 32.0, 20.0),
                );
            }
        }

        // Action Buttons Row
        let btn_y = 316.0;
        let (primary_action, primary_label, primary_w, primary_color) =
            match active_app.install_state {
                InstallState::Installed => (
                    SpineAction::LaunchApp(state.selected_app),
                    "Открыть",
                    176.0,
                    accent,
                ),
                InstallState::NotInstalled => (
                    SpineAction::InstallApp(state.selected_app),
                    "Скачать и установить",
                    228.0,
                    [0.42, 0.78, 1.0, 1.0],
                ),
                InstallState::Installing => (
                    SpineAction::InstallApp(state.selected_app),
                    "Устанавливается...",
                    228.0,
                    [0.96, 0.76, 0.34, 1.0],
                ),
                InstallState::Failed(_) => (
                    SpineAction::InstallApp(state.selected_app),
                    "Повторить установку",
                    228.0,
                    [0.42, 0.78, 1.0, 1.0],
                ),
            };
        let launch_hov = self.hovered == Some(primary_action);
        quads.push(QuadInstance::rounded_box(
            [room_x, btn_y, primary_w, 50.0],
            if launch_hov {
                [primary_color[0], primary_color[1], primary_color[2], 0.96]
            } else {
                [primary_color[0], primary_color[1], primary_color[2], 0.86]
            },
            primary_color,
            13.0,
            1.0,
            if launch_hov { 12.0 } else { 0.0 },
        ));
        let label_x = if primary_w > 200.0 {
            room_x + 26.0
        } else {
            room_x + 48.0
        };
        texts.push(
            TextItem::new(primary_label, label_x, btn_y + 15.0, 15.0, [12, 20, 22, 255])
                .bold()
                .bounds(primary_w - 28.0, 24.0),
        );

        let off = primary_w + 14.0;
        let split_chrome_label = format!("{} + Chrome", ide_title);
        let split_ai_label = format!("{} + {}", ide_title, ai_title);
        let secondary_buttons = [
            (
                room_x + off,
                224.0,
                split_chrome_label.as_str(),
                SpineAction::SplitAgyChrome,
            ),
            (
                room_x + off + 238.0,
                224.0,
                split_ai_label.as_str(),
                SpineAction::SplitAgyGemini,
            ),
            (
                room_x + off + 476.0,
                194.0,
                "Команды  Alt+Space",
                SpineAction::OpenPalette,
            ),
        ];
        for (bx, bw, label, act) in secondary_buttons {
            let hov = self.hovered == Some(act);
            quads.push(QuadInstance::rounded_box(
                [bx, btn_y, bw, 50.0],
                if hov {
                    [accent[0], accent[1], accent[2], 0.20]
                } else {
                    [0.075, 0.090, 0.108, 0.90]
                },
                if hov { accent } else { [1.0, 1.0, 1.0, 0.12] },
                13.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(label, bx + 20.0, btn_y + 16.0, 14.0, [232, 242, 248, 245])
                    .bounds(bw - 34.0, 22.0),
            );
        }

        // Projects Section on V:\
        texts.push(
            TextItem::new(
                format!(
                    "Проекты на диске V:   ({:.1} из {:.0} ГБ)",
                    state.disk_used_gb, state.disk_total_gb
                ),
                room_x,
                424.0,
                15.0,
                [198, 214, 226, 235],
            )
            .bold()
            .bounds(480.0, 24.0),
        );

        let cols = 4usize;
        let gap = 14.0;
        let card_w = ((room_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(160.0, 320.0);
        let card_h = 104.0;
        let grid_y = 468.0;

        if state.projects.is_empty() {
            quads.push(QuadInstance::rounded_box(
                [room_x, grid_y, room_w.min(540.0), card_h],
                [0.062, 0.074, 0.090, 0.80],
                [1.0, 1.0, 1.0, 0.08],
                14.0,
                1.0,
                0.0,
            ));
            texts.push(
                TextItem::new(
                    "На диске V:\\projects пока пусто — создайте первый проект ниже",
                    room_x + 20.0,
                    grid_y + 40.0,
                    14.0,
                    [154, 172, 188, 225],
                )
                .bounds(500.0, 24.0),
            );
        } else {
            let open_in_label = format!("Открыть в {}", ide_title);
            for (idx, proj) in state.projects.iter().take(8).enumerate() {
                let col = (idx % cols) as f32;
                let row = (idx / cols) as f32;
                let cx = room_x + col * (card_w + gap);
                let cy = grid_y + row * (card_h + gap);
                let hov = self.hovered == Some(SpineAction::OpenProject(idx));

                quads.push(QuadInstance::rounded_box(
                    [cx, cy, card_w, card_h],
                    if hov {
                        [0.090, 0.128, 0.138, 0.95]
                    } else {
                        [0.064, 0.076, 0.092, 0.88]
                    },
                    if hov { accent } else { [1.0, 1.0, 1.0, 0.09] },
                    14.0,
                    1.0,
                    0.0,
                ));
                texts.push(
                    TextItem::new(proj.clone(), cx + 18.0, cy + 24.0, 17.5, [240, 246, 252, 255])
                        .bold()
                        .bounds(card_w - 32.0, 26.0),
                );
                texts.push(
                    TextItem::new(
                        open_in_label.clone(),
                        cx + 18.0,
                        cy + 62.0,
                        12.0,
                        [134, 214, 188, 210],
                    )
                    .bounds(card_w - 32.0, 20.0),
                );
            }
        }

        let rows_used = ((state.projects.len().min(8) + cols - 1) / cols).max(1) as f32;
        let new_y = (grid_y + rows_used * (card_h + gap) + 10.0).min(vp[1] - 92.0);
        let new_hov = self.hovered == Some(SpineAction::CreateProject);
        quads.push(QuadInstance::rounded_box(
            [room_x, new_y, 210.0, 44.0],
            if new_hov {
                [accent[0], accent[1], accent[2], 0.24]
            } else {
                [accent[0], accent[1], accent[2], 0.12]
            },
            [accent[0], accent[1], accent[2], 0.65],
            11.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new(
                "+ Новый проект",
                room_x + 34.0,
                new_y + 13.0,
                14.0,
                [232, 248, 242, 255],
            )
            .bold()
            .bounds(160.0, 22.0),
        );

        let footer_msg = state.notice.as_deref().unwrap_or(
            "Win или верхний левый угол — вернуть VibeOS   ·   Ctrl+Alt+Shift+Backspace — аварийный выход в Windows",
        );
        texts.push(
            TextItem::new(footer_msg, room_x, vp[1] - 34.0, 12.0, [130, 148, 166, 205])
                .bounds(room_w, 20.0),
        );

        if self.palette_spring.value > 0.02 {
            self.draw_palette(vp, state, accent, &mut quads, &mut texts);
        }

        SceneFrame {
            backdrop_style: 2,
            accent_rgb: Self::ACCENT_RGB,
            pointer_norm: [
                (pointer[0] / vp[0].max(1.0)).clamp(0.0, 1.0),
                (pointer[1] / vp[1].max(1.0)).clamp(0.0, 1.0),
            ],
            pulse_phase: 1.0,
            quads,
            texts,
        }
    }

    fn draw_top_pill(
        &self,
        x: f32,
        w: f32,
        label: &str,
        hovered: bool,
        danger: bool,
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let fill = if danger {
            if hovered {
                [0.85, 0.26, 0.28, 0.34]
            } else {
                [0.85, 0.26, 0.28, 0.15]
            }
        } else if hovered {
            [1.0, 1.0, 1.0, 0.10]
        } else {
            [1.0, 1.0, 1.0, 0.04]
        };
        let border = if danger {
            [0.95, 0.38, 0.40, 0.55]
        } else {
            [1.0, 1.0, 1.0, 0.10]
        };
        quads.push(QuadInstance::rounded_box(
            [x, 14.0, w, 28.0],
            fill,
            border,
            8.0,
            1.0,
            0.0,
        ));
        texts.push(
            TextItem::new(
                label,
                x + 12.0,
                20.0,
                12.0,
                if danger {
                    [255, 218, 218, 250]
                } else {
                    [218, 228, 238, 240]
                },
            )
            .bounds(w - 18.0, 20.0),
        );
    }

    fn draw_palette(
        &self,
        vp: [f32; 2],
        state: &CleanOsState,
        accent: [f32; 4],
        quads: &mut Vec<QuadInstance>,
        texts: &mut Vec<TextItem>,
    ) {
        let p = self.palette_spring.value;
        quads.push(QuadInstance::rounded_box(
            [0.0, 0.0, vp[0], vp[1]],
            [0.01, 0.014, 0.018, 0.62 * p],
            [0.0; 4],
            0.0,
            0.0,
            0.0,
        ));

        let pw = 740.0_f32.min(vp[0] - 80.0);
        let ph = 400.0;
        let px = (vp[0] - pw) * 0.5;
        let py = (vp[1] * 0.20) - (1.0 - p) * 20.0;

        quads.push(QuadInstance::rounded_box(
            [px, py, pw, ph],
            [0.062, 0.074, 0.092, 0.97 * p],
            [accent[0], accent[1], accent[2], 0.65 * p],
            16.0,
            1.2,
            20.0,
        ));

        quads.push(QuadInstance::rounded_box(
            [px + 18.0, py + 18.0, pw - 36.0, 48.0],
            [0.036, 0.044, 0.056, 0.96 * p],
            [1.0, 1.0, 1.0, 0.12 * p],
            10.0,
            1.0,
            0.0,
        ));

        let prompt = if state.palette_query.is_empty() {
            "Введите команду (git status, cargo check) или имя файла на V:".to_string()
        } else {
            format!("{}_", state.palette_query)
        };
        texts.push(
            TextItem::new(
                prompt,
                px + 34.0,
                py + 32.0,
                15.0,
                if state.palette_query.is_empty() {
                    [134, 152, 168, (220.0 * p) as u8]
                } else {
                    [242, 248, 252, (255.0 * p) as u8]
                },
            )
            .mono()
            .bounds(pw - 68.0, 26.0),
        );

        for (i, line) in state.palette_lines.iter().take(13).enumerate() {
            texts.push(
                TextItem::new(
                    line.clone(),
                    px + 26.0,
                    py + 82.0 + i as f32 * 22.0,
                    13.0,
                    [194, 214, 228, (240.0 * p) as u8],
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
    fn test_clean_spine_has_no_slash_jargon_and_valid_hitboxes() {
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
        assert_eq!(app_boxes.len(), 4);

        let scene = shell.build_scene(vp, [960.0, 540.0], &state);
        for t in &scene.texts {
            assert!(
                !t.text.contains("//"),
                "clean UI must not contain decorative slashes: {}",
                t.text
            );
            assert!(
                !t.text.contains("LAYER 0"),
                "clean UI must not contain tech jargon: {}",
                t.text
            );
        }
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
            Some(SpineAction::SelectApp(AppId::Gemini)),
            "hovering left edge of card must not oscillate out of hitbox"
        );

        state.palette_open = true;
        let palette_boxes = shell.hitboxes(vp, &state);
        assert!(
            !palette_boxes
                .iter()
                .any(|(_, a)| matches!(a, SpineAction::ExitToWindows | SpineAction::RebootPc)),
            "open palette must block background hitboxes"
        );
    }

    #[test]
    fn test_uninstalled_app_shows_download_button_and_fires_install_action() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = CleanSpineShell::new();
        let mut state = CleanOsState::initial(true);
        state.selected_app = AppId::Happ;
        state.apps[AppId::Happ.index()].install_state = InstallState::NotInstalled;

        let boxes = shell.hitboxes(vp, &state);
        assert!(
            boxes
                .iter()
                .any(|(_, a)| *a == SpineAction::InstallApp(AppId::Happ)),
            "missing app must expose InstallApp hitbox"
        );
        assert!(
            !boxes
                .iter()
                .any(|(_, a)| *a == SpineAction::LaunchApp(AppId::Happ)),
            "missing app must not expose LaunchApp hitbox"
        );

        let scene = shell.build_scene(vp, [960.0, 540.0], &state);
        assert!(
            scene
                .texts
                .iter()
                .any(|t| t.text.contains("Скачать и установить")),
            "missing app must render download CTA button"
        );
        assert!(
            scene
                .texts
                .iter()
                .any(|t| t.text.contains("Не установлено · Скачать")),
            "missing app card in spine must invite downloading"
        );
    }

    #[test]
    fn test_spine_exposes_variant_switcher_pills_for_ide_and_assistant_without_overlaps() {
        let vp = [1920.0_f32, 1080.0_f32];
        let shell = CleanSpineShell::new();

        for (slot, expected_min) in [(AppId::Antigravity, 6usize), (AppId::Gemini, 5usize)] {
            let mut state = CleanOsState::initial(true);
            state.selected_app = slot;
            let pills: Vec<Hitbox> = shell
                .hitboxes(vp, &state)
                .into_iter()
                .filter_map(|(hb, act)| match act {
                    SpineAction::SelectVariant(s, _) if s == slot => Some(hb),
                    _ => None,
                })
                .collect();

            assert!(
                pills.len() >= expected_min,
                "slot {:?} must have at least {} variant pills, got {}",
                slot,
                expected_min,
                pills.len()
            );
            for i in 0..pills.len() {
                assert!(pills[i].x + pills[i].w <= vp[0]);
                for j in (i + 1)..pills.len() {
                    assert!(
                        !pills[i].intersects(&pills[j]),
                        "variant pills overlap for {:?}",
                        slot
                    );
                }
            }
        }
    }
}
