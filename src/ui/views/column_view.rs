use std::collections::HashSet;
use std::path::{Path, PathBuf};
use egui::{Color32, FontId, Rect, RichText, Sense, Stroke, Ui};
use crate::config::{
    AppConfig, SortBy, COLUMN_VIEW_MAX_WIDTH, COLUMN_VIEW_MIN_WIDTH,
};
use crate::fs::entry::FileItem;
use crate::fs::scanner::{group_items_by_date, read_directory, sort_items};
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::fs::cloud::{effective_cloud_status, CloudStatus};
use crate::fs::drives::DriveItem;
use crate::ui::icons::{draw_cloud_status_badge, draw_file_icon, draw_folder_icon};
use crate::ui::system_icons::SystemIconTheme;
use crate::ui::views::{
    draw_date_group_header, selection_mode_from_modifiers, truncate_text_to_width,
    DragPayloadPaths, SelectionMode,
};

pub struct ColumnViewAction {
    pub selected: Option<(usize, FileItem, SelectionMode)>,
    pub activated: Option<FileItem>,
    pub open_in_new_tab: Option<PathBuf>,
    pub right_clicked: Option<(usize, FileItem)>,
    pub request_preview: Option<FileItem>,
    pub empty_space_clicked: Option<usize>,
    pub empty_space_right_clicked: Option<(usize, PathBuf)>,
    pub move_items: Option<(Vec<PathBuf>, PathBuf)>,
    pub request_copy: bool,
    pub request_cut: bool,
    pub request_trash: bool,
    pub column_width_changed: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct ColumnViewState {
    pub base_dir: PathBuf,
    pub columns: Vec<ColumnData>,
    pub active_column_idx: usize,
}

#[derive(Clone, Debug)]
pub struct ColumnData {
    pub dir_path: PathBuf,
    pub items: Vec<FileItem>,
    pub selected_path: Option<PathBuf>,
    pub width: f32,
}

impl ColumnViewState {
    pub fn active_column(&self) -> Option<&ColumnData> {
        if self.columns.is_empty() {
            return None;
        }
        let idx = self.active_column_idx.min(self.columns.len() - 1);
        self.columns.get(idx)
    }

    pub fn sync_with_path(
        &mut self,
        current_path: &Path,
        show_hidden: bool,
        sort_by: SortBy,
        sort_ascending: bool,
        default_col_width: f32,
        preloaded_items: Option<&[FileItem]>,
    ) {
        if self.base_dir != current_path || self.columns.is_empty() {
            self.base_dir = current_path.to_path_buf();
            self.columns.clear();
            self.active_column_idx = 0;

            let items = if let Some(pre) = preloaded_items {
                pre.to_vec()
            } else {
                let mut scanned = read_directory(current_path, show_hidden);
                sort_items(&mut scanned, sort_by, sort_ascending);
                scanned
            };

            self.columns.push(ColumnData {
                dir_path: current_path.to_path_buf(),
                items,
                selected_path: None,
                width: default_col_width.clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH),
            });
        } else {
            self.refresh_all_columns(show_hidden, sort_by, sort_ascending);
            if !self.columns.is_empty() {
                self.active_column_idx = self.active_column_idx.min(self.columns.len() - 1);
            }
        }
    }

    pub fn refresh_all_columns(
        &mut self,
        show_hidden: bool,
        sort_by: SortBy,
        sort_ascending: bool,
    ) {
        for col in &mut self.columns {
            let mut items = read_directory(&col.dir_path, show_hidden);
            sort_items(&mut items, sort_by, sort_ascending);
            if let Some(sel) = &col.selected_path {
                if !items.iter().any(|i| &i.path == sel) {
                    col.selected_path = None;
                }
            }
            col.items = items;
        }
    }

    pub fn re_sort(&mut self, sort_by: SortBy, sort_ascending: bool) {
        for col in &mut self.columns {
            sort_items(&mut col.items, sort_by, sort_ascending);
        }
    }

