use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use egui::{Color32, Ui};
use crate::renderer_3d::{loaders, Mesh3D, OrbitCamera};

pub struct Model3DViewer {
    pub current_path: Option<PathBuf>,
    pub mesh: Option<Mesh3D>,
    pub camera: OrbitCamera,
    pub wireframe: bool,
    pub model_color: Color32,
    pub is_loading: bool,
    pub error: Option<String>,
    tx: Sender<Result<Mesh3D, String>>,
    rx: Receiver<Result<Mesh3D, String>>,
}

impl Model3DViewer {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            current_path: None,
            mesh: None,
            camera: OrbitCamera::default(),
            wireframe: false,
            model_color: Color32::from_rgb(100, 160, 240),
            is_loading: false,
            error: None,
            tx,
            rx,
        }
    }

    pub fn load_if_needed(&mut self, path: &Path) {
        if self.current_path.as_deref() == Some(path) {
            return;
        }

        self.current_path = Some(path.to_path_buf());
        self.mesh = None;
        self.error = None;
        self.is_loading = true;
        self.camera.reset();

        let path_buf = path.to_path_buf();
        let tx = self.tx.clone();

        thread::spawn(move || {
            let ext = path_buf
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();

            let result = match ext.as_str() {
                "stl" => loaders::stl::load_stl(&path_buf),
                "obj" => loaders::obj::load_obj(&path_buf),
                "3mf" => loaders::threemf::load_3mf(&path_buf),
                _ => Err("Formato 3D no soportado".to_string()),
            };

            let _ = tx.send(result);
        });
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        while let Ok(res) = self.rx.try_recv() {
            self.is_loading = false;
            match res {
                Ok(mesh) => self.mesh = Some(mesh),
                Err(e) => self.error = Some(e),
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
                ui.heading("Cargando modelo 3D...");
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Analizando vértices, caras y mallas geométricas...").color(Color32::from_gray(150)));
            });
            return;
        }

        let mesh = match &self.mesh {
            Some(m) => m,
            None => return,
        };

        // Top control toolbar
        ui.horizontal(|ui| {
            ui.label(format!("Triángulos: {}", mesh.triangles.len()));
            ui.separator();
            ui.label(format!("Vértices: {}", mesh.vertices.len()));
            ui.separator();

            let dims = mesh.dimensions();
            ui.label(format!("Dim: {:.1} × {:.1} × {:.1} mm", dims.x, dims.y, dims.z));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⟲ Reset").on_hover_text("Restablecer vista").clicked() {
                    self.camera.reset();
                }
                ui.checkbox(&mut self.wireframe, "Malla (Wireframe)");
            });
        });

        ui.separator();

        // 3D Viewport
        let available_size = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(available_size, egui::Sense::click_and_drag());

        // Handle camera navigation (drag & scroll)
        self.camera.handle_input(&response, ui);

        // Background
        let painter = ui.painter_at(rect);
        painter.rect_filled(
            rect,
            8.0,
            Color32::from_rgb(25, 27, 32),
        );

        // Render 3D mesh
        self.camera.render(
            &painter,
            rect,
            mesh,
            self.model_color,
            self.wireframe,
        );

        // Overlay help tip
        painter.text(
            rect.left_bottom() + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            "Arrastra con clic izq. para rotar | Rueda para zoom | Clic der. para mover",
            egui::FontId::proportional(11.0),
            Color32::from_white_alpha(100),
        );
    }
}
