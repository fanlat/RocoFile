mod app;
mod config;
mod fs;
mod renderer_3d;
mod ui;
#[cfg(test)]
mod tests;

use app::RocofileApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rocofile")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([700.0, 480.0])
            .with_decorations(true),
        ..Default::default()
    };

    eframe::run_native(
        "Rocofile",
        native_options,
        Box::new(|cc| {
            // Install image loaders for egui_extras
            egui_extras::install_image_loaders(&cc.egui_ctx);

            // Configure sleek minimalist dark visuals
            let mut visuals = egui::Visuals::dark();
            visuals.window_corner_radius = egui::CornerRadius::same(10);
            visuals.menu_corner_radius = egui::CornerRadius::same(8);
            visuals.panel_fill = egui::Color32::from_rgb(20, 21, 25);
            visuals.window_fill = egui::Color32::from_rgb(26, 28, 34);
            cc.egui_ctx.set_visuals(visuals);

            Ok(Box::new(RocofileApp::new(cc)))
        }),
    )
}
