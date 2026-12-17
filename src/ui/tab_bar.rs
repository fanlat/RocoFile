use std::collections::HashSet;
use std::path::{Path, PathBuf};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui};
use crate::config::{AppearanceConfig, TabIndicatorPosition, TabShape, ViewMode};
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
    pub selected_paths: HashSet<PathBuf>,
    pub selection_anchor: Option<PathBuf>,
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
            selected_paths: HashSet::new(),
            selection_anchor: None,
            search_query: String::new(),
            active_tag_filter: None,
            column_state: ColumnViewState::default(),
            view_mode,
        }
    }

    pub fn select_single(&mut self, item: FileItem) {
        self.selected_paths.clear();
        self.selected_paths.insert(item.path.clone());
        self.selection_anchor = Some(item.path.clone());
        self.selected_item = Some(item);
    }

    pub fn toggle_select(&mut self, item: FileItem, items: &[FileItem]) {
        if self.selected_paths.contains(&item.path) {
            self.selected_paths.remove(&item.path);
            if self.selected_item.as_ref().map(|s| &s.path) == Some(&item.path) {
                self.selected_item = items
                    .iter()
                    .find(|it| self.selected_paths.contains(&it.path))
                    .cloned();
            }
            if self.selected_paths.is_empty() {
                self.selection_anchor = None;
                self.selected_item = None;
            }
        } else {
            self.selected_paths.insert(item.path.clone());
            self.selection_anchor = Some(item.path.clone());
            self.selected_item = Some(item);
        }
    }

    pub fn select_range(&mut self, items: &[FileItem], target: &FileItem, additive: bool) {
        let target_idx = items.iter().position(|it| it.path == target.path);
        let anchor_path = self
            .selection_anchor
            .as_ref()
            .or_else(|| self.selected_item.as_ref().map(|s| &s.path));
        let anchor_idx = anchor_path
            .and_then(|ap| items.iter().position(|it| &it.path == ap));

        if let (Some(a), Some(t)) = (anchor_idx, target_idx) {
            if !additive {
                self.selected_paths.clear();
            }
            let (start, end) = if a <= t { (a, t) } else { (t, a) };
            for it in &items[start..=end] {
                self.selected_paths.insert(it.path.clone());
            }
            self.selected_item = Some(target.clone());
        } else {
            self.select_single(target.clone());
        }
    }

    pub fn select_all(&mut self, items: &[FileItem]) -> usize {
        self.selected_paths.clear();
        for item in items {
            self.selected_paths.insert(item.path.clone());
        }
        if items.is_empty() {
            self.selected_item = None;
            self.selection_anchor = None;
        } else {
            let keep_primary = self
                .selected_item
                .as_ref()
                .map_or(false, |s| self.selected_paths.contains(&s.path));
            if !keep_primary {
                self.selected_item = Some(items[0].clone());
            }
            if self
                .selection_anchor
                .as_ref()
                .map_or(true, |a| !self.selected_paths.contains(a))
            {
                self.selection_anchor = Some(items[0].path.clone());
            }
        }
        self.selected_paths.len()
    }

    pub fn clear_selection(&mut self) {
        self.selected_paths.clear();
        self.selected_item = None;
        self.selection_anchor = None;
    }

    pub fn is_selected(&self, path: &Path) -> bool {
        self.selected_paths.contains(path)
    }

    pub fn selected_count(&self) -> usize {
        self.selected_paths.len()
    }

    pub fn prune_selection(&mut self, valid_paths: &HashSet<PathBuf>) {
        self.selected_paths.retain(|p| valid_paths.contains(p));
        if let Some(sel) = &self.selected_item {
            if !self.selected_paths.contains(&sel.path) {
                self.selected_item = None;
            }
        }
        if let Some(anchor) = &self.selection_anchor {
            if !self.selected_paths.contains(anchor) {
                self.selection_anchor = None;
            }
        }
    }

    pub fn selected_paths_in_order(&self, visible_items: &[FileItem]) -> Vec<PathBuf> {
        let mut ordered = Vec::with_capacity(self.selected_paths.len());
        let mut seen = HashSet::with_capacity(self.selected_paths.len());

        for item in visible_items {
            if self.selected_paths.contains(&item.path) && seen.insert(item.path.clone()) {
                ordered.push(item.path.clone());
            }
        }

        // Include any selected paths not in visible_items (e.g. from deeper columns in Column view)
        let mut extras: Vec<PathBuf> = self
            .selected_paths
            .iter()
            .filter(|p| !seen.contains(*p))
            .cloned()
            .collect();
        extras.sort();
        ordered.extend(extras);

        if ordered.is_empty() {
            if let Some(sel) = &self.selected_item {
                ordered.push(sel.path.clone());
            }
        }

        ordered
    }

    pub fn title(&self) -> String {
        if let Some(tag_id) = &self.active_tag_filter {
            return format!("🏷 {}", tag_id);
        }
        let home = dirs::home_dir();
        if home.as_ref().map_or(false, |h| h == &self.path) {
            return "Inicio".to_string();
        }
        crate::fs::platform::path_display_name(&self.path)
    }
}

