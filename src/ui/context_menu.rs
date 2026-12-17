use std::path::PathBuf;
use egui::{Color32, RichText, Sense};
use crate::config::SortBy;
use crate::fs::cloud::{effective_cloud_status, is_path_in_cloud_drive, CloudStatus};
use crate::fs::drives::DriveItem;
use crate::fs::entry::FileItem;
use crate::fs::open_with::{find_apps_for_path, AppEntry, OpenWithDiscovery};
use crate::fs::operations::{archive_stem, is_extractable_archive};
use crate::fs::tags::TagManager;
use crate::ui::icons::render_context_menu_item;
use crate::ui::system_icons::SystemIconTheme;

pub struct ContextMenuState {
    pub is_open: bool,
    pub item: Option<FileItem>,
    pub selected_paths: Vec<PathBuf>,
    pub position: egui::Pos2,
    pub target_folder: PathBuf,
    pub target_column_idx: Option<usize>,
    pub open_with_submenu_open: bool,
    pub open_with_cached_path: Option<PathBuf>,
    pub open_with_apps: OpenWithDiscovery,
}

impl Default for ContextMenuState {
    fn default() -> Self {
        Self {
            is_open: false,
            item: None,
            selected_paths: Vec::new(),
            position: egui::Pos2::ZERO,
            target_folder: PathBuf::new(),
            target_column_idx: None,
            open_with_submenu_open: false,
            open_with_cached_path: None,
            open_with_apps: OpenWithDiscovery::default(),
        }
    }
}

pub enum ContextMenuAction {
    Open(FileItem),
    OpenWithApp(PathBuf, AppEntry),
    OpenWithDialog(FileItem),
    OpenInNewTab(PathBuf),
    Preview(FileItem),
    ExtractHere(PathBuf),
    ExtractToFolder(PathBuf),
    Copy(Vec<PathBuf>),
    Cut(Vec<PathBuf>),
    Paste(PathBuf),
    CopyPaths(Vec<PathBuf>),
    SelectAll(Option<usize>),
    Rename(FileItem),
    Trash(Vec<PathBuf>),
    AddFavorite(PathBuf),
    RemoveFavorite(PathBuf),
    NewFolder(PathBuf),
    SortBy(SortBy),
    ToggleSortDirection,
    Refresh,
    Properties(PathBuf),
    CloudFreeUpSpace(Vec<PathBuf>),
    CloudKeepAlwaysLocal(Vec<PathBuf>),
    CloudDownloadNow(Vec<PathBuf>),
}

fn truncate_title(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars {
        let truncated: String = text.chars().take(max_chars.saturating_sub(2)).collect();
        format!("{}…", truncated)
    } else {
        text.to_string()
    }
}

#[allow(dead_code)]
pub fn should_close_context_menu(
    menu_rect: egui::Rect,
    any_pressed: bool,
    pointer_pos: Option<egui::Pos2>,
    escape_pressed: bool,
) -> bool {
    should_close_context_menu_with_submenu(menu_rect, None, any_pressed, pointer_pos, escape_pressed)
}

pub fn should_close_context_menu_with_submenu(
    menu_rect: egui::Rect,
    submenu_rect: Option<egui::Rect>,
    any_pressed: bool,
    pointer_pos: Option<egui::Pos2>,
    escape_pressed: bool,
) -> bool {
    if escape_pressed {
        return true;
    }
    if !any_pressed {
        return false;
    }
    match pointer_pos {
        Some(pos) => {
            let in_menu = menu_rect.contains(pos);
            let in_submenu = submenu_rect.map_or(false, |r| r.contains(pos));
            !in_menu && !in_submenu
        }
        None => true,
    }
}

