use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, TextStyle, Ui};

use crate::config::{AppConfig, AppearanceConfig, TabIndicatorPosition, TabShape, ThemePreset};
use crate::fs::entry::{FileCategory, FileItem};
use crate::ui::icons::{draw_file_icon, draw_folder_icon};
use crate::ui::system_icons::{list_available_icon_themes, SystemIconTheme};
use crate::ui::tab_bar::draw_tab_indicator;

#[derive(Clone, PartialEq)]
pub struct AppliedAppearanceState {
    preset: ThemePreset,
    accent_rgb: [u8; 3],
    ui_radius: f32,
    font_family: Option<String>,
    font_size: f32,
}

impl AppliedAppearanceState {
    fn from_config(cfg: &AppearanceConfig) -> Self {
        Self {
            preset: cfg.theme_preset,
            accent_rgb: cfg.accent_rgb,
            ui_radius: cfg.ui_radius,
            font_family: cfg.font_family.clone(),
            font_size: cfg.font_size,
        }
    }
}

/// Applies `AppearanceConfig` to `egui::Context` whenever any visual property changes.
pub fn apply_appearance_to_ctx(
    ctx: &egui::Context,
    cfg: &AppearanceConfig,
    last_applied: &mut Option<AppliedAppearanceState>,
) {
    let next = AppliedAppearanceState::from_config(cfg);
    if last_applied.as_ref() == Some(&next) {
        return;
    }

    let font_changed = last_applied
        .as_ref()
        .map_or(true, |prev| prev.font_family != cfg.font_family);

    if font_changed {
        apply_font_family(ctx, cfg.font_family.as_deref());
    }

    let (panel_rgb, win_rgb, extreme_rgb, _, _) = cfg.theme_preset.palette();
    let accent = Color32::from_rgb(cfg.accent_rgb[0], cfg.accent_rgb[1], cfg.accent_rgb[2]);
    let radius = CornerRadius::same(cfg.ui_radius.clamp(2.0, 14.0).round() as u8);
    let win_radius = CornerRadius::same((cfg.ui_radius + 4.0).clamp(6.0, 18.0).round() as u8);

    let mut visuals = egui::Visuals::dark();
    visuals.window_corner_radius = win_radius;
    visuals.menu_corner_radius = CornerRadius::same((cfg.ui_radius + 2.0).clamp(4.0, 16.0).round() as u8);
    visuals.panel_fill = Color32::from_rgb(panel_rgb[0], panel_rgb[1], panel_rgb[2]);
    visuals.window_fill = Color32::from_rgb(win_rgb[0], win_rgb[1], win_rgb[2]);
    visuals.faint_bg_color = Color32::from_rgb(
        win_rgb[0].saturating_add(8),
        win_rgb[1].saturating_add(8),
        win_rgb[2].saturating_add(8),
    );
    visuals.extreme_bg_color = Color32::from_rgb(extreme_rgb[0], extreme_rgb[1], extreme_rgb[2]);
    visuals.selection.bg_fill =
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85);
    visuals.selection.stroke = Stroke::new(1.0, accent);

    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(18));
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(12);
    visuals.widgets.inactive.bg_fill = Color32::from_white_alpha(14);
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(24);
    visuals.widgets.hovered.bg_fill = Color32::from_white_alpha(28);
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.active.weak_bg_fill = Color32::from_white_alpha(36);
    visuals.widgets.active.bg_fill = Color32::from_white_alpha(40);
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    ctx.set_visuals(visuals);

    let base = cfg.font_size.clamp(11.0, 17.0);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(base));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(base));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional((base - 2.0).max(9.5)));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(base + 4.5));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace((base - 0.5).max(10.0)));
    });

    *last_applied = Some(next);
}

