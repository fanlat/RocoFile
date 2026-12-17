use std::path::PathBuf;
use egui::{Color32, CornerRadius, Id, Pos2, Rect, RichText, Sense, Stroke, Ui};
use crate::config::{AppConfig, SortBy, ViewMode};
use crate::fs::cloud::cloud_provider_label;
use crate::fs::drives::DriveItem;
use crate::ui::icons::{
    draw_small_arrow, draw_sort_criterion_icon, draw_sort_direction_icon, draw_topbar_button,
};
use crate::ui::views::DragPayloadPaths;

pub struct TopBarAction {
    pub navigate_to: Option<PathBuf>,
    pub open_in_new_tab: Option<PathBuf>,
    pub copy_path: Option<PathBuf>,
    pub go_back: bool,
    pub go_forward: bool,
    pub toggle_hidden: bool,
    pub toggle_favorite: bool,
    pub new_folder: bool,
    pub sort_changed: bool,
    pub open_appearance: bool,
    pub move_items: Option<(Vec<PathBuf>, PathBuf)>,
    pub cloud_free_current_folder: bool,
    pub cloud_keep_current_folder: bool,
}

/// Width threshold below which the topbar adapts from a single row to two clean rows
/// so path breadcrumbs, view icons, menu button, and search never overlap.
pub const TOPBAR_COMPACT_BREAKPOINT: f32 = 720.0;

/// Given the pixel width of each breadcrumb segment (from root to current folder),
/// separator width between segments, overflow-pill width, and total available width,
/// returns `(first_visible_index, has_hidden_prefix)` prioritizing the **tail** (deepest
/// folders) so the current folder is always shown instead of `/` > `home` > ...
pub fn compute_visible_breadcrumb_start(
    segment_widths: &[f32],
    sep_width: f32,
    overflow_width: f32,
    max_width: f32,
) -> (usize, bool) {
    let n = segment_widths.len();
    if n == 0 {
        return (0, false);
    }

    let total_all: f32 =
        segment_widths.iter().sum::<f32>() + sep_width * (n.saturating_sub(1) as f32);
    if total_all <= max_width {
        return (0, false);
    }

    let avail = (max_width - overflow_width).max(0.0);
    let mut used = segment_widths[n - 1];
    let mut start = n - 1;

    while start > 0 {
        let candidate = used + sep_width + segment_widths[start - 1];
        if candidate <= avail {
            used = candidate;
            start -= 1;
        } else {
            break;
        }
    }

    (start, start > 0)
}

/// Left-truncates a label with a leading `…` so the **end** of the name stays visible.
fn left_truncate_name(name: &str, max_chars: usize) -> String {
    let char_count = name.chars().count();
    if char_count <= max_chars || max_chars <= 2 {
        return name.to_string();
    }
    let keep = max_chars - 1;
    let suffix: String = name.chars().skip(char_count - keep).collect();
    format!("…{}", suffix)
}

pub fn render_topbar(
    ui: &mut Ui,
    config: &mut AppConfig,
    can_go_back: bool,
    can_go_forward: bool,
    search_query: &mut String,
    cloud_drives: &[DriveItem],
) -> TopBarAction {
    let mut action = TopBarAction {
        navigate_to: None,
        open_in_new_tab: None,
        copy_path: None,
        go_back: false,
        go_forward: false,
        toggle_hidden: false,
        toggle_favorite: false,
        new_folder: false,
        sort_changed: false,
        open_appearance: false,
        move_items: None,
        cloud_free_current_folder: false,
        cloud_keep_current_folder: false,
    };

    let total_width = ui.available_width();
    let is_compact = total_width < TOPBAR_COMPACT_BREAKPOINT;

    if !is_compact {
        // Clean GNOME Files style single-row headerbar
        let search_w = if total_width >= 960.0 { 175.0 } else { 140.0 };
        let nav_reserved = 84.0;
        let right_reserved = search_w + 165.0;
        let breadcrumb_w = (total_width - nav_reserved - right_reserved).max(120.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            render_nav_buttons(ui, can_go_back, can_go_forward, &mut action);
            ui.add_space(2.0);
            render_breadcrumbs(ui, config, breadcrumb_w, &mut action);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                render_gnome_menu_button(ui, config, cloud_drives, &mut action);
                render_view_buttons_rtl(ui, config);
                ui.add_space(4.0);
                render_search_input(ui, search_query, search_w);
            });
        });
    } else {
        // Adaptive 2-row compact layout for narrow / tiled windows
        let search_w = (total_width * 0.32).clamp(110.0, 165.0);
        let nav_reserved = 84.0;
        let breadcrumb_w = (total_width - nav_reserved - search_w - 22.0).max(80.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            render_nav_buttons(ui, can_go_back, can_go_forward, &mut action);
            ui.add_space(2.0);
            render_breadcrumbs(ui, config, breadcrumb_w, &mut action);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                render_search_input(ui, search_query, search_w);
            });
        });

        ui.add_space(5.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            render_view_buttons_ltr(ui, config);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                render_gnome_menu_button(ui, config, cloud_drives, &mut action);
            });
        });
    }

    action
}