pub fn render_context_menu(
    ctx: &egui::Context,
    state: &mut ContextMenuState,
    tag_manager: &mut TagManager,
    system_icons: &mut SystemIconTheme,
    favorites: &[PathBuf],
    clipboard_count: usize,
    can_select_all: bool,
    sort_by: SortBy,
    sort_ascending: bool,
    cloud_drives: &[DriveItem],
) -> Option<ContextMenuAction> {
    if !state.is_open {
        state.open_with_submenu_open = false;
        return None;
    }

    let has_clipboard = clipboard_count > 0;
    let mut action = None;
    let mut close_menu = false;
    let mut open_with_row_rect: Option<egui::Rect> = None;
    let mut open_with_item: Option<FileItem> = None;
    let mut hovered_open_with = false;

    let area_resp = egui::Area::new(egui::Id::unique("file_context_menu"))
        .fixed_pos(state.position)
        .constrain(true)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style())
                .fill(Color32::from_rgb(26, 28, 35))
                .corner_radius(egui::CornerRadius::same(8))
                .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(35)))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 14,
                    spread: 2,
                    color: Color32::from_black_alpha(160),
                })
                .show(ui, |ui| {
                    ui.set_width(235.0);

                    if let Some(item) = &state.item {
                        let item = item.clone();
                        let multi_paths = if state.selected_paths.len() > 1 {
                            state.selected_paths.clone()
                        } else {
                            vec![item.path.clone()]
                        };
                        let is_multi = multi_paths.len() > 1;

                        let display_title = if is_multi {
                            format!("{} elementos seleccionados", multi_paths.len())
                        } else {
                            truncate_title(&item.name, 24)
                        };

                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(display_title)
                                    .strong()
                                    .size(12.0)
                                    .color(Color32::from_gray(210)),
                            );
                        });
                        ui.add_space(2.0);
                        ui.separator();

                        // Tags Section: Finder style horizontal color dots
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(RichText::new("Etiquetas:").size(11.0).color(Color32::from_gray(150)));
                            let defs = tag_manager.data.definitions.clone();
                            for def in defs {
                                let all_have_tag = multi_paths
                                    .iter()
                                    .all(|p| tag_manager.has_tag(p, &def.id));
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());

                                let color = def.to_egui_color();
                                ui.painter().circle_filled(rect.center(), 5.5, color);

                                if all_have_tag {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        6.0,
                                        egui::Stroke::new(1.8, Color32::WHITE),
                                    );
                                }

                                if resp.clicked() {
                                    if is_multi {
                                        for p in &multi_paths {
                                            if all_have_tag {
                                                if tag_manager.has_tag(p, &def.id) {
                                                    tag_manager.toggle_tag(p, &def.id);
                                                }
                                            } else if !tag_manager.has_tag(p, &def.id) {
                                                tag_manager.toggle_tag(p, &def.id);
                                            }
                                        }
                                    } else {
                                        tag_manager.toggle_tag(&item.path, &def.id);
                                    }
                                }

                                resp.on_hover_text(format!("Etiqueta: {}", def.name));
                            }
                        });

                        ui.separator();

                        if !is_multi {
                            // Single-item actions
                            if render_context_menu_item(ui, "preview", "Vista Previa", Some("Espacio"), true).clicked() {
                                action = Some(ContextMenuAction::Preview(item.clone()));
                                close_menu = true;
                            }

                            if render_context_menu_item(ui, "open", "Abrir", None, true).clicked() {
                                action = Some(ContextMenuAction::Open(item.clone()));
                                close_menu = true;
                            }

                            if !item.is_dir {
                                let open_with_resp = render_context_menu_item(
                                    ui,
                                    "open_with",
                                    "Abrir con",
                                    Some("▶"),
                                    true,
                                );
                                open_with_row_rect = Some(open_with_resp.rect);
                                open_with_item = Some(item.clone());
                                if open_with_resp.hovered() {
                                    hovered_open_with = true;
                                    state.open_with_submenu_open = true;
                                }
                                if open_with_resp.clicked() {
                                    action = Some(ContextMenuAction::OpenWithDialog(item.clone()));
                                    close_menu = true;
                                }
                            }

                            if item.is_dir {
                                if render_context_menu_item(ui, "open_in_tab", "Abrir en nueva pestaña", Some("Ctrl+T"), true).clicked() {
                                    action = Some(ContextMenuAction::OpenInNewTab(item.path.clone()));
                                    close_menu = true;
                                }
                            } else if is_extractable_archive(&item.path) {
                                ui.separator();
                                if render_context_menu_item(ui, "extract_here", "Extraer aquí", None, true).clicked() {
                                    action = Some(ContextMenuAction::ExtractHere(item.path.clone()));
                                    close_menu = true;
                                }
                                let stem = archive_stem(&item.path);
                                let short_stem = if stem.chars().count() > 14 {
                                    let t: String = stem.chars().take(12).collect();
                                    format!("{}…/", t)
                                } else {
                                    format!("{}/", stem)
                                };
                                if render_context_menu_item(
                                    ui,
                                    "extract_folder",
                                    &format!("Extraer en {}", short_stem),
                                    None,
                                    true,
                                )
                                .clicked()
                                {
                                    action = Some(ContextMenuAction::ExtractToFolder(item.path.clone()));
                                    close_menu = true;
                                }
                            }

                            ui.separator();
                        }

                        let eff_cloud = effective_cloud_status(item.cloud_status, &item.path, cloud_drives);
                        if eff_cloud != CloudStatus::None || is_path_in_cloud_drive(&item.path, cloud_drives) {
                            if !is_multi && eff_cloud == CloudStatus::CloudOnly && !item.is_dir {
                                if render_context_menu_item(ui, "cloud_download", "Descargar de la nube", None, true).clicked() {
                                    action = Some(ContextMenuAction::CloudDownloadNow(multi_paths.clone()));
                                    close_menu = true;
                                }
                            }
                            let free_label = if !is_multi && item.is_dir {
                                "Limpiar carpeta (enviar a la nube)"
                            } else {
                                "Liberar espacio (enviar a la nube)"
                            };
                            if render_context_menu_item(ui, "cloud_free", free_label, None, true).clicked() {
                                action = Some(ContextMenuAction::CloudFreeUpSpace(multi_paths.clone()));
                                close_menu = true;
                            }
                            if render_context_menu_item(ui, "cloud_pin", "Mantener siempre en este dispositivo", None, true).clicked() {
                                action = Some(ContextMenuAction::CloudKeepAlwaysLocal(multi_paths.clone()));
                                close_menu = true;
                            }
                            ui.separator();
                        }

                        let cut_label = if is_multi {
                            format!("Cortar ({})", multi_paths.len())
                        } else {
                            "Cortar".to_string()
                        };
                        if render_context_menu_item(ui, "cut", &cut_label, Some("Ctrl+X"), true).clicked() {
                            action = Some(ContextMenuAction::Cut(multi_paths.clone()));
                            close_menu = true;
                        }

                        let copy_label = if is_multi {
                            format!("Copiar ({})", multi_paths.len())
                        } else {
                            "Copiar".to_string()
                        };
                        if render_context_menu_item(ui, "copy", &copy_label, Some("Ctrl+C"), true).clicked() {
                            action = Some(ContextMenuAction::Copy(multi_paths.clone()));
                            close_menu = true;
                        }

                        let copy_path_label = if is_multi {
                            "Copiar rutas completas"
                        } else {
                            "Copiar ruta completa"
                        };
                        if render_context_menu_item(ui, "copy_path", copy_path_label, None, true).clicked() {
                            action = Some(ContextMenuAction::CopyPaths(multi_paths.clone()));
                            close_menu = true;
                        }

                        if !is_multi && item.is_dir && has_clipboard {
                            let paste_label = if clipboard_count > 1 {
                                format!("Pegar dentro ({})", clipboard_count)
                            } else {
                                "Pegar dentro".to_string()
                            };
                            if render_context_menu_item(ui, "paste", &paste_label, Some("Ctrl+V"), true).clicked() {
                                action = Some(ContextMenuAction::Paste(item.path.clone()));
                                close_menu = true;
                            }
                        }

                        if render_context_menu_item(ui, "select_all", "Seleccionar todo", Some("Ctrl+A"), can_select_all).clicked()
                            && can_select_all
                        {
                            action = Some(ContextMenuAction::SelectAll(state.target_column_idx));
                            close_menu = true;
                        }

                        if is_path_in_cloud_drive(&state.target_folder, cloud_drives) {
                            ui.separator();
                            if render_context_menu_item(ui, "cloud_free", "Limpiar carpeta (enviar a la nube)", None, true).clicked() {
                                action = Some(ContextMenuAction::CloudFreeUpSpace(vec![state.target_folder.clone()]));
                                close_menu = true;
                            }
                            if render_context_menu_item(ui, "cloud_pin", "Mantener carpeta en este dispositivo", None, true).clicked() {
                                action = Some(ContextMenuAction::CloudKeepAlwaysLocal(vec![state.target_folder.clone()]));
                                close_menu = true;
                            }
                        }

                        ui.separator();

                        if !is_multi {
                            if render_context_menu_item(ui, "rename", "Renombrar", Some("F2"), true).clicked() {
                                action = Some(ContextMenuAction::Rename(item.clone()));
                                close_menu = true;
                            }
                        }

                        let trash_label = if is_multi {
                            format!("Mover a la papelera ({})", multi_paths.len())
                        } else {
                            "Mover a la papelera".to_string()
                        };
                        if render_context_menu_item(ui, "trash", &trash_label, Some("Supr"), true).clicked() {
                            action = Some(ContextMenuAction::Trash(multi_paths.clone()));
                            close_menu = true;
                        }

                        if !is_multi && item.is_dir {
                            let is_fav = favorites.contains(&item.path);
                            let (fav_icon, fav_label) = if is_fav {
                                ("favorite_remove", "Quitar de Favoritos")
                            } else {
                                ("favorite", "Anclar a Favoritos")
                            };
                            if render_context_menu_item(ui, fav_icon, fav_label, None, true).clicked() {
                                action = Some(if is_fav {
                                    ContextMenuAction::RemoveFavorite(item.path.clone())
                                } else {
                                    ContextMenuAction::AddFavorite(item.path.clone())
                                });
                                close_menu = true;
                            }
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "remove_tags", "Quitar todas las etiquetas", None, true).clicked() {
                            for p in &multi_paths {
                                tag_manager.remove_all_tags_for_path(p);
                            }
                            close_menu = true;
                        }

                        if !is_multi {
                            ui.separator();
                            if render_context_menu_item(ui, "properties", "Propiedades", Some("Alt+Enter"), true).clicked() {
                                action = Some(ContextMenuAction::Properties(item.path.clone()));
                                close_menu = true;
                            }
                        }
                    } else {
                        // Empty space context menu
                        let folder_name =
                            crate::fs::platform::path_display_name(&state.target_folder);
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            let (f_rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                            let fc = f_rect.center();
                            let body = egui::Rect::from_center_size(fc + egui::vec2(0.0, 1.0), egui::vec2(12.0, 8.5));
                            let tab = egui::Rect::from_min_size(body.left_top() + egui::vec2(0.0, -2.0), egui::vec2(5.0, 2.0));
                            ui.painter().rect_filled(tab, 1.0, Color32::from_rgb(75, 150, 235));
                            ui.painter().rect_filled(body, 1.5, Color32::from_rgb(95, 175, 250));
                            ui.label(
                                RichText::new(truncate_title(&folder_name, 22))
                                    .strong()
                                    .size(12.0)
                                    .color(Color32::from_gray(210)),
                            );
                        });
                        ui.add_space(2.0);
                        ui.separator();

                        if render_context_menu_item(ui, "new_folder", "Nueva carpeta", Some("Ctrl+Shift+N"), true).clicked() {
                            action = Some(ContextMenuAction::NewFolder(state.target_folder.clone()));
                            close_menu = true;
                        }

                        let is_folder_fav = favorites.contains(&state.target_folder);
                        let (folder_fav_icon, folder_fav_label) = if is_folder_fav {
                            ("favorite_remove", "Quitar carpeta de Favoritos")
                        } else {
                            ("favorite", "Anclar carpeta a Favoritos")
                        };
                        if render_context_menu_item(ui, folder_fav_icon, folder_fav_label, None, true).clicked() {
                            action = Some(if is_folder_fav {
                                ContextMenuAction::RemoveFavorite(state.target_folder.clone())
                            } else {
                                ContextMenuAction::AddFavorite(state.target_folder.clone())
                            });
                            close_menu = true;
                        }

                        let paste_label = if clipboard_count > 1 {
                            format!("Pegar ({})", clipboard_count)
                        } else {
                            "Pegar".to_string()
                        };
                        if render_context_menu_item(ui, "paste", &paste_label, Some("Ctrl+V"), has_clipboard).clicked() && has_clipboard {
                            action = Some(ContextMenuAction::Paste(state.target_folder.clone()));
                            close_menu = true;
                        }

                        if render_context_menu_item(ui, "select_all", "Seleccionar todo", Some("Ctrl+A"), can_select_all).clicked()
                            && can_select_all
                        {
                            action = Some(ContextMenuAction::SelectAll(state.target_column_idx));
                            close_menu = true;
                        }

                        if is_path_in_cloud_drive(&state.target_folder, cloud_drives) {
                            ui.separator();
                            if render_context_menu_item(ui, "cloud_free", "Limpiar carpeta (enviar a la nube)", None, true).clicked() {
                                action = Some(ContextMenuAction::CloudFreeUpSpace(vec![state.target_folder.clone()]));
                                close_menu = true;
                            }
                            if render_context_menu_item(ui, "cloud_pin", "Mantener carpeta en este dispositivo", None, true).clicked() {
                                action = Some(ContextMenuAction::CloudKeepAlwaysLocal(vec![state.target_folder.clone()]));
                                close_menu = true;
                            }
                        }

                        ui.separator();

                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("ORDENAR POR")
                                    .size(10.5)
                                    .strong()
                                    .color(Color32::from_gray(135)),
                            );
                        });
                        ui.add_space(2.0);

                        for option in [SortBy::Name, SortBy::Date, SortBy::Size, SortBy::Type] {
                            let is_active = sort_by == option;
                            let icon = match option {
                                SortBy::Name => "sort_name",
                                SortBy::Date => "sort_date",
                                SortBy::Size => "sort_size",
                                SortBy::Type => "sort_type",
                            };
                            let dir_hint = if is_active {
                                Some(if sort_ascending { "Asc" } else { "Desc" })
                            } else {
                                None
                            };
                            if render_context_menu_item(ui, icon, option.label(), dir_hint, true).clicked() {
                                action = Some(ContextMenuAction::SortBy(option));
                                close_menu = true;
                            }
                        }

                        let flip_hint = Some(sort_by.direction_description(!sort_ascending));
                        if render_context_menu_item(ui, "sort_flip", "Invertir orden", flip_hint, true).clicked() {
                            action = Some(ContextMenuAction::ToggleSortDirection);
                            close_menu = true;
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "refresh", "Actualizar", None, true).clicked() {
                            action = Some(ContextMenuAction::Refresh);
                            close_menu = true;
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "properties", "Propiedades", Some("Alt+Enter"), true).clicked() {
                            action = Some(ContextMenuAction::Properties(state.target_folder.clone()));
                            close_menu = true;
                        }
                    }
                });
        });

    // Render "Abrir con" submenu if open
    let mut submenu_rect: Option<egui::Rect> = None;
    if state.open_with_submenu_open {
        if let (Some(row_rect), Some(target_item)) = (open_with_row_rect, open_with_item) {
            if state.open_with_cached_path.as_ref() != Some(&target_item.path) {
                state.open_with_apps = find_apps_for_path(&target_item.path);
                state.open_with_cached_path = Some(target_item.path.clone());
            }

            let screen_rect = ctx.viewport_rect();
            let submenu_width = 245.0;
            let x = if row_rect.right() + submenu_width + 8.0 <= screen_rect.right() {
                row_rect.right() + 2.0
            } else {
                (row_rect.left() - submenu_width - 2.0).max(screen_rect.left() + 4.0)
            };
            let submenu_pos = egui::pos2(x, row_rect.top() - 4.0);

            let sub_resp = egui::Area::new(egui::Id::unique("file_context_submenu_open_with"))
                .fixed_pos(submenu_pos)
                .constrain(true)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::menu(ui.style())
                        .fill(Color32::from_rgb(26, 28, 35))
                        .corner_radius(egui::CornerRadius::same(8))
                        .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(35)))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 6],
                            blur: 14,
                            spread: 2,
                            color: Color32::from_black_alpha(160),
                        })
                        .show(ui, |ui| {
                            ui.set_width(submenu_width);
                            let recommended = &state.open_with_apps.recommended_apps;

                            if recommended.is_empty() {
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new("Sin apps similares detectadas")
                                            .size(11.5)
                                            .color(Color32::from_gray(140)),
                                    );
                                });
                                ui.add_space(4.0);
                            } else {
                                egui::ScrollArea::vertical()
                                    .max_height(260.0)
                                    .show(ui, |ui| {
                                        for app in recommended.iter().take(12) {
                                            if render_open_with_app_row(ui, app, system_icons).clicked() {
                                                action = Some(ContextMenuAction::OpenWithApp(
                                                    target_item.path.clone(),
                                                    app.clone(),
                                                ));
                                                close_menu = true;
                                            }
                                        }
                                    });
                            }

                            ui.separator();
                            if render_context_menu_item(
                                ui,
                                "open_with",
                                "Elegir otra aplicación…",
                                None,
                                true,
                            )
                            .clicked()
                            {
                                action = Some(ContextMenuAction::OpenWithDialog(target_item.clone()));
                                close_menu = true;
                            }
                        });
                });

            submenu_rect = Some(sub_resp.response.rect);
        }
    }

    // Close menu when pressing anywhere outside its rectangles or pressing Escape
    let menu_rect = area_resp.response.rect;
    let (any_pressed, pointer_pos, escape_pressed) = ctx.input(|i| {
        (
            i.pointer.any_pressed(),
            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            i.key_pressed(egui::Key::Escape),
        )
    });

    // Close the submenu when the pointer moves elsewhere in the main menu
    if state.open_with_submenu_open && !hovered_open_with {
        if let Some(pos) = pointer_pos {
            let in_submenu = submenu_rect.map_or(false, |r| r.contains(pos));
            if !in_submenu && menu_rect.contains(pos) {
                state.open_with_submenu_open = false;
            }
        }
    }

    if should_close_context_menu_with_submenu(
        menu_rect,
        submenu_rect,
        any_pressed,
        pointer_pos,
        escape_pressed,
    ) {
        close_menu = true;
    }

    if close_menu {
        state.is_open = false;
        state.open_with_submenu_open = false;
    }

    action
}

