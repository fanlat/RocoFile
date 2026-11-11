use std::path::PathBuf;
use egui::{Color32, RichText, Sense};
use crate::fs::entry::FileItem;
use crate::fs::tags::TagManager;

pub struct ContextMenuState {
    pub is_open: bool,
    pub item: Option<FileItem>,
    pub position: egui::Pos2,
    pub target_folder: PathBuf,
}

impl Default for ContextMenuState {
    fn default() -> Self {
        Self {
            is_open: false,
            item: None,
            position: egui::Pos2::ZERO,
            target_folder: PathBuf::new(),
        }
    }
}

pub enum ContextMenuAction {
    Open(FileItem),
    Preview(FileItem),
    Copy(PathBuf),
    Cut(PathBuf),
    Paste(PathBuf),
    CopyPath(PathBuf),
    Rename(FileItem),
    Trash(PathBuf),
    AddFavorite(PathBuf),
    NewFolder(PathBuf),
    Refresh,
}

pub fn render_context_menu(
    ctx: &egui::Context,
    state: &mut ContextMenuState,
    tag_manager: &mut TagManager,
    has_clipboard: bool,
) -> Option<ContextMenuAction> {
    if !state.is_open {
        return None;
    }

    let mut action = None;
    let mut close_menu = false;

    egui::Area::new(egui::Id::unique("file_context_menu"))
        .fixed_pos(state.position)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(220.0);

                if let Some(item) = &state.item {
                    let item = item.clone();
                    // Title / Filename truncated
                    let display_title = if item.name.len() > 22 {
                        format!("{}…", &item.name[..20])
                    } else {
                        item.name.clone()
                    };
                    ui.label(RichText::new(display_title).strong().size(12.0).color(Color32::from_gray(190)));
                    ui.separator();

                    // Tags Section: Finder style horizontal color dots
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Etiquetas:").size(11.0).color(Color32::from_gray(160)));
                        let defs = tag_manager.data.definitions.clone();
                        for def in defs {
                            let has_this_tag = tag_manager.has_tag(&item.path, &def.id);
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());

                            let color = def.to_egui_color();
                            ui.painter().circle_filled(rect.center(), 6.0, color);

                            if has_this_tag {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    6.5,
                                    egui::Stroke::new(2.0, Color32::WHITE),
                                );
                            }

                            if resp.clicked() {
                                tag_manager.toggle_tag(&item.path, &def.id);
                            }

                            resp.on_hover_text(format!("Etiqueta: {}", def.name));
                        }
                    });

                    ui.separator();

                    // Item Actions
                    if ui.button("👁 Vista Previa (Espacio)").clicked() {
                        action = Some(ContextMenuAction::Preview(item.clone()));
                        close_menu = true;
                    }

                    if ui.button("▶ Abrir").clicked() {
                        action = Some(ContextMenuAction::Open(item.clone()));
                        close_menu = true;
                    }

                    ui.separator();

                    if ui.button("✂ Cortar (Ctrl+X)").clicked() {
                        action = Some(ContextMenuAction::Cut(item.path.clone()));
                        close_menu = true;
                    }

                    if ui.button("📄 Copiar (Ctrl+C)").clicked() {
                        action = Some(ContextMenuAction::Copy(item.path.clone()));
                        close_menu = true;
                    }

                    if ui.button("📋 Copiar ruta completa").clicked() {
                        action = Some(ContextMenuAction::CopyPath(item.path.clone()));
                        close_menu = true;
                    }

                    if item.is_dir && has_clipboard {
                        if ui.button("📥 Pegar dentro").clicked() {
                            action = Some(ContextMenuAction::Paste(item.path.clone()));
                            close_menu = true;
                        }
                    }

                    ui.separator();

                    if ui.button("✏ Renombrar (F2)").clicked() {
                        action = Some(ContextMenuAction::Rename(item.clone()));
                        close_menu = true;
                    }

                    if ui.button("🗑 Mover a la papelera (Supr)").clicked() {
                        action = Some(ContextMenuAction::Trash(item.path.clone()));
                        close_menu = true;
                    }

                    if item.is_dir {
                        if ui.button("⭐ Anclar a Favoritos").clicked() {
                            action = Some(ContextMenuAction::AddFavorite(item.path.clone()));
                            close_menu = true;
                        }
                    }

                    ui.separator();

                    if ui.button("✖ Quitar todas las etiquetas").clicked() {
                        tag_manager.remove_all_tags_for_path(&item.path);
                        close_menu = true;
                    }
                } else {
                    // Empty space context menu
                    let folder_name = state
                        .target_folder
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "/".to_string());
                    ui.label(RichText::new(format!("📁 {}", folder_name)).strong().size(12.0).color(Color32::from_gray(190)));
                    ui.separator();

                    if ui.button("📁 Nueva carpeta (Ctrl+Shift+N)").clicked() {
                        action = Some(ContextMenuAction::NewFolder(state.target_folder.clone()));
                        close_menu = true;
                    }

                    ui.add_enabled_ui(has_clipboard, |ui| {
                        if ui.button("📥 Pegar (Ctrl+V)").clicked() {
                            action = Some(ContextMenuAction::Paste(state.target_folder.clone()));
                            close_menu = true;
                        }
                    });

                    ui.separator();

                    if ui.button("🔄 Actualizar").clicked() {
                        action = Some(ContextMenuAction::Refresh);
                        close_menu = true;
                    }
                }
            });
        });

    // Close menu when clicked outside
    if ctx.input(|i| i.pointer.any_pressed()) && !ctx.egui_wants_pointer_input() {
        close_menu = true;
    }

    if close_menu {
        state.is_open = false;
    }

    action
}
