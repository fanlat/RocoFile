use std::path::{Path, PathBuf};
use egui::{Color32, DragAndDrop, Rect, RichText, Sense, Stroke, Ui};
use crate::config::{AppConfig, SortBy};
use crate::fs::entry::FileItem;
use crate::fs::scanner::{read_directory, sort_items};
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::ui::icons::{draw_file_icon, draw_folder_icon};

pub struct ColumnViewAction {
    pub selected: Option<FileItem>,
    pub activated: Option<FileItem>,
    pub open_in_new_tab: Option<PathBuf>,
    pub right_clicked: Option<FileItem>,
    pub request_preview: Option<FileItem>,
    pub empty_space_right_clicked: Option<PathBuf>,
    pub move_item: Option<(PathBuf, PathBuf)>,
}

#[derive(Clone, Debug, Default)]
pub struct ColumnViewState {
    pub base_dir: PathBuf,
    pub columns: Vec<ColumnData>,
}

#[derive(Clone, Debug)]
pub struct ColumnData {
    pub dir_path: PathBuf,
    pub items: Vec<FileItem>,
    pub selected_path: Option<PathBuf>,
}

impl ColumnViewState {
    pub fn sync_with_path(
        &mut self,
        current_path: &Path,
        show_hidden: bool,
        sort_by: SortBy,
        sort_ascending: bool,
    ) {
        if self.base_dir != current_path || self.columns.is_empty() {
            self.base_dir = current_path.to_path_buf();
            self.columns.clear();

            let mut items = read_directory(current_path, show_hidden);
            sort_items(&mut items, sort_by, sort_ascending);

            self.columns.push(ColumnData {
                dir_path: current_path.to_path_buf(),
                items,
                selected_path: None,
            });
        }
    }
}

