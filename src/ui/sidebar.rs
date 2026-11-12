use std::path::{Path, PathBuf};
use egui::{Color32, Rect, RichText, Sense, Ui};
use crate::config::AppConfig;
use crate::fs::drives::{DriveItem, DriveKind};
use crate::fs::tags::{TagDefinition, TagManager};
use crate::ui::icons::draw_sidebar_icon;

pub struct SidebarAction {
    pub navigate_to: Option<PathBuf>,
    pub open_in_new_tab: Option<PathBuf>,
    pub filter_by_tag: Option<String>,
    pub move_item: Option<(PathBuf, PathBuf)>,
    pub mount_drive: Option<DriveItem>,
    pub unmount_drive: Option<DriveItem>,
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

pub fn render_sidebar(
    ui: &mut Ui,
    config: &mut AppConfig,
    tag_manager: &mut TagManager,
    cloud_drives: &[DriveItem],
    disk_drives: &[DriveItem],
    current_path: &Path,
    active_tag_filter: Option<&str>,
    tag_editor: &mut TagEditorModal,
) -> SidebarAction {
    let mut action = SidebarAction {
        navigate_to: None,
        open_in_new_tab: None,
        filter_by_tag: None,
        move_item: None,
        mount_drive: None,
        unmount_drive: None,
    };

    ui.vertical(|ui| {
        ui.add_space(6.0);

        // Section: Favoritos
        ui.label(RichText::new("FAVORITOS").size(11.0).strong().color(Color32::from_gray(130)));
        ui.add_space(4.0);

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

            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), Sense::click());

            let is_drag_target = resp.hovered() && egui::DragAndDrop::has_payload_of_type::<PathBuf>(ui.ctx());
            if is_drag_target && ui.input(|i| i.pointer.any_released()) {
                if let Some(src) = egui::DragAndDrop::take_payload::<PathBuf>(ui.ctx()) {
                    let src_path: PathBuf = (*src).clone();
                    if &src_path != fav {
                        action.move_item = Some((src_path, fav.clone()));
                    }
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
                egui::vec2(16.0, 16.0),
            );
            draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);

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
                ui.separator();
                if ui.button("Eliminar de Favoritos").clicked() {
                    remove_fav = Some(fav.clone());
                    ui.close();
                }
            });
        }

        if let Some(to_remove) = remove_fav {
            config.remove_favorite(&to_remove);
        }

        // Section: Nube (Cloud Drives)
        if !cloud_drives.is_empty() {
            ui.add_space(14.0);
            ui.label(RichText::new("ALMACENAMIENTO EN LA NUBE").size(11.0).strong().color(Color32::from_gray(130)));
            ui.add_space(4.0);

            for drive in cloud_drives {
                let is_active = drive.path.as_deref().map_or(false, |p| current_path == p) && active_tag_filter.is_none();
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), Sense::click());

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
                    egui::vec2(16.0, 16.0),
                );
                draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);

                let display_title = if drive.name.len() > 18 {
                    format!("{}…", &drive.name[..16])
                } else {
                    drive.name.clone()
                };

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

                // Right action: Unmount or Mount button
                if drive.is_mounted {
                    if drive.can_unmount && resp.hovered() {
                        let eject_rect = Rect::from_center_size(
                            egui::pos2(rect.right() - 14.0, rect.center().y),
                            egui::vec2(16.0, 16.0),
                        );
                        let eject_resp = ui.allocate_rect(eject_rect, Sense::click());
                        ui.painter().text(
                            eject_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "⏏",
                            egui::FontId::proportional(13.0),
                            Color32::from_gray(180),
                        );
                        if eject_resp.clicked() {
                            action.unmount_drive = Some(drive.clone());
                        }
                    }
                } else {
                    // Small "Montar" pill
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

        // Section: Discos y Volúmenes
        if !disk_drives.is_empty() {
            ui.add_space(14.0);
            ui.label(RichText::new("DISCOS Y VOLÚMENES").size(11.0).strong().color(Color32::from_gray(130)));
            ui.add_space(4.0);

            for drive in disk_drives {
                let is_active = drive.path.as_deref().map_or(false, |p| current_path == p) && active_tag_filter.is_none();
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), Sense::click());

                if is_active {
                    ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                }

                let icon_type = if drive.is_mounted { "disk" } else { "disk_unmounted" };

                let icon_rect = Rect::from_center_size(
                    egui::pos2(rect.left() + 16.0, rect.center().y),
                    egui::vec2(16.0, 16.0),
                );
                draw_sidebar_icon(ui.painter(), icon_rect, icon_type, is_active);

                let display_title = if drive.name.len() > 18 {
                    format!("{}…", &drive.name[..16])
                } else {
                    drive.name.clone()
                };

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

                // Right button: Eject or Mount
                if drive.is_mounted {
                    if drive.can_unmount && resp.hovered() {
                        let eject_rect = Rect::from_center_size(
                            egui::pos2(rect.right() - 14.0, rect.center().y),
                            egui::vec2(16.0, 16.0),
                        );
                        let eject_resp = ui.allocate_rect(eject_rect, Sense::click());
                        ui.painter().text(
                            eject_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "⏏",
                            egui::FontId::proportional(13.0),
                            Color32::from_gray(180),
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

        ui.add_space(14.0);

        // Section: Ubicaciones
        ui.label(RichText::new("UBICACIONES").size(11.0).strong().color(Color32::from_gray(130)));
        ui.add_space(4.0);

        let root_path = PathBuf::from("/");
        let is_root_active = current_path == root_path && active_tag_filter.is_none();
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), Sense::click());
        if is_root_active {
            ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
        }

        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            egui::vec2(16.0, 16.0),
        );
        draw_sidebar_icon(ui.painter(), icon_rect, "root", is_root_active);

        ui.painter().text(
            egui::pos2(rect.left() + 32.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Sistema Raíz (/)",
            egui::FontId::proportional(13.0),
            if is_root_active { Color32::from_rgb(100, 180, 255) } else { Color32::from_gray(220) },
        );
        if resp.clicked() {
            action.navigate_to = Some(root_path.clone());
        }
        if resp.middle_clicked() {
            action.open_in_new_tab = Some(root_path);
        }

        ui.add_space(14.0);

        // Section: Etiquetas
        ui.horizontal(|ui| {
            ui.label(RichText::new("ETIQUETAS").size(11.0).strong().color(Color32::from_gray(130)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(RichText::new("+").size(13.0).strong()).on_hover_text("Crear nueva etiqueta personalizada").clicked() {
                    tag_editor.open_create();
                }
            });
        });
        ui.add_space(4.0);

        let defs = tag_manager.data.definitions.clone();
        for def in &defs {
            let is_tag_active = active_tag_filter == Some(&def.id);
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());

            if is_tag_active {
                ui.painter().rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(60, 120, 220, 50));
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
            }

            let circle_center = egui::pos2(rect.left() + 12.0, rect.center().y);
            ui.painter().circle_filled(circle_center, 4.5, def.to_egui_color());

            ui.painter().text(
                egui::pos2(rect.left() + 24.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &def.name,
                egui::FontId::proportional(12.5),
                if is_tag_active { Color32::from_rgb(100, 180, 255) } else { Color32::from_gray(210) },
            );

            if resp.hovered() {
                ui.painter().text(
                    egui::pos2(rect.right() - 10.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "✎",
                    egui::FontId::proportional(12.0),
                    Color32::from_gray(160),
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
    });

    action
}