pub enum TabBarAction {
    Select(usize),
    Close(usize),
    NewTab,
    CloseOthers(usize),
    Duplicate(usize),
}

pub fn draw_tab_indicator(
    painter: &egui::Painter,
    tab_rect: Rect,
    corner_radius: CornerRadius,
    position: TabIndicatorPosition,
    accent: Color32,
) {
    let thickness = 2.5;
    match position {
        TabIndicatorPosition::Top => {
            let r = Rect::from_min_max(
                tab_rect.left_top(),
                Pos2::new(tab_rect.right(), tab_rect.top() + thickness),
            );
            painter.rect_filled(
                r,
                CornerRadius {
                    nw: corner_radius.nw,
                    ne: corner_radius.ne,
                    sw: 0,
                    se: 0,
                },
                accent,
            );
        }
        TabIndicatorPosition::Bottom => {
            let r = Rect::from_min_max(
                Pos2::new(tab_rect.left(), tab_rect.bottom() - thickness),
                tab_rect.right_bottom(),
            );
            painter.rect_filled(
                r,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: corner_radius.sw,
                    se: corner_radius.se,
                },
                accent,
            );
        }
        TabIndicatorPosition::Left => {
            let r = Rect::from_min_max(
                tab_rect.left_top(),
                Pos2::new(tab_rect.left() + thickness, tab_rect.bottom()),
            );
            painter.rect_filled(
                r,
                CornerRadius {
                    nw: corner_radius.nw,
                    ne: 0,
                    sw: corner_radius.sw,
                    se: 0,
                },
                accent,
            );
        }
        TabIndicatorPosition::Right => {
            let r = Rect::from_min_max(
                Pos2::new(tab_rect.right() - thickness, tab_rect.top()),
                tab_rect.right_bottom(),
            );
            painter.rect_filled(
                r,
                CornerRadius {
                    nw: 0,
                    ne: corner_radius.ne,
                    sw: 0,
                    se: corner_radius.se,
                },
                accent,
            );
        }
        TabIndicatorPosition::None => {}
    }
}