pub fn render_column_view(
    ui: &mut Ui,
    state: &mut ColumnViewState,
    config: &AppConfig,
    tag_manager: &TagManager,
    thumbnail_manager: &mut ThumbnailManager,
    show_hidden: bool,
) -> ColumnViewAction {
    let mut action = ColumnViewAction {
        selected: None,
        activated: None,
        open_in_new_tab: None,
        right_clicked: None,
        request_preview: None,
        empty_space_right_clicked: None,
        move_item: None,
    };

    let col_width = 270.0;
    let full_available_height = ui.available_height();

    let mut open_sub_dir: Option<(usize, PathBuf)> = None;
    let mut clear_after_col: Option<usize> = None;

    egui::ScrollArea::horizontal()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let num_cols = state.columns.len();

                for col_idx in 0..num_cols {
                    let col_data = &mut state.columns[col_idx];

                    ui.vertical(|ui| {
                        ui.set_width(col_width);
                        ui.set_height(full_available_height);

                        let folder_name = col_data
                            .dir_path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "/".to_string());

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let (f_rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                            draw_folder_icon(ui.painter(), f_rect);
                            ui.add_space(6.0);
                            ui.label(RichText::new(folder_name).strong().size(13.0).color(Color32::from_gray(210)));
                        });
                        ui.separator();

                        let scroll_height = (full_available_height - 44.0).max(100.0);
                        let scroll_resp = egui::ScrollArea::vertical()
                            .id_salt(format!("col_scroll_{}", col_idx))
                            .auto_shrink([false, false])
                            .max_height(scroll_height)
                            .show(ui, |ui| {
                                for item in &col_data.items {
                                    let is_selected = col_data.selected_path.as_deref() == Some(&item.path);
                                    let tags = tag_manager.get_tags_for_path(&item.path);

                                    let row_height = 30.0;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(col_width - 8.0, row_height),
                                        Sense::click_and_drag(),
                                    );

                                    // Drag & Drop Source
                                    if resp.drag_started() {
                                        DragAndDrop::set_payload(ui.ctx(), item.path.clone());
                                    }

                                    // Drag & Drop Target (if item is directory)
                                    let is_drag_target = item.is_dir && resp.hovered() && DragAndDrop::has_payload_of_type::<PathBuf>(ui.ctx());

                                    if is_drag_target && ui.input(|i| i.pointer.any_released()) {
                                        if let Some(src_payload) = DragAndDrop::take_payload::<PathBuf>(ui.ctx()) {
                                            let src_path: PathBuf = (*src_payload).clone();
                                            if src_path != item.path {
                                                action.move_item = Some((src_path, item.path.clone()));
                                            }
                                        }
                                    }

                                    if is_drag_target {
                                        ui.painter().rect_filled(
                                            rect,
                                            5.0,
                                            Color32::from_rgba_unmultiplied(50, 180, 100, 70),
                                        );
                                        ui.painter().rect_stroke(
                                            rect,
                                            5.0,
                                            Stroke::new(2.0, Color32::from_rgb(80, 220, 120)),
                                            egui::StrokeKind::Inside,
                                        );
                                    } else if is_selected {
                                        ui.painter().rect_filled(
                                            rect,
                                            5.0,
                                            Color32::from_rgba_unmultiplied(60, 120, 220, 50),
                                        );
                                        ui.painter().rect_stroke(
                                            rect,
                                            5.0,
                                            Stroke::new(1.0, Color32::from_rgb(100, 180, 255)),
                                            egui::StrokeKind::Inside,
                                        );
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            5.0,
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                                        );
                                    }

                                    // Tags dot
                                    let mut x_offset = rect.left() + 6.0;
                                    if !tags.is_empty() {
                                        for tag in tags.iter().take(2) {
                                            let center = egui::pos2(x_offset, rect.center().y);
                                            ui.painter().circle_filled(center, 3.5, tag.to_egui_color());
                                            x_offset += 7.0;
                                        }
                                        x_offset += 2.0;
                                    }

                                    // Icon / Thumbnail
                                    let icon_rect = Rect::from_center_size(
                                        egui::pos2(x_offset + 11.0, rect.center().y),
                                        egui::vec2(22.0, 22.0),
                                    );

                                    if let Some(tex) = thumbnail_manager.get_or_request(item) {
                                        ui.painter().image(
                                            tex.id(),
                                            icon_rect,
                                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else if item.is_dir {
                                        draw_folder_icon(ui.painter(), icon_rect);
                                    } else {
                                        draw_file_icon(ui.painter(), icon_rect, item);
                                    }
                                    x_offset += 28.0;

                                    // Name
                                    let text_color = if is_selected {
                                        Color32::from_rgb(110, 185, 255)
                                    } else {
                                        Color32::from_gray(230)
                                    };

                                    let display_name = if item.name.len() > 22 {
                                        format!("{}…", &item.name[..20])
                                    } else {
                                        item.name.clone()
                                    };

                                    ui.painter().text(
                                        egui::pos2(x_offset, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        display_name,
                                        egui::FontId::proportional(13.0),
                                        text_color,
                                    );

                                    // Folder chevron indicator
                                    if item.is_dir {
                                        ui.painter().text(
                                            egui::pos2(rect.right() - 8.0, rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            "›",
                                            egui::FontId::proportional(16.0),
                                            Color32::from_gray(140),
                                        );
                                    }

                                    // Interaction
                                    if resp.clicked() {
                                        col_data.selected_path = Some(item.path.clone());
                                        action.selected = Some(item.clone());

                                        if item.is_dir {
                                            open_sub_dir = Some((col_idx, item.path.clone()));
                                        } else {
                                            clear_after_col = Some(col_idx);
                                        }
                                    }

                                    if resp.double_clicked() {
                                        action.activated = Some(item.clone());
                                    }

                                    if resp.middle_clicked() && item.is_dir {
                                        action.open_in_new_tab = Some(item.path.clone());
                                    }

                                    if resp.secondary_clicked() {
                                        col_data.selected_path = Some(item.path.clone());
                                        action.selected = Some(item.clone());
                                        action.right_clicked = Some(item.clone());
                                    }
                                }

                                // Allocate remaining column space for background right click
                                let avail_h = ui.available_height().max(40.0);
                                let (_, space_resp) = ui.allocate_exact_size(egui::vec2(col_width - 8.0, avail_h), Sense::click());
                                if space_resp.secondary_clicked() {
                                    action.empty_space_right_clicked = Some(col_data.dir_path.clone());
                                }
                            });

                        if scroll_resp.inner_rect.contains(ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(-1.0, -1.0))))
                            && ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary))
                            && action.right_clicked.is_none()
                        {
                            action.empty_space_right_clicked = Some(col_data.dir_path.clone());
                        }
                    });

                    ui.separator();
                }

                // Preview Column for files
                if let Some(last_col) = state.columns.last() {
                    if let Some(sel_path) = &last_col.selected_path {
                        if let Some(item) = last_col.items.iter().find(|i| &i.path == sel_path) {
                            if !item.is_dir {
                                ui.vertical(|ui| {
                                    ui.set_width(300.0);
                                    ui.set_height(full_available_height);
                                    ui.add_space(20.0);

                                    egui::ScrollArea::vertical()
                                        .id_salt("col_preview_scroll")
                                        .auto_shrink([false, false])
                                        .max_height(full_available_height - 30.0)
                                        .show(ui, |ui| {
                                            ui.vertical_centered(|ui| {
                                                let prev_box_size = 180.0;
                                                let (p_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(prev_box_size, prev_box_size),
                                                    Sense::hover(),
                                                );

                                                if let Some(tex) = thumbnail_manager.get_or_request(item) {
                                                    let t_size = tex.size_vec2();
                                                    let aspect = t_size.x / t_size.y.max(1.0);
                                                    let mut pw = prev_box_size;
                                                    let mut ph = pw / aspect;
                                                    if ph > prev_box_size {
                                                        ph = prev_box_size;
                                                        pw = ph * aspect;
                                                    }
                                                    let draw_rect = Rect::from_center_size(p_rect.center(), egui::vec2(pw, ph));
                                                    ui.painter().image(
                                                        tex.id(),
                                                        draw_rect,
                                                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                                        Color32::WHITE,
                                                    );
                                                    ui.painter().rect_stroke(
                                                        draw_rect,
                                                        4.0,
                                                        Stroke::new(1.0, Color32::from_white_alpha(30)),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                } else {
                                                    draw_file_icon(ui.painter(), p_rect, item);
                                                }

                                                ui.add_space(16.0);
                                                ui.label(RichText::new(&item.name).strong().size(15.0));
                                                ui.add_space(4.0);
                                                ui.label(RichText::new(item.category.display_name()).color(Color32::from_gray(160)));
                                                ui.add_space(14.0);

                                                let tags = tag_manager.get_tags_for_path(&item.path);
                                                if !tags.is_empty() {
                                                    ui.horizontal(|ui| {
                                                        ui.add_space(10.0);
                                                        for tag in &tags {
                                                            let (c_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                                                            ui.painter().circle_filled(c_rect.center(), 4.5, tag.to_egui_color());
                                                            ui.label(RichText::new(&tag.name).size(12.0).color(Color32::from_gray(180)));
                                                        }
                                                    });
                                                    ui.add_space(12.0);
                                                }

                                                ui.separator();

                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Tamaño:").color(Color32::from_gray(140)));
                                                    ui.label(item.formatted_size());
                                                });

                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Modificado:").color(Color32::from_gray(140)));
                                                    ui.label(item.formatted_modified());
                                                });

                                                ui.add_space(20.0);

                                                if ui.button("👁 Vista Previa (Espacio)").clicked() {
                                                    action.request_preview = Some(item.clone());
                                                }

                                                ui.add_space(6.0);

                                                if ui.button("Abrir archivo").clicked() {
                                                    crate::fs::entry::open_file_with_default_app(&item.path);
                                                }
                                            });
                                        });
                                });
                            }
                        }
                    }
                }
            });
        });

    if let Some((col_idx, sub_path)) = open_sub_dir {
        state.columns.truncate(col_idx + 1);
        let mut sub_items = read_directory(&sub_path, show_hidden);
        sort_items(&mut sub_items, config.sort_by, config.sort_ascending);
        state.columns.push(ColumnData {
            dir_path: sub_path,
            items: sub_items,
            selected_path: None,
        });
    } else if let Some(col_idx) = clear_after_col {
        state.columns.truncate(col_idx + 1);
    }

    action
}
