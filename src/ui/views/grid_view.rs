use std::path::{Path, PathBuf};
use egui::{Color32, DragAndDrop, Rect, Sense, Stroke, Ui};
use crate::fs::entry::FileItem;
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::ui::icons::{draw_file_icon, draw_folder_icon};

pub struct GridViewAction {
    pub selected: Option<FileItem>,
    pub activated: Option<FileItem>,
    pub open_in_new_tab: Option<PathBuf>,
    pub right_clicked: Option<FileItem>,
    pub empty_space_right_clicked: bool,
    pub move_item: Option<(PathBuf, PathBuf)>,
}

pub fn render_grid_view(
    ui: &mut Ui,
    items: &[FileItem],
    selected_path: Option<&Path>,
    tag_manager: &TagManager,
    thumbnail_manager: &mut ThumbnailManager,
    item_size: f32,
) -> GridViewAction {
    let mut action = GridViewAction {
        selected: None,
        activated: None,
        open_in_new_tab: None,
        right_clicked: None,
        empty_space_right_clicked: false,
        move_item: None,
    };

    let cell_width = item_size.max(90.0);
    let cell_height = cell_width + 36.0;

    let scroll_resp = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_width = ui.available_width();
            let columns = ((available_width / (cell_width + 14.0)).floor() as usize).max(1);

            egui::Grid::new("file_grid")
                .spacing([14.0, 16.0])
                .min_col_width(cell_width)
                .show(ui, |ui| {
                    let mut col_count = 0;

                    for item in items {
                        let is_selected = selected_path.map_or(false, |p| p == item.path);
                        let tags = tag_manager.get_tags_for_path(&item.path);

                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(cell_width, cell_height),
                            Sense::click_and_drag(),
                        );

                        // Drag & Drop Source
                        if response.drag_started() {
                            DragAndDrop::set_payload(ui.ctx(), item.path.clone());
                        }

                        // Drag & Drop Target (if item is directory)
                        let is_drag_target = item.is_dir && response.hovered() && DragAndDrop::has_payload_of_type::<PathBuf>(ui.ctx());

                        if is_drag_target && ui.input(|i| i.pointer.any_released()) {
                            if let Some(src_payload) = DragAndDrop::take_payload::<PathBuf>(ui.ctx()) {
                                let src_path: PathBuf = (*src_payload).clone();
                                if src_path != item.path {
                                    action.move_item = Some((src_path, item.path.clone()));
                                }
                            }
                        }

                        // Card background
                        if is_drag_target {
                            ui.painter().rect_filled(
                                rect,
                                8.0,
                                Color32::from_rgba_unmultiplied(50, 180, 100, 70),
                            );
                            ui.painter().rect_stroke(
                                rect,
                                8.0,
                                Stroke::new(2.0, Color32::from_rgb(80, 220, 120)),
                                egui::StrokeKind::Inside,
                            );
                        } else if is_selected {
                            ui.painter().rect_filled(
                                rect,
                                8.0,
                                Color32::from_rgba_unmultiplied(60, 120, 220, 50),
                            );
                            ui.painter().rect_stroke(
                                rect,
                                8.0,
                                Stroke::new(1.5, Color32::from_rgb(100, 180, 255)),
                                egui::StrokeKind::Inside,
                            );
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                8.0,
                                Color32::from_rgba_unmultiplied(255, 255, 255, 15),
                            );
                        }

                        // Icon / Thumbnail area
                        let icon_box_size = cell_width * 0.70;
                        let icon_box_rect = Rect::from_center_size(
                            egui::pos2(rect.center().x, rect.top() + cell_width * 0.44),
                            egui::vec2(icon_box_size, icon_box_size),
                        );

                        // Check if thumbnail exists
                        let thumb_tex = thumbnail_manager.get_or_request(item);

                        if let Some(tex) = thumb_tex {
                            let t_size = tex.size_vec2();
                            let aspect = t_size.x / t_size.y.max(1.0);

                            let mut tw = icon_box_size;
                            let mut th = tw / aspect;
                            if th > icon_box_size {
                                th = icon_box_size;
                                tw = th * aspect;
                            }

                            let thumb_rect = Rect::from_center_size(icon_box_rect.center(), egui::vec2(tw, th));
                            ui.painter().image(
                                tex.id(),
                                thumb_rect,
                                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            ui.painter().rect_stroke(
                                thumb_rect,
                                3.0,
                                Stroke::new(1.0, Color32::from_white_alpha(30)),
                                egui::StrokeKind::Inside,
                            );
                        } else if item.is_dir {
                            draw_folder_icon(ui.painter(), icon_box_rect);
                        } else {
                            draw_file_icon(ui.painter(), icon_box_rect, item);
                        }

                        // Tag dots badge at top right
                        if !tags.is_empty() {
                            let dot_radius = 4.0;
                            let start_x = rect.right() - 8.0;
                            for (i, tag) in tags.iter().take(3).enumerate() {
                                let center = egui::pos2(start_x - (i as f32 * 9.0), rect.top() + 10.0);
                                ui.painter().circle_filled(center, dot_radius, tag.to_egui_color());
                                ui.painter().circle_stroke(
                                    center,
                                    dot_radius,
                                    Stroke::new(0.8, Color32::from_black_alpha(80)),
                                );
                            }
                        }

                        // Label underneath
                        let text_rect = Rect::from_min_max(
                            egui::pos2(rect.left() + 4.0, rect.bottom() - 32.0),
                            egui::pos2(rect.right() - 4.0, rect.bottom() - 2.0),
                        );

                        let text_color = if is_selected {
                            Color32::from_rgb(120, 190, 255)
                        } else {
                            Color32::from_gray(230)
                        };

                        let display_name = if item.name.len() > 18 {
                            format!("{}…", &item.name[..16])
                        } else {
                            item.name.clone()
                        };

                        ui.painter().text(
                            text_rect.center_top(),
                            egui::Align2::CENTER_TOP,
                            display_name,
                            egui::FontId::proportional(12.0),
                            text_color,
                        );

                        // Interactions
                        if response.clicked() {
                            action.selected = Some(item.clone());
                        }
                        if response.double_clicked() {
                            action.activated = Some(item.clone());
                        }
                        if response.middle_clicked() && item.is_dir {
                            action.open_in_new_tab = Some(item.path.clone());
                        }
                        if response.secondary_clicked() {
                            action.selected = Some(item.clone());
                            action.right_clicked = Some(item.clone());
                        }

                        col_count += 1;
                        if col_count >= columns {
                            ui.end_row();
                            col_count = 0;
                        }
                    }
                });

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