fn render_nav_buttons(
    ui: &mut Ui,
    can_go_back: bool,
    can_go_forward: bool,
    action: &mut TopBarAction,
) {
    ui.add_enabled_ui(can_go_back, |ui| {
        let resp = draw_topbar_button(ui, "nav_back", false, "Atrás (Alt+←)");
        if resp.clicked() {
            action.go_back = true;
        }
    });

    ui.add_enabled_ui(can_go_forward, |ui| {
        let resp = draw_topbar_button(ui, "nav_forward", false, "Adelante (Alt+→)");
        if resp.clicked() {
            action.go_forward = true;
        }
    });
}

fn render_breadcrumbs(
    ui: &mut Ui,
    config: &AppConfig,
    max_width: f32,
    action: &mut TopBarAction,
) {
    let path = config.current_path.clone();
    let mut ancestors: Vec<PathBuf> = Vec::new();
    let mut curr = path.as_path();
    ancestors.push(curr.to_path_buf());
    while let Some(parent) = curr.parent() {
        ancestors.push(parent.to_path_buf());
        curr = parent;
    }
    ancestors.reverse();

    let names: Vec<String> = ancestors
        .iter()
        .map(|p| crate::fs::platform::path_display_name(p))
        .collect();

    // Measure exact rendered width of each breadcrumb pill
    let font_id = egui::FontId::proportional(13.0);
    let seg_widths: Vec<f32> = names
        .iter()
        .map(|name| {
            let galley = ui
                .painter()
                .layout_no_wrap(name.clone(), font_id.clone(), Color32::WHITE);
            galley.size().x + 14.0
        })
        .collect();

    let sep_w = 14.0;
    let tree_trigger_w = 30.0; // "…" / path-tree pill width + spacing
    let (start_idx, has_hidden) =
        compute_visible_breadcrumb_start(&seg_widths, sep_w, tree_trigger_w + sep_w, max_width);

    // Compute whether a partial suffix of the immediately preceding hidden folder fits
    // (e.g. "…tavo › Descargas › carpetaXXX") when there is comfortable spare width.
    let mut partial_parent: Option<(usize, String)> = None;
    if has_hidden && start_idx > 0 {
        let shown_w: f32 = seg_widths[start_idx..].iter().sum::<f32>()
            + sep_w * ((ancestors.len() - start_idx).saturating_sub(1) as f32);
        let leftover = max_width - (tree_trigger_w + sep_w + shown_w);
        if leftover >= 64.0 {
            let parent_name = &names[start_idx - 1];
            let max_chars = ((leftover - 22.0) / 7.5).floor() as usize;
            if max_chars >= 4 {
                let truncated = left_truncate_name(parent_name, max_chars.min(12));
                partial_parent = Some((start_idx - 1, truncated));
            }
        }
    }

    let popup_open_id = Id::unique("topbar_path_tree_open");
    let popup_rect_id = Id::unique("topbar_path_tree_rect");
    let mut is_popup_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(popup_open_id).unwrap_or(false));
    let mut bar_rect = Rect::NOTHING;
    let mut trigger_hovered = false;

    let bar_resp = ui.allocate_ui_with_layout(
        egui::vec2(max_width, 26.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            bar_rect = ui.max_rect();
            ui.set_clip_rect(bar_rect);
            ui.spacing_mut().item_spacing.x = 3.0;

            // Leftmost path-tree trigger pill:
            // Shows "…" when leading segments are collapsed, or a subtle tree/chevron pill otherwise.
            let pill_w = if has_hidden { 28.0 } else { 22.0 };
            let (pill_rect, pill_resp) =
                ui.allocate_exact_size(egui::vec2(pill_w, 22.0), Sense::click());
            let pill_active = pill_resp.hovered() || is_popup_open;
            let pill_bg = if pill_active {
                Color32::from_rgba_unmultiplied(60, 120, 220, 65)
            } else if has_hidden {
                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 7)
            };
            let pill_stroke = if pill_active {
                Stroke::new(1.0, Color32::from_rgb(100, 180, 255))
            } else {
                Stroke::new(1.0, Color32::from_white_alpha(20))
            };
            ui.painter().rect_filled(pill_rect, 4.0, pill_bg);
            ui.painter().rect_stroke(
                pill_rect,
                4.0,
                pill_stroke,
                egui::StrokeKind::Inside,
            );

            let icon_col = if pill_active {
                Color32::from_rgb(130, 195, 255)
            } else {
                Color32::from_gray(190)
            };
            if has_hidden {
                ui.painter().text(
                    pill_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "…",
                    egui::FontId::proportional(14.0),
                    icon_col,
                );
            } else {
                // Crisp mini tree icon (vertical stem + 2 branches)
                let c = pill_rect.center();
                let s = Stroke::new(1.3, icon_col);
                ui.painter()
                    .line_segment([c + egui::vec2(-3.5, -4.5), c + egui::vec2(-3.5, 4.0)], s);
                ui.painter()
                    .line_segment([c + egui::vec2(-3.5, -1.0), c + egui::vec2(3.5, -1.0)], s);
                ui.painter()
                    .line_segment([c + egui::vec2(-3.5, 4.0), c + egui::vec2(3.5, 4.0)], s);
            }

            if pill_resp.hovered()
                || pill_resp.dnd_hover_payload::<DragPayloadPaths>().is_some()
            {
                trigger_hovered = true;
            }
            if pill_resp.clicked() {
                is_popup_open = !is_popup_open;
            }

            if has_hidden {
                ui.label(RichText::new("›").color(Color32::from_gray(115)));
            }

            // Optional left-truncated suffix of the parent right before visible segments (e.g. "…tavo")
            if let Some((p_idx, label)) = &partial_parent {
                let p = &ancestors[*p_idx];
                let resp = render_breadcrumb_segment(ui, label, p, false, &names[*p_idx], action);
                if resp.hovered() {
                    trigger_hovered = true;
                }
                ui.label(RichText::new("›").color(Color32::from_gray(115)));
            }

            // Visible trailing segments up to current folder
            let avail_for_last = (bar_rect.right() - ui.cursor().left() - 4.0).max(40.0);
            for idx in start_idx..ancestors.len() {
                let p = &ancestors[idx];
                let is_last = idx == ancestors.len() - 1;
                let full_name = &names[idx];

                let display_name = if is_last && seg_widths[idx] > avail_for_last {
                    let max_chars = ((avail_for_last - 14.0) / 7.5).floor().max(4.0) as usize;
                    left_truncate_name(full_name, max_chars)
                } else {
                    full_name.clone()
                };

                let resp = render_breadcrumb_segment(ui, &display_name, p, is_last, full_name, action);
                if is_last && has_hidden && resp.hovered() {
                    // Hovering the truncated path also keeps the path tree accessible
                }
                if !is_last {
                    ui.label(RichText::new("›").color(Color32::from_gray(115)));
                }
            }
        },
    );

    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let hovered_bar = pointer_pos.map_or(false, |pos| bar_rect.contains(pos));

    // Open the path tree popup immediately when hovering the "…"/tree pill or the truncated path bar
    if trigger_hovered || (has_hidden && hovered_bar) {
        is_popup_open = true;
    }

    // Keep open while pointer is over the bar, the popup, or the small bridge between them
    let prev_popup_rect = ui
        .ctx()
        .data(|d| d.get_temp::<Rect>(popup_rect_id))
        .unwrap_or(Rect::NOTHING);

    if is_popup_open {
        let in_keep_zone = pointer_pos.map_or(false, |pos| {
            let expanded_bar = bar_rect.expand2(egui::vec2(4.0, 8.0));
            let expanded_pop = if prev_popup_rect != Rect::NOTHING {
                prev_popup_rect.expand2(egui::vec2(6.0, 8.0))
            } else {
                expanded_bar
            };
            let bridge = Rect::from_min_max(
                Pos2::new(
                    expanded_bar.left().min(expanded_pop.left()),
                    expanded_bar.top(),
                ),
                Pos2::new(
                    expanded_bar.right().max(expanded_pop.right()),
                    expanded_pop.bottom().max(expanded_bar.bottom() + 12.0),
                ),
            );
            expanded_bar.contains(pos) || expanded_pop.contains(pos) || bridge.contains(pos)
        });

        if !in_keep_zone && !trigger_hovered && prev_popup_rect != Rect::NOTHING {
            is_popup_open = false;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            is_popup_open = false;
        }
    }

    let _ = bar_resp;

    if is_popup_open {
        let popup_pos = Pos2::new(bar_rect.left(), bar_rect.bottom() + 4.0);
        let area_resp = egui::Area::new(Id::unique("topbar_path_tree_popup"))
            .fixed_pos(popup_pos)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style())
                    .fill(Color32::from_rgb(24, 26, 33))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(36)))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 14,
                        spread: 2,
                        color: Color32::from_black_alpha(165),
                    })
                    .show(ui, |ui| {
                        ui.set_min_width(240.0);
                        ui.set_max_width(420.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("ÁRBOL DE LA RUTA")
                                    .size(10.5)
                                    .strong()
                                    .color(Color32::from_gray(135)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Copiar ruta")
                                                .size(10.5)
                                                .color(Color32::from_rgb(120, 190, 255)),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    action.copy_path = Some(path.clone());
                                    is_popup_open = false;
                                }
                            });
                        });
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);

                        egui::ScrollArea::vertical()
                            .id_salt("path_tree_popup_scroll")
                            .max_height(300.0)
                            .show(ui, |ui| {
                                for (depth, (anc_path, anc_name)) in
                                    ancestors.iter().zip(names.iter()).enumerate()
                                {
                                    let is_current = depth == ancestors.len() - 1;
                                    let indent = (depth as f32 * 14.0).min(168.0);
                                    let row_w = ui.available_width().max(220.0);
                                    let (row_rect, row_resp) = ui.allocate_exact_size(
                                        egui::vec2(row_w, 24.0),
                                        Sense::click(),
                                    );

                                    let is_drop = !is_current
                                        && row_resp
                                            .dnd_hover_payload::<DragPayloadPaths>()
                                            .map_or(false, |src| {
                                                src.0.iter().any(|sp| {
                                                    sp != anc_path
                                                        && sp.parent() != Some(anc_path.as_path())
                                                })
                                            });

                                    if is_drop {
                                        ui.painter().rect_filled(
                                            row_rect,
                                            4.0,
                                            Color32::from_rgba_unmultiplied(50, 180, 100, 70),
                                        );
                                        ui.painter().rect_stroke(
                                            row_rect,
                                            4.0,
                                            Stroke::new(1.5, Color32::from_rgb(80, 220, 120)),
                                            egui::StrokeKind::Inside,
                                        );
                                    } else if is_current {
                                        ui.painter().rect_filled(
                                            row_rect,
                                            4.0,
                                            Color32::from_rgba_unmultiplied(60, 120, 220, 55),
                                        );
                                    } else if row_resp.hovered() {
                                        ui.painter().rect_filled(
                                            row_rect,
                                            4.0,
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                                        );
                                    }

                                    // Draw crisp tree connector "└─" for child levels
                                    let base_x = row_rect.left() + 6.0 + indent;
                                    if depth > 0 {
                                        let branch_x = base_x - 8.0;
                                        let branch_stroke =
                                            Stroke::new(1.1, Color32::from_white_alpha(55));
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(branch_x, row_rect.top()),
                                                Pos2::new(branch_x, row_rect.center().y),
                                            ],
                                            branch_stroke,
                                        );
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(branch_x, row_rect.center().y),
                                                Pos2::new(base_x - 1.0, row_rect.center().y),
                                            ],
                                            branch_stroke,
                                        );
                                    }

                                    // Mini folder icon
                                    let folder_c = Pos2::new(base_x + 7.0, row_rect.center().y);
                                    let f_col = if is_current {
                                        Color32::from_rgb(100, 180, 255)
                                    } else {
                                        Color32::from_rgb(75, 145, 225)
                                    };
                                    let f_rect =
                                        Rect::from_center_size(folder_c, egui::vec2(12.0, 9.0));
                                    ui.painter().rect_filled(f_rect, 1.5, f_col);
                                    let f_tab = Rect::from_min_size(
                                        f_rect.left_top() + egui::vec2(0.0, -2.0),
                                        egui::vec2(5.0, 2.0),
                                    );
                                    ui.painter().rect_filled(f_tab, 1.0, f_col);

                                    let label_col = if is_current {
                                        Color32::from_rgb(130, 200, 255)
                                    } else if row_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_gray(215)
                                    };

                                    ui.painter().text(
                                        Pos2::new(base_x + 18.0, row_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        anc_name,
                                        egui::FontId::proportional(12.5),
                                        label_col,
                                    );

                                    if !is_current {
                                        if let Some(src) =
                                            row_resp.dnd_release_payload::<DragPayloadPaths>()
                                        {
                                            let valid_sources: Vec<PathBuf> = src
                                                .0
                                                .iter()
                                                .filter(|sp| {
                                                    *sp != anc_path
                                                        && sp.parent() != Some(anc_path.as_path())
                                                })
                                                .cloned()
                                                .collect();
                                            if !valid_sources.is_empty() {
                                                action.move_items =
                                                    Some((valid_sources, anc_path.clone()));
                                                is_popup_open = false;
                                            }
                                        }
                                    }

                                    if row_resp.clicked() {
                                        action.navigate_to = Some(anc_path.clone());
                                        is_popup_open = false;
                                    } else if row_resp.middle_clicked() {
                                        action.open_in_new_tab = Some(anc_path.clone());
                                        is_popup_open = false;
                                    }
                                }
                            });
                    });
            });

        ui.ctx()
            .data_mut(|d| d.insert_temp(popup_rect_id, area_resp.response.rect));
    } else {
        ui.ctx()
            .data_mut(|d| d.insert_temp(popup_rect_id, Rect::NOTHING));
    }

    ui.ctx()
        .data_mut(|d| d.insert_temp(popup_open_id, is_popup_open));
}

