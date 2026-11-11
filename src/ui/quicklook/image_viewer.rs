use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use egui::{Color32, ColorImage, Rect, ScrollArea, Stroke, TextureHandle, Ui};

pub struct ImageViewer {
    pub current_path: Option<PathBuf>,
    pub texture: Option<TextureHandle>,
    pub dimensions: Option<(u32, u32)>,
    pub zoom: f32,
    pub is_loading: bool,
    pub error: Option<String>,
    tx: Sender<Result<(ColorImage, (u32, u32)), String>>,
    rx: Receiver<Result<(ColorImage, (u32, u32)), String>>,
}

impl ImageViewer {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            current_path: None,
            texture: None,
            dimensions: None,
            zoom: 1.0,
            is_loading: false,
            error: None,
            tx,
            rx,
        }
    }

    pub fn load_if_needed(&mut self, _ctx: &egui::Context, path: &Path) {
        if self.current_path.as_deref() == Some(path) {
            return;
        }

        self.current_path = Some(path.to_path_buf());
        self.texture = None;
        self.dimensions = None;
        self.zoom = 1.0;
        self.error = None;
        self.is_loading = true;

        let path_buf = path.to_path_buf();
        let tx = self.tx.clone();

        thread::spawn(move || {
            let res = (|| -> Result<(ColorImage, (u32, u32)), String> {
                let img = image::open(&path_buf).map_err(|e| format!("No se pudo cargar la imagen: {}", e))?;
                let rgba = img.to_rgba8();
                let width = rgba.width();
                let height = rgba.height();
                let pixels = rgba.into_raw();

                let color_image = ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &pixels,
                );

                Ok((color_image, (width, height)))
            })();

            let _ = tx.send(res);
        });
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        while let Ok(res) = self.rx.try_recv() {
            self.is_loading = false;
            match res {
                Ok((color_image, dims)) => {
                    let tex = ctx.load_texture(
                        format!(
                            "img_{}",
                            self.current_path.as_ref().map_or("".into(), |p| p.to_string_lossy().to_string())
                        ),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.dimensions = Some(dims);
                    self.texture = Some(tex);
                }
                Err(e) => {
                    self.error = Some(e);
                }
            }
            ctx.request_repaint();
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        self.update(ctx);

        if let Some(err) = &self.error {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.colored_label(Color32::from_rgb(255, 100, 100), err);
            });
            return;
        }

        if self.is_loading {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.add(egui::Spinner::new().size(36.0));
                ui.add_space(16.0);
                ui.heading("Cargando imagen...");
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Decodificando píxeles en segundo plano...").color(Color32::from_gray(150)));
            });
            return;
        }

        if let (Some(tex), Some((w, h))) = (&self.texture, self.dimensions) {
            // Control bar: dimensions and zoom
            ui.horizontal(|ui| {
                ui.label(format!("Dimensiones: {} × {} px", w, h));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Ajustar").clicked() {
                        self.zoom = 1.0;
                    }
                    if ui.button("+").on_hover_text("Aumentar zoom").clicked() {
                        self.zoom = (self.zoom * 1.2).min(5.0);
                    }
                    ui.label(format!("{:.0}%", self.zoom * 100.0));
                    if ui.button("−").on_hover_text("Reducir zoom").clicked() {
                        self.zoom = (self.zoom * 0.8).max(0.1);
                    }
                });
            });

            ui.separator();

            // Calculate scaled image size
            let avail_w = ui.available_width().max(300.0);
            let avail_h = (ui.available_height() - 20.0).max(200.0);
            let aspect = w as f32 / h as f32;

            let mut base_w = avail_w;
            let mut base_h = base_w / aspect;
            if base_h > avail_h {
                base_h = avail_h;
                base_w = base_h * aspect;
            }

            let final_w = base_w * self.zoom;
            let final_h = base_h * self.zoom;

            ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.centered_and_justified(|ui| {
                        let (rect, _resp) = ui.allocate_exact_size(
                            egui::vec2(final_w, final_h),
                            egui::Sense::hover(),
                        );

                        // Dark background for transparency
                        ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(30, 32, 38));

                        // Render image
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );

                        // Subtle border
                        ui.painter().rect_stroke(
                            rect,
                            4.0,
                            Stroke::new(1.0, Color32::from_white_alpha(30)),
                            egui::StrokeKind::Inside,
                        );
                    });
                });
        }
    }
}
