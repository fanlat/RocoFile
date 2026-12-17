use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui};
use crate::config::AppConfig;
use crate::fs::drives::{DriveItem, DriveKind};
use crate::fs::tags::{TagDefinition, TagManager};
use crate::ui::easter_egg::draw_paw_icon;
use crate::ui::icons::draw_sidebar_icon;
use crate::ui::system_icons::SystemIconTheme;
use crate::ui::views::DragPayloadPaths;

pub struct SidebarAction {
    pub navigate_to: Option<PathBuf>,
    pub open_in_new_tab: Option<PathBuf>,
    pub filter_by_tag: Option<String>,
    pub move_items: Option<(Vec<PathBuf>, PathBuf)>,
    pub mount_drive: Option<DriveItem>,
    pub unmount_drive: Option<DriveItem>,
    pub add_favorite: Option<PathBuf>,
    pub open_properties: Option<PathBuf>,
    pub logo_clicked: Option<Pos2>,
}

/// Cached lazy-loaded folder navigation tree state for the sidebar.
#[derive(Default)]
pub struct FolderTreeState {
    pub expanded: HashSet<PathBuf>,
    pub children_cache: HashMap<PathBuf, Vec<PathBuf>>,
    pub last_synced_path: Option<PathBuf>,
    pub last_show_hidden: bool,
}

impl FolderTreeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate_cache(&mut self) {
        self.children_cache.clear();
    }

    pub fn sync_with_current_path(&mut self, current_path: &Path, show_hidden: bool) {
        if self.last_show_hidden != show_hidden {
            self.children_cache.clear();
            self.last_show_hidden = show_hidden;
        }

        if self.last_synced_path.as_deref() == Some(current_path) {
            return;
        }
        self.last_synced_path = Some(current_path.to_path_buf());

        let home = dirs::home_dir();
        if let Some(home_dir) = &home {
            if current_path == home_dir {
                self.expanded.insert(home_dir.clone());
                return;
            }
            if current_path.starts_with(home_dir) {
                let mut cursor = current_path.parent();
                while let Some(anc) = cursor {
                    self.expanded.insert(anc.to_path_buf());
                    if anc == home_dir {
                        break;
                    }
                    cursor = anc.parent();
                }
                return;
            }
        }

        // Outside home: expand ancestors from root down to parent of current_path
        let mut cursor = current_path.parent();
        while let Some(anc) = cursor {
            self.expanded.insert(anc.to_path_buf());
            cursor = anc.parent();
        }
        if crate::fs::platform::is_root_path(current_path) {
            self.expanded.insert(current_path.to_path_buf());
        }
    }

    pub fn get_subdirs(&mut self, dir: &Path, show_hidden: bool) -> Vec<PathBuf> {
        if let Some(cached) = self.children_cache.get(dir) {
            return cached.clone();
        }

        let mut dirs_found: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                let meta = entry.metadata().ok();
                if !show_hidden
                    && crate::fs::platform::is_hidden_entry(&name_str, meta.as_ref())
                {
                    continue;
                }
                let path = entry.path();
                if path.is_dir() {
                    dirs_found.push(path);
                }
            }
        }

        dirs_found.sort_by(|a, b| {
            let an = a
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let bn = b
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            an.cmp(&bn)
        });

        self.children_cache
            .insert(dir.to_path_buf(), dirs_found.clone());
        dirs_found
    }

    pub fn toggle_expanded(&mut self, dir: &Path) {
        if self.expanded.contains(dir) {
            self.expanded.remove(dir);
        } else {
            self.expanded.insert(dir.to_path_buf());
        }
    }
}

pub struct TagEditorModal {
    pub is_open: bool,
    pub is_new: bool,
    pub tag_id: String,
    pub name: String,
    pub color: [u8; 3],
}

impl Default for TagEditorModal {
    fn default() -> Self {
        Self {
            is_open: false,
            is_new: true,
            tag_id: String::new(),
            name: String::new(),
            color: [255, 69, 58],
        }
    }
}

impl TagEditorModal {
    pub fn open_create(&mut self) {
        self.is_open = true;
        self.is_new = true;
        self.tag_id.clear();
        self.name.clear();
        self.color = [10, 132, 255];
    }

    pub fn open_edit(&mut self, tag: &TagDefinition) {
        self.is_open = true;
        self.is_new = false;
        self.tag_id = tag.id.clone();
        self.name = tag.name.clone();
        self.color = tag.color;
    }

