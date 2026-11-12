use std::path::{Path, PathBuf};
use egui::{Color32, DragAndDrop, Rect, Sense, Stroke, Ui};
use crate::fs::entry::FileItem;
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::ui::icons::{draw_file_icon, draw_folder_icon};

pub struct ListViewAction {
    pub selected: Option<FileItem>,
    pub activated: Option<FileItem>,
    pub open_in_new_tab: Option<PathBuf>,
    pub right_clicked: Option<FileItem>,
    pub empty_space_right_clicked: bool,
    pub move_item: Option<(PathBuf, PathBuf)>,
}

pub fn render_list_view(
    ui: &mut Ui,
    items: &[FileItem],
    selected_path: Option<&Path>,
    tag_manager: &TagManager,
    thumbnail_manager: &mut ThumbnailManager,
) -> ListViewAction {
    let mut action = ListViewAction {
        selected: None,
        activated: None,
        open_in_new_tab: None,
        right_clicked: None,
        empty_space_right_clicked: false,
        move_item: None,
    };

    let scroll_resp = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Table Header
            ui.horizontal(|ui| {
                ui.add_space(28.0); // Space for tags
                ui.add_space(24.0); // Space for icon
                ui.strong("Nombre");
                let avail_width = ui.available_width();
                let col_date_w = 140.0;
                let col_size_w = 90.0;
                let col_type_w = 120.0;

                ui.add_space((avail_width - col_date_w - col_size_w - col_type_w - 50.0).max(10.0));
                ui.strong("Tamaño");
                ui.add_space(30.0);
                ui.strong("Modificado");
                ui.add_space(40.0);
                ui.strong("Tipo");
            });

            ui.separator();

            let row_height = 28.0;

            for item in items {
                let is_selected = selected_path.map_or(false, |p| p == item.path);
                let tags = tag_manager.get_tags_for_path(&item.path);

                let (row_rect, full_row_resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), row_height),
                    Sense::click_and_drag(),
                );

                // Drag & Drop Source
                if full_row_resp.drag_started() {
                    DragAndDrop::set_payload(ui.ctx(), item.path.clone());
                }

                // Drag & Drop Target (if item is directory)
                let is_drag_target = item.is_dir && full_row_resp.hovered() && DragAndDrop::has_payload_of_type::<PathBuf>(ui.ctx());

                if is_drag_target && ui.input(|i| i.pointer.any_released()) {
                    if let Some(src_payload) = DragAndDrop::take_payload::<PathBuf>(ui.ctx()) {
                        let src_path: PathBuf = (*src_payload).clone();
                        if src_path != item.path {
                            action.move_item = Some((src_path, item.path.clone()));
                        }
                    }
                }

                // Row background (selection, hover, or drag target)
                if is_drag_target {
                    ui.painter().rect_filled(
                        row_rect,
                        4.0,
                        Color32::from_rgba_unmultiplied(50, 180, 100, 70),
                    );
                    ui.painter().rect_stroke(
                        row_rect,
                        4.0,
                        Stroke::new(2.0, Color32::from_rgb(80, 220, 120)),
                        egui::StrokeKind::Inside,
                    );
                } else if is_selected {
                    ui.painter().rect_filled(
                        row_rect,
                        4.0,
                        Color32::from_rgba_unmultiplied(60, 120, 200, 45),
                    );
                    ui.painter().rect_stroke(
                        row_rect,
                        4.0,
                        Stroke::new(1.0, Color32::from_rgb(100, 180, 255)),
                        egui::StrokeKind::Inside,
                    );
                } else if full_row_resp.hovered() {
                    ui.painter().rect_filled(
                        row_rect,
                        4.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                    );
                }

                // Tag dots
                if !tags.is_empty() {
                    let dot_radius = 4.0;
                    let dot_spacing = 5.0;
                    for (i, tag) in tags.iter().take(3).enumerate() {
                        let center = egui::pos2(row_rect.left() + 10.0 + i as f32 * dot_spacing, row_rect.center().y);
                        ui.painter().circle_filled(center, dot_radius, tag.to_egui_color());
                        ui.painter().circle_stroke(center, dot_radius, Stroke::new(0.8, Color32::from_black_alpha(50)));
                    }
                }

                // Icon / Small Thumbnail (18x18)
                let mini_icon_rect = Rect::from_center_size(
                    egui::pos2(row_rect.left() + 38.0, row_rect.center().y),
                    egui::vec2(18.0, 18.0),
                );

                if let Some(tex) = thumbnail_manager.get_or_request(item) {
                    ui.painter().image(
                        tex.id(),
                        mini_icon_rect,
                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else if item.is_dir {
                    draw_folder_icon(ui.painter(), mini_icon_rect);
                } else {
                    draw_file_icon(ui.painter(), mini_icon_rect, item);
                }

                // Name
                let name_color = if is_selected {
                    Color32::from_rgb(100, 180, 255)
                } else {
                    Color32::from_gray(230)
                };

                let name_x = row_rect.left() + 54.0;
                let col_date_w = 140.0;
                let col_type_w = 110.0;

                let display_name = if item.name.len() > 35 {
                    format!("{}…", &item.name[..33])
                } else {
                    item.name.clone()
                };

                ui.painter().text(
                    egui::pos2(name_x, row_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    display_name,
                    egui::FontId::proportional(13.0),
                    name_color,
                );

                // Right columns: Size, Date, Type
                let type_x = row_rect.right() - 10.0;
                let date_x = type_x - col_type_w;
                let size_x = date_x - col_date_w;

                // Type
                ui.painter().text(
                    egui::pos2(type_x, row_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    item.category.display_name(),
                    egui::FontId::proportional(12.0),
                    Color32::from_gray(140),
                );

                // Date
                ui.painter().text(
                    egui::pos2(date_x - 10.0, row_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    item.formatted_modified(),
                    egui::FontId::proportional(12.0),
                    Color32::from_gray(160),
                );

                // Size
                ui.painter().text(
                    egui::pos2(size_x - 10.0, row_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    item.formatted_size(),
                    egui::FontId::proportional(12.0),
                    Color32::from_gray(160),
                );

                // Interactions
                if full_row_resp.clicked() {
                    action.selected = Some(item.clone());
                }

                if full_row_resp.double_clicked() {
                    action.activated = Some(item.clone());
                }

                if full_row_resp.middle_clicked() && item.is_dir {
                    action.open_in_new_tab = Some(item.path.clone());
                }

                if full_row_resp.secondary_clicked() {
                    action.selected = Some(item.clone());
                    action.right_clicked = Some(item.clone());
                }
            }

            // Allocate remaining vertical space for clicking empty space
            let avail_h = ui.available_height().max(40.0);
            let (space_rect, space_resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), avail_h), Sense::click());
            if space_resp.secondary_clicked() {
                action.empty_space_right_clicked = true;
            }
            let _ = space_rect;
        });

    if scroll_resp.inner_rect.contains(ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(-1.0, -1.0))))
        && ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary))
        && action.right_clicked.is_none()
    {
        action.empty_space_right_clicked = true;
    }

    action
}
