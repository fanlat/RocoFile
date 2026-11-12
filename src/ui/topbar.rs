use std::path::PathBuf;
use egui::{Color32, RichText, Ui};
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
            // Search input
            ui.add_sized(
                [140.0, 24.0],
                egui::TextEdit::singleline(search_query).hint_text("🔍 Buscar..."),
            );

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