    pub fn ui(&mut self, ctx: &egui::Context, tag_manager: &mut TagManager) {
        if !self.is_open {
            return;
        }

        let title = if self.is_new {
            "Nueva Etiqueta"
        } else {
            "Editar Etiqueta"
        };

        let mut is_open = self.is_open;
        egui::Window::new(title)
            .open(&mut is_open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([280.0, 200.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label("Nombre de la etiqueta:");
                ui.text_edit_singleline(&mut self.name);

                ui.add_space(8.0);
                ui.label("Color:");

                ui.horizontal(|ui| {
                    let presets: [[u8; 3]; 7] = [
                        [255, 69, 58],
                        [255, 159, 10],
                        [255, 214, 10],
                        [48, 209, 88],
                        [10, 132, 255],
                        [191, 90, 242],
                        [142, 142, 147],
                    ];

                    for p in presets {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                        let col = Color32::from_rgb(p[0], p[1], p[2]);
                        ui.painter().circle_filled(rect.center(), 7.0, col);

                        if self.color == p {
                            ui.painter().circle_stroke(rect.center(), 8.0, egui::Stroke::new(1.8, Color32::WHITE));
                        }

                        if resp.clicked() {
                            self.color = p;
                        }
                    }
                });

                ui.add_space(6.0);
                let mut rgb_f32 = [
                    self.color[0] as f32 / 255.0,
                    self.color[1] as f32 / 255.0,
                    self.color[2] as f32 / 255.0,
                ];
                if ui.color_edit_button_rgb(&mut rgb_f32).changed() {
                    self.color = [
                        (rgb_f32[0] * 255.0) as u8,
                        (rgb_f32[1] * 255.0) as u8,
                        (rgb_f32[2] * 255.0) as u8,
                    ];
                }

                ui.add_space(14.0);
                ui.separator();

                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        self.is_open = false;
                    }

                    if !self.is_new {
                        if ui.button(RichText::new("Eliminar").color(Color32::from_rgb(255, 100, 100))).clicked() {
                            tag_manager.delete_tag_definition(&self.tag_id);
                            self.is_open = false;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_save = !self.name.trim().is_empty();
                        if ui.add_enabled(can_save, egui::Button::new("Guardar")).clicked() {
                            if self.is_new {
                                tag_manager.add_tag_definition(self.name.trim(), self.color);
                            } else {
                                tag_manager.update_tag_definition(&self.tag_id, self.name.trim(), self.color);
                            }
                            self.is_open = false;
                        }
                    });
                });
            });

        self.is_open = is_open;
    }
}

