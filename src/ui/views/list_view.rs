use std::collections::HashSet;
use std::path::{Path, PathBuf};
use egui::{Color32, FontId, Rect, Sense, Stroke, Ui};
use crate::config::{ListColumnWidths, SortBy};
use crate::fs::entry::FileItem;
use crate::fs::scanner::group_items_by_date;
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::fs::cloud::{effective_cloud_status, CloudStatus};
use crate::fs::drives::DriveItem;
use crate::ui::icons::{draw_cloud_status_badge, draw_file_icon, draw_folder_icon, draw_small_arrow};
use crate::ui::system_icons::SystemIconTheme;
use crate::ui::views::{
    draw_date_group_header, selection_mode_from_modifiers, truncate_text_to_width,
    DragPayloadPaths, SelectionMode,
};

pub struct ListViewAction {
    pub selected: Option<(FileItem, SelectionMode)>,
    pub activated: Option<FileItem>,
    pub open_in_new_tab: Option<PathBuf>,
    pub right_clicked: Option<FileItem>,
    pub empty_space_clicked: bool,
    pub empty_space_right_clicked: bool,
    pub move_items: Option<(Vec<PathBuf>, PathBuf)>,
    pub sort_by_clicked: Option<SortBy>,
    pub columns_changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn render_list_view(
    ui: &mut Ui,
    items: &[FileItem],
    selected_paths: &HashSet<PathBuf>,
    scroll_to_path: Option<&Path>,
    tag_manager: &TagManager,
    thumbnail_manager: &mut ThumbnailManager,
    system_icons: &mut SystemIconTheme,
    sort_by: SortBy,
    sort_ascending: bool,
    col_widths: &mut ListColumnWidths,
    cloud_drives: &[DriveItem],
) -> ListViewAction {
    let mut action = ListViewAction {
        selected: None,
        activated: None,
        open_in_new_tab: None,
        right_clicked: None,
        empty_space_clicked: false,
        empty_space_right_clicked: false,
        move_items: None,
        sort_by_clicked: None,
        columns_changed: false,
    };

    col_widths.clamp_in_place();

    let multi_drag_paths: Vec<PathBuf> = if selected_paths.len() > 1 {
        items
            .iter()
            .filter(|i| selected_paths.contains(&i.path))
            .map(|i| i.path.clone())
            .collect()
    } else {
        Vec::new()
    };

    let viewport_w = ui.available_width();
    let viewport_h = ui.available_height();
    let table_w = (col_widths.total_width() + 12.0).max(viewport_w);
    let header_height = 26.0;
    let body_max_h = (viewport_h - header_height - 20.0).max(80.0);

    let mut active_guide_x: Option<f32> = None;
    let mut rows_inner_rect = Rect::NOTHING;

    egui::ScrollArea::horizontal()
        .id_salt("list_view_hscroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(table_w);

                // Sticky clickable & resizable Table Header aligned with row columns
                let (header_rect, _) = ui.allocate_exact_size(
                    egui::vec2(table_w, header_height),
                    Sense::hover(),
                );

                let name_left = header_rect.left();
                let name_right = name_left + col_widths.name;
                let size_right = name_right + col_widths.size;
                let date_right = size_right + col_widths.date;
                let kind_right = date_right + col_widths.kind;

                let name_rect = Rect::from_min_max(
                    egui::pos2(name_left + 4.0, header_rect.top()),
                    egui::pos2((name_right - 5.0).max(name_left + 20.0), header_rect.bottom()),
                );
                let size_rect = Rect::from_min_max(
                    egui::pos2(name_right + 5.0, header_rect.top()),
                    egui::pos2((size_right - 5.0).max(name_right + 16.0), header_rect.bottom()),
                );
                let date_rect = Rect::from_min_max(
                    egui::pos2(size_right + 5.0, header_rect.top()),
                    egui::pos2((date_right - 5.0).max(size_right + 16.0), header_rect.bottom()),
                );
                let kind_rect = Rect::from_min_max(
                    egui::pos2(date_right + 5.0, header_rect.top()),
                    egui::pos2((kind_right - 5.0).max(date_right + 16.0), header_rect.bottom()),
                );

                let headers = [
                    (name_rect, "Nombre", SortBy::Name, egui::Align2::LEFT_CENTER),
                    (size_rect, "Tamaño", SortBy::Size, egui::Align2::RIGHT_CENTER),
                    (date_rect, "Modificado", SortBy::Date, egui::Align2::RIGHT_CENTER),
                    (kind_rect, "Tipo", SortBy::Type, egui::Align2::RIGHT_CENTER),
                ];

                let header_font = FontId::proportional(12.5);
                for (col_rect, title, col_sort, align) in headers {
                    let is_active = sort_by == col_sort;
                    let resp = ui.interact(
                        col_rect,
                        ui.scope_id().with(("list_header", title)),
                        Sense::click(),
                    );

                    if resp.hovered() {
                        ui.painter().rect_filled(
                            col_rect,
                            4.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                        );
                    }

                    let text_col = if is_active {
                        Color32::from_rgb(110, 185, 255)
                    } else if resp.hovered() {
                        Color32::WHITE
                    } else {
                        Color32::from_gray(190)
                    };

                    match align {
                        egui::Align2::LEFT_CENTER => {
                            let tx = (name_left + 50.0).min(col_rect.right() - 16.0).max(col_rect.left() + 4.0);
                            let arrow_pad = if is_active { 16.0 } else { 4.0 };
                            let avail_w = (col_rect.right() - tx - arrow_pad).max(8.0);
                            let label = truncate_text_to_width(ui.painter(), title, &header_font, avail_w);
                            let galley = ui.painter().layout_no_wrap(label, header_font.clone(), text_col);
                            let text_w = galley.size().x;
                            let text_h = galley.size().y;
                            ui.painter().galley(
                                egui::pos2(tx, col_rect.center().y - text_h * 0.5),
                                galley,
                                text_col,
                            );
                            if is_active {
                                draw_small_arrow(
                                    ui.painter(),
                                    egui::pos2(tx + text_w + 9.0, col_rect.center().y),
                                    sort_ascending,
                                    text_col,
                                );
                            }
                        }
                        _ => {
                            let right_pad = if is_active { 16.0 } else { 4.0 };
                            let avail_w = (col_rect.width() - right_pad - 4.0).max(8.0);
                            let label = truncate_text_to_width(ui.painter(), title, &header_font, avail_w);
                            let galley = ui.painter().layout_no_wrap(label, header_font.clone(), text_col);
                            let text_w = galley.size().x;
                            let text_h = galley.size().y;
                            let tx = col_rect.right() - right_pad - text_w;
                            ui.painter().galley(
                                egui::pos2(tx, col_rect.center().y - text_h * 0.5),
                                galley,
                                text_col,
                            );
                            if is_active {
                                draw_small_arrow(
                                    ui.painter(),
                                    egui::pos2(col_rect.right() - 8.0, col_rect.center().y),
                                    sort_ascending,
                                    text_col,
                                );
                            }
                        }
                    }

                    if resp.clicked() {
                        action.sort_by_clicked = Some(col_sort);
                    }
                }

                // Interactive column resize dividers (drag to resize, double-click to auto-fit)
                let divider_positions = [
                    (0usize, name_right),
                    (1usize, size_right),
                    (2usize, date_right),
                    (3usize, kind_right),
                ];

                for (div_idx, div_x) in divider_positions {
                    let handle_rect = Rect::from_min_max(
                        egui::pos2(div_x - 5.0, header_rect.top()),
                        egui::pos2(div_x + 5.0, header_rect.bottom()),
                    );
                    let div_resp = ui.interact(
                        handle_rect,
                        ui.scope_id().with(("list_col_divider", div_idx)),
                        Sense::click_and_drag(),
                    );

                    let active = div_resp.hovered() || div_resp.dragged();
                    if active {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }

                    let line_stroke = if active {
                        Stroke::new(2.0, Color32::from_rgb(100, 180, 255))
                    } else {
                        Stroke::new(1.0, Color32::from_white_alpha(28))
                    };
                    ui.painter().line_segment(
                        [
                            egui::pos2(div_x, header_rect.top() + 3.0),
                            egui::pos2(div_x, header_rect.bottom() - 3.0),
                        ],
                        line_stroke,
                    );

                    if div_resp.dragged() {
                        let dx = div_resp.drag_delta().x;
                        match div_idx {
                            0 => col_widths.name = (col_widths.name + dx).clamp(ListColumnWidths::NAME_MIN, ListColumnWidths::NAME_MAX),
                            1 => col_widths.size = (col_widths.size + dx).clamp(ListColumnWidths::SIZE_MIN, ListColumnWidths::SIZE_MAX),
                            2 => col_widths.date = (col_widths.date + dx).clamp(ListColumnWidths::DATE_MIN, ListColumnWidths::DATE_MAX),
                            3 => col_widths.kind = (col_widths.kind + dx).clamp(ListColumnWidths::KIND_MIN, ListColumnWidths::KIND_MAX),
                            _ => {}
                        }
                        active_guide_x = Some(div_x + dx);
                    }

                    if div_resp.drag_stopped() {
                        action.columns_changed = true;
                    }

                    if div_resp.double_clicked() {
                        autofit_list_column(ui.painter(), items, col_widths, div_idx);
                        action.columns_changed = true;
                    }

                    div_resp.on_hover_text("Arrastra para cambiar el ancho · Doble clic para ajustar al contenido");
                }

                ui.separator();

                let scroll_resp = egui::ScrollArea::vertical()
                    .id_salt("list_view_vscroll")
                    .auto_shrink([false, false])
                    .max_height(body_max_h)
                    .show(ui, |ui| {
                        ui.set_width(table_w);

                        if sort_by == SortBy::Date {
                            let groups = group_items_by_date(items);
                            for (group_idx, (group, group_items)) in groups.into_iter().enumerate() {
                                draw_date_group_header(ui, &group.label(), group_items.len(), table_w, group_idx == 0);
                                for item in group_items {
                                    render_list_row(
                                        ui,
                                        item,
                                        table_w,
                                        col_widths,
                                        selected_paths,
                                        scroll_to_path,
                                        &multi_drag_paths,
                                        tag_manager,
                                        thumbnail_manager,
                                        system_icons,
                                        cloud_drives,
                                        &mut action,
                                    );
                                }
                            }
                        } else {
                            for item in items {
                                render_list_row(
                                    ui,
                                    item,
                                    table_w,
                                    col_widths,
                                    selected_paths,
                                    scroll_to_path,
                                    &multi_drag_paths,
                                    tag_manager,
                                    thumbnail_manager,
                                    system_icons,
                                    cloud_drives,
                                    &mut action,
                                );
                            }
                        }

                        // Allocate remaining vertical space for clicking empty space
                        let avail_h = ui.available_height().max(40.0);
                        let (space_rect, space_resp) =
                            ui.allocate_exact_size(egui::vec2(table_w, avail_h), Sense::click());
                        if space_resp.clicked() {
                            action.empty_space_clicked = true;
                        }
                        if space_resp.secondary_clicked() {
                            action.empty_space_right_clicked = true;
                        }
                        let _ = space_rect;
                    });

                rows_inner_rect = scroll_resp.inner_rect;

                // Vertical guide line while actively dragging a column divider
                if let Some(guide_x) = active_guide_x {
                    ui.painter().line_segment(
                        [
                            egui::pos2(guide_x, header_rect.bottom()),
                            egui::pos2(guide_x, rows_inner_rect.bottom()),
                        ],
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(100, 180, 255, 115)),
                    );
                }
            });
        });

    if rows_inner_rect.contains(ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(-1.0, -1.0))))
        && ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Secondary))
        && action.right_clicked.is_none()
    {
        action.empty_space_right_clicked = true;
    }

    action
}