pub fn render_tab_bar(
    ui: &mut Ui,
    tabs: &[TabState],
    active_idx: usize,
    appearance: &AppearanceConfig,
) -> Option<TabBarAction> {
    let mut action = None;

    let (_, _, bar_bg_rgb, _, _) = appearance.theme_preset.palette();
    let bar_bg = Color32::from_rgb(bar_bg_rgb[0], bar_bg_rgb[1], bar_bg_rgb[2]);
    let active_tab_bg = Color32::from_rgb(
        appearance.tab_active_rgb[0],
        appearance.tab_active_rgb[1],
        appearance.tab_active_rgb[2],
    );
    let accent = Color32::from_rgb(
        appearance.accent_rgb[0],
        appearance.accent_rgb[1],
        appearance.accent_rgb[2],
    );

    let bar_height = 32.0;
    let (bar_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), bar_height),
        Sense::hover(),
    );

    // Background of tab bar
    ui.painter().rect_filled(bar_rect, CornerRadius::ZERO, bar_bg);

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
                    let is_tag_tab = tab.active_tag_filter.is_some();
                    let raw_title = tab.title();
                    let clean_title = raw_title.strip_prefix("🏷 ").unwrap_or(&raw_title);
                    let display_title = if clean_title.chars().count() > 18 {
                        let truncated: String = clean_title.chars().take(17).collect();
                        format!("{}…", truncated)
                    } else {
                        clean_title.to_string()
                    };

                    // Allocate tab rectangle
                    let tab_w = (display_title.len() as f32 * 7.5 + 46.0).clamp(96.0, 190.0);
                    let is_pill = appearance.tab_shape == TabShape::Pill;
                    let tab_h = if is_pill { bar_height - 6.0 } else { bar_height - 3.0 };
                    let (mut tab_rect, tab_resp) = ui.allocate_exact_size(
                        egui::vec2(tab_w, tab_h),
                        Sense::click(),
                    );
                    if is_pill {
                        tab_rect = tab_rect.translate(egui::vec2(0.0, 2.5));
                    }

                    let painter = ui.painter();
                    let is_hovered = tab_resp.hovered();

                    // Tab background
                    let bg_color = if is_active {
                        active_tab_bg
                    } else if is_hovered {
                        Color32::from_white_alpha(18)
                    } else {
                        Color32::TRANSPARENT
                    };

                    let r = match appearance.tab_shape {
                        TabShape::Square => 0u8,
                        TabShape::Attached | TabShape::Pill => appearance.tab_radius.clamp(0.0, 14.0).round() as u8,
                    };
                    let corner_radius = match appearance.tab_shape {
                        TabShape::Attached => CornerRadius { nw: r, ne: r, sw: 0, se: 0 },
                        TabShape::Pill => CornerRadius::same(r),
                        TabShape::Square => CornerRadius::ZERO,
                    };
                    if bg_color != Color32::TRANSPARENT {
                        painter.rect_filled(tab_rect, corner_radius, bg_color);
                    }

                    // Border / active indicator
                    if is_active {
                        painter.rect_stroke(
                            tab_rect,
                            corner_radius,
                            Stroke::new(1.0, Color32::from_white_alpha(28)),
                            egui::StrokeKind::Inside,
                        );
                        draw_tab_indicator(
                            painter,
                            tab_rect,
                            corner_radius,
                            appearance.tab_indicator,
                            accent,
                        );
                    } else if is_hovered {
                        painter.rect_stroke(
                            tab_rect,
                            corner_radius,
                            Stroke::new(1.0, Color32::from_white_alpha(14)),
                            egui::StrokeKind::Inside,
                        );
                    }

                    // Mini folder or tag icon
                    let icon_center = Pos2::new(tab_rect.left() + 14.0, tab_rect.center().y);
                    let icon_color = if is_active {
                        accent
                    } else {
                        Color32::from_gray(145)
                    };
                    if is_tag_tab {
                        painter.circle_filled(icon_center, 4.5, Color32::from_rgb(255, 165, 70));
                        painter.circle_stroke(icon_center, 4.5, Stroke::new(1.0, Color32::from_white_alpha(90)));
                    } else {
                        let f_rect = Rect::from_center_size(icon_center, egui::vec2(12.0, 9.5));
                        painter.rect_filled(f_rect, CornerRadius::same(1), icon_color);
                        let tab_flap = Rect::from_min_size(f_rect.left_top() + egui::vec2(0.0, -2.0), egui::vec2(5.0, 2.0));
                        painter.rect_filled(tab_flap, CornerRadius::same(1), icon_color);
                    }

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