/// Renders a sleek collapsible accordion section header with vector chevron (`▸` / `▾`).
/// Returns true if the section open state was toggled.
fn render_accordion_header(
    ui: &mut Ui,
    title: &str,
    is_open: &mut bool,
    extra_right_space: f32,
) -> bool {
    let width = (ui.available_width() - extra_right_space).max(80.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 22.0), Sense::click());
    let painter = ui.painter();

    if resp.hovered() {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
    }

    let col = if resp.hovered() {
        Color32::from_gray(205)
    } else {
        Color32::from_gray(135)
    };

    // Vector chevron on left
    let cc = Pos2::new(rect.left() + 8.0, rect.center().y);
    let stroke = Stroke::new(1.4, col);
    if *is_open {
        // Downward chevron ▾
        painter.line_segment([cc + egui::vec2(-3.2, -1.5), cc + egui::vec2(0.0, 2.0)], stroke);
        painter.line_segment([cc + egui::vec2(0.0, 2.0), cc + egui::vec2(3.2, -1.5)], stroke);
    } else {
        // Rightward chevron ▸
        painter.line_segment([cc + egui::vec2(-1.5, -3.2), cc + egui::vec2(2.0, 0.0)], stroke);
        painter.line_segment([cc + egui::vec2(2.0, 0.0), cc + egui::vec2(-1.5, 3.2)], stroke);
    }

    painter.text(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(10.8),
        col,
    );

    if resp.clicked() {
        *is_open = !*is_open;
        true
    } else {
        false
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_sidebar(
    ui: &mut Ui,
    config: &mut AppConfig,
    tag_manager: &mut TagManager,
    folder_tree: &mut FolderTreeState,
    cloud_drives: &[DriveItem],
    disk_drives: &[DriveItem],
    current_path: &Path,
    active_tag_filter: Option<&str>,
    tag_editor: &mut TagEditorModal,
    app_icon: Option<&egui::TextureHandle>,
    system_icons: &mut SystemIconTheme,
    roco_mode_active: bool,
    logo_bounce_y: f32,
) -> SidebarAction {
    let mut action = SidebarAction {
        navigate_to: None,
        open_in_new_tab: None,
        filter_by_tag: None,
        move_items: None,
        mount_drive: None,
        unmount_drive: None,
        add_favorite: None,
        open_properties: None,
        logo_clicked: None,
    };

    folder_tree.sync_with_current_path(current_path, config.show_hidden);
    let mut sections_changed = false;

    ui.vertical(|ui| {
        ui.add_space(6.0);

        // App Brand Header (Rocofile icon + non-selectable painted title) - fixed above scroll area
        if let Some(icon_tex) = app_icon {
            let (brand_rect, brand_resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());

            if roco_mode_active {
                ui.painter().rect_filled(
                    brand_rect,
                    6.0,
                    Color32::from_rgba_unmultiplied(245, 152, 66, 26),
                );
                ui.painter().rect_stroke(
                    brand_rect,
                    6.0,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(245, 152, 66, 95)),
                    egui::StrokeKind::Inside,
                );
            } else if brand_resp.hovered() {
                ui.painter().rect_filled(
                    brand_rect,
                    6.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                );
            }

            let icon_center = Pos2::new(brand_rect.left() + 18.0, brand_rect.center().y + logo_bounce_y);
            let icon_rect = Rect::from_center_size(icon_center, egui::vec2(26.0, 26.0));
            ui.painter().image(
                icon_tex.id(),
                icon_rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );

            let title_color = if roco_mode_active {
                Color32::from_rgb(255, 195, 115)
            } else {
                Color32::from_gray(235)
            };
            ui.painter().text(
                Pos2::new(brand_rect.left() + 38.0, brand_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "Rocofile",
                egui::FontId::proportional(15.0),
                title_color,
            );

            if roco_mode_active {
                draw_paw_icon(
                    ui.painter(),
                    Pos2::new(brand_rect.left() + 108.0, brand_rect.center().y + 1.0),
                    1.05,
                    Color32::from_rgb(255, 175, 85),
                );
            }

            if brand_resp.clicked() {
                action.logo_clicked = Some(icon_center);
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
        }

        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll_area")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // ======================================================
                // Section: FAVORITOS (collapsible accordion)
                // ======================================================
                if render_accordion_header(ui, "FAVORITOS", &mut config.sidebar_sections.favorites_open, 0.0) {
                    sections_changed = true;
                }

                if config.sidebar_sections.favorites_open {
                    ui.add_space(2.0);
                    let mut remove_fav = None;

                    for fav in &config.favorites {
                        let is_active = current_path == fav && active_tag_filter.is_none();
                        let name = fav
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| fav.to_string_lossy().to_string());

                        let icon_type = if fav == &dirs::home_dir().unwrap_or_default() {
                            "home"
                        } else if fav == &dirs::download_dir().unwrap_or_default() {
                            "download"
                        } else if fav == &dirs::document_dir().unwrap_or_default() {
                            "document"
                        } else if fav == &dirs::picture_dir().unwrap_or_default() {
                            "picture"
                        } else if fav == &dirs::video_dir().unwrap_or_default() {
                            "video"
                        } else if fav == &dirs::audio_dir().unwrap_or_default() {
                            "music"
                        } else {
                            "folder"
                        };

                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 25.0), Sense::click());

                        let is_drag_target = resp
                            .dnd_hover_payload::<DragPayloadPaths>()
                            .map_or(false, |src| {
                                src.0
                                    .iter()
                                    .any(|p| p != fav && p.parent() != Some(fav.as_path()))
                            });
                        if let Some(src) = resp.dnd_release_payload::<DragPayloadPaths>() {
                            let valid_sources: Vec<PathBuf> = src
                                .0
                                .iter()
                                .filter(|p| *p != fav && p.parent() != Some(fav.as_path()))
                                .cloned()
                                .collect();
                            if !valid_sources.is_empty() {
                                action.move_items = Some((valid_sources, fav.clone()));
                            }
                        }

                        if is_drag_target {
                            ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(50, 180, 100, 70));
                            ui.painter().rect_stroke(rect, 5.0, egui::Stroke::new(2.0, Color32::from_rgb(80, 220, 120)), egui::StrokeKind::Inside);
                        } else if is_active {
                            ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                        }

                        let icon_rect = Rect::from_center_size(
                            egui::pos2(rect.left() + 16.0, rect.center().y),
                            egui::vec2(17.0, 17.0),
                        );
                        if let Some(tex) = system_icons.get_sidebar_icon_for_path(ui.ctx(), fav, icon_type) {
                            SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
                        } else {
                            draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);
                        }

                        ui.painter().text(
                            egui::pos2(rect.left() + 32.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &name,
                            egui::FontId::proportional(13.0),
                            if is_active { Color32::from_rgb(100, 180, 255) } else { Color32::from_gray(220) },
                        );

                        if resp.clicked() {
                            action.navigate_to = Some(fav.clone());
                        }

                        if resp.middle_clicked() {
                            action.open_in_new_tab = Some(fav.clone());
                        }

                        resp.context_menu(|ui| {
                            if ui.button("Abrir en nueva pestaña").clicked() {
                                action.open_in_new_tab = Some(fav.clone());
                                ui.close();
                            }
                            if ui.button("Propiedades").clicked() {
                                action.open_properties = Some(fav.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Eliminar de Favoritos").clicked() {
                                remove_fav = Some(fav.clone());
                                ui.close();
                            }
                        });
                    }

                    if let Some(to_remove) = remove_fav {
                        config.remove_favorite(&to_remove);
                        config.save();
                    }

                    if current_path.is_dir()
                        && !config.favorites.iter().any(|p| p.as_path() == current_path)
                    {
                        let (pin_rect, pin_resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 24.0),
                            Sense::click(),
                        );
                        if pin_resp.hovered() {
                            ui.painter().rect_filled(
                                pin_rect,
                                5.0,
                                Color32::from_rgba_unmultiplied(60, 120, 220, 40),
                            );
                        }
                        let pc = egui::pos2(pin_rect.left() + 16.0, pin_rect.center().y);
                        let p_col = if pin_resp.hovered() {
                            Color32::from_rgb(130, 195, 255)
                        } else {
                            Color32::from_gray(145)
                        };
                        ui.painter().line_segment(
                            [pc + egui::vec2(-4.0, 0.0), pc + egui::vec2(4.0, 0.0)],
                            egui::Stroke::new(1.5, p_col),
                        );
                        ui.painter().line_segment(
                            [pc + egui::vec2(0.0, -4.0), pc + egui::vec2(0.0, 4.0)],
                            egui::Stroke::new(1.5, p_col),
                        );
                        ui.painter().text(
                            egui::pos2(pin_rect.left() + 32.0, pin_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Anclar carpeta actual",
                            egui::FontId::proportional(12.0),
                            if pin_resp.hovered() {
                                Color32::from_gray(235)
                            } else {
                                Color32::from_gray(150)
                            },
                        );
                        if pin_resp.clicked() {
                            action.add_favorite = Some(current_path.to_path_buf());
                        }
                        pin_resp.on_hover_text(format!(
                            "Añadir '{}' a Favoritos",
                            crate::fs::platform::path_display_name(current_path)
                        ));
                    }
                }

                ui.add_space(10.0);

                // ======================================================
                // Section: ÁRBOL DE NAVEGACIÓN (collapsible accordion)
                // ======================================================
                if render_accordion_header(
                    ui,
                    "ÁRBOL DE NAVEGACIÓN",
                    &mut config.sidebar_sections.tree_open,
                    0.0,
                ) {
                    sections_changed = true;
                }

                if config.sidebar_sections.tree_open {
                    ui.add_space(2.0);
                    let show_hidden = config.show_hidden;
                    let mut visited = HashSet::new();

                    if let Some(home_dir) = dirs::home_dir() {
                        render_tree_node(
                            ui,
                            &home_dir,
                            "Inicio",
                            "home",
                            0,
                            current_path,
                            active_tag_filter,
                            show_hidden,
                            folder_tree,
                            system_icons,
                            &mut visited,
                            &mut action,
                        );
                    }

                    #[cfg(not(target_os = "windows"))]
                    {
                        let root_path = crate::fs::platform::default_root_path();
                        render_tree_node(
                            ui,
                            &root_path,
                            "Sistema Raíz (/)",
                            "root",
                            0,
                            current_path,
                            active_tag_filter,
                            show_hidden,
                            folder_tree,
                            system_icons,
                            &mut visited,
                            &mut action,
                        );
                    }

                    #[cfg(target_os = "windows")]
                    {
                        let mut rendered_any_drive = false;
                        for drive in disk_drives {
                            if let Some(drive_path) = &drive.path {
                                rendered_any_drive = true;
                                render_tree_node(
                                    ui,
                                    drive_path,
                                    &drive.name,
                                    "root",
                                    0,
                                    current_path,
                                    active_tag_filter,
                                    show_hidden,
                                    folder_tree,
                                    system_icons,
                                    &mut visited,
                                    &mut action,
                                );
                            }
                        }
                        if !rendered_any_drive {
                            let root_path = crate::fs::platform::default_root_path();
                            let root_label = format!("Disco Sistema ({})", root_path.display());
                            render_tree_node(
                                ui,
                                &root_path,
                                &root_label,
                                "root",
                                0,
                                current_path,
                                active_tag_filter,
                                show_hidden,
                                folder_tree,
                                system_icons,
                                &mut visited,
                                &mut action,
                            );
                        }
                    }
                }

                // ======================================================
                // Section: ALMACENAMIENTO EN LA NUBE (collapsible accordion)
                // ======================================================
                if !cloud_drives.is_empty() {
                    ui.add_space(10.0);
                    if render_accordion_header(
                        ui,
                        "NUBE",
                        &mut config.sidebar_sections.cloud_open,
                        0.0,
                    ) {
                        sections_changed = true;
                    }

                    if config.sidebar_sections.cloud_open {
                        ui.add_space(2.0);
                        for drive in cloud_drives {
                            let is_active = drive.path.as_deref().map_or(false, |p| current_path == p) && active_tag_filter.is_none();
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 25.0), Sense::click());

                            if is_active {
                                ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                            }

                            let icon_type = match drive.kind {
                                DriveKind::GoogleDrive => "cloud_google",
                                DriveKind::OneDrive => "cloud_onedrive",
                                _ => "cloud",
                            };

                            let icon_rect = Rect::from_center_size(
                                egui::pos2(rect.left() + 16.0, rect.center().y),
                                egui::vec2(17.0, 17.0),
                            );
                            if let Some(tex) = system_icons.get_sidebar_icon(ui.ctx(), icon_type) {
                                SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
                            } else {
                                draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);
                            }

                            let display_title = truncate_chars(&drive.name, 18);

                            let label_col = if is_active {
                                Color32::from_rgb(100, 180, 255)
                            } else if !drive.is_mounted {
                                Color32::from_gray(160)
                            } else {
                                Color32::from_gray(220)
                            };

                            ui.painter().text(
                                egui::pos2(rect.left() + 32.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &display_title,
                                egui::FontId::proportional(12.5),
                                label_col,
                            );

                            if drive.is_mounted {
                                if drive.can_unmount && resp.hovered() {
                                    let eject_rect = Rect::from_center_size(
                                        egui::pos2(rect.right() - 14.0, rect.center().y),
                                        egui::vec2(16.0, 16.0),
                                    );
                                    let eject_resp = ui.allocate_rect(eject_rect, Sense::click());
                                    let ec = eject_rect.center();
                                    let e_col = if eject_resp.hovered() { Color32::WHITE } else { Color32::from_gray(180) };
                                    ui.painter().add(egui::Shape::convex_polygon(
                                        vec![
                                            ec + egui::vec2(0.0, -4.5),
                                            ec + egui::vec2(4.5, 0.8),
                                            ec + egui::vec2(-4.5, 0.8),
                                        ],
                                        e_col,
                                        Stroke::NONE,
                                    ));
                                    ui.painter().line_segment(
                                        [ec + egui::vec2(-4.5, 3.2), ec + egui::vec2(4.5, 3.2)],
                                        Stroke::new(1.6, e_col),
                                    );
                                    if eject_resp.clicked() {
                                        action.unmount_drive = Some(drive.clone());
                                    }
                                }
                            } else {
                                let mount_rect = Rect::from_center_size(
                                    egui::pos2(rect.right() - 26.0, rect.center().y),
                                    egui::vec2(44.0, 16.0),
                                );
                                ui.painter().rect_filled(mount_rect, 3.0, Color32::from_rgba_unmultiplied(40, 120, 220, 50));
                                ui.painter().text(
                                    mount_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Montar",
                                    egui::FontId::proportional(10.5),
                                    Color32::from_rgb(120, 190, 255),
                                );
                            }

                            if resp.clicked() {
                                if drive.is_mounted {
                                    if let Some(p) = &drive.path {
                                        action.navigate_to = Some(p.clone());
                                    }
                                } else if drive.can_mount {
                                    action.mount_drive = Some(drive.clone());
                                }
                            }
                            if resp.middle_clicked() {
                                if drive.is_mounted {
                                    if let Some(p) = &drive.path {
                                        action.open_in_new_tab = Some(p.clone());
                                    }
                                }
                            }
                        }
                    }
                }

                // ======================================================
                // Section: DISCOS Y VOLÚMENES (collapsible accordion)
                // ======================================================
                if !disk_drives.is_empty() {
                    ui.add_space(10.0);
                    if render_accordion_header(
                        ui,
                        "DISCOS Y VOLÚMENES",
                        &mut config.sidebar_sections.disks_open,
                        0.0,
                    ) {
                        sections_changed = true;
                    }

                    if config.sidebar_sections.disks_open {
                        ui.add_space(2.0);
                        for drive in disk_drives {
                            let is_active = drive.path.as_deref().map_or(false, |p| current_path == p) && active_tag_filter.is_none();
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 25.0), Sense::click());

                            if is_active {
                                ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                            }

                            let icon_type = if drive.is_mounted { "disk" } else { "disk_unmounted" };

                            let icon_rect = Rect::from_center_size(
                                egui::pos2(rect.left() + 16.0, rect.center().y),
                                egui::vec2(17.0, 17.0),
                            );
                            if let Some(tex) = system_icons.get_sidebar_icon(ui.ctx(), icon_type) {
                                SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
                            } else {
                                draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);
                            }

                            let display_title = truncate_chars(&drive.name, 18);

                            let label_col = if is_active {
                                Color32::from_rgb(100, 180, 255)
                            } else if !drive.is_mounted {
                                Color32::from_gray(160)
                            } else {
                                Color32::from_gray(220)
                            };

                            ui.painter().text(
                                egui::pos2(rect.left() + 32.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &display_title,
                                egui::FontId::proportional(12.5),
                                label_col,
                            );

                            if drive.is_mounted {
                                if drive.can_unmount && resp.hovered() {
                                    let eject_rect = Rect::from_center_size(
                                        egui::pos2(rect.right() - 14.0, rect.center().y),
                                        egui::vec2(16.0, 16.0),
                                    );
                                    let eject_resp = ui.allocate_rect(eject_rect, Sense::click());
                                    let ec = eject_rect.center();
                                    let e_col = if eject_resp.hovered() { Color32::WHITE } else { Color32::from_gray(180) };
                                    ui.painter().add(egui::Shape::convex_polygon(
                                        vec![
                                            ec + egui::vec2(0.0, -4.5),
                                            ec + egui::vec2(4.5, 0.8),
                                            ec + egui::vec2(-4.5, 0.8),
                                        ],
                                        e_col,
                                        Stroke::NONE,
                                    ));
                                    ui.painter().line_segment(
                                        [ec + egui::vec2(-4.5, 3.2), ec + egui::vec2(4.5, 3.2)],
                                        Stroke::new(1.6, e_col),
                                    );
                                    if eject_resp.clicked() {
                                        action.unmount_drive = Some(drive.clone());
                                    }
                                }
                            } else {
                                let mount_rect = Rect::from_center_size(
                                    egui::pos2(rect.right() - 26.0, rect.center().y),
                                    egui::vec2(44.0, 16.0),
                                );
                                ui.painter().rect_filled(mount_rect, 3.0, Color32::from_rgba_unmultiplied(40, 120, 220, 50));
                                ui.painter().text(
                                    mount_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Montar",
                                    egui::FontId::proportional(10.5),
                                    Color32::from_rgb(120, 190, 255),
                                );
                            }

                            if resp.clicked() {
                                if drive.is_mounted {
                                    if let Some(p) = &drive.path {
                                        action.navigate_to = Some(p.clone());
                                    }
                                } else if drive.can_mount {
                                    action.mount_drive = Some(drive.clone());
                                }
                            }
                            if resp.middle_clicked() {
                                if drive.is_mounted {
                                    if let Some(p) = &drive.path {
                                        action.open_in_new_tab = Some(p.clone());
                                    }
                                }
                            }
                        }
                    }
                }

                ui.add_space(10.0);

                // ======================================================
                // Section: ETIQUETAS (collapsible accordion + '+' button)
                // ======================================================
                ui.horizontal(|ui| {
                    if render_accordion_header(
                        ui,
                        "ETIQUETAS",
                        &mut config.sidebar_sections.tags_open,
                        26.0,
                    ) {
                        sections_changed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("+").size(13.0).strong())
                            .on_hover_text("Crear nueva etiqueta personalizada")
                            .clicked()
                        {
                            tag_editor.open_create();
                        }
                    });
                });

                if config.sidebar_sections.tags_open {
                    ui.add_space(2.0);
                    let defs = tag_manager.data.definitions.clone();
                    for def in &defs {
                        let is_tag_active = active_tag_filter == Some(&def.id);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());

                        if is_tag_active {
                            ui.painter().rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                        }

                        let circle_center = egui::pos2(rect.left() + 14.0, rect.center().y);
                        ui.painter().circle_filled(circle_center, 4.5, def.to_egui_color());

                        ui.painter().text(
                            egui::pos2(rect.left() + 26.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &def.name,
                            egui::FontId::proportional(12.5),
                            if is_tag_active { Color32::from_rgb(100, 180, 255) } else { Color32::from_gray(210) },
                        );

                        if resp.hovered() {
                            let pc = egui::pos2(rect.right() - 12.0, rect.center().y);
                            ui.painter().line_segment(
                                [pc + egui::vec2(-3.5, 3.5), pc + egui::vec2(2.8, -2.8)],
                                Stroke::new(1.6, Color32::from_gray(175)),
                            );
                            ui.painter().circle_filled(
                                pc + egui::vec2(3.6, -3.6),
                                1.2,
                                Color32::from_gray(175),
                            );
                        }

                        if resp.clicked() {
                            if is_tag_active {
                                action.filter_by_tag = Some(String::new());
                            } else {
                                action.filter_by_tag = Some(def.id.clone());
                            }
                        }

                        if resp.secondary_clicked() {
                            tag_editor.open_edit(def);
                        }
                    }
                }

                ui.add_space(8.0);
            });
    });

    if sections_changed {
        config.save();
    }

    action
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars {
        let truncated: String = text.chars().take(max_chars.saturating_sub(2)).collect();
        format!("{}…", truncated)
    } else {
        text.to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_tree_node(
    ui: &mut Ui,
    path: &PathBuf,
    display_label: &str,
    icon_type: &str,
    depth: usize,
    current_path: &Path,
    active_tag_filter: Option<&str>,
    show_hidden: bool,
    folder_tree: &mut FolderTreeState,
    system_icons: &mut SystemIconTheme,
    visited: &mut HashSet<PathBuf>,
    action: &mut SidebarAction,
) {
    const MAX_TREE_DEPTH: usize = 12;
    if depth > MAX_TREE_DEPTH {
        return;
    }

    let is_expanded = folder_tree.expanded.contains(path);
    let is_active = current_path == path && active_tag_filter.is_none();
    let indent = (depth as f32 * 13.0).min(130.0);

    let row_w = ui.available_width();
    let (row_rect, row_resp) = ui.allocate_exact_size(egui::vec2(row_w, 23.0), Sense::click());

    // Drag & Drop target on any tree folder
    let is_drag_target = row_resp
        .dnd_hover_payload::<DragPayloadPaths>()
        .map_or(false, |src| {
            src.0
                .iter()
                .any(|p| p != path && p.parent() != Some(path.as_path()))
        });
    if let Some(src) = row_resp.dnd_release_payload::<DragPayloadPaths>() {
        let valid_sources: Vec<PathBuf> = src
            .0
            .iter()
            .filter(|p| *p != path && p.parent() != Some(path.as_path()))
            .cloned()
            .collect();
        if !valid_sources.is_empty() {
            action.move_items = Some((valid_sources, path.clone()));
        }
    }

    if is_drag_target {
        ui.painter().rect_filled(row_rect, 4.0, Color32::from_rgba_unmultiplied(50, 180, 100, 70));
        ui.painter().rect_stroke(
            row_rect,
            4.0,
            Stroke::new(1.8, Color32::from_rgb(80, 220, 120)),
            egui::StrokeKind::Inside,
        );
    } else if is_active {
        ui.painter().rect_filled(row_rect, 4.0, Color32::from_rgba_unmultiplied(60, 120, 220, 52));
    } else if row_resp.hovered() {
        ui.painter().rect_filled(row_rect, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 11));
    }

    // Subtle vertical indent guide lines
    for d in 1..=depth {
        let gx = row_rect.left() + 8.0 + ((d - 1) as f32 * 13.0);
        ui.painter().line_segment(
            [Pos2::new(gx, row_rect.top()), Pos2::new(gx, row_rect.bottom())],
            Stroke::new(1.0, Color32::from_white_alpha(16)),
        );
    }

    // Expand/collapse chevron hit area
    let chevron_center = Pos2::new(row_rect.left() + 10.0 + indent, row_rect.center().y);
    let chevron_rect = Rect::from_center_size(chevron_center, egui::vec2(16.0, 20.0));
    let chevron_hovered = ui.input(|i| {
        i.pointer
            .hover_pos()
            .map_or(false, |pos| chevron_rect.contains(pos))
    });

    let known_empty = folder_tree
        .children_cache
        .get(path)
        .map_or(false, |c| c.is_empty());

    if !known_empty {
        let chev_col = if chevron_hovered {
            Color32::WHITE
        } else if is_active {
            Color32::from_rgb(130, 195, 255)
        } else {
            Color32::from_gray(145)
        };
        let cs = Stroke::new(1.3, chev_col);
        if is_expanded {
            ui.painter().line_segment([chevron_center + egui::vec2(-3.0, -1.5), chevron_center + egui::vec2(0.0, 1.8)], cs);
            ui.painter().line_segment([chevron_center + egui::vec2(0.0, 1.8), chevron_center + egui::vec2(3.0, -1.5)], cs);
        } else {
            ui.painter().line_segment([chevron_center + egui::vec2(-1.5, -3.0), chevron_center + egui::vec2(1.8, 0.0)], cs);
            ui.painter().line_segment([chevron_center + egui::vec2(1.8, 0.0), chevron_center + egui::vec2(-1.5, 3.0)], cs);
        }
    }

    // Folder icon
    let icon_rect = Rect::from_center_size(
        Pos2::new(row_rect.left() + 26.0 + indent, row_rect.center().y),
        egui::vec2(15.0, 15.0),
    );
    if let Some(tex) = system_icons.get_sidebar_icon_for_path(ui.ctx(), path, icon_type) {
        SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
    } else {
        draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);
    }

    // Truncated folder name to fit remaining sidebar width
    let text_x = row_rect.left() + 38.0 + indent;
    let avail_text_w = (row_rect.right() - text_x - 6.0).max(24.0);
    let max_chars = (avail_text_w / 7.0).floor().max(4.0) as usize;
    let shown_label = truncate_chars(display_label, max_chars);

    ui.painter().text(
        Pos2::new(text_x, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        &shown_label,
        egui::FontId::proportional(12.2),
        if is_active {
            Color32::from_rgb(110, 185, 255)
        } else if row_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_gray(210)
        },
    );

    // Interactions: clicking chevron toggles expand; clicking row navigates
    if row_resp.clicked() {
        if chevron_hovered && !known_empty {
            folder_tree.toggle_expanded(path);
        } else {
            action.navigate_to = Some(path.clone());
        }
    } else if row_resp.double_clicked() && !known_empty {
        folder_tree.toggle_expanded(path);
    } else if row_resp.middle_clicked() {
        action.open_in_new_tab = Some(path.clone());
    }

    let mut refresh_branch = false;
    row_resp.context_menu(|ui| {
        if ui.button("Abrir en nueva pestaña").clicked() {
            action.open_in_new_tab = Some(path.clone());
            ui.close();
        }
        if ui.button("Anclar a Favoritos").clicked() {
            action.add_favorite = Some(path.clone());
            ui.close();
        }
        if ui.button("Propiedades").clicked() {
            action.open_properties = Some(path.clone());
            ui.close();
        }
        ui.separator();
        if ui.button(if is_expanded { "Contraer" } else { "Expandir" }).clicked() {
            folder_tree.toggle_expanded(path);
            ui.close();
        }
        if ui.button("Actualizar rama").clicked() {
            refresh_branch = true;
            ui.close();
        }
    });
    if refresh_branch {
        folder_tree.children_cache.remove(path);
    }

    if shown_label != display_label {
        row_resp.on_hover_text(path.display().to_string());
    }

    // Recursively render child folders if expanded (with symlink loop protection)
    if is_expanded {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        if visited.insert(canonical.clone()) {
            let children = folder_tree.get_subdirs(path, show_hidden);
            for child in children {
                let child_name = child
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| child.to_string_lossy().to_string());
                render_tree_node(
                    ui,
                    &child,
                    &child_name,
                    "folder",
                    depth + 1,
                    current_path,
                    active_tag_filter,
                    show_hidden,
                    folder_tree,
                    system_icons,
                    visited,
                    action,
                );
            }
            visited.remove(&canonical);
        }
    }
}