fn autofit_list_column(
    painter: &egui::Painter,
    items: &[FileItem],
    col_widths: &mut ListColumnWidths,
    col_idx: usize,
) {
    let header_font = FontId::proportional(12.5);
    match col_idx {
        0 => {
            let row_font = FontId::proportional(13.0);
            let mut max_w = painter
                .layout_no_wrap("Nombre".to_string(), header_font, Color32::WHITE)
                .size()
                .x
                + 74.0;
            for item in items {
                let text_w = painter
                    .layout_no_wrap(item.name.clone(), row_font.clone(), Color32::WHITE)
                    .size()
                    .x;
                max_w = max_w.max(text_w + 68.0);
            }
            col_widths.name = max_w.clamp(ListColumnWidths::NAME_MIN, ListColumnWidths::NAME_MAX);
        }
        1 => {
            let row_font = FontId::proportional(12.0);
            let mut max_w = painter
                .layout_no_wrap("Tamaño".to_string(), header_font, Color32::WHITE)
                .size()
                .x
                + 30.0;
            for item in items {
                let text_w = painter
                    .layout_no_wrap(item.formatted_size(), row_font.clone(), Color32::WHITE)
                    .size()
                    .x;
                max_w = max_w.max(text_w + 22.0);
            }
            col_widths.size = max_w.clamp(ListColumnWidths::SIZE_MIN, ListColumnWidths::SIZE_MAX);
        }
        2 => {
            let row_font = FontId::proportional(12.0);
            let mut max_w = painter
                .layout_no_wrap("Modificado".to_string(), header_font, Color32::WHITE)
                .size()
                .x
                + 30.0;
            for item in items {
                let text_w = painter
                    .layout_no_wrap(item.formatted_modified(), row_font.clone(), Color32::WHITE)
                    .size()
                    .x;
                max_w = max_w.max(text_w + 22.0);
            }
            col_widths.date = max_w.clamp(ListColumnWidths::DATE_MIN, ListColumnWidths::DATE_MAX);
        }
        3 => {
            let row_font = FontId::proportional(12.0);
            let mut max_w = painter
                .layout_no_wrap("Tipo".to_string(), header_font, Color32::WHITE)
                .size()
                .x
                + 30.0;
            for item in items {
                let text_w = painter
                    .layout_no_wrap(item.category.display_name().to_string(), row_font.clone(), Color32::WHITE)
                    .size()
                    .x;
                max_w = max_w.max(text_w + 22.0);
            }
            col_widths.kind = max_w.clamp(ListColumnWidths::KIND_MIN, ListColumnWidths::KIND_MAX);
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn render_list_row(
    ui: &mut Ui,
    item: &FileItem,
    table_w: f32,
    col_widths: &ListColumnWidths,
    selected_paths: &HashSet<PathBuf>,
    scroll_to_path: Option<&Path>,
    multi_drag_paths: &[PathBuf],
    tag_manager: &TagManager,
    thumbnail_manager: &mut ThumbnailManager,
    system_icons: &mut SystemIconTheme,
    cloud_drives: &[DriveItem],
    action: &mut ListViewAction,
) {
    let row_height = 28.0;
    let is_selected = selected_paths.contains(&item.path);
    let tags = tag_manager.get_tags_for_path(&item.path);

    let (row_rect, full_row_resp) = ui.allocate_exact_size(
        egui::vec2(table_w, row_height),
        Sense::click_and_drag(),
    );
    if scroll_to_path == Some(item.path.as_path()) {
        ui.scroll_to_rect(row_rect, None);
    }

    // Drag & Drop Source (drag all selected items if dragging part of a multi-selection)
    let drag_payload = if is_selected && multi_drag_paths.len() > 1 {
        DragPayloadPaths(multi_drag_paths.to_vec())
    } else {
        DragPayloadPaths(vec![item.path.clone()])
    };
    full_row_resp.dnd_set_drag_payload(drag_payload);

    // Drag & Drop Target (if item is directory)
    // NOTE: Must use dnd_hover_payload / dnd_release_payload (contains_pointer),
    // because hovered() is always false in egui while another widget is being dragged.
    let is_drag_target = item.is_dir
        && full_row_resp
            .dnd_hover_payload::<DragPayloadPaths>()
            .map_or(false, |src| {
                src.0
                    .iter()
                    .any(|p| *p != item.path && p.parent() != Some(item.path.as_path()))
            });

    if item.is_dir {
        if let Some(src_payload) = full_row_resp.dnd_release_payload::<DragPayloadPaths>() {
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
    } else if let Some(sys_tex) = system_icons.get_file_icon(ui.ctx(), item) {
        SystemIconTheme::paint_icon(ui.painter(), mini_icon_rect, sys_tex);
    } else if item.is_dir {
        draw_folder_icon(ui.painter(), mini_icon_rect);
    } else {
        draw_file_icon(ui.painter(), mini_icon_rect, item);
    }

    // Column boundaries aligned strictly to col_widths
    let name_right = row_rect.left() + col_widths.name;
    let size_right = name_right + col_widths.size;
    let date_right = size_right + col_widths.date;
    let kind_right = date_right + col_widths.kind;

    // Name (dynamically truncated to exact pixel width of the Name column)
    let name_color = if is_selected {
        Color32::from_rgb(100, 180, 255)
    } else {
        Color32::from_gray(230)
    };

    let name_x = row_rect.left() + 54.0;
    let name_font = FontId::proportional(13.0);
    let cloud_status = effective_cloud_status(item.cloud_status, &item.path, cloud_drives);
    let badge_reserve = if cloud_status != CloudStatus::None { 18.0 } else { 0.0 };
    let avail_name_w = (name_right - name_x - 10.0 - badge_reserve).max(16.0);
    let display_name = truncate_text_to_width(ui.painter(), &item.name, &name_font, avail_name_w);

    ui.painter().text(
        egui::pos2(name_x, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        display_name,
        name_font,
        name_color,
    );

    if cloud_status != CloudStatus::None {
        draw_cloud_status_badge(
            ui.painter(),
            egui::pos2(name_right - 13.0, row_rect.center().y),
            6.2,
            cloud_status,
            false,
        );
    }

    let meta_font = FontId::proportional(12.0);

    // Size
    let size_text = truncate_text_to_width(
        ui.painter(),
        &item.formatted_size(),
        &meta_font,
        (col_widths.size - 16.0).max(16.0),
    );
    ui.painter().text(
        egui::pos2(size_right - 10.0, row_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        size_text,
        meta_font.clone(),
        Color32::from_gray(160),
    );

    // Date
    let date_text = truncate_text_to_width(
        ui.painter(),
        &item.formatted_modified(),
        &meta_font,
        (col_widths.date - 16.0).max(16.0),
    );
    ui.painter().text(
        egui::pos2(date_right - 10.0, row_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        date_text,
        meta_font.clone(),
        Color32::from_gray(160),
    );

    // Type
    let kind_text = truncate_text_to_width(
        ui.painter(),
        item.category.display_name(),
        &meta_font,
        (col_widths.kind - 16.0).max(16.0),
    );
    ui.painter().text(
        egui::pos2(kind_right - 10.0, row_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        kind_text,
        meta_font,
        Color32::from_gray(140),
    );

    // Interactions
    if full_row_resp.clicked() {
        let mode = selection_mode_from_modifiers(ui.input(|i| i.modifiers));
        action.selected = Some((item.clone(), mode));
    }

    if full_row_resp.double_clicked() {
        action.activated = Some(item.clone());
    }

    if full_row_resp.middle_clicked() && item.is_dir {
        action.open_in_new_tab = Some(item.path.clone());
    }

    if full_row_resp.secondary_clicked() {
        action.right_clicked = Some(item.clone());
    }
}