fn render_breadcrumb_segment(
    ui: &mut Ui,
    display_label: &str,
    path: &PathBuf,
    is_last: bool,
    full_name: &str,
    action: &mut TopBarAction,
) -> egui::Response {
    let text = if is_last {
        RichText::new(display_label)
            .strong()
            .color(Color32::from_rgb(100, 180, 255))
    } else {
        RichText::new(display_label).color(Color32::from_gray(185))
    };

    let btn_resp = ui.button(text);
    let is_drop_target = !is_last
        && btn_resp
            .dnd_hover_payload::<DragPayloadPaths>()
            .map_or(false, |src| {
                src.0
                    .iter()
                    .any(|sp| sp != path && sp.parent() != Some(path.as_path()))
            });
    if is_drop_target {
        ui.painter().rect_filled(
            btn_resp.rect,
            4.0,
            Color32::from_rgba_unmultiplied(50, 180, 100, 70),
        );
        ui.painter().rect_stroke(
            btn_resp.rect,
            4.0,
            Stroke::new(1.5, Color32::from_rgb(80, 220, 120)),
            egui::StrokeKind::Inside,
        );
    }
    if !is_last {
        if let Some(src) = btn_resp.dnd_release_payload::<DragPayloadPaths>() {
            let valid_sources: Vec<PathBuf> = src
                .0
                .iter()
                .filter(|sp| *sp != path && sp.parent() != Some(path.as_path()))
                .cloned()
                .collect();
            if !valid_sources.is_empty() {
                action.move_items = Some((valid_sources, path.clone()));
            }
        }
    }
    if btn_resp.clicked() {
        action.navigate_to = Some(path.clone());
    } else if btn_resp.middle_clicked() {
        action.open_in_new_tab = Some(path.clone());
    }

    if display_label != full_name {
        btn_resp.clone().on_hover_text(path.display().to_string());
    }

    btn_resp
}

