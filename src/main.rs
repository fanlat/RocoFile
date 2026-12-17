#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod fs;
mod os_dnd;
mod renderer_3d;
mod ui;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use app::RocofileApp;
use eframe::egui;

pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

pub fn load_app_icon_data() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("rocofile")
        .with_title("Rocofile")
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([520.0, 400.0])
        .with_decorations(true);

    if let Some(icon) = load_app_icon_data() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Rocofile",
        native_options,
        Box::new(|cc| {
            // Install image loaders for egui_extras
            egui_extras::install_image_loaders(&cc.egui_ctx);

            // Configure soft Libadwaita / GNOME Files inspired dark visuals
            let mut visuals = egui::Visuals::dark();
            visuals.window_corner_radius = egui::CornerRadius::same(12);
            visuals.menu_corner_radius = egui::CornerRadius::same(10);
            visuals.panel_fill = egui::Color32::from_rgb(30, 30, 30);
            visuals.window_fill = egui::Color32::from_rgb(38, 38, 38);
            visuals.faint_bg_color = egui::Color32::from_rgb(44, 44, 44);
            visuals.extreme_bg_color = egui::Color32::from_rgb(24, 24, 24);
            visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(53, 132, 228, 85);
            visuals.selection.stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(98, 160, 234));

            let btn_radius = egui::CornerRadius::same(7);
            visuals.widgets.noninteractive.corner_radius = btn_radius;
            visuals.widgets.noninteractive.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_white_alpha(18));
            visuals.widgets.inactive.corner_radius = btn_radius;
            visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_white_alpha(12);
            visuals.widgets.inactive.bg_fill = egui::Color32::from_white_alpha(14);
            visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.hovered.corner_radius = btn_radius;
            visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_white_alpha(24);
            visuals.widgets.hovered.bg_fill = egui::Color32::from_white_alpha(28);
            visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.active.corner_radius = btn_radius;
            visuals.widgets.active.weak_bg_fill = egui::Color32::from_white_alpha(36);
            visuals.widgets.active.bg_fill = egui::Color32::from_white_alpha(40);
            visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
            cc.egui_ctx.set_visuals(visuals);

            Ok(Box::new(RocofileApp::new(cc)))
        }),
    )
}
