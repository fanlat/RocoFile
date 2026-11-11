use std::path::PathBuf;
use std::time::{Duration, Instant};
use egui::{Color32, Id, Key, RichText};
use crate::fs::entry::FileItem;
use crate::fs::operations::{create_folder, rename_path};

#[derive(Default)]
pub struct NewFolderModal {
    pub is_open: bool,
    pub parent_dir: PathBuf,
    pub name: String,
    pub error: Option<String>,
}

impl NewFolderModal {
    pub fn open(&mut self, parent: PathBuf) {
        self.is_open = true;
        self.parent_dir = parent;
        self.name = "Nueva carpeta".to_string();
        self.error = None;
    }

    pub fn ui(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if !self.is_open {
            return None;
        }

        let mut confirmed_path = None;
        let mut close = false;

        egui::Window::new("📁 Nueva Carpeta")
            .open(&mut self.is_open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([300.0, 130.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label("Introduce el nombre de la carpeta:");
                let text_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .hint_text("Nombre de carpeta")
                        .id_salt("new_folder_input"),
                );

                text_resp.request_focus();

                if let Some(err) = &self.error {
                    ui.colored_label(Color32::from_rgb(255, 100, 100), err);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("Crear").clicked() || enter_pressed {
                        let trimmed = self.name.trim();
                        if trimmed.is_empty() {
                            self.error = Some("El nombre no puede estar vacío".to_string());
                        } else {
                            match create_folder(&self.parent_dir, trimmed) {
                                Ok(new_dir) => {
                                    confirmed_path = Some(new_dir);
                                    close = true;
                                }
                                Err(e) => {
                                    self.error = Some(format!("Error: {}", e));
                                }
                            }
                        }
                    }

                    if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });

        if close {
            self.is_open = false;
        }

        confirmed_path
    }
}

#[derive(Default)]
pub struct RenameModal {
    pub is_open: bool,
    pub item: Option<FileItem>,
    pub new_name: String,
    pub error: Option<String>,
}

impl RenameModal {
    pub fn open(&mut self, item: FileItem) {
        self.is_open = true;
        self.new_name = item.name.clone();
        self.item = Some(item);
        self.error = None;
    }

    pub fn ui(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if !self.is_open {
            return None;
        }

        let item = match &self.item {
            Some(i) => i.clone(),
            None => {
                self.is_open = false;
                return None;
            }
        };

        let mut confirmed_path = None;
        let mut close = false;

        egui::Window::new("✏ Renombrar")
            .open(&mut self.is_open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([320.0, 130.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(format!("Nuevo nombre para \"{}\":", item.name));
                let text_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_name)
                        .id_salt("rename_input"),
                );

                text_resp.request_focus();

                if let Some(err) = &self.error {
                    ui.colored_label(Color32::from_rgb(255, 100, 100), err);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("Guardar").clicked() || enter_pressed {
                        let trimmed = self.new_name.trim();
                        if trimmed.is_empty() {
                            self.error = Some("El nombre no puede estar vacío".to_string());
                        } else if trimmed == item.name {
                            close = true;
                        } else {
                            match rename_path(&item.path, trimmed) {
                                Ok(new_path) => {
                                    confirmed_path = Some(new_path);
                                    close = true;
                                }
                                Err(e) => {
                                    self.error = Some(format!("Error: {}", e));
                                }
                            }
                        }
                    }

                    if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });

        if close {
            self.is_open = false;
        }

        confirmed_path
    }
}

pub struct NotificationToast {
    pub message: String,
    pub is_error: bool,
    pub expires_at: Instant,
}

impl NotificationToast {
    pub fn new(message: String, is_error: bool) -> Self {
        Self {
            message,
            is_error,
            expires_at: Instant::now() + Duration::from_secs(3),
        }
    }

    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    pub fn ui(&self, ctx: &egui::Context) {
        if self.is_expired() {
            return;
        }

        let bg_color = if self.is_error {
            Color32::from_rgb(180, 40, 40)
        } else {
            Color32::from_rgb(30, 110, 60)
        };

        let screen_rect = ctx.viewport_rect();
        let toast_pos = egui::pos2(screen_rect.right() - 20.0, screen_rect.bottom() - 20.0);

        egui::Area::new(Id::unique("toast_notification"))
            .fixed_pos(toast_pos)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .fill(bg_color)
                    .corner_radius(egui::CornerRadius::same(6))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 8,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let icon = if self.is_error { "⚠️" } else { "✓" };
                            ui.label(RichText::new(icon).strong().color(Color32::WHITE));
                            ui.label(RichText::new(&self.message).color(Color32::WHITE).size(13.0));
                        });
                    });
            });
    }
}
