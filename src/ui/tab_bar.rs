use std::path::{Path, PathBuf};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui};
use crate::config::ViewMode;
use crate::fs::entry::FileItem;
use crate::ui::views::ColumnViewState;

#[derive(Clone, Debug)]
pub struct TabState {
    pub id: u64,
    pub path: PathBuf,
    pub history_back: Vec<PathBuf>,
    pub history_forward: Vec<PathBuf>,
    pub current_items: Vec<FileItem>,
    pub selected_item: Option<FileItem>,
    pub search_query: String,
    pub active_tag_filter: Option<String>,
    pub column_state: ColumnViewState,
    pub view_mode: ViewMode,
}

impl TabState {
    pub fn new(id: u64, path: PathBuf, view_mode: ViewMode) -> Self {
        Self {
            id,
            path,
            history_back: Vec::new(),
            history_forward: Vec::new(),
            current_items: Vec::new(),
            selected_item: None,
            search_query: String::new(),
            active_tag_filter: None,
            column_state: ColumnViewState::default(),
            view_mode,
        }
    }

    pub fn title(&self) -> String {
        if let Some(tag_id) = &self.active_tag_filter {
            return format!("🏷 {}", tag_id);
        }
        let home = dirs::home_dir();
        if home.as_ref().map_or(false, |h| h == &self.path) {
            return "Inicio".to_string();
        }
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| {
                if self.path == Path::new("/") {
                    "/".to_string()
                } else {
                    "Carpeta".to_string()
                }
            })
    }
}

pub enum TabBarAction {
    Select(usize),
    Close(usize),
    NewTab,
    CloseOthers(usize),
    Duplicate(usize),
}

