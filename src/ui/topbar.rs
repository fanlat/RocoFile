use std::path::PathBuf;
use egui::{Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui};
use crate::config::{AppConfig, ViewMode};
use crate::ui::icons::draw_topbar_button;

pub struct TopBarAction {
    pub navigate_to: Option<PathBuf>,
    pub go_back: bool,
    pub go_forward: bool,
    pub toggle_hidden: bool,
    pub new_folder: bool,
}

pub fn render_topbar(
    ui: &mut Ui,
    config: &mut AppConfig,
    can_go_back: bool,
    can_go_forward: bool,
    search_query: &mut String,
) -> TopBarAction {
    let mut action = TopBarAction {
        navigate_to: None,
        go_back: false,
        go_forward: false,
        toggle_hidden: false,
        new_folder: false,
    };

    ui.horizontal(|ui| {
        // Back navigation button
        ui.add_enabled_ui(can_go_back, |ui| {
            let resp = draw_topbar_button(ui, "nav_back", false, "Atrás (Retroceso)");
            if resp.clicked() {
                action.go_back = true;
            }
        });

        // Forward navigation button
        ui.add_enabled_ui(can_go_forward, |ui| {
            let resp = draw_topbar_button(ui, "nav_forward", false, "Adelante");
            if resp.clicked() {
                action.go_forward = true;
            }
        });

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        // Breadcrumbs: clickable path segments
        let path = config.current_path.clone();
        let mut ancestors = Vec::new();
        let mut curr = path.as_path();
        ancestors.push(curr);
        while let Some(parent) = curr.parent() {
            ancestors.push(parent);
            curr = parent;
        }
        ancestors.reverse();

        egui::ScrollArea::horizontal()
            .id_salt("breadcrumb_scroll")
            .max_width(ui.available_width() - 320.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, p) in ancestors.iter().enumerate() {
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "/".to_string());

                        let is_last = i == ancestors.len() - 1;
                        let text = if is_last {
                            RichText::new(name).strong().color(Color32::from_rgb(100, 180, 255))
                        } else {
                            RichText::new(name).color(Color32::from_gray(180))
                        };

                        if ui.button(text).clicked() {
                            action.navigate_to = Some(p.to_path_buf());
                        }

                        if !is_last {
                            ui.label(RichText::new("›").color(Color32::from_gray(120)));
                        }
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Search input with vector magnifying glass icon & clear button
            render_search_input(ui, search_query);

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            // New folder button
            let new_folder_resp = draw_topbar_button(ui, "new_folder", false, "Nueva carpeta (Ctrl+Shift+N)");
            if new_folder_resp.clicked() {
                action.new_folder = true;
            }

            ui.add_space(2.0);

            // Hidden files toggle button
            let hidden_type = if config.show_hidden { "hidden_on" } else { "hidden_off" };
            let hidden_tip = if config.show_hidden { "Archivos ocultos: Visibles (clic para ocultar)" } else { "Archivos ocultos: Ocultos (clic para mostrar)" };
            let resp = draw_topbar_button(ui, hidden_type, config.show_hidden, hidden_tip);
            if resp.clicked() {
                config.show_hidden = !config.show_hidden;
                config.save();
                action.toggle_hidden = true;
            }

            ui.add_space(2.0);

            // View mode switchers: Columns, Grid, List
            let is_columns = config.view_mode == ViewMode::Columns;
            let is_grid = config.view_mode == ViewMode::Grid;
            let is_list = config.view_mode == ViewMode::List;

            let col_resp = draw_topbar_button(ui, "view_columns", is_columns, "Vista de Columnas (Miller Columns)");
            if col_resp.clicked() {
                config.view_mode = ViewMode::Columns;
                config.save();
            }

            let grid_resp = draw_topbar_button(ui, "view_grid", is_grid, "Vista de Cuadrícula / Iconos");
            if grid_resp.clicked() {
                config.view_mode = ViewMode::Grid;
                config.save();
            }

            let list_resp = draw_topbar_button(ui, "view_list", is_list, "Vista de Lista Detallada");
            if list_resp.clicked() {
                config.view_mode = ViewMode::List;
                config.save();
            }

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            // Icon size slider (adjusts grid icons size in real time)
            ui.add_sized(
                [90.0, 20.0],
                egui::Slider::new(&mut config.grid_icon_size, 90.0..=240.0)
                    .show_value(false)
            ).on_hover_text(format!("Tamaño de iconos: {:.0}px", config.grid_icon_size));
        });
    });

    action
}