fn apply_font_family(ctx: &egui::Context, family: Option<&str>) {
    let mut defs = egui::FontDefinitions::default();
    if let Some(name) = family.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(bytes) = load_system_font_bytes(name) {
            let key = format!("custom_{name}");
            defs.font_data
                .insert(key.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            if let Some(prop) = defs.families.get_mut(&egui::FontFamily::Proportional) {
                prop.insert(0, key);
            }
        }
    }
    ctx.set_fonts(defs);
}

fn is_valid_sfnt_ttf_otf(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    matches!(
        &bytes[..4],
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true"
    )
}

fn load_system_font_bytes(family: &str) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        let out = Command::new("fc-match")
            .args(["-f", "%{file}\n", family])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
        let lower = path_str.to_lowercase();
        if path_str.is_empty() || (!lower.ends_with(".ttf") && !lower.ends_with(".otf")) {
            return None;
        }
        let bytes = std::fs::read(path_str).ok()?;
        if !is_valid_sfnt_ttf_otf(&bytes) {
            return None;
        }
        Some(bytes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = family;
        None
    }
}

pub fn cached_system_fonts() -> &'static [String] {
    static FONTS: OnceLock<Vec<String>> = OnceLock::new();
    FONTS.get_or_init(|| {
        #[cfg(target_os = "linux")]
        {
            let Ok(out) = Command::new("fc-list").args([":", "file", "family"]).output() else {
                return Vec::new();
            };
            if !out.status.success() {
                return Vec::new();
            }
            let mut set = std::collections::BTreeSet::new();
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let Some((file_part, fam_part)) = line.split_once(':') else {
                    continue;
                };
                let file_lower = file_part.trim().to_lowercase();
                if !file_lower.ends_with(".ttf") && !file_lower.ends_with(".otf") {
                    continue;
                }
                if let Some(first) = fam_part.split(',').next() {
                    let trimmed = first.trim();
                    if !trimmed.is_empty() && !trimmed.starts_with('.') {
                        set.insert(trimmed.to_string());
                    }
                }
            }
            set.into_iter().collect()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Vec::new()
        }
    })
}

pub fn cached_icon_themes() -> &'static [String] {
    static THEMES: OnceLock<Vec<String>> = OnceLock::new();
    THEMES.get_or_init(list_available_icon_themes)
}

#[derive(Default)]
pub struct AppearanceModal {
    pub is_open: bool,
}

pub struct AppearanceOutcome {
    pub icon_theme_changed: bool,
}