    /// Updates column selection for a folder or file in `col_idx` (opening the subfolder column
    /// on the right when a directory is selected, or clearing deeper columns for a file).
    pub fn open_or_clear_for_item(
        &mut self,
        col_idx: usize,
        item: &FileItem,
        show_hidden: bool,
        sort_by: SortBy,
        sort_ascending: bool,
        default_col_width: f32,
    ) {
        if col_idx >= self.columns.len() {
            return;
        }
        self.columns[col_idx].selected_path = Some(item.path.clone());
        if item.is_dir {
            let already_open = self
                .columns
                .get(col_idx + 1)
                .map_or(false, |c| c.dir_path == item.path);
            if !already_open {
                self.columns.truncate(col_idx + 1);
                let mut sub_items = read_directory(&item.path, show_hidden);
                sort_items(&mut sub_items, sort_by, sort_ascending);
                self.columns.push(ColumnData {
                    dir_path: item.path.clone(),
                    items: sub_items,
                    selected_path: None,
                    width: default_col_width.clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH),
                });
            }
        } else {
            self.columns.truncate(col_idx + 1);
        }
    }
}

fn format_total_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_column_view(
    ui: &mut Ui,
    state: &mut ColumnViewState,
    selected_paths: &HashSet<PathBuf>,
    scroll_to_path: Option<&Path>,
    config: &AppConfig,
    tag_manager: &TagManager,
    thumbnail_manager: &mut ThumbnailManager,
    system_icons: &mut SystemIconTheme,
    show_hidden: bool,
    cloud_drives: &[DriveItem],
) -> ColumnViewAction {
    let mut action = ColumnViewAction {
        selected: None,
        activated: None,
        open_in_new_tab: None,
        right_clicked: None,
        request_preview: None,
        empty_space_clicked: None,
        empty_space_right_clicked: None,
        move_items: None,
        request_copy: false,
        request_cut: false,
        request_trash: false,
        column_width_changed: None,
    };

    let full_available_height = ui.available_height();

    let mut open_sub_dir: Option<(usize, PathBuf)> = None;
    let mut clear_after_col: Option<usize> = None;
    let mut new_active_col: Option<usize> = None;

    let multi_drag_paths: Vec<PathBuf> = if selected_paths.len() > 1 {
        let mut ordered = Vec::with_capacity(selected_paths.len());
        let mut seen = HashSet::with_capacity(selected_paths.len());
        for col in &state.columns {
            for it in &col.items {
                if selected_paths.contains(&it.path) && seen.insert(it.path.clone()) {
                    ordered.push(it.path.clone());
                }
            }
        }
        ordered
    } else {
        Vec::new()
    };

    egui::ScrollArea::horizontal()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let num_cols = state.columns.len();

                for col_idx in 0..num_cols {
                    let is_active_col = col_idx == state.active_column_idx;
                    let col_width = state.columns[col_idx]
                        .width
                        .clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH);
                    let col_data = &mut state.columns[col_idx];

                    ui.vertical(|ui| {
                        ui.set_width(col_width);
                        ui.set_height(full_available_height);

                        let folder_name = crate::fs::platform::path_display_name(&col_data.dir_path);

                        ui.add_space(4.0);
                        let header_resp = ui.horizontal(|ui| {
                            let (f_rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                            if let Some(tex) = system_icons.get_folder_icon(ui.ctx()) {
                                SystemIconTheme::paint_icon(ui.painter(), f_rect, tex);
                            } else {
                                draw_folder_icon(ui.painter(), f_rect);
                            }
                            ui.add_space(6.0);
                            let header_color = if is_active_col {
                                Color32::from_rgb(130, 195, 255)
                            } else {
                                Color32::from_gray(200)
                            };
                            let header_label = truncate_text_to_width(
                                ui.painter(),
                                &folder_name,
                                &FontId::proportional(13.0),
                                (col_width - 36.0).max(40.0),
                            );
                            ui.label(RichText::new(header_label).strong().size(13.0).color(header_color));
                        });
                        if header_resp.response.interact(Sense::click()).clicked() {
                            new_active_col = Some(col_idx);
                        }
                        ui.separator();

                        let scroll_height = (full_available_height - 44.0).max(100.0);
                        let scroll_resp = egui::ScrollArea::vertical()
                            .id_salt(format!("col_scroll_{}", col_idx))
                            .auto_shrink([false, false])
                            .max_height(scroll_height)
                            .show(ui, |ui| {
                                let grouped_rows: Vec<(Option<String>, usize, Vec<usize>)> = if config.sort_by == SortBy::Date {
                                    let groups = group_items_by_date(&col_data.items);
                                    let mut idx = 0usize;
                                    groups
                                        .into_iter()
                                        .map(|(grp, grp_items)| {
                                            let len = grp_items.len();
                                            let indices: Vec<usize> = (idx..idx + len).collect();
                                            idx += len;
                                            (Some(grp.label()), len, indices)
                                        })
                                        .collect()
                                } else {
                                    vec![(None, col_data.items.len(), (0..col_data.items.len()).collect())]
                                };

                                for (grp_idx, (header_label, count, indices)) in grouped_rows.into_iter().enumerate() {
                                    if let Some(label) = header_label {
                                        draw_date_group_header(ui, &label, count, col_width - 8.0, grp_idx == 0);
                                    }

                                    for item_idx in indices {
                                        let item = &col_data.items[item_idx];
                                        let is_multi_selected = selected_paths.contains(&item.path);
                                        let is_path_ancestor = !is_multi_selected
                                            && col_data.selected_path.as_deref() == Some(&item.path);
                                        let tags = tag_manager.get_tags_for_path(&item.path);

                                        let row_height = 30.0;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(col_width - 8.0, row_height),
                                            Sense::click_and_drag(),
                                        );
                                        if is_active_col && scroll_to_path == Some(item.path.as_path()) {
                                            ui.scroll_to_rect(rect, None);
                                        }

                                        // Drag & Drop Source
                                        let drag_payload = if is_multi_selected && multi_drag_paths.len() > 1 {
                                            DragPayloadPaths(multi_drag_paths.clone())
                                        } else {
                                            DragPayloadPaths(vec![item.path.clone()])
                                        };
                                        resp.dnd_set_drag_payload(drag_payload);

                                        // Drag & Drop Target (if item is directory)
                                        let is_drag_target = item.is_dir
                                            && resp
                                                .dnd_hover_payload::<DragPayloadPaths>()
                                                .map_or(false, |src| {
                                                    src.0.iter().any(|p| {
                                                        *p != item.path && p.parent() != Some(item.path.as_path())
                                                    })
                                                });

                                        if item.is_dir {
                                            if let Some(src_payload) = resp.dnd_release_payload::<DragPayloadPaths>() {
                                                let valid_sources: Vec<PathBuf> = src_payload
                                                    .0
                                                    .iter()
                                                    .filter(|p| **p != item.path)
                                                    .cloned()
                                                    .collect();
                                                if !valid_sources.is_empty() {
                                                    action.move_items = Some((valid_sources, item.path.clone()));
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
                                        } else if is_multi_selected {
                                            ui.painter().rect_filled(
                                                rect,
                                                5.0,
                                                Color32::from_rgba_unmultiplied(60, 120, 220, 55),
                                            );
                                            ui.painter().rect_stroke(
                                                rect,
                                                5.0,
                                                Stroke::new(1.0, Color32::from_rgb(100, 180, 255)),
                                                egui::StrokeKind::Inside,
                                            );
                                        } else if is_path_ancestor {
                                            ui.painter().rect_filled(
                                                rect,
                                                5.0,
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 18),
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
                                        } else if let Some(sys_tex) = system_icons.get_file_icon(ui.ctx(), item) {
                                            SystemIconTheme::paint_icon(ui.painter(), icon_rect, sys_tex);
                                        } else if item.is_dir {
                                            draw_folder_icon(ui.painter(), icon_rect);
                                        } else {
                                            draw_file_icon(ui.painter(), icon_rect, item);
                                        }
                                        x_offset += 28.0;

                                        // Name (dynamically truncated to the column's actual pixel width)
                                        let text_color = if is_multi_selected {
                                            Color32::from_rgb(110, 185, 255)
                                        } else {
                                            Color32::from_gray(230)
                                        };

                                        let cloud_status = effective_cloud_status(item.cloud_status, &item.path, cloud_drives);
                                        let cloud_reserve = if cloud_status != CloudStatus::None { 16.0 } else { 0.0 };
                                        let right_reserved = if item.is_dir { 22.0 } else { 10.0 };
                                        let avail_name_w = (rect.right() - right_reserved - cloud_reserve - x_offset).max(20.0);
                                        let name_font = FontId::proportional(13.0);
                                        let display_name = truncate_text_to_width(
                                            ui.painter(),
                                            &item.name,
                                            &name_font,
                                            avail_name_w,
                                        );

                                        ui.painter().text(
                                            egui::pos2(x_offset, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            display_name,
                                            name_font,
                                            text_color,
                                        );

                                        if cloud_status != CloudStatus::None {
                                            draw_cloud_status_badge(
                                                ui.painter(),
                                                egui::pos2(rect.right() - right_reserved - 6.0, rect.center().y),
                                                5.8,
                                                cloud_status,
                                                false,
                                            );
                                        }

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
                                            let mode = selection_mode_from_modifiers(ui.input(|i| i.modifiers));
                                            new_active_col = Some(col_idx);
                                            action.selected = Some((col_idx, item.clone(), mode));

                                            if mode == SelectionMode::Replace {
                                                col_data.selected_path = Some(item.path.clone());
                                                if item.is_dir {
                                                    open_sub_dir = Some((col_idx, item.path.clone()));
                                                } else {
                                                    clear_after_col = Some(col_idx);
                                                }
                                            }
                                        }

                                        if resp.double_clicked() {
                                            action.activated = Some(item.clone());
                                        }

                                        if resp.middle_clicked() && item.is_dir {
                                            action.open_in_new_tab = Some(item.path.clone());
                                        }

                                        if resp.secondary_clicked() {
                                            new_active_col = Some(col_idx);
                                            if !is_multi_selected {
                                                col_data.selected_path = Some(item.path.clone());
                                            }
                                            action.right_clicked = Some((col_idx, item.clone()));
                                        }
                                    }
                                }

                                // Allocate remaining column space for background click, right click & column drop target
                                let avail_h = ui.available_height().max(40.0);
                                let (space_rect, space_resp) = ui.allocate_exact_size(egui::vec2(col_width - 8.0, avail_h), Sense::click());
                                if space_resp.clicked() {
                                    new_active_col = Some(col_idx);
                                    action.empty_space_clicked = Some(col_idx);
                                }
                                if space_resp.secondary_clicked() {
                                    new_active_col = Some(col_idx);
                                    action.empty_space_right_clicked = Some((col_idx, col_data.dir_path.clone()));
                                }
                                let col_drop_hover = space_resp
                                    .dnd_hover_payload::<DragPayloadPaths>()
                                    .map_or(false, |src| {
                                        src.0.iter().any(|p| {
                                            *p != col_data.dir_path && p.parent() != Some(col_data.dir_path.as_path())
                                        })
                                    });
                                if col_drop_hover {
                                    ui.painter().rect_filled(
                                        space_rect,
                                        6.0,
                                        Color32::from_rgba_unmultiplied(50, 180, 100, 35),
                                    );
                                    ui.painter().rect_stroke(
                                        space_rect,
                                        6.0,
                                        Stroke::new(1.5, Color32::from_rgb(80, 220, 120)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if let Some(src_payload) = space_resp.dnd_release_payload::<DragPayloadPaths>() {
                                    let valid_sources: Vec<PathBuf> = src_payload
                                        .0
                                        .iter()
                                        .filter(|p| {
                                            **p != col_data.dir_path && p.parent() != Some(col_data.dir_path.as_path())
                                        })
                                        .cloned()
                                        .collect();
                                    if !valid_sources.is_empty() {
                                        action.move_items = Some((valid_sources, col_data.dir_path.clone()));
                                    }
                                }
                            });

                        if scroll_resp.inner_rect.contains(ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(-1.0, -1.0))))
                            && ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary))
                            && action.right_clicked.is_none()
                        {
                            new_active_col = Some(col_idx);
                            action.empty_space_right_clicked = Some((col_idx, col_data.dir_path.clone()));
                        }
                    });

                    // Interactive vertical resize handle (drag to resize, double-click to auto-fit)
                    let (div_rect, _) = ui.allocate_exact_size(
                        egui::vec2(10.0, full_available_height),
                        Sense::hover(),
                    );
                    let div_resp = ui.interact(
                        div_rect,
                        ui.scope_id().with(("col_view_divider", col_idx)),
                        Sense::click_and_drag(),
                    );
                    let div_active = div_resp.hovered() || div_resp.dragged();
                    if div_active {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    let line_x = div_rect.center().x;
                    let line_stroke = if div_active {
                        Stroke::new(2.0, Color32::from_rgb(100, 180, 255))
                    } else {
                        Stroke::new(1.0, Color32::from_white_alpha(26))
                    };
                    ui.painter().line_segment(
                        [
                            egui::pos2(line_x, div_rect.top()),
                            egui::pos2(line_x, div_rect.bottom()),
                        ],
                        line_stroke,
                    );

                    if div_resp.dragged() {
                        let new_w = (state.columns[col_idx].width + div_resp.drag_delta().x)
                            .clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH);
                        state.columns[col_idx].width = new_w;
                    }
                    if div_resp.drag_stopped() {
                        action.column_width_changed = Some(state.columns[col_idx].width);
                    }
                    if div_resp.double_clicked() {
                        let auto_w = compute_column_autofit_width(
                            ui.painter(),
                            &state.columns[col_idx],
                            tag_manager,
                        );
                        state.columns[col_idx].width = auto_w;
                        action.column_width_changed = Some(auto_w);
                    }
                    div_resp.on_hover_text(
                        "Arrastra para cambiar el ancho · Doble clic para ajustar al contenido",
                    );
                }

                // Right Preview / Multi-Selection Summary Column
                if selected_paths.len() > 1 {
                    let mut file_count = 0usize;
                    let mut folder_count = 0usize;
                    let mut total_size = 0u64;
                    for col in &state.columns {
                        for it in &col.items {
                            if selected_paths.contains(&it.path) {
                                if it.is_dir {
                                    folder_count += 1;
                                } else {
                                    file_count += 1;
                                    total_size += it.size;
                                }
                            }
                        }
                    }

                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.set_height(full_available_height);
                        ui.add_space(36.0);
                        ui.vertical_centered(|ui| {
                            let badge_size = egui::vec2(84.0, 84.0);
                            let (b_rect, _) = ui.allocate_exact_size(badge_size, Sense::hover());
                            ui.painter().rect_filled(
                                b_rect,
                                14.0,
                                Color32::from_rgba_unmultiplied(60, 120, 220, 45),
                            );
                            ui.painter().rect_stroke(
                                b_rect,
                                14.0,
                                Stroke::new(1.5, Color32::from_rgb(100, 180, 255)),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                b_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", selected_paths.len()),
                                egui::FontId::proportional(28.0),
                                Color32::from_rgb(130, 195, 255),
                            );

                            ui.add_space(16.0);
                            ui.label(
                                RichText::new(format!("{} elementos seleccionados", selected_paths.len()))
                                    .strong()
                                    .size(15.0),
                            );
                            ui.add_space(6.0);

                            let mut summary_parts = Vec::new();
                            if folder_count > 0 {
                                summary_parts.push(format!(
                                    "{} {}",
                                    folder_count,
                                    if folder_count == 1 { "carpeta" } else { "carpetas" }
                                ));
                            }
                            if file_count > 0 {
                                summary_parts.push(format!(
                                    "{} {}",
                                    file_count,
                                    if file_count == 1 { "archivo" } else { "archivos" }
                                ));
                            }
                            if !summary_parts.is_empty() {
                                ui.label(RichText::new(summary_parts.join(" · ")).color(Color32::from_gray(165)));
                            }
                            if file_count > 0 {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!("Tamaño total: {}", format_total_bytes(total_size)))
                                        .size(12.5)
                                        .color(Color32::from_gray(145)),
                                );
                            }

                            ui.add_space(20.0);
                            ui.separator();
                            ui.add_space(14.0);

                            if ui.button("Copiar selección (Ctrl+C)").clicked() {
                                action.request_copy = true;
                            }
                            ui.add_space(6.0);
                            if ui.button("Cortar selección (Ctrl+X)").clicked() {
                                action.request_cut = true;
                            }
                            ui.add_space(6.0);
                            if ui
                                .button(RichText::new("Mover a la papelera (Supr)").color(Color32::from_rgb(255, 115, 115)))
                                .clicked()
                            {
                                action.request_trash = true;
                            }
                        });
                    });
                } else if let Some(last_col) = state.columns.last() {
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
                                                } else if let Some(sys_tex) = system_icons.get_file_icon(ui.ctx(), item) {
                                                    SystemIconTheme::paint_icon(ui.painter(), p_rect.shrink(16.0), sys_tex);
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

                                                if ui.button("Vista Previa (Espacio)").clicked() {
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

    if let Some(col_idx) = new_active_col {
        state.active_column_idx = col_idx;
    }

    if let Some((col_idx, sub_path)) = open_sub_dir {
        state.columns.truncate(col_idx + 1);
        let mut sub_items = read_directory(&sub_path, show_hidden);
        sort_items(&mut sub_items, config.sort_by, config.sort_ascending);
        state.columns.push(ColumnData {
            dir_path: sub_path,
            items: sub_items,
            selected_path: None,
            width: config
                .column_view_width
                .clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH),
        });
    } else if let Some(col_idx) = clear_after_col {
        state.columns.truncate(col_idx + 1);
    }

    if !state.columns.is_empty() {
        state.active_column_idx = state.active_column_idx.min(state.columns.len() - 1);
    }

    action
}

fn compute_column_autofit_width(
    painter: &egui::Painter,
    col: &ColumnData,
    tag_manager: &TagManager,
) -> f32 {
    let font = FontId::proportional(13.0);
    let folder_name = crate::fs::platform::path_display_name(&col.dir_path);

    let mut max_w = painter
        .layout_no_wrap(folder_name, font.clone(), Color32::WHITE)
        .size()
        .x
        + 48.0;

    for item in &col.items {
        let tags = tag_manager.get_tags_for_path(&item.path);
        let tag_extra = if tags.is_empty() {
            0.0
        } else {
            tags.len().min(2) as f32 * 7.0 + 2.0
        };
        let right_extra = if item.is_dir { 26.0 } else { 16.0 };
        let text_w = painter
            .layout_no_wrap(item.name.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        // 6 (left pad) + tag_extra + 28 (icon) + text_w + right_extra + 8 (row margin)
        let needed = 6.0 + tag_extra + 28.0 + text_w + right_extra + 8.0;
        if needed > max_w {
            max_w = needed;
        }
    }

    max_w.clamp(COLUMN_VIEW_MIN_WIDTH, COLUMN_VIEW_MAX_WIDTH)
}
