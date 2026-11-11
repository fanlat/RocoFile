use std::path::Path;
use egui::{ScrollArea, Ui};

pub struct TextViewer {
    pub current_path: Option<std::path::PathBuf>,
    pub lines: Vec<String>,
    pub total_lines: usize,
    pub error: Option<String>,
}

impl TextViewer {
    pub fn new() -> Self {
        Self {
            current_path: None,
            lines: Vec::new(),
            total_lines: 0,
            error: None,
        }
    }

    pub fn load_if_needed(&mut self, path: &Path) {
        if self.current_path.as_deref() == Some(path) {
            return;
        }

        self.current_path = Some(path.to_path_buf());
        self.lines.clear();
        self.error = None;

        match std::fs::read_to_string(path) {
            Ok(content) => {
                let all_lines: Vec<&str> = content.lines().collect();
                self.total_lines = all_lines.len();
                self.lines = all_lines.into_iter().take(2000).map(|s| s.to_string()).collect();
            }
            Err(_) => {
                self.error = Some("Archivo binario o codificación no soportada".to_string());
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        if let Some(err) = &self.error {
            ui.centered_and_justified(|ui| {
                ui.colored_label(egui::Color32::from_rgb(255, 100, 100), err);
            });
            return;
        }

        ui.horizontal(|ui| {
            ui.label(format!("Líneas: {}", self.total_lines));
            if self.total_lines > self.lines.len() {
                ui.colored_label(
                    egui::Color32::from_rgb(255, 200, 100),
                    format!("(mostrando las primeras {})", self.lines.len()),
                );
            }
        });

        ui.separator();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, line) in self.lines.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            egui::Color32::from_gray(120),
                            format!("{:4} │", i + 1),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(line).monospace(),
                            )
                            .wrap(),
                        );
                    });
                }
            });
    }
}