impl AppearanceModal {
    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        config: &mut AppConfig,
        system_icons: &mut SystemIconTheme,
    ) -> AppearanceOutcome {
        let mut outcome = AppearanceOutcome {
            icon_theme_changed: false,
        };
        if !self.is_open {
            return outcome;
        }

        let mut open = self.is_open;
        let mut changed = false;

        egui::Window::new("Apariencia y Estilo")
            .id(egui::Id::unique("appearance_modal_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(580.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                // 1. Live Preview Card
                render_live_preview_card(ui, config, system_icons);
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .id_salt("appearance_controls_scroll")
                    .max_height(350.0)
                    .show(ui, |ui| {
                        // 2. Theme Preset + Accent
                        ui.label(RichText::new("Paleta y colores").strong().size(13.0));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for preset in ThemePreset::ALL {
                                let selected = config.appearance.theme_preset == preset;
                                if ui.selectable_label(selected, preset.label()).clicked() && !selected {
                                    let (_, _, _, accent, tab_active) = preset.palette();
                                    config.appearance.theme_preset = preset;
                                    config.appearance.accent_rgb = accent;
                                    config.appearance.tab_active_rgb = tab_active;
                                    changed = true;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Color de acento:");
                            if ui.color_edit_button_srgb(&mut config.appearance.accent_rgb).changed() {
                                changed = true;
                            }
                            ui.add_space(8.0);
                            for (rgb, tip) in [
                                ([53, 132, 228], "Azul GNOME"),
                                ([137, 180, 250], "Lavanda"),
                                ([166, 227, 161], "Menta"),
                                ([250, 179, 135], "Durazno"),
                                ([243, 139, 168], "Rosa"),
                                ([203, 166, 247], "Violeta"),
                            ] {
                                let (swatch_rect, swatch_resp) = ui.allocate_exact_size(
                                    egui::vec2(18.0, 18.0),
                                    Sense::click(),
                                );
                                ui.painter().circle_filled(
                                    swatch_rect.center(),
                                    7.5,
                                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                );
                                if config.appearance.accent_rgb == rgb {
                                    ui.painter().circle_stroke(
                                        swatch_rect.center(),
                                        8.5,
                                        Stroke::new(1.5, Color32::WHITE),
                                    );
                                }
                                if swatch_resp.on_hover_text(tip).clicked() {
                                    config.appearance.accent_rgb = rgb;
                                    changed = true;
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);

                        // 3. Icon Theme
                        ui.label(RichText::new("Iconos").strong().size(13.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Tema de iconos:");
                            let current_label = config
                                .icon_theme
                                .as_deref()
                                .unwrap_or("Automático (Sistema)");
                            egui::ComboBox::from_id_salt("appearance_icon_theme_combo")
                                .selected_text(current_label)
                                .width(240.0)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            config.icon_theme.is_none(),
                                            "Automático (Sistema)",
                                        )
                                        .clicked()
                                    {
                                        config.icon_theme = None;
                                        outcome.icon_theme_changed = true;
                                        changed = true;
                                    }
                                    for theme in cached_icon_themes() {
                                        let is_sel =
                                            config.icon_theme.as_deref() == Some(theme.as_str());
                                        if ui.selectable_label(is_sel, theme).clicked() {
                                            config.icon_theme = Some(theme.clone());
                                            outcome.icon_theme_changed = true;
                                            changed = true;
                                        }
                                    }
                                });
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);

                        // 4. Fonts
                        ui.label(RichText::new("Tipografía").strong().size(13.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Fuente:");
                            let font_label = config
                                .appearance
                                .font_family
                                .as_deref()
                                .unwrap_or("Predeterminada");
                            egui::ComboBox::from_id_salt("appearance_font_combo")
                                .selected_text(font_label)
                                .width(240.0)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            config.appearance.font_family.is_none(),
                                            "Predeterminada",
                                        )
                                        .clicked()
                                    {
                                        config.appearance.font_family = None;
                                        changed = true;
                                    }
                                    for font in cached_system_fonts() {
                                        let is_sel = config.appearance.font_family.as_deref()
                                            == Some(font.as_str());
                                        if ui.selectable_label(is_sel, font).clicked() {
                                            config.appearance.font_family = Some(font.clone());
                                            changed = true;
                                        }
                                    }
                                });
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Tamaño de fuente:");
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut config.appearance.font_size,
                                        11.0..=17.0,
                                    )
                                    .step_by(0.5)
                                    .suffix(" px"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);

                        // 5. Tab Style & UI Corner Radius
                        ui.label(RichText::new("Pestañas y bordes").strong().size(13.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Estilo de pestaña:");
                            for shape in TabShape::ALL {
                                let is_sel = config.appearance.tab_shape == shape;
                                if ui.selectable_label(is_sel, shape.label()).clicked() {
                                    config.appearance.tab_shape = shape;
                                    changed = true;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Línea indicadora:");
                            for pos in TabIndicatorPosition::ALL {
                                let is_sel = config.appearance.tab_indicator == pos;
                                if ui.selectable_label(is_sel, pos.label()).clicked() {
                                    config.appearance.tab_indicator = pos;
                                    changed = true;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Redondez de pestañas:");
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut config.appearance.tab_radius,
                                        0.0..=14.0,
                                    )
                                    .step_by(1.0)
                                    .suffix(" px"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Color pestaña activa:");
                            if ui
                                .color_edit_button_srgb(&mut config.appearance.tab_active_rgb)
                                .changed()
                            {
                                changed = true;
                            }
                            ui.add_space(12.0);
                            ui.label("Redondez general:");
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut config.appearance.ui_radius,
                                        2.0..=14.0,
                                    )
                                    .step_by(1.0)
                                    .suffix(" px"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                    });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if ui.button("Restablecer valores").clicked() {
                        config.appearance = AppearanceConfig::default();
                        config.icon_theme = None;
                        outcome.icon_theme_changed = true;
                        changed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Cerrar").clicked() {
                            self.is_open = false;
                        }
                    });
                });
            });

        if !open {
            self.is_open = false;
        }
        if changed {
            config.save();
        }
        outcome
    }
}