fn render_view_buttons_rtl(ui: &mut Ui, config: &mut AppConfig) {
    let is_columns = config.view_mode == ViewMode::Columns;
    let is_grid = config.view_mode == ViewMode::Grid;
    let is_list = config.view_mode == ViewMode::List;

    if draw_topbar_button(ui, "view_columns", is_columns, "Vista de Columnas (Miller Columns)").clicked() {
        config.view_mode = ViewMode::Columns;
        config.save();
    }
    if draw_topbar_button(ui, "view_grid", is_grid, "Vista de Cuadrícula / Iconos").clicked() {
        config.view_mode = ViewMode::Grid;
        config.save();
    }
    if draw_topbar_button(ui, "view_list", is_list, "Vista de Lista Detallada").clicked() {
        config.view_mode = ViewMode::List;
        config.save();
    }
}

fn render_view_buttons_ltr(ui: &mut Ui, config: &mut AppConfig) {
    let is_list = config.view_mode == ViewMode::List;
    let is_grid = config.view_mode == ViewMode::Grid;
    let is_columns = config.view_mode == ViewMode::Columns;

    if draw_topbar_button(ui, "view_list", is_list, "Vista de Lista Detallada").clicked() {
        config.view_mode = ViewMode::List;
        config.save();
    }
    if draw_topbar_button(ui, "view_grid", is_grid, "Vista de Cuadrícula / Iconos").clicked() {
        config.view_mode = ViewMode::Grid;
        config.save();
    }
    if draw_topbar_button(ui, "view_columns", is_columns, "Vista de Columnas (Miller Columns)").clicked() {
        config.view_mode = ViewMode::Columns;
        config.save();
    }
}

