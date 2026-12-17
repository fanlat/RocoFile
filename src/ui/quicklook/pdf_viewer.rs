use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use egui::{Color32, ColorImage, Rect, ScrollArea, Stroke, TextureHandle, Ui};

pub struct PdfViewer {
    pub current_path: Option<PathBuf>,
    pub current_page: usize,
    pub total_pages: usize,
    pub zoom: f32,
    pub textures: HashMap<usize, TextureHandle>,
    pub is_loading: bool,
    pub loading_msg: String,
    pub error: Option<String>,
    tx: Sender<(usize, Result<(usize, ColorImage), String>)>,
    rx: Receiver<(usize, Result<(usize, ColorImage), String>)>,
}

impl PdfViewer {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            current_path: None,
            current_page: 1,
            total_pages: 1,
            zoom: 1.0,
            textures: HashMap::new(),
            is_loading: false,
            loading_msg: String::new(),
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
        self.current_page = 1;
        self.total_pages = 1;
        self.zoom = 1.0;
        self.textures.clear();
        self.error = None;
        self.is_loading = true;
        self.loading_msg = "Cargando documento PDF...".to_string();

        let path_buf = path.to_path_buf();
        let tx = self.tx.clone();

        // Background thread to get total pages and render page 1
        thread::spawn(move || {
            let total_pages = get_pdf_total_pages(&path_buf);
            let page_res = render_pdf_page(&path_buf, 1);
            let _ = tx.send((total_pages, page_res));
        });
    }

    pub fn request_page(&mut self, page: usize) {
        if self.textures.contains_key(&page) || self.is_loading {
            return;
        }

        let path = match &self.current_path {
            Some(p) => p.clone(),
            None => return,
        };

        self.is_loading = true;
        self.loading_msg = format!("Renderizando página {}...", page);
        let tx = self.tx.clone();
        let total = self.total_pages;

        thread::spawn(move || {
            let page_res = render_pdf_page(&path, page);
            let _ = tx.send((total, page_res));
        });
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        while let Ok((total, res)) = self.rx.try_recv() {
            self.is_loading = false;
            self.total_pages = total;

            match res {
                Ok((page, color_img)) => {
                    let tex = ctx.load_texture(
                        format!(
                            "pdf_tex_{}_{}",
                            page,
                            self.current_path.as_ref().map_or("".into(), |p| p.to_string_lossy().to_string())
                        ),
                        color_img,
                        egui::TextureOptions::LINEAR,
                    );
                    self.textures.insert(page, tex);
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

        if let Some(err) = self.error.clone() {
            let mut retry_path = None;
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.colored_label(Color32::from_rgb(255, 100, 100), &err);
                ui.add_space(10.0);
                if ui.button("Reintentar").clicked() {
                    retry_path = self.current_path.clone();
                }
            });
            if let Some(path) = retry_path {
                self.current_path = None;
                self.load_if_needed(ctx, &path);
            }
            return;
        }

        // Toolbar: page navigation & zoom
        ui.horizontal(|ui| {
            // Previous page
            let can_prev = self.current_page > 1 && !self.is_loading;
            ui.add_enabled_ui(can_prev, |ui| {
                if ui.button("◀ Anterior").clicked() {
                    self.current_page -= 1;
                    if !self.textures.contains_key(&self.current_page) {
                        self.request_page(self.current_page);
                    }
                }
            });

            ui.label(format!("Página {} de {}", self.current_page, self.total_pages));

            // Next page
            let can_next = self.current_page < self.total_pages && !self.is_loading;
            ui.add_enabled_ui(can_next, |ui| {
                if ui.button("Siguiente ▶").clicked() {
                    self.current_page += 1;
                    if !self.textures.contains_key(&self.current_page) {
                        self.request_page(self.current_page);
                    }
                }
            });

            ui.separator();

            // Zoom controls
            if ui.button("−").on_hover_text("Reducir zoom").clicked() {
                self.zoom = (self.zoom * 0.85).max(0.3);
            }
            ui.label(format!("{:.0}%", self.zoom * 100.0));
            if ui.button("+").on_hover_text("Aumentar zoom").clicked() {
                self.zoom = (self.zoom * 1.15).min(3.0);
            }
            if ui.button("Ajustar").clicked() {
                self.zoom = 1.0;
            }

            // Spinner indicator on toolbar when loading
            if self.is_loading {
                ui.separator();
                ui.spinner();
                ui.colored_label(Color32::from_rgb(100, 180, 255), &self.loading_msg);
            }
        });

        ui.separator();

        // Content
        if let Some(tex) = self.textures.get(&self.current_page) {
            let orig_size = tex.size_vec2();
            let avail_w = ui.available_width().max(300.0);
            let base_w = (avail_w - 40.0).min(orig_size.x);
            let aspect = orig_size.x / orig_size.y.max(1.0);

            let page_w = base_w * self.zoom;
            let page_h = page_w / aspect;

            ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(10.0);
                        let (rect, _resp) = ui.allocate_exact_size(egui::vec2(page_w, page_h), egui::Sense::hover());

                        // Shadow behind white page
                        let shadow_rect = rect.translate(egui::vec2(2.0, 3.0));
                        ui.painter().rect_filled(shadow_rect, 4.0, Color32::from_black_alpha(100));

                        // Render image
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );

                        // White page border
                        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
                        ui.add_space(20.0);
                    });
                });
        } else if self.is_loading {
            // Elegant loading spinner in the center
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.add(egui::Spinner::new().size(36.0));
                ui.add_space(16.0);
                ui.heading(&self.loading_msg);
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Procesando documento en segundo plano...").color(Color32::from_gray(150)));
            });
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.label("Página no cargada.");
            });
        }
    }
}

