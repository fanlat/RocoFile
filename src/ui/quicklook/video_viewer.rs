use std::path::Path;
use std::process::{Command, Stdio};
use egui::{ColorImage, TextureHandle, Ui};

pub struct VideoViewer {
    pub current_path: Option<std::path::PathBuf>,
    pub texture: Option<TextureHandle>,
    pub error: Option<String>,
}

impl VideoViewer {
    pub fn new() -> Self {
        Self {
            current_path: None,
            texture: None,
            error: None,
        }
    }

    pub fn load_if_needed(&mut self, ctx: &egui::Context, path: &Path) {
        if self.current_path.as_deref() == Some(path) {
            return;
        }

        self.current_path = Some(path.to_path_buf());
        self.texture = None;
        self.error = None;

        // Try extracting a preview frame with ffmpeg
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-ss", "00:00:01",
            "-i", &path.to_string_lossy(),
            "-vframes", "1",
            "-f", "image2pipe",
            "-vcodec", "png",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        crate::fs::platform::hide_console_window(&mut cmd);
        let output = cmd.output();

        match output {
            Ok(out) if !out.stdout.is_empty() => {
                if let Ok(img) = image::load_from_memory(&out.stdout) {
                    let rgba = img.to_rgba8();
                    let width = rgba.width();
                    let height = rgba.height();
                    let pixels = rgba.into_raw();

                    let color_image = ColorImage::from_rgba_unmultiplied(
                        [width as usize, height as usize],
                        &pixels,
                    );

                    let tex = ctx.load_texture(
                        format!("vid_{}", path.to_string_lossy()),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );

                    self.texture = Some(tex);
                } else {
                    self.error = Some("No se pudo decodificar el fotograma del video".to_string());
                }
            }
            _ => {
                self.error = Some("Vista previa no disponible para este video".to_string());
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, path: &Path) {
        ui.vertical_centered(|ui| {
            if let Some(tex) = &self.texture {
                let size = tex.size_vec2();
                let available = ui.available_size() - egui::vec2(0.0, 60.0);
                let aspect = size.x / size.y.max(1.0);

                let mut w = available.x;
                let mut h = w / aspect;
                if h > available.y {
                    h = available.y;
                    w = h * aspect;
                }

                ui.image((tex.id(), egui::vec2(w, h)));
            } else {
                ui.add_space(40.0);
                ui.heading("Reproducción de Video");
                if let Some(err) = &self.error {
                    ui.label(err);
                }
            }

            ui.add_space(16.0);
            if ui.button("▶ Abrir en reproductor de video").clicked() {
                crate::fs::entry::open_file_with_default_app(path);
            }
        });
    }
}