fn render_menu_action_row(
    ui: &mut Ui,
    label: &str,
    shortcut: &str,
    active: bool,
) -> egui::Response {
    let width = ui.available_width().max(220.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 28.0), Sense::click());
    let painter = ui.painter();

    if active {
        painter.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(53, 132, 228, 55));
    } else if resp.hovered() {
        painter.rect_filled(rect, 6.0, Color32::from_white_alpha(20));
    }

    let text_col = if active {
        Color32::from_rgb(138, 194, 255)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(228)
    };

    painter.text(
        egui::pos2(rect.left() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        text_col,
    );

    if !shortcut.is_empty() {
        painter.text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            shortcut,
            egui::FontId::proportional(11.0),
            Color32::from_gray(145),
        );
    }

    resp
}

fn render_gnome_menu_button(
    ui: &mut Ui,
    config: &mut AppConfig,
    cloud_drives: &[DriveItem],
    action: &mut TopBarAction,
) {
    let popup_id = ui.make_persistent_id("topbar_gnome_menu_popup");
    let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let resp = draw_topbar_button(ui, "menu", is_open, "Menú principal");

    egui::Popup::menu(&resp)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(235.0);
            ui.spacing_mut().item_spacing.y = 2.0;

            if render_menu_action_row(ui, "Nueva carpeta", "Ctrl+Shift+N", false).clicked() {
                action.new_folder = true;
                ui.close();
            }

            let is_fav = config.favorites.contains(&config.current_path);
            let fav_label = if is_fav {
                "Quitar de Favoritos"
            } else {
                "Añadir a Favoritos"
            };
            if render_menu_action_row(ui, fav_label, "", is_fav).clicked() {
                action.toggle_favorite = true;
                ui.close();
            }

            let hidden_label = if config.show_hidden {
                "✓  Mostrar archivos ocultos"
            } else {
                "Mostrar archivos ocultos"
            };
            if render_menu_action_row(ui, hidden_label, "Ctrl+H", config.show_hidden).clicked() {
                config.show_hidden = !config.show_hidden;
                config.save();
                action.toggle_hidden = true;
                ui.close();
            }

            if let Some(provider) = cloud_provider_label(&config.current_path, cloud_drives) {
                ui.add_space(2.0);
                ui.separator();
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("NUBE ({})", provider.to_uppercase()))
                            .size(10.5)
                            .strong()
                            .color(Color32::from_rgb(100, 190, 255)),
                    );
                });
                if render_menu_action_row(ui, "Limpiar carpeta (enviar a la nube)", "", false).clicked() {
                    action.cloud_free_current_folder = true;
                    ui.close();
                }
                if render_menu_action_row(ui, "Mantener carpeta en este dispositivo", "", false).clicked() {
                    action.cloud_keep_current_folder = true;
                    ui.close();
                }
            }

            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);

            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Tamaño de iconos")
                        .size(12.0)
                        .color(Color32::from_gray(185)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{:.0}px", config.grid_icon_size))
                            .size(11.5)
                            .color(Color32::from_gray(145)),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().slider_width = 205.0;
                if ui
                    .add(egui::Slider::new(&mut config.grid_icon_size, 90.0..=240.0).show_value(false))
                    .changed()
                {
                    config.save();
                }
            });

            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);

            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("ORDENAR POR")
                        .size(10.5)
                        .strong()
                        .color(Color32::from_gray(135)),
                );
            });
            for option in [SortBy::Name, SortBy::Date, SortBy::Size, SortBy::Type] {
                let is_selected = config.sort_by == option;
                if render_sort_criterion_row(ui, option, is_selected, config.sort_ascending)
                    .clicked()
                {
                    config.set_sort(option);
                    action.sort_changed = true;
                }
            }
            let asc_hint = config.sort_by.direction_description(true);
            if render_sort_direction_row(ui, true, "Ascendente", asc_hint, config.sort_ascending)
                .clicked()
                && !config.sort_ascending
            {
                config.sort_ascending = true;
                config.save();
                action.sort_changed = true;
            }
            let desc_hint = config.sort_by.direction_description(false);
            if render_sort_direction_row(
                ui,
                false,
                "Descendente",
                desc_hint,
                !config.sort_ascending,
            )
            .clicked()
                && config.sort_ascending
            {
                config.sort_ascending = false;
                config.save();
                action.sort_changed = true;
            }

            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);

            let current_theme = config
                .icon_theme
                .as_deref()
                .unwrap_or("Automático");
            let theme_row_label = format!("Tema actual: {current_theme}");
            if render_menu_action_row(ui, &theme_row_label, "Apariencia…", false).clicked() {
                action.open_appearance = true;
                ui.close();
            }
        });
}