pub fn render_tab_bar(
    ui: &mut Ui,
    tabs: &[TabState],
    active_idx: usize,
) -> Option<TabBarAction> {
    let mut action = None;

    let bar_height = 30.0;
    let (bar_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), bar_height),
        Sense::hover(),
    );

    // Background of tab bar
    ui.painter().rect_filled(bar_rect, CornerRadius::ZERO, Color32::from_rgb(17, 18, 22));

    // Bottom separator line across entire width
    ui.painter().line_segment(
        [
            Pos2::new(bar_rect.left(), bar_rect.bottom() - 1.0),
            Pos2::new(bar_rect.right(), bar_rect.bottom() - 1.0),
        ],
        Stroke::new(1.0, Color32::from_white_alpha(18)),
    );

    // Child UI constrained inside bar_rect for tab buttons and + button
    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar_rect));

    egui::ScrollArea::horizontal()
        .id_salt("tab_bar_scroll")
        .show(&mut child_ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);
                ui.add_space(4.0);

                for (idx, tab) in tabs.iter().enumerate() {
                    let is_active = idx == active_idx;
                    let title = tab.title();
                    let display_title = if title.chars().count() > 18 {
                        let truncated: String = title.chars().take(17).collect();
                        format!("{}…", truncated)
                    } else {
                        title.clone()
                    };

                    // Allocate tab rectangle
                    let tab_w = (display_title.len() as f32 * 7.5 + 46.0).clamp(96.0, 190.0);
                    let tab_h = bar_height - 3.0;
                    let (tab_rect, tab_resp) = ui.allocate_exact_size(
                        egui::vec2(tab_w, tab_h),
                        Sense::click(),
                    );

                    let painter = ui.painter();
                    let is_hovered = tab_resp.hovered();

                    // Tab background
                    let bg_color = if is_active {
                        Color32::from_rgb(28, 30, 38)
                    } else if is_hovered {
                        Color32::from_rgb(23, 25, 31)
                    } else {
                        Color32::from_rgb(18, 19, 24)
                    };

                    let corner_radius = CornerRadius {
                        nw: 5,
                        ne: 5,
                        sw: 0,
                        se: 0,
                    };
                    painter.rect_filled(tab_rect, corner_radius, bg_color);

                    // Border / stroke
                    if is_active {
                        painter.rect_stroke(
                            tab_rect,
                            corner_radius,
                            Stroke::new(1.0, Color32::from_white_alpha(32)),
                            egui::StrokeKind::Inside,
                        );
                        // Top accent active indicator (macOS Finder / modern blue line)
                        let accent_rect = Rect::from_min_max(
                            tab_rect.left_top(),
                            Pos2::new(tab_rect.right(), tab_rect.top() + 2.0),
                        );
                        painter.rect_filled(accent_rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, Color32::from_rgb(70, 150, 250));
                    } else if is_hovered {
                        painter.rect_stroke(
                            tab_rect,
                            corner_radius,
                            Stroke::new(1.0, Color32::from_white_alpha(15)),
                            egui::StrokeKind::Inside,
                        );
                    }

                    // Mini folder icon
                    let icon_center = Pos2::new(tab_rect.left() + 14.0, tab_rect.center().y);
                    let icon_color = if is_active {
                        Color32::from_rgb(110, 175, 255)
                    } else {
                        Color32::from_gray(140)
                    };
                    let f_rect = Rect::from_center_size(icon_center, egui::vec2(12.0, 9.5));
                    painter.rect_filled(f_rect, CornerRadius::same(1), icon_color);
                    let tab_flap = Rect::from_min_size(f_rect.left_top() + egui::vec2(0.0, -2.0), egui::vec2(5.0, 2.0));
                    painter.rect_filled(tab_flap, CornerRadius::same(1), icon_color);

                    // Tab title text
                    let text_color = if is_active {
                        Color32::WHITE
                    } else if is_hovered {
                        Color32::from_gray(210)
                    } else {
                        Color32::from_gray(150)
                    };
                    let text_pos = Pos2::new(tab_rect.left() + 24.0, tab_rect.center().y);
                    let font_id = if is_active {
                        egui::FontId::proportional(12.0)
                    } else {
                        egui::FontId::proportional(11.5)
                    };
                    painter.text(text_pos, egui::Align2::LEFT_CENTER, display_title, font_id, text_color);

                    // Close button `×` on right of tab
                    let close_center = Pos2::new(tab_rect.right() - 12.0, tab_rect.center().y);
                    let close_rect = Rect::from_center_size(close_center, egui::vec2(14.0, 14.0));
                    let close_hovered = ui.input(|i| {
                        i.pointer.hover_pos().map_or(false, |pos| close_rect.contains(pos))
                    });

                    // Draw close '×' if active, or if tab is hovered, or if there is > 1 tab
                    if is_active || is_hovered || tabs.len() > 1 {
                        let (close_bg, x_color) = if close_hovered {
                            (Color32::from_rgba_unmultiplied(230, 60, 60, 190), Color32::WHITE)
                        } else if is_active {
                            (Color32::from_white_alpha(15), Color32::from_gray(190))
                        } else {
                            (Color32::TRANSPARENT, Color32::from_gray(130))
                        };

                        if close_bg != Color32::TRANSPARENT {
                            painter.circle_filled(close_center, 6.5, close_bg);
                        }

                        let d = 2.5;
                        painter.line_segment(
                            [close_center + egui::vec2(-d, -d), close_center + egui::vec2(d, d)],
                            Stroke::new(1.3, x_color),
                        );
                        painter.line_segment(
                            [close_center + egui::vec2(-d, d), close_center + egui::vec2(d, -d)],
                            Stroke::new(1.3, x_color),
                        );
                    }

                    // Interaction Handling
                    if ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary)) && close_hovered {
                        action = Some(TabBarAction::Close(idx));
                    } else if tab_resp.clicked() {
                        action = Some(TabBarAction::Select(idx));
                    } else if tab_resp.middle_clicked() {
                        action = Some(TabBarAction::Close(idx));
                    }

                    // Right click context menu on tab
                    tab_resp.context_menu(|ui| {
                        ui.set_width(170.0);
                        if ui.button("Cerrar pestaña (Ctrl+W)").clicked() {
                            action = Some(TabBarAction::Close(idx));
                            ui.close();
                        }
                        if tabs.len() > 1 {
                            if ui.button("Cerrar otras pestañas").clicked() {
                                action = Some(TabBarAction::CloseOthers(idx));
                                ui.close();
                            }
                        }
                        if ui.button("Duplicar pestaña").clicked() {
                            action = Some(TabBarAction::Duplicate(idx));
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Nueva pestaña (Ctrl+T)").clicked() {
                            action = Some(TabBarAction::NewTab);
                            ui.close();
                        }
                    });

                    tab_resp.on_hover_text(format!(
                        "{}\n(Clic para activar | Clic central o × para cerrar)",
                        tab.path.display()
                    ));
                }

                // Plus '+' button for new tab
                let (plus_rect, plus_resp) = ui.allocate_exact_size(
                    egui::vec2(26.0, bar_height - 6.0),
                    Sense::click(),
                );
                let is_plus_hover = plus_resp.hovered();
                let plus_bg = if is_plus_hover {
                    Color32::from_white_alpha(35)
                } else {
                    Color32::from_white_alpha(15)
                };
                ui.painter().rect_filled(plus_rect, CornerRadius::same(5), plus_bg);

                let pc = plus_rect.center();
                let stroke_color = if is_plus_hover { Color32::WHITE } else { Color32::from_gray(180) };
                let pd = 4.0;
                ui.painter().line_segment([pc + egui::vec2(-pd, 0.0), pc + egui::vec2(pd, 0.0)], Stroke::new(1.6, stroke_color));
                ui.painter().line_segment([pc + egui::vec2(0.0, -pd), pc + egui::vec2(0.0, pd)], Stroke::new(1.6, stroke_color));

                if plus_resp.clicked() {
                    action = Some(TabBarAction::NewTab);
                }
                plus_resp.on_hover_text("Nueva pestaña (Ctrl+T)");
            });
        });

    action
}