fn render_search_input(ui: &mut Ui, search_query: &mut String) {
    let box_width = 160.0;
    let box_height = 24.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(box_width, box_height), Sense::click());

    let text_id = egui::Id::unique("topbar_search_input");
    let is_focused = ui.ctx().memory(|m| m.has_focus(text_id));

    // Outer background and border
    let bg_color = if is_focused {
        Color32::from_rgb(26, 28, 36)
    } else if resp.hovered() {
        Color32::from_rgb(24, 26, 32)
    } else {
        Color32::from_rgb(19, 21, 26)
    };

    let stroke = if is_focused {
        Stroke::new(1.2, Color32::from_rgb(90, 160, 255))
    } else if resp.hovered() {
        Stroke::new(1.0, Color32::from_white_alpha(35))
    } else {
        Stroke::new(1.0, Color32::from_white_alpha(20))
    };

    ui.painter().rect_filled(rect, CornerRadius::same(5), bg_color);
    ui.painter().rect_stroke(rect, CornerRadius::same(5), stroke, egui::StrokeKind::Inside);

    // Magnifying glass vector icon
    let icon_col = if is_focused {
        Color32::from_rgb(110, 180, 255)
    } else {
        Color32::from_gray(155)
    };
    let mc = egui::pos2(rect.left() + 12.0, rect.center().y - 0.5);
    let r = 3.6;
    ui.painter().circle_stroke(mc, r, Stroke::new(1.3, icon_col));
    let handle_start = mc + egui::vec2(2.4, 2.4);
    let handle_end = mc + egui::vec2(5.4, 5.4);
    ui.painter().line_segment([handle_start, handle_end], Stroke::new(1.6, icon_col));

    // Calculate text edit area
    let has_clear = !search_query.is_empty();
    let text_left = rect.left() + 24.0;
    let text_right = if has_clear { rect.right() - 20.0 } else { rect.right() - 6.0 };
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, rect.top() + 1.0),
        egui::pos2(text_right, rect.bottom() - 1.0),
    );

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let text_resp = child.add(
        egui::TextEdit::singleline(search_query)
            .id(text_id)
            .frame(egui::Frame::NONE)
            .hint_text("Buscar...")
            .font(egui::FontId::proportional(12.5))
            .text_color(Color32::WHITE),
    );

    if resp.clicked() && !is_focused {
        text_resp.request_focus();
    }

    // Clear button '×' if has text
    if has_clear {
        let clear_center = egui::pos2(rect.right() - 11.0, rect.center().y);
        let clear_rect = Rect::from_center_size(clear_center, egui::vec2(14.0, 14.0));
        let clear_hovered = ui.input(|i| {
            i.pointer.hover_pos().map_or(false, |p| clear_rect.contains(p))
        });

        let (x_bg, x_col) = if clear_hovered {
            (Color32::from_white_alpha(40), Color32::WHITE)
        } else {
            (Color32::from_white_alpha(15), Color32::from_gray(180))
        };
        ui.painter().circle_filled(clear_center, 6.0, x_bg);

        let d = 2.2;
        ui.painter().line_segment(
            [clear_center + egui::vec2(-d, -d), clear_center + egui::vec2(d, d)],
            Stroke::new(1.2, x_col),
        );
        ui.painter().line_segment(
            [clear_center + egui::vec2(-d, d), clear_center + egui::vec2(d, -d)],
            Stroke::new(1.2, x_col),
        );

        if ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary)) && clear_hovered {
            search_query.clear();
        }
    }
}