fn render_sort_criterion_row(
    ui: &mut Ui,
    option: SortBy,
    is_selected: bool,
    ascending: bool,
) -> egui::Response {
    let width = ui.available_width().max(210.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 26.0), Sense::click());
    let painter = ui.painter();

    if is_selected {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(60, 120, 220, 55));
    } else if resp.hovered() {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16));
    }

    let accent = Color32::from_rgb(110, 185, 255);
    let icon_col = if is_selected {
        accent
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(190)
    };
    let text_col = if is_selected {
        accent
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(225)
    };

    draw_sort_criterion_icon(
        painter,
        egui::pos2(rect.left() + 14.0, rect.center().y),
        option,
        icon_col,
    );

    painter.text(
        egui::pos2(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        option.label(),
        egui::FontId::proportional(12.5),
        text_col,
    );

    if is_selected {
        draw_small_arrow(
            painter,
            egui::pos2(rect.right() - 12.0, rect.center().y),
            ascending,
            accent,
        );
    }

    resp
}

fn render_sort_direction_row(
    ui: &mut Ui,
    ascending: bool,
    label: &str,
    hint: &str,
    is_selected: bool,
) -> egui::Response {
    let width = ui.available_width().max(210.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 26.0), Sense::click());
    let painter = ui.painter();

    if is_selected {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(60, 120, 220, 55));
    } else if resp.hovered() {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16));
    }

    let accent = Color32::from_rgb(110, 185, 255);
    let icon_col = if is_selected {
        accent
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(190)
    };
    let text_col = if is_selected {
        accent
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(225)
    };

    draw_sort_direction_icon(
        painter,
        egui::pos2(rect.left() + 14.0, rect.center().y),
        ascending,
        icon_col,
    );

    painter.text(
        egui::pos2(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        text_col,
    );

    painter.text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        hint,
        egui::FontId::proportional(11.0),
        if is_selected { accent } else { Color32::from_gray(135) },
    );

    resp
}

fn render_search_input(ui: &mut Ui, search_query: &mut String, box_width: f32) {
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
