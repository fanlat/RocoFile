use egui::{Align2, Color32, Key, RichText, Sense, Window};
use crate::fs::entry::{FileCategory, FileItem};
use crate::fs::tags::TagManager;
use crate::ui::icons::{draw_file_icon, draw_folder_icon};
use super::image_viewer::ImageViewer;
use super::model_3d::Model3DViewer;
use super::pdf_viewer::PdfViewer;
use super::text_viewer::TextViewer;
use super::video_viewer::VideoViewer;

pub struct QuickLookModal {
    pub is_open: bool,
    pub current_file: Option<FileItem>,
    pub image_viewer: ImageViewer,
    pub model_viewer: Model3DViewer,
    pub video_viewer: VideoViewer,
    pub text_viewer: TextViewer,
    pub pdf_viewer: PdfViewer,
}

impl QuickLookModal {
    pub fn new() -> Self {
        Self {
            is_open: false,
            current_file: None,
            image_viewer: ImageViewer::new(),
            model_viewer: Model3DViewer::new(),
            video_viewer: VideoViewer::new(),
            text_viewer: TextViewer::new(),
            pdf_viewer: PdfViewer::new(),
        }
    }

    pub fn toggle(&mut self, file: Option<FileItem>) {
        if self.is_open {
            self.is_open = false;
        } else if let Some(item) = file {
            self.open(item);
        }
    }

    pub fn open(&mut self, file: FileItem) {
        self.current_file = Some(file);
        self.is_open = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }

    pub fn set_file(&mut self, file: FileItem) {
        if self.is_open {
            self.current_file = Some(file);
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, tag_manager: &TagManager) {
        if !self.is_open {
            return;
        }

        // Close on Escape or Space
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.close();
            return;
        }

        let item = match &self.current_file {
            Some(i) => i.clone(),
            None => {
                self.close();
                return;
            }
        };

        // Preload based on category
        match item.category {
            FileCategory::Image => {
                self.image_viewer.load_if_needed(ctx, &item.path);
            }
            FileCategory::Pdf => {
                self.pdf_viewer.load_if_needed(ctx, &item.path);
            }
            FileCategory::Model3D => {
                self.model_viewer.load_if_needed(&item.path);
            }
            FileCategory::Video => {
                self.video_viewer.load_if_needed(ctx, &item.path);
            }
            FileCategory::Text => {
                self.text_viewer.load_if_needed(&item.path);
            }
            _ => {}
        }

        let tags = tag_manager.get_tags_for_path(&item.path);

        let window_title = format!("Vista Previa - {}", item.name);

        let mut is_open = self.is_open;
        Window::new(window_title)
            .open(&mut is_open)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([780.0, 560.0])
            .min_size([480.0, 360.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                // Header with tags and metadata
                ui.horizontal(|ui| {
                    for tag in &tags {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                        ui.painter().circle_filled(rect.center(), 5.0, tag.to_egui_color());
                        ui.label(RichText::new(&tag.name).size(12.0).color(Color32::from_gray(180)));
                    }

                    if !tags.is_empty() {
                        ui.separator();
                    }

                    ui.label(RichText::new(item.formatted_size()).size(12.0).color(Color32::from_gray(160)));
                    ui.separator();
                    ui.label(RichText::new(item.formatted_modified()).size(12.0).color(Color32::from_gray(160)));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Abrir archivo").clicked() {
                            crate::fs::entry::open_file_with_default_app(&item.path);
                        }
                    });
                });

                ui.separator();

                // Content area
                match item.category {
                    FileCategory::Image => {
                        self.image_viewer.ui(ctx, ui);
                    }
                    FileCategory::Pdf => {
                        self.pdf_viewer.ui(ctx, ui);
                    }
                    FileCategory::Model3D => {
                        self.model_viewer.ui(ctx, ui);
                    }
                    FileCategory::Video => {
                        self.video_viewer.ui(ui, &item.path);
                    }
                    FileCategory::Text => {
                        self.text_viewer.ui(ui);
                    }
                    FileCategory::Folder | FileCategory::Archive | FileCategory::Audio | FileCategory::Other => {
                        ui.vertical_centered(|ui| {
                            ui.add_space(40.0);
                            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 96.0), Sense::hover());
                            if item.is_dir {
                                draw_folder_icon(ui.painter(), icon_rect);
                            } else {
                                draw_file_icon(ui.painter(), icon_rect, &item);
                            }
                            ui.add_space(20.0);
                            ui.heading(&item.name);
                            ui.add_space(8.0);
                            ui.label(format!("Tipo: {}", item.category.display_name()));
                            if !item.is_dir {
                                ui.label(format!("Tamaño: {}", item.formatted_size()));
                            }
                            ui.label(format!("Modificado: {}", item.formatted_modified()));
                            ui.add_space(20.0);
                            if ui.button("Abrir en la aplicación predeterminada").clicked() {
                                crate::fs::entry::open_file_with_default_app(&item.path);
                            }
                        });
                    }
                }
            });

        self.is_open = is_open;
    }
}