fn render_live_preview_card(
    ui: &mut Ui,
    config: &AppConfig,
    system_icons: &mut SystemIconTheme,
) {
    let app = &config.appearance;
    let (panel_rgb, win_rgb, bar_rgb, _, _) = app.theme_preset.palette();
    let panel_col = Color32::from_rgb(panel_rgb[0], panel_rgb[1], panel_rgb[2]);
    let bar_col = Color32::from_rgb(bar_rgb[0], bar_rgb[1], bar_rgb[2]);
    let win_col = Color32::from_rgb(win_rgb[0], win_rgb[1], win_rgb[2]);
    let accent = Color32::from_rgb(app.accent_rgb[0], app.accent_rgb[1], app.accent_rgb[2]);
    let tab_active = Color32::from_rgb(
        app.tab_active_rgb[0],
        app.tab_active_rgb[1],
        app.tab_active_rgb[2],
    );
    let ui_r = app.ui_radius.clamp(2.0, 14.0).round() as u8;
    let tab_r = match app.tab_shape {
        TabShape::Square => 0u8,
        _ => app.tab_radius.clamp(0.0, 14.0).round() as u8,
    };

    let card_w = ui.available_width();
    let (card_rect, _) = ui.allocate_exact_size(egui::vec2(card_w, 128.0), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(card_rect, CornerRadius::same(ui_r), panel_col);
    painter.rect_stroke(
        card_rect,
        CornerRadius::same(ui_r),
        Stroke::new(1.0, Color32::from_white_alpha(28)),
        egui::StrokeKind::Inside,
    );

    // Mini tab bar strip
    let tab_bar_rect = Rect::from_min_size(card_rect.min, egui::vec2(card_w, 28.0));
    painter.rect_filled(
        tab_bar_rect,
        CornerRadius {
            nw: ui_r,
            ne: ui_r,
            sw: 0,
            se: 0,
        },
        bar_col,
    );

    let tab_corner = match app.tab_shape {
        TabShape::Attached => CornerRadius {
            nw: tab_r,
            ne: tab_r,
            sw: 0,
            se: 0,
        },
        TabShape::Pill => CornerRadius::same(tab_r),
        TabShape::Square => CornerRadius::ZERO,
    };

    // Active tab preview
    let tab1 = Rect::from_min_size(
        tab_bar_rect.min + egui::vec2(8.0, if app.tab_shape == TabShape::Pill { 4.0 } else { 3.0 }),
        egui::vec2(115.0, if app.tab_shape == TabShape::Pill { 20.0 } else { 25.0 }),
    );
    painter.rect_filled(tab1, tab_corner, tab_active);
    draw_tab_indicator(painter, tab1, tab_corner, app.tab_indicator, accent);
    painter.text(
        tab1.center(),
        egui::Align2::CENTER_CENTER,
        "Proyectos",
        FontId::proportional((app.font_size - 1.5).max(10.0)),
        Color32::WHITE,
    );

    // Inactive tab preview
    let tab2 = Rect::from_min_size(
        tab1.right_top() + egui::vec2(6.0, 0.0),
        egui::vec2(95.0, tab1.height()),
    );
    painter.rect_filled(tab2, tab_corner, Color32::from_white_alpha(10));
    painter.text(
        tab2.center(),
        egui::Align2::CENTER_CENTER,
        "Descargas",
        FontId::proportional((app.font_size - 1.5).max(10.0)),
        Color32::from_gray(165),
    );

    // Sample folder + file icons + typography + button
    let body_top = tab_bar_rect.bottom() + 10.0;
    let folder_rect = Rect::from_min_size(
        Pos2::new(card_rect.left() + 16.0, body_top),
        egui::vec2(44.0, 44.0),
    );
    let sample_dir = FileItem {
        name: "src".to_string(),
        path: PathBuf::from("/tmp/src"),
        is_dir: true,
        _is_symlink: false,
        size: 0,
        modified: None,
        extension: String::new(),
        category: FileCategory::Other,
        is_hidden: false,
        cloud_status: crate::fs::cloud::CloudStatus::None,
    };
    if let Some(tex) = system_icons.get_file_icon(ui.ctx(), &sample_dir) {
        painter.image(
            tex.id(),
            folder_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        draw_folder_icon(painter, folder_rect);
    }

    let doc_rect = Rect::from_min_size(
        Pos2::new(folder_rect.right() + 14.0, body_top),
        egui::vec2(44.0, 44.0),
    );
    let sample_file = FileItem {
        name: "main.rs".to_string(),
        path: PathBuf::from("/tmp/main.rs"),
        is_dir: false,
        _is_symlink: false,
        size: 1024,
        modified: None,
        extension: "rs".to_string(),
        category: FileCategory::Text,
        is_hidden: false,
        cloud_status: crate::fs::cloud::CloudStatus::None,
    };
    if let Some(tex) = system_icons.get_file_icon(ui.ctx(), &sample_file) {
        painter.image(
            tex.id(),
            doc_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        draw_file_icon(painter, doc_rect, &sample_file);
    }

    // Selected card pill + sample button
    let text_x = doc_rect.right() + 18.0;
    let sel_rect = Rect::from_min_size(
        Pos2::new(text_x, body_top + 2.0),
        egui::vec2(210.0, 42.0),
    );
    painter.rect_filled(
        sel_rect,
        CornerRadius::same(ui_r),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 45),
    );
    painter.rect_stroke(
        sel_rect,
        CornerRadius::same(ui_r),
        Stroke::new(1.0, accent),
        egui::StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(sel_rect.left() + 10.0, sel_rect.top() + 14.0),
        egui::Align2::LEFT_CENTER,
        "Vista previa de tipografía",
        FontId::proportional(app.font_size),
        Color32::WHITE,
    );
    painter.text(
        Pos2::new(sel_rect.left() + 10.0, sel_rect.top() + 30.0),
        egui::Align2::LEFT_CENTER,
        format!(
            "{} · {:.1}px",
            app.font_family.as_deref().unwrap_or("Predeterminada"),
            app.font_size
        ),
        FontId::proportional((app.font_size - 2.0).max(9.5)),
        Color32::from_gray(190),
    );

    let btn_rect = Rect::from_min_size(
        Pos2::new(card_rect.right() - 102.0, body_top + 10.0),
        egui::vec2(86.0, 28.0),
    );
    painter.rect_filled(btn_rect, CornerRadius::same(ui_r), win_col);
    painter.rect_filled(
        btn_rect,
        CornerRadius::same(ui_r),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 200),
    );
    painter.text(
        btn_rect.center(),
        egui::Align2::CENTER_CENTER,
        "Botón",
        FontId::proportional((app.font_size - 0.5).max(10.0)),
        Color32::WHITE,
    );

    painter.text(
        Pos2::new(card_rect.left() + 16.0, card_rect.bottom() - 14.0),
        egui::Align2::LEFT_CENTER,
        format!("Vista previa · Iconos: {}", system_icons.theme_name),
        FontId::proportional(11.0),
        Color32::from_gray(155),
    );
}