fn get_pdf_total_pages(path: &Path) -> usize {
    let mut cmd = Command::new("pdfinfo");
    cmd.arg(path);
    crate::fs::platform::hide_console_window(&mut cmd);
    let output = cmd.output();

    if let Ok(out) = output {
        let info_str = String::from_utf8_lossy(&out.stdout);
        for line in info_str.lines() {
            if line.starts_with("Pages:") {
                if let Some(pages_str) = line.split_whitespace().nth(1) {
                    if let Ok(n) = pages_str.parse::<usize>() {
                        return n.max(1);
                    }
                }
            }
        }
    }
    1
}

pub(crate) fn render_pdf_page(path: &Path, page: usize) -> Result<(usize, ColorImage), String> {
    let temp_prefix = std::env::temp_dir().join(format!("rocofile_pdf_{}_{}", std::process::id(), page));
    let temp_prefix_str = temp_prefix.to_string_lossy().to_string();

    // 1. Primary method: pdftoppm with explicit output file prefix
    let mut ppm_cmd = Command::new("pdftoppm");
    ppm_cmd.args([
        "-png",
        "-r", "150",
        "-f", &page.to_string(),
        "-l", &page.to_string(),
        &path.to_string_lossy(),
        &temp_prefix_str,
    ]);
    crate::fs::platform::hide_console_window(&mut ppm_cmd);
    let ppm_res = ppm_cmd.output();

    // Find produced file (usually <prefix>-<page>.png or <prefix>-1.png or <prefix>.png)
    let candidate_files = [
        format!("{}-{}.png", temp_prefix_str, page),
        format!("{}-1.png", temp_prefix_str),
        format!("{}.png", temp_prefix_str),
    ];

    let mut loaded_bytes = None;
    for cand in &candidate_files {
        let cand_path = Path::new(cand);
        if cand_path.exists() {
            if let Ok(bytes) = std::fs::read(cand_path) {
                loaded_bytes = Some(bytes);
            }
            let _ = std::fs::remove_file(cand_path);
            break;
        }
    }

    // 2. Fallback method: magick if pdftoppm failed
    if loaded_bytes.is_none() {
        let page_index = page.saturating_sub(1);
        let magick_arg = format!("{}[{}]", path.to_string_lossy(), page_index);
        let mut magick_cmd = Command::new("magick");
        magick_cmd.args([
            "-density", "150",
            &magick_arg,
            "png:-",
        ]);
        crate::fs::platform::hide_console_window(&mut magick_cmd);
        let magick_out = magick_cmd.output();

        if let Ok(out) = magick_out {
            if !out.stdout.is_empty() {
                loaded_bytes = Some(out.stdout);
            }
        }
    }

    let bytes = loaded_bytes.ok_or_else(|| {
        let err_detail = match ppm_res {
            Ok(ref o) => String::from_utf8_lossy(&o.stderr).to_string(),
            Err(ref e) => e.to_string(),
        };
        format!("Error al procesar el archivo PDF: {}", if err_detail.is_empty() { "formato no reconocido".to_string() } else { err_detail })
    })?;

    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("No se pudo decodificar la imagen de la página: {}", e))?;

    let rgba = img.to_rgba8();
    let width = rgba.width() as usize;
    let height = rgba.height() as usize;
    let pixels = rgba.into_raw();

    Ok((page, ColorImage::from_rgba_unmultiplied([width, height], &pixels)))
}