fn render_open_with_app_row(
    ui: &mut egui::Ui,
    app: &AppEntry,
    system_icons: &mut SystemIconTheme,
) -> egui::Response {
    let height = 26.0;
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());

    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            4.0,
            Color32::from_rgba_unmultiplied(60, 120, 220, 60),
        );
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::vec2(16.0, 16.0),
    );
    let mut painted_icon = false;
    if let Some(icon_name) = &app.icon {
        if let Some(tex) = system_icons.get_app_icon(ui.ctx(), icon_name) {
            SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
            painted_icon = true;
        }
    }
    if !painted_icon {
        let c = icon_rect.center();
        ui.painter().rect_stroke(
            egui::Rect::from_center_size(c, egui::vec2(11.0, 10.0)),
            2.0,
            egui::Stroke::new(1.1, Color32::from_gray(175)),
            egui::StrokeKind::Inside,
        );
    }

    let text_color = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(225)
    };
    let display_name = truncate_title(&app.name, if app.is_default { 18 } else { 25 });
    ui.painter().text(
        egui::pos2(rect.left() + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        display_name,
        egui::FontId::proportional(12.5),
        text_color,
    );

    if app.is_default {
        ui.painter().text(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "Predet.",
            egui::FontId::proportional(10.5),
            Color32::from_rgb(130, 185, 255),
        );
    }

    resp
}
